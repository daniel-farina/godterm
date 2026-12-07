#!/usr/bin/env python3
"""Mock GodTerm web server for developing the browser app without the real
backend. Python stdlib only, with a hand-rolled WebSocket. It serves web/
and speaks the protocol in docs/WEB_APP.md with fake tabs running a fake
shell, a fake assistant, approvals, jobs, loops and ~200 fake sessions.

    python3 web/dev/mock.py [--port 7890]

Dev endpoints: /dev/bump (new web build -> "Update available"),
/dev/update (GodTerm app update news), /dev/approval (a new approval), /dev/jobask (a tab's job request waiting
for the user's yes; ?tab=<uid>, or ?tab=none for a closed tab),
/dev/jobask-expire (they expire), /dev/answers (what was answered),
/dev/sync-on, /dev/sync-off, /dev/sync-fail (Settings > Sync's state),
/dev/ebv-open?uid=N (an agent opened the embedded browser of tab N),
/dev/ebv-sleep?id=P (page tab P of the embedded browser went to sleep),
/dev/apps (what the Apps page asked for: prompts placed, folders made again).
"""
import argparse
import base64
import hashlib
import http.server
import io
import json
import math
import os
import random
import socket
import struct
import tempfile
import threading
import time
import urllib.parse
import wave

import mock_apps
import mock_ebv
import mock_git
import mock_routes
import mock_sync

WEB = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
LOCK = threading.RLock()
CLIENTS = set()
mock_ebv.CLIENTS = CLIENTS
BUILD = [hashlib.sha1(str(time.time()).encode()).hexdigest()[:12]]
RNG = random.Random(7)

ACCOUNTS = [
    {"account": 1, "label": "Alpha", "email": "dev@example.com", "harness": "claude", "logged_in": True, "available": True},
    {"account": 2, "label": "Bravo", "email": "bravo.work@example.org", "harness": "claude", "logged_in": True, "available": True},
    {"account": 3, "label": "Grok", "email": "grok-team@example.net", "harness": "grok", "logged_in": True, "available": True},
    {"account": 4, "label": "Delta", "email": "delta@example.com", "harness": "claude", "logged_in": False, "available": False},
    {"account": 5, "label": "Gravity", "email": "gravity@example.com", "harness": "antigravity", "logged_in": True, "available": True},
]
SHARING = {
    1: {"state": "on", "locked": False, "product": "Help improve Claude", "how": "link", "url": "https://claude.ai/settings/data-privacy-controls", "slash": ""},
    2: {"state": "off", "locked": False, "product": "Help improve Claude", "how": "link", "url": "https://claude.ai/settings/data-privacy-controls", "slash": ""},
    3: {"state": "on", "locked": False, "product": "Help improve Grok", "how": "slash", "url": "", "slash": "/privacy"},
}
for a in ACCOUNTS:
    if a["account"] in SHARING:
        a["sharing"] = SHARING[a["account"]]
USAGE = {1: (72, 55), 2: (18, 40), 3: (90, 88), 4: (None, None), 5: (64, 81)}
for a in ACCOUNTS:
    five, week = USAGE[a["account"]]
    a["five_hour_left_pct"] = five
    a["week_left_pct"] = week
    a["effective_left_pct"] = None if five is None else min(five, week)
    a["buckets"] = None if five is None else [
        {"bucket": "5 hour", "left_pct": five, "reset_passed": False, "resets_at": "Sun Oct 25 16:40"},
        {"bucket": "weekly", "left_pct": week, "reset_passed": False, "resets_at": "Fri Oct 30 09:00"},
    ]
    if a["account"] == 4:
        a["usage_error"] = "not_logged_in"

SGR = {"g": "\x1b[38;5;108m", "y": "\x1b[38;5;179m", "b": "\x1b[38;5;110m", "d": "\x1b[38;5;245m",
       "r": "\x1b[38;5;174m", "m": "\x1b[38;5;139m", "B": "\x1b[1m", "0": "\x1b[0m"}


def c(s):
    for k, v in SGR.items():
        s = s.replace("{" + k + "}", v)
    return s


class Tab:
    def __init__(self, uid, account, name, folder, cols=100, rows=30, state="ready", pinned=False):
        self.uid, self.account, self.name, self.folder = uid, account, name, folder
        self.cols, self.rows, self.state, self.pinned = cols, rows, state, pinned
        self.own = (cols, rows)
        self.hist = bytearray()
        self.line = ""
        self.work_left = 0
        self.model = {"claude": "opus", "antigravity": "Gemini 4 Argon (Medium)"}.get(acct(account)["harness"], "grok-4.7")
        self.group = None
        self.color = None
        self.avatar = None
        self.out(c("{y}{B}╭" + "─" * 40 + "╮{0}\r\n"))
        self.out(c("{y}│{0} {B}%-38s{0} {y}│{0}\r\n") % ("GodTerm mock: " + name)[:38])
        self.out(c("{y}│{0} {d}%-38s{0} {y}│{0}\r\n") % folder[:38])
        self.out(c("{y}╰" + "─" * 40 + "╯{0}\r\n\r\n"))
        self.out(c("{d}Type {0}help{d} for the fake commands.{0}\r\n"))
        self.prompt()

    def json(self, pos, n):
        a = acct(self.account)
        v = {"id": "t%d" % self.uid, "uid": self.uid, "cols": self.cols, "rows": self.rows, "running": True, "can_direct": can_direct(self), "account": self.account, "account_label": a["label"], "position": "tab %d of %d" % (pos, n),
             "name": self.name, "folder": self.folder, "state": self.state, "model": self.model,
             "active_at": int(time.time()) - (0, 240, 3 * 3600, 26 * 3600, 50 * 3600, 90, 7200)[self.uid % 7]}
        if self.pinned:
            v["pinned"] = True
        if self.state == "working":
            v["busy"] = True
        if self.state == "approval":
            v["waiting_for"] = "Bash(rm -rf build/)"
        if any(x.get("kind") == "tabjob" and x.get("tab") == self.uid for x in APPROVALS.values()):
            v["label"] = "confirm"
        v["session_id"] = "0199aaaa-%04x-7ccc-8ddd-eeeeeeeeeeee" % self.uid
        if getattr(self, "lost", None):
            v["running"] = False
            v["state"] = "ended"
            v["conversation_lost"] = {"conversation": v["session_id"], "folder": self.folder, "why": "the folder %s is gone" % self.folder,
                                      "fix": "relink_conversation"}
        if self.group:
            v["group"] = self.group
        if self.color:
            v["color"] = self.color
        if self.avatar:
            v["avatar"] = self.avatar
        if mock_routes.of(self.uid):
            v["route"] = mock_routes.of(self.uid)
        loops = sum(1 for l in LOOPS if l["tab"] == "t%d" % self.uid)
        if loops:
            v["loops"] = loops
        if a["harness"] == "claude":
            v["effort"] = "high" if self.uid % 2 else "medium"
        k = self.uid % 3
        if k == 0:
            v["git"] = "main, github acme/%s, 2 unpushed, 3 modified" % self.name
            v["git_facts"] = {"branch": "main", "dirty": 3, "unpushed": 2, "behind": 0, "error": False}
            v["browser"] = {"profile": "Work", "profile_dir": "Profile 1", "state": "ready"}
        elif k == 1:
            v["git"] = "feature/x, no remote, clean"
            v["git_facts"] = {"branch": "feature/x", "dirty": 0, "unpushed": 0, "behind": 1, "error": False}
            v["git_warn"] = "Not backed up: no GitHub repo"
        else:
            v["git"] = "not a git repo"
            v["git_warn"] = "Not backed up: not in git"
        return v

    def out(self, s):
        b = s.encode() if isinstance(s, str) else s
        self.hist += b
        if len(self.hist) > 200_000:
            del self.hist[:100_000]
        broadcast_bin(1, self.uid, b)

    def prompt(self):
        self.out(c("{g}%s{0} {d}${0} " % self.folder))

    def snapshot(self):
        return "\x1b[0m\x1b[H\x1b[2J" + self.hist.decode("utf-8", "replace")

    def key(self, data):
        s = data.decode("utf-8", "replace")
        i = 0
        while i < len(s):
            ch = s[i]
            if ch == "\x1b":
                j = i + 1
                if j < len(s) and s[j] in "[O":
                    j += 1
                    while j < len(s) and not s[j].isalpha() and s[j] != "~":
                        j += 1
                    seq = s[i:j + 1]
                    i = j + 1
                    if seq in ("\x1b[A", "\x1bOA"):
                        self.out(c("{d}[up]{0}"))
                    elif seq in ("\x1b[B", "\x1bOB"):
                        self.out(c("{d}[down]{0}"))
                    elif seq in ("\x1b[5~", "\x1b[6~"):
                        self.out(c("{d}[%s]{0}" % ("pgup" if "5" in seq else "pgdn")))
                    continue
                self.out(c("{d}[esc]{0}"))
                if self.state == "working":
                    self.work_left = 0
                    self.set_state("ready")
                    self.out(c("\r\n{r}Interrupted{0}\r\n"))
                    self.prompt()
                i += 1
                continue
            i += 1
            if ch in "\r\n":
                self.out("\r\n")
                self.run(self.line.strip())
                self.line = ""
            elif ch in "\x7f\b":
                if self.line:
                    self.line = self.line[:-1]
                    self.out("\b \b")
            elif ch == "\x03":
                self.out("^C\r\n")
                self.line = ""
                self.work_left = 0
                self.set_state("ready")
                self.prompt()
            elif ch == "\t":
                self.out("    ")
                self.line += "    "
            elif ch >= " ":
                self.line += ch
                self.out(ch)
            else:
                self.out(c("{d}^%s{0}" % chr(ord(ch) + 64)))

    def run(self, cmd):
        w = cmd.split(" ", 1)[0]
        if not cmd:
            pass
        elif w == "help":
            self.out("commands: help ls colors lorem work approve size clear wide\r\n")
        elif w == "ls":
            for n in ["src/", "docs/", "web/", "Cargo.toml", "README.md", "notes.txt"]:
                col = "{b}" if n.endswith("/") else "{0}"
                self.out(c(col + n + "{0}  "))
            self.out("\r\n")
        elif w == "colors":
            for i in range(16):
                self.out("\x1b[48;5;%dm  %2d  \x1b[0m" % (i, i) + ("\r\n" if i % 8 == 7 else ""))
            for i in range(16, 232, 6):
                self.out("\x1b[48;5;%dm \x1b[0m" % i)
            self.out("\r\n")
        elif w == "lorem":
            for n in range(60):
                self.out(c("{d}%3d{0} Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod.\r\n" % n))
        elif w == "wide":
            self.out(("=" * (self.cols - 1)) + "|\r\n")
            self.out("".join(str(i % 10) for i in range(self.cols)) + "\r\n")
        elif w == "size":
            self.out("%dx%d\r\n" % (self.cols, self.rows))
        elif w == "clear":
            self.out("\x1b[H\x1b[2J")
            self.hist = bytearray(b"\x1b[H\x1b[2J")
        elif w == "work":
            self.work_left = 8
            self.set_state("working")
            return
        elif w == "approve":
            ask_approval(self)
        else:
            self.out(c("{d}you typed:{0} %s\r\n" % cmd))
        self.prompt()

    def set_state(self, st):
        self.state = st
        dirty()

    def tick(self):
        if self.state == "working" and self.work_left > 0:
            self.work_left -= 1
            spin = "⠋⠙⠹⠸⠼⠴⠦⠧"[self.work_left % 8]
            self.out(c("{y}%s{0} Reading files {d}(%d left){0}\r\n" % (spin, self.work_left)))
            if self.work_left == 0:
                self.out(c("{g}✔ Done.{0}\r\n"))
                self.set_state("ready")
                self.prompt()


def acct(n):
    return next(a for a in ACCOUNTS if a["account"] == n)


TABS = []
NEXT_UID = [3760]


def new_tab(account, name, folder, **kw):
    NEXT_UID[0] += 1
    t = Tab(NEXT_UID[0], account, name, folder, **kw)
    TABS.append(t)
    return t


MOVED = {}


def relaunch(t, to):
    """A moved tab continues under a new id on the other account (as GodTerm does)."""
    nt = new_tab(to, t.name, t.folder, cols=t.cols, rows=t.rows)
    nt.state = "ready"
    TABS.remove(t)
    MOVED[str(t.uid)] = nt.uid
    dirty()
    return nt


def seed():
    now = int(time.time() * 1000)
    CHAT.extend([
        {"id": "h1", "role": "user", "text": "what did docs pass do last week?", "at": now - 8 * 86400000},
        {"id": "h2", "role": "assistant", "text": "It rewrote the web app docs and committed twice.", "at": now - 8 * 86400000 + 9000, "tab": "t3763", "tab_name": "docs pass"},
        {"id": "h3", "role": "user", "text": "is anything waiting for me?", "at": now - 86400000},
        {"id": "h4", "role": "assistant", "text": "It waits for an approval: `rm -rf build/`.", "at": now - 86400000 + 6000, "tab": "t3764", "tab_name": "api refactor"},
        {"id": "h5", "role": "assistant", "text": "The tab merged PR 67 and is idle now.", "at": now - 3600000, "tab": "t3762", "tab_name": "trading room"},
        {"id": "h6", "role": "assistant", "text": "Two tabs are working, nothing waits for you.", "at": now - 3500000},
        {"id": "h7", "role": "assistant", "text": "That tab was closed after it finished its Slack sweep.", "at": now - 3400000, "tab": "t99", "tab_name": "slack sweep"},
    ])
    new_tab(1, "web app", "~/godterm", cols=120, rows=36, pinned=True)
    new_tab(1, "trading room", "~/trading", cols=100, rows=30, state="working").work_left = 30
    TABS[-1].color = "sage"
    new_tab(1, "docs pass", "~/godterm/docs", cols=80, rows=24)
    new_tab(2, "api refactor", "~/varium/api", cols=132, rows=40, state="approval").color = "clay"
    new_tab(2, "landing page", "~/sites/landing", cols=90, rows=28)
    new_tab(3, "grok scratch", "~/scratch", cols=100, rows=30)
    new_tab(3, "data pipeline", "~/etl", cols=110, rows=32, state="background")
    new_tab(1, "old billing", "~/work/billing-old", cols=100, rows=30).lost = True
    new_tab(5, "orbit notes", "~/orbit", cols=100, rows=30)
    TABS[1].tick()
    TABS[0].avatar = store_avatar(DEMO_LOGO.encode())

AVATARS = {}
DEMO_LOGO = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" fill="#3d4a55"/><path d="M14 46L32 14l18 32z" fill="#c9a46a"/><circle cx="32" cy="38" r="6" fill="#3d4a55"/></svg>'


def store_avatar(b):
    ext = "png" if b[:4] == b"\x89PNG" else "svg" if b"<svg" in b[:400] else None
    if not ext or not b or len(b) > 512 * 1024:
        return None
    name = hashlib.sha256(b).hexdigest()[:16] + "." + ext
    AVATARS[name] = b
    return name


JOBS = [
    {"id": "j1", "name": "morning brief", "schedule": "0 8 * * 1-5", "status": "active", "tab": "docs pass", "next": "in 14 h", "last": "ok"},
    {"id": "j2", "name": "deps check", "schedule": "every 6 hours", "status": "paused", "tab": "web app", "next": None, "last": "failed"},
]
LOOPS = [{"job": "L7", "tab": "t3762", "cadence": "every 10m", "prompt": "Check the order book and report anything unusual.", "next": "in 4m"}]
CLOSED = [{"index": 0, "tab": "old experiment", "account": 1, "cwd": "~/exp", "loops": 0}]
APPROVALS = {}
ANSWERS = []
ARCHIVED0 = []
SPK = {"muted": False, "typed": False, "vol": 100, "level": "normal"}
MODES = {"memory_saver": False, "privacy": False, "voice": "push"}
DIRECT = {"uid": None, "follow": False, "seq": 0}
CHAT = []
GLOBAL_CHAT = []
TABCONV = {"uid": None, "hist": {}}
BUSY = [False]
SEQ = [0]
STATE_DIRTY = [False]


def modes_line():
    return "Modes: memory saver %s, privacy %s, voice %s" % ("on" if MODES["memory_saver"] else "off", "on" if MODES["privacy"] else "off", MODES["voice"])


def can_direct(t):
    return t.state != "ended" and not getattr(t, "lost", None)


def set_direct(uid):
    t = next((x for x in TABS if x.uid == uid), None)
    if uid is not None and (t is None or not can_direct(t)):
        return
    DIRECT["uid"] = uid
    DIRECT["seq"] += 1
    dirty()


def follow_later(uid):
    DIRECT["seq"] += 1
    seq = DIRECT["seq"]

    def go():
        with LOCK:
            if DIRECT["seq"] == seq and DIRECT["follow"] and DIRECT["uid"] not in (None, uid):
                set_direct(uid)
    threading.Timer(0.7, go).start()


def state():
    n = len(TABS)
    direct = next((x for x in TABS if x.uid == DIRECT["uid"]), None)
    for a in ACCOUNTS:
        a["tabs"] = sum(1 for t in TABS if t.account == a["account"])
    return {
        "accounts": ACCOUNTS, "moved": MOVED, "tabs": [t.json(i + 1, n) for i, t in enumerate(TABS)],
        "jobs": {"count": len(JOBS), "active": sum(j["status"] == "active" for j in JOBS), "next": "morning brief in 14 h", "jobs": JOBS},
        "loops": LOOPS, "closed": CLOSED, "modes": modes_line(), "pending_confirmations": [],
        "mode_flags": {"direct": direct.name if direct else None, "direct_tab": direct.uid if direct else None, "brainstorm": False},
        "voice": {"mode": MODES["voice"], "sample_rate": 24000, "speaker_muted": SPK["muted"], "typed_spoken": SPK["typed"], "volume_pct": SPK["vol"], "talk_level": SPK["level"],
                  "direct_follow": DIRECT["follow"]},
        "approvals": [public(a) for a in APPROVALS.values()],
        "assistant": {"on": True, "busy": BUSY[0], "provider": "claude", "tab_conv": tabconv_json()},
        "archived": archived_state(),
        "tab_avatars": True,
        "embedded_browser": True,
        "embedded_open": sorted(mock_ebv.OPEN),
        "claude_desktop": True,
    }


def dirty():
    STATE_DIRTY[0] = True


def tabconv_json():
    uid = TABCONV["uid"]
    t = next((x for x in TABS if x.uid == uid), None)
    if t is None:
        return None
    return {"id": "t%d" % t.uid, "name": t.name, "harness": {"grok": "Grok", "antigravity": "Antigravity CLI"}.get(acct(t.account)["harness"], "Claude Code"),
            "account": acct(t.account)["label"], "model": t.model, "state": t.state}


def open_tabconv(t):
    if TABCONV["uid"] is None:
        GLOBAL_CHAT[:] = CHAT
    else:
        TABCONV["hist"][TABCONV["uid"]] = list(CHAT)
    TABCONV["uid"] = t.uid
    CHAT[:] = TABCONV["hist"].get(t.uid) or []
    CHAT.append({"id": "n%d" % int(time.time() * 1000), "role": "note", "text": "Talking with %s. Everything here is about this tab." % t.name, "at": int(time.time() * 1000)})
    broadcast({"t": "assistant_reset", "messages": CHAT[-60:]})
    dirty()


def close_tabconv():
    uid = TABCONV["uid"]
    if uid is None:
        return
    TABCONV["hist"][uid] = list(CHAT)
    TABCONV["uid"] = None
    CHAT[:] = GLOBAL_CHAT
    CHAT.append({"id": "n%d" % int(time.time() * 1000), "role": "note", "text": "Back to the assistant (the conversation is kept)", "at": int(time.time() * 1000)})
    broadcast({"t": "assistant_reset", "messages": CHAT[-60:]})
    dirty()


def tabconv_reply(t, text):
    low = text.lower()
    tid = "t%d" % t.uid
    if any(w in low for w in ("stop", "cancel", "do it now", "right away")):
        chat_msg("tool", json.dumps({"tool": "press_key", "args": {"tab": tid, "key": "escape"}, "status": "ok"}))
        chat_msg("tool", json.dumps({"tool": "send_prompt", "args": {"tab": tid, "text": text, "mode": "queue"}, "status": "ok"}))
        return "I stopped %s and sent it your instruction right away." % t.name
    if t.state == "approval" and any(w in low for w in ("yes", "approve", "allow", "go ahead")):
        chat_msg("tool", json.dumps({"tool": "answer_prompt", "args": {"tab": tid, "choice": "yes"}, "status": "ok"}))
        return "Approved. %s carries on with the command." % t.name
    if any(w in low for w in ("doing", "progress", "how long", "why", "status", "what")):
        if t.state == "approval":
            return "%s is stopped at a permission prompt: it wants to run `rm -rf build/`. Say yes to allow it, or no." % t.name
        if t.state == "working":
            return "%s is working: it is reading the order book files and has about thirty steps left. Nothing needs you yet." % t.name
        return "%s is ready. Its last message said the tests pass and it committed." % t.name
    chat_msg("tool", json.dumps({"tool": "send_prompt", "args": {"tab": tid, "text": text, "mode": "queue"}, "status": "queued"}))
    chat_msg("note", "Prompt to %s: queued" % tid)
    return "I queued that for %s behind its current work." % t.name



class Client:
    def __init__(self, sock):
        self.sock, self.wlock, self.subs = sock, threading.Lock(), set()
        self.audio_bytes = 0
        self.audio_nonzero = 0
        self.alive = True

    def frame(self, op, payload):
        n = len(payload)
        if n < 126:
            head = struct.pack("!BB", 0x80 | op, n)
        elif n < 65536:
            head = struct.pack("!BBH", 0x80 | op, 126, n)
        else:
            head = struct.pack("!BBQ", 0x80 | op, 127, n)
        try:
            with self.wlock:
                self.sock.sendall(head + payload)
        except OSError:
            self.alive = False

    def send(self, obj):
        self.frame(1, json.dumps(obj).encode())

    def bin(self, kind, uid, payload):
        self.frame(2, struct.pack("!BI", kind, uid) + payload)


def recv_exact(sock, n):
    buf = b""
    while len(buf) < n:
        chunk = sock.recv(n - len(buf))
        if not chunk:
            raise ConnectionError
        buf += chunk
    return buf


def read_message(sock):
    data, first_op = b"", None
    while True:
        b1, b2 = recv_exact(sock, 2)
        fin, op = b1 & 0x80, b1 & 0x0F
        n = b2 & 0x7F
        if n == 126:
            n = struct.unpack("!H", recv_exact(sock, 2))[0]
        elif n == 127:
            n = struct.unpack("!Q", recv_exact(sock, 8))[0]
        mask = recv_exact(sock, 4) if b2 & 0x80 else b"\0\0\0\0"
        p = bytearray(recv_exact(sock, n))
        for i in range(n):
            p[i] ^= mask[i % 4]
        if op >= 8:
            return op, bytes(p)
        if first_op is None:
            first_op = op
        data += p
        if fin:
            return first_op, data


def broadcast_bin(kind, uid, b):
    for cl in list(CLIENTS):
        if uid in cl.subs:
            cl.bin(kind, uid, b)


def broadcast(obj):
    for cl in list(CLIENTS):
        cl.send(obj)


def find(tab):
    if isinstance(tab, list):
        tab = tab[0] if tab else None
    if tab is None:
        return None
    u = int(str(tab).lstrip("t")) if str(tab).lstrip("t").isdigit() else None
    return next((t for t in TABS if t.uid == u or t.name == tab), None)


def ask_approval(tab):
    aid = "tab:%d" % tab.uid
    q = "Bash(rm -rf build/ && cargo build --release)"
    APPROVALS[aid] = {"id": aid, "kind": "tab", "tab": tab.uid, "name": tab.name, "question": q, "choices": ["yes", "always", "no"], "tab_ref": tab}
    tab.set_state("approval")
    broadcast({"t": "approval", **public(APPROVALS[aid])})


JOBASK_N = [0]


def ask_job(tab, tool="create_job"):
    JOBASK_N[0] += 1
    aid = "tabask:%08x" % (0xa11ce000 + JOBASK_N[0])
    name = tab.name if tab else "a closed tab"
    what = {"create_job": "create job", "update_job": "change job", "delete_job": "delete job", "adopt_loop": "keep loop as job"}.get(tool, "change jobs")
    q = ('The agent in the "%s" tab asks: Create the job "nightly dependency audit" for this tab, every day at 02:30, '
         'with the prompt "Run the dependency audit, open an issue for anything high or critical, and summarise what changed since yesterday"?' % name)
    now = int(time.time())
    APPROVALS[aid] = {"id": aid, "kind": "tabjob", "tab": tab.uid if tab else None, "name": tab.name if tab else None, "tool": tool, "what": what,
                      "question": q, "choices": ["yes", "no"], "asked_at": now - 180, "expires_at": now + 3420, "tab_ref": tab}
    dirty()
    broadcast({"t": "approval", **public(APPROVALS[aid])})
    return aid


def public(a):
    return {k: v for k, v in a.items() if k != "tab_ref"}


KITCHEN = """# What the tabs are doing

## Alpha
| Tab | State | Window left |
|:----|:-----:|------------:|
| web app | ready | 55% |
| trading room | working | 55% |
| api refactor | **approval** | 18% |

### Next steps
1. Approve `rm -rf build/` in api refactor, or say no
2. Let trading room finish (about 30 s)
   - it reads `src/book.rs`
   - then it writes the report
- [x] docs pass is done
- [ ] landing page has not started

> api refactor asked: *Bash(rm -rf build/ && cargo build --release)*

```rust
fn main() {
    println!("a long line that goes on and on to show the horizontal scroll in a fenced block, with no wrap");
}
```

A long URL: https://example.com/a/very/long/path/that/should/wrap/or/break/nicely/without/widening/the/panel?x=1&y=2 and a long word Pneumonoultramicroscopicsilicovolcanoconiosisvery_long_identifier_name_here_too.

---

See [the web app docs](https://github.com/varium/godterm) for more."""


def chat_msg(role, text, **kw):
    SEQ[0] += 1
    m = {"id": "m%d" % SEQ[0], "role": role, "text": text, "at": int(time.time() * 1000), **kw}
    CHAT.append(m)
    broadcast({"t": "assistant", "done": True, **m})
    return m


def stream_reply(cl, text):
    """The fake assistant: streams a reply as GodTerm does (the whole text
    so far each time, an empty live at the end, then the numbered
    message). `/md` answers with every markdown shape; "tell"/"ask" and a
    tab's name acts like a turn with a tool call (a preamble, the chip,
    the delivery note); `/event` is one of GodTerm's own turns (its note
    and chip hidden, its reply shown); `/err` fails; `/slow` thinks for
    four seconds first."""
    low = text.lower()
    BUSY[0] = True
    dirty()
    time.sleep(4 if low.startswith("/slow") else 0.7)
    if low.startswith("/many"):
        for i in range(600):
            chat_msg("assistant", "Reply %d of 600: a short line to fill the log." % (i + 1))
        BUSY[0] = False
        dirty()
        return
    if low.startswith("/err"):
        broadcast({"t": "error", "error": "the assistant is not running: no account is logged in"})
        BUSY[0] = False
        dirty()
        return
    t = next((x for x in TABS if x.name in low), TABS[1])
    bound = next((x for x in TABS if x.uid == TABCONV["uid"]), None)
    if bound and not low.startswith(("/md", "/event")):
        body = tabconv_reply(bound, text)
    elif low.startswith("/event"):
        chat_msg("note", "(events: t%d finished)" % t.uid, hidden=True)
        chat_msg("tool", json.dumps({"tool": "read_tab", "args": {"tab": "t%d" % t.uid, "lines": 40}, "status": "ok"}), hidden=True)
        body = "**%s** finished: the tests pass (42 of 42) and it committed `fix: order book depth`. Nothing waits for you there." % t.name
    elif low.startswith("/md"):
        body = KITCHEN
    elif "tell" in low or "ask" in low:
        chat_msg("preamble", "Sending that to %s." % t.name)
        time.sleep(0.4)
        chat_msg("tool", json.dumps({"tool": "send_prompt", "args": {"tab": "t%d" % t.uid, "text": text, "expect_reply": True}, "status": "ok"}))
        chat_msg("note", "Prompt to t%d: delivered" % t.uid)
        time.sleep(0.5)
        body = "Asked %s. I'll tell you when it answers; it may take a minute while it checks." % t.name
    elif "fail" in low:
        chat_msg("tool", json.dumps({"tool": "press_key", "args": {"tab": "t%d" % t.uid, "key": "enter"}, "status": "error: the tab is not running"}))
        chat_msg("tool", json.dumps({"tool": "press_key", "args": {"tab": "t%d" % t.uid, "key": "enter"}, "status": "error: the tab is not running"}))
        body = "%s is not running, so the key did not go through. Reopen it?" % t.name
    else:
        body = ("Here is what I see across your tabs:\n\n"
                "- **trading room** is working (reading files)\n"
                "- **api refactor** waits for an approval: `rm -rf build/`\n"
                "- Bravo has **18%%** of its 5 hour window left\n\n"
                "You said: _%s_\n\n```sh\ngodterm web-url\n```\nAnything else?" % text)
    words = body.split(" ")
    acc = ""
    for i, w in enumerate(words):
        acc += ("" if i == 0 else " ") + w
        broadcast({"t": "assistant", "id": "live", "role": "assistant", "text": acc, "done": False})
        time.sleep(0.01 if low.startswith("/md") else 0.03)
    broadcast({"t": "assistant", "id": "live", "role": "assistant", "text": "", "done": True})
    chat_msg("assistant", acc)
    BUSY[0] = False
    dirty()


def clip(level, secs=0.2):
    """A 24 kHz PCM16 clip at a constant level: its first and last
    samples are not zero (a click without a fade)."""
    buf = io.BytesIO()
    with wave.open(buf, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(24000)
        w.writeframes(struct.pack("<h", level) * int(24000 * secs))
    return buf.getvalue()


def beep():
    buf = io.BytesIO()
    with wave.open(buf, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(24000)
        w.writeframes(b"".join(struct.pack("<h", int(6000 * math.sin(2 * math.pi * 520 * i / 24000) * min(1, (7200 - i) / 800))) for i in range(7200)))
    return buf.getvalue()



def make_sessions():
    r = random.Random(42)
    words = ["refactor", "api", "landing", "trading", "bot", "docs", "voice", "tests", "deploy", "varium", "pipeline", "auth", "web", "ui", "grid", "icons", "cache", "billing"]
    projects = ["~/godterm", "~/varium/api", "~/sites/landing", "~/trading", "~/etl", "~/scratch", "~", "~/mobile/app", "~/fotmesh"]
    out = []
    now = time.time()
    for i in range(200):
        h = "grok" if r.random() < 0.2 else "claude"
        src = 3 if h == "grok" and r.random() < 0.7 else ("main" if r.random() < 0.15 else r.choice([1, 2, 4]))
        age = r.random() ** 2 * 60 * 86400
        title = " ".join(r.sample(words, r.randint(2, 4))).title()
        msgs = r.randint(2, 900)
        out.append({"id": "%08x-%04x" % (r.getrandbits(32), i), "harness": h, "source": src, "project": r.choice(projects), "title": title,
                    "first_prompt": "Please " + " ".join(r.sample(words, 5)), "modified": now - age, "created": now - age - r.random() * 5 * 86400,
                    "messages": msgs, "tokens": {"new_input": msgs * r.randint(200, 2000), "output": msgs * r.randint(50, 400), "largest_context": r.randint(10, 190) * 1000},
                    "subagents": r.choice([None, None, None, 1, 3]), "live": age < 600})
    for i, (h, src, proj, title) in enumerate([
            ("claude", 2, "~/work/acme-api", "Acme API login refactor"), ("grok", 3, "~/work/acme-web", "Acme web landing page"),
            ("codex", "codex 1", "~/work/acme-api", "Fix the acme billing export"), ("cursor", "~/.cursor", "~/work/acme-web", "Add a dark theme to acme web"),
            ("claude", "main", "~/work/acme-infra", "Acme infra terraform plan")]):
        age = (i + 1) * 5 * 3600
        out.append({"id": "acme%04d-0000-4000-8000-%012d" % (i, i), "harness": h, "source": src, "project": proj, "title": title,
                    "first_prompt": "Please look at " + title.lower(), "modified": now - age, "created": now - age - 3600, "messages": 20 + i,
                    "tokens": {"new_input": 9000, "output": 3000, "largest_context": 40000}, "subagents": None, "live": False})
    for i, (src, proj, title, plain) in enumerate([
            (5, "~/work/acme-api", "Gravity checks the acme api", False),
            ("Antigravity (plain terminal)", "~/work/acme-import", "Acme importer tidy up", True),
            ("Antigravity (plain terminal)", "~/work/acme-web", "Plain terminal acme web notes", True)]):
        age = (i + 2) * 7 * 3600
        d = {"id": "agy0%04d-0000-4000-8000-%012d" % (i, i), "harness": "antigravity", "source": src, "project": proj, "title": title,
             "first_prompt": "Please look at " + title.lower(), "modified": now - age, "created": now - age - 3600, "messages": 6 + i,
             "tokens": {"new_input": 4000, "output": 900, "largest_context": 20000}, "subagents": None, "live": False}
        if plain:
            d["plain_terminal"] = True
        out.append(d)
    return out


SESSIONS = make_sessions()
OPENED = []


def from_source(s, want):
    if str(want) == "main":
        return s["source"] == "main" or bool(s.get("plain_terminal"))
    return str(s["source"]) == str(want)

ARCHIVED = [{"id": "arch%02d" % i, "name": n, "account": acc, "account_label": "Account %d" % acc, "provider": "claude", "folder": f,
             "session": None, "model": None, "pinned": False, "group": None, "loops": 0, "idle_hours_when_archived": 30,
             "last_active": "%d days ago" % (i + 2), "archived": "%d days ago" % (i + 1), "by": "user"}
            for i, (n, acc, f) in enumerate([("acme dashboard", 1, "~/work/acme-dash"), ("acme mobile", 2, "~/work/acme-mobile"),
                                             ("old trading bot", 1, "~/trading"), ("acme docs", 4, "~/work/acme-docs"),
                                             ("acme search", 1, "~/work/acme-search"), ("acme ops", 2, "~/work/acme-ops"),
                                             ("acme mail", 1, "~/work/acme-mail")])]


def archived_state():
    return {"count": len(ARCHIVED), "recent": ARCHIVED[:8]}


def rel(t):
    s = int(time.time() - t)
    return "%d s ago" % s if s < 60 else "%d min ago" % (s // 60) if s < 3600 else "%d h ago" % (s // 3600) if s < 86400 else "%d days ago" % (s // 86400)


def sessions_tool(a):
    rows = SESSIONS
    text = (a.get("text") or "").lower().split()
    if text:
        rows = [s for s in rows if all(w in (s["title"] + " " + s["first_prompt"] + " " + s["project"]).lower() for w in text)]
    if a.get("harness") not in (None, "", "all"):
        rows = [s for s in rows if s["harness"] == a["harness"]]
    if a.get("source") not in (None, "", "all"):
        rows = [s for s in rows if from_source(s, a["source"])]
    if a.get("project"):
        rows = [s for s in rows if a["project"].lower() in s["project"].lower()]
    if a.get("state") == "active":
        rows = [s for s in rows if s["live"]]
    elif a.get("state") == "recent":
        rows = [s for s in rows if time.time() - s["modified"] < 3 * 86400]
    since = {"today": 1, "yesterday": 2, "3 days": 3, "last week": 7, "30 days": 30}.get(a.get("since") or "")
    if since:
        rows = [s for s in rows if time.time() - s["modified"] < since * 86400]
    key = a.get("sort") or "modified"
    keys = {"modified": lambda s: -s["modified"], "created": lambda s: -s["created"], "messages": lambda s: -s["messages"],
            "tokens": lambda s: -(s["tokens"]["new_input"] + s["tokens"]["output"]), "context": lambda s: -s["tokens"]["largest_context"],
            "project": lambda s: s["project"], "source": lambda s: str(s["source"]), "title": lambda s: s["title"], "oldest": lambda s: s["modified"]}
    rows = sorted(rows, key=keys.get(key, keys["modified"]), reverse=bool(a.get("reverse")))
    lim = int(a.get("limit") or 30)
    shown = [{**{k: v for k, v in s.items() if k not in ("modified", "created")}, "last_activity": rel(s["modified"])} for s in rows[:lim]]
    return {"sessions": shown, "matched": len(rows), "shown": len(shown), "say": "%d sessions." % len(rows),
            "harnesses": [h for h in ("claude", "grok", "codex", "cursor", "antigravity", "opencode") if any(s["harness"] == h for s in SESSIONS) or any(x["harness"] == h for x in ACCOUNTS)],
            "plain_antigravity": sum(1 for s in SESSIONS if s.get("plain_terminal"))}



def lost_tool(a):
    open_ids = {getattr(x, "session", None) for x in TABS}
    rows = [s for s in SESSIONS if s["id"] not in open_ids]
    text = (a.get("query") or "").lower().split()
    if text:
        rows = [s for s in rows if all(w in (s["title"] + " " + s["first_prompt"] + " " + s["project"]).lower() for w in text)]
    if a.get("harness") not in (None, "", "all"):
        rows = [s for s in rows if s["harness"] == a["harness"]]
    if a.get("account") not in (None, "", "all"):
        rows = [s for s in rows if from_source(s, a["account"])]
    rows = sorted(rows, key=lambda s: -s["modified"])
    off, lim = int(a.get("offset") or 0), int(a.get("limit") or 30)
    out = []
    for i, s in enumerate(rows[off:off + lim]):
        n = s["source"] if isinstance(s["source"], int) else None
        d = {k: v for k, v in s.items() if k not in ("modified", "created", "live", "source")}
        d.update({"session_id": s["id"], "folder": s["project"], "account": n, "account_label": ("Account %d" % n) if n else s["source"] if s.get("plain_terminal") else "Main",
                  "last_activity": rel(s["modified"]), "running": (off + i) % 7 == 1})
        if (off + i) % 5 == 2:
            d["closed_tab"] = {"name": "old tab", "at": "2026-11-10 09:12"}
        out.append(d)
    return {"sessions": out, "matched": len(rows), "shown": len(out), "offset": off, "indexing": False, "say": "%d outside GodTerm." % len(rows)}


CONFIRM = {}
LAST_PROMPT = {}


def needs(name, args, question):
    tok = "c%d" % RNG.randrange(10**6)
    CONFIRM[tok] = (name, args)
    return {"ok": False, "needs_confirmation": True, "token": tok, "question": question}


def tool(name, a):
    if a.get("confirm_token"):
        says = a.get("_says")
        name2, a = CONFIRM.pop(a["confirm_token"], (None, None))
        if name2 is None:
            return {"ok": False, "error": "that confirmation expired"}
        if (says or "").strip().lower() in ("no", "cancel"):
            return {"ok": True, "result": {"say": "Cancelled."}}
        a = {**a, "_confirmed": True}
    r = mock_sync.tool(name, a, needs, TABS)
    if r is not None:
        return r
    r = mock_routes.tool(name, a, find, dirty)
    if r is not None:
        return r
    t = find(a.get("tab"))
    if name == "list_settings":
        if not a.get("section"):
            return {"ok": True, "result": {"sections": ["Voice and Audio"]}}
        mk = lambda k, l, v, kind, g: {"key": k, "label": l, "value": v, "kind": kind, "help": "", "group": g}
        return {"ok": True, "result": {"settings": [
            mk("voice.tts_engine", "Voice engine", "kokoro", {"one of": ["kokoro", "say", "grok", "off"]}, "Talk back"),
            mk("voice.tts_speed", "Speed", "1.0", "number", "Talk back"),
            mk("voice.talk_level", "How much is said", SPK["level"], {"one of": ["brief", "normal", "detailed"]}, "Talk back behavior"),
            mk("voice.direct_follow", "Direct mode follows the active tab", "on" if DIRECT["follow"] else "off", "on/off", "Listening"),
            mk("voice.mode", "Mode", "push", {"one of": ["push", "wake"]}, "Listening"),
            mk("voice.wake_words", "Wake words", "hey god", "text", "Listening"),
            mk("voice.engine", "Recognizer", "whisper", {"one of": ["auto", "apple", "whisper", "grok"]}, "Speech recognition"),
            mk("voice.language", "Language", "en", "text", "Speech recognition"),
            mk("voice.debug_save_audio", "Save last 20 utterances", "off", "on/off", "Advanced and debugging"),
        ]}}
    if name == "speaker":
        if "muted" in a:
            SPK["muted"] = bool(a["muted"])
        if "volume" in a:
            SPK["vol"] = int(a["volume"])
        STATE_DIRTY[0] = True
        if "speak_typed" in a:
            SPK["typed"] = bool(a["speak_typed"])
        if "talk_level" in a:
            if a["talk_level"] not in ("brief", "normal", "detailed"):
                return {"ok": False, "error": "talk_level: brief, normal or detailed"}
            SPK["level"] = a["talk_level"]
        return {"ok": True, "result": {"say": "ok"}}
    if name == "sessions":
        return {"ok": True, "result": sessions_tool(a)}
    if name == "list_lost_sessions":
        return {"ok": True, "result": lost_tool(a)}
    if name == "list_archived":
        words = (a.get("text") or a.get("name") or "").lower().split()
        rows = [r for r in ARCHIVED if all(w in (r["name"] + " " + r["folder"] + " " + r["account_label"]).lower() for w in words)]
        lim = int(a.get("limit") or 30)
        return {"ok": True, "result": {"archived": rows[:lim], "total": len(rows), "say": "%d archived." % len(rows)}}
    if name == "restore_archived":
        r = next((r for r in ARCHIVED if r["id"] == a.get("id")), None)
        if not r:
            return {"ok": False, "error": "%s is not in the archive" % a.get("id")}
        ARCHIVED.remove(r)
        nt = new_tab(r["account"], r["name"], r["folder"], cols=100, rows=30)
        dirty()
        return {"ok": True, "result": {"restored": 1, "tabs": [{"id": r["id"], "name": r["name"], "tab": "t%d" % nt.uid}], "say": "Restored 1 conversation."}}
    if name in ("open_tab", "open_session", "take_over_session", "reopen_tab", "reopen_closed"):
        if name == "open_session":
            OPENED.append({k: v for k, v in a.items() if not k.startswith("_")})
            plain = next((s for s in SESSIONS if s["id"] == a.get("id") and s.get("plain_terminal")), None)
            if plain and not a.get("copy"):
                return {"ok": False, "needs_confirmation": "Copy this conversation, made with agy in a plain terminal, into Gravity and resume it there? Gravity keeps its own conversations; the original stays where it is.",
                        "args": {"id": plain["id"], "harness": "antigravity", "account": 5, "copy": True}}
        acc = int(a.get("account") or 1)
        nm = a.get("name") or (a.get("dir") or "").rsplit("/", 1)[-1] or ("session " + str(a.get("id", ""))[:6]) or "new tab"
        nt = new_tab(acc, nm, a.get("dir") or "~/" + nm.replace(" ", "-"), cols=100, rows=30)
        dirty()
        return {"ok": True, "result": {"tab": "t%d" % nt.uid, "say": "Opened %s on %s." % (nm, acct(acc)["label"])}}
    if name == "close_tabs" and t:
        if (t.pinned or t.state == "working") and not a.get("_confirmed"):
            return needs(name, a, "Close %s? It is %s." % (t.name, "pinned" if t.pinned else "working"))
        TABS.remove(t)
        CLOSED.insert(0, {"index": 0, "tab": t.name, "account": t.account, "cwd": t.folder, "loops": 0})
        for i, x in enumerate(CLOSED):
            x["index"] = i
        dirty()
        return {"ok": True, "result": {"say": "Closed %s." % t.name}}
    if name == "archive_tabs" and t and a.get("dry_run"):
        why = {"working": "it is working", "approval": "it is waiting for your approval", "background": "it is busy: work still runs in the background"}.get(t.state)
        return {"ok": True, "result": {"dry_run": True, "would_archive": [] if why else [{"tab": "t%d" % t.uid, "name": t.name}],
                                       "skipped": [{"tab": "t%d" % t.uid, "name": t.name, "reason": why}] if why else [], "say": "dry run"}}
    if name == "archive_tabs" and t:
        if t.state in ("working", "background", "approval") and not a.get("force"):
            return {"ok": False, "error": "%s is busy; force=true archives it anyway." % t.name}
        TABS.remove(t)
        ARCHIVED.insert(0, {"id": "arch%d" % t.uid, "name": t.name, "account": t.account, "account_label": acct(t.account)["label"], "provider": "claude",
                            "folder": getattr(t, "folder", ""), "session": None, "last_active": "just now", "archived": "just now", "by": "user"})
        dirty()
        return {"ok": True, "result": {"say": "Archived 1 tab.", "archived": 1, "tabs": [{"id": "arch%d" % t.uid, "name": t.name}]}}
    if name == "send_prompt" and t:
        busy = t.state in ("working", "approval")
        mode = a.get("mode") or "auto"
        text = a.get("text") or ""
        t.out(c("\r\n{d}[prompt via send_prompt, mode %s]{0} %s\r\n" % (mode, text.splitlines()[0][:120] if text else "")))
        LAST_PROMPT["t%d" % t.uid] = {"text": text, "mode": mode, "expect_reply": a.get("expect_reply")}
        if not busy:
            t.work_left = 4
            t.set_state("working")
        d = {"id": RNG.randrange(10**6), "tab": "t%d" % t.uid, "status": "queued" if busy else "delivered",
             "state": "received" if busy else "started", "mode": "queue" if busy or mode == "queue" else "direct"}
        say = ("%s is busy: queued behind its current work." if busy else "Sent to %s.") % t.name
        return {"ok": True, "result": {"say": say, "prompt": d, "deliveries": [d], "state": t.state, "failed": [], "will_report": False}}
    if name == "relink_conversation" and find(a.get("id")):
        t = find(a.get("id"))
        sid = "0199aaaa-%04x-7ccc-8ddd-eeeeeeeeeeee" % t.uid
        path = (a.get("path") or "").strip()
        known = ["~/work/billing", "~/godterm", "~/varium/api", "~/sites/landing", "~/trading", "~/etl", "~/scratch"]
        matches = [{"folder": "~/work/billing-old", "folder_exists": False, "stored_at": "~/.claude/projects/-Users-me-work-billing-old/%s.jsonl" % sid},
                   {"folder": "~/work/billing", "folder_exists": True, "stored_at": "~/.claude/projects/-Users-me-work-billing/%s.jsonl" % sid}]
        if not path:
            return {"ok": True, "result": {"tab": "t%d" % t.uid, "conversation": sid, "harness": "claude", "folder": t.folder, "matches": matches,
                                           "known_folders": known, "say": "The conversation is stored under 2 folders."}}
        if not path.startswith(("~", "/")):
            return {"ok": False, "error": "%s is not a full path (start it with / or ~)" % path}
        if path.endswith("nope"):
            return {"ok": False, "error": "%s does not exist" % path}
        if path.endswith("empty") and not a.get("fresh"):
            return {"ok": True, "result": {"not_found": True, "say": "No conversation 0199aaaa exists on this account, under any folder. A new conversation can start in %s." % path}}
        if path.endswith("billing-copy") and not a.get("copy") and not a.get("fresh"):
            return {"ok": True, "result": {"needs_copy": True, "from": "~/work/billing", "to": path,
                                           "say": "The conversation is stored under ~/work/billing, not under %s. Copying it makes it resume there; the original stays where it is. Copy it?" % path}}
        t.lost = False
        t.folder = path
        dirty()
        return {"ok": True, "result": {"relinked": True, "say": "'%s' now points at %s and resumes its conversation." % (t.name, path)}}
    if name == "rename_tab" and t:
        t.name = a.get("name") or t.name
        dirty()
        return {"ok": True, "result": {"say": "Renamed to %s." % t.name}}
    if name == "duplicate_tab" and t:
        to = int(a.get("to_account") or a.get("to") or t.account)
        nm = (a.get("name") or "").strip() or ("%s (copy)" % t.name)
        nt = new_tab(to, nm, t.folder, cols=t.cols, rows=t.rows)
        dirty()
        tid = "t%d" % nt.uid
        return {"ok": True, "result": {"id": tid, "tab": tid, "new_tab": tid, "from": "t%d" % t.uid, "name": nt.name, "account": to, "to": acct(to)["label"], "same_account": to == t.account, "say": "Duplicated '%s' as '%s'." % (t.name, nt.name)}}
    if name == "move_tab" and t:
        to = int(a.get("to") or 1)
        if a.get("copy"):
            nt = new_tab(to, t.name, t.folder, cols=t.cols, rows=t.rows)
            dirty()
            return {"ok": True, "result": {"say": "Duplicated to %s." % acct(to)["label"], "tabs": ["t%d" % nt.uid]}}
        if t.state in ("working", "background"):
            why = "2 subagents running"
            return {"ok": True, "result": {"say": "%s is busy (%s); it moves when that ends. Move now stops it and moves at once." % (t.name, why),
                    "moved": [], "after_current_work": ["t%d" % t.uid], "waiting_for": [{"tab": "t%d" % t.uid, "name": t.name, "why": why}]}}
        nt = relaunch(t, to)
        return {"ok": True, "result": {"say": "Moved %s to %s." % (t.name, acct(to)["label"]), "moved": [{"from": "t%d" % t.uid, "now": "t%d" % nt.uid}]}}
    if name == "move_now" and t:
        to = int(a.get("to") or 1)
        busy = t.state in ("working", "background")
        if not a.get("_confirmed"):
            return needs(name, a, "Move %s to %s now?%s" % (t.name, acct(to)["label"], " This stops what runs in %s: 2 subagents running." % t.name if busy else ""))
        nt = relaunch(t, to)
        return {"ok": True, "result": {"say": "Moved %s to %s; what ran in it was stopped." % (t.name, acct(nt.account)["label"]), "moved": [{"from": "t%d" % t.uid, "now": "t%d" % nt.uid}]}}
    if name == "copy_session":
        return {"ok": True, "result": {"say": "Copied the session to %s." % acct(int(a.get("account") or 1))["label"]}}
    if name in ("pin_tab", "unpin_tab") and t:
        t.pinned = name == "pin_tab"
        dirty()
        return {"ok": True, "result": {"say": ("Pinned " if t.pinned else "Unpinned ") + t.name}}
    if name == "set_tab_color" and t:
        t.color = None if a.get("color") == "default" else a.get("color")
        dirty()
        return {"ok": True, "result": {"say": "Color set."}}
    if name == "set_tab_avatar" and t:
        if a.get("clear"):
            t.avatar = None
        elif a.get("regenerate"):
            t.avatar = "gen:%d" % random.randint(1, 99999)
        elif a.get("from_project"):
            t.avatar = store_avatar(DEMO_LOGO.encode())
        elif a.get("data"):
            raw = base64.b64decode(str(a["data"]).split("base64,")[-1])
            nm = store_avatar(raw)
            if not nm:
                return {"ok": False, "error": "the avatar must be a PNG, JPEG, GIF, WebP or plain SVG image under 512 KB"}
            t.avatar = nm
        else:
            return {"ok": False, "error": "give from_project, path, regenerate or clear"}
        dirty()
        return {"ok": True, "result": {"avatar": t.avatar, "say": "Avatar updated."}}
    if name == "group_tabs" and t:
        t.group = a.get("group")
        dirty()
        return {"ok": True, "result": {"say": "Grouped as %s." % t.group}}
    if name == "ungroup":
        for x in TABS:
            if x.group == a.get("group"):
                x.group = None
        dirty()
        return {"ok": True, "result": {"say": "Ungrouped."}}
    if name == "set_tab_model" and t:
        t.model = a.get("model")
        dirty()
        return {"ok": True, "result": {"say": "%s now uses %s." % (t.name, t.model), "status": "applied"}}
    if name == "press_key" and t:
        if t.state == "working" and a.get("key") in ("escape", "ctrl_c") and not a.get("_confirmed"):
            return needs(name, a, "Interrupt %s? It is working." % t.name)
        t.key(b"\x1b" if a.get("key") == "escape" else b"\x03" if a.get("key") == "ctrl_c" else b"\r")
        return {"ok": True, "result": {"say": "Pressed %s in %s." % (a.get("key"), t.name)}}
    if name == "tab_chat":
        if a.get("off"):
            close_tabconv()
            return {"ok": True, "result": {"say": "Back to the assistant."}}
        if not t:
            return {"ok": False, "error": "no such tab"}
        open_tabconv(t)
        return {"ok": True, "result": {"tab": "t%d" % t.uid, "say": "Talking with %s." % t.name}}
    if name == "open_desktop":
        return {"ok": True, "result": {"say": "GodTerm desktop is at the front (mock)."}}
    if name == "open_in_claude_desktop":
        return {"ok": True, "result": {"say": "Opened in Claude Desktop (mock)."}}
    if name == "open_folder":
        return {"ok": True, "result": {"opened": (t.folder if t else "/tmp"), "say": "Opened folder (mock)."}}
    if name in ("talk_to_tab", "open_path", "show_tab_loops"):
        return {"ok": True, "result": {"say": "Done (mock %s)." % name}}
    if name == "browser_status":
        return {"ok": True, "result": {"say": "BrowserSkill 0.9.2 installed; daemon running; 1 browser connected (Work Chrome)."}}
    if name == "set_mode":
        for k in ("memory_saver", "privacy", "voice"):
            if k in a:
                MODES[k] = a[k]
        dirty()
        return {"ok": True, "result": {"say": modes_line()}}
    if name == "run_job_now":
        return {"ok": True, "result": {"say": "Started %s." % a.get("job")}}
    if name == "update_job":
        for j in JOBS:
            if j["id"] == a.get("job"):
                j["status"] = "paused" if a.get("action") == "pause" else "active"
        dirty()
        return {"ok": True, "result": {"say": "Job %s." % ("paused" if a.get("action") == "pause" else "resumed")}}
    if name == "delete_job":
        if not a.get("_confirmed"):
            return needs(name, a, "Delete the job %s?" % a.get("job"))
        JOBS[:] = [j for j in JOBS if j["id"] != a.get("job")]
        dirty()
        return {"ok": True, "result": {"say": "Deleted."}}
    if name == "create_job":
        JOBS.append({"id": "j%d" % (len(JOBS) + 9), "name": a.get("name"), "schedule": a.get("cron") or a.get("every") or a.get("at"),
                     "status": "active", "tab": t.name if t else None, "next": "soon", "last": None})
        dirty()
        return {"ok": True, "result": {"say": "Created the job %s." % a.get("name")}}
    if name in ("stop_loops", "adopt_loop"):
        ids = a.get("jobs") or [a.get("job")]
        LOOPS[:] = [l for l in LOOPS if l["job"] not in ids]
        if name == "adopt_loop":
            JOBS.append({"id": "j%d" % (len(JOBS) + 20), "name": "adopted loop", "schedule": "every 10m", "status": "active", "tab": "trading room", "next": "in 10m", "last": None})
        dirty()
        return {"ok": True, "result": {"say": "Stopped." if name == "stop_loops" else "Adopted as a GodTerm job."}}
    return {"ok": False, "error": "mock: %s is not mocked (or no such tab)" % name}


def handle_text(cl, m):
    t = m.get("t")
    if t == "subscribe":
        for u in m.get("tabs", []):
            u = int(str(u).lstrip("t"))
            tab = next((x for x in TABS if x.uid == u), None)
            if tab:
                with LOCK:
                    cl.send({"t": "snapshot", "tab": u, "cols": tab.cols, "rows": tab.rows, "data": tab.snapshot()})
                    cl.subs.add(u)
    elif t == "unsubscribe":
        for u in m.get("tabs", []):
            cl.subs.discard(int(str(u).lstrip("t")))
    elif t == "resize":
        tab = find(m.get("tab"))
        if tab and m.get("release"):
            tab.cols, tab.rows = tab.own
            broadcast({"t": "resized", "tab": tab.uid, "cols": tab.cols, "rows": tab.rows})
        elif tab:
            tab.cols, tab.rows = int(m["cols"]), int(m["rows"])
            broadcast({"t": "resized", "tab": tab.uid, "cols": tab.cols, "rows": tab.rows})
    elif t == "say" and m.get("raw") and TABCONV["uid"] is not None:
        bt = next((x for x in TABS if x.uid == TABCONV["uid"]), None)
        chat_msg("user", m.get("text", ""))
        if bt:
            bt.key((m.get("text", "") + "\r").encode())
        chat_msg("note", "Sent to the tab as is")
    elif t == "say":
        uid_ = "u%d" % int(time.time() * 1000)
        um = {"id": uid_, "role": "user", "text": m.get("text", ""), "at": int(time.time() * 1000)}
        broadcast({"t": "assistant", "done": True, **um})
        CHAT.append(um)
        threading.Thread(target=stream_reply, args=(cl, m.get("text", "")), daemon=True).start()
    elif t == "answer":
        ap = APPROVALS.pop(m.get("id"), None)
        cl.send({"t": "answered", "id": m.get("id"), "ok": bool(ap), **({"result": "answered"} if ap else {"error": "that question is no longer open"})})
        if ap and ap.get("kind") == "tabjob":
            ANSWERS.append({"id": ap["id"], "choice": m.get("choice")})
            if m.get("choice") == "yes" and ap["tab_ref"]:
                JOBS.append({"id": "j%d" % (len(JOBS) + 1), "name": "nightly dependency audit", "schedule": "30 2 * * *", "status": "active", "tab": ap["tab_ref"].name, "next": "in 9 h", "last": None})
            dirty()
        elif ap:
            ANSWERS.append({"id": ap["id"], "choice": m.get("choice")})
            ap["tab_ref"].set_state("ready")
            ap["tab_ref"].out("\r\n\x1b[38;5;108mAnswered: %s\x1b[0m\r\n" % m.get("choice"))
            dirty()
            broadcast({"t": "toast", "text": "Answered %s for %s" % (m.get("choice"), ap["tab_ref"].name), "level": "ok"})
    elif t == "tool":
        with LOCK:
            r = tool(m.get("name"), {**(m.get("args") or {}), "_says": m.get("user_says")})
        time.sleep(0.15)
        cl.send({"t": "result", "id": m.get("id"), "result": r})
    elif t in ("file", "image"):
        raw = m.get("data", "").split("base64,")[-1]
        try:
            blob = base64.b64decode(raw)
        except ValueError:
            blob = None
        if blob is None or len(blob) > 20 << 20:
            cl.send({"t": "error", "id": m.get("id"), "error": "the file could not be read or is over 20 MB"})
        else:
            d = os.path.join(tempfile.gettempdir(), "godterm-mock-uploads")
            os.makedirs(d, exist_ok=True)
            name = "".join(c if c.isalnum() or c in "._-" else "_" for c in os.path.basename(m.get("name", "") or "image.png")).lstrip(".") or "file"
            p = os.path.join(d, "%d-%s" % (int(time.time() * 1000), name))
            with open(p, "wb") as f:
                f.write(blob)
            cl.send({"t": t, "id": m.get("id"), "path": p, **({"w": 1, "h": 1} if t == "image" else {})})
    elif t == "ping":
        cl.send({"t": "pong", "id": m.get("id")})
    elif t == "accounts":
        ok = m.get("op") in ("sharing_check", "sharing_slash")
        cl.send({"t": "accounts", "id": m.get("id"), "ok": ok, **({"said": "ok"} if ok else {"error": "mock: unsupported op"})})
    elif t == "oext":
        mock_ebv.open_ext(cl, m)
    elif t == "apps":
        mock_apps.handle(cl, m, find)
    elif t == "ebv":
        threading.Thread(target=mock_ebv.handle, args=(cl, m, find), daemon=True).start()
    elif t == "git":
        time.sleep(0.1)
        r = mock_git.frame(m, find)
        cl.send({"t": "git", "id": m.get("id"), **r})
    elif t == "view":
        tabs, i = m.get("tabs") or [], m.get("focused")
        now = tabs[i] if isinstance(i, int) and 0 <= i < len(tabs) else None
        now = int(str(now).lstrip("t")) if now is not None else None
        was = getattr(cl, "viewing", None)
        if now is not None:
            cl.viewing = now
            if was is not None and was != now:
                follow_later(now)
    elif t == "voice":
        if isinstance(m.get("set"), dict) and m["set"].get("key") == "voice.talk_level" and m["set"].get("value") in ("brief", "normal", "detailed"):
            SPK["level"] = m["set"]["value"]
            dirty()
        if "follow" in m:
            DIRECT["follow"] = bool(m["follow"])
            dirty()
        if "direct" in m:
            set_direct(None if m["direct"] is False else int(str(m["direct"]).lstrip("t")))
        if m.get("web_tts_list"):
            cl.send({"t": "voice", "web_tts_list": [
                {"engine": "kokoro", "label": "Kokoro", "available": True, "voices": [{"id": "af_heart", "label": "Heart"}, {"id": "bf_emma", "label": "Emma"}]},
                {"engine": "say", "label": "Apple say", "available": True, "voices": [{"id": "system", "label": "System voice"}]},
            ], "default": {"engine": "kokoro", "voice": "af_heart"}})
        elif "preview_tts" in m:
            cl.send({"t": "voice", "preview": "start"})
            cl.bin(2, 0, beep())
            cl.send({"t": "voice", "preview": "done", "who": "mock"})
        elif "muted" in m:
            print("voice: client %d mic %s (nonzero audio so far: %d bytes)" % (id(cl) % 1000, "muted" if m["muted"] else "unmuted", cl.audio_nonzero), flush=True)
            cl.audio_nonzero = 0
        elif m.get("on"):
            cl.audio_bytes = 0
        elif m.get("on") is False or m.get("talk") is False:
            secs = cl.audio_bytes / 32000
            broadcast({"t": "assistant", "id": "v%d" % int(time.time() * 1000), "role": "assistant", "text": "(mock) I heard %.1f s of audio." % secs, "done": True})
            cl.bin(2, 0, beep())


def ws_session(sock):
    cl = Client(sock)
    with LOCK:
        CLIENTS.add(cl)
        hello = {"t": "hello", "proto": 1, "version": "mock-0.1", "build": BUILD[0], "client": id(cl) % 1000,
                 "theme": {"bg": "#1c1e21", "fg": "#d8d4cc", "selection": "#3a3e45"}, "state": state(),
                 "messages": CHAT[-30:], "live": None, "update": {"t": "update", "available": False}}
    cl.send(hello)
    try:
        while cl.alive:
            op, data = read_message(sock)
            if op == 8:
                break
            if op == 9:
                cl.frame(10, data)
            elif op == 1:
                handle_text(cl, json.loads(data))
            elif op == 2 and len(data) >= 5:
                kind, uid = struct.unpack("!BI", data[:5])
                if kind == 1:
                    tab = next((x for x in TABS if x.uid == uid), None)
                    if tab:
                        with LOCK:
                            tab.key(data[5:])
                elif kind == 3:
                    cl.audio_bytes += len(data) - 5
                    cl.audio_nonzero += sum(1 for b in data[5:] if b)
    except (ConnectionError, OSError, ValueError):
        pass
    finally:
        with LOCK:
            CLIENTS.discard(cl)
        try:
            sock.close()
        except OSError:
            pass


TYPES = {".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".png": "image/png",
         ".webmanifest": "application/manifest+json", ".json": "application/json", ".txt": "text/plain"}


AUTH = {}


def auth_reset(scenario="fresh"):
    AUTH.clear()
    now = int(time.time())
    AUTH.update({
        "scenario": scenario,
        "enabled": scenario in ("on", "public"),
        "origin": "https://mac.example.ts.net" if scenario != "fresh" else "",
        "public": scenario == "public",
        "tailscale": "none" if scenario == "notailscale" else "ok",
        "passkeys": [
            {"pid": "a1b2c3d4e5f6", "label": "iPhone", "created": now - 86400 * 9, "last_used": now - 3600, "rp": "mac.example.ts.net", "current": True},
            {"pid": "b2c3d4e5f6a1", "label": "MacBook", "created": now - 86400 * 20, "last_used": 0, "rp": "mac.example.ts.net", "current": True},
        ] if scenario in ("on", "public", "off") else [],
        "sessions": [
            {"sid": "s1", "label": "iPhone, Safari", "created": now - 86400 * 3, "last_seen": now - 120, "expires": now + 86400 * 27, "current": True},
            {"sid": "s2", "label": "Mac, Chrome", "created": now - 86400 * 10, "last_seen": now - 86400 * 2, "expires": now + 86400 * 20, "current": False},
        ] if scenario in ("on", "public") else [],
    })


auth_reset()


def auth_status():
    return {"ok": True, "login": {"enabled": AUTH["enabled"], "remote_url": AUTH["origin"], "passkeys": len(AUTH["passkeys"]), "sessions": len(AUTH["sessions"]), "recovery": AUTH["enabled"]},
            "passkeys": AUTH["passkeys"], "sessions": AUTH["sessions"], "here": {"remote": False, "gate": False, "session": False}, "web_port": 7878}


def auth_remote():
    if AUTH["tailscale"] == "none":
        return {"installed": False, "running": False, "host": "", "url": "", "public": False, "https_port": 0}
    return {"installed": True, "running": True, "host": "mac.example.ts.net", "url": AUTH["origin"], "public": AUTH["public"], "https_port": 443 if AUTH["origin"] else 0}


def auth_post(path, body):
    if path == "remote":
        a = body.get("action")
        if a == "serve":
            AUTH["origin"] = "https://mac.example.ts.net"
        elif a == "funnel":
            if not AUTH["enabled"]:
                return 400, {"ok": False, "error": "Turn login on first"}
            AUTH["public"] = True
        elif a == "private":
            AUTH["public"] = False
        elif a == "off":
            AUTH["origin"] = ""
        return 200, {"ok": True, "remote": auth_remote()}
    if path == "enable":
        AUTH["enabled"] = True
        return 200, {"ok": True, "recovery": "K7QM-2VXD-9HTR-4NWB-8FJC"}
    if path == "disable":
        AUTH["enabled"] = False
        AUTH["public"] = False
        AUTH["sessions"] = []
        return 200, {"ok": True}
    if path == "recovery/new":
        return 200, {"ok": True, "recovery": "P3ZT-6GKS-W2LA-9YED-5CRH"}
    if path == "register/begin":
        return 200, {"cid": "c" * 32, "publicKey": {"rp": {"id": "localhost", "name": "GodTerm"}, "user": {"id": "dXNlcg", "name": "godterm", "displayName": "GodTerm"},
                     "challenge": "Y2hhbGxlbmdl", "pubKeyCredParams": [{"type": "public-key", "alg": -7}], "timeout": 60000, "attestation": "none",
                     "authenticatorSelection": {"residentKey": "required", "requireResidentKey": True, "userVerification": "required"}, "excludeCredentials": []}}
    if path == "register/finish":
        AUTH["passkeys"].append({"pid": "%012x" % random.getrandbits(48), "label": body.get("label") or "Passkey", "created": int(time.time()), "last_used": 0, "rp": "mac.example.ts.net", "current": True})
        return 200, {"ok": True}
    if path == "passkey/rename":
        for k in AUTH["passkeys"]:
            if k["pid"] == body.get("pid"):
                k["label"] = body.get("label")
        return 200, {"ok": True}
    if path == "passkey/remove":
        AUTH["passkeys"] = [k for k in AUTH["passkeys"] if k["pid"] != body.get("pid")]
        return 200, {"ok": True}
    if path == "session/revoke":
        AUTH["sessions"] = [k for k in AUTH["sessions"] if k["sid"] != body.get("sid")]
        return 200, {"ok": True}
    if path == "session/revoke_all":
        AUTH["sessions"] = []
        return 200, {"ok": True}
    if path == "pair":
        return 200, {"ok": True, "url": "https://mac.example.ts.net/auth/pair?c=" + "0" * 48, "valid_s": 600}
    return 404, {"ok": False, "error": "not found"}


class H(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a):
        pass

    def reply(self, code, body, ctype="text/plain"):
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-cache")
        self.end_headers()
        self.wfile.write(body)

    def jreply(self, code, obj):
        self.reply(code, json.dumps(obj).encode(), "application/json")

    def do_POST(self):
        u = urllib.parse.urlparse(self.path)
        n = int(self.headers.get("Content-Length", "0") or 0)
        raw = self.rfile.read(n) if n else b"{}"
        if not u.path.startswith("/auth/"):
            return self.reply(405, b"GET only")
        try:
            body = json.loads(raw or b"{}")
        except ValueError:
            body = {}
        code, obj = auth_post(u.path[6:], body)
        self.jreply(code, obj)

    def do_GET(self):
        u = urllib.parse.urlparse(self.path)
        if u.path == "/auth/state":
            return self.jreply(200, {"enabled": AUTH["enabled"], "origin": AUTH["origin"]})
        if u.path == "/auth/status":
            return self.jreply(200, auth_status())
        if u.path == "/auth/remote":
            return self.jreply(200, {"ok": True, "remote": auth_remote()})
        if u.path == "/login":
            u = urllib.parse.urlparse("/login.html")
        if u.path.startswith("/dev/auth/"):
            auth_reset(u.path[len("/dev/auth/"):])
            return self.reply(200, b"ok")
        if u.path == "/ws" and self.headers.get("Upgrade", "").lower() == "websocket":
            key = self.headers["Sec-WebSocket-Key"]
            acc = base64.b64encode(hashlib.sha1((key + GUID).encode()).digest()).decode()
            self.wfile.write(("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: %s\r\n\r\n" % acc).encode())
            self.wfile.flush()
            self.close_connection = True
            ws_session(self.connection)
            return
        if u.path.startswith("/avatar/"):
            b = AVATARS.get(u.path[8:])
            if b is None:
                return self.reply(404, b"not found")
            return self.reply(200, b, "image/svg+xml" if u.path.endswith(".svg") else "image/png")
        if u.path == "/dev/bump":
            BUILD[0] = hashlib.sha1(str(time.time()).encode()).hexdigest()[:12]
            broadcast({"t": "build", "build": BUILD[0]})
            return self.reply(200, ("build " + BUILD[0]).encode())
        if u.path == "/dev/update":
            broadcast({"t": "update", "available": True, "version": "0.42.0", "current": "0.41.3", "state": "downloaded", "notes": "Faster startup and a new sessions view.", "page": None, "update_with": "Update and restart"})
            return self.reply(200, b"ok")
        if u.path == "/dev/opened":
            return self.reply(200, json.dumps(OPENED).encode(), "application/json")
        if u.path == "/dev/apps":
            return self.reply(200, json.dumps({"prefills": mock_apps.PREFILLS, "restored": mock_apps.RESTORED}).encode(), "application/json")
        if u.path == "/dev/last_prompt":
            return self.reply(200, json.dumps(LAST_PROMPT).encode(), "application/json")
        if u.path in ("/dev/sync-on", "/dev/sync-off", "/dev/sync-fail"):
            mock_sync.set_on(u.path != "/dev/sync-off")
            mock_sync.ST["fail"] = u.path == "/dev/sync-fail"
            return self.reply(200, b"ok")
        if u.path == "/dev/reset":
            with LOCK:
                TABS.clear(); MOVED.clear(); APPROVALS.clear(); ANSWERS.clear(); CHAT.clear(); LAST_PROMPT.clear()
                ARCHIVED[:] = ARCHIVED0
                NEXT_UID[0] = 3760
                DIRECT.update(uid=None, follow=False)
                mock_apps.reset()
                mock_routes.reset()
                seed()
                dirty()
            return self.reply(200, b"ok")
        if u.path == "/dev/busy":
            q = urllib.parse.parse_qs(u.query)
            with LOCK:
                t = find((q.get("tab") or [""])[0])
                if not t:
                    return self.reply(404, b"no such tab")
                if q.get("off"):
                    t.work_left = 0
                    t.set_state("ready")
                else:
                    t.work_left = 10 ** 6
                    t.set_state("working")
            return self.reply(200, b"ok")
        if u.path == "/dev/ebv-open":
            q = urllib.parse.parse_qs(u.query)
            mock_ebv.OPEN.add(int(q.get("uid", [TABS[0].uid])[0]))
            dirty()
            return self.reply(200, b"ok")
        if u.path in ("/dev/ebv-tab", "/dev/ebv-switch"):
            q = urllib.parse.parse_qs(u.query)
            uid = int(q.get("uid", [TABS[0].uid])[0])
            if u.path == "/dev/ebv-tab":
                ok = mock_ebv.agent_tab(uid, q.get("url", [""])[0])
            else:
                ok = mock_ebv.agent_tab(uid, switch=int(q.get("id", ["0"])[0]))
            return self.reply(200 if ok else 400, b"ok" if ok else b"no")
        if u.path == "/dev/ebv-sleep":
            q = urllib.parse.parse_qs(u.query)
            uid = int(q.get("uid", [TABS[0].uid])[0])
            ok = mock_ebv.agent_sleep(uid, int(q.get("id", ["0"])[0]))
            return self.reply(200 if ok else 400, b"ok" if ok else b"no")
        if u.path == "/dev/ebv-hit":
            q = urllib.parse.parse_qs(u.query)
            mock_ebv.set_hit(q.get("kind", ["page"])[0])
            return self.reply(200, b"ok")
        if u.path == "/dev/ebv-close":
            q = urllib.parse.parse_qs(u.query)
            mock_ebv.OPEN.discard(int(q.get("uid", [TABS[0].uid])[0]))
            dirty()
            return self.reply(200, b"ok")
        if u.path == "/dev/jobask":
            q = urllib.parse.parse_qs(u.query)
            with LOCK:
                want = q.get("tab", [""])[0]
                tab = None if want == "none" else next((t for t in TABS if str(t.uid) == want.lstrip("t")), TABS[0])
                aid = ask_job(tab, q.get("tool", ["create_job"])[0])
            return self.reply(200, aid.encode())
        if u.path == "/dev/jobask-expire":
            with LOCK:
                for k in [k for k, v in APPROVALS.items() if v.get("kind") == "tabjob"]:
                    APPROVALS.pop(k)
                dirty()
            return self.reply(200, b"ok")
        if u.path == "/dev/answers":
            return self.reply(200, json.dumps(ANSWERS).encode(), "application/json")
        if u.path == "/dev/approval":
            with LOCK:
                ask_approval(RNG.choice(TABS))
            return self.reply(200, b"ok")
        if u.path == "/dev/mac-mute":
            SPK["muted"] = True
            with LOCK:
                broadcast({"t": "state", "state": state()})
            return self.reply(200, b"ok")
        if u.path == "/dev/clip":
            for cl in list(CLIENTS):
                cl.bin(2, 0, clip(20000))
                cl.bin(2, 0, clip(32767))
            return self.reply(200, b"ok")
        path = u.path.lstrip("/") or "index.html"
        full = os.path.realpath(os.path.join(WEB, path))
        if not full.startswith(WEB + os.sep) or "/dev/" in full[len(WEB):] or not os.path.isfile(full):
            return self.reply(404, b"not found")
        with open(full, "rb") as f:
            self.reply(200, f.read(), TYPES.get(os.path.splitext(full)[1], "application/octet-stream"))


def ticker():
    n = 0
    while True:
        time.sleep(0.1)
        n += 1
        with LOCK:
            if n % 10 == 0:
                for t in TABS:
                    t.tick()
                if TABS and TABS[1:2] and TABS[1].state == "ready" and n % 300 == 0:
                    TABS[1].run("work")
            if n == 40 and not APPROVALS and len(TABS) > 3:
                ask_approval(TABS[3])
            if STATE_DIRTY[0]:
                STATE_DIRTY[0] = False
                broadcast({"t": "state", "state": state()})


class Server(http.server.ThreadingHTTPServer):
    daemon_threads = True
    allow_reuse_address = True


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=7890)
    ap.add_argument("--bump-every", type=int, default=0, help="seconds between fake web build bumps (0: never)")
    args = ap.parse_args()
    if args.port in (7878, 7879):
        raise SystemExit("ports 7878 and 7879 belong to the real GodTerm")
    seed()
    ARCHIVED0.extend(ARCHIVED)
    threading.Thread(target=ticker, daemon=True).start()
    if args.bump_every:
        def bumper():
            while True:
                time.sleep(args.bump_every)
                BUILD[0] = hashlib.sha1(str(time.time()).encode()).hexdigest()[:12]
                broadcast({"t": "build", "build": BUILD[0]})
        threading.Thread(target=bumper, daemon=True).start()
    print("mock GodTerm web on http://127.0.0.1:%d" % args.port, flush=True)
    Server(("127.0.0.1", args.port), H).serve_forever()

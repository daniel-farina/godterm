import { h, on, icon, store, uidOf, toast } from './util.js';
import { send, sendShellInput, KIND } from './conn.js';
import { S } from './state.js';
import { createTerminalLinks } from './links.js';

const FONT = 'ui-monospace, "SF Mono", Menlo, "Cascadia Mono", "DejaVu Sans Mono", monospace';
const MAX_SHELLS = 4;
const THEME = {
  background: '#14161a', foreground: '#d9d6cf', cursor: '#c9a46a', cursorAccent: '#14161a',
  selectionBackground: '#4a4f57', black: '#2a2d33', red: '#c07a6e', green: '#8fae7e', yellow: '#c9a46a',
  blue: '#7f99ad', magenta: '#a68ba8', cyan: '#7fa8a0', white: '#d9d6cf', brightBlack: '#62666e',
  brightRed: '#d08f83', brightGreen: '#a4c193', brightYellow: '#d9b884', brightBlue: '#97afc1',
  brightMagenta: '#bba1bd', brightCyan: '#96bdb4', brightWhite: '#eeebe4',
};
if (window.gtTheme?.active()?.xterm) Object.assign(THEME, window.gtTheme.active().xterm);

const all = new Set();
const byUid = new Map();
const waits = new Map();
let seq = 0;

addEventListener('gt-theme', (e) => {
  const x = e.detail?.xterm;
  if (!x) return;
  Object.assign(THEME, x);
  for (const s of all) if (s.term) s.term.options.theme = { ...THEME };
});

export const shellMetaOf = (id) => {
  if (!id) return null;
  const u = String(uidOf(id));
  return (S.shell_meta && S.shell_meta[u]) || null;
};
export const shellRunning = (id) => {
  const m = shellMetaOf(id);
  if (m && m.running > 0) return true;
  return !!id && Array.isArray(S.shell_open) && S.shell_open.includes(uidOf(id));
};
export const shellMode = (id) => store.get('shell.' + id, null);
export const shellShown = (id) => !!id && shellMode(id) === 'on';
export const autoContextOn = () => store.get('shell.autocontext', true) !== false;

/**
 * If the user manually ran commands in this tab's shared shell since their last prompt
 * and Auto-context is enabled, attach a compact 1-line note so the agent knows immediately.
 */
export function decoratePromptWithShellContext(id, text) {
  if (!id || !text || !autoContextOn()) return text;
  if (text.includes('[Shared tab shell:') || text.startsWith('From shared tab shell (')) return text;
  const meta = shellMetaOf(id);
  const cmds = meta?.unread_user_cmds;
  if (!Array.isArray(cmds) || !cmds.length) return text;
  const sample = cmds.slice(-4).map((c) => `\`${String(c).slice(0, 80)}\``).join(', ');
  const u = uidOf(id);
  send({ t: 'shell', op: 'ack_user_cmds', tab: u });
  if (S.shell_meta && S.shell_meta[String(u)]) {
    S.shell_meta[String(u)] = { ...S.shell_meta[String(u)], unread_user_cmds: [] };
  }
  return `${text}\n\n[Shared tab shell: user recently ran ${sample} — call tab_terminal(action: "read") to inspect live output]`;
}

function ask(frame, ms = 15000) {
  return new Promise((res) => {
    const id = 'sh' + (++seq) + '-' + Date.now();
    waits.set(id, res);
    if (!send({ t: 'shell', id, ...frame })) { waits.delete(id); return res({ ok: false, error: 'not connected to GodTerm' }); }
    setTimeout(() => { if (waits.has(id)) { waits.delete(id); res({ ok: false, error: 'shell did not answer in time' }); } }, ms);
  });
}

on('msg:shell', (m) => {
  const w = m.id != null && waits.get(m.id);
  if (w) { waits.delete(m.id); w(m); }
  for (const s of byUid.get(m.tab) || []) s.onEvent(m);
});

on('bin:' + KIND.SHELL, (uid, bytes) => {
  const ss = byUid.get(uid);
  if (!ss || !ss.size) return;
  for (const s of ss) s.onBytes(bytes);
});

on('state', () => { for (const s of all) s.sync(); });
on('conn', (st) => { if (st === 'live') for (const s of all) s.reattach(); });

export function setShellMode(id, mode) {
  if (!id) return;
  store.set('shell.' + id, mode);
  for (const s of all) if (s.pane.id === id) s.sync();
}

export function toggleShell(id) {
  if (!id) return;
  const was = shellShown(id);
  setShellMode(id, was ? 'off' : 'on');
  if (was) {
    for (const s of all) if (s.pane.id === id) s.pane.term?.focus();
  }
}

export function stopShell(id, shellId = null) {
  if (!id) return;
  if (shellId != null) {
    send({ t: 'shell', op: 'kill', tab: uidOf(id), shell_id: shellId });
  } else {
    send({ t: 'shell', op: 'kill', tab: uidOf(id), all: true });
    setShellMode(id, 'off');
  }
}

const TERM_SVG = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/></svg>';
export const SHELL_ICON_SVG = TERM_SVG;

function shortTitle(raw) {
  const t = String(raw || '').trim();
  if (!t) return '';
  // Extract concise command/process name from common shell titles like "user@host: ~/proj" or "vite"
  const clean = t.replace(/^[^:]+:\s*/, '').trim();
  if (!clean || clean.startsWith('/') || clean.startsWith('~') || clean === 'zsh' || clean === 'bash' || clean === '-zsh') return '';
  return clean.split(/\s+/)[0].slice(0, 14);
}

export function pillLabelFor(id) {
  const m = shellMetaOf(id);
  if (!m || !m.count) return { text: 'Shell', live: false, failed: false };
  const live = m.running > 0;
  const failed = !!m.failed;
  const proc = shortTitle(m.title);
  if (m.count > 1) return { text: proc ? `${proc} (${m.count})` : `Shell (${m.count})`, live, failed };
  return { text: proc || 'Shell', live, failed };
}

let styled = false;
function style() {
  if (styled) return;
  styled = true;
  document.head.append(h('style', {}, `
.shell-pill{flex:none;display:inline-flex;align-items:center;gap:5px;height:24px;padding:0 9px 0 7px;margin:0 2px;border-radius:999px;border:1px solid color-mix(in srgb,var(--text) 14%,var(--line));background:color-mix(in srgb,var(--panel2) 86%,transparent);color:var(--text);font-size:11.5px;font-weight:600;line-height:1;white-space:nowrap;cursor:pointer;transition:background .14s,border-color .14s,color .14s}
.shell-pill:hover{border-color:color-mix(in srgb,var(--accent) 55%,var(--line));background:var(--panel2)}
.shell-pill[aria-pressed="true"]{border-color:var(--accent);background:color-mix(in srgb,var(--accent) 18%,var(--panel2));color:var(--text)}
.shell-pill svg{width:13px;height:13px;flex:none;color:var(--accent)}
.shell-pill .sh-pdot{width:6px;height:6px;border-radius:50%;background:var(--ok);box-shadow:0 0 6px color-mix(in srgb,var(--ok) 70%,transparent);display:none;flex:none}
.shell-pill.live .sh-pdot{display:inline-block}
.shell-pill.err{border-color:color-mix(in srgb,var(--err) 55%,var(--line))}
.shell-pill.err .sh-pdot{display:inline-block;background:var(--err);box-shadow:0 0 6px color-mix(in srgb,var(--err) 80%,transparent)}
.shell-pill[hidden]{display:none}
.sh-grip{flex:none;height:6px;cursor:row-resize;background:var(--line);touch-action:none;position:relative}
.sh-grip:hover,.sh-grip.drag{background:var(--accent)}
.sh-grip::after{content:"";position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);width:36px;height:2px;border-radius:99px;background:color-mix(in srgb,var(--dim) 55%,transparent)}
.sh-grip[hidden],.sh-drawer[hidden]{display:none}
.sh-drawer{flex:none;display:flex;flex-direction:column;min-width:0;min-height:130px;height:var(--shh,38%);max-height:78%;background:var(--term);border-top:1px solid var(--line);position:relative}
.sh-drawer.max{height:72%!important}
.sh-head{flex:none;display:flex;align-items:center;gap:5px;height:33px;padding:0 6px 0 8px;background:var(--panel);border-bottom:1px solid var(--line-soft);font-size:11.5px;color:var(--dim);min-width:0}
.sh-tabs{display:flex;align-items:center;gap:3px;overflow-x:auto;scrollbar-width:none;flex:0 1 auto;min-width:0;max-width:44%}
.sh-tabs::-webkit-scrollbar{display:none}
.sh-tab{display:inline-flex;align-items:center;gap:4px;height:23px;padding:0 7px;border-radius:6px;border:1px solid transparent;background:none;color:var(--dim);font-size:11px;font-weight:600;white-space:nowrap;cursor:pointer}
.sh-tab:hover{background:var(--panel2);color:var(--text)}
.sh-tab.on{background:color-mix(in srgb,var(--accent) 16%,var(--panel2));border-color:color-mix(in srgb,var(--accent) 40%,transparent);color:var(--text)}
.sh-tab .sh-sdot{width:6px;height:6px;border-radius:50%;background:var(--dim);flex:none}
.sh-tab .sh-sdot.run{background:var(--ok)}
.sh-tab .sh-sdot.exit{background:var(--warn)}
.sh-tab .sh-sdot.err{background:var(--err)}
.sh-tab-x{display:inline-grid;place-items:center;width:15px;height:15px;border-radius:4px;margin-left:1px;opacity:.65}
.sh-tab-x:hover{opacity:1;background:rgba(255,255,255,.12)}
.sh-tab-x svg{width:10px;height:10px}
.sh-add{flex:none;display:inline-grid;place-items:center;width:22px;height:22px;border-radius:6px;border:1px solid var(--line);background:none;color:var(--dim)}
.sh-add:hover{color:var(--text);background:var(--panel2)}
.sh-add svg{width:12px;height:12px}
.sh-cwd{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:11px;color:var(--dim);padding-left:2px}
.sh-ask{flex:none;display:inline-flex;align-items:center;gap:4px;height:23px;padding:0 8px;border-radius:999px;border:1px solid color-mix(in srgb,var(--accent) 45%,var(--line));background:color-mix(in srgb,var(--accent) 16%,var(--panel2));color:var(--text);font-size:11px;font-weight:600;white-space:nowrap;cursor:pointer}
.sh-ask:hover{background:color-mix(in srgb,var(--accent) 28%,var(--panel2));border-color:var(--accent)}
.sh-ask.err{border-color:color-mix(in srgb,var(--err) 65%,var(--line));background:color-mix(in srgb,var(--err) 22%,var(--panel2));color:#ffd7d0}
.sh-ctx{flex:none;height:22px;padding:0 7px;border-radius:999px;border:1px solid var(--line);background:none;color:var(--dim);font-size:10.5px;font-weight:550;white-space:nowrap;cursor:pointer}
.sh-ctx.on{border-color:color-mix(in srgb,var(--ok) 45%,var(--line));color:var(--ok);background:color-mix(in srgb,var(--ok) 11%,transparent)}
.sh-head .ib{flex:none;min-width:25px;height:25px;padding:0;border-radius:6px;font-size:11px}
.sh-head .ib svg{width:14px;height:14px}
.sh-body{position:relative;flex:1;min-height:0;overflow:hidden;background:var(--term);padding:2px 4px}
.sh-xt{position:absolute;inset:2px 4px;overflow:hidden}
.sh-msg{position:absolute;inset:0;display:grid;place-items:center;color:var(--dim);font-size:12.5px;pointer-events:none;z-index:2}
.sh-msg[hidden]{display:none}
.sh-hist{position:absolute;inset:0;z-index:5;background:color-mix(in srgb,var(--bg) 96%,transparent);backdrop-filter:blur(8px);display:flex;flex-direction:column;min-height:0}
.sh-hist[hidden]{display:none}
.sh-hist-h{flex:none;display:flex;align-items:center;gap:8px;padding:6px 10px;border-bottom:1px solid var(--line);font-size:12px;color:var(--text);font-weight:600}
.sh-hist-h small{font-weight:400;color:var(--dim);flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.sh-hist-list{flex:1;overflow-y:auto;padding:6px 8px;display:flex;flex-direction:column;gap:4px}
.sh-hrow{display:flex;align-items:center;gap:8px;padding:5px 8px;border-radius:7px;border:1px solid var(--line);background:var(--panel);font-size:12px;text-align:left;cursor:pointer}
.sh-hrow:hover{border-color:var(--accent);background:var(--panel2)}
.sh-hact{flex:none;font-size:10px;font-weight:700;text-transform:uppercase;padding:1px 6px;border-radius:999px}
.sh-hact.user{background:color-mix(in srgb,var(--ok) 18%,transparent);color:var(--ok)}
.sh-hact.agent{background:color-mix(in srgb,var(--accent) 20%,transparent);color:var(--accent)}
.sh-hcmd{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;color:var(--text)}
@media (max-width:759px),(max-height:559px){
  .sh-ctx,.sh-cwd{display:none}
  .sh-drawer{height:var(--shh,44%)}
  .sh-grip{height:8px}
  .sh-head{height:38px}
  .sh-head .ib{min-width:30px;height:30px}
}
`));
}

const sbtn = (ic, label, fn) => h('button.ib', { type: 'button', 'aria-label': label, title: label, onclick: fn, html: icon(ic) });

export class TabShell {
  constructor(pane) {
    style();
    this.pane = pane;
    this.uid = 0;
    this.shellId = 1;
    this.shells = [];
    this.attached = false;
    this.opening = false;
    this.running = false;
    this.failed = false;
    this.cwd = '';
    this.term = null;
    this.fit = null;
    this.maxed = false;

    this.tabList = h('div.sh-tabs', { role: 'tablist', 'aria-label': 'Tab shells' });
    this.addBtn = h('button.sh-add', { type: 'button', title: 'New shell in this tab (up to 4)', 'aria-label': 'New shell', onclick: () => this.newShell(), html: icon('plus') });
    this.cwdEl = h('span.sh-cwd', {}, '');
    this.askBtn = h('button.sh-ask', {
      type: 'button',
      title: 'Send selected lines (or recent shell output) directly to this tab\'s agent',
      onclick: () => this.sendToAgent(),
    }, 'Ask Agent');
    this.ctxBtn = h('button.sh-ctx', {
      type: 'button',
      title: 'Auto-context: when On, commands you run in this shell are briefly noted to the agent on your next message',
      onclick: () => this.toggleAutoContext(),
    }, 'Auto-ctx');
    this.paintAutoContext();

    this.histBtn = sbtn('history', 'Saved shell history (You + Agent, secrets redacted)', () => this.toggleHistory());
    this.restartBtn = sbtn('reload', 'Restart active shell', () => this.restart());
    this.maxBtn = sbtn('max', 'Expand / restore shell', () => this.toggleMax());
    this.stopBtn = sbtn('stop', 'Stop active shell process', () => this.killShell(this.shellId));
    this.hideBtn = sbtn('x', 'Hide shell (keeps running in background; Cmd+J to toggle)', () => setShellMode(this.pane.id, 'off'));

    this.head = h('div.sh-head', {},
      this.tabList,
      this.addBtn,
      this.cwdEl,
      this.askBtn,
      this.ctxBtn,
      this.histBtn,
      this.restartBtn,
      this.maxBtn,
      this.stopBtn,
      this.hideBtn,
    );

    this.xt = h('div.sh-xt');
    this.msg = h('div.sh-msg', {}, 'Starting shell…');
    this.histPath = h('small', {}, '');
    this.histList = h('div.sh-hist-list');
    this.histClose = sbtn('x', 'Close history', () => { this.histEl.hidden = true; this.term?.focus(); });
    this.histEl = h('div.sh-hist', { hidden: true },
      h('div.sh-hist-h', {}, h('span', {}, 'Saved Shell History (Redacted)'), this.histPath, this.histClose),
      this.histList,
    );
    this.body = h('div.sh-body', {}, this.xt, this.msg, this.histEl);

    this.grip = h('div.sh-grip', { role: 'separator', 'aria-orientation': 'horizontal', 'aria-label': 'Resize shell drawer', tabindex: '0', hidden: true });
    this.el = h('div.sh-drawer', { hidden: true }, this.head, this.body);

    this.wireGrip();
    all.add(this);
    new ResizeObserver(() => this.fitSoon()).observe(this.body);
  }

  paintAutoContext() {
    const on = autoContextOn();
    this.ctxBtn.classList.toggle('on', on);
    this.ctxBtn.setAttribute('aria-pressed', String(on));
    this.ctxBtn.textContent = on ? 'Auto-ctx' : 'Auto-ctx off';
  }

  toggleAutoContext() {
    const next = !autoContextOn();
    store.set('shell.autocontext', next);
    for (const s of all) s.paintAutoContext();
    toast(next ? 'Auto-context On: your shell commands are noted to the agent on your next prompt' : 'Auto-context Off', 'info');
  }

  ensureTerm() {
    if (this.term) return;
    const links = createTerminalLinks();
    const t = new Terminal({
      fontFamily: FONT,
      fontSize: 12.5,
      lineHeight: 1.15,
      scrollback: 3000,
      theme: { ...THEME },
      allowProposedApi: true,
      macOptionIsMeta: true,
      cursorBlink: true,
      cols: 100,
      rows: 18,
      linkHandler: links.linkHandler,
    });
    this.term = t;
    t.open(this.xt);
    try { t.loadAddon(new Unicode11Addon.Unicode11Addon()); t.unicode.activeVersion = '11'; } catch {}
    links.attach(t);
    this.fit = new FitAddon.FitAddon();
    t.loadAddon(this.fit);
    t.onData((d) => {
      if (!this.uid) return;
      if (!sendShellInput(this.uid, d)) send({ t: 'shell', op: 'input', tab: this.uid, shell_id: this.shellId, data: d });
    });
    t.onBinary((d) => {
      if (!this.uid) return;
      const bytes = Uint8Array.from(d, (c) => c.charCodeAt(0) & 255);
      sendShellInput(this.uid, bytes);
    });
  }

  register() {
    if (!this.uid) return;
    if (!byUid.has(this.uid)) byUid.set(this.uid, new Set());
    byUid.get(this.uid).add(this);
  }

  unregister() {
    for (const [u, set] of byUid) {
      set.delete(this);
      if (!set.size) byUid.delete(u);
    }
  }

  sync() {
    const id = this.pane.id;
    const want = shellShown(id);
    const uid = id ? uidOf(id) : 0;
    if (this.uid && this.uid !== uid) {
      this.detach();
      this.shellId = 1;
      this.shells = [];
    }
    this.uid = uid;
    const meta = shellMetaOf(id);
    if (meta && Array.isArray(meta.shells) && meta.shells.length) {
      this.shells = meta.shells;
      this.renderShellTabs();
    }
    this.el.hidden = !want;
    this.grip.hidden = !want;
    if (!want) {
      this.histEl.hidden = true;
      this.detach();
    } else if (!this.attached && !this.opening && !document.hidden) {
      this.attach('open', this.shellId);
    }
    this.pane.shellPaint?.();
    requestAnimationFrame(() => {
      this.pane.layout();
      if (want) this.fitSoon();
    });
  }

  reattach() {
    if (!this.el.hidden && this.uid) {
      this.attached = false;
      this.opening = false;
      this.attach('open', this.shellId);
    }
  }

  async attach(op = 'open', shellId = this.shellId, extra = {}) {
    if (!this.uid || this.opening) return;
    this.opening = true;
    this.ensureTerm();
    this.register();
    this.msg.hidden = false;
    this.msg.textContent = op === 'restart' ? 'Restarting shell…' : op === 'new' ? 'Opening new shell…' : 'Starting shell…';
    const dims = this.measureDims();
    const m = await ask({ op, tab: this.uid, shell_id: shellId, cols: dims.cols, rows: dims.rows, ...extra });
    this.opening = false;
    if (this.el.hidden) {
      send({ t: 'shell', op: 'close', tab: this.uid });
      return;
    }
    if (m.ok === false) {
      this.attached = false;
      this.msg.hidden = false;
      this.msg.textContent = m.error || 'Could not open shell';
      return;
    }
    this.attached = true;
    this.shellId = m.shell_id || shellId || 1;
    this.running = m.running !== false;
    this.failed = !!m.failed;
    if (Array.isArray(m.shells)) this.shells = m.shells;
    this.paintStatus(m.cwd);
    this.renderShellTabs();
    this.msg.hidden = true;
    this.term.reset();
    if (m.cols && m.rows) {
      try { this.term.resize(m.cols, m.rows); } catch {}
    }
    if (m.snapshot) {
      this.term.write(m.snapshot, () => this.term?.scrollToBottom());
    }
    this.fitSoon();
    this.term.focus();
    this.pane.shellPaint?.();
  }

  switchShell(sid) {
    if (!this.uid || sid === this.shellId) return;
    this.shellId = sid;
    this.attached = false;
    this.opening = false;
    this.histEl.hidden = true;
    this.attach('open', sid);
  }

  async newShell() {
    if (!this.uid) return;
    if (this.shells.length >= MAX_SHELLS) {
      toast(`Up to ${MAX_SHELLS} shells per tab`, 'info');
      return;
    }
    this.attached = false;
    this.opening = false;
    await this.attach('new');
  }

  async renameShell(sid, curName) {
    const next = window.prompt('Rename shell:', curName || `Shell ${sid}`);
    if (!next || !next.trim() || next.trim() === curName) return;
    const r = await ask({ op: 'rename', tab: this.uid, shell_id: sid, name: next.trim() });
    if (r.ok && Array.isArray(r.shells)) {
      this.shells = r.shells;
      this.renderShellTabs();
    }
  }

  async killShell(sid) {
    if (!this.uid) return;
    const r = await ask({ op: 'kill', tab: this.uid, shell_id: sid });
    const left = Array.isArray(r.shells) ? r.shells : [];
    this.shells = left;
    if (!left.length) {
      setShellMode(this.pane.id, 'off');
      return;
    }
    if (sid === this.shellId) {
      this.shellId = left[0].shell_id;
      this.attached = false;
      this.opening = false;
      this.attach('open', this.shellId);
    } else {
      this.renderShellTabs();
    }
  }

  restart() {
    if (!this.uid) return;
    this.attached = false;
    this.opening = false;
    this.attach('restart', this.shellId);
  }

  detach() {
    if (this.attached || this.opening) {
      if (this.uid) send({ t: 'shell', op: 'close', tab: this.uid });
    }
    this.attached = false;
    this.opening = false;
    this.unregister();
  }

  onBytes(bytes) {
    if (!this.term || this.el.hidden) return;
    const buf = this.term.buffer.active;
    const atBottom = buf.viewportY >= buf.baseY - 1;
    this.term.write(bytes, () => {
      if (atBottom) this.term?.scrollToBottom();
    });
  }

  onEvent(m) {
    if (m.op === 'meta') {
      if (Array.isArray(m.shells)) {
        this.shells = m.shells;
        const cur = m.shells.find((x) => x.shell_id === this.shellId);
        if (cur) {
          this.running = !!cur.running;
          this.failed = !!cur.failed;
          this.paintStatus(cur.cwd);
        }
        this.renderShellTabs();
      }
      this.pane.shellPaint?.();
    } else if (m.op === 'exited' && (!m.shell_id || m.shell_id === this.shellId)) {
      this.running = false;
      this.failed = m.code != null && m.code !== 0;
      this.paintStatus();
      this.renderShellTabs();
      this.term?.write(`\r\n\x1b[33m[shell exited${m.code != null ? ' with code ' + m.code : ''} — click Restart to reopen]\x1b[0m\r\n`);
      this.pane.shellPaint?.();
    }
  }

  paintStatus(cwd) {
    if (cwd != null) {
      this.cwd = String(cwd).replace(/^\/Users\/[^/]+/, '~');
      this.cwdEl.textContent = this.cwd;
      this.cwdEl.title = String(cwd);
    }
    this.askBtn.classList.toggle('err', this.failed);
    this.askBtn.textContent = this.failed ? 'Send Error' : 'Ask Agent';
  }

  renderShellTabs() {
    const list = this.shells.length
      ? this.shells
      : [{ shell_id: this.shellId, name: `Shell ${this.shellId}`, running: this.running, failed: this.failed }];
    this.addBtn.disabled = list.length >= MAX_SHELLS;
    this.tabList.replaceChildren(...list.map((sh) => {
      const on = sh.shell_id === this.shellId;
      const dotCls = sh.failed ? 'err' : sh.running ? 'run' : 'exit';
      const label = sh.title && shortTitle(sh.title) ? `${sh.name} · ${shortTitle(sh.title)}` : (sh.name || `Shell ${sh.shell_id}`);
      const kids = [
        h('span.sh-sdot.' + dotCls),
        h('span', {}, label),
      ];
      if (list.length > 1) {
        kids.push(h('span.sh-tab-x', {
          role: 'button',
          title: 'Close ' + (sh.name || 'shell'),
          html: icon('x'),
          onclick: (e) => { e.stopPropagation(); this.killShell(sh.shell_id); },
        }));
      }
      return h('button.sh-tab' + (on ? '.on' : ''), {
        type: 'button',
        role: 'tab',
        'aria-selected': String(on),
        title: `${label} (double-click to rename)`,
        onclick: () => this.switchShell(sh.shell_id),
        ondblclick: (e) => { e.stopPropagation(); this.renameShell(sh.shell_id, sh.name); },
      }, ...kids);
    }));
  }

  recentOutputText(maxLines = 35) {
    if (!this.term) return '';
    const sel = this.term.getSelection?.()?.trim();
    if (sel) return sel;
    const b = this.term.buffer.active;
    const lines = [];
    const end = b.baseY + this.term.rows;
    const start = Math.max(0, end - maxLines - 20);
    for (let i = start; i < end; i++) {
      lines.push(b.getLine(i)?.translateToString(true) || '');
    }
    while (lines.length && !lines[lines.length - 1].trim()) lines.pop();
    while (lines.length && !lines[0].trim()) lines.shift();
    return lines.slice(-maxLines).join('\n').trim();
  }

  async sendToAgent() {
    if (!this.pane?.id) return;
    const hadSel = !!this.term?.getSelection?.()?.trim();
    const text = this.recentOutputText(35);
    if (!text) {
      toast('Shell has no output to send yet', 'info');
      return;
    }
    const loc = this.cwd ? ` (${this.cwd})` : '';
    const prompt = this.failed
      ? `From shared tab shell${loc} — command failed:\n\`\`\`\n${text}\n\`\`\`\nPlease diagnose and fix this.`
      : `From shared tab shell${loc}:\n\`\`\`\n${text}\n\`\`\`\nPlease review this output.`;
    this.term?.clearSelection?.();
    await this.pane.pasteThenEnter(prompt);
    toast(hadSel ? 'Sent selection to agent' : 'Sent shell output to agent', 'ok');
  }

  measureDims() {
    try {
      const p = this.fit?.proposeDimensions();
      if (p && p.cols >= 20 && p.rows >= 6) return p;
    } catch {}
    return { cols: 100, rows: 18 };
  }

  fitSoon() {
    if (!this.term || !this.fit || this.el.hidden) return;
    clearTimeout(this.fitT);
    this.fitT = setTimeout(() => {
      if (!this.term || !this.fit || this.el.hidden) return;
      try {
        const p = this.fit.proposeDimensions();
        if (!p || p.cols < 20 || p.rows < 6) return;
        if (p.cols !== this.term.cols || p.rows !== this.term.rows) {
          this.term.resize(p.cols, p.rows);
          if (this.attached && this.uid) send({ t: 'shell', op: 'resize', tab: this.uid, shell_id: this.shellId, cols: p.cols, rows: p.rows });
        }
      } catch {}
    }, 80);
  }

  toggleMax() {
    this.maxed = !this.maxed;
    this.el.classList.toggle('max', this.maxed);
    this.maxBtn.setAttribute('aria-pressed', String(this.maxed));
    requestAnimationFrame(() => {
      this.pane.layout();
      this.fitSoon();
    });
  }

  async toggleHistory() {
    if (!this.uid) return;
    if (!this.histEl.hidden) {
      this.histEl.hidden = true;
      this.term?.focus();
      return;
    }
    this.histEl.hidden = false;
    this.histList.replaceChildren(h('div', { style: 'padding:12px;color:var(--dim);font-size:12px' }, 'Loading saved history…'));
    const r = await ask({ op: 'history', tab: this.uid, shell_id: this.shellId, limit: 60 });
    if (r.ok === false) {
      this.histList.replaceChildren(h('div', { style: 'padding:12px;color:var(--err);font-size:12px' }, r.error || 'Could not load history'));
      return;
    }
    this.histPath.textContent = String(r.history_path || '').replace(/^\/Users\/[^/]+/, '~');
    const evs = (r.events || []).filter((e) => e.text && (e.kind === 'input' || e.kind === 'run')).reverse();
    if (!evs.length) {
      this.histList.replaceChildren(h('div', { style: 'padding:12px;color:var(--dim);font-size:12px' }, 'No commands saved yet. Commands you or the agent run appear here (secrets automatically redacted).'));
      return;
    }
    this.histList.replaceChildren(...evs.map((ev) => h('button.sh-hrow', {
      type: 'button',
      title: 'Click to run again in this shell',
      onclick: () => {
        this.histEl.hidden = true;
        const cmd = ev.text + '\r';
        if (!sendShellInput(this.uid, cmd)) send({ t: 'shell', op: 'input', tab: this.uid, shell_id: this.shellId, data: cmd });
        toast('Sent: ' + ev.text, 'info');
        this.term?.focus();
      },
    },
      h('span.sh-hact.' + (ev.actor === 'agent' ? 'agent' : 'user'), {}, ev.actor === 'agent' ? 'Agent' : 'You'),
      h('span.sh-hcmd', {}, ev.text),
    )));
  }

  wireGrip() {
    let d = null;
    const grip = this.grip;
    grip.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      grip.setPointerCapture(e.pointerId);
      grip.classList.add('drag');
      const r = this.el.getBoundingClientRect();
      const host = this.pane.el.getBoundingClientRect();
      d = { y: e.clientY, h: r.height, hh: host.height };
      this.maxed = false;
      this.el.classList.remove('max');
      document.documentElement.classList.add('side-drag');
    });
    grip.addEventListener('pointermove', (e) => {
      if (!d) return;
      const px = Math.max(130, Math.min(d.hh * 0.78, d.h - (e.clientY - d.y)));
      const pct = Math.round((px / Math.max(1, d.hh)) * 1000) / 10 + '%';
      document.documentElement.style.setProperty('--shh', pct);
      store.set('shh', pct);
    });
    const end = () => {
      if (!d) return;
      d = null;
      grip.classList.remove('drag');
      document.documentElement.classList.remove('side-drag');
      requestAnimationFrame(() => { this.pane.layout(); this.fitSoon(); });
    };
    grip.addEventListener('pointerup', end);
    grip.addEventListener('pointercancel', end);
    grip.addEventListener('dblclick', () => {
      document.documentElement.style.removeProperty('--shh');
      store.set('shh', null);
      this.pane.layout();
      this.fitSoon();
    });
    const saved = store.get('shh', null);
    if (saved) document.documentElement.style.setProperty('--shh', saved);
  }
}

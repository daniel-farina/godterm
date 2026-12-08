import { $, h, on, emit, store, toast, uidOf, isDesk, isTouch, DESK, paintIcons, tcPaint, icon } from './util.js';
import { send, sendInput, KIND, conn, tool, gzOk } from './conn.js';
import { openSheet, closeSheet } from './sheet.js';
import { S, tabById, acctOf } from './state.js';
import { dlog } from './debuglog.js';
import { paintAvatar, HARNESS } from './avatar.js';
import { accountTitle, accountSub, setEmailsOn } from './emails.js';
import { ownTextarea } from './textinput.js';
import { Ebv, ebvAvailable, ebvShown, toggleEbv, openEbvUrl } from './ebv.js';
import { TabShell, shellShown, shellRunning, toggleShell, SHELL_ICON_SVG, pillLabelFor, decoratePromptWithShellContext } from './shell.js';
import { createTerminalLinks } from './links.js';
import { Reader } from './reader.js';
import { asksOf, askWhat, askWho, askAge, answerAsk } from './asks.js';
import {
  MAX_PANES, leaf, leafIds, containsLeaf, splitLeaf, removeLeaf, moveLeaf,
  nextFreePane, treeForCount, treeForPreset, validateTree, clampRatio, detectDropZone, dropZoneLabel,
} from './split.js';

const THEME = {
  background: '#1b1d21', foreground: '#d9d6cf', cursor: '#c9a46a', cursorAccent: '#1b1d21',
  selectionBackground: '#4a4f57', black: '#2a2d33', red: '#c07a6e', green: '#8fae7e', yellow: '#c9a46a',
  blue: '#7f99ad', magenta: '#a68ba8', cyan: '#7fa8a0', white: '#d9d6cf', brightBlack: '#62666e',
  brightRed: '#d08f83', brightGreen: '#a4c193', brightYellow: '#d9b884', brightBlue: '#97afc1',
  brightMagenta: '#bba1bd', brightCyan: '#96bdb4', brightWhite: '#eeebe4',
};
if (window.gtTheme?.active()?.xterm) Object.assign(THEME, window.gtTheme.active().xterm);
addEventListener('gt-theme', (e) => {
  const x = e.detail?.xterm;
  if (!x) return;
  Object.assign(THEME, x);
  for (const p of panes.list) if (p.term) p.term.options.theme = { ...THEME };
});
const FONT = 'ui-monospace, "SF Mono", Menlo, "Cascadia Mono", "DejaVu Sans Mono", monospace';
const MINF = 5, MAXF = 30;

const minF = () => (isDesk() ? 9 : MINF);
let wheelSaid = false;
let M = null, hinted = false, queuedSaid = false, cleared = 0, clearSaid = 0;
on('conn', (s) => { if (s === 'live') queuedSaid = false; });
on('input-lost', () => toast('Not connected for a while: some keys were not sent', 'warn'));

const isIosEmbed = () => {
  try {
    if (sessionStorage.getItem('gt.embed') === 'ios' || document.body?.classList.contains('embed-ios')) return true;
  } catch {}
  return !isDesk() && /iPhone|iPad|iPod/.test(navigator.userAgent) && !/Safari\//.test(navigator.userAgent);
};

// Avoid auto-resizing desktop PTYs from embedded iOS WKWebView: changing cols triggers SIGWINCH
// in Claude Code / Antigravity CLI, which clears the screen and replays the entire conversation.
// Users can still explicitly tap Size (`this.take`) to reflow the PTY if desired.
export const fitOn = () => !isDesk() && !isIosEmbed() && store.get('fitscreen', isTouch());

export const deskFit = () => isDesk() && store.get('deskfit', true);
const autoOn = () => fitOn() || deskFit();

export const prefFont = () => store.get('fontpref', null) || (isDesk() ? 14 : fitOn() ? 14 : 13);

const DEVICE = /iPhone/.test(navigator.userAgent) ? 'iPhone' : /iPad|Macintosh.*Mobile/.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1) ? 'iPad' : /Android/.test(navigator.userAgent) ? 'Android phone' : 'a browser';

const IDLE_MS = 5 * 60000;
let activeAt = Date.now(), idleT = 0, hiddenT = 0, myClient = null;
// Desktop windows should never randomly surrender their pane size just because the user read output
// for 5 minutes without pressing a key; keep the 5m idle yield for mobile/touch clients only.
const activeNow = () => !document.hidden && (isDesk() || Date.now() - activeAt < IDLE_MS);
function markActive() {
  const was = activeNow();
  activeAt = Date.now();
  clearTimeout(idleT);
  if (!isDesk()) idleT = setTimeout(() => emit('layout'), IDLE_MS + 500);
  if (!was) emit('layout');
}
addEventListener('touchstart', markActive, { capture: true, passive: true });
addEventListener('pointerdown', markActive, { capture: true, passive: true });
addEventListener('keydown', markActive, { capture: true, passive: true });
addEventListener('focus', () => {
  markActive();
  if (isDesk() && autoOn()) {
    for (const p of panes.visible()) {
      const t = tabById(p.id);
      if (p.yielded && (!t?.size_taken_by || t.size_taken_by === myClient)) {
        p.yielded = false;
        p.layout();
      }
    }
  }
}, { passive: true });

document.addEventListener('visibilitychange', () => {
  clearTimeout(hiddenT);
  if (document.hidden) {
    // Only release size from backgrounded mobile browsers so they don't keep a desktop tab narrow.
    if (!isDesk()) hiddenT = setTimeout(() => panes.list.forEach((p) => p.giveBack()), 60000);
  } else {
    markActive();
    if (isDesk() && autoOn()) {
      for (const p of panes.visible()) {
        const t = tabById(p.id);
        if (p.yielded && (!t?.size_taken_by || t.size_taken_by === myClient)) {
          p.yielded = false;
          p.layout();
        }
      }
    }
  }
});

const KB_SETTLE = 900;
let kbAt = -1e9, kbWas = false;
new MutationObserver(() => {
  const k = document.body.classList.contains('kb');
  if (k !== kbWas) { kbWas = k; kbAt = performance.now(); }
}).observe(document.body, { attributes: true, attributeFilter: ['class'] });

const ZOOM_SETTLE = 600;

const ENC = { DEFAULT: 'x10', SGR: 'sgr', SGR_PIXELS: 'sgr pixels' };

function metrics() {
  if (M) return M;
  let w = 0, hh = 0;
  try {
    const c = document.createElement('canvas').getContext('2d');
    c.font = `1000px ${FONT}`;
    const m = c.measureText('W');
    w = m.width / 1000;
    hh = ((m.fontBoundingBoxAscent || 0) + (m.fontBoundingBoxDescent || 0)) / 1000;
  } catch {}
  if (!w || !hh) {
    const sp = document.createElement('span');
    sp.style.cssText = `position:absolute;visibility:hidden;white-space:pre;font-family:${FONT};font-size:100px;line-height:normal`;
    sp.textContent = 'W'.repeat(40);
    document.body.append(sp);
    const r = sp.getBoundingClientRect();
    sp.remove();
    w = w || r.width / 40 / 100;
    hh = hh || r.height / 100;
  }
  return (M = { w, h: hh });
}

function trueLineHeight(t) {
  const cs = t._core?._charSizeService, st = cs?._measureStrategy;
  if (!st?.measure || st.gtPatched) return;
  const orig = st.measure.bind(st);
  st.measure = () => {
    const r = orig();
    const hh = metrics().h * t.options.fontSize;
    if (r && hh > 0) r.height = hh;
    return r;
  };
  st.gtPatched = true;
  cs.measure();
}

const SYM = { 0xba: [0x97, 0x8f], 0xb8: [0x80, 0x96], 0xb9: [0x96, 0xa0] }; 
const SYM_RE = /[\u23fa\u23f8\u23f9]/g, SYM_STR = { '\u23fa': '\u25cf', '\u23f8': '\u2016', '\u23f9': '\u25a0' };
const IOS = /iP(hone|ad|od)/.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
export function plainSymbols(d) {
  if (!IOS || d == null) return d;
  if (typeof d === 'string') return d.replace(SYM_RE, (c) => SYM_STR[c]);
  let out = d;
  for (let i = d.indexOf(0xe2); i >= 0 && i + 2 < d.length; i = d.indexOf(0xe2, i + 1)) {
    const r = d[i + 1] === 0x8f && SYM[d[i + 2]];
    if (!r) continue;
    if (out === d) out = Uint8Array.from(d);
    out[i + 1] = r[0]; out[i + 2] = r[1];
  }
  return out;
}

export async function copyText(text) {
  try { await navigator.clipboard.writeText(text); return true; } catch {}
  const ta = h('textarea', { style: 'position:fixed;top:0;left:0;opacity:0;font-size:16px', readonly: true });
  ta.value = text;
  document.body.append(ta);
  ta.select();
  let ok = false;
  try { ok = document.execCommand('copy'); } catch {}
  ta.remove();
  return ok;
}

export const returnNewline = () => !isDesk() && isTouch() && store.get('retkey', 'newline') === 'newline';
const NEWLINE = { codex: '\n', opencode: '\n' };
export function newlineFor(id) {
  const t = tabById(id), a = t && S.accounts.find((x) => x.account === t.account);
  return NEWLINE[t?.harness || a?.harness] || '\x1b\r';
}
let inputHook = (d) => d;
export const setInputHook = (fn) => (inputHook = fn);

export function sharingOf(t) {
  const a = t && S.accounts.find((x) => x.account === t.account);
  return a?.sharing ? { ...a.sharing, label: accountTitle(a) } : null;
}

export function paintSharingBtn(b, sh) {
  b.hidden = !sh;
  if (!sh) return;
  b.classList.toggle('sh-on', sh.state === 'on');
  b.classList.toggle('sh-off', sh.state === 'off');
  b.classList.toggle('sh-unk', sh.state === 'unknown');
  const say = sh.state === 'on' ? `${sh.product}: ON. Your conversations on this account may be used to train and improve models. Tap for how to turn it off.`
    : sh.state === 'off' ? `${sh.product}: off. ${sh.locked ? 'Your team keeps it off. ' : ''}Your conversations on this account are not used for training.`
    : `${sh.product}: could not be read yet. Tap for details.`;
  b.title = say;
  b.setAttribute('aria-label', say);
}

export function sharingSheet(id) {
  const t = tabById(id), sh = sharingOf(t);
  if (!sh) return;
  const ask = (op, extra = {}) => new Promise((res) => {
    const rid = 'sh' + Date.now();
    const off = on('msg:accounts', (m) => { if (m.id === rid) { off(); res(m); } });
    setTimeout(() => { off(); res({ ok: false, error: 'GodTerm did not answer in time' }); }, 15000);
    if (!send({ t: 'accounts', id: rid, op, account: t.account, ...extra })) res({ ok: false, error: 'not connected to GodTerm' });
  });
  const state = sh.state === 'on' ? 'ON: data from this account may be used to train and improve models.'
    : sh.state === 'off' ? (sh.locked ? 'OFF: your team has zero data retention, so it cannot be turned on here.' : 'OFF: your data is not used for training.')
    : 'Not known yet: GodTerm could not read it for this account.';
  const how = sh.how === 'slash'
    ? 'GodTerm can read this setting but not change it. Change it inside the tab with the /privacy command.'
    : "GodTerm can read this setting but not change it. Change it on the provider's page, then check again.";
  const done = (r, ok) => toast(r.ok === false ? (r.error || 'It did not work') : ok, r.ok === false ? 'error' : 'ok');
  const kids = [];
  if (sh.how === 'slash' && !sh.locked) {
    const ready = t.state === 'ready';
    kids.push(h('button.btn.pri', { disabled: !ready, title: ready ? '' : 'Wait until the tab is idle', onclick: async () => { closeSheet(); done(await ask('sharing_slash', { tab: uidOf(id) }), 'Typed /privacy in the tab'); } }, 'Type /privacy in this tab'));
  }
  if (sh.how === 'link' && sh.url) kids.push(h('button.btn.pri', { onclick: () => { window.open(sh.url, '_blank', 'noopener'); } }, 'Open the setting'));
  kids.push(h('button.btn', { onclick: async () => { closeSheet(); done(await ask('sharing_check'), 'Checking the setting again'); } }, 'Check again'));
  kids.push(h('button.btn', { onclick: closeSheet }, 'Close'));
  openSheet({ kind: 'confirm' }, h('div.sh-title', {}, h('span', {}, sh.product)),
    h('div.appr-q', {}, `${sh.label ? sh.label + ': ' : ''}${state} ${how}`),
    h('div.appr-btns', {}, ...kids));
}

const IGNORE_PORTS = new Set([7878, 7880, 52800]);
const ANSI_RE = /\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)/g;
const LOCAL_URL_RE = /\bhttps?:\/\/(?:localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1\]):(\d{2,5})(?:\/[^\s"'<>)\]]*)?/gi;
const OUT_DEC = typeof TextDecoder !== 'undefined' ? new TextDecoder('utf-8', { fatal: false }) : null;
const OUT_ENC = typeof TextEncoder !== 'undefined' ? new TextEncoder() : null;

function detectLocalUrl(raw) {
  if (!raw) return null;
  const text = typeof raw === 'string' ? raw : (raw instanceof Uint8Array && OUT_DEC ? OUT_DEC.decode(raw) : String(raw));
  if (text.indexOf(':') < 0) return null;
  const clean = text.replace(ANSI_RE, '');
  let found = null;
  for (const m of clean.matchAll(LOCAL_URL_RE)) {
    const port = Number(m[1]);
    if (port < 80 || port > 65535 || IGNORE_PORTS.has(port)) continue;
    const url = m[0].replace(/0\.0\.0\.0|\[::1\]/g, 'localhost').replace(/[.,;:!?]+$/, '');
    found = { port, url };
  }
  return found;
}

function concatOutputChunks(chunks, totalBytes) {
  if (!chunks.length) return new Uint8Array(0);
  if (chunks.length === 1) return chunks[0];
  if (chunks.every((c) => typeof c === 'string')) return chunks.join('');
  const parts = chunks.map((c) => (c instanceof Uint8Array ? c : OUT_ENC.encode(String(c))));
  const len = parts.reduce((n, p) => n + p.length, 0);
  const out = new Uint8Array(len);
  let off = 0;
  for (const p of parts) {
    out.set(p, off);
    off += p.length;
  }
  return out;
}

class Pane {
  constructor(i) {
    this.i = i;
    this.id = '';      
    this.cols = 0;
    this.rows = 0;
    this.ready = false;
    this.follow = true;
    this.unreadOut = false;
    this.userScrolling = false;
    this.snapping = false;
    this.el = h('div.pane', { 'data-i': i });
    this.name = h('span.pn', { draggable: 'true' }, 'Empty pane');
    this.dot = h('span.dot');
    this.av = h('span.av-h', { hidden: true });
    this.sz = h('span.sz');

    this.meta = h('span.pmeta', { onclick: (e) => {
      if (e.target.closest('.pm-git') && this.id) {
        e.stopPropagation();
        import('./diff.js').then((m) => m.diffDrawer(this.id));
        return;
      }
      const f = e.target.closest('.pm-dir')?.dataset.full;
      if (f) { navigator.clipboard?.writeText(f).then(() => toast('Copied ' + f, 'ok'), () => {}); e.stopPropagation(); }
    } });
    this.takeBtn = h('button.ib', { title: 'Take size: resize the tab to this pane', 'data-i': 'max', 'aria-pressed': 'false', onclick: () => this.toggleTake() });
    this.readerBtn = h('button.ib.rdr-tog', { type: 'button', title: 'Chat view: switch between readable chat transcript and live terminal', 'aria-label': 'Chat view', 'aria-pressed': 'false', 'data-i': 'reader', onclick: () => this.toggleReader() });
    this.ebvBtn = h('button.ib', { type: 'button', hidden: true, title: 'Embedded browser beside the terminal', 'aria-label': 'Embedded browser', 'aria-pressed': 'false', 'data-i': 'globe', onclick: () => toggleEbv(this.id) });
    this.shellBtnTx = h('span', {}, 'Shell');
    this.shellBtn = h('button.shell-pill', {
      type: 'button',
      hidden: true,
      title: 'Open shared shell terminal inside this tab (Cmd+J / Ctrl+Shift+`) — shared with agent, history saved locally',
      'aria-label': 'Open tab shell terminal',
      'aria-pressed': 'false',
      onclick: (e) => { e.stopPropagation(); toggleShell(this.id); },
    }, h('span', { style: 'display:inline-grid;place-items:center', html: SHELL_ICON_SVG }), this.shellBtnTx, h('i.sh-pdot', { 'aria-hidden': 'true' }));
    this.prevUrls = new Map();
    this.prevBtn = h('button.prev-pill', { type: 'button', hidden: true, onclick: (e) => { e.stopPropagation(); const p = this.prevUrls.get(this.id); if (p) openEbvUrl(this.id, p.url); } });
    this.shBtn = h('button.ib.sh', { type: 'button', hidden: true, 'data-i': 'shieldalert', onclick: (e) => { e.stopPropagation(); sharingSheet(this.id); } });
    this.rt = h('button.rt-b', { type: 'button', hidden: true, onclick: (e) => { e.stopPropagation(); const r = e.currentTarget.getBoundingClientRect(); if (this.id) emit('routemenu', this.id, { x: r.left, y: r.bottom + 4 }); } });
    this.closeBtn = h('button.ib.pane-close', {
      type: 'button',
      hidden: true,
      title: 'Close split pane (keeps tab running)',
      'aria-label': 'Close split pane',
      'data-i': 'x',
      onclick: (e) => { e.stopPropagation(); panes.closePane(this.i); },
    });
    this.head = h('div.pane-head', {}, this.av, this.dot, this.name, this.rt, this.meta, this.sz, this.shBtn,
      h('button.ib.zb', { title: 'Smaller font', onclick: () => this.zoom(-1) }, 'A-'),
      h('button.ib.zb', { title: 'Larger font', onclick: () => this.zoom(1) }, 'A+'),
      h('button.ib.zb', { title: 'Back to this device\'s font size (smaller when the tab does not fit)', onclick: () => this.zoom(0) }, 'Fit'),
      this.readerBtn, this.takeBtn, this.prevBtn, this.shellBtn, this.ebvBtn,
      h('button.ib', { title: 'Tab options', 'data-i': 'dots', onclick: (e) => { const r = e.currentTarget.getBoundingClientRect(); if (this.id) emit('tabmenu', this.id, { x: r.right - 320, y: r.bottom + 4 }); } }),
      this.closeBtn);
    this.host = h('div.xt');

    this.stash = new Map();
    this.msg = h('div.pane-msg', {}, 'Pick a tab to watch it');

    this.hint = h('button.pane-hint', { hidden: true, onclick: (e) => {
      e.stopPropagation();

      if (this.yielded && autoOn() && !this.take) { this.yielded = false; this.layout(); return; }
      this.toggleTake();
    } });

    this.fzSize = h('span.fz-n', { 'aria-live': 'polite' });
    this.fz = h('div.fzoom', { role: 'toolbar', 'aria-label': 'Text size' },
      h('button', { type: 'button', 'aria-label': 'Smaller text', onclick: (e) => { e.stopPropagation(); this.step(-1); } }, 'A-'),
      this.fzSize,
      h('button', { type: 'button', 'aria-label': 'Larger text', onclick: (e) => { e.stopPropagation(); this.step(1); } }, 'A+'),
      this.fzFit = h('button.fz-fit', { type: 'button', 'aria-label': 'Fit the text to the screen', onclick: (e) => { e.stopPropagation(); this.step(0); } }, 'Fit'));
    this.reader = new Reader(this);
    this.body = h('div.pane-body', {}, this.host, this.reader.el, this.msg, this.hint, this.fz);

    this.authBar = h('div.auth-bar', { hidden: true, role: 'alert' });
    this.authKey = '';
    this.authDismissed = '';
    this.lease = h('div.lease-bar', { hidden: true });
    this.ebv = new Ebv(this);
    this.split = h('div.pane-split', {}, this.body, this.ebv.grip, this.ebv.el);
    this.shell = new TabShell(this);
    this.qwenBar = h('div.pane-qwen-bar', { hidden: true, role: 'region', 'aria-label': 'Qwen4 controls for this pane' });
    this.ask = h('div.ask-bar', { hidden: true, role: 'region', 'aria-label': 'GodTerm needs your OK' });
    this.dropBadge = h('span.dz-badge', {}, 'Split Right');
    this.dropZone = h('div.drop-zone', { hidden: true, 'aria-hidden': 'true' }, this.dropBadge);
    this.el.append(this.head, this.authBar, this.lease, this.ask, this.split, this.shell.grip, this.shell.el, this.qwenBar, this.dropZone);
    paintIcons(this.head);
    this.el.addEventListener('pointerdown', () => {
      panes.focus(this.i);
      if (this.yielded && autoOn() && isDesk() && !this.take) {
        this.yielded = false;
        this.layout();
      }
    }, true);

    on('pane-font', (p) => p === this && this.paintZoom());
    this.wake();

    this.term = null;
    this.touch();
    this.dnd();

    new ResizeObserver(() => {
      if (!document.documentElement.classList.contains('side-drag')
        && !document.documentElement.classList.contains('split-drag')) {
        this.layout();
      }
    }).observe(this.body);
  }

  ensureTerm() { if (!this.term) this.makeTerm(); }

  makeTerm() {
    if (!this.host.isConnected) this.body.prepend(this.host);
    const defaultScrollback = isDesk() ? 2000 : 600;
    const savedScrollback = store.get('scrollback', null);
    const scrollback = savedScrollback ? (isDesk() ? +savedScrollback : Math.min(+savedScrollback, 1000)) : defaultScrollback;
    const links = createTerminalLinks();
    const t = new Terminal({
      fontFamily: FONT, fontSize: 13, lineHeight: 1.0, scrollback, theme: THEME,
      allowProposedApi: true, macOptionIsMeta: true, cursorBlink: false, drawBoldTextInBrightColors: false,
      minimumContrastRatio: 1, rescaleOverlappingGlyphs: true, customGlyphs: true, cols: 80, rows: 24,
      linkHandler: links.linkHandler,
    });
    this.term = t;
    t.open(this.host);
    trueLineHeight(t);
    try { t.loadAddon(new Unicode11Addon.Unicode11Addon()); t.unicode.activeVersion = '11'; } catch {}
    links.attach(t);
    this.fit = new FitAddon.FitAddon();
    t.loadAddon(this.fit);

    try {
      const core = t._core, sl = core.scrollLines;
      if (typeof sl === 'function') core.scrollLines = function (n, ...a) { return Number.isFinite(n) ? sl.call(this, n, ...a) : undefined; };
    } catch {}

    const unstick = () => { try { const v = t._core.viewport; if (v?._ignoreNextScrollEvent) v._ignoreNextScrollEvent = false; } catch {} };
    this.host.addEventListener('wheel', (e) => {
      unstick();
      if (e.deltaY < 0) {
        this.follow = false;
        this.paintJump();
      } else if (e.deltaY > 0) {
        requestAnimationFrame(() => {
          if (!this.scrolledBack()) {
            this.follow = true;
            this.unreadOut = false;
            this.paintJump();
          }
        });
      }
    }, { capture: true, passive: true });
    this.host.addEventListener('pointerdown', unstick, { capture: true, passive: true });
    this.gpu();
    t.onData((d) => this.input(inputHook(d === '\r' && returnNewline() ? newlineFor(this.id) : d, this)));

    t.attachCustomKeyEventHandler((e) => {
      if (e.key !== 'Enter' || !e.shiftKey || e.ctrlKey || e.altKey || e.metaKey || e.isComposing) return true;
      if (e.type === 'keydown') { e.preventDefault(); this.input(inputHook(newlineFor(this.id), this)); }
      return false;
    });

    if (isTouch()) t.gtMirror = ownTextarea(t, this.host, (d, how) => this.typed(d, how));
    t.onBinary((d) => this.input(Uint8Array.from(d, (c) => c.charCodeAt(0) & 255)));

    this.host.addEventListener('paste', (e) => {
      const files = [...(e.clipboardData?.files || [])].filter((f) => f.type.startsWith('image/'));
      if (!files.length || !this.id) return;
      e.preventDefault(); e.stopPropagation();
      import('./images.js').then((m) => m.sendImages(files, this));
    }, true);

    try {
      t.parser.registerCsiHandler({ final: 'J' }, (params) => {
        if (params[0] !== 3) return false;
        cleared++;
        if (!clearSaid || performance.now() - clearSaid > 60000) { clearSaid = performance.now(); dlog('term', `kept the history through ${cleared} "erase saved lines" so far`); }
        return true;
      });
    } catch {}
    t.onScroll(() => {
      if (this.snapping) return;
      const buf = t.buffer.active;
      if (this.follow && !this.userScrolling && buf.type === 'normal' && buf.viewportY < buf.baseY) {
        this.snapping = true;
        try { t.scrollToBottom(); } finally { this.snapping = false; }
        return;
      }
      if (!this.scrolledBack()) {
        this.follow = true;
        this.unreadOut = false;
      }
      this.paintJump();
      if (this.held && !this.scrolledBack()) this.unhold();
    });
    t.onWriteParsed(() => {
      if (this.follow && !this.userScrolling) {
        this.snapLatest();
      }
      this.paintJump();
      this.showCursor();
    });
    t.buffer.onBufferChange(() => {
      if (this.follow && !this.userScrolling) this.snapLatest();
      this.paintJump();
    });
  }

  gpu() {
    this.gl = null;
    if (store.get('webgl', true) && window.WebglAddon) {
      try {
        const g = new WebglAddon.WebglAddon();

        g.onContextLoss(() => { g.dispose(); if (this.gl === g) { this.gl = null; this.renderer = 'dom'; this.glRetry = (this.glRetry || 0) + 1; if (this.glRetry <= 2) setTimeout(() => { if (!this.gl && this.term) { this.gpu(); this.term.refresh(0, this.term.rows - 1); } }, 1500); } });
        this.term.loadAddon(g);
        this.gl = g;
        this.renderer = 'webgl';
      } catch { this.renderer = 'dom'; }
    } else this.renderer = 'dom';
  }

  swap(id) {
    const keep = !isDesk() && this.id && this.ready && this.sid && this.term;
    if (keep) {
      try { this.gl?.dispose(); } catch {}
      this.gl = null;
      this.host.hidden = true;
      this.stash.set(this.id, { term: this.term, host: this.host, fit: this.fit, sid: this.sid, pos: this.pos, cols: this.cols, rows: this.rows });
    }
    const c = id && this.stash.get(id);
    if (c) this.stash.delete(id);

    // Keep at most 1 stashed terminal on mobile (down from 3) to free WKWebView/browser RAM
    while (this.stash.size > 1) {
      const [k, o] = this.stash.entries().next().value;
      this.stash.delete(k);
      o.term.dispose(); o.host.remove();
    }
    if (c) {
      Object.assign(this, { term: c.term, host: c.host, fit: c.fit, cols: c.cols, rows: c.rows });
      this.host.hidden = false;
      this.term.options.theme = { ...THEME };
      this.gpu();
      return c;
    }
    if (keep) {
      this.host = h('div.xt');
      this.makeTerm();
    }
    return null;
  }

  disposeTerm() {
    try { this.gl?.dispose(); } catch {}
    this.gl = null;
    if (this.term) {
      try { this.term.dispose(); } catch {}
      this.term = null;
    }
    this.fit = null;
    this.ready = false;
    this.from = null;
    for (const [, o] of this.stash) {
      try { o.term.dispose(); } catch {}
      o.host?.remove();
    }
    this.stash.clear();
    if (this.host) this.host.textContent = '';
  }

  get sizing() { return this.take || (autoOn() && !!this.id && !this.yielded && activeNow()); }

  giveBack() {
    clearTimeout(this.rsT);
    if (!this.sent || !this.id) { this.sent = false; return; }
    send({ t: 'resize', tab: uidOf(this.id), release: true });
    this.sent = false;
  }

  flushInputQueue() {
    if (this.inT) { clearTimeout(this.inT); this.inT = 0; }
    if (!this.inQ) return;
    const d = this.inQ;
    this.inQ = '';
    if (!this.id) return;
    const r = sendInput(uidOf(this.id), d);
    if (r === 'dropped') toast('Not connected: input not sent', 'warn');
    else if (r === 'queued' && !queuedSaid) { queuedSaid = true; toast('Reconnecting: your keys go out once it is back', 'info'); }
  }

  typed(d, how) {
    if (how === 'paste') { this.flushInputQueue(); this.paste(d); return; }
    if (how === 'enter') { this.flushInputQueue(); this.input(inputHook(returnNewline() ? newlineFor(this.id) : '\r', this)); return; }
    if (how === 'del') { this.input(d, true); return; }

    const nl = how === 'text' && /\r?\n/.test(d);
    const txt = nl ? d.replace(/\r?\n/g, newlineFor(this.id)) : d;
    const out = inputHook(txt, this);
    this.input(out, true);

    if (out !== txt) this.term.gtMirror?.reset();
    this.scrollToLatest();
  }

  input(d, mirrored = false) {
    if (!mirrored) this.term?.gtMirror?.commit();
    if (!this.id || d == null || d === '' || !this.term) return;
    if (this.readOnly()) return;
    if (this.yielded) { this.yielded = false; this.layout(); }

    const pg = d === '\x1b[5~' ? 1 : d === '\x1b[6~' ? -1 : 0;
    if (pg && this.scrollPath() === 'app') {
      if (pg > 0) this.follow = false;
      this.appBack = Math.max(0, (this.appBack || 0) + pg * Math.max(1, this.term.rows));
      dlog('term', `page ${pg > 0 ? 'up' : 'down'} to the app in ${this.id}, ${this.appBack} up now`);
      this.paintJump();
      if (!this.appBack) this.unhold();
    } else if (this.appBack) { this.appBack = 0; this.paintJump(); this.unhold(); }
    // Coalesce rapid touch-keyboard typing / autocorrect delete+insert bursts (20ms window)
    // into a single WebSocket frame while flushing Enter/Esc/Ctrl sequences immediately.
    const batchable = mirrored && !/[\r\n\x00-\x1f]/.test(d);
    if (batchable) {
      this.inQ = (this.inQ || '') + d;
      if (!this.inT) this.inT = setTimeout(() => this.flushInputQueue(), 20);
      return;
    }
    this.flushInputQueue();
    const r = sendInput(uidOf(this.id), d);
    if (r === 'dropped') toast('Not connected: input not sent', 'warn');
    else if (r === 'queued' && !queuedSaid) { queuedSaid = true; toast('Reconnecting: your keys go out once it is back', 'info'); }
  }

  paste(text) { if (this.id) this.term.paste(text); }

  async pasteThenEnter(text) {
    const id = this.id;
    if (!id) return;
    const enriched = decoratePromptWithShellContext(id, String(text));
    this.paste(enriched);
    const tail = enriched.replace(/\s+/g, ' ').trim().slice(-20);
    const t0 = performance.now();
    while (performance.now() - t0 < 1500) {
      await new Promise((r) => setTimeout(r, 60));
      if (this.id !== id) return;
      if (tail && this.screenText().replace(/\s+/g, ' ').includes(tail)) break;
    }
    await new Promise((r) => setTimeout(r, 60));
    if (this.id === id) this.input('\r');
  }

  screenText() {
    const b = this.term.buffer.active, out = [];
    for (let i = b.baseY; i < b.baseY + this.term.rows; i++) out.push(b.getLine(i)?.translateToString(true) || '');
    return out.join('\n');
  }

  beginSwap() {
    clearTimeout(this.loadMsgT);
    clearTimeout(this.revealT);
    if (this.host) {
      this.host.classList.remove('reveal');
      this.host.classList.add('swapping');
    }
  }

  finishSwap(fade = true) {
    clearTimeout(this.loadMsgT);
    clearTimeout(this.revealT);
    if (!this.host) return;
    if (!this.host.classList.contains('swapping')) return;
    if (!fade) {
      this.host.classList.remove('swapping', 'reveal');
      return;
    }
    this.host.classList.add('reveal');
    requestAnimationFrame(() => {
      if (!this.host) return;
      this.host.classList.remove('swapping');
      this.revealT = setTimeout(() => this.host?.classList.remove('reveal'), 140);
    });
  }

  setTab(id) {
    if (this.id === id) return;
    this.flushInputQueue();
    const typing = this.host.contains(document.activeElement);
    this.giveBack();
    this.yielded = false;
    this.downRows = 0;
    this.appBack = 0;
    this.held = false;
    this.follow = true;
    this.unreadOut = false;
    this.userScrolling = false;
    const kept = this.swap(id || '');
    this.id = id || '';
    this.ready = false;
    this.sid = null;
    this.from = kept ? { sid: kept.sid, pos: kept.pos } : null;
    clearTimeout(this.loadMsgT);
    if (!kept) {
      // Hide terminal BEFORE clear() so scrollTop=0 + term.reset() never flash or jump visibly
      this.beginSwap();
      if (this.term) this.clear();
    } else {
      this.finishSwap(false);
    }
    this.body.scrollLeft = this.body.scrollTop = 0;
    this.take = !!store.get('take.' + this.id, false);
    this.takeBtn.setAttribute('aria-pressed', this.take);
    if (!this.id) {
      this.finishSwap(false);
      this.msg.textContent = 'Pick a tab to watch it';
      this.msg.hidden = false;
    } else if (kept) {
      this.msg.hidden = true;
    } else {
      // Only show "Loading…" if snapshot takes >180ms (local switches complete in ~10ms with zero flash)
      this.msg.hidden = true;
      const targetId = this.id;
      this.loadMsgT = setTimeout(() => {
        if (!this.ready && this.id === targetId) {
          this.msg.textContent = 'Loading…';
          this.msg.hidden = false;
        }
      }, 180);
    }
    this.paintHead();
    if (kept) this.layout();
    this.ebv.sync();
    this.shell.sync();
    this.reader.onTabChange();

    if (typing && !this.reader.open && !this.host.contains(document.activeElement)) this.term.focus();
  }

  toggleReader(force) {
    const next = force != null ? !!force : !this.reader.open;
    this.reader.setOpen(next);
    this.el.classList.toggle('reader-on', next);
    this.readerBtn.setAttribute('aria-pressed', String(next));
    emit('reader-mode', this, next);
  }

  shellPaint() {
    const has = !!this.id;
    const shown = has && shellShown(this.id);
    const info = has ? pillLabelFor(this.id) : { text: 'Shell', live: false, failed: false };
    const live = info.live || (has && !!this.shell?.running);
    const failed = info.failed || (has && !!this.shell?.failed);
    this.shellBtn.hidden = !has;
    this.shellBtn.setAttribute('aria-pressed', shown ? 'true' : 'false');
    this.shellBtn.classList.toggle('live', live);
    this.shellBtn.classList.toggle('err', failed);
    if (this.shellBtnTx) this.shellBtnTx.textContent = info.text;
    emit('shell-mode', this, shown, live);
  }

  ebvPaint() {
    const on = ebvAvailable() && !!this.id;
    this.ebvBtn.hidden = !on;
    this.ebvBtn.setAttribute('aria-pressed', on && ebvShown(this.id) ? 'true' : 'false');
    this.paintPreview();
  }
  paintPreview() {
    const p = this.id ? this.prevUrls.get(this.id) : null;
    this.prevBtn.hidden = !p;
    if (p) {
      this.prevBtn.textContent = 'Preview :' + p.port;
      this.prevBtn.title = 'Open ' + p.url + (ebvAvailable() ? ' in Embedded browser' : ' in browser');
    }
  }
  scanLocalUrl(raw) {
    if (!this.id) return;
    const hit = detectLocalUrl(raw);
    if (!hit) return;
    const prev = this.prevUrls.get(this.id);
    if (prev && prev.url === hit.url) return;
    this.prevUrls.set(this.id, hit);
    this.paintPreview();
  }

  paintHead() {
    this.ebvPaint();
    this.shellPaint();
    const t = tabById(this.id);
    this.name.textContent = t ? t.name : this.id ? this.id : 'Empty pane';
    this.dot.className = 'dot ' + (t ? t.state : '');
    paintAvatar(this.av, t, 'sm');

    this.el.classList.toggle('empty', !this.id);
    tcPaint(this.el, t);
    this.sz.textContent = this.cols ? `${this.cols}x${this.rows}` : '';

    for (const b of this.head.querySelectorAll('button.ib:not(.sh)')) {
      if (b.dataset.t0 == null) b.dataset.t0 = b.title;
      b.disabled = !t;
      b.title = t ? b.dataset.t0 : 'Pick a tab for this pane first';
    }
    this.paintMeta(t);
    const sh = sharingOf(t), shKey = sh ? [sh.state, sh.locked].join() : '';
    if (shKey !== this.shKey) { this.shKey = shKey; paintSharingBtn(this.shBtn, sh); }
    if (this.id && !t && S.tabs.length) { this.msg.textContent = 'This tab is closed'; this.msg.hidden = false; }
    else if (t?.conversation_lost) this.paintLost(t);
    else if (t?.route?.state === 'blocked') this.paintRouteBlock(t);

    else if (t && this.ready && t.running === false && !this.screenText().trim()) {
      this.msg.textContent = `Not running (${t.state || 'stopped'}): its options can reopen it`;
      this.msg.hidden = false;
      this.idleMsg = true;
    } else if (this.idleMsg && this.ready) { this.idleMsg = false; this.msg.hidden = true; }
    if (!t?.conversation_lost && this.lostKey) { this.lostKey = ''; this.msg.hidden = true; this.msg.textContent = ''; }
    if (t?.route?.state !== 'blocked' && this.rbKey) { this.rbKey = ''; this.msg.hidden = true; this.msg.textContent = ''; }
    const rt = t?.route;
    this.rt.hidden = !rt;
    if (rt) {
      const warn = rt.state !== 'on' && rt.state !== 'idle';
      this.rt.textContent = 'via ' + rt.name;
      this.rt.dataset.s = warn ? 'warn' : 'on';
      this.rt.title = warn ? 'Route ' + rt.name + ': ' + (rt.detail || rt.state) : 'This tab\'s agent goes through the route ' + rt.name + '. Tap to change';
    }
    this.paintAuth(t);
    this.paintLease(t);
    this.paintAsk();
  }

  paintAuth(t) {
    const a = t ? acctOf(t.account) : null;
    const expired = !!(t && (t.auth_expired || a?.login_state === 'expired' || a?.login_state === 'logged_out'));
    if (!expired) {
      this.authDismissed = '';
      if (this.authKey) {
        this.authKey = '';
        this.authBar.hidden = true;
        this.authBar.replaceChildren();
      }
      return;
    }
    const sig = [t.id, t.account, t.auth_message || '', a?.login_state || ''].join('|');
    if (this.authDismissed === sig) {
      this.authBar.hidden = true;
      return;
    }
    const flowActive = !!(a?.auth_flow && !['done', 'failed'].includes(a.auth_flow.stage));
    const acctName = accountTitle(a) || t.account_label || '';
    const harnessName = HARNESS[t.harness || a?.harness] || 'Claude';
    const key = [sig, acctName, flowActive ? a.auth_flow.stage : '', t.running !== false].join('|');
    if (key === this.authKey) {
      this.authBar.hidden = false;
      return;
    }
    this.authKey = key;

    const headline = t.auth_message
      ? `${harnessName} signed out — ${t.auth_message}`
      : a?.login_state === 'expired'
        ? `${acctName || harnessName} session expired`
        : `${acctName || harnessName} is signed out`;
    const subText = acctName && !headline.includes(acctName) ? acctName : '';
    const canSlash = t.running !== false && (!t.harness || ['claude', 'grok', 'codex'].includes(t.harness));
    const sev = a?.login_state === 'expired' || t.auth_expired ? 'err' : 'warn';

    const reloginBtn = h('button.btn.pri.sm.auth-relogin', {
      type: 'button',
      onclick: (e) => {
        e.stopPropagation();
        if (t.account != null) import('./accounts.js').then((m) => m.reloginAccount(t.account));
      },
    }, flowActive ? 'Continue sign-in' : 'Re-login');

    const slashBtn = canSlash ? h('button.btn.sm.auth-slash', {
      type: 'button',
      title: 'Send /login directly into this terminal',
      onclick: (e) => {
        e.stopPropagation();
        if (this.reader?.open) this.toggleReader(false);
        const uid = uidOf(t.id);
        if (uid) {
          sendInput(uid, '/login\r');
          toast('Sent /login to terminal', 'info');
          this.term?.focus();
        }
      },
    }, 'Run /login') : null;

    const closeBtn = h('button.ib.auth-x', {
      type: 'button',
      title: 'Dismiss until re-triggered',
      'aria-label': 'Dismiss sign-in banner',
      html: icon('x'),
      onclick: (e) => {
        e.stopPropagation();
        this.authDismissed = sig;
        this.authBar.hidden = true;
      },
    });

    this.authBar.className = 'auth-bar ' + sev;
    this.authBar.replaceChildren(
      h('span.auth-ic', { 'aria-hidden': 'true', html: icon('shieldalert') }),
      h('div.auth-tx', {},
        h('b.auth-h', {}, headline),
        subText ? h('span.auth-sub', {}, subText) : null),
      h('div.auth-acts', {}, reloginBtn, slashBtn, closeBtn),
    );
    this.authBar.hidden = false;
  }

  paintAsk() {
    const list = asksOf(this.id);
    const key = list.map((a) => [a.id, a.question, askAge(a)].join('|')).join('\n');
    if (key === this.askKey) return;
    this.askKey = key;
    if (!list.length) { this.ask.hidden = true; this.ask.replaceChildren(); return; }
    const btn = (a, label, choice, cls) => h('button.btn' + cls, { type: 'button', 'data-c': choice, onclick: (e) => { e.stopPropagation(); answerAsk(a, choice); toast('Answered ' + choice, 'ok'); } }, label);
    this.ask.replaceChildren(...list.map((a) => h('div.ask', { 'data-id': a.id },
      h('div.ask-t', {}, h('b', {}, 'GodTerm needs your OK: ' + askWhat(a)), h('span.ask-w', {}, [askWho(a), askAge(a)].filter(Boolean).join(' · '))),
      h('div.ask-q', {}, a.question || ''),
      h('div.ask-b', {}, btn(a, 'Yes', 'yes', '.pri'), btn(a, 'No', 'no', ''), h('span.ask-n', {}, 'Not a prompt in the terminal: answer it here')))));
    this.ask.hidden = false;
  }

  paintLost(t) {
    const l = t.conversation_lost;
    const key = [t.id, l.folder, l.conversation].join('|');
    this.msg.hidden = false;
    if (key === this.lostKey) return;
    this.lostKey = key;
    this.msg.replaceChildren(h('div.lost', {}, h('div.lost-t', {}, 'Conversation not found for ' + l.folder),
      h('div.lost-s', {}, l.why + '. If the project moved or was renamed, point the tab at its folder.'),
      h('button.btn.pri', { type: 'button', onclick: () => import('./manage.js').then((m) => m.relinkSheet(t.id)) }, 'Where is this project now?')));
  }

  paintMeta(t) {
    const g = t?.git_facts;
    const git = g?.branch ? [g.branch, g.dirty ? g.dirty + ' changed' : '', g.unpushed ? '↑' + g.unpushed : '', g.behind ? '↓' + g.behind : ''].filter(Boolean).join(' ') : '';

    const a = t && S.accounts.find((x) => x.account === t.account);
    const acctTitle = accountTitle(a) || t?.account_label || '';
    const subEmail = accountSub(a);
    const bits = t ? [
      t.folder && ['pm-dir', t.folder, t.folder_full || t.folder],
      acctTitle && ['pm-acct', acctTitle],
      subEmail && ['pm-email', subEmail],
      t.model && ['pm-model', t.model + (t.effort ? ' · ' + t.effort : '')],
      git && ['pm-git', git],
      t.state && ['pm-state', t.state],
    ].filter(Boolean) : [];
    const key = JSON.stringify(bits);
    if (key === this.metaKey) return;
    this.metaKey = key;
    this.metaEls = bits.map(([c, v, full]) => c === 'pm-email' ? h('button.pm-email', { type: 'button', title: 'Hide account emails', 'aria-label': 'Hide account emails', onclick: () => setEmailsOn(false) }, v) : full ? h('span.' + c, { 'data-full': full, title: 'Copy ' + full }, h('span', {}, v), h('span', { html: icon('copy') })) : h('span.' + c, { title: v }, v));
    this.meta.replaceChildren(...this.metaEls);
    this.fitHead();
  }

  fitHead() {
    const head = this.head, W = head.clientWidth;
    if (!W || !this.metaEls) return;
    this.meta.replaceChildren(...this.metaEls);
    this.el.classList.remove('tight');
    head.classList.add('measuring');
    const fits = () => head.scrollWidth <= head.clientWidth + 1;
    for (const c of ['pm-email', 'pm-acct', 'pm-model', 'pm-git', 'pm-dir']) {
      if (fits()) break;
      this.meta.querySelector('.' + c)?.remove();
    }
    if (!fits()) this.el.classList.add('tight');
    head.classList.remove('measuring');
  }

  paintRouteBlock(t) {
    const key = [t.id, t.route.name, t.route.detail].join('|');
    this.msg.hidden = false;
    if (key === this.rbKey) return;
    this.rbKey = key;
    import('./route.js').then((m) => { if (this.rbKey === key) this.msg.replaceChildren(m.routeBlockCard(t)); });
  }

  paintLease(t) {
    const l = t?.lease;
    const key = l ? JSON.stringify(l) : '';
    if (key === this.leaseKey) return;
    this.leaseKey = key;
    if (!l) { this.lease.hidden = true; this.lease.replaceChildren(); return; }
    const uid = uidOf(this.id);
    const act = async (op, done) => {
      const r = await tool('sync_lease', { tab: uid, op });
      if (r.ok === false || r.error) toast(r.error || r.result?.error || 'It did not work', 'error');
      else toast(r.result?.say || done, 'ok');
    };
    const btn = (label, fn) => h('button.btn.sm', { type: 'button', onclick: (e) => { e.stopPropagation(); fn(); } }, label);
    const takeOver = () => {
      const yes = () => { closeSheet(); act('take_over', 'Taking it over'); };
      openSheet({ kind: 'confirm' }, h('div.sh-title', {}, h('span', {}, 'Take over')),
        h('div.appr-q', {}, `Take over this conversation from ${l.owner || 'the other machine'} now? It stops writing it there; anything it never pushed becomes a fork.`),
        h('div.appr-btns', {}, h('button.btn.pri', { onclick: yes }, 'Yes'), h('button.btn', { onclick: closeSheet }, 'No')));
    };
    const kids = [];
    if (l.state === 'waiting') kids.push(h('div.lb-t', {}, 'Checking who owns this conversation...'));
    else if (l.state === 'read_only') {
      const head = l.resumable && l.note ? '' : l.owner ? `Owned by ${l.owner}${l.active && l.active !== 'no heartbeat seen' ? ', ' + l.active : ''}` : '';
      if (head) kids.push(h('div.lb-t', {}, head));
      if (l.note) kids.push(h('div.lb-n', {}, l.note));
      if (l.offline) kids.push(h('div.lb-n.warn', {}, 'Offline: as last seen'));
      if (l.busy) kids.push(h('div.lb-n', {}, l.busy));
      const btns = [];
      if (l.resumable) btns.push(btn('Resume here', () => act('resume', 'Resuming here')));
      else {
        if (l.requested) btns.push(h('span.lb-n', {}, `Asked ${l.owner || 'the owner'} for it`));
        else btns.push(btn('Request take over', () => act('request', 'Asked for it')));
        btns.push(btn('Take over now', takeOver));
        if (l.offline) btns.push(btn('Work offline anyway', () => act('offline', 'Working offline')));
      }
      if (l.fork) btns.push(btn('Open fork ' + String(l.fork).slice(0, 8), () => act('open_fork', 'Opened the fork')));
      kids.push(h('div.lb-b', {}, btns));
    } else kids.push(h('div.lb-t', {}, String(l.banner || '').trim() || 'This conversation is moving to another machine'));
    this.lease.className = 'lease-bar ' + l.state;
    this.lease.replaceChildren(...kids);
    this.lease.hidden = false;
  }

  readOnly() {
    const l = tabById(this.id)?.lease;
    if (!l || l.state === 'offline') return false;
    const now = Date.now();
    if (now - (this.roSaid || 0) > 3000) {
      this.roSaid = now;
      toast(l.state === 'read_only' ? `Read only: ${l.owner || 'another machine'} has this conversation` : 'Input is blocked while this conversation moves', 'warn');
    }
    return true;
  }

  clear(fn) {
    this.dropOutputQueue();
    if (this.clearing) { if (fn) this.clearing.push(fn); return; }
    const el = this.term?.element?.querySelector('.xterm-viewport');
    if (!el || !el.scrollTop) { this.term?.reset(); fn?.(); return; }
    el.scrollTop = 0;
    this.clearing = fn ? [fn] : [];
    requestAnimationFrame(() => {
      const q = this.clearing;
      this.clearing = null;
      this.term?.reset();
      for (const f of q) f();
    });
  }

  snapshot(m) {
    this.ensureTerm();
    this.beginSwap();
    this.clear(() => {

      this.sid = m.sid || null;
      this.pos = m.pos || 0;
      this.from = null;
      this.cols = m.cols || this.cols || 80;
      this.rows = m.rows || this.rows || 24;
      this.term.resize(this.cols, this.rows);
      this.ready = true;
      this.appBack = 0;

      const gen = (this.gen = (this.gen || 0) + 1);
      this.scanLocalUrl(m.data || '');
      this.paintHead();
      this.layout();
      this.term.write(plainSymbols(m.data || ''), () => {
        if (this.gen !== gen) return;
        this.scrollToLatest();
        if (this.ready) {
          clearTimeout(this.loadMsgT);
          this.msg.hidden = true;
          this.wake();
        }
        this.finishSwap(true);
        const b = this.term.buffer.active;
        dlog('term', `snapshot ${this.id} ${this.cols}x${this.rows}: ${b.type} buffer, ${b.baseY} history lines`);
      });
      // Safety fallback in case snapshot payload is empty and write callback doesn't schedule
      this.revealT = setTimeout(() => {
        if (this.gen === gen) this.finishSwap(true);
      }, 450);
    });
  }

  dropOutputQueue() {
    if (this.outRaf) { cancelAnimationFrame(this.outRaf); this.outRaf = 0; }
    if (this.outT) { clearTimeout(this.outT); this.outT = 0; }
    this.outQ = [];
    this.outBytes = 0;
  }

  flushOutput() {
    this.outRaf = 0;
    this.outT = 0;
    if (!this.ready || !this.term || !this.outQ?.length) return;
    // Coalesce queued Uint8Array chunks into a single write per frame without stringifying binary bytes.
    const chunk = concatOutputChunks(this.outQ, this.outBytes);
    this.outQ = [];
    this.outBytes = 0;
    const shouldFollow = this.follow && !this.userScrolling;
    this.term.write(plainSymbols(chunk), () => {
      if (!this.term || !this.ready) return;
      if (shouldFollow && this.follow && !this.userScrolling) {
        this.snapLatest();
      } else if (!this.follow && this.scrolledBack()) {
        this.unreadOut = true;
        this.paintJump();
      }
    });
  }

  output(bytes) {
    if (this.clearing) { this.clearing.push(() => this.output(bytes)); return; }
    if (!this.ready) return;
    this.pos += bytes.length;
    this.scanLocalUrl(bytes);
    if (!this.outQ) { this.outQ = []; this.outBytes = 0; }
    this.outQ.push(bytes);
    this.outBytes += bytes.length;
    // Cap buffered background output at 512 KB so hidden tabs stay flat in memory even at 50-tab scale.
    const MAX_BUF = 512 * 1024;
    if (this.outBytes > MAX_BUF) {
      const merged = concatOutputChunks(this.outQ, this.outBytes);
      const trimmed = merged instanceof Uint8Array
        ? merged.subarray(merged.length - MAX_BUF)
        : merged.slice(merged.length - MAX_BUF);
      this.outQ = [trimmed];
      this.outBytes = trimmed.length;
    }
    const hidden = document.hidden || this.reader?.open;
    if (hidden) {
      if (!this.outT) this.outT = setTimeout(() => this.flushOutput(), 250);
    } else if (!this.outRaf) {
      this.outRaf = requestAnimationFrame(() => this.flushOutput());
    }
  }

  resume(m) {
    const f = this.from;
    this.from = null;
    if (!f || f.sid !== m.sid || f.pos !== m.pos || (m.cols && m.cols !== this.cols) || (m.rows && m.rows !== this.rows)) return false;
    this.sid = m.sid;
    this.pos = m.pos;
    this.ready = true;
    clearTimeout(this.loadMsgT);
    this.msg.hidden = true;
    this.finishSwap(true);

    this.layout();
    return true;
  }

  resized(m) {
    if (!this.ready) return;
    if (m.sid) { this.sid = m.sid; this.pos = m.pos || 0; }
    const changed = m.cols !== this.cols || m.rows !== this.rows
      || m.cols !== this.term.cols || m.rows !== this.term.rows;
    if (m.cols !== this.term.cols || m.rows !== this.term.rows) this.term.resize(m.cols, m.rows);
    this.cols = m.cols; this.rows = m.rows;
    if (!changed) return;
    this.paintHead();
    this.layout();
  }

  scrollPath() {
    const buf = this.term.buffer.active, mouse = this.term.modes.mouseTrackingMode !== 'none';
    return buf.type === 'alternate' || (mouse && buf.baseY === 0) ? 'app' : 'local';
  }

  wheel(lines, x, y) {
    if (!this.id || !lines || !this.term) return;
    this.wq = (this.wq || 0) + lines;
    if (x != null) this.wxy = [x, y];
    if (this.wraf) return;
    this.wraf = requestAnimationFrame(() => {
      this.wraf = 0;
      const q = this.wq;
      this.wq = 0;
      if (!q || !this.id) return;
      const [x0, y0] = this.wxy || [0, 0];
      const c = this.cellAt(x0, y0), up = q > 0;
      const row = c.row - this.term.buffer.active.viewportY;
      for (let left = Math.abs(q); left > 0; left -= 64) send({ t: 'wheel', tab: uidOf(this.id), up, n: Math.min(64, left), col: c.col, row });
      this.ws = this.ws || { up: 0, down: 0, msgs: 0 };
      this.ws[up ? 'up' : 'down'] += Math.abs(q);
      this.ws.msgs++;

      this.appBack = Math.max(0, (this.appBack || 0) + q);
      this.paintJump();
      if (!this.appBack) this.unhold();
    });
  }

  outerScrolledUp() {
    if (!this.body) return false;
    const max = Math.max(0, this.body.scrollHeight - this.body.clientHeight);
    return max > 10 && this.body.scrollTop < max - 10;
  }

  scrollBodyToLatest() {
    const b = this.body;
    if (!b) return;
    const max = Math.max(0, b.scrollHeight - b.clientHeight);
    if (max <= 1) return;
    if (document.body.classList.contains('kb')) this.showCursor();
    else b.scrollTop = max;
  }

  snapLatest() {
    if (!this.term || this.snapping) return;
    this.snapping = true;
    try {
      const buf = this.term.buffer.active;
      if (buf.type === 'normal' && buf.viewportY < buf.baseY) this.term.scrollToBottom();
      this.scrollBodyToLatest();
    } finally {
      this.snapping = false;
    }
  }

  scrollToLatest() {
    if (!this.term) return;
    this.follow = true;
    this.unreadOut = false;
    if (this.appBack > 0 && this.scrollPath() === 'app') {
      this.wheel(-this.appBack);
      this.saidScroll(true);
    }
    this.snapLatest();
    this.paintJump();
    if (this.held && !this.scrolledBack()) this.unhold();
  }

  scrolledBack() {
    if (!this.term) return false;
    const buf = this.term.buffer.active;
    return (buf.type === 'normal' && buf.viewportY < buf.baseY)
      || this.outerScrolledUp()
      || (this.appBack > 0 && this.scrollPath() === 'app');
  }

  unhold() {
    if (!this.held) return;
    this.held = false;
    dlog('term', `back at the end of ${this.id}: the held resize goes out`);
    this.layout();
  }

  saidScroll(force) {
    const now = performance.now();
    if (!force && now - (this.scrollSaid || 0) < 2000) return;
    this.scrollSaid = now;
    const bf = this.term.buffer.active, m = this.term.modes.mouseTrackingMode;
    let enc = '';
    try { enc = ENC[this.term._core.coreMouseService.activeEncoding] || this.term._core.coreMouseService.activeEncoding; } catch {}
    const w = this.ws;
    this.ws = null;
    if (w) dlog('term', `scrolled ${this.id}: wheel to the app (${bf.type} buffer, ${bf.baseY} history lines, mouse ${m}${enc ? ' ' + enc : ''}): ${w.up} up, ${w.down} down in ${w.msgs} sends, ${this.appBack || 0} up now`);
    else dlog('term', `scrolled ${this.id}: local history (${bf.type} buffer), at ${bf.viewportY} of ${bf.baseY} history lines, mouse ${m}`);
  }

  cell() {
    const d = this.term._core?._renderService?.dimensions?.css?.cell;
    const f = this.term.options.fontSize;
    return d && d.width ? { w: d.width, h: d.height } : { w: f * 0.6, h: f * 1.2 };
  }

  setFont(f) {
    if (this.term.options.fontSize === f) return;

    const b = this.term.buffer.active, atEnd = this.ready && b.baseY > 0 && b.viewportY >= b.baseY;
    this.term.options.fontSize = f;
    if (atEnd) {
      requestAnimationFrame(() => requestAnimationFrame(() => {
        const c = this.term.buffer.active;
        if (this.ready && c.viewportY < c.baseY) this.term.scrollToBottom();
      }));
    }
    cancelAnimationFrame(this.anc);
    this.anc = requestAnimationFrame(() => this.anchor());
  }

  fitFont(W, H, max = MAXF) {
    const cols = this.cols || 80, rows = this.rows || 24, m = metrics(), dpr = devicePixelRatio || 1;
    const fits = (f) => cols * (Math.floor(m.w * f * dpr) / dpr) <= W && rows * (Math.ceil(m.h * f * dpr) / dpr) <= H;
    let f = Math.min(MAXF, max);
    while (f > minF() && !fits(f)) f -= 0.25;
    this.setFont(f);

    cancelAnimationFrame(this.chk);
    this.chk = requestAnimationFrame(() => {
      for (let n = 0; n < 8 && !this.take; n++) {
        const c = this.cell();
        if ((cols * c.w <= W + 0.5 && rows * c.h <= H + 0.5) || this.term.options.fontSize <= minF()) break;
        if (store.get('font.' + this.id, null)) break;
        this.setFont((this.fitted = this.term.options.fontSize - 0.25));
      }

      const c = this.cell();
      this.body.classList.toggle('pan', isDesk() && (cols * c.w > W + 0.5 || rows * c.h > H + 0.5));
      this.anchor();
    });
    return f;
  }

  pad() {
    if (this.pads) return this.pads;
    const cs = this.term.element && getComputedStyle(this.term.element);
    const x = cs ? parseFloat(cs.paddingLeft) + parseFloat(cs.paddingRight) : 4, y = cs ? parseFloat(cs.paddingTop) + parseFloat(cs.paddingBottom) : 4;
    return (this.pads = { x: x || 0, y: y || 0 });
  }

  layout() {
    if (!this.term) return;
    const P = this.pad();
    const W = this.body.clientWidth - P.x;
    let H = this.body.clientHeight - P.y;
    if (W < 20 || H < 20) return;

    const kb = document.body.classList.contains('kb');

    if (!kb) { this.fullH = H; this.fullBH = this.body.clientHeight; this.fullW = W; }
    else if (this.fullW !== W) { this.fullH = this.fullBH = 0; }
    else if (!this.take && this.fullH > H) H = this.fullH;

    if (kb !== this.kbLast) { this.kbLast = kb; requestAnimationFrame(() => { if (!this.term) return; this.term.refresh(0, this.term.rows - 1); this.clampPan(); this.showCursor(); }); }

    const user = this.id && !fitOn() ? store.get('font.' + this.id, null) : null;
    if (this.sizing) {
      this.setFont(user || prefFont());

      this.host.style.cssText = 'right:0;bottom:0';
      this.body.classList.remove('roomy', 'pan');
      const d = this.fit.proposeDimensions();

      const since = performance.now() - kbAt, settling = since < KB_SETTLE;
      if (d && (kb || settling)) {
        if (this.downRows) d.rows = this.downRows;
        else if (kb) {

          const vv = window.visualViewport, gap = vv ? Math.max(0, innerHeight - vv.height) : 0;
          d.rows = Math.max(d.rows, Math.floor((H + gap) / Math.max(1, this.cell().h)));
        }
        if (settling && !kb) { clearTimeout(this.kbT); this.kbT = setTimeout(() => this.layout(), KB_SETTLE - since + 50); }
      } else if (d) this.downRows = d.rows;
      if (d && d.cols > 1 && d.rows > 1 && this.ready && (d.cols !== this.cols || d.rows !== this.rows || !this.sent)) {

        const zoomed = performance.now() - (this.zoomAt || -1e9) < ZOOM_SETTLE;
        clearTimeout(this.rsT);
        this.rsT = setTimeout(() => {
          if (!this.sizing || !this.ready) return;
          if (performance.now() - (this.zoomAt || -1e9) < ZOOM_SETTLE - 20) { this.layout(); return; }

          if (this.sent && (d.cols !== this.cols || d.rows !== this.rows) && this.scrolledBack()) {
            if (!this.held) dlog('term', `resize of ${this.id} to ${d.cols}x${d.rows} held: scrolled back`);
            this.held = true;
            return;
          }
          this.held = false;
          if (d.cols !== this.cols || d.rows !== this.rows) { this.cols = d.cols; this.rows = d.rows; this.term.resize(d.cols, d.rows); }
          send({ t: 'resize', tab: uidOf(this.id), cols: d.cols, rows: d.rows, by: DEVICE });
          this.sent = true;
          this.sentAt = Date.now();
          this.paintHead();
        }, zoomed ? ZOOM_SETTLE : (!this.sent ? 40 : 150));
      }
      this.fitted = this.term.options.fontSize;
    } else if (fitOn()) {

      this.giveBack();
      this.setFont(prefFont());
      this.fitted = prefFont();
      this.anchor();
    } else {
      this.fitted = this.fitFont(W, H, prefFont());
      if (user && user !== this.fitted) this.setFont(user);
      this.anchor();
    }
    this.paintHint(W, H);
    this.fitHead();
    this.term.refresh(0, this.term.rows - 1);
    if (this.ready && !this.take && !user && this.fitted < 8 && !isDesk() && !hinted) {
      hinted = true;
      toast('Small text: pinch or A+ to zoom, or Size to fit the tab to this screen', 'info', { label: 'Size', fn: () => this.toggleTake() });
    }

    this.clampPan();
    if (this.follow && !this.userScrolling) this.snapLatest();
    this.showCursor();
    this.paintJump();
    emit('pane-font', this);
  }

  anchor() {
    if (this.sizing) return;
    const th = this.term.element?.offsetHeight || 0;
    const H = document.body.classList.contains('kb') ? this.fullBH || this.body.clientHeight : this.body.clientHeight;
    const top = !isDesk() && th ? Math.max(0, Math.floor(H - th)) : 0;
    this.host.style.cssText = top ? `top:${top}px` : '';

    this.body.classList.toggle('roomy', top >= 60);
    if (this.follow && !this.userScrolling) this.scrollBodyToLatest();
  }

  showCursor() {
    if (!document.body.classList.contains('kb') || !this.ready) return;
    const b = this.body, c = this.cell(), buf = this.term.buffer.active;
    if (buf.viewportY !== buf.baseY) return;
    const scr = this.term.element?.querySelector('.xterm-screen');
    const y0 = scr ? scr.getBoundingClientRect().top - b.getBoundingClientRect().top + b.scrollTop : 0;
    const bottom = y0 + (buf.cursorY + 1) * c.h + 6, top = y0 + buf.cursorY * c.h;
    if (bottom > b.scrollTop + b.clientHeight) b.scrollTop = bottom - b.clientHeight;
    else if (top < b.scrollTop) b.scrollTop = Math.max(0, top - 4);
  }

  paintHint(W, H) {
    let txt = '';
    const t = tabById(this.id);
    if (this.take) txt = this.sent ? 'Give the size back' : '';
    else if (this.ready && this.id && this.yielded && autoOn()) {

      txt = (t?.size_device ? 'Sized by ' + t.size_device : 'Sized by the terminal UI') + ' · use this window\'s';
    } else if (this.ready && this.id && !autoOn()) {
      const f = this.term.options.fontSize, m = metrics(), dpr = devicePixelRatio || 1;
      const w = this.cols * (Math.floor(m.w * f * dpr) / dpr), hh = this.rows * (Math.ceil(m.h * f * dpr) / dpr);
      if (f >= prefFont() - 0.01 && w * hh < 0.6 * W * H && (W - w > 160 || H - hh > 120)) txt = 'Use this window\'s size';
    }
    this.hint.textContent = txt;
    this.hint.title = this.take ? 'The tab goes back to the terminal UI\'s size' : 'Resize the tab to fill this pane (the terminal UI gets it back when you release it)';
    this.hint.hidden = !txt;
    this.hint.classList.toggle('on', this.take);

    if (!isDesk() && !!txt && this.yielded && !this.take && this.saidYield !== txt && !$('#app').classList.contains('chat-open')) {
      this.saidYield = txt;

      setTimeout(() => { if (!this.term || !this.yielded || this.take || !this.body.offsetParent) return; this.anchor(); if (!this.body.classList.contains('roomy')) toast(txt.replace(/ · .*$/, ''), 'info', { label: 'Use this size', fn: () => this.toggleTake() }, 6000); }, 500);
    }
  }

  clampPan() {
    const b = this.body;
    b.scrollLeft = Math.min(b.scrollLeft, Math.max(0, b.scrollWidth - b.clientWidth));
    b.scrollTop = Math.min(b.scrollTop, Math.max(0, b.scrollHeight - b.clientHeight));
  }

  wake() {
    this.fz.classList.remove('faded');
    clearTimeout(this.fzT);
    this.fzT = setTimeout(() => this.fz.classList.add('faded'), 4000);
  }

  paintZoom() {
    const f = this.term.options.fontSize, user = fitOn() ? store.get('fontpref', null) : this.id && store.get('font.' + this.id, null);
    const txt = String(Math.round(f * 4) / 4);

    if (txt !== this.fzSize.textContent) this.wake();
    this.fzSize.textContent = txt;
    this.fz.classList.toggle('user', !!user);

    this.fzFit.textContent = fitOn() ? 'Reset' : 'Fit';
    this.fzFit.setAttribute('aria-label', fitOn() ? 'Back to the default text size' : 'Fit the text to the screen');
  }

  step(dir) {
    if (!this.id) return;
    this.wake();
    this.zoomAt = performance.now();

    if (fitOn()) {
      const cur = this.term.options.fontSize;
      const f = dir ? Math.max(8, Math.min(MAXF, dir > 0 ? Math.floor(cur) + 1 : Math.ceil(cur) - 1)) : null;
      store.set('fontpref', f);
      this.body.scrollLeft = this.body.scrollTop = 0;
      emit('layout');
      this.layout();
      return;
    }
    if (!dir) { store.set('font.' + this.id, null); this.body.scrollLeft = this.body.scrollTop = 0; this.layout(); return; }
    const cur = this.term.options.fontSize;
    const f = Math.max(MINF, Math.min(MAXF, dir > 0 ? Math.floor(cur) + 1 : Math.ceil(cur) - 1));
    store.set('font.' + this.id, f);
    this.layout();
  }

  zoom(dir, abs) {
    if (!this.id) return;
    this.zoomAt = performance.now();
    if (abs != null) { store.set('font.' + this.id, abs); this.layout(); return; }
    store.set('font.' + this.id, null);
    if (dir) {
      const f = Math.max(8, Math.min(MAXF, Math.round((prefFont() + dir) * 4) / 4));
      store.set('fontpref', f);
      toast('Font ' + f + ' px on this device', 'info');
    }
    emit('layout');
    this.layout();
  }

  toggleTake() {
    if (!this.id) return;
    this.take = !this.take;
    store.set('take.' + this.id, this.take);

    if (!this.take) { send({ t: 'resize', tab: uidOf(this.id), release: true }); this.sent = false; this.yielded = autoOn(); }
    this.takeBtn.setAttribute('aria-pressed', this.take);
    emit('take', this);
    toast(this.take ? 'This pane now sets the tab size' : 'Back to the tab\'s own size (fit by font)', 'info');
    this.layout();
  }

  cellAt(x, y) {
    const r = this.term.element.querySelector('.xterm-screen').getBoundingClientRect();
    const c = this.cell();
    const col = Math.max(0, Math.min(this.term.cols - 1, Math.floor((x - r.left) / c.w)));
    const row = Math.max(0, Math.min(this.term.rows - 1, Math.floor((y - r.top) / c.h)));
    return { col, row: row + this.term.buffer.active.viewportY };
  }

  linkAt(x, y) {
    const { col, row } = this.cellAt(x, y);
    const line = this.term.buffer.active.getLine(row)?.translateToString(true) || '';
    for (const m of line.matchAll(/https?:\/\/[^\s"'<>`]+[^\s"'<>`.,;:!?)\]]/g)) {
      if (col >= m.index && col < m.index + m[0].length) return m[0];
    }
    return '';
  }

  touch() {
    const b = this.body;
    let sx, sy, lx, ly, t0, moved, acc = 0, pinch = null, vel = 0, lt = 0, raf = 0, lpT = 0, sel = null;
    const dist = (e) => Math.hypot(e.touches[0].clientX - e.touches[1].clientX, e.touches[0].clientY - e.touches[1].clientY);
    const scrollPx = (dy) => {
      if (dy > 0.5) this.follow = false;
      const before = b.scrollTop;
      b.scrollTop = before - dy;
      const outerMoved = b.scrollTop !== before;
      dy -= before - b.scrollTop;
      let innerMoved = false;
      if (Math.abs(dy) >= 0.01) {
        const ch = this.cell().h;
        acc += dy;
        const lines = Math.trunc(acc / ch);
        if (lines) {
          acc -= lines * ch;
          if (this.scrollPath() === 'app') {
            this.wheel(lines, lx, ly);
            innerMoved = true;
          } else {
            const buf = this.term.buffer.active, y0 = buf.viewportY;
            this.term.scrollLines(-lines);
            innerMoved = buf.viewportY !== y0;
          }
        } else {
          innerMoved = true;
        }
      }
      if (!this.scrolledBack()) {
        this.follow = true;
        this.unreadOut = false;
      }
      this.paintJump();
      return outerMoved || innerMoved;
    };
    const selectTo = (x, y) => {
      const c = this.cellAt(x, y), cols = this.term.cols;
      let a = sel.a, z = c;
      if (z.row < a.row || (z.row === a.row && z.col < a.col)) [a, z] = [z, a];
      this.term.select(a.col, a.row, (z.row - a.row) * cols + (z.col - a.col) + 1);
    };
    const opts = { passive: false, capture: true };
    b.addEventListener('touchstart', (e) => {
      cancelAnimationFrame(raf);
      this.userScrolling = false;
      clearTimeout(lpT);
      e.stopPropagation();
      if (e.touches.length === 2) {
        pinch = { d: dist(e), f: this.term.options.fontSize };
        sel = null;
        e.preventDefault();
        return;
      }
      if (e.touches.length !== 1) return;
      sx = lx = e.touches[0].clientX; sy = ly = e.touches[0].clientY;
      t0 = lt = performance.now(); moved = false; acc = 0; vel = 0;
      if (e.target.closest('button')) return;

      lpT = setTimeout(() => {
        if (moved || pinch || !this.id) return;
        const c = this.cellAt(sx, sy);
        const line = this.term.buffer.active.getLine(c.row)?.translateToString(false) || '';
        let s0 = c.col, s1 = c.col;
        while (s0 > 0 && /\S/.test(line[s0 - 1] || '')) s0--;
        while (s1 < line.length - 1 && /\S/.test(line[s1 + 1] || '')) s1++;
        sel = { a: { col: s0, row: c.row } };
        this.term.select(s0, c.row, Math.max(1, s1 - s0 + 1));
        navigator.vibrate?.(15);
      }, 450);
    }, opts);
    b.addEventListener('touchmove', (e) => {
      e.stopPropagation();
      if (e.target.closest('button') && !moved) return;
      e.preventDefault();
      if (pinch && e.touches.length === 2) {
        const f = Math.max(MINF, Math.min(MAXF, Math.round(pinch.f * (dist(e) / pinch.d) * 4) / 4));
        if (f !== this.term.options.fontSize) { this.setFont(f); store.set(fitOn() ? 'fontpref' : 'font.' + this.id, f); this.clampPan(); this.paintZoom(); }
        return;
      }
      if (e.touches.length !== 1) return;
      const x = e.touches[0].clientX, y = e.touches[0].clientY, now = performance.now();
      if (Math.abs(x - sx) + Math.abs(y - sy) > 8) { moved = true; this.userScrolling = true; clearTimeout(lpT); }
      if (sel) { selectTo(x, y); lx = x; ly = y; return; }
      if (!moved) return;
      b.scrollLeft -= x - lx;
      scrollPx(y - ly);

      vel = 0.6 * ((y - ly) / Math.max(1, now - lt)) + 0.4 * vel;
      lx = x; ly = y; lt = now;
    }, opts);
    const end = (e) => {
      e.stopPropagation();
      clearTimeout(lpT);
      if (pinch) { if (e.touches.length < 2) { pinch = null; this.zoomAt = performance.now(); this.layout(); } return; }
      if (sel) {
        sel = null;
        if (this.term.hasSelection()) this.copyHint();
        e.preventDefault();
        return;
      }
      if (e.target.closest('button')) return;
      if (!moved && performance.now() - t0 < 450) {
        e.preventDefault();
        if (this.term.hasSelection()) { this.term.clearSelection(); this.copyHint(false); return; }
        const url = this.linkAt(sx, sy);
        if (url) { window.open(url, '_blank', 'noopener'); return; }
        this.term.focus();
        return;
      }

      const said = () => { this.userScrolling = false; if (moved) this.saidScroll(); };
      if (performance.now() - lt > 80) { said(); return; }
      let v = vel * 16;
      const step = () => { if (Math.abs(v) < 0.5 || !scrollPx(v)) { said(); return; } v *= 0.95; raf = requestAnimationFrame(step); };
      if (Math.abs(v) > 2) raf = requestAnimationFrame(step);
      else said();
    };
    b.addEventListener('touchend', end, opts);
    b.addEventListener('touchcancel', (e) => { clearTimeout(lpT); this.userScrolling = false; pinch = null; sel = null; e.stopPropagation(); }, opts);
  }

  copyHint(show = true) {
    if (!this.copyBtn) {
      this.copyBtn = h('button.pane-hint.copy', { type: 'button', onclick: async (e) => {
        e.stopPropagation();
        const text = this.term.getSelection();
        this.term.clearSelection();
        this.copyBtn.hidden = true;
        if (await copyText(text)) toast('Copied', 'ok');
        else toast('Copy is not allowed here: select it in the box', 'warn');
      } }, 'Copy');
      this.body.append(this.copyBtn);
    }
    this.copyBtn.hidden = !show;
  }

  paintJump() {
    if (!this.term) return;
    const up = this.ready && (!this.follow || this.scrolledBack());
    if (!this.jump) {
      this.jumpLabel = h('span.jump-tx', {}, 'Latest');
      this.jump = h('button.jump', { type: 'button', 'aria-label': 'Scroll to bottom', title: 'Scroll to bottom', hidden: true, onclick: (e) => {
        e.stopPropagation();
        this.scrollToLatest();
      } }, h('span.jump-ic', { html: icon('down') }), this.jumpLabel);
      this.body.append(this.jump);
    }
    this.jump.classList.toggle('new', !!this.unreadOut);
    if (this.jumpLabel) this.jumpLabel.textContent = this.unreadOut ? 'New output' : 'Bottom';
    if (this.jump.hidden === up) this.jump.hidden = !up;
  }

  clearDropZone() {
    this._dropZone = null;
    this.el.classList.remove('drop');
    if (this.dropZone) {
      this.dropZone.hidden = true;
      delete this.dropZone.dataset.zone;
    }
  }

  dnd() {
    this.name.addEventListener('dragstart', (e) => {
      dragPaneIdx = this.i;
      e.dataTransfer.effectAllowed = 'move';
      e.dataTransfer.setData('text/gt-pane', String(this.i));
    });
    this.name.addEventListener('dragend', () => {
      dragPaneIdx = -1;
      for (const p of panes.list) p.clearDropZone();
    });
    this.el.addEventListener('dragover', (e) => {
      const ty = e.dataTransfer.types;
      if (ty.includes('Files')) {
        e.preventDefault();
        e.dataTransfer.dropEffect = 'copy';
        this.el.classList.add('drop');
        if (this.dropZone) this.dropZone.hidden = true;
        return;
      }
      const isTab = ty.includes('text/gt-tab');
      const isPane = ty.includes('text/gt-pane');
      if (!isTab && !isPane) return;
      e.preventDefault();
      e.dataTransfer.dropEffect = 'move';
      const rect = this.el.getBoundingClientRect();
      const canSplit = isDesk() && (isPane
        ? (dragPaneIdx !== this.i)
        : (!!this.id && panes.canSplitMore()));
      const allowH = rect.width >= 2 * MIN_SPLIT_W;
      const allowV = rect.height >= 2 * MIN_SPLIT_H;
      const zone = detectDropZone(e.clientX, e.clientY, rect, { allowH, allowV, canSplit });
      this._dropZone = zone;
      this.el.classList.remove('drop');
      if (this.dropZone) {
        this.dropZone.dataset.zone = zone;
        this.dropBadge.textContent = dropZoneLabel(zone, isPane);
        this.dropZone.hidden = false;
      }
    });
    this.el.addEventListener('dragleave', (e) => {
      if (!this.el.contains(e.relatedTarget)) this.clearDropZone();
    });
    this.el.addEventListener('drop', (e) => {
      const zone = this._dropZone || 'center';
      this.clearDropZone();
      dragPaneIdx = -1;
      if (e.dataTransfer.types.includes('Files')) {
        e.preventDefault();
        const files = [...e.dataTransfer.files];
        import('./drop.js').then((m) => m.dropOnPane(files, this));
        return;
      }
      const tab = e.dataTransfer.getData('text/gt-tab');
      const from = e.dataTransfer.getData('text/gt-pane');
      e.preventDefault();
      if (tab) {
        if (zone !== 'center' && isDesk() && this.id && panes.canSplitMore()) {
          panes.splitWithTab(this.i, tab, zone);
        } else {
          panes.show(tab, this.i);
        }
      } else if (from !== '') {
        const fromIdx = +from;
        if (fromIdx === this.i) return;
        if (zone !== 'center' && isDesk()) {
          panes.movePaneToSplit(fromIdx, this.i, zone);
        } else {
          panes.swap(fromIdx, this.i);
        }
      }
    });
  }
}

addEventListener('dragend', () => {
  dragPaneIdx = -1;
  for (const p of panes.list) p.clearDropZone();
});

const MINW = 360, MINH = 220;
const MIN_SPLIT_W = 240, MIN_SPLIT_H = 160;
let dragPaneIdx = -1;

export const panes = {
  list: [],
  tree: leaf(0),
  n: 1,
  want: 1,
  dir: 'row',
  cur: 0,
  subs: new Set(),
  waiting: new Set(),

  ensurePane(i) {
    while (this.list.length <= i && this.list.length < MAX_PANES) {
      const p = new Pane(this.list.length);
      this.list.push(p);
      if (this.park) this.park.append(p.el);
    }
    return this.list[i];
  },

  canSplitMore() {
    return isDesk() && leafIds(this.tree).length < MAX_PANES;
  },

  roomFor(want) {
    const W = this.box.clientWidth, H = this.box.clientHeight;
    if (want <= 1 || !W || !H) return { n: Math.max(1, want), dir: want === 4 ? 'grid' : 'row' };
    const cols2 = W >= 2 * MINW, rows2 = H >= 2 * MINH;
    if (want >= 4 && cols2 && rows2) return { n: 4, dir: 'grid' };
    if (cols2) return { n: 2, dir: 'row' };
    if (rows2) return { n: 2, dir: 'col' };
    return { n: 1, dir: 'row' };
  },

  refit() {
    if (!isDesk()) {
      if (this.n !== 1) {
        this.n = 1;
        this.apply();
      }
      return;
    }
    // If the user has a custom split tree (>1 pane), keep it intact unless viewport shrunk below 1 pane
    const ids = leafIds(this.tree);
    if (ids.length > 1) {
      if (this.n !== ids.length) {
        this.n = ids.length;
        this.apply();
      }
      return;
    }
    const r = this.roomFor(this.want);
    if (r.n === this.n && r.dir === this.dir) return;
    this.n = r.n; this.dir = r.dir;
    this.tree = treeForCount(this.n, this.dir);
    if (!containsLeaf(this.tree, this.cur)) this.cur = leafIds(this.tree)[0] ?? 0;
    this.apply();
  },

  init() {
    this.box = $('#panes');
    this.park = h('div.panes-park', { hidden: true });
    this.box.append(this.park);
    const ids = store.get('panes', []);
    this.want = isDesk() ? store.get('npanes', 1) : 1;
    const savedTree = isDesk() ? validateTree(store.get('splitTree', null), MAX_PANES) : null;
    if (savedTree) {
      this.tree = savedTree;
      this.n = leafIds(savedTree).length;
      this.want = this.n;
      this.dir = savedTree.type === 'split' ? savedTree.dir : 'row';
    } else {
      ({ n: this.n, dir: this.dir } = this.roomFor(this.want));
      this.tree = treeForCount(this.n, this.dir);
    }
    const maxNeeded = Math.max(4, ids.length, ...leafIds(this.tree).map((i) => i + 1));
    for (let i = 0; i < Math.min(maxNeeded, MAX_PANES); i++) {
      const p = this.ensurePane(i);
      if (ids[i]) p.setTab(ids[i]);
    }
    const savedCur = store.get('pfocus', 0);
    const visIds = leafIds(this.tree);
    this.cur = visIds.includes(savedCur) ? savedCur : (visIds[0] ?? 0);
    this.apply();
    matchMedia(DESK).addEventListener('change', () => {
      if (isDesk()) {
        const st = validateTree(store.get('splitTree', null), MAX_PANES);
        if (st) {
          this.tree = st;
          this.n = leafIds(st).length;
          this.want = this.n;
        } else {
          this.want = store.get('npanes', 1);
          ({ n: this.n, dir: this.dir } = this.roomFor(this.want));
          this.tree = treeForCount(this.n, this.dir);
        }
      } else {
        this.n = 1;
      }
      this.apply();
    });

    new ResizeObserver(() => { cancelAnimationFrame(this.refitT); this.refitT = requestAnimationFrame(() => this.refit()); }).observe(this.box);
    on('msg:resume', (m) => {
      this.waiting.delete(uidOf(m.tab));
      const id = 't' + uidOf(m.tab);
      const ps = this.visible().filter((p) => p.id === id);

      if (!ps.map((p) => p.resume(m)).every(Boolean)) { ps.forEach((p) => { p.ready = false; p.from = null; }); this.again(uidOf(m.tab)); }
      else dlog('conn', `resumed ${id}`);
    });
    on('msg:snapshot', (m) => { this.waiting.delete(uidOf(m.tab)); const id = 't' + uidOf(m.tab); for (const p of this.visible()) if (p.id === id) p.snapshot(m); });
    on('msg:wheel', (m) => { if (!m.taken) { const id = 't' + uidOf(m.tab); for (const p of this.visible()) if (p.id === id && p.appBack) { p.appBack = 0; p.paintJump(); } if (!wheelSaid) { wheelSaid = true; dlog('term', `t${uidOf(m.tab)}: the app took no wheel (main screen, no mouse reports)`); } } });
    on('msg:resized', (m) => { const id = 't' + uidOf(m.tab); for (const p of this.visible()) if (p.id === id) p.resized(m); });
    on('bin:' + KIND.OUTPUT, (uid, b) => { const id = 't' + uid; for (const p of this.visible()) if (p.id === id) p.output(b); });
    on('asks', () => { for (const p of this.list) p.paintAsk(); });
    setInterval(() => { for (const p of this.list) p.paintAsk(); }, 20000);
    on('state', () => {

      if (!this.list.some((p) => p.id) && S.focused != null && !this.picked) { this.picked = true; this.show('t' + S.focused, this.cur); }

      if (S.moved) for (let i = 0; i < this.list.length; i++) {
        const id = this.list[i].id, u = uidOf(id);
        const to = id && S.moved[u];
        if (to && !S.tabs.some((x) => x.id === id) && S.tabs.some((x) => uidOf(x.id) === to)) this.show('t' + to, i);
      }
      for (const p of this.list) p.paintHead();

      for (const p of this.visible()) {
        const t = tabById(p.id);
        if (!t) continue;
        // If another real client took ownership of this tab's size, yield politely.
        if (p.sent && !p.take && Date.now() - (p.sentAt || 0) > 2000 && t.size_taken_by != null && t.size_taken_by !== myClient) {
          p.sent = false; p.yielded = true; p.layout();
        } else if (p.yielded && isDesk() && !document.hidden && autoOn() && !t.size_taken_by) {
          // Once the other client (e.g. phone) disconnects/releases, desktop immediately reclaims full pane width.
          p.yielded = false; p.layout();
        }
      }
      this.sync();
    });
    on('msg:error', (m) => {
      if (m.tab == null) return;
      const u = uidOf(m.tab);
      this.waiting.delete(u);
      for (const p of this.visible()) if (uidOf(p.id) === u) { p.msg.textContent = m.error === 'no such tab' ? 'This tab is closed' : m.error; p.msg.hidden = false; }
    });

    on('hello', (m) => {
      myClient = m.client;
      if (window.gtTheme?.active()?.xterm) {
        Object.assign(THEME, window.gtTheme.active().xterm);
        for (const p of this.list) if (p.term) p.term.options.theme = { ...THEME };
        return;
      }
      const th = m.theme || {};
      if (!th.bg) return;
      Object.assign(THEME, { background: th.bg, foreground: th.fg || THEME.foreground, cursorAccent: th.bg, selectionBackground: th.selection || THEME.selectionBackground });
      document.documentElement.style.setProperty('--term', th.bg);
      for (const p of this.list) if (p.term) p.term.options.theme = { ...THEME };
    });

    document.fonts?.ready?.then(() => { M = null; for (const p of this.list) { p.term?._core?._charSizeService?.measure(); p.layout(); } });
    on('conn', (s) => {

      if (s === 'live') {
        this.subs.clear(); this.waiting.clear();

        for (const p of this.list) { p.from = p.ready && p.sid ? { sid: p.sid, pos: p.pos } : null; p.ready = false; p.sent = false; }
        this.sync();
      }
    });
  },

  visible() {
    if (!isDesk()) {
      const p = this.list[this.cur] || this.list[0];
      return p ? [p] : [];
    }
    return leafIds(this.tree).map((i) => this.list[i]).filter(Boolean);
  },

  focused() { return this.list[this.cur] || this.visible()[0] || this.list[0]; },

  buildTreeDom(node) {
    if (node.type === 'leaf') {
      const p = this.ensurePane(node.pane);
      p.el.hidden = false;
      p.el.style.flex = '1 1 0%';
      return p.el;
    }
    const dir = node.dir === 'col' ? 'col' : 'row';
    const wrap = h('div.split-node.split-dir-' + dir);
    const aSlot = h('div.split-slot', { style: `flex:${node.ratio} 1 0%` }, this.buildTreeDom(node.a));
    const bSlot = h('div.split-slot', { style: `flex:${1 - node.ratio} 1 0%` }, this.buildTreeDom(node.b));
    const gutter = h('div.split-gutter', {
      role: 'separator',
      'aria-orientation': dir === 'row' ? 'vertical' : 'horizontal',
      title: 'Drag to resize · Double-click to reset 50/50',
    });
    gutter.addEventListener('dblclick', (e) => {
      e.preventDefault();
      node.ratio = 0.5;
      aSlot.style.flex = '0.5 1 0%';
      bSlot.style.flex = '0.5 1 0%';
      this.saveTree();
      requestAnimationFrame(() => this.visible().forEach((p) => p.layout()));
    });
    gutter.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      gutter.setPointerCapture(e.pointerId);
      gutter.classList.add('active');
      document.documentElement.classList.add('split-drag');
      const rect = wrap.getBoundingClientRect();
      const total = dir === 'row' ? rect.width : rect.height;
      const start = dir === 'row' ? rect.left : rect.top;
      const onMove = (ev) => {
        const pos = dir === 'row' ? ev.clientX : ev.clientY;
        if (total <= 0) return;
        const r = clampRatio((pos - start) / total);
        node.ratio = r;
        aSlot.style.flex = `${r} 1 0%`;
        bSlot.style.flex = `${1 - r} 1 0%`;
      };
      const onUp = () => {
        gutter.classList.remove('active');
        document.documentElement.classList.remove('split-drag');
        gutter.removeEventListener('pointermove', onMove);
        gutter.removeEventListener('pointerup', onUp);
        gutter.removeEventListener('pointercancel', onUp);
        this.saveTree();
        requestAnimationFrame(() => this.visible().forEach((p) => p.layout()));
      };
      gutter.addEventListener('pointermove', onMove);
      gutter.addEventListener('pointerup', onUp);
      gutter.addEventListener('pointercancel', onUp);
    });
    wrap.append(aSlot, gutter, bSlot);
    return wrap;
  },

  apply() {
    const activeTree = isDesk() ? this.tree : leaf(this.cur);
    const activeSet = new Set(leafIds(activeTree));
    this.n = activeSet.size;
    this.dir = activeTree.type === 'split' ? activeTree.dir : 'row';
    if (!activeSet.has(this.cur)) {
      this.cur = [...activeSet][0] ?? 0;
    }

    // Park all panes first so live xterm DOM nodes are preserved without being destroyed
    for (const p of this.list) {
      p.el.hidden = true;
      p.el.style.flex = '';
      if (p.el.parentElement !== this.park) this.park.append(p.el);
    }
    // Remove old split wrappers while preserving `this.park`
    for (const child of [...this.box.children]) {
      if (child !== this.park) child.remove();
    }

    const rootEl = this.buildTreeDom(activeTree);
    this.box.append(rootEl);
    this.box.dataset.n = this.n;
    this.box.dataset.dir = this.dir;

    const multi = this.n > 1;
    this.list.forEach((p, i) => {
      const vis = activeSet.has(i);
      p.el.hidden = !vis;
      if (vis) p.ensureTerm();
      p.el.classList.toggle('focus', i === this.cur && multi);
      if (p.closeBtn) p.closeBtn.hidden = !multi;
    });
    this.sync();
    emit('focus', this.focused());
    requestAnimationFrame(() => this.visible().forEach((p) => p.layout()));
  },

  setPreset(preset) {
    if (!isDesk()) return toast('Split layouts are available on desktop & wide screens', 'info');
    const counts = { '1': 1, '2-col': 2, '2-row': 2, '3-side': 3, '3-col': 3, '4-grid': 4, '6-grid': 6 };
    const need = counts[preset] || 1;
    const curIds = leafIds(this.tree);
    const order = [...curIds];
    for (let i = 0; i < MAX_PANES && order.length < need; i++) {
      if (!order.includes(i)) order.push(i);
    }
    const usedTabs = new Set(curIds.map((idx) => this.list[idx]?.id).filter(Boolean));
    for (const idx of order.slice(0, need)) {
      const p = this.ensurePane(idx);
      if (!p.id) {
        const nextTab = S.tabs.find((t) => !usedTabs.has(t.id) && !t.placeholder);
        if (nextTab) {
          p.setTab(nextTab.id);
          usedTabs.add(nextTab.id);
        }
      }
    }
    this.tree = treeForPreset(preset, order);
    this.want = need;
    this.n = need;
    this.dir = this.tree.type === 'split' ? this.tree.dir : 'row';
    if (!containsLeaf(this.tree, this.cur)) this.cur = leafIds(this.tree)[0] ?? 0;
    this.save();
    this.saveTree();
    this.apply();
  },

  setN(n) {
    this.want = n;
    store.set('npanes', n);
    const r = this.roomFor(n);
    this.n = r.n;
    this.dir = r.dir;
    const curIds = leafIds(this.tree);
    const order = [...curIds];
    for (let i = 0; i < MAX_PANES && order.length < this.n; i++) {
      if (!order.includes(i)) order.push(i);
    }
    const usedTabs = new Set(curIds.map((idx) => this.list[idx]?.id).filter(Boolean));
    for (const idx of order.slice(0, this.n)) {
      const p = this.ensurePane(idx);
      if (!p.id) {
        const nextTab = S.tabs.find((t) => !usedTabs.has(t.id) && !t.placeholder);
        if (nextTab) {
          p.setTab(nextTab.id);
          usedTabs.add(nextTab.id);
        }
      }
    }
    this.tree = treeForCount(this.n, this.dir, order);
    if (!containsLeaf(this.tree, this.cur)) this.cur = leafIds(this.tree)[0] ?? 0;
    this.save();
    this.saveTree();
    this.apply();
  },

  splitWithTab(targetIdx, tabId, side = 'right') {
    if (!isDesk()) { this.show(tabId, targetIdx); return; }
    // If tab is already open in a different visible pane, move that pane into the requested split
    const existing = this.visible().find((p) => p.id === tabId && p.i !== targetIdx);
    if (existing) {
      this.movePaneToSplit(existing.i, targetIdx, side);
      return;
    }
    const newIdx = nextFreePane(this.tree, MAX_PANES);
    if (newIdx < 0) {
      toast(`Up to ${MAX_PANES} split panes supported — replacing this pane`, 'info');
      this.show(tabId, targetIdx);
      return;
    }
    const p = this.ensurePane(newIdx);
    p.setTab(tabId);
    this.tree = splitLeaf(this.tree, targetIdx, newIdx, side, 0.5);
    this.want = leafIds(this.tree).length;
    this.cur = newIdx;
    store.set('pfocus', newIdx);
    this.save();
    this.saveTree();
    this.apply();
  },

  splitFocused(side = 'right', tabId = null) {
    if (!isDesk()) return toast('Split panes are available on desktop & wide screens', 'info');
    const targetIdx = this.cur;
    const visIds = new Set(this.visible().map((p) => p.id).filter(Boolean));
    const pickId = tabId || S.tabs.find((t) => !visIds.has(t.id))?.id || '';
    const newIdx = nextFreePane(this.tree, MAX_PANES);
    if (newIdx < 0) return toast(`Maximum ${MAX_PANES} split panes open`, 'info');
    const p = this.ensurePane(newIdx);
    p.setTab(pickId);
    this.tree = splitLeaf(this.tree, targetIdx, newIdx, side, 0.5);
    this.want = leafIds(this.tree).length;
    this.cur = newIdx;
    store.set('pfocus', newIdx);
    this.save();
    this.saveTree();
    this.apply();
  },

  movePaneToSplit(fromIdx, targetIdx, side = 'right') {
    if (!isDesk() || fromIdx === targetIdx) return;
    const next = moveLeaf(this.tree, fromIdx, targetIdx, side);
    if (next === this.tree) return;
    this.tree = next;
    this.cur = fromIdx;
    store.set('pfocus', fromIdx);
    this.saveTree();
    this.apply();
  },

  closePane(idx) {
    const next = removeLeaf(this.tree, idx);
    if (!next) return;
    const closed = this.list[idx];
    if (closed) {
      closed.reader?.setOpen?.(false);
      closed.disposeTerm();
    }
    this.tree = next;
    const visIds = leafIds(this.tree);
    this.want = visIds.length;
    if (!visIds.includes(this.cur)) {
      this.cur = visIds[0] ?? 0;
      store.set('pfocus', this.cur);
    }
    this.saveTree();
    this.apply();
  },

  focus(i) {
    if (i === this.cur) return;
    this.cur = i;
    store.set('pfocus', i);
    this.list.forEach((p, j) => p.el.classList.toggle('focus', j === i && this.n > 1));
    emit('focus', this.focused());
  },

  show(id, i = this.cur) {
    const already = this.visible().find((p) => p.id === id);
    if (already && i === this.cur) { this.focus(already.i); return; }
    const target = this.ensurePane(i);
    if (!target) return;
    target.setTab(id);
    this.focus(i);
    this.save();
    this.sync();
  },

  swap(a, b) {
    const pa = this.list[a], pb = this.list[b];
    if (!pa || !pb) return;
    const x = pa.id, y = pb.id;
    pa.setTab(y); pb.setTab(x);
    this.save(); this.sync();
    emit('focus', this.focused());
  },

  save() { store.set('panes', this.list.map((p) => p.id)); },
  saveTree() {
    store.set('splitTree', this.tree);
    store.set('npanes', leafIds(this.tree).length);
  },

  sync() {
    const activeSet = new Set(this.visible().map((p) => p.i));
    for (const p of this.list) if (!activeSet.has(p.i)) p.ready = false;
    if (!conn.open) return;
    const vis = this.visible().filter((p) => p.id);
    const want = new Set(vis.map((p) => uidOf(p.id)));
    const need = new Set(vis.filter((p) => !p.ready).map((p) => uidOf(p.id)).filter((u) => !this.waiting.has(u)));
    const del = [...this.subs].filter((u) => !want.has(u));
    const again = [...need].filter((u) => this.subs.has(u));
    if (del.length || again.length) send({ t: 'unsubscribe', tabs: [...del, ...again] });
    const add = [...want].filter((u) => !this.subs.has(u) || need.has(u));
    if (add.length) {
      const resume = {};
      for (const u of add) {
        const p = vis.find((q) => uidOf(q.id) === u && q.from);
        if (p) resume[u] = p.from;
      }
      const sub = Object.keys(resume).length ? { t: 'subscribe', tabs: add, resume } : { t: 'subscribe', tabs: add };
      if (gzOk()) sub.gz = true;
      const mobileHist = isIosEmbed() ? 80 : (window.innerWidth <= 900 ? 150 : 0);
      if (mobileHist) sub.history = mobileHist;
      send(sub);
      add.forEach((u) => this.waiting.add(u));
    }
    this.subs = want;
  },

  again(u) {
    send({ t: 'unsubscribe', tabs: [u] });
    const sub = gzOk() ? { t: 'subscribe', tabs: [u], gz: true } : { t: 'subscribe', tabs: [u] };
    const mobileHist = isIosEmbed() ? 80 : (window.innerWidth <= 900 ? 150 : 0);
    if (mobileHist) sub.history = mobileHist;
    send(sub);
    this.waiting.add(u);
  },
};

import { h, on, icon, store, uidOf, toast } from './util.js';
import { send, sendShellInput, KIND } from './conn.js';
import { S } from './state.js';

const FONT = 'ui-monospace, "SF Mono", Menlo, "Cascadia Mono", "DejaVu Sans Mono", monospace';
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

export const shellRunning = (id) => !!id && Array.isArray(S.shell_open) && S.shell_open.includes(uidOf(id));
export const shellMode = (id) => store.get('shell.' + id, null);
export const shellShown = (id) => !!id && shellMode(id) === 'on';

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
}

export function stopShell(id) {
  if (!id) return;
  send({ t: 'shell', op: 'kill', tab: uidOf(id) });
  setShellMode(id, 'off');
}

const TERM_SVG = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/></svg>';
export const SHELL_ICON_SVG = TERM_SVG;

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
.shell-pill[hidden]{display:none}
.sh-grip{flex:none;height:6px;cursor:row-resize;background:var(--line);touch-action:none;position:relative}
.sh-grip:hover,.sh-grip.drag{background:var(--accent)}
.sh-grip::after{content:"";position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);width:36px;height:2px;border-radius:99px;background:color-mix(in srgb,var(--dim) 55%,transparent)}
.sh-grip[hidden],.sh-drawer[hidden]{display:none}
.sh-drawer{flex:none;display:flex;flex-direction:column;min-width:0;min-height:130px;height:var(--shh,38%);max-height:78%;background:var(--term);border-top:1px solid var(--line);position:relative}
.sh-drawer.max{height:72%!important}
.sh-head{flex:none;display:flex;align-items:center;gap:6px;height:32px;padding:0 6px 0 10px;background:var(--panel);border-bottom:1px solid var(--line-soft);font-size:11.5px;color:var(--dim);min-width:0}
.sh-title{display:inline-flex;align-items:center;gap:5px;font-weight:650;color:var(--text);flex:none}
.sh-title svg{width:13px;height:13px;color:var(--accent)}
.sh-sdot{width:7px;height:7px;border-radius:50%;background:var(--dim);flex:none}
.sh-sdot.run{background:var(--ok)}
.sh-sdot.exit{background:var(--warn)}
.sh-cwd{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:11px;color:var(--dim)}
.sh-shared{flex:none;font-size:10.5px;padding:2px 7px;border-radius:999px;background:color-mix(in srgb,var(--accent) 13%,var(--panel2));border:1px solid color-mix(in srgb,var(--accent) 30%,transparent);color:color-mix(in srgb,var(--accent) 85%,var(--text));white-space:nowrap}
.sh-head .ib{flex:none;min-width:26px;height:26px;padding:0;border-radius:6px;font-size:11px}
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
  .sh-shared{display:none}
  .sh-drawer{height:var(--shh,44%)}
  .sh-grip{height:8px}
  .sh-head{height:36px}
  .sh-head .ib{min-width:32px;height:32px}
}
`));
}

const sbtn = (ic, label, fn) => h('button.ib', { type: 'button', 'aria-label': label, title: label, onclick: fn, html: icon(ic) });

export class TabShell {
  constructor(pane) {
    style();
    this.pane = pane;
    this.uid = 0;
    this.attached = false;
    this.opening = false;
    this.running = false;
    this.term = null;
    this.fit = null;
    this.maxed = false;

    this.sdot = h('span.sh-sdot');
    this.cwdEl = h('span.sh-cwd', {}, '');
    this.sharedPill = h('span.sh-shared', { title: 'Both you and this tab\'s agent share this live PTY shell. Command history & output are saved locally.' }, 'Shared w/ agent');
    this.histBtn = sbtn('history', 'Shell command history (user + agent)', () => this.toggleHistory());
    this.restartBtn = sbtn('reload', 'Restart shell', () => this.restart());
    this.maxBtn = sbtn('max', 'Expand / restore shell', () => this.toggleMax());
    this.stopBtn = sbtn('stop', 'Stop shell process', () => stopShell(this.pane.id));
    this.hideBtn = sbtn('x', 'Hide shell (keeps running in background)', () => setShellMode(this.pane.id, 'off'));

    this.head = h('div.sh-head', {},
      h('span.sh-title', { html: TERM_SVG + '<span>Shell</span>' }),
      this.sdot,
      this.cwdEl,
      this.sharedPill,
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
      h('div.sh-hist-h', {}, h('span', {}, 'Saved Shell History'), this.histPath, this.histClose),
      this.histList,
    );
    this.body = h('div.sh-body', {}, this.xt, this.msg, this.histEl);

    this.grip = h('div.sh-grip', { role: 'separator', 'aria-orientation': 'horizontal', 'aria-label': 'Resize shell drawer', tabindex: '0', hidden: true });
    this.el = h('div.sh-drawer', { hidden: true }, this.head, this.body);

    this.wireGrip();
    all.add(this);
    new ResizeObserver(() => this.fitSoon()).observe(this.body);
  }

  ensureTerm() {
    if (this.term) return;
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
    });
    this.term = t;
    t.open(this.xt);
    try { t.loadAddon(new Unicode11Addon.Unicode11Addon()); t.unicode.activeVersion = '11'; } catch {}
    try { t.loadAddon(new WebLinksAddon.WebLinksAddon((e, uri) => window.open(uri, '_blank', 'noopener'))); } catch {}
    this.fit = new FitAddon.FitAddon();
    t.loadAddon(this.fit);
    t.onData((d) => {
      if (!this.uid) return;
      if (!sendShellInput(this.uid, d)) send({ t: 'shell', op: 'input', tab: this.uid, data: d });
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
    if (this.uid && this.uid !== uid) this.detach();
    this.uid = uid;
    this.el.hidden = !want;
    this.grip.hidden = !want;
    if (!want) {
      this.histEl.hidden = true;
      this.detach();
    } else if (!this.attached && !this.opening && !document.hidden) {
      this.attach();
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
      this.attach();
    }
  }

  async attach(op = 'open') {
    if (!this.uid || this.opening) return;
    this.opening = true;
    this.ensureTerm();
    this.register();
    this.msg.hidden = false;
    this.msg.textContent = op === 'restart' ? 'Restarting shell…' : 'Starting shell…';
    const dims = this.measureDims();
    const m = await ask({ op, tab: this.uid, cols: dims.cols, rows: dims.rows });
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
    this.running = m.running !== false;
    this.paintStatus(m.cwd);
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

  restart() {
    if (!this.uid) return;
    this.attached = false;
    this.opening = false;
    this.attach('restart');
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
    if (m.op === 'exited') {
      this.running = false;
      this.paintStatus();
      this.term?.write(`\r\n\x1b[33m[shell exited${m.code != null ? ' with code ' + m.code : ''} — click Restart to reopen]\x1b[0m\r\n`);
      this.pane.shellPaint?.();
    }
  }

  paintStatus(cwd) {
    if (cwd != null) this.cwdEl.textContent = String(cwd).replace(/^\/Users\/[^/]+/, '~');
    this.sdot.className = 'sh-sdot ' + (this.running ? 'run' : 'exit');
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
          if (this.attached && this.uid) send({ t: 'shell', op: 'resize', tab: this.uid, cols: p.cols, rows: p.rows });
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
    const r = await ask({ op: 'history', tab: this.uid, limit: 60 });
    if (r.ok === false) {
      this.histList.replaceChildren(h('div', { style: 'padding:12px;color:var(--err);font-size:12px' }, r.error || 'Could not load history'));
      return;
    }
    this.histPath.textContent = String(r.history_path || '').replace(/^\/Users\/[^/]+/, '~');
    const evs = (r.events || []).filter((e) => e.text && (e.kind === 'input' || e.kind === 'run')).reverse();
    if (!evs.length) {
      this.histList.replaceChildren(h('div', { style: 'padding:12px;color:var(--dim);font-size:12px' }, 'No commands saved yet. Commands you or the agent run appear here and persist locally.'));
      return;
    }
    this.histList.replaceChildren(...evs.map((ev) => h('button.sh-hrow', {
      type: 'button',
      title: 'Click to run again in this shell',
      onclick: () => {
        this.histEl.hidden = true;
        const cmd = ev.text + '\r';
        if (!sendShellInput(this.uid, cmd)) send({ t: 'shell', op: 'input', tab: this.uid, data: cmd });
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

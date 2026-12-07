import { h, esc, icon, on, toast, isDesk } from './util.js';
import { send, tool } from './conn.js';
import { S, tabById } from './state.js';
import { md } from './md.js';
import { HARNESS, harnessOf, hbadge } from './avatar.js';
import { extractImagePaths, renderInlineThumbsHtml, bindImageContainer, openImageViewer } from './imgviewer.js';

function summarizeTools(tools) {
  if (!tools?.length) return '';
  const counts = new Map();
  for (const t of tools) counts.set(t, (counts.get(t) || 0) + 1);
  const top = [...counts.entries()].slice(0, 4).map(([k, n]) => (n > 1 ? `${k} ×${n}` : k));
  const extra = counts.size > 4 ? ` +${counts.size - 4} more` : '';
  return `${tools.length} tool ${tools.length === 1 ? 'call' : 'calls'} · ${top.join(', ')}${extra}`;
}

export class Reader {
  constructor(pane) {
    this.pane = pane;
    this.open = false;
    this.tabId = '';
    this.loading = false;
    this.lastSig = '';
    this.turns = [];
    this.hasMore = false;
    this.totalTurns = 0;
    this.loadingMore = false;
    this.liveStatus = '';
    this.qwenActivity = null;
    this.screenTail = '';
    this.pollT = 0;
    this.pageLimit = isDesk() ? 12 : 8;
    this.loadedLimit = this.pageLimit;
    this.turnCache = new Map();
    this.imageCount = 0;
    this.lastImgSig = '';

    this.barTitle = h('span.rdr-bar-t', {}, 'Conversation');
    this.galleryCnt = h('span.rdr-imgs-cnt', { hidden: true }, '0');
    this.galleryBtn = h('button.rdr-imgs-btn', {
      type: 'button',
      title: 'View all images shared in this session',
      'aria-label': 'Session images',
      onclick: () => openImageViewer({ tabId: this.pane.id, inlineImages: this.collectInlineImages() }),
    }, h('span.rdr-imgs-ic', { html: icon('image') }), h('span', {}, 'Images'), this.galleryCnt);
    this.bar = h('div.rdr-bar', {}, this.barTitle, this.galleryBtn);

    this.stream = h('div.rdr-stream', { role: 'log', 'aria-label': 'Conversation transcript' });
    this.askBox = h('div.rdr-asks', { hidden: true });
    this.queueBox = h('div.rdr-queue', { hidden: true });

    this.ta = h('textarea.rdr-ta', {
      rows: 1,
      placeholder: 'Message this tab…',
      'aria-label': 'Message this tab',
      enterkeyhint: 'send',
    });
    this.fileIn = h('input', { type: 'file', accept: 'image/*', multiple: true, hidden: true });
    this.imgBtn = h('button.ib.sm', {
      type: 'button',
      title: 'Attach screenshot or image',
      'aria-label': 'Attach image',
      html: icon('image'),
      onclick: () => this.fileIn.click(),
    });
    this.stopBtn = h('button.ib.sm.rdr-stop', {
      type: 'button',
      hidden: true,
      title: 'Interrupt (Esc)',
      'aria-label': 'Interrupt',
      html: icon('stop'),
      onclick: () => this.interrupt(),
    });
    this.sendBtn = h('button.ib.sm.rdr-send', {
      type: 'submit',
      title: 'Send (Enter) · Hold or right-click for Send now',
      'aria-label': 'Send',
      html: icon('send'),
      disabled: true,
    });
    this._sendPop = null;
    let holdTimer = 0;
    let held = false;
    this.sendBtn.addEventListener('pointerdown', () => {
      if (this.sendBtn.disabled) return;
      held = false;
      clearTimeout(holdTimer);
      holdTimer = setTimeout(() => { held = true; this.openSendMenu(); }, 420);
    });
    const cancelHold = () => { clearTimeout(holdTimer); holdTimer = 0; };
    this.sendBtn.addEventListener('pointerup', cancelHold);
    this.sendBtn.addEventListener('pointercancel', cancelHold);
    this.sendBtn.addEventListener('pointerleave', cancelHold);
    this.sendBtn.addEventListener('contextmenu', (e) => {
      if (this.sendBtn.disabled) return;
      e.preventDefault();
      held = true;
      this.openSendMenu();
    });
    this.sendBtn.addEventListener('click', (e) => {
      if (held) { e.preventDefault(); e.stopPropagation(); held = false; }
    });
    this.modeHint = h('span.rdr-hint', { hidden: true });
    this.comp = h('form.rdr-comp', { onsubmit: (e) => { e.preventDefault(); this.submit(); } },
      this.fileIn,
      h('div.rdr-comp-row', {}, this.imgBtn, this.ta, this.stopBtn, this.sendBtn),
      this.modeHint);

    this.el = h('div.rdr', { hidden: true }, this.bar, this.stream, this.askBox, this.queueBox, this.comp);

    bindImageContainer(this.stream, {
      getTabId: () => this.pane.id,
      getInlineImages: () => this.collectInlineImages(),
    });

    this.stream.addEventListener('click', (e) => {
      const more = e.target.closest('.rdr-more');
      if (more) {
        this.loadOlder();
        return;
      }
      const b = e.target.closest('.cb-copy');
      if (!b) return;
      const code = b.closest('.cb')?.querySelector('code')?.textContent || '';
      navigator.clipboard?.writeText(code).then(() => {
        const prev = b.textContent;
        b.textContent = 'Copied';
        setTimeout(() => { b.textContent = prev; }, 1200);
      }).catch(() => {});
    });

    this.ta.addEventListener('input', () => this.syncComposer());
    this.ta.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
        e.preventDefault();
        this.submit();
      }
    });
    this.ta.addEventListener('paste', (e) => {
      const files = [...(e.clipboardData?.files || [])].filter((f) => f.type.startsWith('image/'));
      if (!files.length || !this.pane.id) return;
      e.preventDefault();
      import('./images.js').then((m) => m.sendImages(files, this.pane));
    });
    this.fileIn.addEventListener('change', () => {
      const files = [...(this.fileIn.files || [])];
      this.fileIn.value = '';
      if (files.length && this.pane.id) {
        import('./images.js').then((m) => m.sendImages(files, this.pane));
      }
    });

    on('state', () => {
      if (!this.open) return;
      this.paintAux();
      if (this.pane.id && this.pane.id !== this.tabId) this.refresh(true);
      else this.schedulePoll();
    });
  }

  setOpen(v) {
    v = !!v;
    if (this.open === v) return;
    this.open = v;
    this.el.hidden = !v;
    if (this.pane.host) this.pane.host.style.visibility = v ? 'hidden' : '';
    if (v) {
      this.refresh(true);
      this.paintAux();
      this.schedulePoll();
    } else {
      clearTimeout(this.pollT);
      this.pollT = 0;
      // Release chat DOM & cached turns when switching back to Terminal to keep RAM lean
      this.turns = [];
      this.screenTail = '';
      this.liveStatus = '';
      this.qwenActivity = null;
      this.hasMore = false;
      this.lastSig = '';
      this.loadedLimit = this.pageLimit;
      this.turnCache.clear();
      this.imageCount = 0;
      this.lastImgSig = '';
      this.stream.innerHTML = '';
      this.pane.flushOutput?.();
    }
  }

  onTabChange() {
    if (!this.open) return;
    this.lastSig = '';
    this.turns = [];
    this.hasMore = false;
    this.totalTurns = 0;
    this.liveStatus = '';
    this.qwenActivity = null;
    this.screenTail = '';
    this.pageLimit = isDesk() ? 12 : 8;
    this.loadedLimit = this.pageLimit;
    this.turnCache.clear();
    this.imageCount = 0;
    this.lastImgSig = '';
    this.paintBar();
    this.refresh(true);
    this.paintAux();
  }

  schedulePoll() {
    clearTimeout(this.pollT);
    if (!this.open || !this.pane.id) return;
    const t = tabById(this.pane.id);
    const fast = t && (t.state === 'working' || t.busy || t.state === 'approval' || t.state === 'waiting');
    this.pollT = setTimeout(() => {
      if (this.open && !document.hidden) this.refresh(false);
    }, fast ? 2200 : 6000);
  }

  async loadOlder() {
    const id = this.pane.id;
    if (!id || this.loadingMore || !this.hasMore) return;
    this.loadingMore = true;
    const btn = this.stream.querySelector('.rdr-more');
    if (btn) { btn.disabled = true; btn.textContent = 'Loading earlier turns…'; }
    try {
      const prevH = this.stream.scrollHeight;
      const prevTop = this.stream.scrollTop;
      const batch = isDesk() ? 15 : 10;
      const offset = this.turns.length;
      const r = await tool('read_tab', { tab: id, what: 'transcript', limit: batch, offset }, 12000);
      if (!this.open || this.pane.id !== id) return;
      const res = r?.result || r;
      const older = Array.isArray(res?.turns) ? res.turns : [];
      if (older.length) {
        this.turns = [...older, ...this.turns];
        this.loadedLimit = Math.min(80, this.turns.length);
      }
      this.hasMore = !!res?.has_more;
      if (typeof res?.total_turns === 'number') this.totalTurns = res.total_turns;
      this.lastSig = '';
      this.paintStream();
      this.stream.scrollTop = prevTop + (this.stream.scrollHeight - prevH);
    } finally {
      this.loadingMore = false;
    }
  }

  async refresh(force = false) {
    const id = this.pane.id;
    this.tabId = id;
    if (!id) {
      this.stream.innerHTML = '<div class="rdr-empty">Pick a tab to read its conversation.</div>';
      return;
    }
    if (this.loading && !force) return;
    this.loading = true;
    const wasBottom = this.stream.scrollHeight - this.stream.scrollTop - this.stream.clientHeight < 64;
    try {
      const fetchLimit = Math.max(this.pageLimit, Math.min(this.loadedLimit, 80));
      const r = await tool('read_tab', { tab: id, what: 'transcript', limit: fetchLimit, offset: 0 }, 12000);
      if (!this.open || this.pane.id !== id) return;
      const res = r?.result || r;
      if (r?.ok === false || res?.error) {
        if (!this.turns.length) {
          this.stream.innerHTML = `<div class="rdr-empty">${esc(res?.error || r?.error || 'Could not load transcript yet.')}</div>`;
        }
        return;
      }
      this.turns = Array.isArray(res.turns) ? res.turns : [];
      this.hasMore = !!res.has_more;
      this.totalTurns = typeof res.total_turns === 'number' ? res.total_turns : this.turns.length;
      this.liveStatus = res.live_status || '';
      this.qwenActivity = res.qwen_activity || null;
      this.screenTail = res.screen_tail || '';
      const sig = JSON.stringify([id, this.turns.length, this.hasMore, this.liveStatus, this.qwenActivity?.summary || '', this.turns.at(-1), !this.turns.length ? this.screenTail : '']);
      if (sig !== this.lastSig || force) {
        this.lastSig = sig;
        this.paintStream();
        if (wasBottom || force) {
          requestAnimationFrame(() => { this.stream.scrollTop = this.stream.scrollHeight; });
        }
      }
      this.paintBar();
      this.refreshImageCount(sig);
      this.paintAux();
    } finally {
      this.loading = false;
      this.schedulePoll();
    }
  }

  paintBar() {
    const t = tabById(this.pane.id);
    const total = this.totalTurns || this.turns.length;
    const label = t?.name || 'Conversation';
    this.barTitle.textContent = total > 0 ? `${label} · ${total} ${total === 1 ? 'turn' : 'turns'}` : label;
    this.galleryBtn.disabled = !this.pane.id;
    const n = this.imageCount;
    this.galleryCnt.hidden = n <= 0;
    this.galleryCnt.textContent = String(n);
    this.galleryBtn.classList.toggle('has-imgs', n > 0);
  }

  async refreshImageCount(sig) {
    const id = this.pane.id;
    if (!id || !this.open) return;
    const key = `${id}|${sig}`;
    if (key === this.lastImgSig) return;
    this.lastImgSig = key;
    try {
      const r = await tool('tab_images', { tab: id }, 12000);
      if (!this.open || this.pane.id !== id) return;
      const res = r?.result || r;
      if (typeof res?.total === 'number') {
        this.imageCount = res.total;
        this.paintBar();
      }
    } catch {}
  }

  collectInlineImages() {
    const out = [];
    const seen = new Set();
    const push = (item, sender) => {
      const p = typeof item === 'string' ? item : item?.path;
      if (!p || seen.has(p)) return;
      seen.add(p);
      out.push(typeof item === 'string' ? { path: item, sender } : { ...item, sender });
    };
    for (const turn of this.turns) {
      for (const it of turn.user_images || []) push(it, 'user');
      for (const p of extractImagePaths(turn.user)) push(p, 'user');
      for (const it of turn.assistant_images || []) push(it, 'agent');
      for (const p of extractImagePaths(turn.assistant)) push(p, 'agent');
    }
    return out;
  }

  renderTurnHtml(turn, idx) {
    const uImgs = [
      ...(Array.isArray(turn.user_images) ? turn.user_images : []),
      ...extractImagePaths(turn.user),
    ];
    const aImgs = [
      ...(Array.isArray(turn.assistant_images) ? turn.assistant_images : []),
      ...extractImagePaths(turn.assistant),
    ];
    const key = `${this.tabId}|${idx}|${turn.user?.length || 0}|${turn.thinking?.length || 0}|${turn.assistant?.length || 0}|${turn.tools?.length || 0}|${uImgs.length}|${aImgs.length}|${(turn.assistant || '').slice(-32)}`;
    const cached = this.turnCache.get(key);
    if (cached !== undefined) return cached;
    let out = '';
    if (turn.user) {
      const uStrip = renderInlineThumbsHtml(uImgs, 'user', this.tabId);
      out += `<div class="rdr-u"><div class="rdr-ub">${md(turn.user)}${uStrip}</div></div>`;
    }
    if (turn.thinking) {
      out += `<details class="rdr-trace rdr-think"><summary><span class="rdr-tic">✦</span><span>Thinking</span></summary><div class="rdr-tlist">${md(turn.thinking)}</div></details>`;
    }
    if (turn.tool_calls?.length) {
      out += `<details class="rdr-trace"><summary><span class="rdr-tic">⚡</span><span>${esc(summarizeTools(turn.tools || turn.tool_calls.map((c) => c.name)))}</span></summary><div class="rdr-tlist">${turn.tool_calls.map((c) => `<div><code>${esc(c.name)}</code>${c.detail ? ` <span>${esc(c.detail)}</span>` : ''}</div>`).join('')}</div></details>`;
    } else if (turn.tools?.length) {
      const uniq = [...new Set(turn.tools)];
      out += `<details class="rdr-trace"><summary><span class="rdr-tic">⚡</span><span>${esc(summarizeTools(turn.tools))}</span></summary><div class="rdr-tlist">${uniq.map((x) => `<code>${esc(x)}</code>`).join('')}</div></details>`;
    }
    if (turn.assistant) {
      const aStrip = renderInlineThumbsHtml(aImgs, 'agent', this.tabId);
      out += `<div class="rdr-a">${md(turn.assistant)}${aStrip}</div>`;
    }
    if (this.turnCache.size > 64) this.turnCache.clear();
    this.turnCache.set(key, out);
    return out;
  }

  paintStream() {
    const t = tabById(this.pane.id);
    const hs = t ? harnessOf(t) : 'claude';
    const busy = t && (t.state === 'working' || t.busy);
    let html = '';
    if (!this.turns.length) {
      if (this.screenTail) {
        html = `<div class="rdr-note">Live terminal output (structured transcript starts after the first turn):</div><pre class="rdr-screen">${esc(this.screenTail)}</pre>`;
      } else {
        html = `<div class="rdr-empty">${hbadge(hs)} No messages yet — send a prompt below to start ${esc(HARNESS[hs] || hs)}.</div>`;
      }
    } else {
      if (this.hasMore) {
        const hidden = Math.max(0, this.totalTurns - this.turns.length);
        const label = hidden > 0 ? `Load earlier turns (${hidden} more)` : 'Load earlier turns';
        html += `<div class="rdr-more-wrap"><button type="button" class="btn sm rdr-more">${esc(label)}</button></div>`;
      }
      for (let i = 0; i < this.turns.length; i++) {
        html += this.renderTurnHtml(this.turns[i], i);
      }
    }
    if (busy) {
      const status = this.liveStatus || `${HARNESS[hs] || hs} is working…`;
      const qsum = this.qwenActivity?.summary ? ` · ${this.qwenActivity.summary}` : '';
      html += `<div class="rdr-live"><i></i><span>${esc(status + qsum)}</span></div>`;
    }
    this.stream.innerHTML = html;
  }

  paintAux() {
    const t = tabById(this.pane.id);
    const busy = !!(t && (t.state === 'working' || t.busy));
    const hs = t ? harnessOf(t) : 'claude';
    this.ta.placeholder = busy
      ? `Queue a follow-up for ${HARNESS[hs] || hs}…`
      : `Message ${t?.name || HARNESS[hs] || 'tab'}…`;
    this.stopBtn.hidden = !busy;
    this.sendBtn.classList.toggle('is-busy', busy);
    this.modeHint.hidden = !busy;
    if (busy) this.modeHint.textContent = 'Tab is working — Enter queues · Hold or right-click Send for Send now';
    this.syncComposer();

    // Tappable Input Requested card for any open approval on this tab
    const myAsks = (S.approvals || []).filter((a) => a.tab === this.pane.id || (Array.isArray(a.tabs) && a.tabs.includes(this.pane.id)));
    if (myAsks.length) {
      this.askBox.hidden = false;
      this.askBox.replaceChildren(...myAsks.map((a) => {
        const choices = Array.isArray(a.choices) && a.choices.length ? a.choices : ['yes', 'no'];
        return h('div.rdr-ask-card', {},
          h('div.rdr-ask-h', {}, h('span.rdr-ask-ic', {}, '?'), h('b', {}, 'Input Requested')),
          h('div.rdr-ask-q', {}, a.question || a.summary || 'This tab needs your confirmation.'),
          h('div.rdr-ask-btns', {}, choices.map((ch) => {
            const label = ch === 'yes' ? 'Approve' : ch === 'always' ? 'Always allow' : ch === 'no' ? 'Deny' : ch;
            const cls = ch === 'yes' ? '.pri' : ch === 'no' ? '.danger' : '';
            return h('button.btn.sm' + cls, {
              type: 'button',
              onclick: () => {
                send({ t: 'answer', id: a.id, choice: ch });
                toast(`Sent "${label}"`, 'ok');
              },
            }, label);
          })));
      }));
    } else {
      this.askBox.hidden = true;
      this.askBox.replaceChildren();
    }

    // Visible, editable Queued Messages Tray
    const q = t?.queue || [];
    if (q.length) {
      this.queueBox.hidden = false;
      this.queueBox.replaceChildren(
        h('div.rdr-qh', {}, h('span', {}, `Queued follow-ups (${q.length})`)),
        ...q.map((item, idx) => h('div.rdr-qi', {},
          h('span.rdr-qt', { title: item.text }, item.text),
          h('div.rdr-qa', {},
            idx > 0 ? h('button.ib.xs', { type: 'button', title: 'Move up', 'aria-label': 'Move up', html: icon('up'), onclick: () => this.queueOp('move', item.id, { delta: -1 }) }) : null,
            h('button.ib.xs', { type: 'button', title: 'Edit queued prompt', 'aria-label': 'Edit', html: icon('edit'), onclick: () => this.editQueued(item) }),
            h('button.btn.xs', { type: 'button', title: 'Paste into tab immediately', onclick: () => this.queueOp('send_now', item.id) }, 'Send now'),
            h('button.ib.xs', { type: 'button', title: 'Remove from queue', 'aria-label': 'Remove', html: icon('trash'), onclick: () => this.queueOp('remove', item.id) })))));
    } else {
      this.queueBox.hidden = true;
      this.queueBox.replaceChildren();
    }
  }

  syncComposer() {
    this.ta.style.height = 'auto';
    this.ta.style.height = Math.min(140, Math.max(36, this.ta.scrollHeight)) + 'px';
    this.sendBtn.disabled = !this.ta.value.trim() || !this.pane.id;
  }

  async editQueued(item) {
    const next = prompt('Edit queued prompt', item.text);
    if (next == null || !next.trim() || next.trim() === item.text) return;
    await this.queueOp('edit', item.id, { text: next.trim() });
  }

  async queueOp(op, id, extra = {}) {
    const r = await tool('manage_queue', { op, id, ...extra });
    if (r?.ok === false || r?.error) toast(r?.error || 'Could not update queue', 'error');
    else toast(r?.result?.say || 'Updated queue', 'ok');
  }

  async interrupt() {
    if (!this.pane.id) return;
    await tool('press_key', { tab: this.pane.id, key: 'escape' });
    toast('Sent Esc to interrupt', 'info');
  }

  openSendMenu() {
    this._sendPop?.remove();
    this._sendPop = null;
    const text = this.ta.value.trim();
    if (!text || !this.pane.id) return;
    const rect = this.sendBtn.getBoundingClientRect();
    const close = () => { this._sendPop?.remove(); this._sendPop = null; };
    const pop = h('div.send-pop', { role: 'menu' },
      h('button', { type: 'button', onclick: () => { close(); this.submit('now'); } },
        h('span.sp-ic', {}, '⚡'),
        h('span', {}, 'Send now', h('small', {}, 'Deliver immediately without waiting'))),
      h('button', { type: 'button', onclick: () => { close(); this.submit('interrupt'); } },
        h('span.sp-ic', {}, '⏹'),
        h('span', {}, 'Interrupt & Send now', h('small', {}, 'Stop current work first'))),
      h('button', { type: 'button', onclick: () => { close(); this.submit('queue'); } },
        h('span.sp-ic', {}, '🕒'),
        h('span', {}, 'Queue behind work', h('small', {}, 'Wait until tab finishes'))));
    document.body.append(pop);
    const pw = pop.offsetWidth || 215;
    const ph = pop.offsetHeight || 130;
    pop.style.left = Math.max(8, Math.min(window.innerWidth - pw - 8, rect.right - pw)) + 'px';
    pop.style.top = Math.max(8, rect.top - ph - 8) + 'px';
    this._sendPop = pop;
    const dismiss = (ev) => {
      if (!pop.contains(ev.target)) {
        close();
        document.removeEventListener('pointerdown', dismiss, true);
      }
    };
    setTimeout(() => document.addEventListener('pointerdown', dismiss, true), 0);
  }

  async submit(explicitMode = null) {
    const text = this.ta.value.trim();
    if (!text || !this.pane.id) return;
    const t = tabById(this.pane.id);
    const busy = !!(t && (t.state === 'working' || t.busy));
    const mode = explicitMode || (busy ? 'queue' : 'auto');
    this.ta.value = '';
    this.syncComposer();
    const r = await tool('send_prompt', { tab: this.pane.id, text, mode }, 30000);
    if (r?.ok === false || r?.error || r?.result?.error) {
      toast(r?.error || r?.result?.error || 'Could not send message', 'error');
      this.ta.value = text;
      this.syncComposer();
      return;
    }
    if (mode === 'queue') toast('Queued behind current work', 'ok');
    else if (mode === 'now') toast('Sending now', 'ok');
    else if (mode === 'interrupt') toast('Interrupting & sending now', 'ok');
    setTimeout(() => this.refresh(true), 450);
  }
}

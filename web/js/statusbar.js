import { $, h, on, emit, icon, pctClass, isDesk, tcOf, tcStyle, words } from './util.js';
import { S, tabById, acctOf } from './state.js';
import { panes } from './term.js';
import { emailOf, accountSub, tabAccountTitle } from './emails.js';
import { openMenu, closeSheet } from './sheet.js';
import { waitWords } from './asks.js';
import { hlogo } from './avatar.js';
import { lastQwen4Status, fetchQwen4Status } from './qwen4.js';

let qwenWarmed = false;
let qwenPollTimer = null;

function fmtKTok(n) {
  if (!n || n <= 0) return '0';
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${Math.round(n / 1_000)}k`;
  return String(n);
}

const BROWSER = {
  ready: ['browser ready', 'ok', 'BrowserSkill is ready: this tab\'s agent can drive its Chrome profile'],
  needs_install: ['browser: add BrowserSkill', 'warn', 'BrowserSkill is not in this tab\'s Chrome profile yet'],
  needs_enable: ['browser: turn on', 'warn', 'BrowserSkill is in the profile but turned off'],
  none: ['no browser', 'faint', 'No Chrome profile chosen for this tab\'s agent'],
};

const item = (key, cls, title, ...kids) => h('button.sb-i' + (cls ? '.' + cls : ''), { type: 'button', 'data-k': key, title }, ...kids.flat().filter((k) => k != null && k !== ''));
const ic = (name) => h('span.sb-ic', { html: icon(name) });
const plural = (n, w) => `${n} ${w}${n === 1 ? '' : 's'}`;

function usage(t) {
  const a = acctOf(t.account);
  const label = tabAccountTitle(t) || 'account';
  if (!a) return item('usage', '', label, h('span.sb-v', {}, label));
  const left = a.effective_left_pct ?? a.five_hour_left_pct;
  const expired = !!(t.auth_expired || a.auth_expired || a.login_state === 'expired' || a.login_state === 'logged_out' || (a.logged_in === false && a.login_state !== 'cli'));
  const buckets = (a.buckets?.length ? a.buckets : [{ bucket: '5 hour', left_pct: a.five_hour_left_pct }, { bucket: 'week', left_pct: a.week_left_pct }])
    .filter((b) => b.left_pct != null).map((b) => `${b.bucket} ${b.left_pct}% left`);
  const tip = [label, accountSub(a), ...buckets, expired && (t.auth_message || 'signed out — click to re-login'), a.usage_error && !expired && words(a.usage_error)].filter(Boolean).join(' · ');
  const cls = expired ? 'warn' : pctClass(left) === 'out' ? 'bad' : pctClass(left) === 'lo' ? 'warn' : '';
  return item('usage', cls, tip, h('span.sb-v', {}, label),
    !expired && left != null ? h('span.sb-meter', { html: `<i class="${pctClass(left)}" style="width:${Math.max(0, Math.min(100, left))}%"></i>` }) : null,
    expired ? h('span.sb-d', {}, 'sign in') : left != null ? h('span.sb-d', {}, left + '% left') : null);
}

function model(t) {
  const m = t.model || (acctOf(t.account)?.harness ? acctOf(t.account).harness + ' picks' : '');
  const tip = [t.model ? 'Model ' + t.model : 'The CLI picks its model', t.effort && 'effort ' + t.effort, t.model_queued && 'switching to ' + t.model_queued].filter(Boolean).join(' · ') + ': click to switch';
  return item('model', '', tip, ic('model'), h('span.sb-v', {}, m || 'model'),
    t.effort ? h('span.sb-d', {}, '· ' + t.effort) : null,
    t.model_queued ? h('span.sb-q', {}, '→ ' + t.model_queued) : null);
}

function browser(t) {
  const st = typeof t.browser === 'object' && t.browser ? t.browser.state || 'none' : t.browser ? 'ready' : 'none';
  const [word, cls, tip] = BROWSER[st] || [String(st).replace(/_/g, ' '), '', ''];
  const prof = typeof t.browser === 'object' && t.browser?.profile;
  const last = typeof t.browser === 'object' && t.browser?.last_action;
  return item('browser', cls, [tip, prof && 'profile ' + prof, last && 'last: ' + last].filter(Boolean).join(' · '), ic('globe'), h('span.sb-v', {}, word));
}

function loops(t) {
  const n = t.loops || 0;
  const jobs = (S.jobs?.jobs || []).filter((j) => j.tab === t.name).length;
  const words = [n || !jobs ? plural(n, 'loop') : '', jobs ? plural(jobs, 'job') : ''].filter(Boolean).join(' · ');
  return item('loops', n || jobs ? '' : 'faint', `This tab's loops and jobs: ${words}`, ic('loops'), h('span.sb-v', {}, words));
}

function git(t) {
  const g = t.git_facts;
  const warn = t.git_warn;
  const tip = [t.git, warn && '⚠ ' + warn].filter(Boolean).join(' · ') || 'Git';
  if (!g) {

    if (!t.git && !warn) return item('git', 'faint', 'Git: status, commit, push and pull', ic('branch'), h('span.sb-v', {}, 'git'));
    const word = t.git === 'not a git repo' || /not in git/.test(warn || '') ? 'no git' : 'git';
    return item('git', warn ? 'warn' : 'faint', tip, ic('branch'), h('span.sb-v', {}, word), warn ? h('span.sb-w', {}, '⚠') : null);
  }
  const bits = [g.error ? 'git error' : null, g.dirty ? g.dirty + ' changed' : null, g.unpushed ? '↑' + g.unpushed : null, g.behind ? '↓' + g.behind : null].filter(Boolean);
  return item('git', g.error ? 'bad' : warn ? 'warn' : '', tip, ic('branch'), h('span.sb-v', {}, g.branch || '?'),
    bits.length ? h('span.sb-d', {}, '· ' + bits.join(' ')) : null, warn ? h('span.sb-w', {}, '⚠') : null);
}

function state(t) {
  const extra = [waitWords(t) || (t.label && t.label !== t.state ? t.label : ''), t.queued_prompts ? t.queued_prompts + ' queued' : '', t.move_pending ? 'moving to ' + t.move_pending.to + ' when ' + t.move_pending.waiting_for + ' end' : ''].filter(Boolean).join(' · ');
  const tip = [t.state, t.waiting_for, t.background_work, extra].filter(Boolean).join(' · ') + ': click for the tab\'s options';
  return item('root', 'sb-state', tip, h('span.dot.' + (t.state || 'idle').split(' ')[0]), h('span.sb-v', {}, t.state || 'idle'), extra ? h('span.sb-d', {}, '· ' + extra) : null);
}

function color(t) {
  const c = tcOf(t);
  if (!c) return null;
  const b = item('color', '', `Accent color ${c}: click to change`, h('span.sb-sw'), h('span.sb-d', {}, c));
  b.setAttribute('style', tcStyle(t));
  return b;
}

function qwenOpts(t, a) {
  const isQwen = (t.harness || a?.harness) === 'qwen';
  if (!isQwen) return null;
  if (!qwenWarmed) {
    qwenWarmed = true;
    fetchQwen4Status(null);
  }
  const st = lastQwen4Status();
  const opts = st?.options;
  const act = st?.live_activity;
  const depth = Number(opts?.loop_depth || 1);
  const activeDepth = Number(opts?.active_loop_depth || 1);
  const cdOn = Number(opts?.loop_cd_omega || 0) > 0.001;
  const reload = !!opts?.restart_needed;
  const isPrefill = act?.phase === 'prefilling';
  const isWarn = !!act?.throttled || act?.memory_pressure === 'hard' || act?.memory_pressure === 'aborted';
  let lbl = reload ? 'Qwen4 · Reload oMLX'
    : depth > 1 ? `Qwen4 · Loop T=${activeDepth || depth}${cdOn ? '+CD' : ''}`
      : 'Qwen4 Options';
  if (!reload && isPrefill) {
    const tot = Math.max(Number(act.prefill_target || 0), Number(act.total_tokens || 0));
    const done = Math.min(Number(act.prefill_done || 0), tot);
    const prog = tot > 0 ? `${fmtKTok(done)}/${fmtKTok(tot)}` : 'prefill';
    lbl = `Qwen4 · ${prog}${act.throttled ? ' · throttled ⚠' : ''}`;
  } else if (!reload && isWarn && act?.memory_gb != null) {
    lbl = `${lbl} · ${Number(act.memory_gb).toFixed(0)}GB ⚠`;
  }
  const cls = 'sb-qwen' + ((reload || isWarn) ? ' warn' : depth > 1 ? ' on' : '');
  const tipParts = [
    act?.summary,
    act?.memory_gb != null ? `${Number(act.memory_gb).toFixed(1)} GB RAM` : null,
    opts?.auto_compact_pct ? `Auto-Compact ${opts.auto_compact_pct}%` : null,
    'Click for Qwen4 options & Fast Compact',
  ].filter(Boolean);
  return item('qwenopts', cls, tipParts.join(' · '),
    h('span.sb-ic.sb-qic', { html: hlogo('qwen') }),
    h('span.sb-v', {}, lbl),
    h('span.sb-d', {}, '▾'));
}

const DROP = ['color', 'loops', 'browser', 'git', 'model', 'usage'];
function fit(bar, items, st) {
  const W = bar.clientWidth;
  if (!W) return;
  bar.classList.add('measuring');
  const w = new Map(items.map((i) => [i, i.offsetWidth]));
  const sw = st.offsetWidth;
  bar.classList.remove('measuring');
  const GAP = 1, MORE = 36;
  let total = 8 + 12 + sw + items.reduce((a, i) => a + w.get(i) + GAP, 0);
  const dropped = [];
  for (const k of DROP) {
    if (total <= W) break;
    const it = items.find((i) => i.dataset.k === k);
    if (!it) continue;
    if (!dropped.length) total += MORE;
    total -= w.get(it) + GAP;
    dropped.push(it);
    it.remove();
  }
  if (!dropped.length) return;
  const more = item('more', '', 'More: ' + dropped.map((d) => d.querySelector('.sb-v')?.textContent || d.dataset.k).join(' · '), ic('more'));
  more.onclick = (e) => {
    e.stopPropagation();
    const r = more.getBoundingClientRect();
    openMenu({ x: r.left, y: r.top - 6, up: true }, h('div.sb-more', { onclick: (ev) => { const b = ev.target.closest('.sb-i'); if (!b) return; closeSheet(); emit('tabsection', b.dataset.k, r); } }, h('div.gl', {}, 'This tab'), dropped));
  };
  bar.insertBefore(more, bar.querySelector('.sb-gap'));
}

let sig = '';
function paintPaneQwenBars(splitView) {
  const st = lastQwen4Status();
  const act = st?.live_activity;
  const activeModel = st?.active_model || st?.server?.active_model || '';
  for (const p of panes.list) {
    if (!p?.qwenBar) continue;
    const pt = p.id ? tabById(p.id) : null;
    const pa = pt ? acctOf(pt.account) : null;
    const isQwen = !!(splitView && pt && (pt.harness || pa?.harness) === 'qwen');
    if (!isQwen) {
      if (!p.qwenBar.hidden) {
        p.qwenBar.hidden = true;
        p.qwenBar.replaceChildren();
        p.qwenBar.dataset.sig = '';
      }
      continue;
    }
    const opts = st?.options;
    const pSig = JSON.stringify([
      pt.id, pt.state, pt.busy, activeModel,
      opts?.loop_depth, opts?.active_loop_depth, opts?.loop_cd_omega, opts?.auto_compact_pct, opts?.restart_needed,
      act?.phase, act?.prefill_done, act?.prefill_target, act?.throttled, act?.memory_pressure, act?.memory_gb, act?.summary,
    ]);
    if (p.qwenBar.dataset.sig === pSig && !p.qwenBar.hidden) continue;
    p.qwenBar.dataset.sig = pSig;
    const pill = qwenOpts(pt, pa);
    if (!pill) {
      p.qwenBar.hidden = true;
      p.qwenBar.replaceChildren();
      continue;
    }
    pill.onclick = (e) => {
      e.stopPropagation();
      panes.focus(p.i);
      import('./qwen4.js').then((m) => m.openQwenOptionsPopover(pill.getBoundingClientRect(), pt.id));
    };
    const meta = act?.phase === 'prefilling' && act?.summary
      ? act.summary
      : activeModel;
    p.qwenBar.replaceChildren(
      pill,
      meta ? h('span.pq-meta', { title: meta }, meta) : null,
    );
    p.qwenBar.hidden = false;
  }
}

function paint() {
  const bar = $('#sbar');
  if (!bar) return;
  const splitView = isDesk() && panes.list.length > 1;
  const t = isDesk() ? tabById(panes.focused()?.id) : null;
  const qSt = lastQwen4Status();
  const qOpts = qSt?.options;
  const qAct = qSt?.live_activity;
  const anyVisibleQwenWorking = isDesk() && panes.list.some((p) => {
    const pt = p.id ? tabById(p.id) : null;
    const pa = pt ? acctOf(pt.account) : null;
    return pt && (pt.harness || pa?.harness) === 'qwen' && (pt.busy || pt.state === 'working' || qAct?.phase === 'prefilling');
  });
  if (anyVisibleQwenWorking) {
    if (!qwenPollTimer) {
      qwenPollTimer = setInterval(() => {
        const stillAny = isDesk() && panes.list.some((p) => {
          const pt = p.id ? tabById(p.id) : null;
          const pa = pt ? acctOf(pt.account) : null;
          return pt && (pt.harness || pa?.harness) === 'qwen';
        });
        if (!stillAny) {
          clearInterval(qwenPollTimer);
          qwenPollTimer = null;
          return;
        }
        fetchQwen4Status(null);
      }, 5000);
    }
  } else if (qwenPollTimer) {
    clearInterval(qwenPollTimer);
    qwenPollTimer = null;
  }
  paintPaneQwenBars(splitView);
  bar.hidden = !t;
  if (!t) { sig = ''; return; }
  bar.classList.toggle('tc', !!tcOf(t));
  bar.setAttribute('style', tcStyle(t));
  const a = acctOf(t.account);
  const jobs = (S.jobs?.jobs || []).filter((j) => j.tab === t.name).length;
  const s = JSON.stringify([t, splitView, a?.effective_left_pct, a?.five_hour_left_pct, a?.week_left_pct, a?.buckets, a?.logged_in, a?.login_state, a?.auth_expired, a?.is_default_label, jobs, bar.clientWidth, emailOf(a), qOpts?.loop_depth, qOpts?.active_loop_depth, qOpts?.loop_cd_omega, qOpts?.auto_compact_pct, qOpts?.restart_needed, qAct?.phase, qAct?.prefill_done, qAct?.throttled, qAct?.memory_pressure, qAct?.memory_gb]);
  if (s === sig) return;
  sig = s;
  const items = [color(t), usage(t), model(t), splitView ? null : qwenOpts(t, a), browser(t), loops(t), git(t)].filter(Boolean);
  const st = state(t);

  const had = bar.contains(document.activeElement) ? document.activeElement.closest('.sb-i')?.dataset.k : null;
  bar.replaceChildren(...items, h('span.sb-gap'), st);
  fit(bar, items, st);
  if (had) (bar.querySelector(`.sb-i[data-k="${had}"]`) || bar.querySelector('.sb-i'))?.focus({ preventScroll: true });
}

export function initStatusBar() {
  const bar = $('#sbar');
  bar.addEventListener('click', (e) => {
    const b = e.target.closest('.sb-i');
    if (!b) return;
    if (b.dataset.k === 'qwenopts') {
      e.stopPropagation();
      import('./qwen4.js').then((m) => m.openQwenOptionsPopover(b.getBoundingClientRect()));
      return;
    }
    emit('tabsection', b.dataset.k, b.getBoundingClientRect());
  });
  on('state', paint);
  on('asks', paint);
  on('focus', paint);
  on('qwen4-status', () => { sig = ''; paint(); });
  on('layout', () => { sig = ''; paint(); });
  addEventListener('resize', () => { sig = ''; paint(); });

  let rf = 0;
  let lastBarW = bar.clientWidth;
  new ResizeObserver(() => {
    const w = bar.clientWidth;
    if (w === lastBarW) return;
    lastBarW = w;
    cancelAnimationFrame(rf);
    rf = requestAnimationFrame(() => { sig = ''; paint(); });
  }).observe(bar);
  paint();
}

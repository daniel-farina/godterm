import { $, h, esc, on, emit, store, icon, isDesk, pctClass, debounce, hscroll, tcOf, tcStyle } from './util.js';
import { S } from './state.js';
import { emailOf, accountTitle, accountSub, tabAccountTitle } from './emails.js';
import { panes } from './term.js';
import { HARNESS, HCOLOR, HGLYPH, hlogo, harnessOf, hbadge, avatarHtml, avatarsOn, qwenPillHtml, qwenPillMeta, qwenCornerBadgeHtml } from './avatar.js';
import { findText, foundHtml, foundClick, onFound, foundNone } from './find.js';
import { waitWords, needsOk } from './asks.js';

const CHIPS = [
  ['all', 'All'], ['busy', 'Working'], ['wait', 'Needs you'], ['ready', 'Ready'], ['pinned', 'Pinned'],
];
const WORK_WINS = [
  ['now', 'Now', 0],
  ['15m', '15m', 15 * 60],
  ['3h', '3h', 3 * 3600],
  ['6h', '6h', 6 * 3600],
  ['24h', '24h', 24 * 3600],
  ['3d', '3d', 3 * 86400],
  ['7d', '7d', 7 * 86400],
  ['30d', '30d', 30 * 86400],
];
const BUSY = new Set(['working', 'background', 'busy']);
const WAIT = new Set(['approval', 'waiting', 'blocked', 'confirm']);
let chip = store.get('chip', 'all');
let workWin = store.get('workWin', 'now');
let workCustom = store.get('workWinCustom', { n: 2, u: 'h' });
if (!workCustom || typeof workCustom !== 'object') workCustom = { n: 2, u: 'h' };
let customOpen = false;
let sort = store.get('tsort', 'pos');
let grp = store.get('tgroup', 'account');
let hfilter = new Set();
let q = '';
let tabActions = () => {};
export const setTabActions = (fn) => (tabActions = fn);
let tabArchive = () => {};
export const setTabArchive = (fn) => (tabArchive = fn);

const UNIT_SECS = { m: 60, h: 3600, d: 86400 };
function workWinSecs() {
  if (workWin === 'custom') {
    const n = Math.max(1, Number(workCustom?.n) || 1);
    const u = UNIT_SECS[workCustom?.u] ? workCustom.u : 'h';
    return n * UNIT_SECS[u];
  }
  const found = WORK_WINS.find(([k]) => k === workWin);
  return found ? found[2] : 0;
}
function workWinLabel() {
  if (workWin === 'custom') {
    const n = Math.max(1, Number(workCustom?.n) || 1);
    const u = UNIT_SECS[workCustom?.u] ? workCustom.u : 'h';
    return `${n}${u}`;
  }
  const found = WORK_WINS.find(([k]) => k === workWin);
  return found ? found[1] : 'Now';
}

const posOf = (t) => parseInt(String(t.position || '').replace(/^tab /, ''), 10) || 0;

function fuzzy(hay, needle) {

  hay = hay.toLowerCase();
  const words = needle.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.every((w) => hay.includes(w))) return true;
  let i = 0;
  const n = needle.toLowerCase().replace(/\s+/g, '');
  for (const c of hay) if (c === n[i]) i++;
  return i === n.length && n.length > 2;
}

const waits = (t) => WAIT.has(t.state) || WAIT.has(t.label) || needsOk(t);

function keep(t) {
  if (hfilter.size && !hfilter.has(harnessOf(t))) return false;
  if (chip === 'busy') {
    const isNowBusy = BUSY.has(t.state) || !!t.busy;
    const secs = workWinSecs();
    if (secs <= 0) {
      if (!isNowBusy) return false;
    } else if (!isNowBusy) {
      if (t.state === 'not started') return false;
      const at = activeAt(t);
      if (!at || (Date.now() / 1000 - at) > secs) return false;
    }
  }
  if (chip === 'wait' && !waits(t)) return false;
  if (chip === 'ready' && t.state !== 'ready') return false;
  if (chip === 'pinned' && !t.pinned) return false;
  if (q && !fuzzy([t.name, t.folder, tabAccountTitle(t), t.account_label, emailOf(S.accounts.find((a) => a.account === t.account)), t.id, t.group, t.model, t.label, t.preview].filter(Boolean).join(' '), q)) return false;
  return true;
}

function activeAt(t) {
  return Number(t.active_at || 0);
}
const ORDER = { approval: 0, waiting: 1, working: 2, background: 3, ready: 4 };
function cmp(a, b) {

  if (sort !== 'recent' && sort !== 'oldest' && !!b.pinned - !!a.pinned) return !!b.pinned - !!a.pinned;
  if (sort === 'recent' || sort === 'oldest') {

    const d = activeAt(b) - activeAt(a);
    if (d) return sort === 'recent' ? d : -d;
    return posOf(a) - posOf(b);
  }
  if (sort === 'name') return String(a.name).localeCompare(b.name);
  if (sort === 'folder') return String(a.folder).localeCompare(b.folder);
  if (sort === 'state') return (ORDER[a.state] ?? 9) - (ORDER[b.state] ?? 9);
  return posOf(a) - posOf(b);
}

const STATUS = ['Needs you', 'Working', 'Ready', 'Other'];
const statusOf = (t) => waits(t) ? 0 : BUSY.has(t.state) || t.busy ? 1 : t.state === 'ready' ? 2 : 3;
function projectMeta(folder) {
  const raw = String(folder || '').trim().replace(/\/+$/, '');
  if (!raw || raw === '~') return { key: raw || 'Other', name: raw === '~' ? 'Home (~)' : 'No project', folder: raw };
  // Collapse sibling worktree directories like repo-wt-feat back under their base project name when present.
  const base = raw.split('/').pop() || raw;
  const canonical = base.replace(/-wt-[^/]+$/i, '') || base;
  const parent = raw.slice(0, raw.length - base.length);
  return { key: parent + canonical, name: canonical, folder: parent + canonical };
}
function groups(tabs) {
  if (grp === 'none') return [{ label: '', tabs: [...tabs].sort(cmp) }];
  const by = new Map();
  for (const t of tabs) {
    let k = t.account != null ? `a:${t.account}` : (t.account_label || 'Other'), label = tabAccountTitle(t) || 'Other', rank = 0, folder = '';
    if (grp === 'harness') { k = harnessOf(t); label = HARNESS[k] || k; }
    else if (grp === 'project') { const pm = projectMeta(t.folder); k = pm.key; label = pm.name; folder = pm.folder; }
    else if (grp === 'folder') k = label = t.folder || 'No folder';
    else if (grp === 'state') { rank = statusOf(t); k = label = STATUS[rank]; }
    if (!by.has(k)) by.set(k, { label, rank, acct: t.account, folder, tabs: [] });
    by.get(k).tabs.push(t);
  }
  const out = [...by.values()];
  if (grp === 'state') out.sort((a, b) => a.rank - b.rank);
  if (grp === 'folder' || grp === 'project') out.sort((a, b) => a.label.localeCompare(b.label));
  for (const g of out) g.tabs.sort(cmp);
  return out;
}

function agoWords(at) {
  const s = Math.max(0, Date.now() / 1000 - at);
  if (s < 75) return 'active now';
  const m = Math.round(s / 60);
  if (m < 60) return `active ${m} min ago`;
  const h = Math.round(m / 60);
  if (h < 48) return `active ${h} h ago`;
  return `active ${Math.round(h / 24)} days ago`;
}

function sub(t) {
  const bits = [];
  const w = waitWords(t);
  if (w && needsOk(t)) return w;
  if (w) bits.push(w);
  else if (t.label && t.label !== t.state) bits.push(t.label);
  else if (t.state && t.state !== 'ready') bits.push(t.state);
  if (t.waiting_for) bits.push(t.waiting_for);
  if (t.move_pending) bits.push('→ ' + t.move_pending.to + ' when ' + t.move_pending.waiting_for + ' end');
  if (t.folder && grp !== 'folder' && grp !== 'project') bits.push(t.folder);
  if (t.active_at && (sort === 'recent' || sort === 'oldest' || (chip === 'busy' && workWinSecs() > 0))) bits.push(agoWords(activeAt(t)));
  const acctTitle = tabAccountTitle(t);
  if ((grp === 'harness' || grp === 'project') && acctTitle) bits.push(acctTitle);
  return bits.join(' · ');
}

let lastHtml = '', dirty = true;

const seen = () => isDesk() && !$('#app').classList.contains('sq-side') ? !$('#app').classList.contains('noside') : $('#side').classList.contains('open');
function render() {
  if (!seen()) { dirty = true; return; }
  dirty = false;
  const list = $('#list');
  const vis = panes.visible();
  const paneSlot = new Map();
  vis.forEach((p, idx) => { if (p.id && !paneSlot.has(p.id)) paneSlot.set(p.id, idx + 1); });
  const focusId = panes.focused()?.id || '';
  const multi = panes.n > 1;
  let html = '';
  const av = avatarsOn();
  const open = S.tabs.filter(keep);

  if (q) html += `<div class="acct fhead"><span class="an">Open tabs</span><span>${open.length}</span></div>`;
  for (const g of groups(open)) {
    if (grp === 'account') {
      const a = S.accounts.find((x) => x.account === g.acct);
      const left = a?.effective_left_pct ?? a?.five_hour_left_pct;
      const eta = a?.quota_forecast?.eta_minutes;
      const etaTip = eta != null && eta > 0 && eta <= 90 ? ` (~${eta}m left at current burn)` : '';
      const title = accountTitle(a) || g.label;
      const subEm = accountSub(a);
      const authExpired = !!(a && (a.auth_expired || a.login_state === 'expired' || a.login_state === 'logged_out' || a.logged_in === false)) || g.tabs.some((t) => t.auth_expired);
      html += `<div class="acct${authExpired ? ' auth-warn' : ''}" data-acct="${esc(g.acct)}"><span class="an" title="${esc(title)}">${authExpired ? '<span class="auth-dot" title="Signed out / session expired"></span>' : ''}${esc(title)}${a?.harness && a.harness !== 'claude' ? ' · ' + esc(a.harness) : ''}${subEm ? ` <span class="em">${esc(subEm)}</span>` : ''}</span>`;
      if (authExpired && g.acct != null) html += `<button type="button" class="acct-relogin" data-relogin="${esc(g.acct)}" title="Re-login this account">Re-login</button>`;
      else if (left != null) html += `<span class="meter" title="${esc(left)}% left${esc(etaTip)}"><i class="${pctClass(left)}" style="width:${Math.max(0, Math.min(100, left))}%"></i></span>`;
      html += `<span>${g.tabs.length}</span></div>`;
    } else if (grp === 'project') {
      const gitTab = g.tabs.find((t) => t.git);
      const branch = gitTab ? String(gitTab.git).split(/\s+/)[0] : '';
      const hasBrowser = g.tabs.some((t) => t.browser_bound || (Array.isArray(t.bound_profiles) && t.bound_profiles.length));
      const busyCount = g.tabs.filter((t) => BUSY.has(t.state) || t.busy).length;
      html += `<div class="acct proj-hd"><span class="an" title="${esc(g.folder || g.label)}">${esc(g.label)}${branch ? ` <span class="proj-br">${esc(branch)}</span>` : ''}${hasBrowser ? ' <span class="proj-br" title="Chrome profile bound">Chrome</span>' : ''}</span>` +
        `<span class="proj-rt">${busyCount ? `<span class="proj-busy" title="${busyCount} working">${busyCount}●</span>` : ''}<span>${g.tabs.length}</span>${g.folder ? `<button type="button" class="proj-add" data-proj-new="${esc(g.folder)}" title="New tab in ${esc(g.label)}" aria-label="New tab in ${esc(g.label)}">+</button>` : ''}</span></div>`;
    } else if (grp === 'harness') {
      html += `<div class="acct" data-h="${esc(harnessOf(g.tabs[0] || {}))}"><span class="an" title="${esc(g.label)}">${esc(g.label)}</span><span>${g.tabs.length}</span></div>`;
    } else if (grp !== 'none') {
      html += `<div class="acct"><span class="an" title="${esc(g.label)}">${esc(g.label)}</span><span>${g.tabs.length}</span></div>`;
    }
const cleanPreview = (s) => String(s || '')
  .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
  .replace(/`([^`]*)`/g, '$1')
  .replace(/\*\*([^*]+)\*\*/g, '$1')
  .replace(/__([^_]+)__/g, '$1')
  .replace(/(^|\s)\*([^*\n]+)\*(?=\s|[.,!?:;]|$)/g, '$1$2')
  .replace(/^\s{0,3}(?:#{1,6}|>|[-*+])\s+/gm, '')
  .replace(/\s+/g, ' ')
  .trim();
const isGitHazard = (w) => /conflict|detach|rebase|merge|diverge|behind|error|fail|corrupt/i.test(String(w || ''));

    for (const t of g.tabs) {
      const need = needsOk(t);
      const qn = t.queued_prompts || 0;
      const meta = sub(t);
      const prev = !need && t.preview ? cleanPreview(t.preview) : '';
      const gitTag = !t.git_warn ? ''
        : isGitHazard(t.git_warn)
          ? ` <span class="gitw" style="color:var(--warn)" title="Git: ${esc(t.git_warn)}">⚠</span>`
          : ` <span class="gitd" title="Git: ${esc(t.git_warn)}"></span>`;
      const isShown = paneSlot.has(t.id);
      const isCur = isShown && t.id === focusId;
      const slot = multi ? paneSlot.get(t.id) : 0;
      const paneTag = slot ? `<span class="pane-pill${isCur ? ' cur' : ''}" title="Split pane ${slot}${isCur ? ' (selected)' : ''}" aria-label="Pane ${slot}${isCur ? ', selected' : ''}">${slot}</span>` : '';
      const qhBadge = harnessOf(t) === 'qwen' ? ` ${qwenPillHtml(t.qwen_harness || S.accounts.find((a) => a.account === t.account)?.qwen_harness || 'claude', 'row-qpill')}` : '';
      const authTag = t.auth_expired ? ` <span class="row-auth" title="${esc(t.auth_message || 'Session expired — sign in again')}">Sign in</span>` : '';
      html += `<div class="row${isShown ? ' on' : ''}${isCur ? ' cur' : ''}${av ? ' hasav' : ''}${tcOf(t) ? ' tc" style="' + tcStyle(t) : ''}" role="listitem" tabindex="0" aria-current="${isCur ? 'true' : isShown ? 'location' : 'false'}" data-id="${esc(t.id)}" data-acct="${esc(t.account)}" data-h="${esc(harnessOf(t))}" draggable="${isDesk()}">` +
        `${av ? avatarHtml(t) : `<span class="dot ${esc(t.state)}"></span>`}<span class="tx"><span class="n">${av ? '' : hbadge(harnessOf(t), t)}${esc(t.name)}${qhBadge}${authTag}${t.pinned ? ` <span class="pin-ic" title="Pinned" aria-label="Pinned">${icon('pin')}</span>` : ''}${need ? ' <span class="need-q" title="Needs your input">?</span>' : ''}${qn > 0 ? ` <span class="q-pill" title="${qn} queued prompt${qn > 1 ? 's' : ''}">+${qn}</span>` : ''}${gitTag}</span>` +
        `<span class="s${need ? ' need' : ''}">${t.route ? `<span class="rtb" data-s="${t.route.state === 'on' || t.route.state === 'idle' ? 'on' : 'warn'}" title="${esc(t.route.detail || 'Routed via ' + t.route.name)}">via ${esc(t.route.name)}</span> ` : ''}${prev ? `<span class="prev" title="${esc(prev)}">${esc(prev)}</span>` : esc(meta)}</span>${prev && meta ? `<span class="s s-meta">${esc(meta)}</span>` : ''}</span>${indicators(t)}${paneTag}<button class="ib ar" data-arch="1" aria-label="${!t.running && !t.session_id ? 'Remove empty tab ' : 'Archive '}${esc(t.name)}" title="${!t.running && !t.session_id ? 'Remove empty tab' : 'Archive (undo for 5 s)'}">${icon(!t.running && !t.session_id ? 'x' : 'archive')}</button><button class="ib act-b" data-act="1" aria-label="Tab actions" title="Tab actions">${icon('dots')}</button></div>`;
    }
  }

  if (q && !open.length && foundNone()) html = `<div class="empty">Nothing matches "${esc(q)}": no open tab, archived tab or other session</div>`;
  else {
    if (q && !open.length) html += '<div class="empty fnone">No open tab matches</div>';
    if (!html) {
      const busyEmpty = chip === 'busy' && workWinSecs() > 0
        ? `No tabs active in the last ${esc(workWinLabel())}`
        : chip === 'busy' ? 'No tabs working right now' : '';
      html = `<div class="empty">${S.tabs.length ? (hfilter.size ? `No ${[...hfilter].map((k) => HARNESS[k] || k).join(' / ')} tabs match` : (busyEmpty || 'No tab matches')) : S.version ? 'No tabs yet: New tab opens one' : 'Connecting to GodTerm...'}</div>`;
    }
    html += foundHtml();
  }
  renderDock();
  if (html === lastHtml) return;
  lastHtml = html;
  list.innerHTML = html;
}

let lastDock = '';
function renderDock() {
  const dock = $('#side-dock');
  if (!dock) return;
  const byH = new Map();
  for (const a of S.accounts || []) {
    const k = a.harness || 'claude';
    if (!byH.has(k)) byH.set(k, { key: k, accts: [], tabs: [] });
    byH.get(k).accts.push(a);
  }
  for (const t of S.tabs || []) {
    const k = harnessOf(t);
    if (!byH.has(k)) byH.set(k, { key: k, accts: [], tabs: [] });
    byH.get(k).tabs.push(t);
  }
  // Always surface Qwen4 as a first-class circular ring in #side-dock so users can launch/configure it in 1 click.
  if (!byH.has('qwen')) byH.set('qwen', { key: 'qwen', accts: [], tabs: [] });
  const items = [...byH.values()];
  if (items.length === 0) { dock.hidden = true; return; }
  dock.hidden = false;
  for (const k of [...hfilter]) if (!byH.has(k)) hfilter.delete(k);
  const C = 2 * Math.PI * 16; // r=16 circumference ~100.53
  let ringsHtml = '';
  const filtering = hfilter.size > 0;
  const totalTabs = (S.tabs || []).length;
  const allCap = `All providers · ${totalTabs} ${totalTabs === 1 ? 'tab' : 'tabs'}`;
  if (items.length > 1) {
    const allOn = !filtering;
    const anyNeed = (S.tabs || []).some(waits);
    const anyBusy = (S.tabs || []).some((t) => BUSY.has(t.state) || t.busy);
    const allTip = `All providers · ${totalTabs} ${totalTabs === 1 ? 'tab' : 'tabs'} (show every provider)`;
    ringsHtml += `<button type="button" class="dock-ring dock-all${allOn ? ' on' : ''}${anyBusy ? ' busy' : ''}${anyNeed ? ' need' : ''}" data-h="" data-cap="${esc(allCap)}" data-col="var(--text)" style="--hc:var(--text)" aria-pressed="${allOn}" title="${esc(allTip)}" aria-label="${esc(allTip)}">` +
      `<svg class="dr-svg" viewBox="0 0 38 38" aria-hidden="true"><circle class="dr-bg" cx="19" cy="19" r="16"/></svg>` +
      `<svg class="dr-ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="4" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.5"/></svg>` +
      `${anyNeed && !allOn ? '<i class="dr-dot"></i>' : ''}</button>`;
  }
  const activeNames = [];
  let activeCount = 0;
  let activeColor = 'var(--dim)';
  for (const it of items) {
    const k = it.key;
    const col = HCOLOR[k] || 'var(--accent)';
    const lefts = it.accts.map((a) => a.effective_left_pct ?? a.five_hour_left_pct).filter((x) => x != null);
    const best = lefts.length ? Math.max(...lefts) : null;
    const pct = best != null ? Math.max(0, Math.min(100, best)) : 100;
    const busy = it.tabs.some((t) => BUSY.has(t.state) || t.busy);
    const need = it.tabs.some(waits);
    const on = hfilter.has(k);
    const dim = filtering && !on;
    const dash = ((100 - pct) / 100) * C;
    const isQwen = k === 'qwen';
    const qh = isQwen ? (it.tabs[0]?.qwen_harness || it.accts[0]?.qwen_harness || store.get('qwen.harness', 'claude') || 'claude') : null;
    const qLabel = qh ? qwenPillMeta(qh).label : '';
    const nameLabel = isQwen ? `Qwen4 · ${qLabel}` : (HARNESS[k] || k);
    const capText = it.tabs.length
      ? `${nameLabel} · ${it.tabs.length} ${it.tabs.length === 1 ? 'tab' : 'tabs'}`
      : isQwen ? `${nameLabel} · click to launch` : `${nameLabel} · 0 tabs`;
    if (on) {
      activeNames.push(nameLabel);
      activeCount += it.tabs.length;
      activeColor = col;
    }
    const tip = isQwen
      ? `Qwen4 (${qLabel} harness) · ${it.tabs.length} ${it.tabs.length === 1 ? 'tab' : 'tabs'}${it.tabs.length ? ' (click to focus, right-click for setup/new tab)' : ' (click to launch or set up Qwen4)'}`
      : `${HARNESS[k] || k} · ${it.tabs.length} ${it.tabs.length === 1 ? 'tab' : 'tabs'}${best != null ? ` · ${best}% best left` : ''}${need ? ' · needs input' : busy ? ' · working' : ''} (click to focus, Shift/⌘-click to multi-select, right-click for actions)`;
    const mark = hlogo(k) || `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round">${HGLYPH[k] || '<circle cx="12" cy="12" r="5"/>'}</svg>`;
    const cornerBadge = isQwen && qh !== 'qwen_code' ? qwenCornerBadgeHtml(qh) : '';
    ringsHtml += `<button type="button" class="dock-ring${on ? ' on' : ''}${dim ? ' dim' : ''}${busy ? ' busy' : ''}${need ? ' need' : ''}${best != null && best < 15 ? ' low' : ''}" data-h="${esc(k)}" data-tabs="${it.tabs.length}" data-cap="${esc(capText)}" data-col="${esc(col)}" style="--hc:${col}" aria-pressed="${on}" title="${esc(tip)}" aria-label="${esc(tip)}">` +
      `<svg class="dr-svg" viewBox="0 0 38 38" aria-hidden="true"><circle class="dr-bg" cx="19" cy="19" r="16"/><circle class="dr-arc" cx="19" cy="19" r="16" stroke-dasharray="${C.toFixed(1)}" stroke-dashoffset="${dash.toFixed(1)}"/></svg>` +
      `<span class="dr-ic" aria-hidden="true">${mark}</span>` +
      `${cornerBadge}${need ? '<i class="dr-dot"></i>' : ''}</button>`;
  }
  const baseCap = activeNames.length
    ? `${activeNames.join(' + ')} · ${activeCount} ${activeCount === 1 ? 'tab' : 'tabs'}`
    : allCap;
  const baseCol = activeNames.length === 1 ? activeColor : 'var(--dim)';
  const html = `<div class="dock-rings">${ringsHtml}</div><div class="dock-cap${activeNames.length ? ' on' : ''}" data-base="${esc(baseCap)}" data-base-col="${esc(baseCol)}" style="--dc:${esc(baseCol)}"><i class="dock-cap-dot"></i><span class="dock-cap-tx">${esc(baseCap)}</span></div>`;
  if (html === lastDock) return;
  lastDock = html;
  dock.innerHTML = html;
}
export const renderTabs = () => { if (dirty || seen()) render(); };
export const getGroupMode = () => grp;
export function setGroupMode(next) {
  const sel = $('#tgroup');
  if (sel && [...sel.options].some((o) => o.value === next)) {
    grp = next;
    sel.value = next;
    store.set('tgroup', next);
    render();
  }
}

export const tabOrder = () => groups(S.tabs).flatMap((g) => g.tabs).map((t) => t.id);

function paintWorkWin() {
  const bar = $('#work-win');
  if (!bar) return;
  const show = chip === 'busy';
  bar.hidden = !show;
  if (!show) return;

  const pills = h('div.wsub-pills', {});
  for (const [k, label] of WORK_WINS) {
    pills.append(h('button.wchip' + (workWin === k ? '.on' : ''), {
      type: 'button',
      'data-w': k,
      'aria-pressed': String(workWin === k),
      title: k === 'now' ? 'Currently working right now' : `Active in the last ${label}`,
      onclick: () => {
        workWin = k;
        customOpen = false;
        store.set('workWin', k);
        paintWorkWin();
        render();
      },
    }, label));
  }
  const customLbl = workWin === 'custom' ? workWinLabel() : 'Custom';
  pills.append(h('button.wchip.wchip-c' + (workWin === 'custom' || customOpen ? '.on' : ''), {
    type: 'button',
    'data-w': 'custom',
    'aria-pressed': String(workWin === 'custom'),
    title: 'Set a custom timeframe (minutes, hours, or days)',
    onclick: () => {
      customOpen = !customOpen;
      paintWorkWin();
      if (customOpen) bar.querySelector('.wsub-num')?.focus();
    },
  }, customLbl));

  const kids = [pills];
  if (customOpen) {
    const num = h('input.wsub-num', {
      type: 'number',
      min: 1,
      max: 365,
      value: String(Math.max(1, Number(workCustom?.n) || 2)),
      'aria-label': 'Custom timeframe value',
    });
    const unit = h('select.wsub-unit', { 'aria-label': 'Custom timeframe unit' }, [
      ['m', 'min'],
      ['h', 'hours'],
      ['d', 'days'],
    ].map(([v, l]) => h('option', { value: v, selected: (workCustom?.u || 'h') === v }, l)));
    const applyCustom = (e) => {
      e?.preventDefault();
      const n = Math.max(1, Math.min(365, Math.round(Number(num.value) || 1)));
      const u = UNIT_SECS[unit.value] ? unit.value : 'h';
      workCustom = { n, u };
      workWin = 'custom';
      customOpen = false;
      store.set('workWinCustom', workCustom);
      store.set('workWin', 'custom');
      paintWorkWin();
      render();
    };
    const form = h('form.wsub-custom', { onsubmit: applyCustom },
      h('span.wsub-lbl', {}, 'Last'),
      num,
      unit,
      h('button.wsub-go', { type: 'submit' }, 'Apply'));
    kids.push(form);
  }
  bar.replaceChildren(...kids);
  hscroll(pills);
}

export function initTabs() {
  const chips = $('#chips');
  for (const [k, l] of CHIPS) chips.append(h('button.chip' + (k === chip ? '.on' : ''), { 'data-k': k, onclick: () => {
    chip = k; store.set('chip', k);
    for (const c of chips.children) c.classList.toggle('on', c.dataset.k === k);
    paintWorkWin();
    render();
  } }, l));
  hscroll(chips);
  paintWorkWin();
  setInterval(() => { if (chip === 'busy' && workWinSecs() > 0 && seen()) render(); }, 30000);
  $('#tsort').value = sort;
  $('#tsort').onchange = (e) => { sort = e.target.value; store.set('tsort', sort); render(); };
  if (![...$('#tgroup').options].some((o) => o.value === grp)) grp = 'account';
  $('#tgroup').value = grp;
  $('#tgroup').onchange = (e) => { grp = e.target.value; store.set('tgroup', grp); render(); };
  $('#q').addEventListener('input', debounce((e) => { q = e.target.value.trim(); render(); }, 80));
  $('#q').addEventListener('input', (e) => findText(e.target.value.trim()));
  onFound(render);
  const list = $('#list');
  list.addEventListener('click', (e) => {
    const rbtn = e.target.closest('[data-relogin]');
    if (rbtn) {
      e.stopPropagation();
      const acctNum = Number(rbtn.dataset.relogin);
      if (acctNum) import('./accounts.js').then((m) => m.reloginAccount(acctNum));
      return;
    }
    const pbtn = e.target.closest('[data-proj-new]');
    if (pbtn) {
      e.stopPropagation();
      const dir = pbtn.dataset.projNew || '';
      import('./manage.js').then((m) => m.newTabSheet(null, dir));
      return;
    }
    if (foundClick(e)) return;
    const row = e.target.closest('.row');
    if (!row) return;
    if (e.target.closest('[data-arch]')) return tabArchive(row.dataset.id);
    const b = e.target.closest('[data-act]');
    if (b) { const r = b.getBoundingClientRect(); return tabActions(row.dataset.id, { x: r.left, y: r.bottom + 4 }); }
    panes.show(row.dataset.id);
    emit('picked', row.dataset.id);
  });
  list.addEventListener('keydown', (e) => {
    const row = e.target.closest('.row');
    if (row && e.target === row && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); row.click(); }

    if (!row || e.altKey || e.metaKey || e.ctrlKey) return;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp' || e.key === 'Home' || e.key === 'End') {
      const rows = [...list.querySelectorAll('.row')];
      const i = rows.indexOf(row);
      const to = e.key === 'Home' ? rows[0] : e.key === 'End' ? rows[rows.length - 1] : rows[i + (e.key === 'ArrowDown' ? 1 : -1)];
      if (to) { e.preventDefault(); to.focus(); to.scrollIntoView({ block: 'nearest' }); }
    } else if (e.key === 'F10' && e.shiftKey) {
      e.preventDefault();
      const r = row.getBoundingClientRect();
      tabActions(row.dataset.id, { x: r.left + 40, y: r.bottom });
    }
  });
  list.addEventListener('contextmenu', (e) => {
    const row = e.target.closest('.row:not(.frow)');
    if (row) { e.preventDefault(); tabActions(row.dataset.id, { x: e.clientX, y: e.clientY }); }
  });
  let dragTabId = '';
  const clearDropHints = () => {
    for (const el of list.querySelectorAll('.drop-target')) {
      el.classList.remove('drop-target');
      el.removeAttribute('data-drop-hint');
    }
    const dockEl = $('#side-dock');
    if (dockEl) {
      for (const el of dockEl.querySelectorAll('.drop-ring')) el.classList.remove('drop-ring');
      const cap = dockEl.querySelector('.dock-cap');
      const tx = cap?.querySelector('.dock-cap-tx');
      if (cap && tx && cap.classList.contains('drop-mode')) {
        cap.classList.remove('drop-mode', 'hover');
        tx.textContent = cap.dataset.base || '';
        cap.style.setProperty('--dc', cap.dataset.baseCol || 'var(--dim)');
      }
    }
  };
  list.addEventListener('dragstart', (e) => {
    const row = e.target.closest('.row');
    if (!row) return;
    dragTabId = row.dataset.id || '';
    row.classList.add('dragging');
    e.dataTransfer.effectAllowed = 'move';
    e.dataTransfer.setData('text/gt-tab', dragTabId);
  });
  list.addEventListener('dragend', () => {
    dragTabId = '';
    for (const el of list.querySelectorAll('.row.dragging')) el.classList.remove('dragging');
    clearDropHints();
  });
  const resolveListDropTarget = (targetEl) => {
    const acctEl = targetEl.closest('.acct[data-acct]');
    if (acctEl) return { kind: 'acct', acct: Number(acctEl.dataset.acct), el: acctEl };
    const harEl = targetEl.closest('.acct[data-h]');
    if (harEl) return { kind: 'harness', h: harEl.dataset.h, el: harEl };
    const rowEl = targetEl.closest('.row[data-acct]');
    if (rowEl && grp === 'account') {
      const a = Number(rowEl.dataset.acct);
      const hd = list.querySelector(`.acct[data-acct="${a}"]`) || rowEl;
      return { kind: 'acct', acct: a, el: hd };
    }
    if (rowEl && grp === 'harness' && rowEl.dataset.h) {
      const hk = rowEl.dataset.h;
      const hd = list.querySelector(`.acct[data-h="${hk}"]`) || rowEl;
      return { kind: 'harness', h: hk, el: hd };
    }
    return null;
  };
  list.addEventListener('dragover', (e) => {
    if (!e.dataTransfer.types.includes('text/gt-tab')) return;
    const srcTab = dragTabId ? S.tabs.find((x) => x.id === dragTabId) : null;
    const hit = resolveListDropTarget(e.target);
    if (!hit) { clearDropHints(); return; }
    if (hit.kind === 'acct' && srcTab && srcTab.account === hit.acct) { clearDropHints(); return; }
    if (hit.kind === 'harness' && srcTab && harnessOf(srcTab) === hit.h) { clearDropHints(); return; }
    e.preventDefault();
    e.dataTransfer.dropEffect = 'move';
    clearDropHints();
    hit.el.classList.add('drop-target');
    const srcH = srcTab ? harnessOf(srcTab) : '';
    const dstH = hit.kind === 'harness'
      ? hit.h
      : (S.accounts.find((a) => a.account === hit.acct)?.harness || 'claude');
    hit.el.setAttribute('data-drop-hint', srcH && dstH && srcH !== dstH ? 'Handoff here' : 'Move here');
  });
  list.addEventListener('dragleave', (e) => {
    if (!list.contains(e.relatedTarget)) clearDropHints();
  });
  list.addEventListener('drop', (e) => {
    if (!e.dataTransfer.types.includes('text/gt-tab')) return;
    const tabId = e.dataTransfer.getData('text/gt-tab') || dragTabId;
    const hit = resolveListDropTarget(e.target);
    clearDropHints();
    dragTabId = '';
    if (!tabId || !hit) return;
    e.preventDefault();
    if (hit.kind === 'acct') {
      import('./manage.js').then((m) => m.moveTabWithUndo(tabId, hit.acct));
    } else if (hit.kind === 'harness') {
      import('./manage.js').then((m) => m.moveTabToProvider(tabId, hit.h));
    }
  });
  on('state', render);
  on('asks', render);
  on('emails', () => { lastHtml = ''; render(); });
  on('focus', render);
  const dock = $('#side-dock');
  if (dock) {
    const paintCap = (b) => {
      const cap = dock.querySelector('.dock-cap');
      const tx = cap?.querySelector('.dock-cap-tx');
      if (!cap || !tx) return;
      if (b) {
        tx.textContent = b.dataset.cap || cap.dataset.base || '';
        cap.style.setProperty('--dc', b.dataset.col || cap.dataset.baseCol || 'var(--dim)');
        cap.classList.add('hover');
      } else {
        tx.textContent = cap.dataset.base || '';
        cap.style.setProperty('--dc', cap.dataset.baseCol || 'var(--dim)');
        cap.classList.remove('hover');
      }
    };
    dock.addEventListener('pointerover', (e) => {
      const b = e.target.closest('.dock-ring');
      if (b) paintCap(b);
    });
    dock.addEventListener('pointerleave', () => paintCap(null));
    dock.addEventListener('focusin', (e) => {
      const b = e.target.closest('.dock-ring');
      if (b) paintCap(b);
    });
    dock.addEventListener('focusout', () => paintCap(null));
    dock.addEventListener('dragover', (e) => {
      if (!e.dataTransfer.types.includes('text/gt-tab')) return;
      const b = e.target.closest('.dock-ring[data-h]');
      if (!b || !b.dataset.h) return;
      e.preventDefault();
      e.dataTransfer.dropEffect = 'move';
      for (const el of dock.querySelectorAll('.drop-ring')) if (el !== b) el.classList.remove('drop-ring');
      b.classList.add('drop-ring');
      const cap = dock.querySelector('.dock-cap');
      const tx = cap?.querySelector('.dock-cap-tx');
      if (cap && tx) {
        const srcTab = dragTabId ? S.tabs.find((x) => x.id === dragTabId) : null;
        const cross = srcTab && harnessOf(srcTab) !== b.dataset.h;
        tx.textContent = `Drop to ${cross ? 'handoff' : 'move'} → ${HARNESS[b.dataset.h] || b.dataset.h}`;
        cap.style.setProperty('--dc', b.dataset.col || 'var(--accent)');
        cap.classList.add('hover', 'drop-mode');
      }
    });
    dock.addEventListener('dragleave', (e) => {
      if (!dock.contains(e.relatedTarget)) clearDropHints();
    });
    dock.addEventListener('drop', (e) => {
      if (!e.dataTransfer.types.includes('text/gt-tab')) return;
      const b = e.target.closest('.dock-ring[data-h]');
      const tabId = e.dataTransfer.getData('text/gt-tab') || dragTabId;
      clearDropHints();
      dragTabId = '';
      if (!b || !b.dataset.h || !tabId) return;
      e.preventDefault();
      import('./manage.js').then((m) => m.moveTabToProvider(tabId, b.dataset.h));
    });
    dock.addEventListener('click', (e) => {
      const b = e.target.closest('.dock-ring');
      if (!b) return;
      const k = b.dataset.h || '';
      if (k === 'qwen' && Number(b.dataset.tabs || 0) === 0 && !e.metaKey && !e.ctrlKey && !e.shiftKey) {
        import('./qwen4.js').then((m) => m.qwen4Sheet());
        return;
      }
      if (!k) {
        hfilter.clear();
      } else if (e.metaKey || e.ctrlKey || e.shiftKey) {
        if (hfilter.has(k)) hfilter.delete(k);
        else hfilter.add(k);
      } else if (hfilter.size === 1 && hfilter.has(k)) {
        hfilter.clear();
      } else {
        hfilter = new Set([k]);
      }
      render();
    });
    dock.addEventListener('contextmenu', async (e) => {
      const b = e.target.closest('.dock-ring');
      if (!b || !b.dataset.h) return;
      e.preventDefault();
      const k = b.dataset.h;
      const r = b.getBoundingClientRect();
      const [{ openMenu, closeSheet }, { newTabSheet }, { accountsSheet }, qwenMod] = await Promise.all([
        import('./sheet.js'),
        import('./manage.js'),
        import('./accounts.js'),
        k === 'qwen' ? import('./qwen4.js') : Promise.resolve(null),
      ]);
      const onlyK = hfilter.size === 1 && hfilter.has(k);
      openMenu({ x: r.left, y: r.top - 8, up: true }, h('div.mbody.slide', {},
        h('div.mhead', {}, h('div.mt', {}, HARNESS[k] || k)),
        h('div.list', {},
          k === 'qwen' ? h('button.li', { type: 'button', onclick: () => { closeSheet(); qwenMod.qwen4Sheet(); } },
            h('span.ll', {}, 'Launch / Configure Qwen4 (Harness & Server)')) : null,
          h('button.li', { type: 'button', onclick: () => { closeSheet(); if (onlyK) hfilter.clear(); else hfilter = new Set([k]); render(); } },
            h('span.ll', {}, onlyK ? 'Show all providers' : `Only ${HARNESS[k] || k}`)),
          h('button.li', { type: 'button', onclick: () => { closeSheet(); if (hfilter.has(k)) hfilter.delete(k); else hfilter.add(k); render(); } },
            h('span.ll', {}, hfilter.has(k) ? `Hide ${HARNESS[k] || k} from filter` : `Add ${HARNESS[k] || k} to filter`)),
          h('button.li', { type: 'button', onclick: () => { closeSheet(); accountsSheet(k); } },
            h('span.ll', {}, `Manage ${HARNESS[k] || k} accounts`)),
          h('button.li', { type: 'button', onclick: () => { closeSheet(); newTabSheet(k); } },
            h('span.ll', {}, `New ${HARNESS[k] || k} tab`)),
          h('button.li', { type: 'button', onclick: () => { closeSheet(); accountsSheet('quotas'); } },
            h('span.ll', {}, 'All Usage & Quotas')))));
    });
  }
}

function indicators(t) {
  const run = (S.loops || []).filter((l) => l.tab === t.id).length;
  const jobs = (S.jobs?.jobs || []).filter((j) => j.tab === t.name);
  const live = jobs.filter((j) => !j.paused).length;
  const idle = jobs.length - live;
  const on = Math.min(run + live, 5), off = Math.min(idle, 5 - on);
  if (!on && !off) return '';
  const tip = [run && run + ' loop' + (run > 1 ? 's' : ''), live && live + ' scheduled', idle && idle + ' paused'].filter(Boolean).join(', ');
  return `<span class="ind" title="${esc(tip)}">${'<i class="run"></i>'.repeat(on)}${'<i></i>'.repeat(off)}</span>`;
}

import { $, h, on, emit, toast, store, pctClass, idOf, icon, isDesk, li, group, SWATCHES, words, cronWords, failRow } from './util.js';
import { tool } from './conn.js';
import { S, tabById } from './state.js';
import { openSheet, openMenu, closeSheet, sheetKind } from './sheet.js';
import { panes } from './term.js';
import { acctOf } from './state.js';
import { ownQuestion, openTabChat } from './chat.js';
import { emailOf, emailsOn, emailToggle } from './emails.js';
import { avatarHtml, avatarsOn, setAvatarsOn, pickImage, HARNESS, hbadge } from './avatar.js';
import { ebvAvailable, ebvShown, ebvOpen, toggleEbv, stopEbv } from './ebv.js';

const say = (r, fallback) => r?.result?.say || r?.say || fallback;

export async function run(name, args, done = 'Done', extra) {
  const r = await tool(name, args, 60000, extra);
  const conf = r.needs_confirmation ? r : r.result?.needs_confirmation ? r.result : null;
  if (conf) { if (conf.token) ownQuestion(conf.token); return confirmSheet(name, conf); }
  if (r.ok === false || r.error) { toast(r.error || r.result?.error || 'It did not work', 'error'); return r; }
  toast(say(r, done), 'ok');
  followMoves(r);
  return r;
}

function followMoves(r) {
  for (const m of r?.result?.moved || []) {
    if (!m?.now || !m.from) continue;
    const i = panes.list.findIndex((p) => p.id === m.from);
    if (i >= 0) panes.show(m.now, i);
  }
}

function confirmSheet(name, c) {
  const q = typeof c.needs_confirmation === 'string' ? c.needs_confirmation : c.question || 'Go ahead?';
  return new Promise((resolve) => {
    const yes = async () => {
      closeSheet();

      resolve(await run(name, c.token ? { confirm_token: c.token } : { ...(c.args || {}), confirm: true }, 'Done', { user_says: 'yes' }));
    };
    openSheet({ kind: 'confirm' }, h('div.sh-title', {}, h('span', {}, 'Confirm')), h('div.appr-q', {}, q),
      h('div.appr-btns', {}, h('button.btn.pri', { onclick: yes }, 'Yes'), h('button.btn', { onclick: async () => {
        closeSheet();

        if (c.token) await tool(name, { confirm_token: c.token }, 60000, { user_says: 'no' });
        resolve(null);
      } }, 'No')));
  });
}

const field = (label, el) => h('label.field', {}, label, el);
const title = (t, extra) => h('div.sh-title', {}, h('span', {}, t), extra, h('button.ib', { 'aria-label': 'Close', title: 'Close', onclick: closeSheet, html: icon('x') }));

function acctSelect(cur, filter) {
  const s = h('select');
  for (const a of S.accounts) {
    if (filter && !filter(a)) continue;
    const left = a.effective_left_pct ?? a.five_hour_left_pct;
    s.append(h('option', { value: a.account, disabled: a.available === false || a.logged_in === false, selected: a.account === cur },
      `${a.label}${a.harness ? ' (' + a.harness + ')' : ''}${emailOf(a) ? ' · ' + emailOf(a) : ''}${left != null ? ' · ' + left + '% left' : ''}`));
  }
  return s;
}
const harnessOf = (n) => S.accounts.find((a) => a.account === n)?.harness || 'claude';

export { li, group };
const short = (p, n = 26) => (!p ? '' : p.length > n ? '…' + p.slice(-(n - 1)) : p);

let host = { pop: false, panel: false, at: null };
const PANEL = { pop: true, panel: true, at: null };
function show(...kids) {
  if (host.panel) paintPanel(kids, liveNow);
  else if (host.pop) openMenu(host.at, h('div.mbody.slide', {}, kids));
  else openSheet({ kind: 'tab' }, h('div.mbody.slide', {}, kids));
}

function leave() {
  if (host.panel) panelPaint('root');
  else closeSheet();
}
function sub(t, name, ...kids) {
  const tog = ACCT_VIEWS.has(curKey) ? emailToggle(null, () => go(curKey, t), 'sm.em-right') : null;
  show(h('div.subhead', {}, h('button.ib.sm', { 'aria-label': 'Back', title: 'Back', onclick: () => go('root', t), html: icon('back') }), h('span', {}, name), tog), ...kids);
}

const SECTIONS = {
  root: (t) => menu(t.id),
  rename: (t) => renameSheet(t),
  color: (t) => colorSheet(t),
  avatar: (t) => avatarSheet(t),
  group: (t) => groupSheet(t),
  move: (t) => moveSheet(t, 'move'),
  dup: (t) => moveSheet(t, 'dup'),
  copy: (t) => moveSheet(t, 'copy'),
  model: (t) => modelSheet(t),
  usage: (t) => usageSheet(t),
  loops: (t) => jobsSheet(t),
  browser: (t) => browserSheet(t),
  git: (t) => {
    const panel = host.panel;

    const inPanel = (fn) => () => { const prev = host; host = PANEL; try { fn(); } finally { host = prev; } };
    const place = panel ? { mount: (body) => inPanel(() => sub(t, 'Git', body))(), back: inPanel(() => panelPaint('root')) } : null;
    return import('./git.js').then((m) => m.gitSheet(t, place));
  },
};

const LIVE = new Set(['root', 'usage', 'model', 'loops', 'color', 'avatar', 'group', 'move', 'dup', 'copy']);
let view = 'root';
const ACCT_VIEWS = new Set(['move', 'dup', 'copy', 'usage']);
let curKey = 'root';
let moveProvider = null;
function go(key, t, provider = null) {
  if (key !== curKey || provider !== null) moveProvider = provider;
  curKey = key;
  if (host.panel) view = key;
  (SECTIONS[key] || SECTIONS.root)(t);
}

export function tabActions(id, at = null) {
  const desk = isDesk();
  if (desk && !at) { const r = $('#title').getBoundingClientRect(); at = { x: r.left, y: r.bottom + 4 }; }
  host = { pop: desk, panel: false, at };
  menu(id);
}

export function tabSection(id, key, r) {
  if (isDesk()) { setPanel(true); panelPaint(key); return; }
  const t = tabById(id);
  if (!t) return;
  host = { pop: true, panel: false, at: r ? { x: r.left, y: r.top - 6, up: true } : null };
  go(key, t);
}

let panelOn = false, panelTab = '', panelSig = '';
export const panelIsOn = () => panelOn;
export function setPanel(on, save = true) {
  on = !!on;
  if (save) store.set('tabpanel', on);
  const was = panelOn;
  panelOn = on;
  const el = $('#tabpanel');
  el.hidden = !on;
  $('#b-tabmenu')?.setAttribute('aria-pressed', String(on));
  if (on && !was) { view = 'root'; panelPaint('root'); }
  if (!on) { $('#tp-body').replaceChildren(); panelTab = ''; }
  if (on !== was) emit('layout');
}
function paintPanel(kids, live) {
  const b = $('#tp-body');
  const top = b.scrollTop;
  b.replaceChildren(h('div.mbody' + (live ? '' : '.slide'), {}, kids));
  b.scrollTop = live ? top : 0;
}

function sigOf(t) {
  if (!t) return '';
  const a = acctOf(t.account);
  return JSON.stringify([view, t, a, (S.loops || []).filter((l) => l.tab === t.id), (S.jobs?.jobs || []).filter((j) => j.tab === t.name), view === 'move' || view === 'dup' || view === 'copy' || view === 'usage' ? S.accounts : 0]);
}
function panelPaint(key = view, live = false) {
  if (!panelOn) return;
  const t = tabById(panes.focused()?.id);
  const prev = host;
  host = PANEL;
  try {
    panelTab = t?.id || '';
    if (!t) { view = 'root'; paintPanel([h('div.mnote', {}, 'No tab is shown.')], live); panelSig = ''; return; }
    view = SECTIONS[key] ? key : 'root';
    panelSig = sigOf(t);
    liveNow = live;
    SECTIONS[view](t);
  } finally { host = prev; liveNow = false; }
}
let liveNow = false;
{
  const el = $('#tabpanel');

  for (const ev of ['pointerdown', 'focusin', 'keydown']) el.addEventListener(ev, () => { host = PANEL; }, true);
  let down = false;
  el.addEventListener('pointerdown', () => { down = true; }, true);
  addEventListener('pointerup', () => { down = false; }, true);
  const typing = () => { const a = document.activeElement; return el.contains(a) && /^(INPUT|TEXTAREA|SELECT)$/.test(a.tagName); };
  on('state', () => {
    if (!panelOn || down || typing() || !isDesk()) return;
    const t = tabById(panes.focused()?.id);
    if ((t?.id || '') !== panelTab) { panelPaint(view === 'rename' ? 'root' : view); return; }
    if (!LIVE.has(view) || sigOf(t) === panelSig) return;
    panelPaint(view, true);
  });
  on('focus', () => {
    if (!panelOn) return;
    const id = panes.focused()?.id || '';
    if (id !== panelTab) panelPaint(view === 'rename' ? 'root' : view);
  });
}

const acctUsable = (a) => a.available !== false && (a.logged_in !== false || a.login_state === 'cli');

function menu(id) {
  const t = tabById(id);
  if (!t) return;
  const hs = harnessOf(t.account);
  const others = S.accounts.filter((a) => a.account !== t.account && acctUsable(a));
  const sameOthers = others.filter((a) => (a.harness || 'claude') === hs);
  const noTarget = others.length ? '' : 'no other available account';
  const noCopyTarget = sameOthers.length ? '' : `no other ${hs} account`;
  const working = t.state === 'working' || t.busy;
  const act = (fn) => async () => { leave(); await fn(); };
  const copy = (text, said) => act(async () => { try { await navigator.clipboard.writeText(text); toast(said, 'ok'); } catch { toast(text, 'info'); } });
  const rename = () => go('rename', t);
  const pin = act(() => run(t.pinned ? 'unpin_tab' : 'pin_tab', { tab: id }, t.pinned ? 'Unpinned' : 'Pinned'));
  const stop = act(() => run('press_key', { tab: id, key: 'escape' }, 'Interrupted'));
  const move = () => go('move', t);
  const head = h('div.mhead', {}, h('div.mt', {}, h('span.dot.' + (t.state || '')), h('span', {}, t.name),
    host.panel ? h('button.ib.sm.tp-x', { 'aria-label': 'Close the panel', title: 'Close the panel (the Tab button opens it again)', onclick: () => setPanel(false), html: icon('x') }) : null),
    h('div.mm', {}, [t.account_label, short(t.folder, 30), t.model, t.state].filter(Boolean).join(' · ')));
  const quick = host.pop ? null : h('div.quick', {},
    h('button', { type: 'button', onclick: rename, html: icon('edit') }, 'Rename'),
    h('button', { type: 'button', onclick: pin, html: icon('pin') }, t.pinned ? 'Unpin' : 'Pin'),
    h('button', { type: 'button', onclick: stop, disabled: !working, title: working ? 'Send Esc: stop its current work' : 'not working', html: icon('stop') }, 'Interrupt'),
    h('button', { type: 'button', onclick: move, disabled: !!noTarget, title: noTarget, html: icon('move') }, 'Move'));
  const keys = h('div.keys', {}, h('span.gk', {}, 'Send keys'),
    h('button', { type: 'button', onclick: stop, title: 'Esc: stop its current work' }, 'Esc'),
    h('button', { type: 'button', onclick: act(() => run('press_key', { tab: id, key: 'ctrl_c' }, 'Sent Ctrl-C')), title: 'Ctrl-C' }, 'Ctrl-C'));
  show(head, quick,
    ...group(host.pop ? '' : null, host.pop ? [li('edit', 'Rename', { fn: rename }), li('pin', t.pinned ? 'Unpin' : 'Pin', { fn: pin, tip: 'Pinned: first in the list, asks before closing' })] : []),
    ...group('Conversation', [
      host.pop ? li('move', 'Move to', { fn: move, off: noTarget, chev: true, tip: 'Continue the conversation on another account or CLI provider' }) : null,
      li('dup', 'Duplicate to', { fn: () => go('dup', t), off: noTarget, chev: true, tip: 'Open it on another account or CLI provider too; this tab stays' }),
      li('copyto', 'Copy session to', { fn: () => go('copy', t), off: noCopyTarget || (t.session_id ? '' : 'no conversation yet'), chev: true, tip: 'Copy the native conversation file to another account of the same provider, no tab opened' }),
      li('model', 'Switch model', { fn: () => go('model', t), hint: [t.model, t.effort].filter(Boolean).join(' · '), chev: true }),
      li('usage', 'Usage', { fn: () => go('usage', t), hint: usageHint(t), chev: true, tip: 'This account\'s usage, and where to move the tab' }),
      t.session_id ? li('folderopen', 'Find project folder', { fn: () => { leave(); relinkSheet(id); }, hint: t.conversation_lost ? 'not found' : '', tip: 'The project moved or was renamed? Point this tab at its folder so the conversation resumes' }) : null,
      li('reopen', 'Reopen', { fn: act(() => run('reopen_tab', { id }, 'Reopening')), tip: 'Start the tab again, resuming its conversation' }),
      li('reload', 'Reload tab', { fn: act(() => (t.state === 'working' ? confirmSheet('reload_tab', { question: 'This tab is working. Reloading stops what it is doing and resumes the conversation. Reload it?', args: { id } }) : run('reload_tab', { id }, 'Reloading'))), tip: 'Stop the program and start it again here, resuming the conversation' }),
    ]),
    ...group('Tab', [
      li('image', 'Avatar', { fn: () => go('avatar', t), hint: t.avatar && !t.avatar.startsWith('gen:') ? 'picture' : 'generated', chev: true, tip: 'The round picture in the tab list: the project logo, an image of yours, or a generated pixel one' }),
      li('color', 'Accent color', { fn: () => go('color', t), hint: t.color && t.color !== 'default' ? t.color : '', chev: true }),
      li('group', 'Group', { fn: () => go('group', t), hint: t.group || '', chev: true }),
      li('loops', 'Loops and jobs', { fn: () => go('loops', t), hint: t.loops ? t.loops + ' loops' : '', chev: true }),
      li('branch', 'Git', { fn: () => go('git', t), hint: t.git_warn ? '⚠ ' + t.git_warn : '', chev: true, tip: 'Status, commit, push and pull, branches, the GitHub repo; nothing changes without your yes' }),
      ebvAvailable() ? li('globe', 'Embedded browser', { fn: act(() => toggleEbv(id)), on: ebvShown(id), hint: ebvShown(id) ? 'shown' : 'hidden', tip: 'A browser beside the terminal for local sites and dev servers. It has no logins; accounts like Gmail go through Browser below' }) : null,
      ebvAvailable() && ebvOpen(id) ? li('stop', 'Stop the embedded browser', { fn: act(() => stopEbv(id)), tip: 'Close it and forget its pages' }) : null,
      li('route', 'Route', { fn: act(() => import('./route.js').then((m) => m.routeMenu(id))), hint: t.route ? 'via ' + t.route.name : 'Direct', tip: 'Send this tab\'s agent through a proxy or a Tailscale exit node' }),
      li('globe', 'Browser', { fn: () => go('browser', t), hint: t.browser ? describeBrowser(t.browser) : '', chev: true, tip: 'BrowserSkill status for agents' }),
      li('mic', 'Talk with this tab', { fn: act(() => openTabChat(id)), tip: 'A conversation about this one tab: the assistant sees what it is doing, answers for it and acts on it, even while it works' }),
    ]),
    ...group('Open on the Mac', [
      li('squareterminal', 'Open in GodTerm desktop', { fn: act(() => run('open_desktop', { tab: id }, 'Opened in GodTerm on the Mac')), tip: 'Bring the GodTerm app on the Mac to the front, showing this tab' }),
      S.claude_desktop && hs === 'claude' ? li('appwindow', 'Open in Claude Desktop', { fn: act(() => run('open_in_claude_desktop', { tab: id }, 'Opened in Claude Desktop')), tip: t.session_id ? 'Resume this conversation in the Code tab of the Claude app on the Mac' : 'No conversation yet: only brings the Claude app to the front' }) : null,
    ]),
    ...group('Copy', [
      li('copy', 'Folder path', { fn: copy(t.folder || '', 'Copied ' + (t.folder || '')), hint: short(t.folder, 22) }),
      t.session_id ? li('copy', 'Session id', { fn: copy(t.session_id, 'Copied the session id'), hint: t.session_id.slice(0, 8) }) : null,
      li('folderopen', 'Open folder', { fn: act(() => run('open_path', { paths: [t.folder], tab: id }, 'Opened')), tip: 'Show the folder on the Mac' }),
    ]),
    keys,
    ...group('', [
      li('archive', 'Archive', { fn: () => archive(t), bad: true, tip: 'Stop its session and keep it under Archived' }),
      li('x', 'Close tab', { fn: act(() => run('close_tabs', { tab: id }, 'Closed')), bad: true, tip: 'Asks first when busy or pinned' }),
    ]));
}

const LOOSE = /working|approval|unsent|on the way|busy|background|queued|force/;
const BUSYSTATE = new Set(['working', 'background', 'busy', 'approval', 'waiting', 'blocked', 'confirm']);
const busyNow = (t) => !!t && (BUSYSTATE.has(t.state) || BUSYSTATE.has(t.label) || !!t.busy);

function archiveAnyway(t, why) {
  openSheet({ kind: 'confirm' }, h('div.sh-title', {}, h('span', {}, 'Archive ' + t.name + '?')),
    h('div.appr-q', {}, (why ? 'It ' + why.replace(/^it /, '') + '. ' : 'It is working. ') + 'Archiving stops what it is doing.'),
    h('div.appr-btns', {}, h('button.btn.bad', { onclick: async () => { closeSheet(); await run('archive_tabs', { tab: t.id, force: true }, 'Archived'); } }, 'Archive anyway'),
      h('button.btn', { onclick: closeSheet }, 'Cancel')));
}

const isEmptyTab = (t) => !!t && !t.running && !t.session_id && !busyNow(t);
const NOTHING_TO_ARCHIVE = /nothing to resume|cannot see this cli's session id/i;

async function archive(t) {
  leave();
  if (isEmptyTab(t)) {
    await run('close_tabs', { tab: t.id }, 'Removed empty tab');
    return;
  }
  const r = await tool('archive_tabs', { tab: t.id });
  const err = r.error || r.result?.error || '';
  if (r.ok !== false && !err) { toast(say(r, 'Archived'), 'ok'); return; }
  if (!t.running && NOTHING_TO_ARCHIVE.test(err)) {
    await run('close_tabs', { tab: t.id }, 'Removed empty tab');
    return;
  }
  if (!/force/.test(err)) { toast(err || 'It did not work', 'error'); return; }
  archiveAnyway(t);
}

const ARCH_SECS = 5;
const countdowns = new Map();

function endCountdown(c) {
  countdowns.delete(c.id);
  clearInterval(c.iv);
  c.el.classList.add('gone');
  setTimeout(() => c.el.remove(), 160);
}

function dropCountdown(id, why) {
  const c = countdowns.get(id);
  if (!c) return;
  endCountdown(c);
  if (why) toast(why, 'warn');
}

async function fireArchive(c) {
  const t = tabById(c.id);
  if (!t) return dropCountdown(c.id, c.name + ' is gone: nothing archived');
  if (busyNow(t)) return dropCountdown(c.id, c.name + ' became busy: not archived');
  endCountdown(c);
  const r = await tool('archive_tabs', { tab: c.id });
  const err = r.error || r.result?.error || '';
  if (r.ok === false || err) {
    if (/force/.test(err)) { toast(c.name + ' became busy: not archived', 'warn'); return; }
    toast(err || 'It did not work', 'error');
    return;
  }
  const aid = r.result?.tabs?.[0]?.id;
  toast('Archived ' + c.name, 'ok sticky', aid ? { label: 'Restore', fn: () => run('restore_archived', { id: aid }, 'Restored ' + c.name) } : null, 8000);
}

export async function archiveSoon(id) {
  const t = tabById(id);
  if (!t || countdowns.has(id)) return;
  if (isEmptyTab(t)) {
    await run('close_tabs', { tab: id }, 'Removed empty tab');
    return;
  }
  const name = t.name;
  if (busyNow(t)) return archiveAnyway(t, t.state === 'approval' || t.state === 'waiting' ? 'is waiting for you' : 'is working');
  const pre = await tool('archive_tabs', { tab: id, dry_run: true });
  const err = pre.error || pre.result?.error || '';
  if (pre.ok === false || err) {
    if (!t.running && NOTHING_TO_ARCHIVE.test(err)) {
      await run('close_tabs', { tab: id }, 'Removed empty tab');
      return;
    }
    if (/force/.test(err)) return archiveAnyway(t);
    toast(err || 'It did not work', 'error');
    return;
  }
  const skip = pre.result?.skipped?.[0];
  if (skip) {
    if (!t.running && NOTHING_TO_ARCHIVE.test(skip.reason || '')) {
      await run('close_tabs', { tab: id }, 'Removed empty tab');
      return;
    }
    if (LOOSE.test(skip.reason || '')) return archiveAnyway(t, skip.reason);
    toast(name + ' cannot be archived: ' + (skip.reason || 'not now'), 'warn');
    return;
  }
  const cur = tabById(id);
  if (!cur || countdowns.has(id)) return;
  if (busyNow(cur)) return archiveAnyway(cur, 'is working');
  const c = { id, name, until: Date.now() + ARCH_SECS * 1000, last: Date.now() };
  const label = () => `Archiving ${name} in ${Math.max(1, Math.ceil((c.until - Date.now()) / 1000))} s`;
  c.el = toast(label(), 'info arch sticky', [{ label: 'Cancel', fn: () => dropCountdown(id) }], 0, { keep: true, onGone: () => dropCountdown(id), secs: ARCH_SECS });
  c.txt = c.el.firstChild;
  countdowns.set(id, c);
  c.iv = setInterval(() => {
    const now = Date.now();
    if (now - c.last > 1500) return dropCountdown(id, 'Archiving ' + name + ' was cancelled');
    c.last = now;
    const live = tabById(id);
    if (!live) return dropCountdown(id, name + ' is gone: nothing archived');
    if (busyNow(live)) return dropCountdown(id, name + ' became busy: not archived');
    if (now >= c.until) return fireArchive(c);
    c.txt.textContent = label();
  }, 250);
}

addEventListener('pagehide', () => { for (const id of [...countdowns.keys()]) dropCountdown(id); });

function describeBrowser(b) {
  if (typeof b === 'string') return b;
  return [b.label, b.profile, b.state].filter(Boolean).join(' · ') || 'bound';
}

function renameSheet(t) {
  const inp = h('input', { type: 'text', value: t.name, enterkeyhint: 'done' });
  const go = async () => { leave(); await run('rename_tab', { tab: t.id, name: inp.value.trim() }, 'Renamed'); };
  inp.addEventListener('keydown', (e) => e.key === 'Enter' && go());
  sub(t, 'Rename', inp, h('div.acts', {}, h('button.btn.pri', { onclick: go }, 'Rename')));
  if (!liveNow) setTimeout(() => inp.select(), 50);
}

function moveNowSheet(t, to, why) {
  const acct = S.accounts.find((a) => a.account === to);
  openSheet({ kind: 'confirm' }, h('div.sh-title', {}, h('span', {}, t.name + ' is busy')),
    h('div.appr-q', {}, `Busy: ${why}. It moves to ${acct ? acct.label : 'the other account'} when they finish.`),
    h('div.appr-btns', {}, h('button.btn.bad', { onclick: async () => { closeSheet(); await run('move_now', { tab: t.id, to }, 'Moved'); } }, 'Move now (stops the agents)'),
      h('button.btn', { onclick: closeSheet }, 'Wait for them')));
}

const PROVIDER_ORDER = ['claude', 'antigravity', 'grok', 'codex', 'cursor', 'opencode'];
const providerLabel = (k) => HARNESS[k] || (k ? k[0].toUpperCase() + k.slice(1) : 'Claude');

function subWithBack(t, name, onBack, ...kids) {
  const tog = ACCT_VIEWS.has(curKey) ? emailToggle(null, () => (SECTIONS[curKey] || SECTIONS.root)(t), 'sm.em-right') : null;
  show(h('div.subhead', {}, h('button.ib.sm', { 'aria-label': 'Back', title: 'Back', onclick: onBack, html: icon('back') }), h('span', {}, name), tog), ...kids);
}

function moveSheet(t, kind) {
  const h0 = harnessOf(t.account);
  const verbs = { move: ['Move to', 'Moved'], dup: ['Duplicate to', 'Duplicated'], copy: ['Copy session to', 'Copied'] };
  const goTo = (to) => async () => {
    moveProvider = null;
    leave();
    if (kind === 'copy') await run('copy_session', { session: t.session_id, account: to }, verbs[kind][1]);
    else {
      const r = await run('move_tab', { tab: t.id, to, copy: kind === 'dup' || undefined }, verbs[kind][1]);

      const w = r?.result?.waiting_for?.[0];
      if (w && kind === 'move') moveNowSheet(t, to, w.why);
    }
  };
  const renderAccountRow = (a) => {
    const left = a.effective_left_pct ?? a.five_hour_left_pct;
    const usable = acctUsable(a);
    const hint = left != null ? left + '% left' : a.login_state === 'cli' ? 'CLI' : '';
    return li('move', a.label, { fn: goTo(a.account), sub: emailOf(a), hint, off: usable ? '' : 'not available' });
  };

  if (kind === 'copy') {
    const rows = S.accounts.filter((a) => a.account !== t.account && (a.harness || 'claude') === h0).map(renderAccountRow);
    if (!rows.length) { if (host.panel) sub(t, verbs[kind][0], h('div.mnote', {}, 'No other ' + providerLabel(h0) + ' account to use.')); else toast('No other ' + providerLabel(h0) + ' account to use', 'warn'); return; }
    sub(t, verbs[kind][0], h('div.mnote', {}, `Copies the native ${providerLabel(h0)} session file without opening a tab.`), ...group('', rows));
    return;
  }

  const allOther = S.accounts.filter((a) => a.account !== t.account);
  if (!allOther.length) {
    if (host.panel) sub(t, verbs[kind][0], h('div.mnote', {}, 'No other account to use.'));
    else toast('No other account to use', 'warn');
    return;
  }

  const byProv = new Map();
  for (const a of allOther) {
    const k = a.harness || 'claude';
    if (!byProv.has(k)) byProv.set(k, []);
    byProv.get(k).push(a);
  }
  const providers = [...byProv.keys()].sort((a, b) => {
    if (a === h0 && b !== h0) return -1;
    if (b === h0 && a !== h0) return 1;
    const ia = PROVIDER_ORDER.indexOf(a), ib = PROVIDER_ORDER.indexOf(b);
    return (ia < 0 ? 99 : ia) - (ib < 0 ? 99 : ib) || a.localeCompare(b);
  });

  if (moveProvider && !byProv.has(moveProvider)) moveProvider = null;

  // Level 1: Parent CLI Provider picker (when multiple providers are configured)
  if (providers.length > 1 && !moveProvider) {
    const rows = providers.map((p) => {
      const list = byProv.get(p);
      const usable = list.filter(acctUsable);
      const bestLeft = usable.reduce((m, a) => {
        const l = a.effective_left_pct ?? a.five_hour_left_pct;
        return l != null && (m == null || l > m) ? l : m;
      }, null);
      const same = p === h0;
      const countText = `${list.length} ${list.length === 1 ? 'account' : 'accounts'}`;
      const modeText = same ? 'native resume' : 'context handoff';
      const row = li('move', providerLabel(p), {
        fn: () => { moveProvider = p; moveSheet(t, kind); },
        sub: `${countText} · ${modeText}`,
        hint: bestLeft != null ? bestLeft + '% left' : '',
        chev: true,
        off: usable.length ? '' : 'not available',
      });
      const ic = row.firstChild;
      if (ic) ic.innerHTML = hbadge(p);
      return row;
    });
    sub(t, verbs[kind][0],
      h('div.mnote', {}, 'Choose a CLI provider, then an account. Moving across providers hands off your conversation context automatically.'),
      ...group('CLI providers', rows));
    return;
  }

  // Level 2: Accounts under the chosen provider (or the only provider)
  const chosen = moveProvider || providers[0];
  const list = byProv.get(chosen) || [];
  const same = chosen === h0;
  const note = same
    ? `Continues this conversation directly on another ${providerLabel(chosen)} account.`
    : `Starts a ${providerLabel(chosen)} tab in this folder and hands off your conversation context automatically.`;
  const heading = providers.length > 1 ? `${verbs[kind][0]} · ${providerLabel(chosen)}` : verbs[kind][0];
  const onBack = () => {
    if (providers.length > 1) { moveProvider = null; moveSheet(t, kind); }
    else go('root', t);
  };
  subWithBack(t, heading, onBack, h('div.mnote', {}, note), ...group(providerLabel(chosen) + ' accounts', list.map(renderAccountRow)));
}

function avatarSheet(t) {
  const set = (args, done) => async () => { leave(); await run('set_tab_avatar', { tab: t.id, ...args }, done); };
  const custom = !!t.avatar && !t.avatar.startsWith('gen:');
  const on = avatarsOn();
  sub(t, 'Avatar',
    h('div.avprev', {}, h('span', { html: avatarHtml(t, 'lg') }), h('div.mnote', {}, 'Drop an image on any avatar to use it, or pick below.')),
    ...group('', [
      li('image', 'Upload image', { fn: () => { leave(); pickImage(t.id); }, tip: 'A square crop of the middle of the picture' }),
      li('folderopen', 'Use the project\'s logo', { fn: set({ from_project: true }, 'Avatar set'), tip: 'Finds a logo, icon or favicon in the tab\'s folder' }),
      li('reload', 'Regenerate pixel avatar', { fn: set({ regenerate: true }, 'New avatar'), tip: 'Another generated picture' }),
      t.avatar ? li('x', custom ? 'Remove picture' : 'Back to the default', { fn: set({ clear: true }, 'Avatar reset'), bad: custom }) : null,
    ]),
    ...group('This device', [
      li('check', on ? 'Showing avatars' : 'Avatars are hidden', { fn: () => { setAvatarsOn(!on); go('avatar', t); }, on, hint: on ? 'tap to hide' : 'tap to show', tip: S.tab_avatars === false ? 'Also off in GodTerm\'s settings (Web app)' : '' }),
    ]));
}

const COLORS = [...SWATCHES, 'default'];
function colorSheet(t) {
  sub(t, 'Accent color', ...group('', COLORS.map((c) => {
    const row = li('color', c === 'default' ? 'None' : c[0].toUpperCase() + c.slice(1), { fn: async () => { leave(); await run('set_tab_color', { tab: t.id, color: c }, 'Color set'); }, hint: (t.color || 'default') === c ? 'now' : '' });
    row.firstChild.style.color = c === 'default' ? 'var(--line)' : `var(--sw-${c})`;
    return row;
  })));
}

function groupSheet(t) {
  const groups = [...new Set(S.tabs.filter((x) => x.account === t.account && x.group).map((x) => x.group))];
  const inp = h('input', { type: 'text', placeholder: 'New group name', value: '' });
  const add = async () => { if (!inp.value.trim()) return; leave(); await run('group_tabs', { tab: t.id, group: inp.value.trim() }, 'Grouped'); };
  inp.addEventListener('keydown', (e) => e.key === 'Enter' && add());
  sub(t, 'Group', ...group('', [
    ...groups.map((g) => li('group', g, { fn: async () => { leave(); await run('group_tabs', { tab: t.id, group: g }, 'Grouped'); }, hint: g === t.group ? 'now' : '' })),
    t.group ? li('x', 'Dissolve ' + t.group, { fn: async () => { leave(); await run('ungroup', { group: t.group, account: t.account }, 'Ungrouped'); } }) : null,
  ]), h('div.inrow', {}, inp, h('button.btn.sm.pri', { onclick: add }, 'Add')));
}

function modelSheet(t) {
  const hs = harnessOf(t.account);
  const acct = S.accounts.find((a) => a.account === t.account);

  const models = Array.isArray(acct?.models) ? acct.models
    : (hs === 'grok' ? ['grok-4.7-build-fast', 'grok-4.7', 'grok-4.6'] : hs === 'claude' ? ['haiku', 'sonnet', 'opus', 'fable'] : []).map((m) => ({ arg: m, label: m }));
  if (!models.length) {
    sub(t, 'Switch model', h('div.mnote', {}, `${t.account_label || hs} runs ${hs}: its model is chosen inside the CLI (its own /model), not by GodTerm.`));
    return;
  }
  const inp = h('input', { type: 'text', placeholder: 'Or type a model name' });
  const set = async (m) => { leave(); await run('set_tab_model', { tab: t.id, model: m }, 'Model set'); };
  inp.addEventListener('keydown', (e) => e.key === 'Enter' && inp.value.trim() && set(inp.value.trim()));
  const now = (m) => !!t.model && [m.label, m.arg].some((x) => x && t.model.toLowerCase().includes(String(x).toLowerCase()));
  sub(t, 'Switch model', ...group('', models.map((m) => li('model', m.label, { fn: () => set(m.arg), hint: now(m) ? 'now' : m.desc || '' }))),
    h('div.inrow', {}, inp, h('button.btn.sm.pri', { onclick: () => inp.value.trim() && set(inp.value.trim()) }, 'Set')),
    t.model_queued ? h('div.mnote', {}, 'Switching to ' + t.model_queued + ' when it is ready.') : null,
    effortRow(t, hs));
}

const EFFORTS = ['low', 'medium', 'high', 'xhigh', 'max'];
function effortRow(t, hs) {
  if (hs !== 'claude') return t.effort ? h('div.mnote', {}, 'Effort ' + t.effort + ' (set inside the CLI)') : null;
  const set = async (e) => { leave(); await run('send_prompt', { tab: t.id, text: '/effort ' + e }, 'Effort ' + e); };
  return h('div.mbody', {}, h('div.gl', {}, 'Effort' + (t.effort ? ' · ' + t.effort + ' now' : '')),
    h('div.effs', {}, EFFORTS.map((e) => h('button.chip' + (t.effort === e ? '.on' : ''), { type: 'button', onclick: () => set(e), title: '/effort ' + e }, e))));
}

const usageHint = (t) => {
  const a = acctOf(t.account);
  const left = a?.effective_left_pct ?? a?.five_hour_left_pct;
  return [a?.label, left != null ? left + '% left' : ''].filter(Boolean).join(' · ');
};

function usageSheet(t) {
  const h0 = harnessOf(t.account);
  const others = S.accounts.filter((a) => a.account !== t.account && (a.harness || 'claude') === h0).map((a) => {
    const left = a.effective_left_pct ?? a.five_hour_left_pct;
    const usable = acctUsable(a);
    const hint = !usable ? (a.logged_in === false ? 'logged out' : 'not available') : left != null ? left + '% left' : a.login_state === 'cli' ? 'CLI' : '';
    return li('move', a.label, { fn: () => go('move', t, h0), sub: emailOf(a), hint, off: usable ? '' : 'not available', chev: true });
  });
  const otherProviders = S.accounts.some((a) => a.account !== t.account && (a.harness || 'claude') !== h0 && acctUsable(a));
  sub(t, 'Usage', h('div.list', {}, usageCards((a) => a.account === t.account)),
    ...group('Other ' + providerLabel(h0) + ' accounts', others),
    h('div.list', {},
      otherProviders ? li('move', 'Move to another CLI provider', { fn: () => go('move', t, null), hint: 'Handoff', chev: true }) : null,
      li('users', 'All accounts', { fn: () => { closeSheet(); manageSheet(); }, hint: 'Manage', chev: true })));
}

const card = (title, right, line, dot) => h('div.lrow', {},
  h('div.ct', {}, dot ? h('span.dot.' + dot) : null, h('b', {}, title), right ? h('span.cs', {}, right) : null),
  line ? h('div.cs', {}, line) : null);
const ago = (ms) => {
  const m = Math.round((Date.now() - ms) / 60000);
  return m < 1 ? 'just now' : m < 60 ? m + ' min ago' : Math.round(m / 60) + ' h ago';
};

async function browserSheet(t) {
  const body = h('div', {}, h('div.mnote', {}, 'Checking BrowserSkill...'));

  const live = h('div', {});
  const rest = h('div', {});
  sub(t, 'Browser', body, live, rest);
  const r = await tool('tab_browser', { tab: t.id, op: 'view' });
  if (r.ok === false && /unknown tool|not available|no such tool/i.test(r.error || '')) return browserSheetOld(t, body, live);
  if (r.ok === false) { body.replaceChildren(failRow(r.error || 'BrowserSkill did not answer', () => browserSheet(t), 'The Browser section')); return; }
  let liveOn = false;
  const paint = (v) => {
    const bound = v.bound || [];
    if (bound.length && !liveOn) {
      liveOn = true;
      live.replaceChildren(h('div.gl', {}, 'Live view'), h('div.mnote', {}, 'Looking for the agent\'s browser session...'));
      import('./bview.js').then((m) => live.replaceChildren(h('div.gl', {}, 'Live view'), m.liveSlot(t))).catch(() => live.replaceChildren(h('div.mnote', {}, 'The live view did not load.')));
    } else if (!bound.length && liveOn) { liveOn = false; live.replaceChildren(); }
    const [top, more] = browserBody(t, v, paint);
    body.replaceChildren(...top);
    rest.replaceChildren(...more);
  };
  paint(r.result || r);

  const again = async () => {
    if (!body.isConnected) return;
    if (!body.parentNode?.contains(document.activeElement) || document.activeElement?.tagName !== 'SELECT') {
      const n = await tool('tab_browser', { tab: t.id, op: 'view' });
      if (!body.isConnected) return;
      if (n.ok !== false) paint(n.result || n);
    }
    setTimeout(again, 4000);
  };
  setTimeout(again, 2500);
}

const EXT = { ready: 'ready', needs_enable: 'approval', needs_install: 'approval', none: 'approval' };
const EXT_WORD = { ready: 'ready', needs_enable: 'extension off', needs_install: 'extension missing' };
const HOW = { linked: 'you said so', label: 'by its name', 'only browser': 'the only one connected' };

function browserBody(t, v, paint) {
  const act = (op, profile, done) => async () => {
    const r = await tool('tab_browser', { tab: t.id, op, profile });
    if (r.ok === false) { toast(r.error || 'It did not work', 'error'); return; }
    toast(r.result?.say || done, 'ok');
    if (r.result?.view) paint(r.result.view);
  };
  const link = (label, profile) => async () => {
    const r = await tool('link_browser', { tab: t.id, label, profile });
    if (r.ok === false) { toast(r.error || 'It did not work', 'error'); return; }
    toast(r.result?.say || 'Linked', 'ok');
    if (r.result?.view) paint(r.result.view);
  };
  const btn = (label, fn, cls = '') => h('button.btn.sm' + cls, { onclick: fn }, label);
  const bound = v.bound || [];
  const profiles = v.chrome_profiles || [];
  const browsers = v.browsers || [];
  const pname = (dir) => profiles.find((p) => p.profile_dir === dir)?.name || dir;
  const labelOf = (id) => browsers.find((b) => b.instance_id === id)?.label || id;
  const many = bound.length > 1;

  const mine = bound.length ? bound.map((b, i) => {
    const conn = (b.browsers || []).map(labelOf);
    const line = [emailOf(b), EXT_WORD[b.state] || b.state,
      conn.length ? 'connected as ' + conn.join(', ') : b.state === 'ready' ? 'not matched to a connected browser' : ''].filter(Boolean).join(' · ');
    return h('div.lrow', {},
      h('div.ct', {}, h('span.dot.' + (b.state === 'ready' && conn.length ? 'ready' : 'approval')), h('b', {}, b.name || b.profile_dir), h('span.cs', {}, many ? (i === 0 ? 'primary' : 'also') : '')),
      h('div.cs', {}, line),
      h('div.acts', {},
        btn('Open Chrome', act('open', b.profile_dir, 'Opened')),
        i > 0 ? btn('Make primary', act('primary', b.profile_dir, 'Primary')) : null,
        many ? btn('Remove', act('remove', b.profile_dir, 'Removed')) : null,
        i === 0 ? btn(many ? 'Clear all' : 'Clear', act('clear', null, 'Cleared'), '.bad') : null));
  }) : [card('No browser set', '', 'Choose a Chrome profile below. Agents in this tab use only the browsers you choose here.', 'approval')];
  const note = bound.length ? h('div.mnote', {}, many
    ? 'Agents in this tab use only these browsers: the primary one unless the task is about another, and they ask you when unclear.'
    : 'Agents in this tab use only this browser.') : null;

  const profRows = profiles.map((p) => {
    const st = p.state === 'on' ? 'ready' : 'approval';
    const tag = p.primary ? (many ? 'this tab · primary' : 'this tab') : p.bound ? 'this tab' : '';
    return h('div.lrow', {},
      h('div.ct', {}, h('span.dot.' + st), h('b', {}, p.name || p.profile_dir), tag ? h('span.cs', {}, tag) : null),
      h('div.cs', {}, [emailOf(p), 'extension ' + (p.extension || 'not found')].filter(Boolean).join(' · ')),
      p.bound ? null : h('div.acts', {},
        btn('Use for this tab', act('set', p.profile_dir, 'Chosen')),
        bound.length ? btn('Also use', act('add', p.profile_dir, 'Added')) : null));
  });

  const pick = (b) => {
    const s = h('select.inl', { 'aria-label': 'Which Chrome profile is this browser', onchange: () => s.value && link(b.label, s.value)() },
      h('option', { value: '' }, b.profile_dir ? 'This is another…' : 'This is…'),
      ...profiles.filter((p) => p.profile_dir !== b.profile_dir).map((p) => h('option', { value: p.profile_dir }, 'This is ' + (p.name || p.profile_dir))));
    return s;
  };
  const browserRow = (b) => {
    const known = !!b.profile_dir;
    const dot = b.unresponsive ? 'error' : !known ? 'approval' : b.version_skew ? 'approval' : 'ready';
    const right = known ? pname(b.profile_dir) + (b.this_tab ? ' · this tab' : '') : 'unmatched';
    const why = known ? 'Chrome profile ' + pname(b.profile_dir) + ' (' + (HOW[b.match] || b.match) + ')'
      : b.match === 'ambiguous' ? 'Its name fits more than one profile: say which it is.' : 'bsk cannot tell which Chrome profile this is: say which it is.';
    return h('div.lrow', {},
      h('div.ct', {}, h('span.dot.' + dot), h('b', {}, b.label || b.browser || b.instance_id), h('span.cs', {}, right)),
      h('div.cs', {}, [why, [b.browser, b.browser_version].filter(Boolean).join(' '), b.sessions != null && b.sessions + ' sessions',
        b.connected_at_ms && 'connected ' + ago(b.connected_at_ms), b.version_skew && 'version mismatch', b.unresponsive && 'not responding'].filter(Boolean).join(' · ')),
      b.label ? h('div.acts', {}, pick(b), b.match === 'linked' ? btn('Unlink', link(b.label, null)) : null)
        : h('div.cs', {}, 'Give it a Browser name in the extension popup to link it.'));
  };
  const unmatched = browsers.filter((b) => !b.profile_dir);
  const matched = browsers.filter((b) => b.profile_dir);

  const d = v.daemon || {};
  const up = d.state === 'running';
  const doc = v.doctor?.problems || [];
  return [[h('div.gl', {}, 'This tab'), h('div.list', {}, mine), note].filter(Boolean), [
    ...group('Chrome profiles', profRows),
    profiles.length ? null : h('div.mnote', {}, 'No Chrome profiles found. Is Chrome installed and used once?'),
    ...group('Not matched to a profile', unmatched.map(browserRow)),
    unmatched.length ? h('div.mnote', {}, 'The extension\'s Browser name is free text, so GodTerm cannot always tell which profile a browser is. Pick This is… to tell it.') : null,
    ...group('Connected browsers', matched.map(browserRow)),
    browsers.length ? null : h('div.mnote', {}, 'No browser is connected. Turn on the local connection in the extension popup.'),
    v.bsk ? group('BrowserSkill', [
      card(v.bsk.installed ? 'bsk ' + (v.bsk.version || '') : 'bsk not installed', up ? 'running' : d.state || '',
        up ? [d.sessions != null && d.sessions + ' sessions', d.uptime_secs != null && 'up ' + Math.round(d.uptime_secs / 60) + ' min'].filter(Boolean).join(' · ') : d.why || '',
        v.bsk.installed && up ? 'ready' : 'error'),
    ]) : h('div.mnote', {}, 'Looking at BrowserSkill now...'),
    ...group('Problems', doc.map((p) => card(p.check, p.status, p.detail, /fail|err/i.test(p.status) ? 'error' : 'approval'))),
    v.checked_secs_ago != null ? h('div.mnote', {}, 'Checked ' + v.checked_secs_ago + ' s ago' + (v.doctor?.summary ? ' · ' + v.doctor.summary : '')) : null,
  ].flat().filter(Boolean)];
}

async function browserSheetOld(t, body, live) {
  const b = t.browser;
  if (b) import('./bview.js').then((m) => live.replaceChildren(h('div.gl', {}, 'Live view'), m.liveSlot(t))).catch(() => {});
  const mine = b ? card(typeof b === 'string' ? b : b.label || b.profile || 'Chrome profile', typeof b === 'string' ? '' : b.state,
    'Agents in this tab use only this browser.', /ready/i.test(b.state || b) ? 'ready' : 'approval')
    : card('No browser set', '', 'Choose a Chrome profile for this tab in the desktop app: Browser on the tab\'s bottom bar, or Ctrl-a i.', 'approval');
  const r = await tool('browser_status', {});
  const v = r.result || r;
  if (r.ok === false || !v.bsk) { body.replaceChildren(failRow(v.say || r.error || 'BrowserSkill did not answer', () => browserSheetOld(t, body, live), 'The Browser section')); return; }
  const d = v.daemon || {};
  const up = d.state === 'running';
  const doc = v.doctor?.problems || [];
  const profiles = v.chrome_profiles || [];
  const bound = typeof b === 'object' ? b.profile : '';
  body.replaceChildren(...[
    h('div.gl', {}, 'This tab'), h('div.list', {}, mine),
    h('div.mnote', {}, 'Choosing browsers here needs a GodTerm restart.'),
    ...group('BrowserSkill', [
      card(v.bsk.installed ? 'bsk ' + (v.bsk.version || '') : 'bsk not installed', up ? 'running' : d.state || '',
        up ? [d.sessions != null && d.sessions + ' sessions', d.uptime_secs != null && 'up ' + Math.round(d.uptime_secs / 60) + ' min'].filter(Boolean).join(' · ') : d.why || '',
        v.bsk.installed && up ? 'ready' : 'error'),
    ]),
    ...group('Connected browsers', (v.browsers || []).map((x) => card(x.label || x.browser || x.instance_id,
      [x.browser, x.browser_version].filter(Boolean).join(' '),
      [x.sessions != null && x.sessions + ' sessions', x.connected_at_ms && 'connected ' + ago(x.connected_at_ms), x.extension_version && 'extension ' + x.extension_version,
        x.version_skew && 'version mismatch', x.unresponsive && 'not responding'].filter(Boolean).join(' · '),
      x.unresponsive ? 'error' : x.version_skew ? 'approval' : 'ready'))),
    (v.browsers || []).length ? null : h('div.mnote', {}, 'No browser is connected. Turn on the local connection in the extension popup.'),
    ...group('Chrome profiles', profiles.map((p) => card(p.name || p.profile_dir, (p.profile_dir === bound || p.name === bound) ? 'this tab' : '',
      [emailOf(p), 'extension ' + (p.extension || 'not found')].filter(Boolean).join(' · '), /on|enabled/i.test(p.extension || '') ? 'ready' : 'approval'))),
    ...group('Problems', doc.map((p) => card(p.check, p.status, p.detail, /fail|err/i.test(p.status) ? 'error' : 'approval'))),
    v.checked_secs_ago != null ? h('div.mnote', {}, 'Checked ' + v.checked_secs_ago + ' s ago' + (v.doctor?.summary ? ' · ' + v.doctor.summary : '')) : null].filter(Boolean));
}

export function jobRows(tabName) {
  const jobs = (S.jobs?.jobs || []).filter((j) => !tabName || j.tab === tabName);
  return jobs.map((j) => {
    const paused = /pause/i.test(j.status || '');
    return h('div.lrow', {}, h('div.ct', {}, h('b', {}, j.name), h('span.cs', { title: j.schedule || '' }, cronWords(j.schedule) || j.schedule || '')),
      h('div.cs', {}, [j.status, j.tab && 'tab ' + j.tab, j.next && 'next ' + j.next, j.last && 'last ' + j.last].filter(Boolean).join(' · ')),
      h('div.acts', {}, h('button.btn.sm', { onclick: () => run('run_job_now', { job: j.id }, 'Started') }, 'Run now'),
        h('button.btn.sm', { onclick: () => run('update_job', { job: j.id, action: paused ? 'resume' : 'pause' }, paused ? 'Resumed' : 'Paused') }, paused ? 'Resume' : 'Pause'),
        h('button.btn.sm', { onclick: () => jobEditSheet(j) }, 'Edit'),
        h('button.btn.sm.bad', { onclick: () => run('delete_job', { job: j.id }, 'Deleted') }, 'Delete')));
  });
}

async function jobEditSheet(j) {
  const r = await tool('list_jobs', {});
  const full = (r.result?.jobs || r.jobs || []).find((x) => x.id === j.id) || {};
  const name = h('input', { type: 'text', value: full.name || j.name, placeholder: 'Name' });
  const text = full.prompt_full ?? full.prompt ?? '';

  const cut = full.prompt_full == null && text.length >= 200;
  const prompt = h('textarea.f', { rows: 6, placeholder: 'Prompt to send', disabled: cut }, text);
  const sched = full.cron || (full.every_min ? full.every_min + ' minutes' : '');
  const every = h('input', { type: 'text', value: sched, placeholder: 'every: 30 minutes, or cron: 0 9 * * 1-5' });
  const back = () => (sheetKind === 'manage' ? manageSheet() : closeSheet());
  const save = async () => {
    const args = { job: j.id, name: name.value.trim() || j.name };
    if (!cut && prompt.value.trim()) args.prompt = prompt.value.trim();
    const e = every.value.trim();
    if (e && e !== sched) { if (/^[\d*\/,-]+(\s+[\d*\/,-]+){4}$/.test(e)) args.cron = e; else if (/^(in |\d{4}-)/.test(e)) args.at = e; else args.every = e; }
    closeSheet();
    await run('update_job', args, 'Job saved');
  };
  openSheet({ kind: 'jobedit', tall: true }, title('Edit job'), h('div.gl', {}, 'Name'), name, h('div.gl', {}, 'Prompt'), prompt,
    cut ? h('div.mnote', {}, 'This GodTerm sends only the start of the prompt: restart it to edit the prompt here.') : null,
    h('div.gl', {}, 'Schedule'), every, h('div.mnote', {}, 'Its tab stays the same. Leave the schedule as it is to keep it.'),
    h('div.acts', {}, h('button.btn', { onclick: back }, 'Cancel'), h('button.btn.pri', { onclick: save }, 'Save')));
}
export function loopRows(tabId) {
  return (S.loops || []).filter((l) => !tabId || l.tab === tabId).map((l) => h('div.lrow', {},
    h('div.ct', {}, h('b', {}, l.cadence || 'loop'), h('span.cs', {}, (tabById(l.tab)?.name || l.tab) + (l.next ? ' · next ' + l.next : ''))),
    h('div.cs', {}, l.prompt || ''),
    h('div.acts', {}, h('button.btn.sm', { onclick: () => run('adopt_loop', { job: l.job }, 'Kept as a GodTerm job') }, 'Keep as job'),
      h('button.btn.sm.bad', { onclick: () => run('stop_loops', { jobs: [l.job] }, 'Stopped') }, 'Stop'))));
}

function jobsSheet(t) {
  const name = h('input', { type: 'text', placeholder: 'Name' });
  const prompt = h('textarea.f', { rows: 3, placeholder: 'Prompt to send' });
  const every = h('input', { type: 'text', placeholder: 'every: 30 minutes, or cron: 0 9 * * 1-5' });
  const create = async () => {
    const e = every.value.trim();
    const args = { name: name.value.trim() || 'job', prompt: prompt.value.trim(), tab: t.id };
    if (/^[\d*\/,-]+(\s+[\d*\/,-]+){4}$/.test(e)) args.cron = e; else if (/^(in |\d{4}-)/.test(e)) args.at = e; else args.every = e || '1 hour';
    if (!args.prompt) return toast('A job needs a prompt', 'warn');
    leave();
    await run('create_job', args, 'Job created');
  };
  const L = (rows, empty) => (rows.length ? h('div.list', {}, rows) : h('div.mnote', { style: 'padding:0 4px' }, empty));
  const lists = [h('div.gl', {}, 'Loops'), L(loopRows(t.id), 'No loops'), h('div.gl', {}, 'GodTerm jobs'), L(jobRows(t.name), 'No jobs'), h('div.gl', {}, 'New job'), name, prompt, every];
  if (host.panel) return sub(t, 'Loops and jobs', ...lists, h('div.acts', {}, h('button.btn.pri', { onclick: create }, 'Create')));
  openSheet({ kind: 'tabjobs', tall: true }, title('Loops and jobs: ' + t.name), ...lists,
    h('div.acts', {}, h('button.btn', { onclick: () => menu(t.id) }, 'Back'), h('button.btn.pri', { onclick: create }, 'Create')));
}

export function newTabSheet() {
  const last = store.get('newtab.acct', null);
  const acct = acctSelect(S.accounts.some((a) => a.account === last) ? last : S.accounts.find((a) => a.available !== false)?.account);
  const dl = h('datalist', { id: 'folders' }, [...new Set(S.tabs.map((t) => t.folder).filter(Boolean))].map((f) => h('option', { value: f })));
  const dir = h('input', { type: 'text', placeholder: '~/project or a recent project name', list: 'folders', autocapitalize: 'off', spellcheck: 'false' });
  const name = h('input', { type: 'text', placeholder: 'Or a task name: makes a new folder' });
  const prompt = h('textarea.f', { rows: 3, placeholder: 'Optional first prompt' });

  const count = new Map();
  for (const t of S.tabs) if (t.folder) count.set(t.folder, (count.get(t.folder) || 0) + 1);
  const lastDir = store.get('newtab.dir', null);
  const recent = [...count.keys()].sort((a, b) => (b === lastDir) - (a === lastDir) || count.get(b) - count.get(a)).slice(0, 8);
  const chips = recent.length ? h('div.chips.dirs', {}, recent.map((f) => h('button.chip', { type: 'button', title: f, onclick: () => {
    dir.value = f;
    for (const c of chips.children) c.classList.toggle('on', c.title === f);
  } }, f.replace(/\/+$/, '').split('/').pop() || f))) : null;
  const go = async () => {
    store.set('newtab.acct', +acct.value);
    if (dir.value.trim()) store.set('newtab.dir', dir.value.trim());
    const args = { account: +acct.value };
    if (dir.value.trim()) args.dir = dir.value.trim();
    if (name.value.trim()) args.name = name.value.trim();
    if (prompt.value.trim()) args.prompt = prompt.value.trim();
    closeSheet();
    toast('Opening a tab...', 'info');
    const r = await run('open_tab', args, 'Tab opened');
    const id = r?.result?.tab || r?.result?.tab_id || r?.result?.tabs?.[0];
    if (id) setTimeout(() => panes.show(idOf(id)), 300);
  };
  const form = h('div.newtab', {}, field('Account', acct), field('Folder', dir), chips, dl, field('Name', name), field('Prompt', prompt),
    h('div.acts', {}, h('button.btn', { onclick: closeSheet }, 'Cancel'), h('button.btn.pri', { onclick: go }, 'Open tab')));
  const existing = h('div.newtab', { hidden: true });
  const modes = h('span.seg.st-seg.nt-seg', { role: 'group', 'aria-label': 'New or existing' });
  const mode = async (m) => {
    form.hidden = m !== 'new';
    existing.hidden = m !== 'old';
    for (const b of modes.children) b.setAttribute('aria-pressed', String(b.dataset.m === m));
    if (m === 'old' && !existing.firstChild) {
      const { lostSessions } = await import('./lost.js');
      existing.append(lostSessions());
    }
  };
  for (const [m, l] of [['new', 'New tab'], ['old', 'Existing sessions']]) modes.append(h('button', { type: 'button', 'data-m': m, 'aria-pressed': String(m === 'new'), onclick: () => mode(m) }, l));
  openSheet({ kind: 'newtab', tall: true }, title('New tab'), modes, form, existing);
}

export function usageCards(only) {
  return S.accounts.filter((a) => !only || only(a)).map((a) => {
    const buckets = a.buckets?.length ? a.buckets : [
      a.five_hour_left_pct != null && { bucket: '5 hour', left_pct: a.five_hour_left_pct },
      a.week_left_pct != null && { bucket: 'week', left_pct: a.week_left_pct }].filter(Boolean);
    return h('div.lrow', {}, h('div.ct', {}, h('b', {}, a.label), h('span.cs', {}, [emailOf(a), a.harness, `${a.tabs ?? 0} ${(a.tabs ?? 0) === 1 ? 'tab' : 'tabs'}`, a.assistant_runs_here && 'assistant', a.logged_in === false && 'logged out'].filter(Boolean).join(' · '))),
      buckets.map((b) => h('div.bar', {}, h('span.bn', {}, b.bucket), h('span.bt', { html: `<i class="${pctClass(b.left_pct)}" style="width:${Math.max(0, Math.min(100, b.left_pct ?? 0))}%"></i>` }),
        h('span.bv', {}, `${b.left_pct ?? '?'}%${b.resets_at ? ' · ' + b.resets_at.replace(/^\w+ /, '') : ''}`))),

      a.usage_error && !(a.logged_in === false && /logged/i.test(a.usage_error)) ? h('div.cs', {}, words(a.usage_error)) : null,
      a.next_reset_that_unblocks ? h('div.cs', {}, 'Unblocks ' + a.next_reset_that_unblocks) : null);
  });
}

const VOICE = { off: 'Voice off', push: 'Push to talk', wake: 'Wake word', open: 'Open mic' };
function modesCard() {
  const f = S.mode_flags || {};
  const mode = S.voice?.mode || 'off';
  const voice = h('select.inl', { 'aria-label': 'Voice' }, Object.entries(VOICE).map(([v, l]) => h('option', { value: v, selected: mode === v }, l)));
  voice.onchange = () => run('set_mode', { voice: voice.value }, VOICE[voice.value]);
  const tog = (ic, k, l, on, tip) => li(ic, l, { fn: () => run('set_mode', { [k]: !on }, l + (on ? ' off' : ' on')), hint: on ? 'On' : 'Off', on, tip });
  const notes = [S.voice?.muted && 'Mic muted', f.direct && 'Talking straight to ' + f.direct, f.brainstorm && 'Brainstorm on', f.updates && 'Update mode on',
    !f.privacy && (emailsOn() ? 'Emails shown' : 'Emails hidden')].filter(Boolean);
  return h('div.list', {}, h('label.li', {}, h('span', { html: icon('mic') }), h('span.ll', {}, 'Voice'), voice),
    tog('leaf', 'memory_saver', 'Memory saver', f.memory_saver, 'Short history, idle background tabs paused, caches dropped'),
    tog('privacy', 'privacy', 'Privacy', f.privacy, 'Hide email addresses'),
    li('memory', 'Free memory now', { fn: () => run('set_mode', { free_memory: true }, 'Freed memory'), tip: 'Pause idle background tabs and drop caches' }),
    li('newchat', 'New conversation', { fn: () => run('set_mode', { new_conversation: true }, 'New conversation'), tip: 'The assistant starts over after this turn' }),
    notes.length ? h('div.lrow', {}, h('div.cs', {}, notes.join(' · '))) : null);
}

function closedCards() {
  return (S.closed || []).map((c) => h('div.lrow', {}, h('div.ct', {}, h('b', {}, c.tab), h('span.cs', {}, c.account || '')),
    h('div.cs', { style: 'overflow-wrap:anywhere' }, String(c.cwd || '').replace(/^\/Users\/[^/]+/, '~')),
    h('div.acts', {}, h('button.btn.sm', { onclick: () => run('reopen_closed', { index: c.index }, 'Reopening') }, 'Reopen'))));
}

const BY = { web: 'from the web app', user: 'by you', assistant: 'by the assistant' };
function archivedCards() {
  return (S.archived?.recent || []).map((a) => h('div.lrow', {}, h('div.ct', {}, h('b', {}, a.name), h('span.cs', {}, [a.account_label, a.archived && [a.archived, BY[a.by] || (a.by ? 'by ' + a.by : '')].filter(Boolean).join(' ')].filter(Boolean).join(' · '))),
    h('div.cs', {}, a.folder || ''),
    h('div.acts', {}, h('button.btn.sm', { onclick: () => run('restore_archived', { id: a.id }, 'Restoring') }, 'Restore'))));
}

export function manageSheet() {
  const L = (rows, empty) => (rows.length ? h('div.list', {}, rows) : empty ? h('div.mnote', { style: 'padding:0 4px' }, empty) : null);
  const paint = () => [title('Manage'), h('div.gl', {}, 'Usage'), L(usageCards()),
    h('div.list', {}, li('users', 'Accounts and logins', { fn: () => import('./accounts.js').then((m) => m.accountsSheet()), hint: 'log in, add, tokens', chev: true }),
      li('apps', 'Apps', { fn: () => import('./apps.js').then((m) => m.appsSheet()), hint: 'everything built here', chev: true }),
      li('route', 'Routes', { fn: () => import('./route.js').then((m) => m.routesSheet()), hint: 'proxy per tab', chev: true })),
    h('div.gl', {}, `Jobs${S.jobs?.next ? ' · next ' + S.jobs.next : ''}`), L(jobRows(), 'No jobs'),
    h('div.gl', {}, 'Loops'), L(loopRows(), 'No loops'),
    h('div.gl', {}, 'Modes'), modesCard(),
    ...(S.closed?.length ? [h('div.gl', {}, 'Recently closed'), L(closedCards())] : []),
    ...(S.archived?.recent?.length ? [h('div.gl', {}, `Archived${S.archived.count > S.archived.recent.length ? ' · ' + S.archived.count + ' in all' : ''}`), L(archivedCards())] : []),
    h('div.list', {}, li('gear', 'Settings', { fn: () => import('./settings.js').then((m) => m.settingsSheet()), hint: 'this browser, voice, GodTerm', chev: true }))];
  openSheet({ kind: 'manage', tall: true }, ...paint());
}

export function loopsAllSheet() {
  const rows = loopRows();
  openSheet({ kind: 'loopsall', tall: true }, title(`Loops · ${rows.length}`),
    rows.length ? h('div.list', {}, rows) : h('div.mnote', { style: 'padding:0 4px' }, 'No loops running'));
}
export function jobsAllSheet() {
  const rows = jobRows();
  openSheet({ kind: 'jobsall', tall: true }, title(`Scheduled · ${rows.length}${S.jobs?.next ? ' · next ' + S.jobs.next : ''}`),
    rows.length ? h('div.list', {}, rows) : h('div.mnote', { style: 'padding:0 4px' }, 'Nothing scheduled'));
}

let lastPaint = 0;
on('state', () => {
  if (performance.now() - lastPaint < 1000) return;
  lastPaint = performance.now();
  if ((sheetKind === 'loopsall' || sheetKind === 'jobsall') && !$('#sheet-body').contains(document.activeElement)) {
    const top = $('#sheet-body').scrollTop;
    (sheetKind === 'loopsall' ? loopsAllSheet : jobsAllSheet)();
    $('#sheet-body').scrollTop = top;
  }
  if (sheetKind === 'manage' && !$('#sheet-body').contains(document.activeElement)) {
    const top = $('#sheet-body').scrollTop;
    manageSheet();
    $('#sheet-body').scrollTop = top;
  }
});

export function updateSheet(u, text) {
  const notes = h('div.list', {}, h('div.lrow', { style: 'white-space:pre-wrap;font-size:14px;max-height:45vh;overflow:auto' }, u.notes || 'No release notes.'));
  openSheet({ kind: 'update' }, title(text), u.state ? h('div.dim', {}, u.state) : null, notes,
    u.update_with ? h('div.dim', { style: 'font-size:13px' }, 'Updates with: ' + u.update_with) : null,
    h('div.acts', {}, u.page ? h('button.btn', { onclick: () => window.open(u.page, '_blank', 'noopener') }, 'Release page') : null,
      h('button.btn', { onclick: closeSheet }, 'Later'),
      h('button.btn.pri', { onclick: async () => { closeSheet(); await run('restart_to_update', {}, 'Updating'); } }, 'Update now')));
}


export async function relinkSheet(id) {
  const t = tabById(id);
  if (!t) return;
  const dir = h('input', { type: 'text', placeholder: '~/projects/my-app', list: 'relink-dirs', autocapitalize: 'off', autocorrect: 'off', spellcheck: 'false', enterkeyhint: 'go', 'aria-label': 'Project folder' });
  const dl = h('datalist', { id: 'relink-dirs' });
  const found = h('div.rl-found');
  const note = h('div.mnote.rl-note', {}, '');
  const body = h('div.rl-body');
  const lostTxt = t.conversation_lost?.why || '';
  const ask = (q, ...btns) => body.replaceChildren(h('div.appr-q', {}, q), h('div.appr-btns', {}, ...btns));
  const showForm = () => body.replaceChildren(field('Where is this project now?', dir), dl, found, note,
    h('div.acts', {}, h('button.btn', { type: 'button', onclick: search }, 'Search for it'), h('button.btn.pri', { type: 'button', onclick: () => submit() }, 'Relink and resume')));
  const paint = (r) => {
    dl.replaceChildren(...(r.known_folders || []).map((f) => h('option', { value: f })));
    const ms = r.matches || [];
    found.replaceChildren(...(ms.length ? [h('div.gl', {}, 'The conversation is stored under'),
      h('div.list', {}, ms.map((m) => li('folderopen', short(m.folder, 40), { fn: () => { dir.value = m.folder; dir.focus(); }, off: m.folder_exists ? '' : 'that folder is gone', hint: m.folder_exists ? 'use' : 'gone', tip: m.stored_at })))] : []));
    note.textContent = ms.length ? 'Tap one to use it, or type where the project is now.' : 'Not stored under any folder on this account. Type where the project is now.';
  };
  const search = async () => {
    note.textContent = 'Searching...';
    const r = await tool('relink_conversation', { id }, 30000);
    if (r.ok === false || r.error) { note.textContent = r.error || 'The search did not work'; return; }
    paint(r.result || {});
  };
  const submit = async (extra = {}) => {
    const path = dir.value.trim();
    if (!path) { note.textContent = 'Type the folder first.'; dir.focus(); return; }
    note.textContent = 'Relinking...';
    const r = await tool('relink_conversation', { id, path, ...extra }, 60000);
    const res = r.result || {};
    if (r.ok === false || r.error) { showForm(); note.textContent = r.error || 'It did not work'; return; }
    if (res.needs_copy) {
      ask(res.say, h('button.btn.pri', { type: 'button', onclick: () => submit({ copy: true }) }, 'Copy and resume'), h('button.btn', { type: 'button', onclick: showForm }, 'Back'));
      return;
    }
    if (res.not_found) {
      ask(res.say, h('button.btn.pri', { type: 'button', onclick: () => submit({ fresh: true }) }, 'Start a new conversation'), h('button.btn', { type: 'button', onclick: showForm }, 'Back'));
      return;
    }
    closeSheet();
    toast(res.say || 'Relinked', 'ok');
  };
  dir.addEventListener('keydown', (e) => e.key === 'Enter' && submit());
  openSheet({ kind: 'relink' }, title('Find the project: ' + t.name),
    h('div.mnote', {}, lostTxt ? 'Conversation not found: ' + lostTxt + '.' : 'Point this tab at the folder its conversation belongs to.'), body);
  showForm();
  search();
}

export async function openSession(s) {
  if (!s.external) return run('open_session', { id: s.id }, 'Opened');
  const r = await run('take_over_session', { id: s.id }, 'Opened');
  if (/not running anywhere else/.test(String(r?.error || r?.result?.error || ''))) return run('open_session', { id: s.id }, 'Opened');
  return r;
}

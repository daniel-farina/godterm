import { $, h, on, emit, toast, store, pctClass, idOf, icon, isDesk, li, group, SWATCHES, words, cronWords, failRow } from './util.js';
import { tool } from './conn.js';
import { S, tabById } from './state.js';
import { openSheet, openMenu, closeSheet, sheetKind } from './sheet.js';
import { panes } from './term.js';
import { acctOf } from './state.js';
import { ownQuestion, openTabChat } from './chat.js';
import { emailOf, emailsOn, emailToggle, accountTitle, accountSub, tabAccountTitle } from './emails.js';
import { avatarHtml, avatarsOn, setAvatarsOn, pickImage, HARNESS, HCOLOR, hbadge, hlogo, qwenPillHtml, qwenPillMeta } from './avatar.js';
import { ebvAvailable, ebvShown, ebvOpen, toggleEbv, stopEbv } from './ebv.js';
import { renderQwen4Panel, launchQwen4Tab, activeQwenHarness } from './qwen4.js';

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
    if (i >= 0) panes.show(idOf(m.now), i);
  }
}

let pendingReveal = null;
function focusNewTab(rawId) {
  if (!rawId) return;
  const id = idOf(rawId);
  pendingReveal = { id, at: Date.now() };
  panes.show(id);
  const scrollRow = () => {
    const row = document.querySelector(`.row[data-id="${CSS.escape(id)}"]`);
    if (row) row.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
  };
  scrollRow();
  setTimeout(() => {
    if (tabById(id)) {
      panes.show(id);
      scrollRow();
    }
  }, 220);
}
on('state', () => {
  if (!pendingReveal) return;
  if (Date.now() - pendingReveal.at > 5000) { pendingReveal = null; return; }
  const id = pendingReveal.id;
  if (tabById(id)) {
    pendingReveal = null;
    panes.show(id);
    requestAnimationFrame(() => {
      const row = document.querySelector(`.row[data-id="${CSS.escape(id)}"]`);
      if (row) row.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
    });
  }
});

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
    const subEm = accountSub(a);
    s.append(h('option', { value: a.account, disabled: a.available === false || a.logged_in === false, selected: a.account === cur },
      `${accountTitle(a)}${a.harness ? ' (' + a.harness + ')' : ''}${subEm ? ' · ' + subEm : ''}${left != null ? ' · ' + left + '% left' : ''}`));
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
  const backTo = SUB_PARENT[curKey] || 'root';
  const tog = ACCT_VIEWS.has(curKey) ? emailToggle(null, () => go(curKey, t), 'sm.em-right') : null;
  show(h('div.subhead', {}, h('button.ib.sm', { 'aria-label': 'Back', title: 'Back', onclick: () => go(backTo, t), html: icon('back') }), h('span', {}, name), tog), ...kids);
}

const SUB_PARENT = {
  avatar: 'appearance',
  color: 'appearance',
  group: 'appearance',
  browser: 'net',
};

const SECTIONS = {
  root: (t) => menu(t.id),
  rename: (t) => renameSheet(t),
  dup: (t) => dupSheet(t),
  movecopy: (t) => moveCopySheet(t),
  move: (t) => moveSheet(t, 'move'),
  copy: (t) => moveSheet(t, 'copy'),
  reload: (t) => reloadSheet(t),
  appearance: (t) => appearanceSheet(t),
  color: (t) => colorSheet(t),
  avatar: (t) => avatarSheet(t),
  group: (t) => groupSheet(t),
  model: (t) => modelSheet(t),
  usage: (t) => usageSheet(t),
  loops: (t) => jobsSheet(t),
  net: (t) => netSheet(t),
  browser: (t) => browserSheet(t),
  opencopy: (t) => openCopySheet(t),
  git: (t) => {
    const panel = host.panel;

    const inPanel = (fn) => () => { const prev = host; host = PANEL; try { fn(); } finally { host = prev; } };
    const place = panel ? { mount: (body) => inPanel(() => sub(t, 'Git', body))(), back: inPanel(() => panelPaint('root')) } : null;
    return import('./git.js').then((m) => m.gitSheet(t, place));
  },
};

const LIVE = new Set(['root', 'usage', 'model', 'loops', 'appearance', 'color', 'avatar', 'group', 'movecopy', 'move', 'dup', 'copy', 'reload', 'net', 'opencopy']);
let view = 'root';
const ACCT_VIEWS = new Set(['movecopy', 'move', 'dup', 'copy', 'usage']);
let curKey = 'root';
let moveProvider = null;
let moveCopyMode = 'move';
let dupDraft = { tabId: '', name: '' };
function go(key, t, provider = null) {
  if (key !== curKey || provider !== null) moveProvider = provider;
  if (key === 'dup' && dupDraft.tabId !== t.id) dupDraft = { tabId: t.id, name: `${t.name} (copy)` };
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
  return JSON.stringify([
    view,
    t,
    a,
    (S.loops || []).filter((l) => l.tab === t.id),
    (S.jobs?.jobs || []).filter((j) => j.tab === t.name),
    ACCT_VIEWS.has(view) ? S.accounts : 0,
    view === 'root' || view === 'net' ? [ebvAvailable(), ebvShown(t.id), ebvOpen(t.id)] : 0,
  ]);
}
function panelPaint(key = view, live = false) {
  if (!panelOn) return;
  const t = tabById(panes.focused()?.id);
  const prev = host;
  host = PANEL;
  try {
    panelTab = t?.id || '';
    if (!t) { view = 'root'; curKey = 'root'; paintPanel([h('div.mnote', {}, 'No tab is shown.')], live); panelSig = ''; return; }
    view = SECTIONS[key] ? key : 'root';
    curKey = view;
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
    if ((t?.id || '') !== panelTab) { panelPaint(view === 'rename' || view === 'dup' ? 'root' : view); return; }
    if (!LIVE.has(view) || sigOf(t) === panelSig) return;
    panelPaint(view, true);
  });
  on('focus', () => {
    if (!panelOn) return;
    const id = panes.focused()?.id || '';
    if (id !== panelTab) panelPaint(view === 'rename' || view === 'dup' ? 'root' : view);
  });
}

const acctUsable = (a) => a.available !== false && (a.logged_in !== false || a.login_state === 'cli');

function netHint(t) {
  const parts = [];
  if (t.route?.name) parts.push('via ' + t.route.name);
  if (t.browser) parts.push('Browser');
  if (ebvAvailable() && ebvShown(t.id)) parts.push('Embedded');
  return parts.length ? parts.join(' · ') : 'Direct';
}

function loopsJobsHint(t) {
  const loops = t.loops || (S.loops || []).filter((l) => l.tab === t.id).length;
  const jobs = (S.jobs?.jobs || []).filter((j) => j.tab === t.name).length;
  const parts = [];
  if (loops) parts.push(loops + (loops === 1 ? ' loop' : ' loops'));
  if (jobs) parts.push(jobs + (jobs === 1 ? ' job' : ' jobs'));
  return parts.join(' · ');
}

function menu(id) {
  const t = tabById(id);
  if (!t) return;
  curKey = 'root';
  const others = S.accounts.filter((a) => a.account !== t.account && acctUsable(a));
  const noTarget = others.length ? '' : 'no other available account';
  const working = t.state === 'working' || t.busy;
  const act = (fn) => async () => { leave(); await fn(); };
  const rename = () => go('rename', t);
  const pin = act(() => run(t.pinned ? 'unpin_tab' : 'pin_tab', { tab: id }, t.pinned ? 'Unpinned' : 'Pinned'));
  const stop = act(() => run('press_key', { tab: id, key: 'escape' }, 'Interrupted'));
  const dup = () => go('dup', t);

  const head = h('div.mhead', {},
    h('div.mt', {},
      h('span.dot.' + (t.state || '')),
      h('span', {}, t.name),
      host.panel ? h('button.ib.sm.tp-x', { 'aria-label': 'Close the panel', title: 'Close the panel (the Tab button opens it again)', onclick: () => setPanel(false), html: icon('x') }) : null),
    h('div.mm', {}, [tabAccountTitle(t), short(t.folder, 28), t.model, t.state].filter(Boolean).join(' · ')));

  const quick = h('div.quick', {},
    h('button', { type: 'button', onclick: rename, title: 'Rename this tab', html: icon('edit') }, 'Rename'),
    h('button' + (t.pinned ? '.on' : ''), { type: 'button', onclick: pin, title: t.pinned ? 'Unpin this tab' : 'Pin: stays at top, asks before closing', html: icon('pin') }, t.pinned ? 'Unpin' : 'Pin'),
    h('button', { type: 'button', onclick: dup, title: 'Duplicate or fork this session (same account or another)', html: icon('dup') }, 'Duplicate'),
    h('button', { type: 'button', onclick: stop, disabled: !working, title: working ? 'Send Esc: stop current work' : 'Tab is not working', html: icon('stop') }, 'Interrupt'));

  const appearHint = [t.color && t.color !== 'default' ? t.color : '', t.group || ''].filter(Boolean).join(' · ');
  const reloadHint = t.conversation_lost ? '⚠ lost' : (t.running === false ? 'stopped' : '');

  const keys = h('div.keys', {}, h('span.gk', {}, 'Send keys'),
    h('button', { type: 'button', onclick: stop, title: 'Esc: stop current work' }, 'Esc'),
    h('button', { type: 'button', onclick: act(() => run('press_key', { tab: id, key: 'ctrl_c' }, 'Sent Ctrl-C')), title: 'Send Ctrl-C' }, 'Ctrl-C'));

  show(head, quick,
    ...group('Session', [
      li('dup', 'Duplicate / Fork', { fn: dup, hint: t.session_id ? 'clone' : '', chev: true, tip: 'Fork or duplicate this tab onto the same account or another account/provider' }),
      li('move', 'Move / Copy', { fn: () => { moveCopyMode = 'move'; go('movecopy', t); }, off: noTarget, chev: true, tip: 'Move this tab to another account/provider, or copy its session file' }),
      li('model', 'Switch model', { fn: () => go('model', t), hint: [t.model, t.effort].filter(Boolean).join(' · '), chev: true }),
      li('usage', 'Usage', { fn: () => go('usage', t), hint: usageHint(t), chev: true, tip: 'Account quota usage and headroom' }),
      li('reload', 'Reload / Reopen', { fn: () => go('reload', t), hint: reloadHint, chev: true, tip: 'Reopen a stopped tab, reload a stuck tab, or find its project folder' }),
    ]),
    ...group('Customize & Workspace', [
      li('color', 'Appearance', { fn: () => go('appearance', t), hint: appearHint, chev: true, tip: 'Icon / logo avatar, project logo, accent color, and group' }),
      li('branch', 'Git', { fn: () => go('git', t), hint: t.git_warn ? '⚠ ' + t.git_warn : '', chev: true, tip: 'Status, commit, push, pull, and branches' }),
      li('loops', 'Loops & jobs', { fn: () => go('loops', t), hint: loopsJobsHint(t), chev: true }),
      li('globe', 'Browser & Route', { fn: () => go('net', t), hint: netHint(t), chev: true, tip: 'Embedded browser, BrowserSkill Chrome profile, and proxy/Tailscale route' }),
      li('mic', 'Talk with this tab', { fn: act(() => openTabChat(id)), tip: 'Open a focused conversation about this tab' }),
    ]),
    ...group('Open & Copy', [
      li('folderopen', 'Open & Copy', { fn: () => go('opencopy', t), hint: short(t.folder, 18), chev: true, tip: 'Open project folder, open in desktop app, or copy path & session ID' }),
    ]),
    keys,
    ...group('', [
      li('archive', 'Archive', { fn: () => archive(t), bad: true, tip: 'Stop its session and keep it under Archived' }),
      li('x', 'Close tab', { fn: act(() => run('close_tabs', { tab: id }, 'Closed')), bad: true, tip: 'Asks first when busy or pinned' }),
    ]));
}

function reloadSheet(t) {
  const id = t.id;
  const act = (fn) => async () => { leave(); await fn(); };
  const doReopen = act(async () => {
    const r = await run('reopen_tab', { id }, 'Reopening');
    const tid = r?.result?.tab;
    if (tid && idOf(tid) !== id) focusNewTab(tid);
  });
  const doReload = act(() => (t.state === 'working' || t.busy
    ? confirmSheet('reload_tab', { question: 'This tab is working. Reloading stops what it is doing and resumes the conversation. Reload it?', args: { id } })
    : run('reload_tab', { id }, 'Reloading')));
  sub(t, 'Reload / Reopen',
    ...group('', [
      li('reopen', 'Reopen tab', {
        fn: doReopen,
        hint: t.running ? 'running' : 'stopped',
        tip: t.running ? 'Tab is already running; use Reload tab to restart it' : 'Start this tab again, resuming its conversation',
      }),
      li('reload', 'Reload tab', {
        fn: doReload,
        hint: t.state === 'working' || t.busy ? 'busy' : '',
        tip: 'Stop the program and start it again in place, resuming the conversation',
      }),
      t.session_id ? li('folderopen', 'Find project folder', {
        fn: () => { leave(); relinkSheet(id); },
        hint: t.conversation_lost ? 'not found' : '',
        tip: 'Point this tab at its folder if the project moved or was renamed',
      }) : null,
    ]));
}

function appearanceSheet(t) {
  const act = (fn) => async () => { leave(); await fn(); };
  const custom = !!t.avatar && !t.avatar.startsWith('gen:');
  sub(t, 'Appearance',
    h('div.avprev', {}, h('span', { html: avatarHtml(t, 'lg') }), h('div.mnote', {}, 'Customize how this tab looks in the sidebar and pane header.')),
    ...group('', [
      li('image', 'Icon / Logo (Avatar)', {
        fn: () => go('avatar', t),
        hint: custom ? 'custom' : 'auto',
        chev: true,
        tip: 'Upload an image, regenerate pixel avatar, or reset',
      }),
      li('folderopen', 'Use project logo', {
        fn: act(() => run('set_tab_avatar', { tab: t.id, from_project: true }, 'Project logo set')),
        tip: 'Automatically find and use the logo or favicon in this project folder',
      }),
      li('color', 'Accent color', {
        fn: () => go('color', t),
        hint: t.color && t.color !== 'default' ? t.color : 'None',
        chev: true,
      }),
      li('group', 'Group', {
        fn: () => go('group', t),
        hint: t.group || 'None',
        chev: true,
      }),
    ]));
}

function netSheet(t) {
  const id = t.id;
  const act = (fn) => async () => { leave(); await fn(); };
  const ebvOn = ebvAvailable();
  const ebvVis = ebvOn && ebvShown(id);
  sub(t, 'Browser & Route',
    ...group('Browser', [
      ebvOn ? li('globe', 'Embedded browser', {
        fn: act(() => toggleEbv(id)),
        on: ebvVis,
        hint: ebvVis ? 'shown' : 'hidden',
        tip: 'Side-by-side throwaway Chrome for localhost and dev servers (no logins)',
      }) : null,
      ebvOn && ebvOpen(id) ? li('stop', 'Stop embedded browser', {
        fn: act(() => stopEbv(id)),
        bad: true,
        tip: 'Close the embedded browser and clear its pages',
      }) : null,
      li('globe', 'BrowserSkill', {
        fn: () => go('browser', t),
        hint: t.browser ? describeBrowser(t.browser) : 'not bound',
        chev: true,
        tip: 'Bind a real Chrome profile for agents to use with your logins',
      }),
    ]),
    ...group('Network route', [
      li('route', 'Route / Proxy', {
        fn: act(() => import('./route.js').then((m) => m.routeMenu(id))),
        hint: t.route ? 'via ' + t.route.name : 'Direct',
        chev: true,
        tip: 'Route this tab\'s agent through a proxy or Tailscale exit node',
      }),
    ]));
}

function openCopySheet(t) {
  const id = t.id;
  const hs = harnessOf(t.account);
  const act = (fn) => async () => { leave(); await fn(); };
  const copy = (text, said) => act(async () => {
    try { await navigator.clipboard.writeText(text); toast(said, 'ok'); }
    catch { toast(text, 'info'); }
  });
  sub(t, 'Open & Copy',
    ...group('Open', [
      li('folderopen', 'Open project folder', {
        fn: act(() => run('open_folder', { tab: id }, 'Opened folder')),
        hint: short(t.folder, 20),
        tip: 'Open this tab\'s project folder in your system file manager',
      }),
      li('squareterminal', 'Open in GodTerm desktop', {
        fn: act(() => run('open_desktop', { tab: id }, 'Opened in GodTerm desktop')),
        tip: 'Bring the GodTerm desktop app to the front showing this tab',
      }),
      S.claude_desktop && hs === 'claude' ? li('appwindow', 'Open in Claude Desktop', {
        fn: act(() => run('open_in_claude_desktop', { tab: id }, 'Opened in Claude Desktop')),
        tip: t.session_id ? 'Resume this conversation in Claude Desktop' : 'No conversation yet: brings Claude Desktop to the front',
      }) : null,
    ]),
    ...group('Copy', [
      li('copy', 'Copy folder path', {
        fn: copy(t.folder || '', 'Copied ' + (t.folder || '')),
        hint: short(t.folder, 22),
      }),
      t.session_id ? li('copy', 'Copy session ID', {
        fn: copy(t.session_id, 'Copied session ID'),
        hint: t.session_id.slice(0, 8),
      }) : null,
    ]));
}

const LOOSE = /working|approval|unsent|on the way|busy|background|queued|force/;
const BUSYSTATE = new Set(['working', 'background', 'busy', 'approval', 'waiting', 'blocked', 'confirm']);
const busyNow = (t) => !!t && (BUSYSTATE.has(t.state) || BUSYSTATE.has(t.label) || !!t.busy);

function closeInsteadOfArchiveSheet(t, why) {
  const hasUnsent = /unsent/i.test(String(why || ''));
  const note = hasUnsent
    ? 'GodTerm does not see a saved conversation ID for this tab yet (so it cannot be restored from Archived), and it has unsent text in its input box. Close this tab instead?'
    : 'GodTerm does not see a saved conversation ID for this tab yet, so it cannot be restored from Archived. Close this tab instead?';
  openSheet({ kind: 'confirm' }, h('div.sh-title', {}, h('span', {}, 'Close ' + t.name + '?')),
    h('div.appr-q', {}, note),
    h('div.appr-btns', {},
      h('button.btn.bad', { onclick: async () => { closeSheet(); await run('close_tabs', { tab: t.id, force: true }, 'Closed ' + t.name); } }, 'Close tab'),
      h('button.btn', { onclick: closeSheet }, 'Cancel')));
}

function archiveAnyway(t, why) {
  openSheet({ kind: 'confirm' }, h('div.sh-title', {}, h('span', {}, 'Archive ' + t.name + '?')),
    h('div.appr-q', {}, (why ? 'It ' + why.replace(/^it /, '') + '. ' : 'It is working. ') + 'Archiving stops what it is doing.'),
    h('div.appr-btns', {}, h('button.btn.bad', { onclick: async () => {
      closeSheet();
      const r = await tool('archive_tabs', { tab: t.id, force: true });
      const err = r.error || r.result?.error || '';
      if (r.ok !== false && !err) { toast(say(r, 'Archived'), 'ok'); return; }
      if (NOTHING_TO_ARCHIVE.test(err)) { closeInsteadOfArchiveSheet(t, err); return; }
      toast(err || 'It did not work', 'error');
    } }, 'Archive anyway'),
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
  if (NOTHING_TO_ARCHIVE.test(err)) {
    if (!t.running) await run('close_tabs', { tab: t.id }, 'Removed empty tab');
    else closeInsteadOfArchiveSheet(t, err);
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
    if (NOTHING_TO_ARCHIVE.test(err)) {
      if (!t.running) await run('close_tabs', { tab: id }, 'Removed empty tab');
      else closeInsteadOfArchiveSheet(t, err);
      return;
    }
    if (/force/.test(err)) return archiveAnyway(t);
    toast(err || 'It did not work', 'error');
    return;
  }
  const skip = pre.result?.skipped?.[0];
  if (skip) {
    if (NOTHING_TO_ARCHIVE.test(skip.reason || '')) {
      if (!t.running) await run('close_tabs', { tab: id }, 'Removed empty tab');
      else closeInsteadOfArchiveSheet(t, skip.reason);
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

function moveNowSheet(t, to, why, onMoved = null) {
  const acct = S.accounts.find((a) => a.account === to);
  openSheet({ kind: 'confirm' }, h('div.sh-title', {}, h('span', {}, t.name + ' is busy')),
    h('div.appr-q', {}, `Busy: ${why}. It moves to ${acct ? accountTitle(acct) : 'the other account'} when they finish.`),
    h('div.appr-btns', {}, h('button.btn.bad', { onclick: async () => {
      closeSheet();
      const r = await tool('move_now', { tab: t.id, to });
      if (r.ok === false || r.error || r.result?.error) {
        toast(r.error || r.result?.error || 'It did not work', 'error');
        return;
      }
      if (onMoved) onMoved(r);
      else toast('Moved', 'ok');
    } }, 'Move now (stops the agents)'),
      h('button.btn', { onclick: closeSheet }, 'Wait for them')));
}

function resolveMovedTabId(origId, res, targetAccount, tabName) {
  const fromRes = res?.result?.moved?.[0]?.now || res?.result?.now || res?.result?.tab;
  if (fromRes) return String(fromRes).startsWith('t') ? String(fromRes) : 't' + fromRes;
  const origUid = String(origId).replace(/^t/, '');
  const mapped = S.moved && S.moved[origUid];
  if (mapped != null) return 't' + mapped;
  const match = (S.tabs || []).find((x) => x.account === targetAccount && x.name === tabName && x.id !== origId);
  return match ? match.id : origId;
}

export async function moveTabWithUndo(tabId, targetAccount, { copy = false } = {}) {
  const t = tabById(tabId);
  const dest = (S.accounts || []).find((a) => a.account === targetAccount);
  if (!t || !dest) return false;
  if (!copy && t.account === targetAccount) return false;
  const fromAcct = t.account;
  const fromLabel = tabAccountTitle(t) || accountTitle((S.accounts || []).find((a) => a.account === fromAcct)) || 'previous account';
  const destLabel = accountTitle(dest) || dest.label;
  const fromH = harnessOf(fromAcct);
  const toH = dest.harness || 'claude';
  const cross = fromH !== toH;
  const tabName = t.name;

  const showUndo = (r) => {
    const movedId = resolveMovedTabId(t.id, r, targetAccount, tabName);
    const verb = copy ? 'Duplicated' : cross ? 'Handed off' : 'Moved';
    const msg = cross
      ? `${verb} "${tabName}" → ${destLabel} (${providerLabel(toH)})`
      : `${verb} "${tabName}" → ${destLabel}`;
    toast(msg, 'ok sticky', !copy && fromAcct != null ? {
      label: 'Undo',
      fn: async () => {
        const curId = resolveMovedTabId(t.id, r, targetAccount, tabName);
        const target = tabById(curId) ? curId : (S.tabs || []).find((x) => x.account === targetAccount && x.name === tabName)?.id || movedId;
        const ur = await tool('move_tab', { tab: target, to: fromAcct });
        if (ur.result?.waiting_for?.length) {
          await run('move_now', { tab: target, to: fromAcct }, `Restored "${tabName}" → ${fromLabel}`);
          return;
        }
        if (ur.ok === false || ur.error || ur.result?.error) {
          toast(ur.error || ur.result?.error || 'Could not undo move', 'error');
          return;
        }
        toast(`Undid move: "${tabName}" → ${fromLabel}`, 'ok');
      },
    } : null, 12000);
  };

  const r = await tool('move_tab', { tab: t.id, to: targetAccount, copy: copy || undefined });
  const err = r.error || r.result?.error || '';
  if (r.ok === false || err) {
    toast(err || 'Could not move tab', 'error');
    return false;
  }
  const w = r?.result?.waiting_for?.[0];
  if (w && !copy) {
    moveNowSheet(t, targetAccount, w.why, (mr) => { followMoves(mr); showUndo(mr); });
    return true;
  }
  if (copy) {
    const newId = r?.result?.moved?.[0]?.now || r?.result?.id || r?.result?.tab || r?.result?.new_tab;
    if (newId) focusNewTab(newId);
  } else {
    followMoves(r);
  }
  showUndo(r);
  return true;
}

async function duplicateTab(t, targetAccount, customName) {
  const name = (customName || '').trim() || `${t.name} (copy)`;
  const args = { tab: t.id, to_account: targetAccount, name };
  const r = await tool('duplicate_tab', args, 60000);
  const err = r.error || r.result?.error || '';
  if (r.ok === false || err) {
    toast(err || 'Could not duplicate tab', 'error');
    return false;
  }
  dupDraft = { tabId: '', name: '' };
  const res = r.result || {};
  const newId = res.id || res.tab || res.new_tab;
  const finalName = res.name || name;
  const same = targetAccount === t.account;
  const dest = (S.accounts || []).find((a) => a.account === targetAccount);
  if (newId) focusNewTab(newId);
  toast(same ? `Duplicated as "${finalName}"` : `Duplicated as "${finalName}" → ${dest?.label || res.to || 'account'}`, 'ok');
  return true;
}

export async function moveTabToProvider(tabId, providerKey) {
  const t = tabById(tabId);
  if (!t || !providerKey) return;
  const candidates = (S.accounts || []).filter((a) => (a.harness || 'claude') === providerKey && a.account !== t.account && acctUsable(a));
  if (!candidates.length) {
    if (providerKey === 'qwen') {
      toast('Configure Qwen4 first to move tabs onto it', 'info');
      import('./qwen4.js').then((m) => m.qwen4Sheet());
      return;
    }
    const sameAlready = (S.accounts || []).some((a) => (a.harness || 'claude') === providerKey && a.account === t.account);
    toast(sameAlready ? `"${t.name}" is already on the only ${providerLabel(providerKey)} account` : `No usable ${providerLabel(providerKey)} account found`, 'warn');
    return;
  }
  if (candidates.length === 1) {
    await moveTabWithUndo(t.id, candidates[0].account);
    return;
  }
  const cross = harnessOf(t.account) !== providerKey;
  openSheet({ kind: 'confirm' },
    h('div.sh-title', {}, h('span', {}, `${cross ? 'Handoff' : 'Move'} "${t.name}" to ${providerLabel(providerKey)}`), h('button.ib', { 'aria-label': 'Close', onclick: closeSheet, html: icon('x') })),
    h('div.mnote', {}, cross
      ? `Choose a ${providerLabel(providerKey)} account to hand this conversation off to (Undo is available right after).`
      : `Choose which ${providerLabel(providerKey)} account to move this conversation to (Undo is available right after).`),
    h('div.list', {}, ...candidates.map((a) => {
      const left = a.effective_left_pct ?? a.five_hour_left_pct;
      const hint = left != null ? `${left}% left` : a.login_state === 'cli' ? 'CLI' : '';
      const subEm = accountSub(a);
      return h('button.li', {
        type: 'button',
        onclick: () => { closeSheet(); moveTabWithUndo(t.id, a.account); },
      }, h('span.ll', {}, accountTitle(a), subEm ? h('span.ls', {}, subEm) : null), hint ? h('span.lh', {}, hint) : null);
    })),
  );
}

const PROVIDER_ORDER = ['claude', 'qwen', 'antigravity', 'grok', 'codex', 'cursor', 'opencode'];
const providerLabel = (k) => HARNESS[k] || (k ? k[0].toUpperCase() + k.slice(1) : 'Claude');

function subWithBack(t, name, onBack, ...kids) {
  const tog = ACCT_VIEWS.has(curKey) ? emailToggle(null, () => (SECTIONS[curKey] || SECTIONS.root)(t), 'sm.em-right') : null;
  show(h('div.subhead', {}, h('button.ib.sm', { 'aria-label': 'Back', title: 'Back', onclick: onBack, html: icon('back') }), h('span', {}, name), tog), ...kids);
}

function dupSheet(t) {
  const h0 = harnessOf(t.account);
  const curAcct = (S.accounts || []).find((a) => a.account === t.account);
  if (dupDraft.tabId !== t.id) dupDraft = { tabId: t.id, name: `${t.name} (copy)` };

  const inp = h('input', {
    type: 'text',
    value: dupDraft.name,
    placeholder: `${t.name} (copy)`,
    enterkeyhint: 'done',
    'aria-label': 'Duplicated session name',
    oninput: (e) => { dupDraft = { tabId: t.id, name: e.target.value }; },
  });
  const chosenName = () => inp.value.trim() || `${t.name} (copy)`;
  const goTo = (to) => async () => {
    const nm = chosenName();
    moveProvider = null;
    leave();
    await duplicateTab(t, to, nm);
  };
  inp.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      goTo(t.account)();
    }
  });

  const claudeLike = h0 === 'claude' || (h0 === 'qwen' && (t.qwen_harness || 'claude') === 'claude');
  const sameSub = !t.session_id
    ? 'Opens a new tab in the same folder'
    : claudeLike
      ? 'Clones conversation to an independent session'
      : 'Forks with conversation context into a new session';
  const curLeft = curAcct ? (curAcct.effective_left_pct ?? curAcct.five_hour_left_pct) : null;
  const sameRow = li('dup', `Same account — ${accountTitle(curAcct) || t.account_label || 'Current'}`, {
    fn: goTo(t.account),
    sub: sameSub,
    hint: curLeft != null ? `Same account · ${curLeft}%` : 'Same account',
    on: true,
    tip: 'Duplicate this session right onto the same account with its own independent conversation',
  });
  sameRow.classList.add('dup-same');

  const others = (S.accounts || []).filter((a) => a.account !== t.account);
  const sameProvOthers = others.filter((a) => (a.harness || 'claude') === h0);
  const crossProvOthers = others.filter((a) => (a.harness || 'claude') !== h0);

  const renderOtherRow = (a, cross) => {
    const left = a.effective_left_pct ?? a.five_hour_left_pct;
    const usable = acctUsable(a);
    const p = a.harness || 'claude';
    const subParts = [
      cross ? `${providerLabel(p)} · context handoff` : (t.session_id ? 'native clone' : 'same folder'),
      accountSub(a),
    ].filter(Boolean);
    const hint = left != null ? left + '% left' : a.login_state === 'cli' ? 'CLI' : '';
    const row = li('dup', accountTitle(a), {
      fn: goTo(a.account),
      sub: subParts.join(' · '),
      hint,
      off: usable ? '' : 'not available',
    });
    if (cross && row.firstChild) row.firstChild.innerHTML = hbadge(p);
    return row;
  };

  sub(t, 'Duplicate / Fork',
    h('div.dup-name', {},
      h('label.field', {}, 'Session name', inp),
      h('div.acts', {},
        h('button.btn.pri', { type: 'button', onclick: goTo(t.account) }, 'Duplicate on same account'))),
    ...group('Same account', [sameRow]),
    ...group('Other ' + providerLabel(h0) + ' accounts', sameProvOthers.map((a) => renderOtherRow(a, false))),
    ...group('Other CLI providers', crossProvOthers.map((a) => renderOtherRow(a, true))));

  if (!liveNow) setTimeout(() => { inp.focus(); inp.select(); }, 40);
}

function moveCopySheet(t) {
  const seg = h('div.seg.st-seg.mc-seg', { role: 'group', 'aria-label': 'Move or copy session' },
    h('button', { type: 'button', 'aria-pressed': String(moveCopyMode === 'move'), onclick: () => { moveCopyMode = 'move'; moveProvider = null; moveCopySheet(t); } }, 'Move tab'),
    h('button', { type: 'button', 'aria-pressed': String(moveCopyMode === 'copy'), onclick: () => { moveCopyMode = 'copy'; moveProvider = null; moveCopySheet(t); } }, 'Copy session file'));

  if (moveCopyMode === 'copy') {
    const h0 = harnessOf(t.account);
    const goTo = (to) => async () => {
      leave();
      await run('copy_session', { session: t.session_id, account: to }, 'Session copied');
    };
    const renderAccountRow = (a) => {
      const left = a.effective_left_pct ?? a.five_hour_left_pct;
      const usable = acctUsable(a);
      const hint = left != null ? left + '% left' : a.login_state === 'cli' ? 'CLI' : '';
      return li('copyto', accountTitle(a), { fn: goTo(a.account), sub: accountSub(a), hint, off: usable ? '' : 'not available' });
    };
    const rows = S.accounts.filter((a) => a.account !== t.account && (a.harness || 'claude') === h0).map(renderAccountRow);
    const body = !t.session_id
      ? [h('div.mnote', {}, 'This tab has no saved conversation yet.')]
      : !rows.length
        ? [h('div.mnote', {}, 'No other ' + providerLabel(h0) + ' account to copy the session file to.')]
        : [h('div.mnote', {}, `Copies the native ${providerLabel(h0)} session file without opening a tab.`), ...group(providerLabel(h0) + ' accounts', rows)];
    sub(t, 'Move / Copy', seg, ...body);
    return;
  }

  moveSheet(t, 'move', seg);
}

function moveSheet(t, kind, headerExtra = null) {
  if (kind === 'dup') return dupSheet(t);
  const h0 = harnessOf(t.account);
  const verbs = { move: ['Move to', 'Moved'], dup: ['Duplicate / Fork', 'Duplicated'], copy: ['Copy session to', 'Copied'] };
  const headingBase = headerExtra ? 'Move / Copy' : verbs[kind][0];
  const goTo = (to) => async () => {
    moveProvider = null;
    leave();
    if (kind === 'copy') await run('copy_session', { session: t.session_id, account: to }, verbs[kind][1]);
    else await moveTabWithUndo(t.id, to, { copy: kind === 'dup' });
  };
  const renderAccountRow = (a) => {
    const left = a.effective_left_pct ?? a.five_hour_left_pct;
    const usable = acctUsable(a);
    const hint = left != null ? left + '% left' : a.login_state === 'cli' ? 'CLI' : '';
    return li('move', accountTitle(a), { fn: goTo(a.account), sub: accountSub(a), hint, off: usable ? '' : 'not available' });
  };

  if (kind === 'copy') {
    const rows = S.accounts.filter((a) => a.account !== t.account && (a.harness || 'claude') === h0).map(renderAccountRow);
    if (!rows.length) { if (host.panel) sub(t, headingBase, headerExtra, h('div.mnote', {}, 'No other ' + providerLabel(h0) + ' account to use.')); else toast('No other ' + providerLabel(h0) + ' account to use', 'warn'); return; }
    sub(t, headingBase, headerExtra, h('div.mnote', {}, `Copies the native ${providerLabel(h0)} session file without opening a tab.`), ...group('', rows));
    return;
  }

  const allOther = S.accounts.filter((a) => a.account !== t.account);
  if (!allOther.length) {
    if (host.panel || headerExtra) sub(t, headingBase, headerExtra, h('div.mnote', {}, 'No other account to use.'));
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
        fn: () => { moveProvider = p; moveSheet(t, kind, headerExtra); },
        sub: `${countText} · ${modeText}`,
        hint: bestLeft != null ? bestLeft + '% left' : '',
        chev: true,
        off: usable.length ? '' : 'not available',
      });
      const ic = row.firstChild;
      if (ic) ic.innerHTML = hbadge(p);
      return row;
    });
    sub(t, headingBase, headerExtra,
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
  const heading = providers.length > 1 ? `${headingBase} · ${providerLabel(chosen)}` : headingBase;
  const onBack = () => {
    if (providers.length > 1) { moveProvider = null; moveSheet(t, kind, headerExtra); }
    else go('root', t);
  };
  subWithBack(t, heading, onBack, headerExtra, h('div.mnote', {}, note), ...group(providerLabel(chosen) + ' accounts', list.map(renderAccountRow)));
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
    sub(t, 'Switch model', h('div.mnote', {}, `${tabAccountTitle(t) || hs} runs ${hs}: its model is chosen inside the CLI (its own /model), not by GodTerm.`));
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
  if (hs !== 'claude' && !(hs === 'qwen' && (t.qwen_harness || 'claude') === 'claude')) return t.effort ? h('div.mnote', {}, 'Effort ' + t.effort + ' (set inside the CLI)') : null;
  const set = async (e) => { leave(); await run('send_prompt', { tab: t.id, text: '/effort ' + e }, 'Effort ' + e); };
  return h('div.mbody', {}, h('div.gl', {}, 'Effort' + (t.effort ? ' · ' + t.effort + ' now' : '')),
    h('div.effs', {}, EFFORTS.map((e) => h('button.chip' + (t.effort === e ? '.on' : ''), { type: 'button', onclick: () => set(e), title: '/effort ' + e }, e))));
}

const usageHint = (t) => {
  const a = acctOf(t.account);
  const left = a?.effective_left_pct ?? a?.five_hour_left_pct;
  return [accountTitle(a), left != null ? left + '% left' : ''].filter(Boolean).join(' · ');
};

function usageSheet(t) {
  const h0 = harnessOf(t.account);
  const others = S.accounts.filter((a) => a.account !== t.account && (a.harness || 'claude') === h0).map((a) => {
    const left = a.effective_left_pct ?? a.five_hour_left_pct;
    const usable = acctUsable(a);
    const hint = !usable ? (a.logged_in === false ? 'logged out' : 'not available') : left != null ? left + '% left' : a.login_state === 'cli' ? 'CLI' : '';
    return li('move', accountTitle(a), { fn: () => go('move', t, h0), sub: accountSub(a), hint, off: usable ? '' : 'not available', chev: true });
  });
  const otherProviders = S.accounts.some((a) => a.account !== t.account && (a.harness || 'claude') !== h0 && acctUsable(a));
  sub(t, 'Usage', h('div.list', {}, usageCards((a) => a.account === t.account)),
    ...group('Other ' + providerLabel(h0) + ' accounts', others),
    h('div.list', {},
      otherProviders ? li('move', 'Move to another CLI provider', { fn: () => go('move', t, null), hint: 'Handoff', chev: true }) : null,
      li('users', 'All accounts & quotas', { fn: () => { closeSheet(); import('./accounts.js').then((m) => m.accountsSheet('quotas')); }, hint: 'Accounts', chev: true })));
}

const card = (title, right, line, dot) => h('div.lrow', {},
  h('div.ct', {}, dot ? h('span.dot.' + dot) : null, h('b', {}, title), right ? h('span.cs', {}, right) : null),
  line ? h('div.cs', {}, line) : null);
const ago = (ms) => {
  const m = Math.round((Date.now() - ms) / 60000);
  return m < 1 ? 'just now' : m < 60 ? m + ' min ago' : Math.round(m / 60) + ' h ago';
};

const skelStack = (n = 3) => h('div.skel-stack', { 'aria-hidden': 'true' },
  ...Array.from({ length: n }, () => h('div.skel-card', {}, h('span.skel-line.w60'), h('span.skel-line.w90'))));

async function browserSheet(t) {
  const body = h('div', {}, skelStack(3));

  const live = h('div', {});
  const rest = h('div', {});
  sub(t, 'Browser', body, live, rest);
  const r = await tool('tab_browser', { tab: t.id, op: 'view' });
  if (r.ok === false && /unknown tool|not available|no such tool/i.test(r.error || '')) return browserSheetOld(t, body, live);
  if (r.ok === false) { body.replaceChildren(failRow(r.error || 'BrowserSkill did not answer', () => browserSheet(t), 'The Browser section')); return; }
  let liveOn = false;
  const ui = { q: '', showAll: false };
  const paint = (v) => {
    const bound = v.bound || [];
    if (bound.length && !liveOn) {
      liveOn = true;
      live.replaceChildren(h('div.gl', {}, 'Live view'), skelStack(1));
      import('./bview.js').then((m) => live.replaceChildren(h('div.gl', {}, 'Live view'), m.liveSlot(t))).catch(() => live.replaceChildren(h('div.mnote', {}, 'The live view did not load.')));
    } else if (!bound.length && liveOn) { liveOn = false; live.replaceChildren(); }
    const [top, more] = browserBody(t, v, paint, ui);
    body.replaceChildren(...top);
    rest.replaceChildren(...more);
  };
  paint(r.result || r);

  const again = async () => {
    if (!body.isConnected) return;
    const ae = document.activeElement;
    if (!body.parentNode?.contains(ae) || (ae?.tagName !== 'SELECT' && ae?.tagName !== 'INPUT')) {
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

function browserBody(t, v, paint, ui = { q: '', showAll: false }) {
  const act = (op, profile, done) => async () => {
    const r = await tool('tab_browser', { tab: t.id, op, profile });
    if (r.ok === false) { toast(r.error || 'It did not work', 'error'); return; }
    toast(r.result?.say || done, 'ok');
    if (r.result?.view) paint(r.result.view);
  };
  const link = (b, profile) => async () => {
    const r = await tool('link_browser', { tab: t.id, label: b.label || '', instance_id: b.instance_id || '', profile });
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

  const unmatched = browsers.filter((b) => !b.profile_dir);
  const matched = browsers.filter((b) => b.profile_dir);

  const mine = bound.length ? bound.map((b, i) => {
    const conn = (b.browsers || []).map(labelOf);
    const line = [emailOf(b), EXT_WORD[b.state] || b.state,
      conn.length ? 'connected as ' + conn.join(', ') : b.state === 'ready' ? 'not matched to a connected browser' : ''].filter(Boolean).join(' · ');
    const quickLinks = (b.state === 'ready' && !conn.length)
      ? unmatched.slice(0, 3).map((u) => {
          const uname = u.label || (u.instance_id ? 'Unnamed (' + u.instance_id + ')' : 'browser');
          return btn('Link "' + uname + '" as ' + (b.name || b.profile_dir), link(u, b.profile_dir), '.pri');
        })
      : [];
    return h('div.lrow', {},
      h('div.ct', {}, h('span.dot.' + (b.state === 'ready' && conn.length ? 'ready' : 'approval')), h('b', {}, b.name || b.profile_dir), h('span.cs', {}, many ? (i === 0 ? 'primary' : 'also') : '')),
      h('div.cs', {}, line),
      h('div.acts', {},
        ...quickLinks,
        btn('Open Chrome', act('open', b.profile_dir, 'Opened')),
        i > 0 ? btn('Make primary', act('primary', b.profile_dir, 'Primary')) : null,
        many ? btn('Remove', act('remove', b.profile_dir, 'Removed')) : null,
        i === 0 ? btn(many ? 'Clear all' : 'Clear', act('clear', null, 'Cleared'), '.bad') : null));
  }) : [card('No browser set', '', 'Choose a Chrome profile below. Agents in this tab use only the browsers you choose here.', 'approval')];
  const note = bound.length ? h('div.mnote', {}, many
    ? 'Agents in this tab use only these browsers: the primary one unless the task is about another, and they ask you when unclear.'
    : 'Agents in this tab use only this browser.') : null;

  const qProf = (ui.q || '').trim().toLowerCase();
  const matchesProf = (p) => !qProf || [p.name, p.profile_dir, emailOf(p), p.extension].filter(Boolean).join(' ').toLowerCase().includes(qProf);
  const hasExt = (p) => p.bound || p.state === 'on' || (p.extension && p.extension !== 'not found' && p.extension !== 'not installed');
  const shownProfs = profiles.filter((p) => matchesProf(p) && (ui.showAll || qProf || hasExt(p)));
  const hiddenCount = !ui.showAll && !qProf ? profiles.filter((p) => !hasExt(p)).length : 0;
  const profRows = shownProfs.map((p) => {
    const st = p.state === 'on' ? 'ready' : 'approval';
    const tag = p.primary ? (many ? 'this tab · primary' : 'this tab') : p.bound ? 'this tab' : '';
    return h('div.lrow', {},
      h('div.ct', {}, h('span.dot.' + st), h('b', {}, p.name || p.profile_dir), tag ? h('span.cs', {}, tag) : null),
      h('div.cs', {}, [emailOf(p), 'extension ' + (p.extension || 'not found')].filter(Boolean).join(' · ')),
      p.bound ? null : h('div.acts', {},
        btn('Use for this tab', act('set', p.profile_dir, 'Chosen')),
        bound.length ? btn('Also use', act('add', p.profile_dir, 'Added')) : null));
  });
  const profFilterEl = profiles.length > 6 ? h('input.prof-q', {
    type: 'search',
    placeholder: 'Filter ' + profiles.length + ' Chrome profiles…',
    value: ui.q || '',
    oninput: (e) => {
      ui.q = e.target.value;
      const pos = e.target.selectionStart;
      paint(v);
      const next = document.querySelector('#tabpanel .prof-q, #sheet .prof-q');
      if (next) { next.focus(); try { next.setSelectionRange(pos, pos); } catch {} }
    },
  }) : null;
  const profToggle = hiddenCount > 0
    ? h('button.btn.sm.prof-more', { type: 'button', onclick: () => { ui.showAll = true; paint(v); } }, 'Show ' + hiddenCount + ' profiles without extension ›')
    : (ui.showAll && !qProf && profiles.some((p) => !hasExt(p))
      ? h('button.btn.sm.prof-more', { type: 'button', onclick: () => { ui.showAll = false; paint(v); } }, 'Hide profiles without extension')
      : null);

  const pick = (b) => {
    const s = h('select.inl', { 'aria-label': 'Which Chrome profile is this browser', onchange: () => s.value && link(b, s.value)() },
      h('option', { value: '' }, b.profile_dir ? 'This is another…' : 'This is…'),
      ...profiles.filter((p) => p.profile_dir !== b.profile_dir).map((p) => h('option', { value: p.profile_dir }, 'This is ' + (p.name || p.profile_dir))));
    return s;
  };
  const browserRow = (b) => {
    const known = !!b.profile_dir;
    const dot = b.unresponsive ? 'error' : !known ? 'approval' : b.version_skew ? 'approval' : 'ready';
    const right = known ? pname(b.profile_dir) + (b.this_tab ? ' · this tab' : '') : 'unmatched';
    const why = known ? 'Chrome profile ' + pname(b.profile_dir) + ' (' + (HOW[b.match] || b.match) + ')'
      : b.match === 'ambiguous' ? 'Its name fits more than one profile: pick which it is.' : 'bsk cannot tell which Chrome profile this is yet: pick This is… to link it.';
    const title = b.label ? b.label : (b.instance_id ? 'Unnamed browser (' + b.instance_id + ')' : (b.browser || 'Browser'));
    return h('div.lrow', {},
      h('div.ct', {}, h('span.dot.' + dot), h('b', {}, title), h('span.cs', {}, right)),
      h('div.cs', {}, [why, [b.browser, b.browser_version].filter(Boolean).join(' '), b.sessions != null && b.sessions + ' sessions',
        b.connected_at_ms && 'connected ' + ago(b.connected_at_ms), b.version_skew && 'version mismatch', b.unresponsive && 'not responding'].filter(Boolean).join(' · ')),
      (b.label || b.instance_id) ? h('div.acts', {}, pick(b), b.match === 'linked' ? btn('Unlink', link(b, null)) : null) : null);
  };
  const d = v.daemon || {};
  const up = d.state === 'running';
  const doc = v.doctor?.problems || [];
  const permCard = !profiles.length && v.chrome_profiles_error ? [
    h('div.lrow', {},
      h('div.ct', {}, h('span.dot.approval'), h('b', {}, 'Allow Chrome profile access')),
      h('div.cs', {}, 'Let GodTerm read your Chrome profile names on this Mac so you can pick a profile per tab.'),
      h('div.acts', {},
        btn('Allow access', async () => {
          await act('allow_access', null, 'Check your Mac for the permission prompt')();
          for (const ms of [1800, 4500]) {
            setTimeout(async () => {
              const n = await tool('tab_browser', { tab: t.id, op: 'view' });
              if (n.ok !== false) paint(n.result || n);
            }, ms);
          }
        }, '.pri'),
        btn('Privacy Settings', act('privacy_settings', null, 'Opened Privacy & Security')),
        btn('Check again', act('refresh', null, 'Checked')))),
  ] : [];

  const bskActive = bound.length > 0;
  const bskReady = bound.some((b) => b.state === 'ready' && (b.browsers || []).length > 0);
  const bskNames = bound.map((b) => b.name || b.profile_dir).join(', ');
  const bskTag = !bskActive ? 'not bound' : bskReady ? 'active' : 'needs link';
  const ebvOn = ebvAvailable();
  const ebvVis = ebvOn && ebvShown(t.id);
  const provRows = [
    h('div.lrow', {},
      h('div.ct', {}, h('span.dot.' + (bskReady ? 'ready' : bskActive ? 'approval' : 'dim')), h('b', {}, 'BrowserSkill (bsk)'), h('span.cs', {}, bskTag)),
      h('div.cs', {}, (bskActive ? 'Bound: ' + bskNames + ' · ' : '') + 'Real Chrome with your signed-in accounts (Gmail, X, dashboards).')),
    h('div.lrow', {},
      h('div.ct', {}, h('span.dot.' + (ebvOn ? 'ready' : 'dim')), h('b', {}, 'Embedded browser'), h('span.cs', {}, ebvOn ? (ebvVis ? 'shown' : 'hidden') : 'off')),
      h('div.cs', {}, 'Isolated throwaway Chrome beside the terminal for localhost, dev servers & public pages (no logins).'),
      ebvOn ? h('div.acts', {}, btn(ebvVis ? 'Hide' : 'Show', () => { toggleEbv(t.id); paint(v); })) : null),
  ];

  return [[h('div.gl', {}, 'Browser providers'), h('div.list', {}, provRows), h('div.gl', {}, 'This tab (BrowserSkill)'), h('div.list', {}, mine), note].filter(Boolean), [
    ...group('Not matched to a profile', unmatched.map(browserRow)),
    unmatched.length ? h('div.mnote', {}, 'The extension\'s Browser name is free text, so GodTerm cannot always tell which profile a browser is. Pick This is… (or click Link above) to remember it.') : null,
    ...group('Connected browsers', matched.map(browserRow)),
    browsers.length ? null : h('div.mnote', {}, 'No browser is connected. Turn on the local connection in the extension popup.'),
    profiles.length || permCard.length ? h('div.gl', {}, 'Chrome profiles') : null,
    profFilterEl,
    profRows.length ? h('div.list', {}, profRows) : (permCard.length ? h('div.list', {}, permCard) : (qProf ? h('div.mnote', {}, 'No Chrome profile matches "' + ui.q + '".') : null)),
    profToggle,
    !profiles.length && !v.chrome_profiles_error ? h('div.mnote', {}, 'No Chrome profiles found. Is Chrome installed and used once?') : null,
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
  const back = () => closeSheet();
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

let ntStyled = false;
function ensureNtStyle() {
  if (ntStyled) return;
  ntStyled = true;
  document.head.append(h('style', {}, `
.nt-wrap{display:flex;flex-direction:column;gap:14px}
.nt-sec{display:flex;flex-direction:column;gap:8px}
.nt-shead{display:flex;align-items:center;justify-content:space-between;gap:8px}
.nt-slbl{font-size:11.5px;font-weight:650;letter-spacing:.04em;text-transform:uppercase;color:var(--dim)}
.nt-link{border:0;background:color-mix(in srgb,var(--accent) 12%,transparent);color:var(--accent);font-size:12px;font-weight:600;padding:5px 10px;border-radius:999px;cursor:pointer;display:inline-flex;align-items:center;gap:5px;transition:background .14s}
.nt-link:hover{background:color-mix(in srgb,var(--accent) 20%,transparent)}
.nt-pstrip{display:grid;grid-template-columns:repeat(auto-fill,minmax(130px,1fr));gap:7px}
.nt-pcard{display:flex;align-items:center;gap:9px;padding:9px 11px;border-radius:11px;border:1px solid color-mix(in srgb,var(--line) 65%,transparent);background:color-mix(in srgb,var(--bg) 68%,var(--panel));color:var(--text);text-align:left;cursor:pointer;transition:background .14s,border-color .14s}
.nt-pcard:hover{background:color-mix(in srgb,var(--hc) 8%,var(--panel2))}
.nt-pcard.on{background:color-mix(in srgb,var(--hc) 16%,var(--panel2));border-color:color-mix(in srgb,var(--hc) 52%,var(--line))}
.nt-pcard.empty{opacity:.68}
.nt-pic{width:28px;height:28px;border-radius:8px;display:grid;place-items:center;background:color-mix(in srgb,var(--hc) 16%,var(--panel2));color:var(--hc);flex:none}
.nt-pic svg{width:15px;height:15px;fill:currentColor;stroke:none}
.nt-ptxt{display:flex;flex-direction:column;min-width:0;gap:1px}
.nt-ptxt b{font-size:13px;font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.nt-ptxt small{font-size:11px;color:var(--dim);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.nt-alist{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,240px),1fr));gap:7px}
.nt-acard{display:flex;align-items:center;justify-content:space-between;gap:10px;padding:10px 12px;border-radius:11px;border:1px solid color-mix(in srgb,var(--line) 60%,transparent);background:color-mix(in srgb,var(--bg) 65%,var(--panel));color:var(--text);text-align:left;cursor:pointer;transition:background .14s,border-color .14s}
.nt-acard:hover:not(.off){background:var(--panel2)}
.nt-acard.on{background:color-mix(in srgb,var(--accent) 13%,var(--panel2));border-color:color-mix(in srgb,var(--accent) 52%,var(--line))}
.nt-acard.off{opacity:.58;cursor:default}
.nt-amain{display:flex;flex-direction:column;min-width:0;gap:2px}
.nt-amain b{font-size:13.5px;font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.nt-amain small{font-size:11.5px;color:var(--dim);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.nt-art{display:flex;flex-direction:column;align-items:flex-end;gap:4px;flex:none}
.nt-apct{font-size:11.5px;font-variant-numeric:tabular-nums;color:var(--dim);font-weight:600}
.nt-acard.on .nt-apct{color:var(--accent)}
.nt-grid2{display:grid;grid-template-columns:repeat(auto-fit,minmax(210px,1fr));gap:10px}
`));
}

export function newTabSheet(presetHarness = null, presetDir = null) {
  ensureNtStyle();
  const PROV_ORDER = ['claude', 'qwen', 'grok', 'antigravity', 'cursor', 'codex', 'opencode'];
  const usable = (a) => a.available !== false && a.logged_in !== false;
  const lastAcctId = store.get('newtab.acct', null);
  const initialAcct = (presetHarness ? S.accounts.find((a) => (a.harness || 'claude') === presetHarness && usable(a)) : null)
    || S.accounts.find((a) => a.account === lastAcctId && usable(a))
    || S.accounts.find(usable)
    || S.accounts[0];

  let curProv = presetHarness || initialAcct?.harness || 'claude';
  let selAcct = initialAcct?.account ?? null;
  let qwenCtl = null;
  let qwenReady = false;
  let qwenHarness = activeQwenHarness();

  const pickBestForProv = (prov) => {
    const list = S.accounts.filter((a) => (a.harness || 'claude') === prov);
    const live = list.filter(usable).sort((a, b) => {
      const sa = a.quota_forecast?.headroom_score ?? a.effective_left_pct ?? a.five_hour_left_pct ?? 50;
      const sb = b.quota_forecast?.headroom_score ?? b.effective_left_pct ?? b.five_hour_left_pct ?? 50;
      return sb - sa;
    });
    return (live[0] || list[0])?.account ?? null;
  };
  if (curProv !== 'qwen' && (selAcct == null || (S.accounts.find((a) => a.account === selAcct)?.harness || 'claude') !== curProv)) {
    selAcct = pickBestForProv(curProv);
  }

  const openManageProviders = (prov = null) => {
    closeSheet();
    import('./accounts.js').then((m) => m.accountsSheet(prov));
  };

  const provBox = h('div.nt-pstrip');
  const acctSec = h('div.nt-sec');
  const acctBox = h('div.nt-alist');
  const qwenBox = h('div.qw-nt-host', { hidden: true });
  const addProvBtn = h('button.nt-link', { type: 'button', style: 'background:transparent;padding:2px 6px', onclick: () => openManageProviders(curProv) });
  let submitBtn = null;

  const syncSubmit = () => {
    if (!submitBtn) return;
    if (curProv === 'qwen') {
      submitBtn.disabled = !qwenReady;
      submitBtn.textContent = `Open Qwen4 (${qwenPillMeta(qwenHarness).label})`;
    } else {
      submitBtn.disabled = selAcct == null || !usable(S.accounts.find((a) => a.account === selAcct) || {});
      submitBtn.textContent = 'Open tab';
    }
  };

  const paintPicker = () => {
    addProvBtn.textContent = `+ Add ${HARNESS[curProv] || curProv} account`;
    const sortedProvs = [...PROV_ORDER].sort((a, b) => {
      const ca = a === 'qwen' || S.accounts.some((x) => (x.harness || 'claude') === a) ? 0 : 1;
      const cb = b === 'qwen' || S.accounts.some((x) => (x.harness || 'claude') === b) ? 0 : 1;
      return ca - cb || PROV_ORDER.indexOf(a) - PROV_ORDER.indexOf(b);
    });
    provBox.replaceChildren(...sortedProvs.map((id) => {
      const list = S.accounts.filter((a) => (a.harness || 'claude') === id);
      const rdy = list.filter(usable).length;
      const hc = HCOLOR[id] || '#9d9a92';
      const isQwen = id === 'qwen';
      const sub = isQwen
        ? `Local · ${qwenPillMeta(qwenHarness).label}`
        : !list.length ? '+ Set up' : rdy ? `${rdy} ready` : `${list.length} signed out`;
      return h('button.nt-pcard' + (id === curProv ? '.on' : '') + (!isQwen && !list.length ? '.empty' : ''), {
        type: 'button',
        style: `--hc:${hc}`,
        onclick: () => {
          if (!isQwen && !list.length) return openManageProviders(id);
          curProv = id;
          if (!isQwen) selAcct = pickBestForProv(id);
          paintPicker();
        },
      },
      h('span.nt-pic', { html: hlogo(id) }),
      h('span.nt-ptxt', {},
        h('b', { style: 'display:inline-flex;align-items:center;gap:5px' }, HARNESS[id] || id, isQwen ? h('span', { html: qwenPillHtml(qwenHarness, 'nt-qpill') }) : null),
        h('small', {}, sub)));
    }));

    if (curProv === 'qwen') {
      acctSec.hidden = true;
      qwenBox.hidden = false;
      if (!qwenCtl) {
        qwenCtl = renderQwen4Panel({
          container: qwenBox,
          initialHarness: qwenHarness,
          onHarnessChange: (nh) => { qwenHarness = nh; paintPicker(); },
          onReadyChange: ({ ready, harness }) => {
            qwenReady = ready;
            qwenHarness = harness;
            syncSubmit();
          },
          compact: true,
        });
      }
      syncSubmit();
      return;
    }

    acctSec.hidden = false;
    qwenBox.hidden = true;
    const list = S.accounts.filter((a) => (a.harness || 'claude') === curProv);
    if (!list.length) {
      acctBox.replaceChildren(h('div.lrow', {},
        h('div.cs', {}, `No ${HARNESS[curProv] || curProv} accounts configured yet.`),
        h('div.acts', {}, h('button.btn.sm.pri', { type: 'button', onclick: () => openManageProviders(curProv) }, `+ Add ${HARNESS[curProv] || curProv} account`))));
    } else {
      acctBox.replaceChildren(...list.map((a) => {
        const ok = usable(a);
        const on = ok && a.account === selAcct;
        const left = a.effective_left_pct ?? a.five_hour_left_pct;
        const fc = a.quota_forecast || null;
        const etaNote = fc?.eta_minutes != null && fc.eta_minutes > 0 && fc.eta_minutes <= 90 ? ` · ~${fc.eta_minutes}m left` : '';
        const recBadge = ok && a.recommended && list.filter(usable).length > 1 ? h('span.nt-rec', { title: `Best predicted headroom (score ${fc?.headroom_score ?? left ?? ''})` }, 'Best') : null;
        const sub = (accountSub(a) || (a.logged_in === false || a.auth_expired ? 'Signed out' : a.available === false ? 'Out of quota' : 'Ready')) + etaNote;
        return h('div.nt-acard' + (on ? '.on' : '') + (!ok ? '.off' : ''), {
          role: ok ? 'button' : undefined,
          tabindex: ok ? 0 : -1,
          onclick: () => { if (!ok) return; selAcct = a.account; paintPicker(); },
          onkeydown: (e) => { if (ok && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); selAcct = a.account; paintPicker(); } },
        },
        h('div.nt-amain', {}, h('b', {}, accountTitle(a), recBadge), h('small', {}, sub)),
        h('div.nt-art', {},
          !ok
            ? h('button.btn.sm', { type: 'button', onclick: (e) => { e.stopPropagation(); openManageProviders(curProv); } }, a.logged_in === false ? 'Sign in' : 'Manage')
            : h('span.nt-apct', {}, left != null ? `${left}% left` : 'Ready')));
      }));
    }
    syncSubmit();
  };

  const dl = h('datalist', { id: 'folders' }, [...new Set(S.tabs.map((t) => t.folder).filter(Boolean))].map((f) => h('option', { value: f })));
  const dir = h('input', { type: 'text', value: presetDir || '', placeholder: '~/project or pick a recent folder below', list: 'folders', autocapitalize: 'off', spellcheck: 'false' });
  const name = h('input', { type: 'text', placeholder: 'Optional tab title (or new folder name)' });
  const wtCheck = h('input', { type: 'checkbox' });
  const wtBranch = h('input', { type: 'text', placeholder: 'Branch name (optional, e.g. feat/auth)', hidden: true, autocapitalize: 'off', spellcheck: 'false' });
  wtCheck.onchange = () => { wtBranch.hidden = !wtCheck.checked; if (wtCheck.checked) wtBranch.focus(); };
  const wtRow = h('div.nt-wt', {},
    h('label.nt-wt-lbl', { title: 'Create an isolated git worktree beside the repo so parallel agents never collide on files' },
      wtCheck, h('span', {}, 'Isolated git worktree'), h('small', {}, 'parallel branch, zero file conflicts')),
    wtBranch);
  const prompt = h('textarea.f', { rows: 3, placeholder: 'Optional first prompt to start working right away (Cmd+Enter to launch)' });

  const count = new Map();
  for (const t of S.tabs) if (t.folder) count.set(t.folder, (count.get(t.folder) || 0) + 1);
  const lastDir = store.get('newtab.dir', null);
  const recent = [...count.keys()].sort((a, b) => (b === lastDir) - (a === lastDir) || count.get(b) - count.get(a)).slice(0, 8);
  const chips = recent.length ? h('div.chips.dirs', {}, recent.map((f) => h('button.chip', { type: 'button', title: f, onclick: () => {
    dir.value = dir.value === f ? '' : f;
    for (const c of chips.children) c.classList.toggle('on', c.title === dir.value);
  } }, f.replace(/\/+$/, '').split('/').pop() || f))) : null;

  const go = async () => {
    if (curProv === 'qwen') {
      if (!qwenReady) return toast('Complete Qwen4 setup or start the server first', 'warn');
      if (dir.value.trim()) store.set('newtab.dir', dir.value.trim());
      const qh = qwenCtl ? qwenCtl.getHarness() : qwenHarness;
      closeSheet();
      await launchQwen4Tab({
        harness: qh,
        dir: dir.value,
        name: name.value,
        prompt: prompt.value,
        worktree: wtCheck.checked,
        worktree_branch: wtBranch.value,
      });
      return;
    }
    if (selAcct == null) return toast('Choose a signed-in account first', 'warn');
    store.set('newtab.acct', +selAcct);
    if (dir.value.trim()) store.set('newtab.dir', dir.value.trim());
    const args = { account: +selAcct };
    if (dir.value.trim()) args.dir = dir.value.trim();
    if (name.value.trim()) args.name = name.value.trim();
    if (wtCheck.checked) {
      args.worktree = true;
      if (wtBranch.value.trim()) args.worktree_branch = wtBranch.value.trim();
    }
    if (prompt.value.trim()) args.prompt = prompt.value.trim();
    closeSheet();
    toast('Opening tab...', 'info');
    const r = await run('open_tab', args, 'Tab opened');
    const id = r?.result?.tab || r?.result?.tab_id || r?.result?.tabs?.[0];
    if (id) setTimeout(() => panes.show(idOf(id)), 300);
  };

  prompt.addEventListener('keydown', (e) => { if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) { e.preventDefault(); go(); } });
  dir.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); go(); } });
  name.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); go(); } });

  submitBtn = h('button.btn.pri', { type: 'button', onclick: go }, 'Open tab');
  acctSec.append(
    h('div.nt-shead', {},
      h('span.nt-slbl', {}, 'Account'),
      addProvBtn),
    acctBox);
  paintPicker();

  const form = h('div.newtab.nt-wrap', {},
    h('div.nt-sec', {},
      h('div.nt-shead', {},
        h('span.nt-slbl', {}, 'Provider'),
        h('button.nt-link', { type: 'button', onclick: () => openManageProviders(null) }, 'Manage providers & accounts ›')),
      provBox),
    acctSec,
    qwenBox,
    h('div.nt-grid2', {},
      field('Project folder', dir),
      field('Tab name (optional)', name)),
    chips,
    wtRow,
    dl,
    field('First prompt (optional)', prompt),
    h('div.acts', {}, h('button.btn', { type: 'button', onclick: closeSheet }, 'Cancel'), submitBtn));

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
  for (const [m, l] of [['new', 'New session'], ['old', 'Resume existing']]) modes.append(h('button', { type: 'button', 'data-m': m, 'aria-pressed': String(m === 'new'), onclick: () => mode(m) }, l));
  openSheet({ kind: 'newtab', tall: true, wide: true, onClose: () => qwenCtl?.destroy?.() }, title('New tab'), modes, form, existing);
}

function paceInfo(b) {
  if (b.left_pct == null || b.elapsed_pct == null || b.reset_passed) return null;
  const elapsed = Math.max(0, Math.min(100, b.elapsed_pct));
  const used = Math.max(0, Math.min(100, b.used_pct ?? (100 - b.left_pct)));
  const tickLeft = Math.max(2, Math.min(98, 100 - elapsed));
  let proj = null;
  if (elapsed >= 6 && used >= 2) {
    proj = Math.min(999, Math.round((used / elapsed) * 100));
  }
  return { tickLeft, proj, hot: proj != null && proj >= 100 };
}

function usageHero(accounts) {
  if (accounts.length < 2) return null;
  const ready = accounts.filter((a) => a.available !== false && a.logged_in !== false).length;
  const pooled = accounts.reduce((sum, a) => {
    const l = a.effective_left_pct ?? a.five_hour_left_pct;
    return sum + (l != null ? Math.max(0, Math.min(100, l)) : 0);
  }, 0);
  const measured = accounts.filter((a) => (a.effective_left_pct ?? a.five_hour_left_pct) != null).length;
  const providers = new Set(accounts.map((a) => a.harness || 'claude')).size;
  const busy = (S.tabs || []).filter((t) => t.state === 'working' || t.busy).length;
  return h('div.u-hero', {},
    h('div.u-stat', {}, h('b', {}, `${ready}/${accounts.length}`), h('span', {}, 'accounts ready')),
    measured ? h('div.u-stat', {}, h('b', {}, `${Math.round(pooled)}%`), h('span', {}, 'pooled headroom')) : null,
    h('div.u-stat', {}, h('b', {}, `${providers}`), h('span', {}, providers === 1 ? 'provider' : 'providers')),
    h('div.u-stat', {}, h('b', {}, `${busy}`), h('span', {}, 'working now')));
}

export function usageCards(only) {
  const list = S.accounts.filter((a) => !only || only(a));
  const cards = [];
  if (!only) {
    const hero = usageHero(list);
    if (hero) cards.push(hero);
  }
  for (const a of list) {
    const buckets = a.buckets?.length ? a.buckets : [
      a.five_hour_left_pct != null && { bucket: '5 hour', left_pct: a.five_hour_left_pct },
      a.week_left_pct != null && { bucket: 'week', left_pct: a.week_left_pct }].filter(Boolean);
    cards.push(h('div.lrow.u-card', {},
      h('div.ct', {},
        h('b.u-name', {}, h('span', { html: hbadge(a.harness || 'claude') }), accountTitle(a)),
        h('span.cs', {}, [accountSub(a), HARNESS[a.harness] || a.harness, `${a.tabs ?? 0} ${(a.tabs ?? 0) === 1 ? 'tab' : 'tabs'}`, a.assistant_runs_here && 'assistant', (a.logged_in === false || a.auth_expired) && 'logged out'].filter(Boolean).join(' · '))),
      buckets.map((b) => {
        const pace = paceInfo(b);
        const left = Math.max(0, Math.min(100, b.left_pct ?? 0));
        const tip = pace ? `Pace tick marks target remaining quota (${Math.round(pace.tickLeft)}%) for even burn across this window` : '';
        return h('div.bar-wrap', {},
          h('div.bar', {},
            h('span.bn', {}, b.bucket),
            h('span.bt', { title: tip, html: `<i class="${pctClass(b.left_pct)}" style="width:${left}%"></i>${pace ? `<em class="pace-tick${pace.hot ? ' hot' : ''}" style="left:${pace.tickLeft.toFixed(1)}%"></em>` : ''}` }),
            h('span.bv', {}, `${b.left_pct ?? '?'}%${b.resets_at ? ' · ' + b.resets_at.replace(/^\w+ /, '') : ''}`)),
          pace?.proj != null ? h('div.pace-row', {},
            h('span.pace-pill' + (pace.hot ? '.hot' : ''), {}, `on pace for ${pace.proj}%`),
            h('span.pace-sub', {}, `${Math.round(b.elapsed_pct)}% through window`)) : null);
      }),
      a.usage_error && !(a.logged_in === false && /logged/i.test(a.usage_error)) ? h('div.cs', {}, words(a.usage_error)) : null,
      a.next_reset_that_unblocks ? h('div.cs', {}, 'Unblocks ' + a.next_reset_that_unblocks) : null));
  }
  return cards;
}

export function closedCards() {
  return (S.closed || []).map((c) => h('div.lrow', {}, h('div.ct', {}, h('b', {}, c.tab), h('span.cs', {}, c.account || '')),
    h('div.cs', { style: 'overflow-wrap:anywhere' }, String(c.cwd || '').replace(/^\/Users\/[^/]+/, '~')),
    h('div.acts', {}, h('button.btn.sm', { onclick: () => run('reopen_closed', { index: c.index }, 'Reopening') }, 'Reopen'))));
}

const BY = { web: 'from the web app', user: 'by you', assistant: 'by the assistant' };
export function archivedCards() {
  return (S.archived?.recent || []).map((a) => h('div.lrow', {}, h('div.ct', {}, h('b', {}, a.name), h('span.cs', {}, [tabAccountTitle(a), a.archived && [a.archived, BY[a.by] || (a.by ? 'by ' + a.by : '')].filter(Boolean).join(' ')].filter(Boolean).join(' · '))),
    h('div.cs', {}, a.folder || ''),
    h('div.acts', {}, h('button.btn.sm', { onclick: () => run('restore_archived', { id: a.id }, 'Restoring') }, 'Restore'))));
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

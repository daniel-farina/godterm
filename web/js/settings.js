import { h, emit, toast, store, icon, isDesk, isTouch, hscroll } from './util.js';
import { tool, send } from './conn.js';
import { S } from './state.js';
import { openSheet, closeSheet, sheetKind } from './sheet.js';
import { panes, prefFont, fitOn, deskFit } from './term.js';
import { keybarPref, applyKeybar } from './keybar.js';
import { install, standalone, ios, safari } from './install.js';
import { debugOn, setDebug, report } from './debuglog.js';
import { pushCard } from './push.js';
import { run, jobRows, loopRows, updateSheet } from './manage.js';
import { ttsBox, voicePick, setMode, openVoiceSheet } from './voice.js';
import { gitcfgSection } from './gitcfg.js';
import { syncSection } from './syncui.js';
import { remoteSection } from './remoteui.js';
import { themesPanel } from './themes_ui.js';
import { assistantEngineCard } from './assistant_ui.js';

const GROUPS = [
  ['Workspace', [
    ['themes', 'Themes', 'color', 'Curated dark & light color palettes with instant live preview.'],
    ['browser', 'This device', 'desktop', 'Window fitting, notifications, shortcuts & local diagnostics.'],
    ['terminal', 'Terminal & Layout', 'squareterminal', 'GPU rendering, pane layout, tab bars & memory profile.'],
  ]],
  ['Agents & Voice', [
    ['accounts', 'Accounts & Usage', 'users', 'Provider sign-ins, live usage headroom & long-lived tokens.'],
    ['local_mlx', 'Local MLX / oMLX', 'model', 'Qwen4 local inference, Looped Depth (T=2/T=3), LoopCD, MTP, TurboQuant KV & Memory Guard.'],
    ['assistant', 'Assistant', 'chat', 'Orchestrator provider, voice alerts & behavior instructions.'],
    ['voice', 'Voice & Audio', 'mic', 'Push-to-talk, wake word, speech engine & microphone test.'],
    ['jobs', 'Jobs & Loops', 'loops', 'Recurring scheduled cron jobs & autonomous agent loops.'],
  ]],
  ['Cloud & Access', [
    ['github', 'GitHub & Repos', 'branch', 'GitHub CLI accounts & repository owner bindings.'],
    ['sync', 'Sync', 'reload', 'Private GitHub state backup & cross-Mac session sync.'],
    ['web', 'Web & Browser', 'globe', 'Web server port, embedded browser & Glowline status bar.'],
    ['remote', 'Remote Login', 'key', 'Passkey authentication & Tailscale remote access.'],
  ]],
  ['System', [
    ['general', 'General', 'tune', 'Default permissions, quota failover & startup behavior.'],
    ['about', 'About', 'check', 'GodTerm version, data directory & software updates.'],
  ]],
];

const SECTIONS = GROUPS.flatMap(([, items]) => items);

function sectionOf(s, from) {
  const k = s.key || '';
  if (k.startsWith('web.') || k.startsWith('glowline.')) return 'web';
  if (k.startsWith('voice.') || /voice/i.test(from)) return 'voice';
  if (k.startsWith('assistant.') || from === 'Assistant') return 'assistant';
  if (k.startsWith('jobs.') || k.startsWith('loops.')) return 'jobs';
  if (from === 'Accounts') return 'accounts';
  if (from === 'Layout' || from === 'Memory') return 'terminal';
  return 'general';
}

const row = (label, help, control, q = '') => h('label.li.st', { 'data-q': (label + ' ' + help + ' ' + q).toLowerCase() },
  h('span.stl', {}, h('span', {}, label), help ? h('small', {}, help) : null), control);
const check = (on, fn) => { const c = h('input.st-sw', { type: 'checkbox', checked: !!on }); c.onchange = () => fn(c.checked); return c; };
const select = (opts, cur, fn, aria) => { const s = h('select.inl', { 'aria-label': aria }, opts.map(([v, l]) => h('option', { value: v, selected: String(cur) === String(v) }, l))); s.onchange = () => fn(s.value); return s; };
const btn = (label, fn, cls = '') => h('button.btn.sm' + cls, { type: 'button', onclick: (e) => { e.preventDefault(); fn(); } }, label);

function godRow(s) {
  const k = s.kind;
  const v = String(s.value ?? '');
  const args = (value) => (s.account ? { key: s.key, value, account: s.account } : { key: s.key, value });

  const save = (value) => run('set_setting', args(value), `${s.label}: ${value}`, { user_says: `set ${s.label} to ${value}` })
    .then(() => { if (!sheetKind || sheetKind === 'confirm') settingsSheet(lastQ); });
  let input;
  if (k === 'on/off') input = check(/^(on|true|yes)$/i.test(v), (b) => save(b ? 'on' : 'off'));
  else if (k && typeof k === 'object' && k['one of']) {
    const opts = k['one of'].map((o) => (Array.isArray(o) ? o : [o, o]));
    input = select(opts, v, save, s.label);
    if (!opts.some(([o]) => String(o) === v)) input.prepend(h('option', { value: v, selected: true, disabled: true }, v || 'not set'));
  } else if (k && typeof k === 'object' && (k.integer || k.number)) {
    const [min, max] = k.integer || k.number;
    input = h('input.inl', { type: 'number', min, max, step: k.integer ? 1 : 0.05, value: v, onchange: (e) => save(e.target.value) });
  } else if (typeof k === 'string' && k.startsWith('secret')) {
    input = h('span.lh', {}, v || 'not set');
  } else input = h('input.inl', { type: 'text', value: v, onchange: (e) => save(e.target.value) });
  const help = s.help ? String(s.help).split(/(?<=\.)\s/)[0] : '';
  return row(s.label + (s.account ? ` (account ${s.account})` : ''), help, input, s.key);
}

function browserRows(jumpTo) {
  const activeTheme = window.gtTheme?.active?.()?.name || 'Obsidian Sand';
  const font = prefFont();
  const fontCtl = h('span.stepper', {},
    btn('A-', () => { store.set('fontpref', Math.max(8, Math.round(prefFont()) - 1)); emit('layout'); paintFont(); }),
    h('span.fv', {}, String(font)),
    btn('A+', () => { store.set('fontpref', Math.min(30, Math.round(prefFont()) + 1)); emit('layout'); paintFont(); }),
    btn('Reset', () => { store.set('fontpref', null); emit('layout'); paintFont(); }));
  const paintFont = () => { fontCtl.querySelector('.fv').textContent = String(prefFont()); };
  return [
    row('Color theme', `Active: ${activeTheme}`, btn('Browse themes', () => jumpTo('themes')), 'theme dark light appearance palette'),
    row('Text size', 'Terminal font size on this device (px)', fontCtl, 'font zoom'),
    isDesk() ? null : row('Fit text to this screen', 'The tab takes this screen\'s size: zooming rewraps the text', check(fitOn(), (b) => {
      store.set('fitscreen', b);
      if (!b) panes.list.forEach((p) => p.giveBack());
      emit('layout');
    })),
    isDesk() ? row('Fit tabs to this window', 'Active pane sets terminal columns & rows while focused', check(deskFit(), (b) => {
      store.set('deskfit', b);
      if (!b) panes.list.forEach((p) => p.giveBack());
      emit('layout');
    }), 'autofit fit size resize columns rows') : null,
    isTouch() ? row('Key bar', 'Esc, Tab, arrows, Ctrl and Send under the terminal', select([['auto', 'Automatic'], ['always', 'Always'], ['never', 'Never']], keybarPref(), (v) => { store.set('keybar', v); applyKeybar(); }, 'Key bar'), 'keyboard keys hardware ipad') : null,
    isDesk() ? null : row('Return key', 'In a tab: a new line in the prompt (Send submits), or Enter', select([['newline', 'New line'], ['send', 'Send']], store.get('retkey', 'newline'), (v) => store.set('retkey', v), 'Return key')),
    isTouch() ? null : row('Keyboard shortcuts', 'F6 moves between areas, Shift+Esc leaves terminal, ? lists all', btn('Show', () => import('./keys.js').then((m) => m.helpSheet())), 'keys shortcuts f6 focus'),
    row('Debug log', 'Send browser diagnostics to the Mac\'s log', check(debugOn(), setDebug)),
    row('Send a debug report', 'Snapshot current page state (no screenshot)', btn('Send', () => {
      if (!debugOn()) return toast('Turn on Debug log first', 'warn');
      report().then((ok) => toast(ok ? 'Debug report sent' : 'Debug report queued: not connected'));
    })),
    standalone() ? null : ios() && safari() ? row('Add to Home Screen', 'Share → Add to Home Screen for full screen & notifications', btn('How', () => { closeSheet(); install(); }), 'install app')
      : row('Install as an app', 'Standalone window with push notifications', btn('Install', () => { closeSheet(); install(); })),
  ];
}

function voiceRows() {
  const flags = S.mode_flags || {};
  const pick = voicePick();
  const seg = h('span.seg.st-seg', {}, [['off', 'Off'], ['push', 'Push to talk'], ['open', 'Open mic'], ['wake', 'Wake word']].map(([m, l]) =>
    h('button', { type: 'button', 'aria-pressed': String(pick === m), onclick: (e) => { e.preventDefault(); setMode(m); for (const b of seg.children) b.setAttribute('aria-pressed', String(b === e.currentTarget)); } }, l)));
  const p = panes.focused();
  const t = p?.id && S.tabs.find((x) => x.id === p.id);
  return [
    h('div.st-block', { 'data-q': 'voice mode push to talk open mic wake word off' }, h('div.stl', {}, h('span', {}, 'Microphone mode'), h('small', {}, 'Same control as the mic pill in the top bar')), seg),
    row('Direct to focused tab', flags.direct ? `Talking directly to ${flags.direct}` : 'Route speech straight into the focused tab instead of Assistant',
      check(!!flags.direct, (b) => (b ? t ? send({ t: 'voice', direct: t.uid }) : toast('Open a tab first', 'warn') : send({ t: 'voice', direct: false })))),
    row('Microphone test & input method', 'Live input meter, capture engine & diagnostics', btn('Open', () => { closeSheet(); openVoiceSheet(); }), 'microphone worklet recorder'),
    row('Assistant speech voice (this browser)', 'Voice engine used for spoken replies here', h('span'), 'tts kokoro grok say voice'),
    h('div.st-tts', { 'data-q': 'voice replies tts kokoro grok say engine' }, ttsBox()),
  ];
}

function terminalRows() {
  const p = panes.focused();
  const f = S.mode_flags || {};
  return [
    row('WebGL GPU renderer', `Hardware-accelerated terminal canvas (active: ${p?.renderer || 'dom'})`, check(store.get('webgl', true), (b) => {
      store.set('webgl', b);
      toast('Reload to switch the renderer', 'info', { label: 'Reload', fn: () => location.reload() });
    }), 'gpu'),
    row('Browser scrollback', 'Lines of history kept per terminal in this browser', select([[1000, '1,000'], [5000, '5,000'], [10000, '10,000'], [50000, '50,000']], store.get('scrollback', 5000), (v) => {
      store.set('scrollback', +v);
      for (const q of panes.list) q.term.options.scrollback = +v;
    }, 'Scrollback'), 'history lines'),
    p?.id ? row('Lock size to this pane', 'Force the focused tab to use this browser pane\'s dimensions', check(!!p.take, () => p.toggleTake()), 'resize pty') : null,
    row('Memory saver', 'Short history, pause idle background tabs & drop caches', check(!!f.memory_saver, (b) => run('set_mode', { memory_saver: b }, 'Memory saver ' + (b ? 'on' : 'off'))), 'memory saver idle ram'),
    row('Free memory now', 'Pause idle background tabs and flush caches immediately', btn('Free now', () => run('set_mode', { free_memory: true }, 'Freed memory')), 'free memory flush caches'),
  ];
}

function aboutRows() {
  const u = S.update;
  return [
    row('GodTerm version', S.version || '', h('span.lh', {}, 'v' + (S.version || '').replace(/^v/, '')), 'version'),
    S.data_dir ? row('Data directory', `${S.data_dir} · move with: godterm data-path <folder>`, h('span.lh', {}, ''), 'data path') : null,
    row('Web bundle build', String(S.build || 'dev').slice(0, 12), h('span.lh', {}, ''), 'build'),
    row('Current client', `${navigator.userAgent.match(/iPhone|iPad|Android|Macintosh|Windows|Linux/)?.[0] || 'browser'} · ${innerWidth}×${innerHeight} @${devicePixelRatio}x`, h('span.lh', {}, ''), 'device'),
    u?.available ? row(`GodTerm ${u.version || ''} is available`, u.current ? 'Installed: ' + u.current : '', btn('Update details', () => updateSheet(u, `GodTerm ${u.version || ''} is available`), '.pri'), 'update')
      : row('Software updates', 'Automatic release checks', h('span.lh', {}, 'Up to date'), 'update'),
  ];
}

const L = (rows) => { rows = rows.flat().filter(Boolean); return rows.length ? h('div.list', {}, rows) : null; };
const note = (t) => h('div.mnote.st-note', {}, t);
const cardLabel = (t) => h('div.st-sub', {}, t);

const PRIMARY_GENERAL_KEYS = new Set([
  'permission_mode', 'auto_trust', 'show_email', 'usage.failover_pct', 'suggest_move_below', 'app_mode', 'remember_window',
]);

let sheet = null, lastQ = '';
export async function settingsSheet(query = '') {
  const secIds = new Set(SECTIONS.map(([id]) => id));
  let initialSec = null;
  if (typeof query === 'string' && secIds.has(query)) {
    initialSec = query;
    query = '';
  }

  const q = h('input.st-q', { value: typeof query === 'string' ? query : '', type: 'search', placeholder: 'Search settings…', autocomplete: 'off', spellcheck: 'false', enterkeyhint: 'search', 'aria-label': 'Search settings' });
  const secs = {};
  for (const [id, name, ic, desc] of SECTIONS) {
    secs[id] = h('section.st-sec', { id: 'st-' + id, 'data-name': (name + ' ' + desc).toLowerCase() },
      h('div.st-head', {},
        h('div.st-hic', { html: icon(ic) }),
        h('div.st-htxt', {}, h('h3.st-h', {}, name), h('p.st-desc', {}, desc))),
      h('div.st-body'));
  }
  const body = (id) => secs[id].querySelector('.st-body');

  let cur = initialSec || store.get('st-sec', 'themes');
  if (!secs[cur]) cur = 'themes';
  if (initialSec) store.set('st-sec', cur);

  const tabs = {};
  const jumpTo = (id) => {
    if (!secs[id]) return;
    cur = id;
    store.set('st-sec', id);
    if (q.value) { q.value = ''; lastQ = ''; }
    filter();
    sheet?.closest('#sheet-body, .sheet-body')?.scrollTo?.({ top: 0 });
    secs[id].scrollIntoView({ block: 'nearest' });
  };

  const makeAdv = (title) => {
    const list = h('div.list.st-god-adv');
    const d = h('details.st-adv', {}, h('summary', {}, title), list);
    d.addEventListener('toggle', () => { if (!q.value.trim()) d.dataset.userOpen = d.open ? '1' : ''; });
    return [d, list];
  };

  body('themes').append(themesPanel());
  body('browser').append(
    cardLabel('Display & Input'),
    L(browserRows(jumpTo)),
    cardLabel('Notifications'),
    h('div', { 'data-q': 'notifications push alerts' }, pushCard()),
  );

  const voiceGod = h('div.list.st-god');
  body('voice').append(cardLabel('This Browser'), L(voiceRows()), voiceGod);

  const termLayoutGod = h('div.list.st-god-layout');
  const [termMemAdv, termMemList] = makeAdv('Memory & buffer tuning');
  body('terminal').append(
    cardLabel('This Browser'),
    L(terminalRows()),
    termLayoutGod,
    termMemAdv,
  );

  body('assistant').append(
    cardLabel('Provider, Account & Model'),
    assistantEngineCard(),
    h('div.list.st-god'),
  );

  const acctHost = h('div', { 'data-q': 'accounts logins usage quota claude grok antigravity cursor codex opencode token add remove sign in' });
  import('./accounts.js').then((m) => acctHost.replaceChildren(m.accountsPanel()));
  const [acctAdv, acctAdvList] = makeAdv('Advanced per-account settings');
  acctAdvList.classList.add('st-god');
  body('accounts').append(acctHost, acctAdv);

  const jr = jobRows(), lr = loopRows();
  body('jobs').append(
    cardLabel('Scheduled Jobs'),
    jr.length ? L(jr) : note('No scheduled jobs configured yet.'),
    cardLabel('Active Loops'),
    lr.length ? L(lr) : note('No active loops right now.'),
    h('div.list.st-god'),
  );

  const mlxHost = h('div.qw-host', { 'data-q': 'qwen4 local mlx omlx looped depth loopcd mtp turboquant kv ple ssd offload memory guard' });
  let mlxCtl = null;
  body('local_mlx').append(mlxHost);
  import('./qwen4.js').then((m) => {
    if (!mlxHost.isConnected) return;
    mlxCtl = m.renderQwen4Panel({ container: mlxHost, compact: false });
  });

  body('github').append(gitcfgSection());

  const webMainGod = h('div.list.st-god-webmain');
  const webEbvGod = h('div.list.st-god-ebv');
  const routesBox = L([
    row('Per-tab proxy routes', 'Configure HTTP/SOCKS proxies for specific tabs or providers', btn('Manage routes', () => import('./route.js').then((m) => m.routesSheet())), 'proxy routes socks http tunnel'),
  ]);
  body('web').append(webMainGod, routesBox, webEbvGod);

  body('remote').append(remoteSection());

  const genMainGod = h('div.list.st-god-genmain');
  const [genAdv, genAdvList] = makeAdv('Advanced engine settings');
  body('general').append(genMainGod, genAdv);

  body('about').append(L(aboutRows()));
  body('sync').append(syncSection());
  secs.sync.addEventListener('sy-render', () => filter());

  const navItems = [];
  for (const [gname, items] of GROUPS) {
    navItems.push(h('div.st-ncat', {}, gname));
    for (const [id, name, ic] of items) {
      const b = h('button', {
        type: 'button',
        onclick: () => jumpTo(id),
      },
      h('span.st-nic', { html: icon(ic) }),
      h('span.st-nlbl', {}, name),
      h('span.st-n'));
      tabs[id] = b;
      navItems.push(b);
    }
  }
  const nav = h('nav.st-nav', { 'aria-label': 'Settings sections' }, navItems);

  const words = (r) => ((r.dataset.q || '') + ' ' + r.textContent + ' ' + [...r.querySelectorAll('option, [placeholder], [aria-label], [title]')].map((e) => e.textContent + ' ' + (e.placeholder || '') + ' ' + (e.getAttribute('aria-label') || '') + ' ' + (e.title || '')).join(' ')).toLowerCase();
  const filter = () => {
    const t = q.value.trim().toLowerCase();
    sheet?.classList.toggle('st-searching', !!t);
    for (const [id, sec] of Object.entries(secs)) {
      let n = 0;
      if (!t) {
        for (const r of sec.querySelectorAll('[hidden][data-st]')) { r.hidden = false; delete r.dataset.st; }
        for (const d of sec.querySelectorAll('details.st-adv')) d.open = !!d.dataset.userOpen;
        sec.hidden = id !== cur;
      } else {
        const whole = sec.dataset.name.includes(t);
        for (const r of sec.querySelectorAll('[data-stm]')) delete r.dataset.stm;
        for (const r of sec.querySelectorAll('[data-q], .st-body > .list > *, .st-body > .mnote')) {
          const hit = words(r).includes(t);
          if (hit) r.dataset.stm = '1';
          const show = whole || hit || !!r.parentElement?.closest('[data-stm]');
          if (!show) { r.hidden = true; r.dataset.st = '1'; } else if (r.dataset.st) { r.hidden = false; delete r.dataset.st; }
          if (show) n++;
        }
        for (const l of sec.querySelectorAll('.st-body .list')) {
          const empty = ![...l.children].some((c) => !c.hidden);
          if (empty && !l.hidden) { l.hidden = true; l.dataset.st = '1'; } else if (!empty && l.dataset.st) { l.hidden = false; delete l.dataset.st; }
        }
        for (const d of sec.querySelectorAll('details.st-adv')) {
          const hasMatch = [...d.querySelectorAll('[data-q]')].some((c) => !c.hidden);
          d.open = hasMatch;
          if (!hasMatch && !d.hidden) { d.hidden = true; d.dataset.st = '1'; } else if (hasMatch && d.dataset.st) { d.hidden = false; delete d.dataset.st; }
        }
        sec.hidden = !n;
      }
      tabs[id].classList.toggle('on', !t && id === cur);
      tabs[id].classList.toggle('none', !!t && !n);
      tabs[id].querySelector('.st-n').textContent = t && n ? String(n) : '';
    }
    none.hidden = !t || Object.values(secs).some((x) => !x.hidden);
    none.textContent = 'No setting matches "' + q.value.trim() + '"';
  };

  const none = h('div.mnote.st-none', { hidden: true });
  q.addEventListener('input', () => { lastQ = q.value; filter(); });
  lastQ = q.value;
  const head = h('div.sh-title', {}, h('span', {}, 'Settings'),
    h('button.ib', { 'aria-label': 'Close', title: 'Close', onclick: closeSheet, html: icon('x') }));
  sheet = h('div.stg', {}, h('div.st-top', {}, q, nav), h('div.st-main', {}, none, Object.values(secs)));
  hscroll(nav);
  openSheet({ kind: 'settings', tall: true, wide: true, onClose: () => mlxCtl?.destroy?.() }, head, sheet);
  filter();

  const r = await tool('list_settings', {});
  const names = r.result?.sections || r.sections || ['General', 'Layout', 'Accounts', 'Voice and Audio', 'Assistant', 'Memory'];
  const all = await Promise.all(names.map((n) => tool('list_settings', { section: n }).then((x) => [n, x.result?.settings || x.settings || []])));
  if (sheetKind !== 'settings') return;
  const seen = new Set();
  for (const [from, rows] of all) {
    for (const s of rows) {
      const id = (s.key || '') + '/' + (s.account || '');
      if (seen.has(id)) continue;
      seen.add(id);
      const rEl = godRow(s);
      if (s.group) rEl.dataset.grp = s.group;
      else if (from === 'Accounts' && s.label?.includes(':')) rEl.dataset.grp = s.label.split(':')[0].trim();

      const secId = sectionOf(s, from);
      const k = s.key || '';
      if (k === 'assistant.provider' || k === 'assistant.account' || k === 'assistant.model') continue;
      if (secId === 'terminal') {
        if (from === 'Memory') termMemList.append(rEl);
        else termLayoutGod.append(rEl);
      } else if (secId === 'web') {
        if (k.startsWith('web.embedded_browser')) webEbvGod.append(rEl);
        else webMainGod.append(rEl);
      } else if (secId === 'general') {
        if (PRIMARY_GENERAL_KEYS.has(k)) genMainGod.append(rEl);
        else genAdvList.append(rEl);
      } else {
        secs[secId].querySelector('.st-god')?.append(rEl);
      }
    }
  }

  const labelOrRemove = (listEl, title) => {
    const adv = listEl.closest('details.st-adv');
    if (!listEl.children.length) (adv || listEl).remove();
    else {
      groupRows(listEl);
      if (!adv && title) listEl.before(cardLabel(title));
    }
  };

  labelOrRemove(termLayoutGod, 'Pane & Tab Layout (All Devices)');
  labelOrRemove(termMemList, '');
  labelOrRemove(webMainGod, 'Web Server & Status Integrations');
  labelOrRemove(webEbvGod, 'Embedded Browser');
  labelOrRemove(genMainGod, 'Permissions & Quota Failover');
  labelOrRemove(genAdvList, '');
  labelOrRemove(acctAdvList, '');

  for (const g of sheet.querySelectorAll('.st-god')) {
    if (g === acctAdvList) continue;
    labelOrRemove(g, 'GodTerm (All Devices)');
  }

  if (r.error) body('general').append(note('GodTerm\'s settings did not load: ' + r.error));
  filter();
}

function groupRows(list) {
  const rows = [...list.children];
  const groups = [...new Set(rows.map((r) => r.dataset.grp).filter(Boolean))];
  if (groups.length < 2) return;
  const open = store.get('st-grp', {});
  const key = (g) => (list.closest('section')?.id || '') + '/' + g;
  const paint = (head, g) => {
    const o = open[key(g)] ?? g === groups[0];
    head.setAttribute('aria-expanded', String(o));
    for (const r of list.querySelectorAll('[data-grp]')) if (r.dataset.grp === g) r.classList.toggle('grp-closed', !o);
  };
  for (const g of groups) {
    const first = rows.find((r) => r.dataset.grp === g);
    const head = h('button.st-grp', { type: 'button', onclick: () => {
      open[key(g)] = head.getAttribute('aria-expanded') !== 'true';
      store.set('st-grp', open);
      paint(head, g);
    } }, h('span', {}, g), h('span.lc', {}, '›'));
    first.before(head);
    paint(head, g);
  }
}

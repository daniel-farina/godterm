import './debuglog.js';
import { $, h, on, emit, toast, paintIcons, isTouch, isDesk, DESK, store, uidOf, debounce, tcPaint } from './util.js';
import { connect, conn, send, tool } from './conn.js';
import { S, tabById } from './state.js';
import { panes, sharingOf, paintSharingBtn, sharingSheet } from './term.js';
import { toggleShell, shellShown, shellRunning } from './shell.js';
import { initTabs, setTabActions, setTabArchive, tabOrder, renderTabs } from './tabs.js';
import { initKeybar } from './keybar.js';
import { paintAvatar } from './avatar.js';
import { privacyMenuBtn, tabAccountTitle } from './emails.js';
import { initPalette, openPalette } from './palette.js';
import { initChat, setChat, chatOpen, approvalsSheet } from './chat.js';
import { waitWords, needsOk } from './asks.js';
import { initInstall } from './install.js';
import './route.js';

const once = (fn) => { let p = null; return () => (p ||= Promise.resolve(fn())); };
const initKeys = () => { const go = once(() => import('./keys.js').then((m) => m.initKeys())); requestAnimationFrame(() => setTimeout(go, 0)); setTimeout(go, 1500); };
const initPush = () => { const go = once(() => import('./push.js')); on('hello', go); setTimeout(go, 2500); };

const initStatusBar = () => { const go = once(() => import('./statusbar.js').then((m) => m.initStatusBar())); if (isDesk()) go(); else matchMedia(DESK).addEventListener('change', (e) => e.matches && go()); };
const initVoice = () => {
  const go = once(() => import('./voice.js').then((m) => m.initVoice()));
  const want = () => store.get('voice.pick', 'off') !== 'off' || S.voice?.speaker_muted === true;
  on('hello', () => (want() ? go() : setTimeout(go, isDesk() ? 300 : 3000)));
  on('open-voice', go);
  on('msg:voice', go);
  for (const id of ['#b-ptt', '#b-ptt2', '#b-openmic', '#b-voice']) {
    const b = $(id);
    if (!b) continue;

    b.addEventListener('pointerdown', go, { once: true, passive: true });
    const tap = (e) => { if (b.dataset.live) return; if (e.target.closest?.('.ml-sp')) b.dataset.sphit = '1'; e.stopImmediatePropagation(); go().then(() => { b.dataset.live = 1; b.click(); }); };
    b.addEventListener('click', tap, { capture: true, once: true });
  }
  setTimeout(go, 8000);
};

const manage = () => import('./manage.js');
const tabActions = (id, at) => manage().then((m) => m.tabActions(id, at));
const newTabSheet = () => manage().then((m) => m.newTabSheet());
const loopsAllSheet = () => manage().then((m) => m.loopsAllSheet());
const jobsAllSheet = () => manage().then((m) => m.jobsAllSheet());
const sessionsSheet = () => import('./sessions.js').then((m) => m.sessionsSheet());
const appsSheet = () => import('./apps.js').then((m) => m.appsSheet());
const settingsSheet = (at) => import('./settings.js').then((m) => m.settingsSheet(at));
import { closeSheet, sheetOpen, sheetKind } from './sheet.js';

const root = document.documentElement;
paintIcons();
if (isTouch()) document.body.classList.add('touch');
const qs = new URLSearchParams(location.search);
const embedMode = qs.get('embed') || (() => { try { return sessionStorage.getItem('gt.embed') || ''; } catch { return ''; } })();
if (embedMode === 'ios') {
  try { sessionStorage.setItem('gt.embed', 'ios'); } catch {}
  document.body.classList.add('embed-ios');
}
window.__gtShowTab = (id) => {
  const tid = String(id).startsWith('t') ? String(id) : 't' + id;
  if (tabById(tid)) panes.show(tid);
};
window.__gtScrollBottom = () => panes.focused()?.scrollToLatest?.();
window.__gtBrowserLayout = (m) => panes.focused()?.ebv?.setMobileLayout?.(m);
window.__gtToggleShell = () => { const id = panes.focused()?.id; if (id) toggleShell(id); };

let wantTab = qs.get('tab') || '';
if (location.search.includes('t=') || wantTab || qs.has('embed')) history.replaceState(null, '', location.pathname);
if (wantTab) {
  const off = on('state', () => {
    const id = wantTab.startsWith('t') ? wantTab : 't' + wantTab;
    if (tabById(id)) {
      wantTab = '';
      off();
      panes.show(id);
    }
  });
}

const vv = window.visualViewport;

const tallest = {};
const typing = () => { const a = document.activeElement; return !!a && (a.tagName === 'TEXTAREA' || (a.tagName === 'INPUT' && !/^(checkbox|radio|button|file|range)$/.test(a.type)) || a.isContentEditable); };
const se = () => document.scrollingElement || document.documentElement;
function unscroll() {
  if (scrollY || se().scrollTop || document.body.scrollTop) { scrollTo(0, 0); se().scrollTop = 0; document.body.scrollTop = 0; }
}
let lastVp = '';
function viewport() {
  unscroll();
  const hgt = Math.round(vv ? vv.height : innerHeight);

  const top = Math.max(0, Math.round(vv ? vv.offsetTop : 0));
  const k = (innerWidth > hgt + 150 ? 'l' : 'p') + innerWidth;
  tallest[k] = typing() ? Math.max(tallest[k] || 0, hgt) : hgt;
  const key = hgt + ',' + top;
  if (key !== lastVp) {
    lastVp = key;
    root.style.setProperty('--vh', hgt + 'px');
    root.style.setProperty('--vtop', top + 'px');
  }
  const kb = isTouch() && typing() && (hgt < tallest[k] - 120 || (!!vv && vv.height < innerHeight - 100));
  if (kb !== document.body.classList.contains('kb')) { document.body.classList.toggle('kb', kb); emit('layout'); }
}

let follow = 0, followUntil = 0;
function track(ms = 700) {
  followUntil = Math.max(followUntil, performance.now() + ms);
  if (follow) return;
  const step = () => { viewport(); follow = performance.now() < followUntil ? requestAnimationFrame(step) : 0; };
  follow = requestAnimationFrame(step);
}
vv?.addEventListener('resize', () => { viewport(); track(); });
vv?.addEventListener('scroll', () => { viewport(); track(300); });
addEventListener('resize', () => { viewport(); track(); });
addEventListener('focusin', () => { unscroll(); track(); });
addEventListener('focusout', () => track());
addEventListener('scroll', unscroll, { passive: true });
document.body.addEventListener('scroll', unscroll, { passive: true });
viewport();

let pushh = -1;
const pushObs = new ResizeObserver(() => {
  const n = (isDesk() ? ['#under', '#toasts'] : ['#under']).reduce((a, s) => a + ($(s).offsetHeight || 0), 0);
  if (n === pushh) return;
  pushh = n;
  root.style.setProperty('--pushh', n + 'px');
  emit('layout');
});
pushObs.observe($('#toasts'));
pushObs.observe($('#under'));

const chatObs = new ResizeObserver(() => root.style.setProperty('--chath', ($('#composer').offsetHeight + $('#att').offsetHeight) + 'px'));
chatObs.observe($('#composer'));
chatObs.observe($('#att'));

const side = $('#side'), scrim = $('#scrim');

const squeezedSide = () => isDesk() && $('#app').classList.contains('sq-side');
function drawer(open) {
  if (isDesk()) {
    if (open && $('#app').classList.contains('noside')) { $('#app').classList.remove('noside'); store.set('noside', false); squeeze(); }
    if (!squeezedSide()) { $('#app').classList.toggle('noside', !open); store.set('noside', !open); renderTabs(); emit('layout'); return; }
  }
  side.classList.toggle('open', open);
  scrim.classList.toggle('on', open || sheetOpen());
  if (open) renderTabs();
}
$('#b-menu').onclick = () => drawer(isDesk() && !squeezedSide() ? $('#app').classList.contains('noside') : !side.classList.contains('open'));
if (isDesk() && store.get('noside', false)) $('#app').classList.add('noside');

scrim.onclick = () => { if (sheetOpen()) closeSheet(); else drawer(false); };

{
  let g = null;
  const W = () => side.getBoundingClientRect().width;
  $('#app').addEventListener('touchstart', (e) => {
    if (isDesk() || e.touches.length !== 1 || sheetOpen()) return;
    const t = e.touches[0], open = side.classList.contains('open');
    if (!open && t.clientX > 22 + (parseFloat(getComputedStyle(root).getPropertyValue('--sal')) || 0)) return;
    if (open && !side.contains(e.target) && e.target !== scrim) return;

    if (open && e.target.closest('#chips')) return;
    g = { x: t.clientX, y: t.clientY, open, on: false };
    if (!open) e.stopPropagation();
  }, { capture: true, passive: true });
  $('#app').addEventListener('touchmove', (e) => {
    if (!g) return;
    const t = e.touches[0], dx = t.clientX - g.x, dy = t.clientY - g.y;
    if (!g.on) {
      if (Math.abs(dy) > 12 && Math.abs(dy) > Math.abs(dx)) { g = null; return; }
      if (Math.abs(dx) < 10) { if (!g.open) e.stopPropagation(); return; }
      g.on = true;
      side.style.transition = 'none';
    }
    e.stopPropagation();
    if (e.cancelable) e.preventDefault();
    const w = W(), off = g.open ? Math.min(0, dx) : Math.min(0, dx - w);
    side.style.transform = `translateX(${off}px)`;
    scrim.classList.add('on');
    scrim.style.opacity = String(1 + off / w);
    g.dx = dx;
  }, { capture: true, passive: false });
  const end = () => {
    if (!g) return;
    const was = g;
    g = null;
    if (!was.on) return;
    side.style.transition = side.style.transform = scrim.style.opacity = '';
    const w = W();
    drawer(was.open ? was.dx > -w * 0.3 : was.dx > w * 0.3);
  };
  $('#app').addEventListener('touchend', end, { capture: true });
  $('#app').addEventListener('touchcancel', end, { capture: true });
}

{
  const app = $('#app');
  const clamp = (w) => Math.round(Math.max(200, Math.min(innerWidth * 0.5, w)));
  const apply = (w) => { if (w) app.style.setProperty('--sidew', clamp(w) + 'px'); else app.style.removeProperty('--sidew'); };
  const save = () => { store.set('sidew', parseFloat(app.style.getPropertyValue('--sidew')) || null); emit('layout'); };
  apply(store.get('sidew', null));
  const grip = h('div.side-grip', { role: 'separator', tabindex: 0, 'aria-orientation': 'vertical', 'aria-label': 'Resize the tab list', title: 'Drag to resize, double click to reset' });
  side.append(grip);
  let d = null;
  grip.addEventListener('pointerdown', (e) => {
    if (e.button !== 0 || !isDesk()) return;
    e.preventDefault();
    grip.setPointerCapture(e.pointerId);
    d = { x: e.clientX, w: side.getBoundingClientRect().width };
    root.classList.add('side-drag');
  });
  grip.addEventListener('pointermove', (e) => { if (d) apply(d.w + e.clientX - d.x); });
  const end = () => {
    if (!d) return;
    d = null;
    root.classList.remove('side-drag');
    save();
  };
  for (const ev of ['pointerup', 'pointercancel', 'lostpointercapture']) grip.addEventListener(ev, end);
  grip.addEventListener('dblclick', () => { apply(null); save(); });
  const nudge = debounce(save, 300);
  grip.addEventListener('keydown', (e) => {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    e.preventDefault();
    apply(side.getBoundingClientRect().width + (e.key === 'ArrowLeft' ? -16 : 16));
    nudge();
  });

  addEventListener('resize', debounce(() => apply(store.get('sidew', null)), 100));
}

{
  const app = $('#app');
  const chat = $('#chat');
  const clamp = (w) => Math.round(Math.max(280, Math.min(innerWidth * 0.6, w)));
  const apply = (w) => { if (w) app.style.setProperty('--chatw', clamp(w) + 'px'); else app.style.removeProperty('--chatw'); };
  const save = () => { store.set('chatw', parseFloat(app.style.getPropertyValue('--chatw')) || null); emit('layout'); };
  apply(store.get('chatw', null));
  const grip = h('div.side-grip', { role: 'separator', tabindex: 0, 'aria-orientation': 'vertical', 'aria-label': 'Resize the assistant', title: 'Drag to resize, double click to reset' });
  chat.append(grip);
  let d = null;
  grip.addEventListener('pointerdown', (e) => {
    if (e.button !== 0 || !isDesk()) return;
    e.preventDefault();
    grip.setPointerCapture(e.pointerId);
    d = { x: e.clientX, w: chat.getBoundingClientRect().width };
    root.classList.add('side-drag');
  });
  grip.addEventListener('pointermove', (e) => { if (d) apply(d.w - (e.clientX - d.x)); });
  const end = () => {
    if (!d) return;
    d = null;
    root.classList.remove('side-drag');
    save();
  };
  for (const ev of ['pointerup', 'pointercancel', 'lostpointercapture']) grip.addEventListener(ev, end);
  grip.addEventListener('dblclick', () => { apply(null); save(); });
  const nudge = debounce(save, 300);
  grip.addEventListener('keydown', (e) => {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    e.preventDefault();
    apply(chat.getBoundingClientRect().width + (e.key === 'ArrowLeft' ? 16 : -16));
    nudge();
  });
  addEventListener('resize', debounce(() => apply(store.get('chatw', null)), 100));
}

{
  const app = $('#app');
  const panel = $('#tabpanel');
  const clamp = (w) => Math.round(Math.max(300, Math.min(innerWidth * 0.5, w)));
  const apply = (w) => { if (w) app.style.setProperty('--tpw', clamp(w) + 'px'); else app.style.removeProperty('--tpw'); };
  const save = () => { store.set('tpw', parseFloat(app.style.getPropertyValue('--tpw')) || null); emit('layout'); };
  apply(store.get('tpw', null));
  const grip = h('div.side-grip', { role: 'separator', tabindex: 0, 'aria-orientation': 'vertical', 'aria-label': 'Resize the tab panel', title: 'Drag to resize, double click to reset' });
  panel.append(grip);
  let d = null;
  grip.addEventListener('pointerdown', (e) => {
    if (e.button !== 0 || !isDesk()) return;
    e.preventDefault();
    grip.setPointerCapture(e.pointerId);
    d = { x: e.clientX, w: panel.getBoundingClientRect().width };
    root.classList.add('side-drag');
  });
  grip.addEventListener('pointermove', (e) => { if (d) apply(d.w - (e.clientX - d.x)); });
  const end = () => {
    if (!d) return;
    d = null;
    root.classList.remove('side-drag');
    save();
  };
  for (const ev of ['pointerup', 'pointercancel', 'lostpointercapture']) grip.addEventListener(ev, end);
  grip.addEventListener('dblclick', () => { apply(null); save(); });
  const nudge = debounce(save, 300);
  grip.addEventListener('keydown', (e) => {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    e.preventDefault();
    apply(panel.getBoundingClientRect().width + (e.key === 'ArrowLeft' ? 16 : -16));
    nudge();
  });
  addEventListener('resize', debounce(() => apply(store.get('tpw', null)), 100));
}

const MIN_MAIN = 520, MIN_PANEL = 300;
let squeeze = () => {};
{
  const app = $('#app');
  let last = '', wasPanel = false, wasChat = false;

  const px = (v, d) => parseFloat(app.style.getPropertyValue(v)) || parseFloat(getComputedStyle(app).getPropertyValue(v)) || d;
  squeeze = () => {
    const panel = !$('#tabpanel').hidden, chat = chatOpen();
    if (panel && !wasPanel) last = 'panel';
    if (chat && !wasChat) last = 'chat';
    wasPanel = panel; wasChat = chat;
    const cls = { 'sq-side': false, 'sq-panel': false, 'sq-chat': false };
    let tpfit = 0, chfit = 0;
    if (isDesk()) {
      const W = innerWidth;
      const sideW = app.classList.contains('noside') ? 0 : px('--sidew', 280);
      const tp0 = panel ? px('--tpw', 420) : 0, ch0 = chat ? px('--chatw', 380) : 0;

      const shrink = (avail) => {
        let tp = tp0, ch = ch0, over = tp + ch - (avail - MIN_MAIN);
        if (over > 0 && tp) { const d = Math.min(over, Math.max(0, tp - MIN_PANEL)); tp -= d; over -= d; }
        if (over > 0 && ch) { const d = Math.min(over, Math.max(0, ch - MIN_PANEL)); ch -= d; over -= d; }
        return { tp, ch, over };
      };
      let r = shrink(W - sideW);

      cls['sq-side'] = sideW > 0 && r.over > 0;
      if (cls['sq-side']) r = shrink(W);
      let { tp, ch, over } = r;
      if (over > 0 && tp && ch) {
        if (last === 'chat') manage().then((m) => m.setPanel(false)); else setChat(false);
        return;
      }
      if (over > 0) { if (tp) cls['sq-panel'] = true; else cls['sq-chat'] = true; }
      else { tpfit = tp; chfit = ch; }
    }
    if (tpfit) app.style.setProperty('--tpfit', tpfit + 'px'); else app.style.removeProperty('--tpfit');
    if (chfit) app.style.setProperty('--chfit', chfit + 'px'); else app.style.removeProperty('--chfit');
    let changed = false;
    for (const [k, v] of Object.entries(cls)) { if (app.classList.contains(k) !== v) changed = true; app.classList.toggle(k, v); }
    if (isDesk() && !cls['sq-side'] && side.classList.contains('open')) { side.classList.remove('open'); scrim.classList.toggle('on', sheetOpen()); }
    if (changed) renderTabs();
  };
  on('layout', squeeze);
  addEventListener('resize', debounce(squeeze, 120));
}

{
  let g = null, tipT = 0;

  const top = $('#top');
  const tip = h('div', { id: 'swtip', 'aria-live': 'polite', hidden: true });
  document.body.append(tip);
  top.addEventListener('touchstart', (e) => {
    if (isDesk() || e.touches.length !== 1 || panes.n !== 1) { g = null; return; }
    const t = e.touches[0];
    g = { x: t.clientX, y: t.clientY, done: false };
  }, { passive: true });
  top.addEventListener('touchmove', (e) => {
    if (!g || g.done) return;
    const t = e.touches[0], dx = t.clientX - g.x, dy = t.clientY - g.y;
    if (Math.abs(dy) > 30) { g = null; return; }
    if (Math.abs(dx) < 56 || Math.abs(dx) < Math.abs(dy) * 2) return;
    g.done = true;
    const ids = tabOrder(), cur = panes.focused()?.id;
    if (ids.length < 2) return;
    const i = ids.indexOf(cur), n = ids.length;
    const next = ids[((i < 0 ? 0 : i) + (dx < 0 ? 1 : -1) + n) % n];
    panes.show(next, 0);
    emit('picked', next);
    const tb = tabById(next);
    tip.textContent = `${ids.indexOf(next) + 1} / ${n}  ${tb ? tb.name : next}`;
    tip.hidden = false;
    tip.classList.remove('out');
    clearTimeout(tipT);
    tipT = setTimeout(() => { tip.classList.add('out'); tipT = setTimeout(() => { tip.hidden = true; }, 220); }, 900);
  }, { passive: true });
  top.addEventListener('touchend', () => { g = null; }, { passive: true });
}
addEventListener('keydown', (e) => { if (e.key === 'Escape' && sheetOpen()) { closeSheet(); e.preventDefault(); } });
on('picked', () => {
  if (!isDesk() || squeezedSide()) { side.classList.remove('open'); scrim.classList.toggle('on', sheetOpen()); if (!isDesk() && chatOpen()) setChat(false); }
});

function title() {
  const p = panes.focused();
  const t = p && tabById(p.id);
  $('#t-name').textContent = t ? t.name : 'GodTerm';
  $('#t-dot').className = 'dot' + (t ? ' ' + (t.state || 'idle') : '');
  paintAvatar($('#t-av'), t, 'md');
  tcPaint($('#t-tc'), t);
  const st = t && (waitWords(t) || t.state);
  const acct = t && tabAccountTitle(t);
  $('#t-sub').textContent = t ? (isDesk() ? [acct, t.model, st, t.route && 'via ' + t.route.name] : [needsOk(t) && st, t.route && 'via ' + t.route.name, acct, t.model, !needsOk(t) && st]).filter(Boolean).join(' · ') : `${S.tabs.length} tabs`;
  $('#title').title = t ? [t.name, acct, t.model, t.state, t.folder].filter(Boolean).join(' · ') : '';
  document.title = t ? `${t.name} · GodTerm` : 'GodTerm';
  const sb = $('#b-share');
  if (sb) { paintSharingBtn(sb, isDesk() ? null : sharingOf(t)); sb.onclick = () => p?.id && sharingSheet(p.id); }
}
on('state', title);
on('asks', title);
on('focus', title);

const togglePanel = () => manage().then((m) => m.setPanel(!m.panelIsOn()));
$('#title').onclick = () => { const p = panes.focused(); if (!p?.id) return; if (isDesk()) togglePanel(); else tabActions(p.id); };
let downTimer = 0, authSaid = false;
on('conn', (s) => {
  const c = $('#conn');
  c.className = 'conn ' + (s === 'live' ? 'live' : s === 'connecting' ? '' : 'down');
  c.title = s;
  clearTimeout(downTimer);
  if (s === 'live') authSaid = false;
  if (s === 'auth') { if (!authSaid) toast('Not signed in on this device', 'error', { label: 'Sign in', fn: () => location.assign('/login') }); authSaid = true; }
  else if (s === 'down' && !authSaid) downTimer = setTimeout(() => !conn.open && toast('GodTerm is not reachable: retrying', 'warn'), 2500);
});

let layoutPop = null;
function closeLayoutMenu() {
  if (layoutPop) { layoutPop.remove(); layoutPop = null; }
  $('#b-split')?.setAttribute('aria-expanded', 'false');
}
function openLayoutMenu(anchor) {
  if (layoutPop) { closeLayoutMenu(); return; }
  const isMac = /Mac|iPhone|iPad/.test(navigator.platform || '');
  const presets = [
    { id: '1', label: 'Single', sub: '1 pane', svg: '<rect x="2" y="2" width="20" height="14" rx="2"/>' },
    { id: '2-col', label: '2 Columns', sub: 'Side by side', svg: '<rect x="2" y="2" width="9" height="14" rx="1.5"/><rect x="13" y="2" width="9" height="14" rx="1.5"/>' },
    { id: '2-row', label: '2 Rows', sub: 'Stacked', svg: '<rect x="2" y="2" width="20" height="6" rx="1.5"/><rect x="2" y="10" width="20" height="6" rx="1.5"/>' },
    { id: '3-side', label: '1 + 2 Split', sub: 'Main + 2 right', svg: '<rect x="2" y="2" width="9" height="14" rx="1.5"/><rect x="13" y="2" width="9" height="6" rx="1.5"/><rect x="13" y="10" width="9" height="6" rx="1.5"/>' },
    { id: '3-col', label: '3 Columns', sub: 'Triple side by side', svg: '<rect x="2" y="2" width="5.5" height="14" rx="1.2"/><rect x="9.25" y="2" width="5.5" height="14" rx="1.2"/><rect x="16.5" y="2" width="5.5" height="14" rx="1.2"/>' },
    { id: '4-grid', label: '4 Grid', sub: '2 × 2', svg: '<rect x="2" y="2" width="9" height="6" rx="1.5"/><rect x="13" y="2" width="9" height="6" rx="1.5"/><rect x="2" y="10" width="9" height="6" rx="1.5"/><rect x="13" y="10" width="9" height="6" rx="1.5"/>' },
    { id: '6-grid', label: '6 Grid', sub: '3 × 2', svg: '<rect x="2" y="2" width="5.5" height="6" rx="1.2"/><rect x="9.25" y="2" width="5.5" height="6" rx="1.2"/><rect x="16.5" y="2" width="5.5" height="6" rx="1.2"/><rect x="2" y="10" width="5.5" height="6" rx="1.2"/><rect x="9.25" y="10" width="5.5" height="6" rx="1.2"/><rect x="16.5" y="10" width="5.5" height="6" rx="1.2"/>' },
  ];
  const grid = h('div.lay-grid', {}, ...presets.map((p) => {
    const active = (p.id === '1' && panes.n === 1)
      || (p.id === '2-col' && panes.n === 2 && panes.dir === 'row')
      || (p.id === '2-row' && panes.n === 2 && panes.dir === 'col')
      || (p.id === '4-grid' && panes.n === 4)
      || (p.id === '6-grid' && panes.n === 6);
    return h('button.lay-card' + (active ? '.on' : ''), {
      type: 'button',
      onclick: () => { closeLayoutMenu(); panes.setPreset(p.id); },
    },
      h('span.lay-ic', { html: `<svg viewBox="0 0 24 18" fill="none" stroke="currentColor" stroke-width="1.6">${p.svg}</svg>` }),
      h('span.lay-t', {}, p.label),
      h('span.lay-s', {}, p.sub));
  }));
  const acts = h('div.lay-acts', {},
    h('button.lay-act', { type: 'button', onclick: () => { closeLayoutMenu(); panes.splitFocused('right'); } },
      h('span', {}, 'Split focused right'),
      h('kbd', {}, isMac ? '⌘D' : 'Ctrl+⇧\\')),
    h('button.lay-act', { type: 'button', onclick: () => { closeLayoutMenu(); panes.splitFocused('bottom'); } },
      h('span', {}, 'Split focused down'),
      h('kbd', {}, isMac ? '⌘⌥D' : 'Ctrl+Alt+\\')),
    panes.n > 1 ? h('button.lay-act.warn', { type: 'button', onclick: () => { closeLayoutMenu(); panes.closePane(panes.cur); } },
      h('span', {}, 'Close focused split'),
      h('span.lay-s', {}, 'keeps tab')) : null,
  );
  const pop = h('div.lay-pop', { role: 'menu', 'aria-label': 'Split layouts' },
    h('div.lay-hd', {}, 'Split Layout', h('span.lay-cnt', {}, `${panes.n} ${panes.n === 1 ? 'pane' : 'panes'}`)),
    grid,
    acts,
    h('div.lay-tip', {}, 'Tip: drag any tab onto a pane edge to split recursively'));
  const r = anchor.getBoundingClientRect();
  pop.style.top = Math.round(r.bottom + 6) + 'px';
  pop.style.left = Math.max(10, Math.min(window.innerWidth - 316, Math.round(r.left))) + 'px';
  document.body.append(pop);
  layoutPop = pop;
  anchor.setAttribute('aria-expanded', 'true');
  const onDoc = (e) => {
    if (!pop.contains(e.target) && !anchor.contains(e.target)) {
      closeLayoutMenu();
      document.removeEventListener('pointerdown', onDoc, true);
      document.removeEventListener('keydown', onKey, true);
    }
  };
  const onKey = (e) => {
    if (e.key === 'Escape') {
      closeLayoutMenu();
      document.removeEventListener('pointerdown', onDoc, true);
      document.removeEventListener('keydown', onKey, true);
    }
  };
  document.addEventListener('pointerdown', onDoc, true);
  document.addEventListener('keydown', onKey, true);
}
$('#b-split').onclick = (e) => {
  e.stopPropagation();
  openLayoutMenu($('#b-split'));
};
const syncReaderBtn = () => {
  const b = $('#b-reader');
  if (!b) return;
  const on = !!panes.focused()?.reader?.open;
  b.setAttribute('aria-pressed', String(on));
  b.classList.toggle('on', on);
};
$('#b-reader').onclick = () => {
  const p = panes.focused();
  if (!p?.id) { toast('Pick a tab first', 'info'); return; }
  p.toggleReader();
  syncReaderBtn();
};
on('reader-mode', syncReaderBtn);
on('focus', syncReaderBtn);
const syncShellBtn = () => {
  const b = $('#b-shell');
  if (!b) return;
  const id = panes.focused()?.id;
  const on = !!id && shellShown(id);
  const live = !!id && shellRunning(id);
  b.setAttribute('aria-pressed', String(on));
  b.classList.toggle('on', on);
  b.classList.toggle('dot-new', live && !on);
};
if ($('#b-shell')) {
  $('#b-shell').onclick = () => {
    const p = panes.focused();
    if (!p?.id) { toast('Pick a tab first', 'info'); return; }
    toggleShell(p.id);
    syncShellBtn();
  };
}
on('shell-mode', syncShellBtn);
on('focus', syncShellBtn);
on('state', syncShellBtn);
$('#b-sessions').onclick = sessionsSheet;
$('#b-apps').onclick = appsSheet;
$('#b-sess2').onclick = () => { drawer(false); sessionsSheet(); };
$('#b-new').onclick = () => { drawer(false); newTabSheet(); };
$('#b-loops').onclick = loopsAllSheet;
$('#b-jobs').onclick = jobsAllSheet;

on('state', () => {
  for (const [id, n] of [['b-loops', (S.loops || []).length], ['b-jobs', (S.jobs?.jobs || []).length]]) {
    const b = document.getElementById(id), c = b.querySelector('.cnt');
    if (c.textContent !== String(n)) { c.textContent = n; b.classList.toggle('has', n > 0); }
  }
});
$('#b-newtab').onclick = newTabSheet;
$('#b-gear').onclick = () => settingsSheet();
$('#b-login').onclick = () => { store.set('st-sec', 'remote'); settingsSheet(); };
fetch('/auth/state', { credentials: 'same-origin' }).then((r) => r.json()).then((s) => { if (s?.enabled) $('#b-login').hidden = false; }).catch(() => {});
privacyMenuBtn($('#b-eye'));
initPalette();
$('#b-tabmenu').onclick = () => { if (isDesk()) return togglePanel(); const p = panes.focused(); if (!p?.id) return toast('Pick a tab first', 'warn'); tabActions(p.id, null); };

on('tabsection', (key, r) => { const p = panes.focused(); if (p?.id) manage().then((m) => m.tabSection(p.id, key, r)); });

$('#b-find').title = 'Command palette & quick switcher (⌘K)';
$('#b-find').onclick = () => {
  if (isDesk()) { openPalette(); return; }
  if (!side.classList.contains('open')) drawer(true);
  setTimeout(() => { $('#q').focus(); $('#q').select(); }, 200);
};
on('unread', () => $('#b-chat').classList.add('dot-new'));
on('layout', () => requestAnimationFrame(() => panes.visible().forEach((p) => p.layout())));

let lp = 0, lpFired = false;
$('#list').addEventListener('touchstart', (e) => {
  const row = e.target.closest('.row');
  lpFired = false;
  if (!row) return;
  lp = setTimeout(() => { lpFired = true; navigator.vibrate?.(20); tabActions(row.dataset.id); }, 520);
}, { passive: true });

for (const ev of ['touchmove', 'touchend', 'touchcancel']) addEventListener(ev, () => clearTimeout(lp), { capture: true, passive: true });
$('#list').addEventListener('click', (e) => { if (lpFired) { e.stopPropagation(); e.preventDefault(); lpFired = false; } }, true);
on('tabmenu', (id, at) => tabActions(id, at));

if (window.__GODTERM_DESKTOP__) {
  document.documentElement.classList.add('gt-desktop');
  const macBtn = $('#b-mac');
  if (macBtn) {
    macBtn.title = 'Open web app in browser';
    macBtn.setAttribute('aria-label', 'Open web app in browser');
  }
  $('#top')?.addEventListener('mousedown', (e) => {
    if (e.button !== 0 || e.target.closest('button,a,input,select,textarea,label,[role="button"]')) return;
    window.webkit?.messageHandlers?.gtHost?.postMessage(e.detail === 2 ? 'zoom' : 'drag');
  });
}

$('#b-mac')?.addEventListener('click', async () => {
  if (window.__GODTERM_DESKTOP__) {
    window.webkit?.messageHandlers?.gtHost?.postMessage('openBrowser');
    toast('Opened web app in your browser', 'ok');
    return;
  }
  const r = await tool('open_desktop', {});
  if (r.ok === false || r.error) toast(r.error || 'Could not open GodTerm desktop', 'warn');
  else toast(r.result?.say || 'GodTerm desktop is at the front', 'ok');
});

let myBuild = new URL(import.meta.url).searchParams.get('v'), swReg = null;

function banner(text, act) {
  if (!act) {
    const b = $('#b-upd');
    b.title = text;
    b.setAttribute('aria-label', 'Update available: reload');
    b.onclick = reload;
    b.hidden = false;
    return;
  }
  $('#update-text').textContent = text;
  $('#update-go').textContent = act.label;
  $('#update-go').onclick = act.fn;
  $('#update').hidden = false;
  emit('layout');
}
$('#update-x').onclick = () => { $('#update').hidden = true; emit('layout'); };
function reload() {
  const w = swReg?.waiting;
  if (w) { w.postMessage('skip'); navigator.serviceWorker.addEventListener('controllerchange', () => location.reload()); setTimeout(() => location.reload(), 1500); }
  else location.reload();
}
function seeBuild(b) {
  if (!b) return;
  if (myBuild == null) { myBuild = b; return; }
  if (b !== myBuild) { swReg?.update().catch(() => {}); banner('Update available: tap to reload'); }
}
on('hello', (m) => seeBuild(m.build));
on('msg:build', (m) => seeBuild(m.build || m.hash));
function appUpdate(u) {
  if (!u || !u.available || store.get('upd-seen') === u.version) return;
  const text = u.text || `GodTerm ${u.version || ''} is available${u.current ? ' (you have ' + u.current + ')' : ''}`;
  banner(text, { label: 'Details', fn: () => {
    store.set('upd-seen', u.version);
    $('#update').hidden = true;
    emit('layout');
    manage().then((m) => m.updateSheet(u, text));
  } });
}
on('msg:update', appUpdate);
on('hello', (m) => appUpdate(m.update));

let lastView = '';
const sendView = debounce(() => {
  if (!conn.open) return;
  const v = { t: 'view', device: isDesk() ? 'desktop' : 'phone', panes: panes.n, tabs: panes.visible().map((p) => (p.id ? uidOf(p.id) : null)),
    focused: panes.cur, open: sheetKind || (chatOpen() ? 'chat' : '') };
  const j = JSON.stringify(v);
  if (j !== lastView && send(v)) lastView = j;
}, 150);
for (const ev of ['focus', 'layout', 'sheet', 'picked']) on(ev, sendView);
on('conn', (s) => { if (s === 'live') { lastView = ''; sendView(); } });
on('msg:ui', (m) => {
  const phone = !isDesk();
  if (m.action === 'layout') {
    const tabs = (m.tabs || []).map((u) => 't' + uidOf(u));
    if (!phone) panes.setN(m.panes || Math.max(1, tabs.length));
    tabs.slice(0, panes.n).forEach((id, i) => panes.list[i].setTab(id));
    panes.focus(0);
    panes.save(); panes.sync();
    emit('focus', panes.focused());
    if (phone && tabs.length) setChat(false);
  } else if (m.action === 'show') {
    let i = m.pane ? m.pane - 1 : panes.cur;
    if (phone) i = 0;
    else if (i >= panes.n) panes.setN(i < 2 ? 2 : 4);
    panes.list[i].setTab('t' + uidOf(m.tab));
    panes.focus(i); panes.save(); panes.sync();
    emit('focus', panes.focused());
    if (phone) setChat(false);
  } else if (m.action === 'view') {
    const v = m.view;
    if (v === 'terminal') { closeSheet(); setChat(false); }
    else if (v === 'chat') { closeSheet(); setChat(true); }
    else if (v === 'sessions') sessionsSheet();
    else if (v === 'manage') settingsSheet('accounts');
    else if (v === 'settings') settingsSheet();
    else if (v === 'accounts') import('./accounts.js').then((x) => x.accountsSheet());
    else if (v === 'approvals') approvalsSheet();
  } else if (m.action === 'font') {
    store.set('fontpref', m.fit ? null : m.size);
    emit('layout');
  }
  sendView();
});

connect();
initTabs();
setTabActions(tabActions);
setTabArchive((id) => manage().then((m) => m.archiveSoon(id)));
panes.init();
initKeybar();
import('./drop.js').then((m) => m.initDrop());
initChat();
initVoice();
initPush();
initInstall();
initStatusBar();
initKeys();
title();
if (isDesk() && store.get('tabpanel', false)) manage().then((m) => m.setPanel(true, false));
if (isDesk() && store.get('chat', false)) setChat(true);
squeeze();
on('layout', () => store.set('chat', chatOpen()));

if ('serviceWorker' in navigator && window.isSecureContext) {
  navigator.serviceWorker.register('sw.js').then((r) => { swReg = r; }).catch(() => {});
}
window.GT = { S, panes, conn };

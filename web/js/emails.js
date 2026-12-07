import { h, icon, li, group, store, emit, on } from './util.js';
import { S } from './state.js';
import { openMenu, closeSheet, menuOpen } from './sheet.js';

export const emailsOn = () => store.get('hideEmail', false) !== true;
export const blurListOn = () => store.get('blurList', false) === true;
export const blurConsoleOn = () => store.get('blurConsole', false) === true;

export function applyPrivacyClasses() {
  if (typeof document === 'undefined' || !document.body) return;
  document.body.classList.toggle('priv-list', blurListOn());
  document.body.classList.toggle('priv-console', blurConsoleOn());
}

export function setEmailsOn(v) {
  store.set('hideEmail', v ? null : true);
  emit('emails', v);
  emit('privacy', privacyState());
  emit('state', S);
}

export function setBlurList(v) {
  store.set('blurList', v ? true : null);
  applyPrivacyClasses();
  emit('privacy', privacyState());
}

export function setBlurConsole(v) {
  store.set('blurConsole', v ? true : null);
  applyPrivacyClasses();
  emit('privacy', privacyState());
}

export function setDemoPrivacy(onAll) {
  store.set('hideEmail', onAll ? true : null);
  store.set('blurList', onAll ? true : null);
  store.set('blurConsole', onAll ? true : null);
  applyPrivacyClasses();
  emit('emails', !onAll);
  emit('privacy', privacyState());
  emit('state', S);
}

export function privacyState() {
  return {
    hideEmail: !emailsOn(),
    blurList: blurListOn(),
    blurConsole: blurConsoleOn(),
  };
}

export const emailOf = (a) => (emailsOn() && a && typeof a.email === 'string' ? a.email : '');

const AUTO_LABEL_RE = /^(account|main|claude|codex|grok|cursor|antigravity|opencode|qwen4?)(\s*[-_#]?\s*\d+)?$/i;

export function isAutoAccountLabel(label) {
  const s = typeof label === 'string' ? label.trim() : '';
  return !s || AUTO_LABEL_RE.test(s);
}

export function customAccountLabel(a) {
  if (!a || a.is_default_label === true) return '';
  const s = typeof a.label === 'string' ? a.label.trim() : '';
  return s && !isAutoAccountLabel(s) ? s : '';
}

export function accountTitle(a) {
  if (!a) return '';
  const custom = customAccountLabel(a);
  if (custom) return custom;
  const em = emailOf(a);
  if (em) return em;
  return a.label || (a.account != null ? 'Account ' + a.account : '');
}

export function accountSub(a) {
  if (!a) return '';
  return customAccountLabel(a) ? emailOf(a) : '';
}

export function tabAccountTitle(t) {
  if (!t) return '';
  const a = t.account != null ? (S.accounts || []).find((x) => x.account === t.account) : null;
  return accountTitle(a) || t.account_label || '';
}

export function emailToggle(el, after, cls = '') {
  const b = el || h('button.ib.em-tog' + (cls ? '.' + cls : ''), { type: 'button' });
  const paint = () => {
    const shown = emailsOn();
    const label = shown ? 'Hide account emails' : 'Show account emails';
    b.innerHTML = icon(shown ? 'eye' : 'eyeoff');
    b.setAttribute('aria-label', label);
    b.setAttribute('title', label);
    b.setAttribute('aria-pressed', String(!shown));
    b.classList.toggle('em-off', !shown);
  };
  b.onclick = (e) => { e.stopPropagation(); setEmailsOn(!emailsOn()); if (after) after(); };
  paint();
  const off = on('emails', () => { if (el || b.isConnected) paint(); else off(); });
  return b;
}

let privPopOpen = false;

export function privacyMenuBtn(el) {
  if (!el) return null;
  applyPrivacyClasses();
  el.setAttribute('aria-haspopup', 'menu');
  const paintBtn = () => {
    const st = privacyState();
    const anyOn = st.hideEmail || st.blurList || st.blurConsole;
    const active = [];
    if (st.hideEmail) active.push('emails hidden');
    if (st.blurList) active.push('conversations blurred');
    if (st.blurConsole) active.push('console blurred');
    const label = anyOn ? 'Privacy (' + active.join(', ') + ')' : 'Privacy & screen sharing';
    el.innerHTML = icon(anyOn ? 'eyeoff' : 'eye');
    el.setAttribute('aria-label', label);
    el.setAttribute('title', label);
    el.setAttribute('aria-pressed', String(anyOn));
    el.classList.toggle('em-off', anyOn);
    el.classList.toggle('priv-on', st.blurList || st.blurConsole);
  };

  const renderMenu = (at) => {
    const st = privacyState();
    const allOn = st.hideEmail && st.blurList && st.blurConsole;
    const anyOn = st.hideEmail || st.blurList || st.blurConsole;
    const rows = [
      li(st.hideEmail ? 'tick' : 'eye', 'Hide emails', {
        on: st.hideEmail,
        sub: 'Hide account email addresses',
        hint: st.hideEmail ? 'On' : 'Off',
        fn: () => { setEmailsOn(st.hideEmail); renderMenu(at); },
      }),
      li(st.blurList ? 'tick' : 'eyeoff', 'Hide conversation list', {
        on: st.blurList,
        sub: 'Blur tab names, previews & folders',
        hint: st.blurList ? 'On' : 'Off',
        fn: () => { setBlurList(!st.blurList); renderMenu(at); },
      }),
      li(st.blurConsole ? 'tick' : 'eyeoff', 'Hide console output', {
        on: st.blurConsole,
        sub: 'Blur terminal output, chat view & assistant',
        hint: st.blurConsole ? 'On' : 'Off',
        fn: () => { setBlurConsole(!st.blurConsole); renderMenu(at); },
      }),
    ];
    const quick = [
      li(allOn ? 'eye' : 'privacy', allOn ? 'Show everything' : 'Hide all (Demo mode)', {
        on: allOn,
        sub: allOn ? 'Reveal emails, conversations & console' : 'Hide emails and blur conversations + console',
        fn: () => { setDemoPrivacy(!allOn); renderMenu(at); },
      }),
    ];
    if (anyOn && !allOn) {
      quick.push(li('eye', 'Show everything', {
        sub: 'Turn off all privacy filters',
        fn: () => { setDemoPrivacy(false); renderMenu(at); },
      }));
    }
    privPopOpen = true;
    el.setAttribute('aria-expanded', 'true');
    openMenu(at, h('div.priv-menu', { role: 'none' },
      ...group('Privacy & screen sharing', rows),
      ...group('', quick),
    ));
  };

  el.onclick = (e) => {
    e.stopPropagation();
    if (privPopOpen && menuOpen()) { closeSheet(); return; }
    const r = el.getBoundingClientRect();
    renderMenu({ x: Math.max(8, r.right - 310), y: r.bottom + 6 });
  };

  paintBtn();
  on('privacy', paintBtn);
  on('emails', paintBtn);
  on('sheet', (k) => {
    if (k !== 'menu') {
      privPopOpen = false;
      el.setAttribute('aria-expanded', 'false');
    }
  });
  return el;
}

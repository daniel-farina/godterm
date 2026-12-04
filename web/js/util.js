import { I } from './icons.js';

export const $ = (s, r = document) => r.querySelector(s);
export const $$ = (s, r = document) => [...r.querySelectorAll(s)];

const ESC = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' };
export const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ESC[c]);

export function h(sel, props, ...kids) {
  const [tag, ...cls] = sel.split('.');
  const el = document.createElement(tag || 'div');
  if (cls.length) el.className = cls.join(' ');
  for (const [k, v] of Object.entries(props || {})) {
    if (v == null || v === false) continue;
    if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else if (k === 'html') el.innerHTML = v;
    else if (k in el && k !== 'list' && typeof v !== 'string') el[k] = v;
    else el.setAttribute(k, v === true ? '' : v);
  }
  for (const k of kids.flat()) if (k != null && k !== false) el.append(k.nodeType ? k : String(k));
  return el;
}

export const svgOf = (inner) => `<svg viewBox="0 0 24 24" aria-hidden="true">${inner}</svg>`;
export const icon = (n) => svgOf(I[n] || '');
export function paintIcons(root = document) {
  for (const el of $$('[data-i]', root)) {
    if (el.dataset.ip) continue;
    el.dataset.ip = 1;
    el.insertAdjacentHTML('afterbegin', icon(el.dataset.i));
  }
}

const subs = {};
export const on = (ev, fn) => ((subs[ev] ||= []).push(fn), () => (subs[ev] = subs[ev].filter((f) => f !== fn)));
export const emit = (ev, ...a) => (subs[ev] || []).forEach((f) => { try { f(...a); } catch (e) { console.error(e); } });

export const store = {
  get(k, d) { try { const v = localStorage.getItem('gt.' + k); return v == null ? d : JSON.parse(v); } catch { return d; } },
  set(k, v) { try { if (v == null) localStorage.removeItem('gt.' + k); else localStorage.setItem('gt.' + k, JSON.stringify(v)); } catch {} },
};

export function toast(text, level = 'info', action, ms, opt = {}) {
  const box = $('#toasts');

  if (!opt.keep) for (const o of box.children) if (o.dataset.t === level + '|' + text && !o.classList.contains('gone')) { if (!action) { clearTimeout(o._life); o._life = setTimeout(() => o.remove(), ms ?? 4000); } return o; }
  const el = h('div.toast.' + level, { role: 'status', 'data-t': level + '|' + text }, h('span', {}, text));
  if (opt.secs) { el.classList.add('cd'); el.style.setProperty('--cd', opt.secs + 's'); }
  const gone = (dx = 0) => {
    if (!el.isConnected || el.classList.contains('gone')) return;
    el.classList.add('gone');
    opt.onGone?.();
    el.style.transform = dx ? `translateX(${dx > 0 ? 110 : -110}%)` : '';
    setTimeout(() => el.remove(), 160);
  };
  for (const a of [action].flat().filter(Boolean)) el.append(h('button' + (a.cls ? '.' + a.cls : ''), { onclick: (e) => { e.stopPropagation(); a.fn(); gone(); } }, a.label));

  if (action) el.append(h('button.tx', { type: 'button', 'aria-label': 'Dismiss', onclick: (e) => { e.stopPropagation(); gone(); }, html: icon('x') }));
  let x0 = null, dx = 0;
  el.addEventListener('pointerdown', (e) => { if (e.target.tagName !== 'BUTTON') { x0 = e.clientX; dx = 0; } });
  el.addEventListener('pointermove', (e) => {
    if (x0 == null) return;
    dx = e.clientX - x0;
    if (Math.abs(dx) > 6) { el.style.transform = `translateX(${dx}px)`; el.style.opacity = String(Math.max(0.2, 1 - Math.abs(dx) / 240)); }
  });
  const up = () => {
    if (x0 == null) return;
    x0 = null;
    if (Math.abs(dx) > 70) gone(dx);
    else if (Math.abs(dx) <= 6) gone();
    else { el.style.transform = ''; el.style.opacity = ''; }
  };
  el.addEventListener('pointerup', up);
  el.addEventListener('pointercancel', () => { x0 = null; el.style.transform = ''; el.style.opacity = ''; });
  box.append(el);
  while (box.children.length > 3) { const v = [...box.children].find((o) => !o.classList.contains('arch')); if (!v || v === el) break; v.remove(); }
  const life = ms ?? (action ? 8000 : 4000);
  if (life) el._life = setTimeout(() => gone(), life);
  return el;
}

export const debounce = (fn, ms) => { let t; return (...a) => { clearTimeout(t); t = setTimeout(() => fn(...a), ms); }; };

export const uidOf = (id) => (typeof id === 'number' ? id : parseInt(String(id).replace(/^t/, ''), 10) || 0);
export const idOf = (uid) => (typeof uid === 'string' && uid.startsWith('t') ? uid : 't' + uid);

export function hscroll(el) {
  const paint = () => {
    const max = el.scrollWidth - el.clientWidth;
    el.classList.toggle('more-l', el.scrollLeft > 2);
    el.classList.toggle('more-r', el.scrollLeft < max - 2);
  };
  el.addEventListener('scroll', paint, { passive: true });
  new ResizeObserver(paint).observe(el);
  el.addEventListener('wheel', (e) => {
    if (el.scrollWidth <= el.clientWidth || Math.abs(e.deltaX) >= Math.abs(e.deltaY)) return;
    e.preventDefault();
    el.scrollLeft += e.deltaY * (e.deltaMode === 1 ? 16 : 1);
  }, { passive: false });
  let d = null, moved = false;
  el.addEventListener('pointerdown', (e) => {
    if (e.pointerType !== 'mouse' || e.button !== 0) return;
    d = { x: e.clientX, sl: el.scrollLeft, id: e.pointerId };
    moved = false;
  });
  el.addEventListener('pointermove', (e) => {
    if (!d || e.pointerId !== d.id) return;
    const dx = e.clientX - d.x;
    if (!moved && Math.abs(dx) < 5) return;
    if (!moved) { moved = true; el.setPointerCapture(e.pointerId); el.classList.add('dragging'); }
    el.scrollLeft = d.sl - dx;
  });
  const up = () => { d = null; el.classList.remove('dragging'); setTimeout(() => { moved = false; }, 0); };
  el.addEventListener('pointerup', up);
  el.addEventListener('pointercancel', up);
  el.addEventListener('click', (e) => { if (moved) { e.stopPropagation(); e.preventDefault(); } }, true);
  paint();
  return paint;
}

export const isTouch = () => matchMedia('(pointer:coarse)').matches;

export const DESK = '(min-width:760px) and (min-height:560px)';
export const isDesk = () => matchMedia(DESK).matches;

export const SWATCHES = ['sage', 'sand', 'slate', 'clay', 'mauve', 'stone', 'moss', 'teal', 'rose', 'dusk'];
export const tcOf = (t) => { const c = String(t?.color || '').toLowerCase(); return SWATCHES.includes(c) ? c : ''; };
export const tcStyle = (t) => tcOf(t) ? `--tc:var(--sw-${tcOf(t)})` : '';
export function tcPaint(el, t) {
  const c = tcOf(t);
  el.classList.toggle('tc', !!c);
  if (c) el.style.setProperty('--tc', `var(--sw-${c})`); else el.style.removeProperty('--tc');
}

export function pctClass(p) { return p == null ? '' : p < 5 ? 'out' : p < 25 ? 'lo' : ''; }

export const words = (s) => String(s ?? '').replace(/[_-]+/g, ' ').replace(/\s+/g, ' ').trim();

export function fuzzy(hay, needle) {
  hay = String(hay || '').toLowerCase();
  const ws = String(needle || '').toLowerCase().split(/\s+/).filter(Boolean);
  if (ws.every((w) => hay.includes(w))) return true;
  let i = 0;
  const n = String(needle || '').toLowerCase().replace(/\s+/g, '');
  for (const c of hay) if (c === n[i]) i++;
  return i === n.length && n.length > 2;
}

export function shortPath(p) {
  return String(p || '').replace(/^\/(?:Users|home)\/[^/]+(?=\/|$)/, '~');
}
const DOING = { approval: 'waiting for an approval', waiting: 'waiting', working: 'working', busy: 'busy', background: 'working in the background', starting: 'starting', ready: 'ready', ended: 'ended', error: 'stopped on an error', limit: 'out of usage' };
export const stateWords = (s) => DOING[String(s || '').split(' ')[0]] || words(s) || 'busy';
const DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
const MONTHS = ['', 'January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
const DAYN = { sun: 0, mon: 1, tue: 2, wed: 3, thu: 4, fri: 5, sat: 6 };
export function cronWords(c) {
  const f = String(c || '').trim().split(/\s+/);
  if (f.length !== 5) return '';
  const [mi, hr, dom, mon, dow] = f;
  const num = (x) => /^\d+$/.test(x);
  const two = (n) => String(n).padStart(2, '0');
  const dayOf = (x) => (num(x) ? +x % 7 : DAYN[x.toLowerCase().slice(0, 3)]);
  const nth = (n) => n + (n % 10 === 1 && n !== 11 ? 'st' : n % 10 === 2 && n !== 12 ? 'nd' : n % 10 === 3 && n !== 13 ? 'rd' : 'th');
  let when = '';
  if (num(mi) && num(hr)) when = 'at ' + two(hr) + ':' + two(mi);
  else if (num(mi) && /^\d+(,\d+)+$/.test(hr)) when = 'at ' + hr.split(',').map((x) => two(x) + ':' + two(mi)).join(' and ');
  else if (/^\*\/\d+$/.test(mi) && hr === '*') when = 'every ' + mi.slice(2) + ' minutes';
  else if (num(mi) && /^\*\/\d+$/.test(hr)) when = 'every ' + hr.slice(2) + ' hours' + (+mi ? ' at :' + two(mi) : '');
  else if (num(mi) && hr === '*') when = 'every hour' + (+mi ? ' at :' + two(mi) : '');
  else if (mi === '*' && hr === '*') when = 'every minute';
  else return '';
  let day = '';
  if (dow !== '*') {
    const parts = dow.split(',').map((p) => {
      const r = p.split('-');
      if (r.length === 2) { const a = dayOf(r[0]), b = dayOf(r[1]); if (a == null || b == null) return null; if (a === 1 && b === 5) return 'weekdays'; const out = []; for (let d = a; ; d = (d + 1) % 7) { out.push(DAYS[d]); if (d === b) break; } return out.join(', '); }
      const d = dayOf(p); return d == null ? null : DAYS[d] + 's';
    });
    if (parts.some((x) => x == null)) return '';
    day = parts.join(' and ').replace(/^Saturdays and Sundays$|^Sundays and Saturdays$/, 'weekends');
  }
  if (dom !== '*') { if (!num(dom)) return ''; day = (day ? day + ', ' : '') + 'on the ' + nth(+dom); }
  if (mon !== '*') { if (!num(mon) || !MONTHS[+mon]) return ''; day = (day ? day + ' ' : '') + 'in ' + MONTHS[+mon]; }
  return (day ? day + ' ' : 'every day ' ) + when;
}

export function skeleton(n = 3, cls = '') {
  return h('div.skel' + cls, { 'aria-busy': 'true', 'aria-label': 'Loading' },
    Array.from({ length: n }, (_, i) => h('div.sk-r', {}, h('span.sk-b', { style: `width:${[58, 44, 66, 50][i % 4]}%` }), h('span.sk-b.sk-s', { style: `width:${[30, 38, 24, 34][i % 4]}%` }))));
}

export function failRow(error, retry, what = 'This') {
  const e = String(error || 'It did not work');
  const old = /unknown (frame type|tool|git op)/i.test(e);
  return h('div.fail', { role: 'alert' },
    h('span.ft', {}, old ? `${what} needs a newer GodTerm: restart it to update.` : e),
    retry && !old ? h('button.btn.sm', { type: 'button', onclick: retry }, 'Retry') : null);
}

export function emptyState(text, hint, action) {
  return h('div.empty', {}, h('div', {}, text), hint ? h('div.eh', {}, hint) : null,
    action ? h('button.btn.sm', { type: 'button', onclick: action.fn }, action.label) : null);
}

export function li(ic, label, o = {}) {
  return h('button.li' + (o.bad ? '.bad' : '') + (o.on ? '.on' : ''), { type: 'button', role: 'menuitem', disabled: !!o.off, title: o.off || o.tip || '', onclick: o.fn },
    h('span', { html: icon(ic) }), h('span.ll', {}, o.sub ? [label, h('small.ls', {}, o.sub)] : label), o.hint ? h('span.lh', {}, o.hint) : null, o.chev ? h('span.lc', { html: icon('chev') }) : null);
}
export const group = (label, rows) => {
  rows = rows.flat().filter(Boolean);
  return rows.length ? [label ? h('div.gl', {}, label) : null, h('div.list', {}, rows)] : [];
};

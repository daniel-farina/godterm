import { h, on, emit, esc, store, toast } from './util.js';
import { S } from './state.js';
import { tool } from './conn.js';
import { genSvg } from './avatar-gen.js';

export const HARNESS = { claude: 'Claude', qwen: 'Qwen4', grok: 'Grok', codex: 'Codex', cursor: 'Cursor', antigravity: 'Antigravity', opencode: 'OpenCode', gemini: 'Gemini' };
export const HCOLOR = {
  claude: '#D97757',
  qwen: '#7c6bf0',
  antigravity: '#60A5FA',
  codex: '#10A37F',
  grok: '#E5E7EB',
  cursor: '#A78BFA',
  opencode: '#22D3EE',
  gemini: '#60A5FA',
};
export const HGLYPH = {
  claude: '<path d="M12 3v18M3 12h18M5.6 5.6l12.8 12.8M18.4 5.6L5.6 18.4"/>',
  qwen: '<path d="M12 3l2.6 4.5H20l-2.7 4.5L20 16.5h-5.4L12 21l-2.6-4.5H4l2.7-4.5L4 7.5h5.4z"/><circle cx="12" cy="12" r="2.2"/>',
  grok: '<path d="M4.5 19.5 19.5 4.5"/><path d="M5.2 13.6A7.2 7.2 0 0 1 14.6 5.3"/><path d="M18.8 10.4A7.2 7.2 0 0 1 9.4 18.7"/>',
  codex: '<path d="M6 8l5 4-5 4M13 17h5"/>',
  cursor: '<path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/>',
  antigravity: '<path d="M5.5 19.5C8.2 13.5 10.2 5 12 5s3.8 8.5 6.5 14.5"/><path d="M8.6 15.2c2.1-1.3 4.7-1.3 6.8 0"/>',
  opencode: '<path d="M9 5C7 5 7 8 7 10s-1 2-2 2c1 0 2 0 2 2s0 5 2 5M15 5c2 0 2 3 2 5s1 2 2 2c-1 0-2 0-2 2s0 5-2 5"/>',
};

export const HLOGO = {
  claude: '<svg viewBox="0 0 248 248" fill="currentColor" stroke="none"><path d="M52.4285 162.873L98.7844 136.879L99.5485 134.602L98.7844 133.334H96.4921L88.7237 132.862L62.2346 132.153L39.3113 131.207L17.0249 130.026L11.4214 128.844L6.2 121.873L6.7094 118.447L11.4214 115.257L18.171 115.847L33.0711 116.911L55.485 118.447L71.6586 119.392L95.728 121.873H99.5485L100.058 120.337L98.7844 119.392L97.7656 118.447L74.5877 102.732L49.4995 86.1905L36.3823 76.62L29.3779 71.7757L25.8121 67.2858L24.2839 57.3608L30.6515 50.2716L39.3113 50.8623L41.4763 51.4531L50.2636 58.1879L68.9842 72.7209L93.4357 90.6804L97.0015 93.6343L98.4374 92.6652L98.6571 91.9801L97.0015 89.2625L83.757 65.2772L69.621 40.8192L63.2534 30.6579L61.5978 24.632C60.9565 22.1032 60.579 20.0111 60.579 17.4246L67.8381 7.49965L71.9133 6.19995L81.7193 7.49965L85.7946 11.0443L91.9074 24.9865L101.714 46.8451L116.996 76.62L121.453 85.4816L123.873 93.6343L124.764 96.1155H126.292V94.6976L127.566 77.9197L129.858 57.3608L132.15 30.8942L132.915 23.4505L136.608 14.4708L143.994 9.62643L149.725 12.344L154.437 19.0788L153.8 23.4505L150.998 41.6463L145.522 70.1215L141.957 89.2625H143.994L146.414 86.7813L156.093 74.0206L172.266 53.698L179.398 45.6635L187.803 36.802L193.152 32.5484H203.34L210.726 43.6549L207.415 55.1159L196.972 68.3492L188.312 79.5739L175.896 96.2095L168.191 109.585L168.882 110.689L170.738 110.53L198.755 104.504L213.91 101.787L231.994 98.7149L240.144 102.496L241.036 106.395L237.852 114.311L218.495 119.037L195.826 123.645L162.07 131.592L161.696 131.893L162.137 132.547L177.36 133.925L183.855 134.279H199.774L229.447 136.524L237.215 141.605L241.8 147.867L241.036 152.711L229.065 158.737L213.019 154.956L175.45 145.977L162.587 142.787H160.805V143.85L171.502 154.366L191.242 172.089L215.82 195.011L217.094 200.682L213.91 205.172L210.599 204.699L188.949 188.394L180.544 181.069L161.696 165.118H160.422V166.772L164.752 173.152L187.803 207.771L188.949 218.405L187.294 221.832L181.308 223.959L174.813 222.777L161.187 203.754L147.305 182.486L136.098 163.345L134.745 164.2L128.075 235.42L125.019 239.082L117.887 241.8L111.902 237.31L108.718 229.984L111.902 215.452L115.722 196.547L118.779 181.541L121.58 162.873L123.291 156.636L123.14 156.219L121.773 156.449L107.699 175.752L86.304 204.699L69.3663 222.777L65.291 224.431L58.2867 220.768L58.9235 214.27L62.8713 208.48L86.304 178.705L100.44 160.155L109.551 149.507L109.462 147.967L108.959 147.924L46.6977 188.512L35.6182 189.93L30.7788 185.44L31.4156 178.115L33.7079 175.752L52.4285 162.873Z"/></svg>',
  qwen: '<svg viewBox="0 0 24 24" fill="currentColor" stroke="none"><path fill-rule="evenodd" clip-rule="evenodd" d="M12.01 2.2c.68 0 1.32.35 1.68.93l2.03 3.31 3.87.17c.69.03 1.32.42 1.65 1.03.33.61.31 1.35-.05 1.94l-1.93 3.16 1.85 3.21c.35.6.35 1.34 0 1.94-.35.6-.98.98-1.67 1.01l-3.79.16-1.98 3.26c-.36.59-1 .95-1.69.95s-1.33-.36-1.69-.95l-1.98-3.26-3.79-.16c-.69-.03-1.32-.41-1.67-1.01-.35-.6-.35-1.34 0-1.94l1.85-3.21-1.93-3.16c-.36-.59-.38-1.33-.05-1.94.33-.61.96-1 1.65-1.03l3.87-.17 2.03-3.31c.36-.58 1-.93 1.68-.93zM12 6.45l-1.67 2.74-3.19.14 1.59 2.61-1.53 2.65 3.12.13L12 17.47l1.68-2.75 3.12-.13-1.53-2.65 1.59-2.61-3.19-.14L12 6.45z"/><circle cx="12" cy="12" r="2.2"/></svg>',
  grok: '<svg viewBox="48 48 416 416" fill="currentColor" stroke="none"><path d="M210.484 312.759L343.465 210.383C349.984 205.364 359.302 207.322 362.408 215.117C378.758 256.231 371.454 305.64 338.925 339.563C306.397 373.487 261.137 380.927 219.768 363.983L174.577 385.803C239.394 432.008 318.104 420.581 367.289 369.251C406.303 328.564 418.386 273.104 407.088 223.091L407.19 223.198C390.807 149.726 411.218 120.359 453.03 60.3072C454.02 58.8833 455.01 57.4595 456 56L400.978 113.382V113.204L210.45 312.794"/><path d="M183.042 337.641C136.519 291.294 144.54 219.567 184.236 178.203C213.59 147.59 261.683 135.096 303.666 153.464L348.755 131.75C340.632 125.627 330.221 119.042 318.275 114.414C264.277 91.2407 199.63 102.774 155.735 148.516C113.513 192.549 100.236 260.254 123.036 318.027C140.069 361.206 112.148 391.748 84.0229 422.575C74.0561 433.503 64.0553 444.431 56 456L183.007 337.677"/></svg>',
  codex: '<svg viewBox="3.6 3.6 16.3 16.3" fill="currentColor" stroke="none"><path d="M9.94494 9.59163V8.13227C9.94494 8.00935 9.99105 7.91713 10.0985 7.85575L13.0327 6.16599C13.4321 5.93558 13.9083 5.8281 14.3998 5.8281C16.2432 5.8281 17.4108 7.25677 17.4108 8.77751C17.4108 8.885 17.4108 9.00792 17.3953 9.13083L14.3537 7.34884C14.1694 7.24135 13.985 7.24135 13.8007 7.34884L9.94494 9.59163ZM16.7963 15.2755V11.7883C16.7963 11.5732 16.704 11.4196 16.5197 11.3121L12.664 9.0693L13.9236 8.34725C14.0311 8.28587 14.1234 8.28587 14.2308 8.34725L17.165 10.037C18.0099 10.5287 18.5782 11.5732 18.5782 12.587C18.5782 13.7544 17.887 14.8298 16.7963 15.2753V15.2755ZM9.03861 12.2031L7.77896 11.4658C7.67146 11.4045 7.62535 11.3122 7.62535 11.1893V7.8098C7.62535 6.16613 8.88501 4.92176 10.5902 4.92176C11.2354 4.92176 11.8344 5.13689 12.3415 5.52089L9.31526 7.27218C9.13097 7.37968 9.03875 7.53328 9.03875 7.74841V12.2033L9.03861 12.2031ZM11.75 13.77L9.94494 12.7562V10.6056L11.75 9.59178L13.5549 10.6056V12.7562L11.75 13.77ZM12.9098 18.44C12.2645 18.44 11.6655 18.2249 11.1585 17.8409L14.1847 16.0896C14.369 15.9821 14.4612 15.8285 14.4612 15.6134V11.1585L15.7363 11.8958C15.8438 11.9572 15.8899 12.0494 15.8899 12.1723V15.5519C15.8899 17.1955 14.6148 18.44 12.9098 18.44ZM9.26901 15.0144L6.33486 13.3246C5.4899 12.833 4.92161 11.7885 4.92161 10.7746C4.92161 9.59177 5.62824 8.53183 6.71886 8.0863V11.5887C6.71886 11.8039 6.81109 11.9575 6.99538 12.065L10.8359 14.2923L9.57621 15.0144C9.46872 15.0758 9.37649 15.0758 9.26901 15.0144ZM9.10013 17.5337C7.36426 17.5337 6.08919 16.2279 6.08919 14.6149C6.08919 14.492 6.1046 14.3691 6.11988 14.2462L9.1461 15.9975C9.33039 16.105 9.51483 16.105 9.69912 15.9975L13.5549 13.7702V15.2295C13.5549 15.3524 13.5088 15.4446 13.4013 15.506L10.4671 17.1958C10.0677 17.4262 9.59148 17.5337 9.09999 17.5337H9.10013ZM12.9098 19.3616C14.7685 19.3616 16.32 18.0406 16.6735 16.2893C18.3939 15.8438 19.5 14.2308 19.5 12.5872C19.5 11.5118 19.0391 10.4673 18.2096 9.71454C18.2864 9.39192 18.3326 9.0693 18.3326 8.74682C18.3326 6.55014 16.5505 4.90634 14.4921 4.90634C14.0774 4.90634 13.6779 4.96772 13.2785 5.10605C12.5872 4.43011 11.6347 4 10.5902 4C8.7314 4 7.17996 5.32103 6.8265 7.07232C5.10605 7.51786 4 9.13083 4 10.7745C4 11.8498 4.4608 12.8944 5.29035 13.6471C5.21354 13.9697 5.16743 14.2923 5.16743 14.6148C5.16743 16.8114 6.94941 18.4552 9.00792 18.4552C9.42261 18.4552 9.82204 18.3939 10.2215 18.2556C10.9127 18.9315 11.8651 19.3616 12.9098 19.3616Z"/></svg>',
  cursor: '<svg viewBox="-20 0 506.73 532.09" fill="currentColor" stroke="none"><path d="M457.43,125.94L244.42,2.96c-6.84-3.95-15.28-3.95-22.12,0L9.3,125.94c-5.75,3.32-9.3,9.46-9.3,16.11v247.99c0,6.65,3.55,12.79,9.3,16.11l213.01,122.98c6.84,3.95,15.28,3.95,22.12,0l213.01-122.98c5.75-3.32,9.3-9.46,9.3-16.11v-247.99c0-6.65-3.55-12.79-9.3-16.11h-.01ZM444.05,151.99l-205.63,356.16c-1.39,2.4-5.06,1.42-5.06-1.36v-233.21c0-4.66-2.49-8.97-6.53-11.31L24.87,145.67c-2.4-1.39-1.42-5.06,1.36-5.06h411.26c5.84,0,9.49,6.33,6.57,11.39h-.01Z"/></svg>',
  antigravity: '<svg viewBox="22 22 94 94" fill="currentColor" stroke="none"><path transform="translate(12 10)" d="M89.6992 93.695C94.3659 97.195 101.366 94.8617 94.9492 88.445C75.6992 69.7783 79.7825 18.445 55.8659 18.445C31.9492 18.445 36.0325 69.7783 16.7825 88.445C9.78251 95.445 17.3658 97.195 22.0325 93.695C40.1159 81.445 38.9492 59.8617 55.8659 59.8617C72.7825 59.8617 71.6159 81.445 89.6992 93.695Z"/></svg>',
  opencode: '<svg viewBox="96 96 320 320" fill="currentColor" stroke="none"><path opacity=".45" d="M320 224V352H192V224H320Z"/><path fill-rule="evenodd" clip-rule="evenodd" d="M384 416H128V96H384V416ZM320 160H192V352H320V160Z"/></svg>',
};

export function hlogo(k) {
  return HLOGO[k] || (HGLYPH[k] ? `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${HGLYPH[k]}</svg>` : '');
}

export const harnessOf = (t) => t.harness || S.accounts.find((a) => a.account === t.account)?.harness || 'claude';

export function qwenPillMeta(qh = 'claude') {
  if (qh === 'opencode') return { key: 'opencode', label: 'OpenCode', color: HCOLOR.opencode };
  if (qh === 'qwen_code') return { key: 'qwen', label: 'Qwen', color: HCOLOR.qwen };
  return { key: 'claude', label: 'Claude', color: HCOLOR.claude };
}

export function qwenPillHtml(qh = 'claude', cls = 'dr-pill') {
  const m = qwenPillMeta(qh);
  return `<span class="${cls} ${cls}-${esc(m.key)}" style="--pc:${m.color}" title="Qwen4 via ${esc(m.label)} harness"><span class="${cls}-ic">${hlogo(m.key)}</span><span class="${cls}-tx">${esc(m.label)}</span></span>`;
}

export function qwenCornerBadgeHtml(qh = 'claude') {
  const m = qwenPillMeta(qh);
  return `<span class="dr-sub dr-sub-${esc(m.key)}" style="--pc:${m.color}" title="Runs on ${esc(m.label)} harness" aria-hidden="true">${hlogo(m.key)}</span>`;
}

export function hbadge(k, t = null) {
  const svg = hlogo(k);
  if (!svg) return '';
  const qh = k === 'qwen' ? (t?.qwen_harness || S.accounts.find((a) => a.account === t?.account)?.qwen_harness || 'claude') : null;
  const title = qh ? `Qwen4 (${qwenPillMeta(qh).label} harness)` : (HARNESS[k] || k);
  return `<span class="hb hb-${esc(k)}" title="${esc(title)}">${svg}</span>`;
}

export const avatarsOn = () => S.tab_avatars !== false && store.get('avatars', true) !== false;

export function setAvatarsOn(on) {
  store.set('avatars', on ? null : false);
  sync();
  emit('state', S);
}

const GEN = /^gen:(\d{1,9})$/;
const FILE = /^[0-9a-f]{16}\.(png|jpg|gif|webp|svg)$/;
export const isImage = (t) => FILE.test(t?.avatar || '');

export function seedOf(t) {
  const folder = String(t.folder || '').replace(/[\\/]+$/, '').split(/[\\/]/).pop();
  const base = folder && folder !== '~' ? folder : t.id || t.name || 'tab';
  const v = GEN.exec(t.avatar || '');
  return v ? `${base}#${v[1]}` : base;
}

function inner(t) {
  if (isImage(t)) return `<img src="/avatar/${t.avatar}" alt="" draggable="false" decoding="async">`;
  return genSvg(seedOf(t));
}

const BUSY = new Set(['working', 'background', 'busy']);

export function avatarHtml(t, size = '') {
  const st = esc(t.state || '');
  return `<span class="av${size ? ' ' + size : ''}${BUSY.has(t.state) || t.busy ? ' busy' : ''}" data-tab="${esc(t.id)}"><span class="avi">${inner(t)}</span><span class="dot ${st}"></span>${hbadge(harnessOf(t))}</span>`;
}

export function paintAvatar(el, t, size = '') {
  if (!el) return;
  const key = t ? [t.avatar, seedOf(t), harnessOf(t), t.state, t.busy, size].join('|') : '';
  if (el._k === key) return;
  el._k = key;
  if (!t) { el.replaceChildren(); el.hidden = true; return; }
  el.hidden = false;
  el.innerHTML = avatarHtml(t, size);
}

function sync() {
  document.documentElement.classList.toggle('avon', avatarsOn());
}
on('state', sync);
sync();

function load(file) {
  return new Promise((res, rej) => {
    const url = URL.createObjectURL(file);
    const im = new Image();
    im.onload = () => { res({ im, url }); };
    im.onerror = () => { URL.revokeObjectURL(url); rej(new Error('that file is not an image the browser can read')); };
    im.src = url;
  });
}

export async function squarePng(file, px = 128) {
  const { im, url } = await load(file);
  try {
    const w = im.naturalWidth || 256, hh = im.naturalHeight || 256;
    const s = Math.min(w, hh);
    const c = document.createElement('canvas');
    c.width = c.height = px;
    const g = c.getContext('2d');
    g.imageSmoothingQuality = 'high';
    g.drawImage(im, (w - s) / 2, (hh - s) / 2, s, s, 0, 0, px, px);
    return c.toDataURL('image/png');
  } finally { URL.revokeObjectURL(url); }
}

export async function setFromFile(tabId, file) {
  if (!file) return false;
  if (!/^image\//.test(file.type) && !/\.(png|jpe?g|gif|webp|svg)$/i.test(file.name || '')) { toast('Pick an image file', 'warn'); return false; }
  if (file.size > 20 << 20) { toast('That image is over 20 MB', 'warn'); return false; }
  try {
    const data = await squarePng(file);
    const r = await tool('set_tab_avatar', { tab: tabId, data });
    if (r.ok === false || r.error || r.result?.error) { toast(r.error || r.result?.error || 'It did not work', 'error'); return false; }
    toast('Avatar set', 'ok');
    return true;
  } catch (e) { toast(e.message || 'It did not work', 'error'); return false; }
}

export function pickImage(tabId) {
  const inp = h('input', { type: 'file', accept: 'image/*', hidden: true });
  inp.addEventListener('change', () => { const f = inp.files?.[0]; inp.remove(); if (f) setFromFile(tabId, f); });
  inp.addEventListener('cancel', () => inp.remove());
  document.body.append(inp);
  inp.click();
}

const filesIn = (e) => !!e.dataTransfer?.types?.includes('Files');
let over = null;
function clearOver() { over?.classList.remove('drop'); over = null; }
addEventListener('dragover', (e) => {
  const a = filesIn(e) && e.target.closest?.('.av[data-tab]');
  if (!a) { clearOver(); return; }
  e.preventDefault();
  e.stopPropagation();
  e.dataTransfer.dropEffect = 'copy';
  if (over !== a) { clearOver(); over = a; a.classList.add('drop'); }
}, true);
addEventListener('dragleave', (e) => { if (over && !e.relatedTarget) clearOver(); }, true);
addEventListener('drop', (e) => {
  const a = filesIn(e) && e.target.closest?.('.av[data-tab]');
  clearOver();
  if (!a) return;
  e.preventDefault();
  e.stopPropagation();
  setFromFile(a.dataset.tab, e.dataTransfer.files?.[0]);
}, true);

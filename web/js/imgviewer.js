import { h, esc, icon, toast } from './util.js';
import { tool } from './conn.js';

const RASTER_EXT_RE = /\.(png|jpe?g|gif|webp|bmp)$/i;
const TRAILING_PUNCT_RE = /[.,)\]}:;!?"'`>]+$/;

function safeDecodeURI(s) {
  try {
    return decodeURIComponent(s);
  } catch {
    return s;
  }
}

function normalizeFileUri(raw) {
  let rest = raw.replace(/^file:\/\/localhost\//i, '/');
  if (rest === raw) rest = raw.replace(/^file:\/\//i, '');
  const decoded = safeDecodeURI(rest);
  if (/^\/[A-Za-z]:[\\/]/.test(decoded)) return decoded.slice(1);
  return decoded;
}

function normalizeCandidate(raw) {
  const s = String(raw || '').trim();
  if (!s) return null;
  if (/^(?:https?:|data:|mailto:|ftp:|\/\/)/i.test(s)) return null;
  let cleaned;
  if (/^file:\/\//i.test(s)) {
    cleaned = normalizeFileUri(s.replace(TRAILING_PUNCT_RE, ''));
  } else {
    cleaned = s
      .replace(/^[<"'`]+/, '')
      .replace(/[>"'`]+$/, '')
      .replace(TRAILING_PUNCT_RE, '');
  }
  if (cleaned.includes('\\ ')) cleaned = cleaned.replace(/\\ /g, ' ');
  if (!cleaned || cleaned.includes('\0')) return null;
  const isPosix = cleaned.startsWith('/') && !cleaned.startsWith('//');
  const isWin = /^[A-Za-z]:[\\/]/.test(cleaned);
  if (!isPosix && !isWin) return null;
  if (!RASTER_EXT_RE.test(cleaned)) return null;
  return cleaned;
}

function isBoundaryBefore(text, i) {
  if (i <= 0) return true;
  return /[\s(\[{<"'`=:,;]/.test(text[i - 1]);
}

/**
 * Extract unique local raster image paths from chat/transcript text.
 */
export function extractImagePaths(text) {
  const s = String(text || '');
  if (!s || !/\.(?:png|jpe?g|gif|webp|bmp)/i.test(s)) return [];
  const out = [];
  const seen = new Set();
  const push = (cand) => {
    const norm = normalizeCandidate(cand);
    if (norm && !seen.has(norm)) {
      seen.add(norm);
      out.push(norm);
    }
  };

  const n = s.length;
  let i = 0;
  while (i < n) {
    // 1. Skip remote URLs so their path portions are not matched as POSIX paths
    if (/^https?:\/\//i.test(s.slice(i, i + 8))) {
      while (i < n && !/[\s)\]>"'`]/.test(s[i])) i++;
      continue;
    }

    // 2. Markdown image or link: ![alt](target) or [label](target)
    if (s[i] === '[' || (s[i] === '!' && s[i + 1] === '[')) {
      const bStart = s[i] === '!' ? i + 1 : i;
      const close = s.indexOf(']', bStart + 1);
      if (close > bStart && s[close + 1] === '(') {
        const end = s.indexOf(')', close + 2);
        if (end > close + 2) {
          const rawTarget = s.slice(close + 2, end).trim();
          if (!rawTarget.includes('\n')) {
            let target = rawTarget;
            if (target.startsWith('<')) {
              const gt = target.indexOf('>');
              if (gt > 1) target = target.slice(1, gt);
            } else {
              target = target.replace(/\s+["'][^"']*["']\s*$/, '').trim();
            }
            if (normalizeCandidate(target)) {
              push(target);
              i = end + 1;
              continue;
            }
          }
        }
      }
    }

    // 3. file:// URI
    if (/^file:\/\//i.test(s.slice(i, i + 7))) {
      const start = i;
      i += 7;
      while (i < n && !/[\s)\]>"'`]/.test(s[i])) i++;
      push(s.slice(start, i));
      continue;
    }

    // 4. Quoted path (allows spaces)
    if (s[i] === '"' || s[i] === "'" || s[i] === '`') {
      const q = s[i];
      const innerStart = i + 1;
      if (innerStart < n && (s[innerStart] === '/' || /^[A-Za-z]:[\\/]/.test(s.slice(innerStart, innerStart + 3)))) {
        const end = s.indexOf(q, innerStart);
        if (end > innerStart) {
          const cand = s.slice(innerStart, end);
          if (!cand.includes('\n') && normalizeCandidate(cand)) {
            push(cand);
            i = end + 1;
            continue;
          }
        }
      }
    }

    // 5. Bare POSIX path
    if (s[i] === '/' && isBoundaryBefore(s, i)) {
      if (s[i + 1] === '/') {
        while (i < n && !/\s/.test(s[i])) i++;
        continue;
      }
      const start = i;
      i++;
      while (i < n) {
        if (s[i] === '\\' && s[i + 1] === ' ') {
          i += 2;
          continue;
        }
        if (/[\s"'`<>|]/.test(s[i])) break;
        i++;
      }
      push(s.slice(start, i));
      continue;
    }

    // 6. Bare Windows path
    if (/^[A-Za-z]:[\\/]/.test(s.slice(i, i + 3)) && isBoundaryBefore(s, i)) {
      const start = i;
      i += 3;
      while (i < n && !/[\s"'`<>|]/.test(s[i])) i++;
      push(s.slice(start, i));
      continue;
    }

    i++;
  }
  return out;
}

export function chatImageUrl(path) {
  const s = String(path || '');
  if (!s) return '';
  if (s.startsWith('/api/chat-image?') || s.startsWith('data:') || s.startsWith('blob:')) return s;
  return '/api/chat-image?path=' + encodeURIComponent(s);
}

export function chatImagePreviewUrl(url, maxDim, quality = 80) {
  const s = String(url || '');
  if (!s || !maxDim || !s.startsWith('/api/chat-image?')) return s;
  if (/[?&]w=/.test(s)) return s;
  return `${s}&w=${Math.round(maxDim)}&q=${Math.round(quality)}`;
}

export function fileNameOf(path) {
  const s = String(path || '');
  const parts = s.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] || s || 'image';
}

export function normalizeImageItem(item, fallbackSender = 'agent') {
  if (typeof item === 'string') {
    return {
      path: item,
      url: chatImageUrl(item),
      filename: fileNameOf(item),
      sender: fallbackSender === 'user' ? 'user' : 'agent',
      timestamp: null,
      caption: null,
      size_bytes: 0,
    };
  }
  const path = item.path || '';
  const url = item.url || chatImageUrl(path);
  return {
    path,
    url,
    filename: item.filename || fileNameOf(path || url),
    sender: item.sender === 'user' ? 'user' : 'agent',
    timestamp: item.timestamp || null,
    caption: item.caption || null,
    size_bytes: item.size_bytes || 0,
  };
}

export function renderInlineThumbsHtml(items, sender = 'agent', tabId = '') {
  if (!Array.isArray(items) || !items.length) return '';
  const seen = new Set();
  const norm = [];
  for (const raw of items) {
    const it = normalizeImageItem(raw, sender);
    const key = it.path || it.url;
    if (!key || seen.has(key)) continue;
    seen.add(key);
    norm.push(it);
  }
  if (!norm.length) return '';
  const btns = norm
    .map((it) => (
      `<button type="button" class="chat-img-btn" data-img-path="${esc(it.path)}" data-img-url="${esc(it.url)}" data-img-sender="${esc(it.sender)}" data-img-tab="${esc(tabId)}" title="${esc(it.filename)} · Click to view full image & history">`
      + `<img src="${esc(chatImagePreviewUrl(it.url, 480, 80))}" alt="${esc(it.filename)}" loading="lazy">`
      + `<span class="chat-img-cap">${esc(it.filename)}</span>`
      + `</button>`
    ))
    .join('');
  return `<div class="chat-imgs" data-sender="${esc(sender)}" data-tab="${esc(tabId)}">${btns}</div>`;
}

export function bindImageContainer(el, opts = {}) {
  if (!el || el._imgViewerBound) return;
  el._imgViewerBound = true;

  // Capture-phase error listener hides missing/unreadable thumbnails cleanly (CSP-safe)
  el.addEventListener('error', (e) => {
    const img = e.target;
    if (!(img instanceof HTMLImageElement)) return;
    const btn = img.closest('.chat-img-btn');
    if (!btn) return;
    const strip = btn.closest('.chat-imgs');
    btn.remove();
    if (strip && !strip.querySelector('.chat-img-btn')) strip.remove();
  }, true);

  el.addEventListener('click', (e) => {
    const btn = e.target.closest('.chat-img-btn');
    if (btn) {
      e.preventDefault();
      e.stopPropagation();
      const tabId = btn.dataset.imgTab || opts.getTabId?.() || '';
      const activePath = btn.dataset.imgPath || '';
      const activeUrl = btn.dataset.imgUrl || btn.querySelector('img')?.getAttribute('src') || '';
      const inlineImages = opts.getInlineImages?.() || [];
      openImageViewer({ tabId, activePath, activeUrl, inlineImages });
      return;
    }
    const localThumb = e.target.closest('.thumbs img');
    if (localThumb) {
      e.preventDefault();
      e.stopPropagation();
      const src = localThumb.getAttribute('src') || '';
      const tabId = opts.getTabId?.() || '';
      const inlineImages = opts.getInlineImages?.() || [];
      openImageViewer({ tabId, activePath: '', activeUrl: src, inlineImages });
    }
  });
}

function formatStamp(ts) {
  if (!ts) return '';
  const d = new Date(ts);
  if (Number.isNaN(d.getTime())) return String(ts);
  const now = new Date();
  const sameDay = d.getFullYear() === now.getFullYear()
    && d.getMonth() === now.getMonth()
    && d.getDate() === now.getDate();
  if (sameDay) {
    return d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  }
  return d.toLocaleString([], {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

function formatBytes(n) {
  if (!n || n <= 0) return '';
  if (n < 1024) return n + ' B';
  if (n < 1024 * 1024) return (n / 1024).toFixed(1) + ' KB';
  return (n / (1024 * 1024)).toFixed(1) + ' MB';
}

function sameImage(a, path, url) {
  if (!a) return false;
  if (path && a.path && a.path === path) return true;
  if (url && a.url && a.url === url) return true;
  if (path && a.path) {
    // Handle macOS /tmp vs /private/tmp canonicalization differences
    const stripPriv = (p) => p.replace(/^\/private(?=\/(?:tmp|var)\/)/, '');
    if (stripPriv(a.path) === stripPriv(path)) return true;
  }
  return false;
}

class ImageViewer {
  constructor() {
    this.el = null;
    this.open = false;
    this.tabId = '';
    this.items = [];
    this.filter = 'all';
    this.activeIdx = 0;
    this.zoomed = false;
    this.loading = false;
    this.reqSeq = 0;
    this._onKey = (e) => this.onKey(e);
  }

  ensureDom() {
    if (this.el) return;
    this.pillAll = h('button.imgv-pill', { type: 'button', 'aria-pressed': 'true', onclick: () => this.setFilter('all') }, 'All (0)');
    this.pillUser = h('button.imgv-pill', { type: 'button', 'aria-pressed': 'false', onclick: () => this.setFilter('user') }, 'User (0)');
    this.pillAgent = h('button.imgv-pill', { type: 'button', 'aria-pressed': 'false', onclick: () => this.setFilter('agent') }, 'Agent (0)');
    this.pills = h('div.imgv-pills', { role: 'group', 'aria-label': 'Filter images by sender' }, this.pillAll, this.pillUser, this.pillAgent);

    this.badge = h('span.imgv-badge');
    this.fname = h('span.imgv-fname');
    this.stamp = h('span.imgv-stamp');
    this.counter = h('span.imgv-cnt');
    this.meta = h('div.imgv-meta', {}, this.badge, this.fname, this.stamp, this.counter);

    this.zoomBtn = h('button.imgv-btn', { type: 'button', title: 'Toggle zoom (Z)', 'aria-label': 'Toggle zoom', onclick: () => this.toggleZoom() }, '1×');
    this.dlBtn = h('a.imgv-btn', { title: 'Download image', 'aria-label': 'Download image', download: '' }, 'Download');
    this.copyBtn = h('button.imgv-btn', { type: 'button', title: 'Copy local file path', 'aria-label': 'Copy path', onclick: () => this.copyPath() }, 'Copy path');
    this.closeBtn = h('button.imgv-btn.imgv-x', { type: 'button', title: 'Close (Esc)', 'aria-label': 'Close image viewer', html: icon('x'), onclick: () => this.close() });
    this.acts = h('div.imgv-acts', {}, this.zoomBtn, this.dlBtn, this.copyBtn, this.closeBtn);

    this.topBar = h('div.imgv-top', {}, this.pills, this.meta, this.acts);

    this.prevBtn = h('button.imgv-nav.prev', { type: 'button', title: 'Previous image (←)', 'aria-label': 'Previous image', onclick: (e) => { e.stopPropagation(); this.step(-1); } }, '‹');
    this.nextBtn = h('button.imgv-nav.next', { type: 'button', title: 'Next image (→)', 'aria-label': 'Next image', onclick: (e) => { e.stopPropagation(); this.step(1); } }, '›');
    this.imgWrap = h('div.imgv-img-wrap');
    this.img = h('img.imgv-img', {
      alt: '',
      onclick: (e) => { e.stopPropagation(); this.toggleZoom(); },
    });
    this.imgWrap.append(this.img);
    this.caption = h('div.imgv-cap', { hidden: true });
    this.empty = h('div.imgv-empty', { hidden: true });
    this.stage = h('div.imgv-stage', {
      onclick: (e) => {
        if (e.target === this.stage || e.target === this.imgWrap) this.close();
      },
    }, this.prevBtn, this.imgWrap, this.nextBtn, this.caption, this.empty);

    this.strip = h('div.imgv-strip', { role: 'listbox', 'aria-label': 'Image history thumbnails' });

    this.el = h('div.imgv', {
      role: 'dialog',
      'aria-modal': 'true',
      'aria-label': 'Session image history',
      hidden: true,
    }, this.topBar, this.stage, this.strip);
    document.body.append(this.el);
  }

  filtered() {
    if (this.filter === 'user') return this.items.filter((x) => x.sender === 'user');
    if (this.filter === 'agent') return this.items.filter((x) => x.sender === 'agent');
    return this.items;
  }

  current() {
    const list = this.filtered();
    if (!list.length) return null;
    const idx = Math.max(0, Math.min(this.activeIdx, list.length - 1));
    this.activeIdx = idx;
    return list[idx];
  }

  async show({ tabId = '', activePath = '', activeUrl = '', inlineImages = [], initialFilter = 'all' } = {}) {
    this.ensureDom();
    this.tabId = tabId || '';
    this.filter = ['all', 'user', 'agent'].includes(initialFilter) ? initialFilter : 'all';
    this.zoomed = false;
    this.loading = !!this.tabId;

    // Deduplicate and seed immediately from inline DOM images (instant open, zero flash)
    const seeded = [];
    const seen = new Set();
    const addSeed = (raw) => {
      const it = normalizeImageItem(raw);
      const key = it.path || it.url;
      if (!key || seen.has(key)) return;
      seen.add(key);
      seeded.push(it);
    };
    for (const raw of inlineImages) addSeed(raw);
    if (activePath || activeUrl) {
      if (!seeded.some((x) => sameImage(x, activePath, activeUrl))) {
        addSeed({ path: activePath, url: activeUrl || chatImageUrl(activePath), sender: 'agent' });
      }
    }
    this.items = seeded;

    const list = this.filtered();
    const found = (activePath || activeUrl)
      ? list.findIndex((x) => sameImage(x, activePath, activeUrl))
      : -1;
    this.activeIdx = found >= 0 ? found : Math.max(0, list.length - 1);

    this.open = true;
    this.el.hidden = false;
    document.addEventListener('keydown', this._onKey, true);
    this.paint();

    if (!this.tabId) return;
    const seq = ++this.reqSeq;
    try {
      const r = await tool('tab_images', { tab: this.tabId }, 15000);
      if (!this.open || seq !== this.reqSeq) return;
      const res = r?.result || r;
      const serverImgs = Array.isArray(res?.images)
        ? res.images.map((x) => normalizeImageItem(x, x.sender))
        : [];
      const wantedPath = this.current()?.path || activePath;
      const wantedUrl = this.current()?.url || activeUrl;

      // Merge server full-session images with any data:/blob: local attachments
      const merged = [...serverImgs];
      for (const localItem of seeded) {
        if ((localItem.url.startsWith('data:') || localItem.url.startsWith('blob:'))
          && !merged.some((m) => sameImage(m, localItem.path, localItem.url))) {
          merged.push(localItem);
        }
      }
      this.items = merged;
      const nextList = this.filtered();
      const nextIdx = (wantedPath || wantedUrl)
        ? nextList.findIndex((x) => sameImage(x, wantedPath, wantedUrl))
        : -1;
      this.activeIdx = nextIdx >= 0 ? nextIdx : Math.max(0, nextList.length - 1);
    } catch {
      // Keep seeded inline images if tool call fails
    } finally {
      if (seq === this.reqSeq) {
        this.loading = false;
        if (this.open) this.paint();
      }
    }
  }

  close() {
    if (!this.open) return;
    this.open = false;
    this.zoomed = false;
    this.reqSeq++;
    if (this.el) this.el.hidden = true;
    document.removeEventListener('keydown', this._onKey, true);
  }

  setFilter(next) {
    if (this.filter === next) return;
    const prev = this.current();
    this.filter = next;
    this.zoomed = false;
    const list = this.filtered();
    const keep = prev ? list.findIndex((x) => sameImage(x, prev.path, prev.url)) : -1;
    this.activeIdx = keep >= 0 ? keep : Math.max(0, list.length - 1);
    this.paint();
  }

  step(delta) {
    const list = this.filtered();
    if (list.length <= 1) return;
    this.activeIdx = (this.activeIdx + delta + list.length) % list.length;
    this.zoomed = false;
    this.paint();
  }

  selectIndex(idx) {
    const list = this.filtered();
    if (idx < 0 || idx >= list.length) return;
    this.activeIdx = idx;
    this.zoomed = false;
    this.paint();
  }

  toggleZoom() {
    if (!this.current()) return;
    this.zoomed = !this.zoomed;
    this.img.classList.toggle('zoomed', this.zoomed);
    this.imgWrap.classList.toggle('zoomed', this.zoomed);
    this.zoomBtn.textContent = this.zoomed ? '2×' : '1×';
    this.zoomBtn.classList.toggle('on', this.zoomed);
  }

  async copyPath() {
    const cur = this.current();
    if (!cur?.path) return toast('No local path for this image', 'info');
    try {
      await navigator.clipboard.writeText(cur.path);
      toast('Copied ' + cur.filename, 'ok');
    } catch {
      toast('Could not copy path', 'warn');
    }
  }

  onKey(e) {
    if (!this.open) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      this.close();
    } else if (e.key === 'ArrowLeft') {
      e.preventDefault();
      e.stopPropagation();
      this.step(-1);
    } else if (e.key === 'ArrowRight') {
      e.preventDefault();
      e.stopPropagation();
      this.step(1);
    } else if (e.key === 'z' || e.key === 'Z') {
      e.preventDefault();
      this.toggleZoom();
    }
  }

  paint() {
    const total = this.items.length;
    const userCount = this.items.filter((x) => x.sender === 'user').length;
    const agentCount = this.items.filter((x) => x.sender === 'agent').length;

    this.pillAll.textContent = `All (${total})`;
    this.pillUser.textContent = `User (${userCount})`;
    this.pillAgent.textContent = `Agent (${agentCount})`;
    this.pillAll.setAttribute('aria-pressed', String(this.filter === 'all'));
    this.pillUser.setAttribute('aria-pressed', String(this.filter === 'user'));
    this.pillAgent.setAttribute('aria-pressed', String(this.filter === 'agent'));

    const list = this.filtered();
    const cur = this.current();

    this.img.classList.toggle('zoomed', this.zoomed);
    this.imgWrap.classList.toggle('zoomed', this.zoomed);
    this.zoomBtn.textContent = this.zoomed ? '2×' : '1×';
    this.zoomBtn.classList.toggle('on', this.zoomed);

    if (!cur) {
      this.imgWrap.hidden = true;
      this.prevBtn.hidden = true;
      this.nextBtn.hidden = true;
      this.caption.hidden = true;
      this.badge.hidden = true;
      this.fname.textContent = '';
      this.stamp.textContent = '';
      this.counter.textContent = '0 / 0';
      this.zoomBtn.disabled = true;
      this.copyBtn.disabled = true;
      this.dlBtn.setAttribute('aria-disabled', 'true');
      this.dlBtn.removeAttribute('href');
      this.empty.hidden = false;
      this.empty.textContent = this.loading
        ? 'Loading session images…'
        : total === 0
          ? 'No images shared in this session yet.'
          : `No images from ${this.filter === 'user' ? 'User' : 'Agent'} in this session.`;
      this.strip.replaceChildren();
      this.strip.hidden = true;
      return;
    }

    this.empty.hidden = true;
    this.imgWrap.hidden = false;
    this.badge.hidden = false;
    this.badge.textContent = cur.sender === 'user' ? 'You' : 'Agent';
    this.badge.className = 'imgv-badge ' + (cur.sender === 'user' ? 'is-user' : 'is-agent');
    this.fname.textContent = cur.filename;
    this.fname.title = cur.path || cur.filename;
    const metaParts = [formatStamp(cur.timestamp), formatBytes(cur.size_bytes)].filter(Boolean);
    this.stamp.textContent = metaParts.join(' · ');
    this.counter.textContent = `${this.activeIdx + 1} / ${list.length}`;

    this.zoomBtn.disabled = false;
    this.copyBtn.disabled = !cur.path;
    this.dlBtn.removeAttribute('aria-disabled');
    this.dlBtn.href = cur.url;
    this.dlBtn.download = cur.filename || 'image.png';

    const viewSrc = window.innerWidth <= 900
      ? chatImagePreviewUrl(cur.url, 1600, 85)
      : cur.url;
    if (this.img.getAttribute('src') !== viewSrc) {
      this.img.src = viewSrc;
    }
    this.img.alt = cur.filename;

    this.prevBtn.hidden = list.length <= 1;
    this.nextBtn.hidden = list.length <= 1;

    if (cur.caption) {
      this.caption.hidden = false;
      this.caption.textContent = cur.caption;
    } else {
      this.caption.hidden = true;
    }

    this.strip.hidden = list.length === 0;
    const thumbs = list.map((it, idx) => {
      const on = idx === this.activeIdx;
      return h('button.imgv-thumb' + (on ? '.on' : ''), {
        type: 'button',
        role: 'option',
        'aria-selected': String(on),
        title: `${it.sender === 'user' ? 'You' : 'Agent'} · ${it.filename}`,
        onclick: () => this.selectIndex(idx),
      },
      h('img', { src: chatImagePreviewUrl(it.url, 180, 76), alt: it.filename, loading: 'lazy' }),
      h('span.imgv-dot.' + (it.sender === 'user' ? 'is-user' : 'is-agent'), {
        title: it.sender === 'user' ? 'Shared by You' : 'Shared by Agent',
      }));
    });
    this.strip.replaceChildren(...thumbs);
    const activeThumb = thumbs[this.activeIdx];
    if (activeThumb) {
      requestAnimationFrame(() => {
        activeThumb.scrollIntoView({ behavior: 'smooth', inline: 'center', block: 'nearest' });
      });
    }
  }
}

const viewer = new ImageViewer();

export function openImageViewer(opts) {
  return viewer.show(opts);
}

export function closeImageViewer() {
  viewer.close();
}

import { h, icon, toast } from './util.js';
import { tool } from './conn.js';

const MAX_DISPLAY_LEN = 260;

export function isMac() {
  const plat = navigator.userAgentData?.platform || navigator.platform || navigator.userAgent || '';
  return /Mac|iPhone|iPad|iPod/i.test(plat);
}

export function isImmediateClick(e) {
  return !!(e && (isMac() ? e.metaKey : e.ctrlKey));
}

export function isLocalClient() {
  if (window.__GODTERM_DESKTOP__) return true;
  const host = (location.hostname || '').toLowerCase();
  return host === 'localhost' || host === '127.0.0.1' || host === '::1' || host === '[::1]';
}

export function sanitizeHttpUrl(raw) {
  if (typeof raw !== 'string') return null;
  const s = raw.trim();
  if (!s || s.length > 8192) return null;
  if (/[\u0000-\u001f\u007f\s"]/.test(s)) return null;
  let u;
  try {
    u = new URL(s);
  } catch {
    return null;
  }
  if (u.protocol !== 'http:' && u.protocol !== 'https:') return null;
  if (!u.hostname) return null;
  const schemeEnd = s.indexOf('://');
  const pathStart = schemeEnd >= 0 ? s.indexOf('/', schemeEnd + 3) : -1;
  const qStart = schemeEnd >= 0 ? s.indexOf('?', schemeEnd + 3) : -1;
  const hStart = schemeEnd >= 0 ? s.indexOf('#', schemeEnd + 3) : -1;
  const cuts = [pathStart, qStart, hStart].filter((i) => i >= 0);
  const originEnd = cuts.length ? Math.min(...cuts) : s.length;
  return {
    url: s,
    origin: s.slice(0, originEnd),
    rest: s.slice(originEnd),
  };
}

let styled = false;
function ensureStyle() {
  if (styled) return;
  styled = true;
  document.head.append(h('style', { id: 'gt-links-css' }, `
.xterm .xterm-cursor-pointer{cursor:pointer!important}
.gt-link-tip{position:fixed;z-index:88;max-width:min(540px,calc(100vw - 24px));display:flex;align-items:center;gap:8px;padding:4px 9px;border-radius:7px;border:1px solid color-mix(in srgb,var(--text) 12%,var(--line));background:color-mix(in srgb,var(--panel) 94%,transparent);backdrop-filter:blur(8px);-webkit-backdrop-filter:blur(8px);box-shadow:0 6px 20px rgba(0,0,0,.32);font-size:11.5px;line-height:1.3;color:var(--text);pointer-events:none;user-select:none;opacity:0;transform:translateY(2px);transition:opacity .1s ease,transform .1s ease}
.gt-link-tip.on{opacity:1;transform:translateY(0)}
.gt-link-tip-url{font-family:ui-monospace,"SF Mono",Menlo,monospace;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;min-width:0;flex:1 1 auto}
.gt-link-tip-hint{flex:none;color:var(--dim);font-size:10.5px;white-space:nowrap;padding-left:6px;border-left:1px solid var(--line)}
.gt-link-pop{position:fixed;z-index:96;width:min(420px,calc(100vw - 24px));padding:14px 15px 12px;border-radius:12px;border:1px solid color-mix(in srgb,var(--text) 14%,var(--line));background:var(--panel);color:var(--text);box-shadow:0 16px 44px rgba(0,0,0,.46),0 2px 8px rgba(0,0,0,.24);display:flex;flex-direction:column;gap:10px;outline:none}
.gt-link-pop-h{display:flex;align-items:center;gap:8px;min-width:0}
.gt-link-pop-ic{flex:none;display:inline-grid;place-items:center;width:24px;height:24px;border-radius:7px;background:color-mix(in srgb,var(--accent) 16%,var(--panel2));color:var(--accent)}
.gt-link-pop-ic svg{width:14px;height:14px;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
.gt-link-pop-t{flex:1;min-width:0;font-size:13.5px;font-weight:600;line-height:1.25;color:var(--text)}
.gt-link-pop-x{flex:none;width:26px;height:26px;min-height:26px;padding:0;border:0;border-radius:7px;background:none;color:var(--dim);display:inline-grid;place-items:center;cursor:pointer}
.gt-link-pop-x:hover{background:var(--panel2);color:var(--text)}
.gt-link-pop-x svg{width:14px;height:14px;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
.gt-link-urlbox{padding:8px 10px;border-radius:8px;border:1px solid var(--line);background:var(--bg);font:12px/1.45 ui-monospace,"SF Mono",Menlo,"Cascadia Mono",monospace;word-break:break-all;max-height:120px;overflow-y:auto;user-select:text;-webkit-user-select:text;color:var(--dim)}
.gt-link-origin{color:var(--text);font-weight:600}
.gt-link-more{align-self:flex-start;margin-top:-4px;padding:0 2px;border:0;background:none;color:var(--accent);font:11.5px/1.3 inherit;cursor:pointer}
.gt-link-more:hover{text-decoration:underline}
.gt-link-acts{display:flex;align-items:center;gap:7px;flex-wrap:wrap}
.gt-link-acts .btn{min-height:34px;padding:0 12px;font-size:12.5px;border-radius:8px;cursor:pointer}
.gt-link-acts .btn.pri{flex:0 0 auto;padding:0 15px}
.gt-link-acts .btn.copy{flex:0 0 auto}
.gt-link-acts .btn.cancel{flex:0 0 auto;margin-left:auto;background:none;border-color:transparent;color:var(--dim)}
.gt-link-acts .btn.cancel:hover{background:var(--panel2);color:var(--text)}
.gt-link-acts .btn svg{width:13px;height:13px;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
.gt-link-tip-foot{font-size:11px;color:var(--dim);line-height:1.3;padding-top:2px;border-top:1px solid var(--line-soft)}
`));
}

function openViaWindow(uri) {
  try {
    window.open(uri, '_blank', 'noopener,noreferrer');
    return true;
  } catch {
    return false;
  }
}

export async function openLinkNow(rawUri) {
  const parsed = sanitizeHttpUrl(rawUri);
  if (!parsed) {
    toast('Only http and https links can be opened', 'error');
    return false;
  }
  const uri = parsed.url;

  // Remote browser / phone: open synchronously on the user's device to avoid popup blockers.
  if (!isLocalClient()) {
    const ok = openViaWindow(uri);
    if (!ok) toast('Could not open link in browser', 'error');
    return ok;
  }

  // Local desktop or loopback browser: invoke backend cross-OS launcher first.
  try {
    const res = await tool('open_url', { url: uri }, 10000);
    if (res && res.ok) return true;
  } catch {}

  // Fallback 1: macOS GodTerm.app native WKWebView bridge if WS is unavailable.
  if (window.__GODTERM_DESKTOP__ && window.webkit?.messageHandlers?.gtHost) {
    try {
      window.webkit.messageHandlers.gtHost.postMessage('openUrl:' + uri);
      return true;
    } catch {}
  }

  // Fallback 2: browser window.open.
  const ok = openViaWindow(uri);
  if (!ok) toast('Could not open link in default browser', 'error');
  return ok;
}

async function copyText(text) {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {}
  try {
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.setAttribute('readonly', '');
    ta.style.cssText = 'position:fixed;left:-9999px;top:0;opacity:0';
    document.body.append(ta);
    ta.select();
    const ok = document.execCommand('copy');
    ta.remove();
    return ok;
  } catch {
    return false;
  }
}

// --- Hover preview pill ---
let tipEl = null;
let tipHideT = 0;

function showHoverTip(uri, anchorEl) {
  ensureStyle();
  if (activePop) return;
  const parsed = sanitizeHttpUrl(uri);
  if (!parsed) return;
  clearTimeout(tipHideT);
  if (!tipEl) {
    tipEl = h('div.gt-link-tip', { 'aria-hidden': 'true' },
      h('span.gt-link-tip-url'),
      h('span.gt-link-tip-hint'),
    );
    document.body.append(tipEl);
  }
  tipEl.children[0].textContent = parsed.url;
  tipEl.children[1].textContent = isMac() ? 'Click · ⌘+Click now' : 'Click · Ctrl+Click now';

  const r = anchorEl?.getBoundingClientRect?.();
  const vw = innerWidth, vh = innerHeight;
  const left = r ? Math.max(10, Math.min(r.left + 8, vw - 220)) : 12;
  const bottom = r ? Math.max(10, vh - r.bottom + 8) : 12;
  tipEl.style.left = left + 'px';
  tipEl.style.bottom = bottom + 'px';
  tipEl.style.top = 'auto';
  tipEl.classList.add('on');
}

function hideHoverTip() {
  clearTimeout(tipHideT);
  if (!tipEl) return;
  tipEl.classList.remove('on');
  tipHideT = setTimeout(() => {
    if (tipEl && !tipEl.classList.contains('on')) {
      tipEl.remove();
      tipEl = null;
    }
  }, 140);
}

// --- Confirmation popover ---
let activePop = null;

export function closeLinkConfirm(restoreFocus = false) {
  if (!activePop) return;
  const { el, off, restore } = activePop;
  activePop = null;
  off();
  el.remove();
  if (restoreFocus) restore?.();
}

function placePopover(el, event) {
  const vw = innerWidth, vh = innerHeight;
  const w = el.offsetWidth || 380;
  const hh = el.offsetHeight || 190;
  const pad = 12;

  if (!event || typeof event.clientX !== 'number' || typeof event.clientY !== 'number' || vw < 520) {
    el.style.left = Math.max(pad, Math.round((vw - w) / 2)) + 'px';
    el.style.top = Math.max(pad, Math.round((vh - hh) / 2)) + 'px';
    return;
  }

  let x = event.clientX - Math.round(w * 0.25);
  x = Math.max(pad, Math.min(x, vw - w - pad));

  let y = event.clientY + 14;
  if (y + hh + pad > vh) {
    y = Math.max(pad, event.clientY - hh - 14);
  }
  el.style.left = x + 'px';
  el.style.top = y + 'px';
}

export function showLinkConfirm(rawUri, opts = {}) {
  ensureStyle();
  hideHoverTip();
  closeLinkConfirm(false);

  const parsed = sanitizeHttpUrl(rawUri);
  if (!parsed) {
    toast('Only http and https links can be opened', 'error');
    return;
  }

  const uri = parsed.url;
  const restore = () => { try { opts.term?.focus?.(); } catch {} };

  const titleId = 'gt-link-pop-title';
  const closeBtn = h('button.gt-link-pop-x', {
    type: 'button',
    'aria-label': 'Cancel',
    title: 'Cancel (Esc)',
    onclick: () => closeLinkConfirm(true),
    html: icon('x'),
  });

  const isLong = uri.length > MAX_DISPLAY_LEN;
  let expanded = !isLong;

  const urlBox = h('div.gt-link-urlbox', { title: uri });
  const renderUrl = () => {
    urlBox.replaceChildren();
    if (expanded || !isLong) {
      urlBox.append(h('span.gt-link-origin', {}, parsed.origin), parsed.rest);
    } else {
      const originShown = parsed.origin.slice(0, MAX_DISPLAY_LEN);
      const rem = Math.max(0, MAX_DISPLAY_LEN - originShown.length);
      const tail = parsed.rest.slice(0, rem);
      urlBox.append(h('span.gt-link-origin', {}, originShown), tail + '…');
    }
  };
  renderUrl();

  const moreBtn = isLong
    ? h('button.gt-link-more', {
        type: 'button',
        onclick: () => {
          expanded = !expanded;
          moreBtn.textContent = expanded ? 'Show less' : `Show full URL (${uri.length} chars)`;
          renderUrl();
          placePopover(el, opts.event);
        },
      }, `Show full URL (${uri.length} chars)`)
    : null;

  const openBtn = h('button.btn.pri', {
    type: 'button',
    onclick: () => {
      closeLinkConfirm(false);
      openLinkNow(uri);
    },
  }, h('span', { html: icon('ext') }), 'Open');

  const copyBtn = h('button.btn.copy', {
    type: 'button',
    onclick: async () => {
      const ok = await copyText(uri);
      toast(ok ? 'URL copied' : 'Could not copy URL', ok ? 'ok' : 'error');
      closeLinkConfirm(true);
    },
  }, h('span', { html: icon('copy') }), 'Copy URL');

  const cancelBtn = h('button.btn.cancel', {
    type: 'button',
    onclick: () => closeLinkConfirm(true),
  }, 'Cancel');

  const tipText = isMac() ? 'Tip: ⌘+Click opens immediately' : 'Tip: Ctrl+Click opens immediately';

  const el = h('div.gt-link-pop', {
    role: 'dialog',
    'aria-modal': 'true',
    'aria-labelledby': titleId,
    tabindex: '-1',
  },
    h('div.gt-link-pop-h', {},
      h('span.gt-link-pop-ic', { html: icon('ext') }),
      h('span.gt-link-pop-t', { id: titleId }, 'Open link in default browser?'),
      closeBtn,
    ),
    urlBox,
    moreBtn,
    h('div.gt-link-acts', {}, openBtn, copyBtn, cancelBtn),
    h('div.gt-link-tip-foot', {}, tipText),
  );

  document.body.append(el);
  placePopover(el, opts.event);

  const onDown = (e) => {
    if (!el.contains(e.target)) closeLinkConfirm(false);
  };
  const onKey = (e) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      closeLinkConfirm(true);
    }
  };
  const onGone = () => closeLinkConfirm(false);

  // Defer pointerdown binding by a tick so the triggering click sequence never self-dismisses.
  const bindT = setTimeout(() => {
    if (activePop?.el === el) document.addEventListener('pointerdown', onDown, true);
  }, 0);
  document.addEventListener('keydown', onKey, true);
  addEventListener('resize', onGone);
  addEventListener('blur', onGone);

  activePop = {
    el,
    restore,
    off: () => {
      clearTimeout(bindT);
      document.removeEventListener('pointerdown', onDown, true);
      document.removeEventListener('keydown', onKey, true);
      removeEventListener('resize', onGone);
      removeEventListener('blur', onGone);
    },
  };

  openBtn.focus();
}

/**
 * Create a unified link handler for an xterm.js Terminal instance.
 *
 * Handles both:
 *  - OSC-8 hyperlinks via Terminal({ linkHandler: links.linkHandler })
 *  - Plain URLs via WebLinksAddon registered in links.attach(term)
 *
 * UX:
 *  - Plain click: opens confirmation popover (Open / Copy URL / Cancel)
 *  - Cmd+Click (macOS) / Ctrl+Click (Linux/Windows): opens immediately
 *  - Hover: pointer cursor + non-intrusive URL preview pill
 *  - Mouse reporting (TUI apps): cleanly intercepts hovered link clicks without leaking to PTY
 */
export function createTerminalLinks() {
  ensureStyle();
  let term = null;
  let hoveredUri = null;
  let downPos = null;
  let lastEvent = null;

  const hover = (event, uri) => {
    hoveredUri = uri || null;
    if (uri && term?.element && !matchMedia('(pointer:coarse)').matches) showHoverTip(uri, term.element);
  };

  const leave = () => {
    hoveredUri = null;
    hideHoverTip();
  };

  let downImmediate = false;

  const activate = (event, uri) => {
    if (event && event === lastEvent) return;
    lastEvent = event || null;

    // Only activate on primary button clicks (ignore right/middle click).
    if (event && typeof event.button === 'number' && event.button !== 0) return;

    // Do not activate when the user dragged to select text across a link.
    if (downPos && event && typeof event.clientX === 'number' && typeof event.clientY === 'number') {
      const dist = Math.hypot(event.clientX - downPos.x, event.clientY - downPos.y);
      if (dist > 5) return;
    }

    hideHoverTip();
    const immediate = isImmediateClick(event) || downImmediate;
    downImmediate = false;

    if (immediate) {
      openLinkNow(uri);
    } else {
      showLinkConfirm(uri, { event, term });
    }
  };

  const linkHandler = {
    allowNonHttpProtocols: false,
    activate,
    hover,
    leave,
  };

  const attach = (t) => {
    term = t;
    try {
      if (typeof WebLinksAddon !== 'undefined' && WebLinksAddon.WebLinksAddon) {
        t.loadAddon(new WebLinksAddon.WebLinksAddon(activate, { hover, leave }));
      }
    } catch {}

    const root = t.element;
    if (!root) return;

    root.addEventListener('mousedown', (e) => {
      downPos = { x: e.clientX, y: e.clientY };
      downImmediate = isImmediateClick(e);
      hideHoverTip();
    }, true);

    root.addEventListener('wheel', () => {
      hideHoverTip();
    }, { capture: true, passive: true });

    root.addEventListener('mouseleave', () => {
      hoveredUri = null;
      hideHoverTip();
    });

    // Attach on .xterm-screen in bubbling phase (after xterm Linkifier._handleMouseDown,
    // before .xterm's mouse-reporting listener) so clicking or Cmd/Ctrl+Clicking a hovered
    // link in a mouse-reporting TUI works smoothly without leaking a click to the TUI app.
    const screen = root.querySelector('.xterm-screen');
    if (screen) {
      screen.addEventListener('mousedown', (e) => {
        if (!hoveredUri || e.button !== 0 || e.shiftKey || e.altKey) return;
        const mouseActive = t.modes?.mouseTrackingMode && t.modes.mouseTrackingMode !== 'none';
        if (mouseActive || isImmediateClick(e)) {
          e.stopPropagation();
          if (isImmediateClick(e)) e.preventDefault();
          t.focus();
        }
      });
    }
  };

  return { linkHandler, attach };
}

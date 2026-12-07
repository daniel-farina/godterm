import { $, h, icon, fuzzy, shortPath, toast } from './util.js';
import { S } from './state.js';
import { panes } from './term.js';
import { getGroupMode, setGroupMode } from './tabs.js';
import { privacyState, setEmailsOn, setBlurList, setBlurConsole, setDemoPrivacy, tabAccountTitle } from './emails.js';

let root = null;
let inputEl = null;
let listEl = null;
let items = [];
let idx = 0;

const isMac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/i.test(navigator.platform || navigator.userAgent || '');
const mod = isMac ? '⌘' : 'Ctrl+';

function buildItems(q) {
  const out = [];
  const curId = panes.focused()?.id;
  for (const t of S.tabs || []) {
    const folder = t.folder ? shortPath(t.folder) : '';
    const acct = tabAccountTitle(t);
    const sub = [folder, acct, t.state].filter(Boolean).join(' · ');
    const hay = [t.name, t.folder, acct, t.account_label, t.model, t.id, t.state].filter(Boolean).join(' ');
    if (!q || fuzzy(hay, q)) {
      out.push({
        group: 'Tabs',
        title: t.name || t.id,
        sub,
        dot: t.state || 'idle',
        kbd: t.id === curId ? 'Active' : '',
        run: () => panes.show(t.id),
      });
    }
  }

  const priv = privacyState();
  const allPriv = priv.hideEmail && priv.blurList && priv.blurConsole;
  const actions = [
    { title: 'Approvals inbox', sub: 'Review & batch-approve waiting tabs', ic: 'check', kbd: mod + '⇧A', run: () => $('#b-appr')?.click() },
    { title: 'Review git diff', sub: 'Inspect changes & send review note to active tab', ic: 'git', kbd: mod + '⇧D', run: () => { const id = panes.focused()?.id; if (id) import('./diff.js').then((m) => m.diffDrawer(id)); } },
    {
      title: getGroupMode() === 'project' ? 'Sidebar: Group by Account' : 'Sidebar: Group by Project Workspaces',
      sub: getGroupMode() === 'project' ? 'Switch sidebar back to account grouping' : 'Group tabs by project repo, git branch, and quick + launch',
      ic: 'apps',
      kbd: '',
      run: () => setGroupMode(getGroupMode() === 'project' ? 'account' : 'project'),
    },
    { title: 'New tab', sub: 'Open a new agent session', ic: 'plus', kbd: '', run: () => $('#b-newtab')?.click() },
    { title: 'Toggle Assistant', sub: 'Show or hide the Assistant panel', ic: 'chat', kbd: '', run: () => $('#b-chat')?.click() },
    { title: 'Toggle Chat view / Live terminal', sub: 'Switch active tab view mode', ic: 'reader', kbd: '', run: () => $('#b-reader')?.click() },
    { title: 'This tab options & Browser', sub: 'Open Browser, Git, Model, Loops & Avatar', ic: 'more', kbd: '', run: () => $('#b-tabmenu')?.click() },
    { title: 'Sessions & archived tabs', sub: 'Browse history and restore closed tabs', ic: 'history', kbd: '', run: () => $('#b-sessions')?.click() },
    { title: 'Apps', sub: 'Everything built on this machine', ic: 'apps', kbd: '', run: () => $('#b-apps')?.click() },
    { title: 'Split pane right (half view)', sub: 'Split focused pane side by side — or drag any tab onto a pane edge', ic: 'split', kbd: isMac ? '⌘D' : 'Ctrl+⇧\\', run: () => panes.splitFocused('right') },
    { title: 'Split pane down (horizontal)', sub: 'Split focused pane top and bottom', ic: 'split', kbd: isMac ? '⌘⌥D' : 'Ctrl+Alt+\\', run: () => panes.splitFocused('bottom') },
    ...(panes.n > 1 ? [{ title: 'Close focused split pane', sub: 'Collapse this split and keep the tab running in the sidebar', ic: 'x', kbd: '', run: () => panes.closePane(panes.cur) }] : []),
    { title: 'Split panes / Layout preset', sub: 'Cycle 1 / 2 / 4 pane layout presets', ic: 'split', kbd: '', run: () => $('#b-split')?.click() },
    { title: 'Settings', sub: 'Accounts, Assistant, Themes, Voice & Remote', ic: 'gear', kbd: mod + ',', run: () => $('#b-gear')?.click() },
    {
      title: allPriv ? 'Privacy: Show everything' : 'Privacy: Demo mode (hide all)',
      sub: allPriv ? 'Reveal emails, conversation list & console' : 'Hide emails and blur conversations + console for screenshots',
      ic: allPriv ? 'eye' : 'privacy',
      kbd: mod + '⇧P',
      run: () => setDemoPrivacy(!allPriv),
    },
    {
      title: priv.hideEmail ? 'Privacy: Show account emails' : 'Privacy: Hide account emails',
      sub: 'Toggle email visibility across the UI',
      ic: priv.hideEmail ? 'eye' : 'eyeoff',
      kbd: '',
      run: () => setEmailsOn(priv.hideEmail),
    },
    {
      title: priv.blurList ? 'Privacy: Unblur conversation list' : 'Privacy: Blur conversation list',
      sub: 'Blur sidebar tab names, previews & folders',
      ic: priv.blurList ? 'eye' : 'eyeoff',
      kbd: '',
      run: () => setBlurList(!priv.blurList),
    },
    {
      title: priv.blurConsole ? 'Privacy: Unblur console output' : 'Privacy: Blur console output',
      sub: 'Blur terminal, chat view & assistant messages',
      ic: priv.blurConsole ? 'eye' : 'eyeoff',
      kbd: '',
      run: () => setBlurConsole(!priv.blurConsole),
    },
  ];
  for (const a of actions) {
    if (!q || fuzzy(a.title + ' ' + a.sub, q)) {
      out.push({ group: 'Actions', ...a });
    }
  }

  const themes = window.gtTheme?.list?.() || [];
  const activeTheme = window.gtTheme?.active?.()?.id;
  for (const th of themes) {
    const title = 'Theme: ' + (th.name || th.id);
    if (q && fuzzy(title + ' ' + (th.mode || ''), q)) {
      out.push({
        group: 'Themes',
        title,
        sub: th.id === activeTheme ? 'Current theme' : (th.mode || 'Switch theme'),
        ic: 'sun',
        kbd: th.id === activeTheme ? 'On' : '',
        run: () => window.gtTheme?.apply?.(th.id),
      });
    }
  }
  return out;
}

function paint() {
  const q = (inputEl?.value || '').trim();
  items = buildItems(q);
  if (idx >= items.length) idx = Math.max(0, items.length - 1);
  listEl.replaceChildren();
  if (!items.length) {
    listEl.append(h('div.cmdk-empty', {}, 'No matching tabs or commands'));
    return;
  }
  let lastGroup = '';
  items.forEach((it, i) => {
    if (it.group !== lastGroup) {
      lastGroup = it.group;
      listEl.append(h('div.cmdk-grp', {}, it.group));
    }
    const lead = it.dot
      ? h('span.dot.' + it.dot)
      : h('span.cmdk-ic', { html: icon(it.ic || 'search') });
    const row = h('button.cmdk-item' + (i === idx ? '.on' : ''), {
      type: 'button',
      role: 'option',
      'aria-selected': String(i === idx),
      onmouseenter: () => {
        if (idx === i) return;
        idx = i;
        syncActive();
      },
      onclick: () => runAt(i),
    },
      lead,
      h('span.cmdk-tx', {}, h('b', {}, it.title), it.sub ? h('small', {}, it.sub) : null),
      it.kbd ? h('kbd.cmdk-k', {}, it.kbd) : null);
    listEl.append(row);
  });
}

function syncActive() {
  const rows = listEl.querySelectorAll('.cmdk-item');
  rows.forEach((el, i) => {
    const on = i === idx;
    el.classList.toggle('on', on);
    el.setAttribute('aria-selected', String(on));
    if (on) el.scrollIntoView({ block: 'nearest' });
  });
}

function runAt(i) {
  const it = items[i];
  closePalette();
  if (it) it.run();
}

export function closePalette() {
  if (!root || root.hidden) return;
  root.hidden = true;
}

export function openPalette() {
  if (!root) {
    inputEl = h('input.cmdk-in', {
      type: 'search',
      placeholder: 'Jump to tab, run action, or switch theme…',
      autocomplete: 'off',
      spellcheck: false,
      oninput: () => { idx = 0; paint(); },
      onkeydown: (e) => {
        if (e.key === 'Escape') { e.preventDefault(); closePalette(); }
        else if (e.key === 'ArrowDown') { e.preventDefault(); if (items.length) { idx = (idx + 1) % items.length; syncActive(); } }
        else if (e.key === 'ArrowUp') { e.preventDefault(); if (items.length) { idx = (idx - 1 + items.length) % items.length; syncActive(); } }
        else if (e.key === 'Enter') { e.preventDefault(); if (items.length) runAt(idx); }
      },
    });
    listEl = h('div.cmdk-list', { role: 'listbox' });
    const box = h('div.cmdk-box', { onclick: (e) => e.stopPropagation() },
      h('div.cmdk-head', {}, h('span.cmdk-ic', { html: icon('search') }), inputEl, h('kbd.cmdk-k', {}, 'Esc')),
      listEl,
      h('div.cmdk-foot', {}, h('span', {}, '↑↓ navigate · ↵ select'), h('kbd.cmdk-k', {}, mod + 'K')));
    root = h('div.cmdk', { id: 'cmdk', role: 'dialog', 'aria-modal': 'true', 'aria-label': 'Command palette', hidden: true, onclick: closePalette }, box);
    document.body.append(root);
  }
  root.hidden = false;
  inputEl.value = '';
  idx = 0;
  paint();
  requestAnimationFrame(() => inputEl.focus());
}

export function initPalette() {
  addEventListener('keydown', (e) => {
    const m = isMac ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey;
    if (m && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      if (root && !root.hidden) closePalette();
      else openPalette();
    } else if (m && !e.altKey && e.shiftKey && e.key.toLowerCase() === 'a') {
      e.preventDefault();
      $('#b-appr')?.click();
    } else if (m && !e.altKey && e.shiftKey && e.key.toLowerCase() === 'd') {
      e.preventDefault();
      const id = panes.focused()?.id;
      if (id) import('./diff.js').then((m) => m.diffDrawer(id));
    } else if (m && !e.altKey && e.shiftKey && e.key.toLowerCase() === 'p') {
      e.preventDefault();
      const st = privacyState();
      const next = !(st.hideEmail && st.blurList && st.blurConsole);
      setDemoPrivacy(next);
      toast(next ? 'Demo privacy mode ON' : 'Privacy filters OFF', 'info');
    } else if (isMac && e.metaKey && !e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'd') {
      e.preventDefault();
      panes.splitFocused('right');
    } else if (isMac && e.metaKey && !e.ctrlKey && !e.shiftKey && e.altKey && e.code === 'KeyD') {
      e.preventDefault();
      panes.splitFocused('bottom');
    } else if (!isMac && e.ctrlKey && e.shiftKey && !e.altKey && !e.metaKey && e.code === 'Backslash') {
      e.preventDefault();
      panes.splitFocused('right');
    } else if (!isMac && e.ctrlKey && e.altKey && !e.shiftKey && !e.metaKey && e.code === 'Backslash') {
      e.preventDefault();
      panes.splitFocused('bottom');
    } else if (m && !e.altKey && !e.shiftKey && e.key >= '1' && e.key <= '9') {
      if (!/INPUT|TEXTAREA/.test(document.activeElement?.tagName || '')) {
        const rows = [...document.querySelectorAll('#list .row[data-id]')];
        const target = rows[Number(e.key) - 1];
        if (target?.dataset.id) {
          e.preventDefault();
          panes.show(target.dataset.id);
        }
      }
    } else if (m && !e.altKey && !e.shiftKey && e.key === ',') {
      if (!/INPUT|TEXTAREA/.test(document.activeElement?.tagName || '')) {
        e.preventDefault();
        $('#b-gear')?.click();
      }
    }
  });
}

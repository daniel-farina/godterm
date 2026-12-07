import { h, on, toast, pctClass, icon, emit, words, skeleton, failRow } from './util.js';
import { send, tool } from './conn.js';
import { accountTitle, accountSub, customAccountLabel, emailToggle } from './emails.js';
import { openSheet, closeSheet, sheetKind } from './sheet.js';
import { HCOLOR, HARNESS, hlogo, qwenPillHtml } from './avatar.js';
import { S } from './state.js';
import { panes } from './term.js';
import { renderQwen4Panel, qwen4Sheet, activeQwenHarness } from './qwen4.js';

let seq = 0;
const waits = new Map();
let view = null;
const mounts = new Set();

function repaintAll() {
  for (const m of [...mounts]) {
    if (!m.el.isConnected && m !== sheetMount) {
      mounts.delete(m);
      continue;
    }
    m.paint();
  }
}

on('msg:accounts', (m) => {
  if (m.view) view = m.view;
  const w = m.id != null && waits.get(m.id);
  if (w) { waits.delete(m.id); w(m); return; }
  if (m.op === 'view') repaintAll();
});
on('conn', (s) => {
  if (s === 'live' && mounts.size) ask({ op: 'watch', on: true }).then(() => repaintAll());
});

function ask(frame, ms = 60000) {
  return new Promise((res) => {
    const id = 'a' + (++seq) + '-' + Date.now();
    waits.set(id, res);
    if (!send({ t: 'accounts', id, ...frame })) { waits.delete(id); return res({ ok: false, error: 'not connected to GodTerm' }); }
    setTimeout(() => { if (waits.has(id)) { waits.delete(id); res({ ok: false, error: 'GodTerm did not answer in time' }); } }, ms);
  });
}

const PROVIDER_META = {
  claude: {
    name: 'Claude Code',
    short: 'Claude',
    blurb: 'Isolated Keychain & config per account, live 5-hour and weekly quotas, and assistant support.',
  },
  qwen: {
    name: 'Qwen4 Local',
    short: 'Qwen4',
    blurb: 'Local Qwen4-35B-A3B via oMLX (127.0.0.1:8092) — runs on Claude Code (default), OpenCode, or Qwen Code harness.',
  },
  grok: {
    name: 'Grok Build',
    short: 'Grok',
    blurb: 'Isolated GROK_HOME per account, weekly credit pools, and optional voice & assistant support.',
  },
  antigravity: {
    name: 'Antigravity CLI',
    short: 'Antigravity',
    blurb: 'Isolated Google sign-in per account on macOS & Linux, with live quota reporting.',
  },
  cursor: {
    name: 'Cursor CLI',
    short: 'Cursor',
    blurb: 'Isolated Cursor sign-in per account (cursor-agent), using your Cursor plan & credit balance.',
  },
  codex: {
    name: 'Codex CLI',
    short: 'Codex',
    blurb: 'Isolated CODEX_HOME per account, with OpenAI sign-in and session indexing.',
  },
  opencode: {
    name: 'OpenCode',
    short: 'OpenCode',
    blurb: 'Standalone per-tab MCP configuration and shared OpenCode provider credentials.',
  },
};

const PROVIDER_ORDER = ['claude', 'qwen', 'grok', 'antigravity', 'cursor', 'codex', 'opencode'];

let styled = false;
function style() {
  if (styled) return;
  styled = true;
  document.head.append(h('style', {}, `
.acc{display:flex;flex-direction:column;gap:14px;min-width:0}
.acc-hero{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:12px;padding:14px 16px;border-radius:14px;background:color-mix(in srgb,var(--panel2) 65%,var(--bg))}
.acc-stats{display:flex;flex-wrap:wrap;gap:18px 26px;align-items:center}
.acc-stat{display:flex;flex-direction:column;gap:1px}
.acc-stat b{font-size:19px;font-weight:650;font-variant-numeric:tabular-nums;color:var(--text);line-height:1.15}
.acc-stat span{font-size:11.5px;color:var(--dim)}
.acc-pgrid{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,240px),1fr));gap:10px}
.acc-pcard{position:relative;display:flex;flex-direction:column;gap:11px;padding:15px 16px;border-radius:14px;border:1px solid color-mix(in srgb,var(--line) 65%,transparent);background:color-mix(in srgb,var(--bg) 72%,var(--panel));text-align:left;cursor:pointer;transition:transform .14s ease,background .15s ease,border-color .15s ease}
.acc-pcard:hover{transform:translateY(-1px);background:color-mix(in srgb,var(--hc) 7%,var(--panel2));border-color:color-mix(in srgb,var(--hc) 38%,var(--line))}
.acc-pcard.empty{opacity:.82;background:color-mix(in srgb,var(--bg) 45%,var(--panel))}
.acc-pcard.empty:hover{opacity:1}
.acc-ptop{display:flex;align-items:center;gap:12px;min-width:0}
.acc-logo{width:42px;height:42px;border-radius:12px;flex:none;display:grid;place-items:center;background:color-mix(in srgb,var(--hc) 14%,var(--panel2));color:var(--hc);box-shadow:inset 0 0 0 1px color-mix(in srgb,var(--hc) 24%,transparent)}
.acc-logo svg{width:22px;height:22px;stroke:none;fill:currentColor}
.acc-logo.sm{width:26px;height:26px;border-radius:8px}
.acc-logo.sm svg{width:14px;height:14px}
.acc-ptxt{flex:1;min-width:0;display:flex;flex-direction:column;gap:2px}
.acc-pname{font-weight:600;font-size:15.5px;color:var(--text);display:flex;align-items:center;gap:6px}
.acc-psub{font-size:12.5px;color:var(--dim);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.acc-pchev{color:var(--dim);font-size:16px;line-height:1;opacity:.65;transition:transform .14s ease,opacity .14s ease}
.acc-pcard:hover .acc-pchev{transform:translateX(2px);opacity:1;color:var(--text)}
.acc-pbar{display:flex;align-items:center;gap:8px;margin-top:auto}
.acc-ptrack{flex:1;height:5px;border-radius:3px;background:color-mix(in srgb,var(--text) 9%,transparent);overflow:hidden}
.acc-ptrack i{display:block;height:100%;border-radius:3px;background:var(--hc)}
.acc-ptrack i.lo{background:var(--warn)}
.acc-ptrack i.out{background:var(--err)}
.acc-ppct{font-size:11.5px;font-variant-numeric:tabular-nums;color:var(--dim);flex:none}
.acc-pfoot{display:flex;align-items:center;justify-content:space-between;gap:8px;margin-top:auto;font-size:12px;color:var(--dim)}
.acc-cta{color:var(--hc);font-weight:600;font-size:12.5px}

.acc-nav{display:flex;flex-wrap:wrap;align-items:center;gap:6px;padding-bottom:2px}
.acc-back{display:inline-flex;align-items:center;gap:5px;height:34px;padding:0 12px 0 8px;border:0;border-radius:999px;background:color-mix(in srgb,var(--text) 7%,transparent);color:var(--text);font-size:13px;font-weight:500;flex:none}
.acc-back:hover{background:color-mix(in srgb,var(--text) 12%,transparent)}
.acc-back svg{width:16px;height:16px}
.acc-tab{display:inline-flex;align-items:center;gap:7px;height:34px;padding:0 12px 0 8px;border:0;border-radius:999px;background:transparent;color:var(--dim);font-size:13px;white-space:nowrap;flex:none;transition:background .14s,color .14s}
.acc-tab:hover{color:var(--text);background:color-mix(in srgb,var(--text) 6%,transparent)}
.acc-tab.on{background:color-mix(in srgb,var(--hc) 16%,var(--panel2));color:var(--text);font-weight:600;box-shadow:inset 0 0 0 1px color-mix(in srgb,var(--hc) 38%,transparent)}
.acc-tab .acc-cnt{font-size:11px;padding:1px 6px;border-radius:999px;background:color-mix(in srgb,var(--text) 10%,transparent);color:var(--dim);font-variant-numeric:tabular-nums}
.acc-tab.on .acc-cnt{background:color-mix(in srgb,var(--hc) 24%,transparent);color:var(--text)}

.acc-phead{display:flex;flex-wrap:wrap;align-items:center;gap:14px;padding:14px 16px;border-radius:14px;background:color-mix(in srgb,var(--hc) 8%,var(--panel2))}
.acc-phead-info{flex:1 1 220px;min-width:0;display:flex;flex-direction:column;gap:3px}
.acc-phead-info h3{margin:0;font-size:17px;font-weight:650;color:var(--text)}
.acc-phead-info p{margin:0;font-size:12.5px;color:var(--dim);line-height:1.45}

.acc-list{display:flex;flex-direction:column;gap:10px}
.acc .card{border:1px solid color-mix(in srgb,var(--line) 55%,transparent);border-radius:14px;background:color-mix(in srgb,var(--bg) 78%,var(--panel));padding:14px 16px;display:flex;flex-direction:column;gap:11px;min-width:0}
.acc .card.removed{opacity:.5}
.acc .card.auth-focus{border-color:color-mix(in srgb,var(--warn) 65%,var(--accent));box-shadow:0 0 0 2px color-mix(in srgb,var(--warn) 22%,transparent)}
.acc .top{display:flex;align-items:center;gap:10px;min-width:0;flex-wrap:wrap}
.acc .dotc{width:11px;height:11px;border-radius:50%;flex:none}
.acc .nm{font-weight:600;font-size:15.5px;flex:1;min-width:100px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.acc .pill{flex:none;line-height:1.4;font-size:11.5px;font-weight:500;background:color-mix(in srgb,var(--text) 8%,transparent);color:var(--dim);border-radius:999px;padding:2px 9px;white-space:nowrap;border:0}
.acc .pill.ok{color:var(--ok);background:color-mix(in srgb,var(--ok) 15%,transparent)}
.acc .pill.warn{color:var(--warn);background:color-mix(in srgb,var(--warn) 16%,transparent)}
.acc .pill.err{color:var(--err);background:color-mix(in srgb,var(--err) 16%,transparent)}
.acc .pill.asst{color:var(--accent);background:color-mix(in srgb,var(--accent) 16%,transparent)}
.acc .sub{font-size:12.5px;color:var(--dim);overflow-wrap:anywhere}
.acc .bars{display:flex;flex-direction:column;gap:7px;padding-top:2px}
.acc .acts-bar{display:flex;align-items:center;gap:8px;flex-wrap:wrap;padding-top:2px}
.acc .acts-bar .btn{flex:0 1 auto}
.acc .acts-spacer{flex:1}
.acc .more-drawer{display:flex;flex-direction:column;gap:10px;padding:12px;border-radius:11px;background:color-mix(in srgb,var(--panel2) 70%,transparent)}
.acc .more-row{display:flex;gap:8px;flex-wrap:wrap}
.acc .more-row .btn{flex:0 1 auto}

.acc .flow{border-radius:12px;background:color-mix(in srgb,var(--accent) 9%,var(--panel2));border:1px solid color-mix(in srgb,var(--accent) 28%,transparent);padding:12px 14px;display:flex;flex-direction:column;gap:10px}
.acc .flow .st{font-weight:600;font-size:14px}
.acc .flow a.btn{text-decoration:none;min-height:46px;font-size:15px}
.acc .ucode{font:600 24px/1.2 ui-monospace,Menlo,monospace;letter-spacing:2px;text-align:center;padding:8px;background:var(--bg);border-radius:10px;user-select:all}
.acc .codebox{display:flex;gap:8px}
.acc .codebox input{flex:1;min-width:0;font-size:15px;padding:9px 12px;border:1px solid var(--line);border-radius:10px;background:var(--bg);color:var(--text)}
.acc .flow .bad{color:var(--err);font-size:13px;overflow-wrap:anywhere}
.acc .tok{display:flex;flex-direction:column;gap:8px;padding-top:8px;border-top:1px solid color-mix(in srgb,var(--line) 50%,transparent)}
.acc .tok .mono{font-family:ui-monospace,Menlo,monospace;font-size:12.5px}
.acc label.ck{display:flex;gap:10px;align-items:center;font-size:13.5px}
.acc label.ck input{width:18px;height:18px;accent-color:var(--accent)}
.acc .note{font-size:12px;color:var(--dim);line-height:1.45}

.acc-step-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,210px),1fr));gap:10px}
.acc-pick{display:flex;align-items:center;gap:12px;padding:13px 14px;border-radius:13px;border:1px solid color-mix(in srgb,var(--line) 65%,transparent);background:color-mix(in srgb,var(--bg) 75%,var(--panel));text-align:left;cursor:pointer;transition:background .14s,border-color .14s,transform .14s}
.acc-pick:hover:not(:disabled){transform:translateY(-1px);background:color-mix(in srgb,var(--hc) 9%,var(--panel2));border-color:color-mix(in srgb,var(--hc) 42%,var(--line))}
.acc-pick:disabled{opacity:.48;cursor:not-allowed}
.acc-pick-txt{display:flex;flex-direction:column;gap:2px;min-width:0}
.acc-pick-txt b{font-size:14.5px;font-weight:600;color:var(--text)}
.acc-pick-txt small{font-size:12px;color:var(--dim);line-height:1.35}
.acc .sw{display:flex;gap:8px;flex-wrap:wrap}
.acc .sw button{width:32px;height:32px;border-radius:50%;border:2px solid transparent;transition:transform .12s}
.acc .sw button[aria-pressed=true]{border-color:var(--text);transform:scale(1.08)}
.acc .field input{padding:10px 12px;border:1px solid var(--line);border-radius:10px;background:var(--bg)}
`));
}

const put = (el, ...kids) => el.replaceChildren(...kids.flat().filter((k) => k != null && k !== false));
const btn = (label, fn, cls = '', extra = {}) => h('button.btn' + cls, { type: 'button', onclick: (e) => { e.preventDefault(); fn(); }, ...extra }, label);

const STAGE = {
  starting: 'Starting sign-in...', sign_in: 'Open the sign-in page in your browser', code: 'Paste the code from the sign-in page',
  checking: 'Verifying code...', done: 'Signed in', failed: 'Sign-in did not finish',
};

function paceInfo(b) {
  if (b.left_pct == null || b.elapsed_pct == null || b.reset_passed) return null;
  const elapsed = Math.max(0, Math.min(100, b.elapsed_pct));
  const used = Math.max(0, Math.min(100, b.used_pct ?? (100 - b.left_pct)));
  const tickLeft = Math.max(2, Math.min(98, 100 - elapsed));
  let proj = null;
  if (elapsed >= 6 && used >= 2) proj = Math.min(999, Math.round((used / elapsed) * 100));
  return { tickLeft, proj, hot: proj != null && proj >= 100 };
}

function accountStateBadge(a) {
  if (a.removed) return ['Removed', ''];
  if (a.state === 'expired' || (a.auth_expired && a.state === 'logged_in')) return ['Session expired', 'err'];
  if (a.state === 'logged_in') return ['Signed in', 'ok'];
  if (a.state === 'logged_out') return ['Needs sign-in', 'warn'];
  if (a.state === 'cli') return a.can_logout ? ['Needs sign-in', 'warn'] : ['CLI sign-in', ''];
  return [words(a.state), ''];
}

function isAccountReady(a) {
  if (a.removed || a.auth_expired) return false;
  if (a.state === 'logged_in') return true;
  if (a.state === 'cli' && !a.can_logout) return true;
  return false;
}

const drafts = {};
const openMore = new Set();
let sheetMount = null;

function createController(initialProvider = null, inSheet = false, opts = {}) {
  const startQuotas = initialProvider === 'quotas';
  const state = {
    provider: startQuotas ? null : initialProvider, // null = overview, or 'claude'|'grok'|...
    mode: startQuotas ? 'quotas' : 'providers',     // 'providers' | 'quotas'
    adding: null,                                   // null, 'pick', or harness id ('cursor', etc.)
    focusAccount: opts?.focusAccount || null,
  };
  const el = h('div.acc', {}, skeleton(3));
  const ctl = { el, state, paint };

  async function act(frame, done) {
    const r = await ask(frame);
    if (!r.ok) { toast(r.error || 'It did not work', 'error'); repaintAll(); return r; }
    if (r.said || done) toast(r.said || done, 'ok');
    if (r.confirm) return confirmModal(r.confirm);
    repaintAll();
    return r;
  }

  function confirmModal(c) {
    return new Promise((resolve) => {
      openSheet({ kind: 'confirm' }, h('div.sh-title', {}, h('span', {}, 'Confirm')), h('div.appr-q', {}, c.question),
        h('div.appr-btns', {},
          h('button.btn.bad', { onclick: async () => { closeSheet(); resolve(await act({ op: 'confirm', confirm_id: c.id })); if (inSheet) accountsSheet(state.provider); } }, c.yes || 'Yes'),
          h('button.btn', { onclick: async () => { closeSheet(); await ask({ op: 'confirm', confirm_id: c.id, answer: 'no' }); resolve(null); if (inSheet) accountsSheet(state.provider); } }, 'Cancel')));
    });
  }

  function syncTitle() {
    if (!inSheet) return;
    const t = el.parentElement?.querySelector('.sh-title > span:first-child');
    if (!t) return;
    if (state.adding === 'pick') t.textContent = 'Add account · Choose provider';
    else if (state.adding) t.textContent = `Add ${PROVIDER_META[state.adding]?.name || state.adding} account`;
    else if (state.provider) t.textContent = PROVIDER_META[state.provider]?.name || 'Accounts';
    else t.textContent = state.mode === 'quotas' ? 'Accounts & Quotas' : 'Accounts & Providers';
  }

  function paint() {
    if (!view) return;
    const active = document.activeElement;
    if (active && el.contains(active) && (active.tagName === 'INPUT' || active.tagName === 'TEXTAREA')) {
      setTimeout(paint, 700);
      return;
    }
    syncTitle();
    const scroller = el.parentElement;
    const top = scroller?.scrollTop;

    if (state.adding === 'pick') {
      put(el, renderPickProvider());
    } else if (state.adding) {
      put(el, renderAddForm(state.adding));
    } else if (state.provider) {
      put(el, renderProviderDetail(state.provider));
    } else {
      put(el, renderOverview());
    }

    if (top != null && scroller && !state.adding) scroller.scrollTop = top;
    if (state.focusAccount != null) {
      const card = el.querySelector(`.card[data-account="${state.focusAccount}"]`);
      if (card) {
        state.focusAccount = null;
        card.classList.add('auth-focus');
        setTimeout(() => card.scrollIntoView?.({ behavior: 'smooth', block: 'nearest' }), 30);
        setTimeout(() => card.classList.remove('auth-focus'), 3500);
      }
    }
  }

  function renderOverview() {
    const accts = (view.accounts || []).filter((a) => !a.removed);
    const ready = accts.filter(isAccountReady).length;
    const pooled = accts.reduce((s, a) => {
      const l = a.effective_left_pct ?? a.buckets?.[0]?.left_pct;
      return s + (l != null ? Math.max(0, Math.min(100, l)) : 0);
    }, 0);
    const measured = accts.some((a) => (a.effective_left_pct ?? a.buckets?.[0]?.left_pct) != null);
    const activeProviders = new Set(accts.map((a) => a.harness)).size;
    const working = (S.tabs || []).filter((t) => t.state === 'working' || t.busy).length;

    const heroRight = h('div', { style: 'display:flex;align-items:center;gap:8px;flex-wrap:wrap' },
      accts.length > 0 ? h('span.seg', {},
        [['providers', 'Providers'], ['quotas', 'All quotas']].map(([m, label]) =>
          h('button', { type: 'button', 'aria-pressed': String(state.mode === m), onclick: () => { state.mode = m; paint(); } }, label))) : null,
      btn('+ Add account', () => { state.adding = 'pick'; paint(); }, '.pri.sm'));

    const hero = h('div.acc-hero', {},
      h('div.acc-stats', {},
        h('div.acc-stat', {}, h('b', {}, `${ready}/${accts.length}`), h('span', {}, 'accounts signed in')),
        measured ? h('div.acc-stat', {}, h('b', {}, `${Math.round(pooled)}%`), h('span', {}, 'pooled headroom')) : null,
        h('div.acc-stat', {}, h('b', {}, `${activeProviders}`), h('span', {}, activeProviders === 1 ? 'provider configured' : 'providers configured')),
        h('div.acc-stat', {}, h('b', {}, `${working}`), h('span', {}, 'working now'))),
      heroRight);

    if (state.mode === 'quotas' && accts.length) {
      const signedIn = accts.filter((a) => a.state !== 'logged_out');
      const shown = signedIn.length ? signedIn : accts;
      return [
        hero,
        h('div.acc-list', {}, shown.map(renderAccountCard)),
        signedIn.length < accts.length
          ? h('div.note', {}, `${accts.length - signedIn.length} signed-out ${accts.length - signedIn.length === 1 ? 'account is' : 'accounts are'} hidden here — switch to Providers to sign in or remove them.`)
          : null,
        syncBox(),
      ];
    }

    const byProv = new Map();
    for (const id of PROVIDER_ORDER) byProv.set(id, []);
    for (const a of accts) {
      if (!byProv.has(a.harness)) byProv.set(a.harness, []);
      byProv.get(a.harness).push(a);
    }
    const sortedProviders = [...byProv.keys()].sort((a, b) => {
      const ca = byProv.get(a).length > 0 ? 0 : 1;
      const cb = byProv.get(b).length > 0 ? 0 : 1;
      if (ca !== cb) return ca - cb;
      return PROVIDER_ORDER.indexOf(a) - PROVIDER_ORDER.indexOf(b);
    });

    const cards = sortedProviders.map((id) => {
      const list = byProv.get(id) || [];
      const meta = PROVIDER_META[id] || { name: HARNESS[id] || id, short: id, blurb: '' };
      const agentInfo = (view.agents || []).find((g) => g.id === id);
      const installed = agentInfo ? agentInfo.installed !== false : true;
      const hc = HCOLOR[id] || '#9d9a92';
      const count = list.length;
      const rdy = list.filter(isAccountReady).length;
      const needLogin = count - rdy;
      const tabs = list.reduce((s, a) => s + (a.tabs || 0), 0);
      const withQuota = list.filter((a) => (a.effective_left_pct ?? a.buckets?.[0]?.left_pct) != null);
      const avgLeft = withQuota.length
        ? Math.round(withQuota.reduce((s, a) => s + (a.effective_left_pct ?? a.buckets?.[0]?.left_pct ?? 0), 0) / withQuota.length)
        : null;
      const anyFlow = list.some((a) => a.flow && !['done', 'failed'].includes(a.flow.stage));

      let subText = '';
      if (!count) subText = installed ? 'No accounts yet' : 'CLI not installed';
      else {
        const parts = [`${count} ${count === 1 ? 'account' : 'accounts'}`];
        if (needLogin > 0) parts.push(`${needLogin} needs sign-in`);
        else parts.push('all ready');
        if (tabs > 0) parts.push(`${tabs} ${tabs === 1 ? 'tab' : 'tabs'}`);
        subText = parts.join(' · ');
      }

      return h('button.acc-pcard' + (count || id === 'qwen' ? '' : '.empty'), {
        type: 'button',
        style: `--hc:${hc}`,
        onclick: () => {
          if (id === 'qwen') { state.provider = 'qwen'; paint(); return; }
          if (count > 0) { state.provider = id; paint(); }
          else { state.adding = id; paint(); }
        },
      },
      h('div.acc-ptop', {},
        h('span.acc-logo', { html: hlogo(id) }),
        h('span.acc-ptxt', {},
          h('span.acc-pname', {}, meta.name, id === 'qwen' ? h('span', { html: qwenPillHtml(activeQwenHarness(), 'nt-qpill') }) : null, anyFlow ? h('span.pill.warn', {}, 'Signing in') : null),
          h('span.acc-psub', {}, id === 'qwen' && !count ? 'Local · 1-click setup & launch' : subText)),
        h('span.acc-pchev', { 'aria-hidden': 'true' }, '›')),
      avgLeft != null
        ? h('div.acc-pbar', {},
            h('span.acc-ptrack', { html: `<i class="${pctClass(avgLeft)}" style="width:${Math.max(2, Math.min(100, avgLeft))}%"></i>` }),
            h('span.acc-ppct', {}, `${avgLeft}% avg left`))
        : h('div.acc-pfoot', {},
            h('span', {}, id === 'qwen' ? 'Claude Code · OpenCode · Qwen Code' : count ? (needLogin ? 'Click to sign in & manage' : 'Click to manage accounts') : (installed ? 'Installed on this Mac' : 'Install CLI first')),
            h('span.acc-cta', {}, id === 'qwen' ? 'Open Qwen4' : count ? 'Manage' : '+ Set up')));
    });

    return [
      hero,
      h('div.acc-pgrid', {}, cards),
      syncBox(),
    ];
  }

  function renderProviderDetail(id) {
    const meta = PROVIDER_META[id] || { name: HARNESS[id] || id, short: id, blurb: '' };
    const hc = HCOLOR[id] || '#9d9a92';
    const allAccts = (view.accounts || []).filter((a) => !a.removed);
    const list = (view.accounts || []).filter((a) => a.harness === id);
    const configuredIds = PROVIDER_ORDER.filter((k) => k === id || allAccts.some((a) => a.harness === k));

    const nav = h('div.acc-nav', {},
      h('button.acc-back', { type: 'button', onclick: () => { state.provider = null; paint(); } },
        h('span', { html: icon('back') }), 'All providers'),
      configuredIds.map((k) => {
        const cnt = allAccts.filter((a) => a.harness === k).length;
        const m = PROVIDER_META[k] || { short: k };
        return h('button.acc-tab' + (k === id ? '.on' : ''), {
          type: 'button',
          style: `--hc:${HCOLOR[k] || '#9d9a92'}`,
          onclick: () => { state.provider = k; paint(); },
        },
        h('span.acc-logo.sm', { html: hlogo(k) }),
        h('span', {}, m.short),
        h('span.acc-cnt', {}, String(cnt)));
      }));

    const head = h('div.acc-phead', { style: `--hc:${hc}` },
      h('span.acc-logo', { html: hlogo(id) }),
      h('div.acc-phead-info', {},
        h('h3', {}, meta.name),
        h('p', {}, meta.blurb)),
      id === 'qwen'
        ? btn('Launch Qwen4 tab', () => { if (inSheet) closeSheet(); qwen4Sheet(); }, '.pri.sm')
        : btn(`+ Add ${meta.short} account`, () => { state.adding = id; paint(); }, '.pri.sm'));

    if (id === 'qwen') {
      const qHost = h('div.qw-acc-host');
      renderQwen4Panel({ container: qHost, compact: false });
      return [
        nav,
        head,
        qHost,
        list.length ? h('div.acc-list', {}, list.map(renderAccountCard)) : null,
      ];
    }

    return [
      nav,
      head,
      list.length
        ? h('div.acc-list', {}, list.map(renderAccountCard))
        : h('div.empty', {}, `No ${meta.name} accounts yet.`, h('div.eh', {}, 'Add one above to sign in and start opening tabs.')),
    ];
  }

  function renderBuckets(a) {
    const buckets = a.buckets || [];
    if (!buckets.length || a.state === 'logged_out') return null;
    return h('div.bars', {}, buckets.map((b) => {
      const pace = paceInfo(b);
      const left = Math.max(0, Math.min(100, b.left_pct ?? 0));
      const tip = pace ? `Pace tick marks target remaining quota (${Math.round(pace.tickLeft)}%) for even burn` : '';
      return h('div.bar-wrap', {},
        h('div.bar', {},
          h('span.bn', {}, b.bucket),
          h('span.bt', { title: tip, html: `<i class="${pctClass(b.left_pct)}" style="width:${left}%"></i>${pace ? `<em class="pace-tick${pace.hot ? ' hot' : ''}" style="left:${pace.tickLeft.toFixed(1)}%"></em>` : ''}` }),
          h('span.bv', {}, `${b.left_pct ?? '?'}%${b.resets_at ? ' · ' + b.resets_at.replace(/^\w+ /, '') : ''}`)),
        pace?.proj != null ? h('div.pace-row', {},
          h('span.pace-pill' + (pace.hot ? '.hot' : ''), {}, `on pace for ${pace.proj}%`),
          h('span.pace-sub', {}, `${Math.round(b.elapsed_pct)}% through window`)) : null);
    }));
  }

  function renderAccountCard(a) {
    const [sl, sc] = accountStateBadge(a);
    const ready = isAccountReady(a);
    const title = accountTitle(a);
    const who = [accountSub(a), a.plan, a.org, `${a.tabs} ${a.tabs === 1 ? 'tab' : 'tabs'}`, a.installed ? '' : 'CLI not installed'].filter(Boolean).join(' · ');
    const n = a.account;
    const busy = a.flow && !['done', 'failed'].includes(a.flow.stage);
    const moreOpen = openMore.has(n);

    const openTabHere = async () => {
      if (inSheet) closeSheet();
      const r = await tool('open_tab', { account: n });
      const tid = r?.result?.tab || r?.result?.tab_id || r?.result?.tabs?.[0];
      if (tid) setTimeout(() => panes.show(String(tid).startsWith('t') ? tid : 't' + tid), 250);
      toast(`Opened tab on ${title}`, 'ok');
    };

    return h('div.card' + (a.removed ? '.removed' : ''), { 'data-account': n },
      h('div.top', {},
        h('span.dotc', { style: `background:${a.color}` }),
        h('span.nm', {}, title),
        a.assistant ? h('span.pill.asst', {}, 'Assistant') : a.assistant_next ? h('span.pill', {}, 'Assistant next') : null,
        h('span.pill' + (sc ? '.' + sc : ''), {}, sl)),
      who ? h('div.sub', {}, who) : null,
      renderBuckets(a),
      a.usage_error && a.state !== 'logged_out' ? h('div.sub', {}, words(a.usage_error)) : null,
      a.next_reset_that_unblocks ? h('div.sub', {}, 'Unblocks ' + a.next_reset_that_unblocks) : null,
      a.flow ? flowBox(a) : null,
      a.removed ? h('div.note', {}, 'Removed at next GodTerm restart.') : [
        h('div.acts-bar', {},
          !busy && !ready ? btn(a.auth_expired || a.state === 'expired' ? 'Re-login' : 'Sign in', () => act({ op: 'login', account: n }), '.pri.sm') : null,
          ready ? btn('New tab', openTabHere, '.sm') : null,
          !busy && ready ? btn('Sign in again', () => act({ op: 'login', account: n }), '.sm') : null,
          !a.assistant && (a.harness === 'claude' || a.harness === 'grok') && a.state === 'logged_in'
            ? btn('Set as assistant', () => act({ op: 'assistant', account: n }), '.sm') : null,
          h('span.acts-spacer'),
          btn(moreOpen ? 'Less ▴' : 'Manage ▾', () => {
            if (openMore.has(n)) openMore.delete(n); else openMore.add(n);
            paint();
          }, '.sm')),
        moreOpen ? h('div.more-drawer', {},
          h('div.more-row', {},
            btn('Nickname', () => renameModal(a), '.sm'),
            btn('Accent color', () => colorModal(a), '.sm'),
            (a.can_logout ?? a.integrated) && a.state === 'logged_in' ? btn('Log out', () => act({ op: 'logout', account: n }), '.sm.bad') : null,
            btn('Remove account', () => removeModal(a), '.sm.bad')),
          a.can_token ? tokenBox(a) : null,
          h('div.note', {}, `Config folder: ${a.config_dir}`)) : null,
      ]);
  }

  function flowBox(a) {
    const f = a.flow, n = a.account;
    const what = f.kind === 'token' ? 'Long-lived token' : 'Sign-in';
    const done = f.stage === 'done', failed = f.stage === 'failed';
    const kids = [h('div.st', {}, `${what}: ${f.note && (done || failed) ? f.note : STAGE[f.stage] || f.stage}`)];
    if (!done && !failed) {
      if (f.url && !f.open_on_mac) kids.push(h('a.btn.pri', { href: f.url, target: '_blank', rel: 'noopener noreferrer' }, 'Open sign-in page ↗'));
      if (f.url && f.open_on_mac) kids.push(h('div.note', {}, 'This login redirects back to localhost on your Mac:'), btn('Open on the Mac', () => act({ op: 'open_mac', account: n }, 'Opened on the Mac'), '.pri'));
      if (f.user_code) kids.push(h('div.note', {}, 'Confirm this device code on the page:'), h('div.ucode', {}, f.user_code));
      if (f.wants_code) {
        const inp = h('input', { type: 'text', value: drafts[n] || '', placeholder: 'Paste authorization code here', autocomplete: 'one-time-code', autocapitalize: 'off', autocorrect: 'off', spellcheck: 'false', enterkeyhint: 'send', 'aria-label': 'Login code' });
        const go = async () => {
          const code = inp.value.trim();
          if (!code) return toast('Paste the code from the sign-in page first', 'warn');
          inp.blur();
          delete drafts[n];
          await act({ op: 'code', account: n, code });
        };
        inp.addEventListener('input', () => { drafts[n] = inp.value; });
        inp.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); go(); } });
        kids.push(h('div.codebox', {}, inp, btn('Submit', go, '.pri.sm')));
      }
      if (f.error) kids.push(h('div.bad', {}, f.error));
      if (f.retry) kids.push(btn('Try again', () => act({ op: 'retry', account: n }), '.sm'));
    }
    kids.push(h('div.acts-bar', {},
      f.tab ? btn('Show login tab', () => { closeSheet(); emit('msg:ui', { action: 'show', tab: f.tab }); }, '.sm') : null,
      !done && !failed ? btn('Cancel', () => act({ op: 'cancel', account: n }), '.sm') : null));
    return h('div.flow', {}, kids);
  }

  function tokenBox(a) {
    const n = a.account, t = a.token;
    if (!t) {
      return h('div.tok', {},
        h('div.sub', {}, 'Long-lived token: none. Valid for 1 year for headless assistant inference in your Mac Keychain.'),
        h('div.more-row', {}, btn('Create long-lived token', () => act({ op: 'token_create', account: n }), '.sm')));
    }
    const use = h('input', { type: 'checkbox', checked: !!t.use });
    use.onchange = () => act({ op: 'token_use', account: n, on: use.checked });
    const sync = h('input', { type: 'checkbox', checked: !!t.sync });
    sync.onchange = () => act({ op: 'token_sync', account: n, on: sync.checked });
    return h('div.tok', {},
      h('div.sub', {}, 'Long-lived token ', h('span.mono', {}, 'sk-ant-…' + t.last4), t.created ? ' · ' + t.created : '', t.from ? ` · from ${t.from}` : ''),
      h('label.ck', {}, use, 'Use for assistant on this account'),
      h('label.ck', {}, sync, 'Sync token to other machines'),
      h('div.more-row', {},
        btn('Copy to Mac clipboard', () => act({ op: 'token_copy', account: n }), '.sm'),
        btn('Delete token', () => act({ op: 'token_delete', account: n }), '.sm.bad')));
  }

  function syncBox() {
    const ts = view.token_sync || {};
    if (!view.accounts?.some((a) => a.token)) return null;
    const onChk = h('input', { type: 'checkbox', checked: !!ts.on });
    onChk.onchange = () => act({ op: 'token_sync_all', on: onChk.checked });
    return h('div.card', {},
      h('label.ck', {}, onChk, 'Sync marked long-lived tokens across machines'),
      h('div.note', {}, ts.sync_enabled
        ? `Encrypted via private repo ${ts.repo} (verified private before every push).`
        : 'GodTerm Sync is currently off on this Mac.'),
      ts.warning ? h('div.flow', {}, h('div.bad', {}, ts.warning)) : null);
  }

  function renderPickProvider() {
    const agents = view.agents || [];
    const ordered = PROVIDER_ORDER.map((id) => agents.find((g) => g.id === id) || { id, name: PROVIDER_META[id]?.name || id, installed: true });
    return [
      h('div.acc-nav', {},
        h('button.acc-back', { type: 'button', onclick: () => { state.adding = null; paint(); } },
          h('span', { html: icon('back') }), 'Back')),
      h('div.note', {}, 'Step 1 of 2 · Choose which CLI provider you want to add an account for:'),
      h('div.acc-step-grid', {}, ordered.map((g) => {
        const meta = PROVIDER_META[g.id] || { name: g.name, short: g.id };
        const hc = HCOLOR[g.id] || '#9d9a92';
        return h('button.acc-pick', {
          type: 'button',
          style: `--hc:${hc}`,
          disabled: g.installed === false,
          onclick: () => { state.adding = g.id; paint(); },
        },
        h('span.acc-logo', { html: hlogo(g.id) }),
        h('span.acc-pick-txt', {},
          h('b', {}, meta.name),
          h('small', {}, g.installed === false ? `Not installed · ${g.how || ''}` : (g.sub || meta.blurb))));
      })),
    ];
  }

  function renderAddForm(agentId) {
    const meta = PROVIDER_META[agentId] || { name: HARNESS[agentId] || agentId, short: agentId, blurb: '' };
    const hc = HCOLOR[agentId] || '#9d9a92';
    let color = view.swatches?.[(view.accounts?.length || 0) % (view.swatches?.length || 1)]?.name || 'sage';
    const name = h('input', { type: 'text', value: '', placeholder: 'Optional — uses email when signed in', maxlength: 40, autocapitalize: 'words' });
    const folder = h('input', { type: 'text', value: '~', autocapitalize: 'off', autocorrect: 'off', spellcheck: 'false' });

    const submit = async () => {
      const lbl = name.value.trim();
      const r = await ask({ op: 'add', label: lbl, harness: agentId, color, folder: folder.value.trim() || '~' });
      if (!r.ok) return toast(r.error || 'It did not work', 'error');
      toast(r.said || `Added ${lbl || meta.short} account`, 'ok');
      state.adding = null;
      state.provider = agentId;
      repaintAll();
    };
    name.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); submit(); } });

    return [
      h('div.acc-nav', {},
        h('button.acc-back', { type: 'button', onclick: () => { state.adding = state.provider ? null : 'pick'; paint(); } },
          h('span', { html: icon('back') }), state.provider ? `Back to ${meta.short}` : 'Choose another provider')),
      h('div.acc-phead', { style: `--hc:${hc}` },
        h('span.acc-logo', { html: hlogo(agentId) }),
        h('div.acc-phead-info', {},
          h('h3', {}, `New ${meta.name} account`),
          h('p', {}, meta.blurb))),
      h('label.field', {}, 'Nickname (optional)', name),
      h('div.field', {}, 'Accent color', swatches(color, (c) => { color = c; })),
      h('label.field', {}, 'Default starting folder', folder),
      h('div.note', {}, 'GodTerm will launch its sign-in tab right away and display the sign-in button on the next screen.'),
      h('div.acts', {},
        btn('Cancel', () => { state.adding = null; paint(); }),
        btn('Add & sign in', submit, '.pri')),
    ];
  }

  function renameModal(a) {
    const title = accountTitle(a);
    const inp = h('input', { type: 'text', value: customAccountLabel(a), placeholder: 'Optional — leave blank to use email', maxlength: 40, enterkeyhint: 'done' });
    const back = () => { closeSheet(); if (inSheet) accountsSheet(state.provider); };
    const go = async () => { closeSheet(); await act({ op: 'rename', account: a.account, label: inp.value.trim() }); if (inSheet) accountsSheet(state.provider); };
    inp.addEventListener('keydown', (e) => e.key === 'Enter' && go());
    openSheet({ kind: 'acct-edit' }, sheetTitle('Nickname · ' + title), h('div.acc', {},
      h('label.field', {}, 'Nickname (optional)', inp),
      h('div.note', {}, 'Leave blank to use the account email as its identifier.'),
      h('div.acts', {}, btn('Cancel', back), btn('Save', go, '.pri'))));
    setTimeout(() => inp.focus(), 50);
  }

  function colorModal(a) {
    let cur = a.color_name;
    const title = accountTitle(a);
    const back = () => { closeSheet(); if (inSheet) accountsSheet(state.provider); };
    openSheet({ kind: 'acct-edit' }, sheetTitle('Accent color · ' + title), h('div.acc', {}, swatches(cur, (c) => { cur = c; }),
      h('div.acts', {}, btn('Cancel', back), btn('Save', async () => { closeSheet(); await act({ op: 'color', account: a.account, color: cur }); if (inSheet) accountsSheet(state.provider); }, '.pri'))));
  }

  function removeModal(a) {
    const del = h('input', { type: 'checkbox' });
    const title = accountTitle(a);
    const back = () => { closeSheet(); if (inSheet) accountsSheet(state.provider); };
    openSheet({ kind: 'acct-edit' }, sheetTitle('Remove ' + title), h('div.acc', {},
      h('div.appr-q', {}, `${title} leaves GodTerm and its running tabs stop. Its config folder (${a.config_dir}) is kept unless you tick below:`),
      h('label.ck', {}, del, 'Also move its config folder to the Trash'),
      h('div.acts', {}, btn('Cancel', back),
        btn('Continue', async () => { closeSheet(); await act({ op: 'remove', account: a.account, delete_data: del.checked }); if (inSheet && !sheetKind) accountsSheet(state.provider); }, '.bad'))));
  }

  return ctl;
}

function swatches(cur, pick) {
  const box = h('div.sw', {}, (view?.swatches || []).map((s) => h('button', { type: 'button', 'aria-label': s.name, title: s.name, 'aria-pressed': String(s.name === cur), style: `background:${s.hex}`,
    onclick: () => { pick(s.name); for (const b of box.children) b.setAttribute('aria-pressed', String(b.title === s.name)); } })));
  return box;
}

const sheetTitle = (t) => h('div.sh-title', {}, h('span', {}, t), emailToggle(null, () => repaintAll(), 'em-right'), h('button.ib', { 'aria-label': 'Close', title: 'Close', onclick: closeSheet, html: icon('x') }));

export function accountsPanel(initialProvider = null) {
  style();
  const ctl = createController(initialProvider, false);
  mounts.add(ctl);
  ask({ op: 'watch', on: true }).then((r) => {
    if (!r.ok) { put(ctl.el, failRow(r.error, () => accountsPanel(initialProvider), 'Accounts')); return; }
    ctl.paint();
  });
  return ctl.el;
}

export async function accountsSheet(initialProvider = null, opts = {}) {
  style();
  if (sheetMount) mounts.delete(sheetMount);
  const ctl = createController(initialProvider, true, opts);
  sheetMount = ctl;
  mounts.add(ctl);
  openSheet({
    kind: 'accounts',
    tall: true,
    wide: true,
    onClose: () => {
      if (sheetMount === ctl) {
        mounts.delete(ctl);
        sheetMount = null;
        if (!mounts.size) ask({ op: 'watch', on: false });
      }
    },
  }, sheetTitle(initialProvider === 'quotas' ? 'Accounts & Quotas' : initialProvider ? (PROVIDER_META[initialProvider]?.name || 'Accounts') : 'Accounts & Providers'), ctl.el);
  const r = await ask({ op: 'watch', on: true });
  if (!r.ok) { put(ctl.el, failRow(r.error, () => accountsSheet(initialProvider, opts), 'The Accounts screen')); return; }
  ctl.paint();
}

export async function reloginAccount(accountNum) {
  const n = Number(accountNum);
  if (!n) return;
  const a = (S.accounts || []).find((x) => x.account === n)
    || (view?.accounts || []).find((x) => x.account === n);
  const provider = a?.harness || null;
  const loginP = ask({ op: 'login', account: n });
  await accountsSheet(provider, { focusAccount: n });
  const r = await loginP;
  if (!r.ok) toast(r.error || 'Could not start sign-in', 'error');
  repaintAll();
}

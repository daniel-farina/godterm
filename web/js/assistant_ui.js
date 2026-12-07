import { h, on, toast } from './util.js';
import { tool } from './conn.js';
import { S } from './state.js';
import { openMenu, closeSheet } from './sheet.js';
import { HCOLOR, HARNESS, hlogo } from './avatar.js';
import { accountTitle } from './emails.js';

let styled = false;
function ensureStyle() {
  if (styled) return;
  styled = true;
  document.head.append(h('style', {}, `
.chat-head b{flex:none}
.chat-head #voice-note:empty{display:none}
@media (min-width:760px){.chat-head #b-openmic{display:none}}
.ast-pill{display:inline-flex;align-items:center;gap:6px;height:26px;max-width:175px;margin-right:auto;padding:0 9px 0 7px;border:1px solid color-mix(in srgb,var(--line) 80%,transparent);border-radius:999px;background:color-mix(in srgb,var(--panel2) 70%,transparent);color:var(--text);font-size:12px;font-weight:500;cursor:pointer;min-width:0;transition:background .14s,border-color .14s}
.ast-pill:hover{background:var(--panel2);border-color:color-mix(in srgb,var(--accent) 45%,var(--line))}
.ast-pill .ap-ic{width:15px;height:15px;display:grid;place-items:center;color:var(--hc,var(--accent));flex:none}
.ast-pill .ap-ic svg{width:14px;height:14px;fill:currentColor;stroke:none}
.ast-pill .ap-txt{overflow:hidden;text-overflow:ellipsis;white-space:nowrap;min-width:0}
.ast-pill .ap-chv{color:var(--dim);font-size:11px;flex:none}

.ast-card{display:flex;flex-direction:column;gap:14px;padding:15px 16px;border-radius:14px;background:color-mix(in srgb,var(--panel2) 55%,var(--bg));border:1px solid color-mix(in srgb,var(--line) 65%,transparent)}
.ast-sec{display:flex;flex-direction:column;gap:7px}
.ast-lbl{display:flex;align-items:baseline;justify-content:space-between;gap:8px;font-size:12px;font-weight:600;color:var(--dim);text-transform:uppercase;letter-spacing:.04em}
.ast-sub{font-size:12px;color:var(--dim);line-height:1.4}
.ast-pgrid{display:grid;grid-template-columns:repeat(auto-fill,minmax(138px,1fr));gap:7px}
.ast-pbtn{display:flex;align-items:center;gap:9px;padding:9px 11px;border-radius:11px;border:1px solid color-mix(in srgb,var(--line) 65%,transparent);background:color-mix(in srgb,var(--bg) 70%,var(--panel));color:var(--text);text-align:left;cursor:pointer;transition:background .14s,border-color .14s}
.ast-pbtn:hover{background:color-mix(in srgb,var(--hc) 8%,var(--panel2))}
.ast-pbtn.on{background:color-mix(in srgb,var(--hc) 15%,var(--panel2));border-color:color-mix(in srgb,var(--hc) 50%,var(--line))}
.ast-pbtn.dimmed{opacity:.62}
.ast-pic{width:28px;height:28px;border-radius:8px;display:grid;place-items:center;background:color-mix(in srgb,var(--hc) 16%,var(--panel2));color:var(--hc);flex:none}
.ast-pic svg{width:15px;height:15px;fill:currentColor;stroke:none}
.ast-ptxt{display:flex;flex-direction:column;min-width:0;gap:1px}
.ast-ptxt b{font-size:13px;font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.ast-ptxt small{font-size:11px;color:var(--dim);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}

.ast-alist{display:flex;flex-direction:column;gap:5px}
.ast-arow{display:flex;align-items:center;justify-content:space-between;gap:10px;padding:9px 12px;border-radius:10px;border:1px solid color-mix(in srgb,var(--line) 55%,transparent);background:color-mix(in srgb,var(--bg) 65%,var(--panel));color:var(--text);text-align:left;cursor:pointer;transition:background .14s,border-color .14s}
.ast-arow:hover:not(:disabled){background:var(--panel2)}
.ast-arow.on{background:color-mix(in srgb,var(--accent) 13%,var(--panel2));border-color:color-mix(in srgb,var(--accent) 48%,var(--line))}
.ast-arow:disabled{opacity:.48;cursor:not-allowed}
.ast-amain{display:flex;flex-direction:column;gap:1px;min-width:0}
.ast-amain b{font-size:13px;font-weight:600;display:flex;align-items:center;gap:6px}
.ast-amain small{font-size:11.5px;color:var(--dim)}
.ast-abadge{font-size:11.5px;font-variant-numeric:tabular-nums;color:var(--dim);flex:none}
.ast-arow.on .ast-abadge{color:var(--accent);font-weight:600}

.ast-mchips{display:flex;flex-wrap:wrap;gap:6px}
.ast-mchip{padding:6px 11px;border-radius:999px;border:1px solid color-mix(in srgb,var(--line) 70%,transparent);background:color-mix(in srgb,var(--bg) 65%,var(--panel));color:var(--text);font-size:12.5px;cursor:pointer;display:inline-flex;align-items:center;gap:6px;transition:background .14s,border-color .14s}
.ast-mchip:hover{background:var(--panel2)}
.ast-mchip.on{background:color-mix(in srgb,var(--accent) 15%,var(--panel2));border-color:color-mix(in srgb,var(--accent) 50%,var(--line));font-weight:600}
.ast-mchip small{font-size:11px;color:var(--dim);font-weight:400}

#pop:has(>.ast-pop){width:min(348px,calc(100vw - 16px));max-width:min(348px,calc(100vw - 16px))}
.ast-pop{width:100%;box-sizing:border-box;display:flex;flex-direction:column;gap:11px;padding:4px 2px}
.ast-pop .ast-pgrid{grid-template-columns:repeat(2,minmax(0,1fr));gap:6px}
.ast-pop .ast-pbtn{padding:7px 9px}
`));
}

async function applySwitch(args) {
  const r = await tool('switch_assistant', { ...args, end_remote_control: true }, 30000);
  if (r.ok === false || r.error) {
    toast(r.error || r.result?.error || 'Could not switch assistant', 'error');
    return false;
  }
  if (r.result?.say) toast(r.result.say, 'ok');
  return true;
}

function getInfo() {
  const ast = S.assistant || {};
  const provId = ast.provider || 'claude';
  const providers = Array.isArray(ast.providers) && ast.providers.length
    ? ast.providers
    : ['claude', 'grok', 'antigravity', 'cursor', 'codex', 'opencode'].map((id) => ({
        provider: id,
        name: HARNESS[id] || id,
        active: id === provId,
        model: ast.model || '',
        models: [],
        accounts: (S.accounts || []).filter((a) => (a.harness || 'claude') === id).map((a) => ({
          account: a.account,
          name: a.name || String(a.account),
          label: a.label,
          logged_in: a.logged_in !== false,
          left_pct: a.effective_left_pct ?? a.five_hour_left_pct,
        })),
      }));
  const curProv = providers.find((p) => p.provider === provId) || providers[0];
  const pref = String(ast.account_pref || 'best').trim();
  const isAuto = !pref || pref.toLowerCase() === 'best' || pref.toLowerCase() === 'auto';
  const activeAcct = ast.account;
  return { ast, provId: curProv?.provider || provId, providers, curProv, pref, isAuto, activeAcct };
}

function buildControls(compact, onPicked) {
  ensureStyle();
  const { provId, providers, curProv, pref, isAuto, activeAcct } = getInfo();

  const pgrid = h('div.ast-pgrid', {}, providers.map((p) => {
    const id = p.provider;
    const hc = HCOLOR[id] || '#9d9a92';
    const accts = p.accounts || [];
    const signedIn = accts.filter((a) => a.logged_in).length;
    const sub = accts.length
      ? (signedIn ? `${signedIn}/${accts.length} signed in` : 'signed out')
      : 'no account';
    return h('button.ast-pbtn' + (id === provId ? '.on' : '') + (!signedIn ? '.dimmed' : ''), {
      type: 'button',
      style: `--hc:${hc}`,
      onclick: async () => {
        if (await applySwitch({ provider: id })) onPicked?.();
      },
    },
    h('span.ast-pic', { html: hlogo(id) }),
    h('span.ast-ptxt', {}, h('b', {}, p.name || HARNESS[id] || id), h('small', {}, sub)));
  }));

  const acctTitle = (a) => {
    const full = a?.account != null ? (S.accounts || []).find((x) => x.account === a.account) : null;
    return accountTitle(full || a) || a?.label || '';
  };
  const accts = (curProv?.accounts || []).filter((a) => a.account != null);
  const autoTarget = (activeAcct ? acctTitle(activeAcct) : '')
    || acctTitle(accts.filter((a) => a.logged_in).sort((a, b) => (b.left_pct ?? 50) - (a.left_pct ?? 50))[0])
    || 'signed-in account';

  const arows = [];
  if (accts.length > 0) {
    arows.push(h('button.ast-arow' + (isAuto ? '.on' : ''), {
      type: 'button',
      onclick: async () => {
        if (await applySwitch({ provider: provId, account: 'best' })) onPicked?.();
      },
    },
    h('span.ast-amain', {},
      h('b', {}, 'Automatic (most quota left)'),
      h('small', {}, `Currently picks ${autoTarget}; switches automatically if it runs low or signs out`)),
    h('span.ast-abadge', {}, isAuto ? 'Active' : 'Auto')));

    for (const a of accts) {
      const pinned = !isAuto && (pref === a.name || pref === a.label || String(pref) === String(a.account));
      const leftTxt = !a.logged_in
        ? 'Signed out'
        : a.left_pct != null
          ? `${a.left_pct}% left`
          : 'Signed in';
      arows.push(h('button.ast-arow' + (pinned ? '.on' : ''), {
        type: 'button',
        disabled: !a.logged_in,
        onclick: async () => {
          if (await applySwitch({ provider: provId, account: a.account })) onPicked?.();
        },
      },
      h('span.ast-amain', {},
        h('b', {}, acctTitle(a)),
        h('small', {}, a.logged_in ? 'Pin assistant to this account (falls back if signed out)' : 'Sign in under Accounts & Usage first')),
      h('span.ast-abadge', {}, leftTxt)));
    }
  }

  const curModel = curProv?.model || S.assistant?.model || '';
  const models = curProv?.models || [];
  const mchips = models.length ? h('div.ast-mchips', {}, models.map((m) =>
    h('button.ast-mchip' + (m.id === curModel ? '.on' : ''), {
      type: 'button',
      onclick: async () => {
        if (await applySwitch({ provider: provId, model: m.id })) onPicked?.();
      },
    },
    h('span', {}, m.label || m.id),
    m.about && !compact ? h('small', {}, m.about) : null))) : null;

  return [
    h('div.ast-sec', {}, h('div.ast-lbl', {}, 'Provider'), pgrid),
    arows.length
      ? h('div.ast-sec', {},
          h('div.ast-lbl', {}, 'Account'),
          h('div.ast-alist', {}, arows))
      : h('div.ast-sub', {}, `No ${curProv?.name || provId} account is configured yet — add one in Settings → Accounts & Usage (until then GodTerm automatically falls back to a signed-in provider).`),
    mchips ? h('div.ast-sec', {}, h('div.ast-lbl', {}, 'Model'), mchips) : null,
  ].filter(Boolean);
}

export function assistantEngineCard() {
  ensureStyle();
  const host = h('div.ast-card', { 'data-q': 'assistant provider account model best quota claude grok antigravity cursor codex opencode' });
  const paint = () => host.replaceChildren(...buildControls(false, paint));
  paint();
  const off = on('state', () => {
    if (!host.isConnected) { off(); return; }
    paint();
  });
  return host;
}

export function paintAssistantPill(btn) {
  if (!btn) return;
  ensureStyle();
  const { provId, curProv, isAuto, activeAcct } = getInfo();
  const hc = HCOLOR[provId] || '#9d9a92';
  const accts = (curProv?.accounts || []).filter((a) => a.account != null);
  const label = activeAcct?.label
    || accts.find((a) => a.logged_in)?.label
    || (curProv?.name || HARNESS[provId] || provId);
  const pName = curProv?.name || HARNESS[provId] || provId;
  const text = label && label !== pName ? `${pName} · ${label}` : pName;
  const sig = `${provId}|${text}|${isAuto}`;
  if (btn._sig === sig) return;
  btn._sig = sig;
  btn.style.setProperty('--hc', hc);
  btn.title = `Assistant runs on ${pName}${label ? ' (' + label + (isAuto ? ', automatic' : ', pinned') + ')' : ''}. Click to change provider, account, or model.`;
  btn.replaceChildren(
    h('span.ap-ic', { html: hlogo(provId) }),
    h('span.ap-txt', {}, text),
    h('span.ap-chv', { 'aria-hidden': 'true' }, '▾'),
  );
}

export function openAssistantPicker(anchorEl) {
  ensureStyle();
  const r = anchorEl.getBoundingClientRect();
  const body = h('div.ast-pop');
  const paint = () => body.replaceChildren(...buildControls(true, () => { closeSheet(); }));
  paint();
  openMenu({ x: Math.max(8, Math.min(r.left, innerWidth - 360)), y: r.bottom + 6 }, body);
}

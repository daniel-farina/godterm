import { $, h, esc, store, toast, icon, idOf, on, emit } from './util.js';
import { tool } from './conn.js';
import { S, tabById, acctOf } from './state.js';
import { openSheet, openMenu, closeSheet } from './sheet.js';
import { panes } from './term.js';
import { HCOLOR, hlogo, qwenPillMeta } from './avatar.js';

let cachedStatus = null;
export const lastQwen4Status = () => cachedStatus;

export const QWEN_HARNESSES = [
  {
    id: 'claude',
    name: 'Claude Code',
    pill: 'Claude',
    logo: 'claude',
    color: HCOLOR.claude,
    badge: 'Default',
    desc: 'Anthropic /v1/messages · adaptive thinking · MCP & resume',
  },
  {
    id: 'opencode',
    name: 'OpenCode',
    pill: 'OpenCode',
    logo: 'opencode',
    color: HCOLOR.opencode,
    badge: '',
    desc: 'OpenAI-compatible /v1 · isolated per-tab oMLX config',
  },
  {
    id: 'qwen_code',
    name: 'Qwen Code',
    pill: 'Qwen',
    logo: 'qwen',
    color: HCOLOR.qwen,
    badge: '',
    desc: 'Alibaba native Qwen4 CLI (@qwen-code/qwen-code)',
  },
];

export function activeQwenHarness() {
  const openQwen = (S.tabs || []).find((t) => (t.harness || S.accounts.find((a) => a.account === t.account)?.harness) === 'qwen');
  if (openQwen?.qwen_harness) return openQwen.qwen_harness;
  return store.get('qwen.harness', 'claude') || 'claude';
}

export function setActiveQwenHarness(qh) {
  store.set('qwen.harness', qh || 'claude');
}

export async function fetchQwen4Status(harness = null) {
  const args = harness ? { harness } : {};
  const r = await tool('qwen4_status', args, 20000);
  if (r.ok === false || r.error) {
    return { ok: false, error: r.error || r.result?.error || 'Could not check Qwen4 status' };
  }
  const data = r.result || r;
  cachedStatus = data;
  emit('qwen4-status', data);
  return { ok: true, data };
}

export async function setQwen4Options(opts = {}) {
  const r = await tool('qwen4_set_options', opts, 60000);
  if (r.ok === false || r.error) {
    return { ok: false, error: r.error || r.result?.error || 'Could not update Qwen4 options' };
  }
  const data = r.result || r;
  cachedStatus = data;
  emit('qwen4-status', data);
  return { ok: true, data };
}

export function openQwenOptionsPopover(rect, targetTabId = null) {
  const wrap = h('div.qw-pop');
  let st = cachedStatus;
  let busy = false;
  let busyMsg = '';

  const apply = async (payload, label) => {
    busy = true;
    busyMsg = label || 'Updating…';
    paint();
    const r = await setQwen4Options(payload);
    busy = false;
    busyMsg = '';
    if (!r.ok) {
      toast(r.error || 'Qwen4 option update failed', 'error');
    } else {
      st = r.data;
      if (payload.restart_server) toast('oMLX server reloaded', 'ok');
      else if (payload.loop_cd_omega != null && Number(st?.options?.active_loop_depth || 1) > 1) {
        toast(`LoopCD-Hidden ${payload.loop_cd_omega > 0 ? 'On (live)' : 'Off (live)'}`, 'ok');
      } else if (st?.options?.restart_needed) {
        toast('Saved — click Apply & Reload oMLX when ready', 'info');
      } else {
        toast('Qwen4 options saved', 'ok');
      }
    }
    paint();
  };

  const paint = () => {
    if (!wrap.isConnected && wrap.childNodes.length) return;
    wrap.replaceChildren(
      h('div.qw-pop-h', {},
        h('span.qb-ic', { html: hlogo('qwen') }),
        h('b', {}, 'Qwen4 Options'),
        busy ? h('span.qb-pill.info', {}, busyMsg) : null,
        h('button.ib.sm', { type: 'button', 'aria-label': 'Close', onclick: closeSheet, html: icon('x') })),
      st
        ? buildQwenOptionsSection(st, { busy, compact: true, onApply: apply, targetTabId })
        : h('div.qb-loading', {}, 'Loading Qwen4 options…'));
  };

  paint();
  openMenu({ x: rect.left, y: rect.top - 6, up: true }, wrap);
  fetchQwen4Status(null).then((r) => {
    if (r.ok && wrap.isConnected) {
      st = r.data;
      paint();
    }
  });
}

function anyQwenTabBusy() {
  return (S.tabs || []).some((t) => {
    const hName = t.harness || S.accounts?.find((a) => a.account === t.account)?.harness;
    return hName === 'qwen' && (t.busy || t.state === 'working');
  });
}

function focusedQwenTab(targetTabId = null) {
  if (targetTabId) {
    const explicit = tabById(targetTabId);
    if (explicit && (explicit.harness || acctOf(explicit.account)?.harness) === 'qwen') return explicit;
  }
  const fid = panes.focused()?.id;
  const focused = fid ? tabById(fid) : null;
  if (focused) {
    const hName = focused.harness || acctOf(focused.account)?.harness;
    if (hName === 'qwen') return focused;
  }
  return (S.tabs || []).find((x) => (x.harness || acctOf(x.account)?.harness) === 'qwen') || null;
}

function fmtK(n) {
  if (!n || n <= 0) return '0';
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${Math.round(n / 1_000)}k`;
  return String(n);
}

function buildQwenOptionsSection(st, { busy = false, compact = false, onApply, targetTabId = null }) {
  const opts = st?.options || {
    loop_depth: 1,
    active_loop_depth: 1,
    loop_cd_omega: 0,
    loop_adapter_installed: false,
    loop_patch_installed: false,
    mtp_enabled: true,
    turboquant_kv_enabled: false,
    ple_ssd_offload: false,
    activation_fp16_enabled: false,
    a8_prefill_enabled: false,
    burst_decode_mode: 'balanced',
    memory_guard_tier: 'balanced',
    auto_compact_mode: 'auto',
    auto_compact_pct: 35,
    recommended_auto_compact_pct: 35,
    recommended_auto_compact_reason: 'RAM-based auto-compact suggestion',
    restart_needed: false,
  };
  const depth = Number(opts.loop_depth || 1);
  const activeDepth = Number(opts.active_loop_depth || 1);
  const loopCdOn = Number(opts.loop_cd_omega || 0) > 0.001;
  const srvUp = !!st?.server?.running;
  const act = st?.live_activity || null;

  const seg = (items, cur, pick, full = false) => h('div.qw-seg' + (full ? '.full' : ''), {}, items.map(([val, lbl, tip]) =>
    h('button.qw-sb' + (cur === val ? '.on' : ''), {
      type: 'button',
      disabled: busy,
      title: tip || lbl,
      onclick: () => pick(val),
    }, lbl)));

  const sw = (checked, label, tip, disabled, toggle) => h('button.qw-sw' + (checked ? '.on' : ''), {
    type: 'button',
    role: 'switch',
    'aria-checked': String(!!checked),
    'aria-label': label,
    title: tip || label,
    disabled: busy || disabled,
    onclick: () => toggle(!checked),
  }, h('i'));

  const rows = [];

  // 0. Live oMLX Telemetry Banner (prefill progress, throttle chunk, RAM pressure)
  if (act && (act.summary || act.memory_gb != null)) {
    const isWarn = !!act.throttled || act.memory_pressure === 'hard' || act.memory_pressure === 'aborted' || act.memory_pressure === 'soft';
    const target = Math.max(Number(act.prefill_target || 0), Number(act.total_tokens || 0));
    const done = Math.min(Number(act.prefill_done || 0), target);
    const pct = act.phase === 'prefilling' && target > 0 ? Math.max(2, Math.min(100, Math.round((done / target) * 100))) : null;
    const ramBit = act.memory_gb != null ? `${Number(act.memory_gb).toFixed(1)} GB` : '';
    const pressBit = act.memory_pressure && act.memory_pressure !== 'ok' ? ` · ${act.memory_pressure} RAM` : '';
    rows.push(h('div.qw-live' + (isWarn ? '.warn' : ''), {},
      h('div.qw-live-top', {},
        h('span.qw-live-sum', {}, act.summary || `oMLX ${act.phase || 'idle'}`),
        ramBit ? h('span.qw-live-ram', {}, `${ramBit}${pressBit}`) : null),
      pct != null ? h('div.qw-live-bar', {}, h('i', { style: `width:${pct}%` })) : null));
  }

  // 0b. Active Local Model Dropdown (multi-model selector + Model Manager shortcut)
  const instModels = Array.isArray(st?.installed_models) ? st.installed_models : [];
  const isAppleSi = st?.apple_silicon !== false;
  const fallbackQuant = isAppleSi ? 'MLX' : 'Local';
  const curModelId = st?.active_model || st?.server?.active_model || (isAppleSi ? 'Qwen4-35B-A3B-oQ6e-mtp' : 'Qwen/Qwen4-35B-A3B');
  const modelChoices = instModels.length
    ? instModels
    : [{ id: curModelId, size_gb: 0, quant: fallbackQuant, active: true }];
  if (!modelChoices.some((m) => m.id === curModelId)) {
    modelChoices.unshift({ id: curModelId, size_gb: 0, quant: fallbackQuant, active: true });
  }
  const modelSelect = h('select.qw-msel', {
    disabled: busy,
    'aria-label': 'Active Local Model',
    onchange: async () => {
      const nextId = modelSelect.value;
      if (!nextId || nextId === curModelId) return;
      const fTab = focusedQwenTab(targetTabId);
      modelSelect.disabled = true;
      const r = await tool('local_models_select', fTab ? { model_id: nextId, tab: fTab.id } : { model_id: nextId }, 45000);
      modelSelect.disabled = false;
      if (r.ok === false || r.error) {
        toast(r.error || r.result?.error || 'Could not switch model', 'error');
        modelSelect.value = curModelId;
      } else {
        toast(r.result?.say || `Switched active model to ${nextId}`, 'ok');
        await fetchQwen4Status(null);
      }
    },
  }, modelChoices.map((m) =>
    h('option', {
      value: m.id,
      selected: m.id === curModelId,
    }, `${m.id}${m.size_gb ? ` (${m.size_gb} GB)` : ''}`)));

  rows.push(h('div.qw-orow.stack', {},
    h('div.qw-otxt', {},
      h('b', {}, 'Active Model', h('span.qw-obadge.on', {}, `${modelChoices.length} installed`))),
    h('div.qw-mbar', {},
      modelSelect,
      h('button.btn.sm', {
        type: 'button',
        disabled: busy,
        title: 'Open Local Model Manager (download, search Hugging Face, view reliability stats)',
        onclick: () => { closeSheet(); openLocalModelManagerSheet(); },
      }, 'Models…'))));

  // 0c. 1-click Speed Presets + Last Benchmark Summary
  const curPreset = depth === 2
    ? 'max_reasoning'
    : (opts.turboquant_kv_enabled && depth === 1)
      ? 'long_context'
      : (depth === 1 && opts.mtp_enabled && !opts.turboquant_kv_enabled && (opts.burst_decode_mode === 'aggressive'))
        ? 'max_speed'
        : 'balanced';
  const lastBench = st?.last_benchmark || null;
  const bestBench = st?.best_benchmark || null;
  const benchBits = [];
  if (lastBench?.avg_decode_tok_s) {
    benchBits.push(`Last: ${Number(lastBench.avg_decode_tok_s).toFixed(1)} tok/s · ${Math.round(Number(lastBench.avg_ttft_ms || 0))}ms TTFT`);
  }
  if (bestBench?.avg_decode_tok_s && bestBench.avg_decode_tok_s !== lastBench?.avg_decode_tok_s) {
    benchBits.push(`Best: ${Number(bestBench.avg_decode_tok_s).toFixed(1)} tok/s`);
  }
  rows.push(h('div.qw-orow.stack', {},
    h('div.qw-otxt', {},
      h('b', {}, 'Speed Preset',
        bestBench?.avg_decode_tok_s ? h('span.qw-obadge.on', {}, `Peak ${Number(bestBench.avg_decode_tok_s).toFixed(1)} tok/s`) : null),
      h('small', {}, benchBits.length ? benchBits.join(' · ') : '1-click tuning for Apple Silicon / oMLX (reload oMLX after switching)')),
    seg([
      ['max_speed', 'Max Speed', 'T=1 + MTP + PLE in RAM (64GB+) + FP16 KV + Aggressive Burst (highest tok/s)'],
      ['balanced', 'Balanced', 'T=1 + MTP + Balanced Burst'],
      ['max_reasoning', 'Reasoning', 'Looped T=2 + LoopCD ω=0.15 + MTP + Aggressive Burst'],
      ['long_context', 'Long Ctx', 'T=1 + MTP + TurboQuant 4-bit KV + Aggressive Burst (200K-1M ctx)'],
    ], curPreset, (preset) =>
      onApply({ speed_preset: preset }, `Applying ${preset.replace('_', ' ')} preset…`), true)));

  // 1. Looped-Qwen4 Recurrent Depth (T=1 / T=2 / T=3)
  const loopSub = !opts.loop_adapter_installed
    ? '23 MB sidecar · +18.3 pp LiveCodeBench (click T=2/T=3 to download)'
    : depth > 1
      ? (activeDepth === depth
          ? `Active T=${activeDepth} (${depth === 2 ? '56' : '72'} layers · +18.3 pp LCB)`
          : `Saved T=${depth} (running T=${activeDepth} — reload oMLX to apply)`)
      : 'Off (40 layers) · 23 MB sidecar ready';

  rows.push(h('div.qw-orow', {},
    h('div.qw-otxt', {},
      h('b', {}, 'Looped Depth', depth > 1 ? h('span.qw-obadge.on', {}, `T=${depth}`) : null),
      h('small', {}, loopSub)),
    seg([
      [1, 'Off', 'Standard 40-layer pass (T=1, fastest)'],
      [2, 'T=2', '56 effective layers (+40% KV, ~1.4x compute)'],
      [3, 'T=3', '72 effective layers (+18.3 pp LiveCodeBench, +80% KV)'],
    ], depth, (d) => onApply({ loop_depth: d }, d > 1 && !opts.loop_adapter_installed ? 'Downloading 23 MB Looped-Qwen4 sidecar…' : `Setting Looped Depth to ${d === 1 ? 'Off (T=1)' : `T=${d}`}…`))));

  // 2. LoopCD-Hidden (ω=0.15) — live hot-toggle when T>=2
  rows.push(h('div.qw-orow', {},
    h('div.qw-otxt', {},
      h('b', {}, 'LoopCD-Hidden', loopCdOn && depth > 1 ? h('span.qw-obadge.on', {}, '0.15') : null),
      h('small', {}, depth > 1 ? 'ω=0.15 contrastive depth (live hot-toggle, +3 pp LCB Hard)' : 'Requires Looped Depth T=2 or T=3')),
    sw(loopCdOn, 'LoopCD-Hidden', 'Toggle LoopCD-Hidden ω=0.15', depth <= 1, (on) =>
      onApply({ loop_cd_omega: on ? 0.15 : 0.0 }, on ? 'Enabling LoopCD-Hidden (ω=0.15)…' : 'Disabling LoopCD-Hidden…'))));

  // 3. MTP Speculative Decode
  rows.push(h('div.qw-orow', {},
    h('div.qw-otxt', {},
      h('b', {}, 'MTP Speculative'),
      h('small', {}, 'Embedded multi-token draft head (faster decode)')),
    sw(opts.mtp_enabled, 'MTP Speculative', 'Toggle Qwen4 Lightning MTP speculative decode', false, (on) =>
      onApply({ mtp_enabled: on }, `${on ? 'Enabling' : 'Disabling'} MTP…`))));

  // 4. TurboQuant 4-bit KV Cache
  rows.push(h('div.qw-orow', {},
    h('div.qw-otxt', {},
      h('b', {}, 'TurboQuant KV'),
      h('small', {}, '4-bit KV cache (~50% less context RAM; great with T=2/T=3)')),
    sw(opts.turboquant_kv_enabled, 'TurboQuant KV', 'Toggle 4-bit TurboQuant KV cache', false, (on) =>
      onApply({ turboquant_kv_enabled: on }, `${on ? 'Enabling' : 'Disabling'} TurboQuant 4-bit KV…`))));

  // 5. PLE SSD Offload
  rows.push(h('div.qw-orow', {},
    h('div.qw-otxt', {},
      h('b', {}, 'PLE SSD Offload'),
      h('small', {}, st?.ram_gb >= 64
        ? 'Off recommended on 64GB+ Macs (keeps ~10 GB table in fast RAM)'
        : 'Stream L2 3-gram table from SSD (saves ~10 GB RAM)')),
    sw(opts.ple_ssd_offload, 'PLE SSD Offload', 'Toggle PLE SSD offload', false, (on) =>
      onApply({ ple_ssd_offload: on }, `${on ? 'Enabling' : 'Disabling'} PLE SSD offload…`))));

  // 5b. Activation FP16 + Burst Decode (Apple Silicon / oMLX speed knobs)
  if (isAppleSi) {
    rows.push(h('div.qw-orow', {},
      h('div.qw-otxt', {},
        h('b', {}, 'Activation FP16'),
        h('small', {}, 'Cast bf16 norms/embeddings to native GPU float16 (benchmark to verify)')),
      sw(!!opts.activation_fp16_enabled, 'Activation FP16', 'Recast bfloat16 leaves to float16 after load', false, (on) =>
        onApply({ activation_fp16_enabled: on }, `${on ? 'Enabling' : 'Disabling'} Activation FP16…`))));

    rows.push(h('div.qw-orow', {},
      h('div.qw-otxt', {},
        h('b', {}, 'Burst Decode'),
        h('small', {}, 'Batch Metal decode steps to cut Python overhead')),
      seg([
        ['off', 'Off', 'Yield every token (lowest latency, slowest tok/s)'],
        ['balanced', 'Bal', 'Balanced burst window (0.1s)'],
        ['aggressive', 'Aggr', 'Aggressive burst window (0.2s, highest tok/s)'],
      ], opts.burst_decode_mode || 'balanced', (mode) =>
        onApply({ burst_decode_mode: mode }, `Setting Burst Decode to ${mode}…`))));
  }

  // 6. Auto-Compact (RAM-aware suggestion for Claude Code local Qwen4 tabs)
  const acMode = opts.auto_compact_mode || 'auto';
  const acPct = Number(opts.auto_compact_pct || 0);
  const recPct = Number(opts.recommended_auto_compact_pct || 35);
  const acCur = acMode === 'auto' ? 'auto' : acMode === 'off' || acPct === 0 ? 'off' : acPct;
  const acBadge = acMode === 'auto'
    ? `Auto ${recPct}%`
    : acPct > 0
      ? `${acPct}%`
      : 'Off';
  const acSub = opts.recommended_auto_compact_reason
    || `${st?.ram_gb ? `${st.ram_gb} GB RAM` : 'Local RAM'} → ${recPct}% recommended (compacts before OOM/throttle)`;

  rows.push(h('div.qw-orow.stack', {},
    h('div.qw-otxt', {},
      h('b', {}, 'Auto-Compact', h('span.qw-obadge' + (acPct > 0 ? '.on' : ''), {}, acBadge)),
      h('small', {}, acSub)),
    seg([
      ['auto', 'Auto', `Use RAM-based suggestion (${recPct}%) for new Qwen4 Claude tabs`],
      [20, '20%', 'Compact early at 20% context (best for 48–64 GB RAM or T=3)'],
      [35, '35%', 'Compact at 35% context (sweet spot for 96–128 GB RAM + T=2)'],
      [50, '50%', 'Compact at 50% context (best for 128–192+ GB RAM)'],
      ['off', 'Off', 'Use Claude Code default compaction threshold'],
    ], acCur, (val) =>
      onApply(
        { auto_compact_pct: val },
        val === 'auto'
          ? `Setting Auto-Compact to Auto (${recPct}% suggested)…`
          : val === 'off'
            ? 'Disabling local Auto-Compact override…'
            : `Setting Auto-Compact to ${val}%…`,
      ), true)));

  // 7. Memory Guard Tier
  rows.push(h('div.qw-orow', {},
    h('div.qw-otxt', {},
      h('b', {}, 'Memory Guard'),
      h('small', {}, 'oMLX prefill RAM ceiling tier')),
    seg([
      ['safe', 'Safe', 'Conservative RAM headroom'],
      ['balanced', 'Bal', 'Balanced RAM headroom (default)'],
      ['aggressive', 'Aggr', 'Max context headroom for 400K+ sessions'],
    ], opts.memory_guard_tier || 'balanced', (tier) =>
      onApply({ memory_guard_tier: tier }, `Setting Memory Guard to ${tier}…`))));

  let armConfirm = false;
  let armTimer = null;
  const srvLabel = isAppleSi ? 'oMLX' : (st?.runtime?.installed && st?.runtime?.name ? st.runtime.name : 'Local Server');
  const reloadBtn = h('button.btn.sm' + (opts.restart_needed ? '.pri' : ''), {
    type: 'button',
    disabled: busy,
    onclick: () => {
      // WKWebView silently returns false from window.confirm(); use an inline 2-click confirm when a Qwen tab is busy.
      if (srvUp && anyQwenTabBusy() && !armConfirm) {
        armConfirm = true;
        reloadBtn.textContent = 'Confirm Reload (tab busy)?';
        reloadBtn.classList.add('err');
        clearTimeout(armTimer);
        armTimer = setTimeout(() => {
          armConfirm = false;
          reloadBtn.textContent = opts.restart_needed ? `Apply & Reload ${srvLabel}` : `Reload ${srvLabel}`;
          reloadBtn.classList.remove('err');
        }, 6000);
        return;
      }
      armConfirm = false;
      clearTimeout(armTimer);
      onApply({ restart_server: true }, srvUp ? `Reloading ${srvLabel} server…` : `Starting ${srvLabel} server…`);
    },
  }, srvUp ? (opts.restart_needed ? `Apply & Reload ${srvLabel}` : `Reload ${srvLabel}`) : `Start ${srvLabel}`);

  const footKids = [reloadBtn];
  if (srvUp) {
    const benchBtn = h('button.btn.sm', {
      type: 'button',
      disabled: busy,
      title: 'Run a live streaming tok/s + TTFT benchmark on the active local model and save to history',
      onclick: async () => {
        benchBtn.disabled = true;
        benchBtn.textContent = 'Benchmarking…';
        const r = await tool('local_model_lab', { action: 'benchmark', max_tokens: 256, runs: 1 }, 180000);
        if (r.ok === false || r.error) {
          toast(r.error || r.result?.error || 'Benchmark failed', 'error');
          benchBtn.disabled = false;
          benchBtn.textContent = 'Benchmark';
        } else {
          toast(r.result?.say || 'Benchmark complete', 'ok');
          await fetchQwen4Status(null);
          benchBtn.disabled = false;
          benchBtn.textContent = 'Benchmark';
        }
      },
    }, 'Benchmark');
    footKids.push(benchBtn);
  }
  const fQwen = focusedQwenTab(targetTabId);
  if (compact && fQwen) {
    const highCtx = !!act?.throttled || Number(act?.total_tokens || 0) >= 200_000 || act?.memory_pressure === 'hard' || act?.memory_pressure === 'aborted';
    const compactBtn = h('button.btn.sm' + (highCtx ? '.warn' : ''), {
      type: 'button',
      disabled: busy,
      title: `Fast-compact ${fQwen.name} from disk (${act?.total_tokens ? fmtK(act.total_tokens) + ' tok' : 'handoff + /clear'}) in ~2s without waiting on a slow local prefill`,
      onclick: async () => {
        compactBtn.disabled = true;
        compactBtn.textContent = 'Compacting…';
        const r = await tool('fast_compact_tab', { tab: fQwen.id }, 20000);
        if (r.ok === false || r.error) {
          toast(r.error || r.result?.error || 'Fast compact failed', 'error');
          compactBtn.disabled = false;
          compactBtn.textContent = 'Fast Compact';
        } else {
          toast(r.result?.say || `Fast-compacted ${fQwen.name}`, 'ok');
          closeSheet();
        }
      },
    }, highCtx ? 'Fast Compact ⚠' : 'Fast Compact');
    footKids.push(compactBtn);
  }
  if (compact) {
    footKids.push(h('button.btn.sm', { type: 'button', disabled: busy, onclick: () => { closeSheet(); openLocalModelManagerSheet(); } }, 'Model Manager'));
    footKids.push(h('button.btn.sm', { type: 'button', disabled: busy, onclick: () => qwen4Sheet() }, 'Setup…'));
  }

  return h('div.qw-opts' + (compact ? '.compact' : ''), {},
    !compact ? h('div.qw-shead', {},
      h('span.qw-lbl', {}, 'Qwen4 Model Options & Add-ons'),
      opts.restart_needed ? h('span.qw-obadge.warn', {}, 'Reload to apply') : null) : null,
    h('div.qw-olist', {}, rows),
    h('div.qw-ofoot', {}, footKids));
}

export async function launchQwen4Tab({ harness = 'claude', dir = '', name = '', prompt = '', worktree = false, worktree_branch = '' } = {}) {
  setActiveQwenHarness(harness);
  const ensured = await tool('qwen4_ensure_account', { harness }, 25000);
  if (ensured.ok === false || ensured.error) {
    toast(ensured.error || ensured.result?.error || 'Could not prepare Qwen4 account', 'error');
    return null;
  }
  const res = ensured.result || ensured;
  const account = res.account;
  if (!account) {
    toast('Qwen4 account could not be provisioned', 'error');
    return null;
  }
  const args = { account };
  if (dir.trim()) args.dir = dir.trim();
  if (name.trim()) args.name = name.trim();
  if (worktree) {
    args.worktree = true;
    if (worktree_branch.trim()) args.worktree_branch = worktree_branch.trim();
  }
  if (prompt.trim()) args.prompt = prompt.trim();
  toast(`Opening Qwen4 (${qwenPillMeta(harness).label}) tab...`, 'info');
  const opened = await tool('open_tab', args, 60000);
  if (opened.ok === false || opened.error) {
    toast(opened.error || opened.result?.error || 'Could not open Qwen4 tab', 'error');
    return opened;
  }
  const tid = opened?.result?.tab || opened?.result?.tab_id || opened?.result?.tabs?.[0];
  if (tid) setTimeout(() => panes.show(idOf(tid)), 300);
  toast(opened?.result?.say || `Opened Qwen4 (${qwenPillMeta(harness).label})`, 'ok');
  return opened;
}

function checkRow(ok, warn, label, detail) {
  const cls = ok ? 'ok' : warn ? 'warn' : 'bad';
  const mark = ok ? '✓' : warn ? '•' : '✕';
  return h('div.qw-chk', {},
    h('span.qw-chk-ic.' + cls, {}, mark),
    h('div.qw-chk-body', {},
      h('b', {}, label),
      detail ? h('small', {}, detail) : null));
}

export function renderQwen4Panel({
  container,
  initialHarness = null,
  onHarnessChange = null,
  onReadyChange = null,
  compact = false,
} = {}) {
  let sel = initialHarness || activeQwenHarness();
  let status = null;
  let loading = true;
  let busyAction = '';
  let errText = '';
  let pollTimer = null;
  let showXplat = false;

  const fmtBytes = (b) => {
    const n = Number(b || 0);
    if (n <= 0) return '0 MB';
    if (n >= 1073741824) return `${(n / 1073741824).toFixed(2)} GB`;
    return `${(n / 1048576).toFixed(0)} MB`;
  };
  const fmtEta = (secs) => {
    if (secs == null || !Number.isFinite(secs) || secs <= 0) return '';
    const s = Math.round(secs);
    if (s < 60) return `~${s}s left`;
    const m = Math.floor(s / 60);
    const rem = s % 60;
    if (m < 60) return `~${m}m ${rem}s left`;
    const hr = Math.floor(m / 60);
    return `~${hr}h ${m % 60}m left`;
  };
  const cancelDownload = async (deletePartial = false) => {
    const r = await tool('local_models_cancel_download', { delete_partial: deletePartial }, 15000);
    if (r.ok === false || r.error) {
      toast(r.error || r.result?.error || 'Could not cancel download', 'error');
      return;
    }
    const data = r.result || r;
    if (data.status) st = data.status;
    stopPoll();
    toast(data.say || 'Download cancelled', 'info');
    if (body.isConnected) paint();
  };

  const stopPoll = () => {
    if (pollTimer) { clearTimeout(pollTimer); pollTimer = null; }
  };

  const isHarnessInstalled = (st, hId) => !!st?.harnesses?.[hId]?.installed;
  const isReadyFor = (st, hId) => !!(st?.ready_by_harness?.[hId] ?? (isHarnessInstalled(st, hId) && st?.server?.running && st?.server?.has_qwen4));

  const notifyReady = () => {
    if (onReadyChange) onReadyChange({ ready: isReadyFor(status, sel), harness: sel, status });
  };

  const schedulePoll = () => {
    stopPoll();
    if (!container.isConnected) return;
    if (status?.setup_job?.running) {
      pollTimer = setTimeout(async () => {
        if (!container.isConnected) return;
        await refresh(false);
      }, 1400);
    }
  };

  const refresh = async (showSpin = false) => {
    if (showSpin) { loading = true; paint(); }
    const r = await fetchQwen4Status(null);
    if (!container.isConnected) return;
    loading = false;
    if (!r.ok) {
      errText = r.error || 'Failed to query Qwen4 status';
      paint();
      notifyReady();
      return;
    }
    errText = '';
    status = r.data;
    paint();
    notifyReady();
    schedulePoll();
  };

  const startServer = async () => {
    busyAction = 'Starting local Qwen4 server...';
    paint();
    const r = await tool('qwen4_start', {}, 60000);
    busyAction = '';
    if (r.ok === false || r.error) {
      toast(r.error || r.result?.error || 'Could not start Qwen4 server', 'error');
    } else {
      status = r.result || r;
      if (status?.server?.running) toast('Qwen4 server started', 'ok');
      else toast('Server launch triggered; warming up...', 'info');
    }
    await refresh(false);
  };

  const runInstall = async (onlyCli = false) => {
    busyAction = onlyCli ? `Installing ${qwenPillMeta(sel).label} CLI...` : 'Starting 1-click Qwen4 setup...';
    paint();
    const r = await tool('qwen4_install', { harness: sel, only_cli: onlyCli }, 30000);
    busyAction = '';
    if (r.ok === false || r.error) {
      toast(r.error || r.result?.error || 'Install did not start', 'error');
    } else {
      status = r.result || r;
      toast(onlyCli ? `Installing ${qwenPillMeta(sel).label}...` : 'Qwen4 setup started', 'info');
    }
    paint();
    notifyReady();
    schedulePoll();
  };

  const paint = () => {
    if (!container) return;
    const kids = [];

    // 1. Harness selector
    kids.push(h('div.qw-sec', {},
      h('div.qw-shead', {},
        h('span.qw-lbl', {}, 'Coding Harness for Qwen4'),
        h('button.qw-ref', { type: 'button', onclick: () => refresh(true), title: 'Re-check Qwen4 requirements' }, loading ? 'Checking...' : '↻ Refresh')),
      h('div.qw-hgrid', {}, QWEN_HARNESSES.map((m) => {
        const inst = status ? isHarnessInstalled(status, m.id) : null;
        const on = sel === m.id;
        return h('button.qw-hcard' + (on ? '.on' : ''), {
          type: 'button',
          style: `--hc:${m.color}`,
          onclick: () => {
            sel = m.id;
            setActiveQwenHarness(sel);
            if (onHarnessChange) onHarnessChange(sel);
            paint();
            notifyReady();
          },
        },
        h('span.qw-hic', { html: hlogo(m.logo) }),
        h('span.qw-htxt', {},
          h('span.qw-hname', {},
            h('b', {}, m.name),
            m.badge ? h('span.qw-tag', {}, m.badge) : null),
          h('small', {}, inst === true ? 'Installed' : inst === false ? 'Not installed' : 'Checking...')));
      }))));

    if (loading && !status) {
      kids.push(h('div.qw-banner.info', {}, 'Checking local Qwen4 runtime, model weights, and CLI harnesses...'));
      container.replaceChildren(...kids);
      return;
    }

    if (errText && !status) {
      kids.push(h('div.qw-banner.bad', {}, errText));
      container.replaceChildren(...kids);
      return;
    }

    const st = status || {};
    const hInfo = st.harnesses?.[sel] || { name: qwenPillMeta(sel).label, installed: false, install_cmd: '' };
    const srv = st.server || {};
    const rt = st.runtime || {};
    const mdl = st.model || {};
    const job = st.setup_job || {};
    const ready = isReadyFor(st, sel);
    const serverUpWithModel = !!(srv.running && srv.has_qwen4);
    const canStartOnly = !!(hInfo.installed && st.server_can_start);
    const onlyCliMissing = !!(serverUpWithModel && !hInfo.installed);

    // 2. Status summary banner
    const activeModel = srv.active_model || mdl.id || 'Qwen4-35B-A3B-oQ6e-mtp';
    const urlShort = String(srv.url || 'http://127.0.0.1:8092').replace(/^https?:\/\//, '');
    if (ready) {
      kids.push(h('div.qw-banner.ok', {},
        h('span.qw-bdot.ok'),
        h('div.qw-btxt', {},
          h('b', {}, `Ready · ${rt.name || 'oMLX'} · ${urlShort} · ${activeModel}`),
          h('small', {}, `${st.gpu || st.platform || 'Local'}${st.ram_gb ? ` · ${st.ram_gb} GB RAM` : ''} · ${hInfo.name} harness`))));
    } else if (busyAction) {
      kids.push(h('div.qw-banner.info', {}, h('span.qw-bdot.warn'), h('div.qw-btxt', {}, h('b', {}, busyAction))));
    } else if (job.running) {
      kids.push(h('div.qw-banner.info', {},
        h('span.qw-bdot.warn'),
        h('div.qw-btxt', {},
          h('b', {}, `Installing & configuring Qwen4 (${job.progress_pct || 0}%)...`),
          h('small', {}, `Stage: ${job.stage || 'working'}`))));
    } else if (canStartOnly) {
      kids.push(h('div.qw-banner.warn', {},
        h('span.qw-bdot.warn'),
        h('div.qw-btxt', {},
          h('b', {}, `Qwen4 installed — local server is stopped`),
          h('small', {}, `${rt.name || 'oMLX'} & ${mdl.id} are ready on disk`)),
        h('button.btn.sm.pri', { type: 'button', onclick: startServer }, 'Start Qwen4 Server')));
    } else if (onlyCliMissing) {
      kids.push(h('div.qw-banner.warn', {},
        h('span.qw-bdot.warn'),
        h('div.qw-btxt', {},
          h('b', {}, `${hInfo.name} CLI is not installed`),
          h('small', {}, `${rt.name || 'Local'} server is already live at ${urlShort} with ${activeModel}`)),
        h('button.btn.sm.pri', { type: 'button', onclick: () => runInstall(true) }, `Install ${hInfo.name}`)));
    } else {
      kids.push(h('div.qw-banner.warn', {},
        h('span.qw-bdot.warn'),
        h('div.qw-btxt', {},
          h('b', {}, 'Local Qwen4 setup needed'),
          h('small', {}, `${st.platform === 'macos' && st.apple_silicon ? 'Apple Silicon 1-click oMLX setup available' : `${st.platform || 'Cross-platform'} local server setup`}`)),
        h('button.btn.sm.pri', { type: 'button', onclick: () => runInstall(false) }, '1-Click Install & Configure')));
    }

    // 3. Model Options & Add-ons (Looped-Qwen4, LoopCD, MTP, TurboQuant, PLE, Memory Guard)
    if (st.options && (mdl.installed || rt.installed || srv.running)) {
      kids.push(buildQwenOptionsSection(st, {
        busy: !!busyAction,
        compact: false,
        onApply: async (payload, label) => {
          busyAction = label || 'Updating Qwen4 options…';
          paint();
          const r = await setQwen4Options(payload);
          busyAction = '';
          if (!r.ok) toast(r.error || 'Could not update Qwen4 options', 'error');
          else {
            status = r.data;
            if (payload.restart_server) toast('oMLX server reloaded', 'ok');
            else if (status?.options?.restart_needed) toast('Saved — click Apply & Reload oMLX when ready', 'info');
            else toast('Qwen4 options updated', 'ok');
          }
          paint();
          notifyReady();
        },
      }));
    }

    // 4. Checklist (always shown if not ready or not compact)
    if (!ready || !compact) {
      const hwLabel = `${st.platform === 'macos' ? 'macOS' : st.platform === 'windows' ? 'Windows' : 'Linux'} (${st.arch || '?'})${st.ram_gb ? ` · ${st.ram_gb} GB RAM` : ''}`;
      const hwDetail = [st.gpu, st.recommended_ple_offload ? 'SSD PLE offload recommended (<64 GB)' : ''].filter(Boolean).join(' · ');
      kids.push(h('div.qw-chks', {},
        checkRow(true, false, `Hardware: ${hwLabel}`, hwDetail),
        checkRow(hInfo.installed, false, `${hInfo.name} CLI`, hInfo.installed ? hInfo.path : `Missing — ${hInfo.install_cmd}`),
        checkRow(rt.installed, false, `Local Runtime (${rt.name || 'omlx'})`, rt.installed ? rt.path : 'Not installed yet'),
        checkRow(mdl.installed, false, `Model Weights (${mdl.id || (st.apple_silicon === false ? 'Qwen/Qwen4-35B-A3B' : 'Qwen4-35B-A3B-oQ6e-mtp')})`,
          mdl.installed
            ? `${mdl.path}${mdl.size_gb ? ` (${mdl.size_gb} GB)` : ''}`
            : (st.apple_silicon === false
              ? 'Not downloaded yet (GGUF / vLLM via Model Manager or auto-pull)'
              : 'Not downloaded yet (~48.7 GB MLX oQ6e-mtp)')),
        checkRow(serverUpWithModel, srv.running && !srv.has_qwen4, `Local Server (${srv.url || 'http://127.0.0.1:8092'})`,
          serverUpWithModel ? `Online · ${(srv.models || []).length} model(s) · ${activeModel}`
            : srv.running ? 'Running, but Qwen4 model not loaded yet'
              : 'Stopped')));
    }

    // 4. Live setup log output (when running or recently finished)
    if (job.running || (job.logs && job.logs.length > 0 && (job.error || !ready))) {
      const logBox = h('pre.qw-log', {}, (job.logs || []).join('\n'));
      kids.push(h('div.qw-job', {},
        h('div.qw-jbar', {}, h('i', { style: `width:${Math.max(4, Math.min(100, job.progress_pct || 0))}%` })),
        logBox));
      setTimeout(() => { logBox.scrollTop = logBox.scrollHeight; }, 10);
    }

    // 5. Cross-platform notes (always shown on Linux/Windows, expandable on macOS)
    const isNonMac = st.platform && st.platform !== 'macos';
    if (isNonMac || !compact) {
      const toggle = !isNonMac ? h('button.qw-xbtn', { type: 'button', onclick: () => { showXplat = !showXplat; paint(); } },
        showXplat ? 'Hide Linux / Windows server details ▴' : 'Linux & Windows server setup ▾') : null;
      const details = (isNonMac || showXplat) ? h('div.qw-xplat', {},
        h('div.qw-xrow', {}, h('b', {}, 'Linux (CUDA / ROCm / CPU)'),
          h('code', {}, '~/.godterm/qwen4/start-linux.sh'),
          h('small', {}, 'Auto-detects local GGUF for `llama-server`, GPU `vllm serve`, or `ollama serve` on 127.0.0.1:8092.')),
        h('div.qw-xrow', {}, h('b', {}, 'Windows (CUDA / Ollama / WSL2)'),
          h('code', {}, '~/.godterm/qwen4/start-windows.ps1'),
          h('small', {}, 'Uses `llama-server` (local GGUF or HF repo), `ollama`, or WSL2 + vLLM on 127.0.0.1:8092.'))) : null;
      if (toggle || details) kids.push(h('div.qw-xwrap', {}, toggle, details));
    }

    container.replaceChildren(...kids);
  };

  paint();
  refresh(false);

  return {
    getHarness: () => sel,
    setHarness: (next) => { sel = next; setActiveQwenHarness(sel); paint(); notifyReady(); },
    isReady: () => isReadyFor(status, sel),
    refresh,
    destroy: stopPoll,
  };
}

export function qwen4Sheet(presetHarness = null, presetDir = null) {
  const panelHost = h('div.qw-host');
  const dir = h('input', { type: 'text', value: presetDir || store.get('newtab.dir', '') || '', placeholder: '~/project (optional)', autocapitalize: 'off', spellcheck: 'false' });
  const name = h('input', { type: 'text', placeholder: 'Optional tab title' });
  const prompt = h('textarea.f', { rows: 2, placeholder: 'Optional first prompt (Cmd+Enter to launch)' });
  const launchBtn = h('button.btn.pri', { type: 'button', disabled: true }, 'Launch Qwen4 tab');

  let ctl = null;
  const doLaunch = async () => {
    const qh = ctl ? ctl.getHarness() : (presetHarness || 'claude');
    if (dir.value.trim()) store.set('newtab.dir', dir.value.trim());
    closeSheet();
    await launchQwen4Tab({
      harness: qh,
      dir: dir.value,
      name: name.value,
      prompt: prompt.value,
    });
  };
  launchBtn.onclick = doLaunch;
  prompt.addEventListener('keydown', (e) => { if (e.key === 'Enter' && (e.metaKey || e.ctrlKey) && !launchBtn.disabled) { e.preventDefault(); doLaunch(); } });
  dir.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !launchBtn.disabled) { e.preventDefault(); doLaunch(); } });

  ctl = renderQwen4Panel({
    container: panelHost,
    initialHarness: presetHarness || activeQwenHarness(),
    onReadyChange: ({ ready, harness }) => {
      launchBtn.disabled = !ready;
      launchBtn.textContent = `Launch Qwen4 (${qwenPillMeta(harness).label})`;
    },
    compact: false,
  });

  openSheet({
    kind: 'qwen4',
    tall: true,
    wide: true,
    onClose: () => ctl?.destroy?.(),
  },
  h('div.sh-title', {},
    h('span', { style: 'display:inline-flex;align-items:center;gap:8px' },
      h('span', { style: `width:22px;height:22px;display:inline-grid;place-items:center;color:${HCOLOR.qwen}`, html: hlogo('qwen') }),
      'Qwen4 Local'),
    h('button.ib', { 'aria-label': 'Close', title: 'Close', onclick: closeSheet, html: icon('x') })),
  h('div.qw-sheet', {},
    panelHost,
    h('div.nt-grid2', {},
      h('label.field', {}, 'Project folder', dir),
      h('label.field', {}, 'Tab name (optional)', name)),
    h('label.field', {}, 'First prompt (optional)', prompt),
    h('div.acts', {},
      h('button.btn', { type: 'button', onclick: closeSheet }, 'Close'),
      h('button.btn', { type: 'button', onclick: () => { closeSheet(); openLocalModelManagerSheet(); } }, 'Model Manager…'),
      launchBtn)));
}

function fmtNum(n) {
  if (n == null || Number.isNaN(Number(n))) return '0';
  const v = Number(n);
  if (v >= 1_000_000) return `${(v / 1_000_000).toFixed(1)}M`;
  if (v >= 1_000) return `${(v / 1_000).toFixed(1)}k`;
  return String(v);
}

function ramFitMeta(fit, ramGb, platform = 'macos', isAppleSi = true) {
  const host = platform === 'windows' ? 'Windows' : platform === 'linux' ? 'Linux' : 'Mac';
  const ram = ramGb ? `${ramGb} GB` : host;
  if (fit === 'great') return { cls: 'ok', text: `Fits ${ram}` };
  if (fit === 'tight') return { cls: 'warn', text: 'Tight RAM' };
  if (fit === 'needs_ple') return { cls: 'warn', text: isAppleSi ? 'Needs PLE SSD' : 'Needs Offload' };
  return { cls: 'bad', text: 'Exceeds RAM' };
}

export function openLocalModelManagerSheet(initialTab = 'installed') {
  const body = h('div.lm-wrap');
  let st = null;
  let activeTab = initialTab; // 'installed' | 'discover'
  let searchQuery = '';
  let searchSort = 'trendingScore'; // 'trendingScore' | 'downloads' | 'likes'
  let mlxOnly = true;
  let mlxOnlyInitialized = false;
  let searchBusy = false;
  let searchResults = null; // null = showing curated catalog
  let searchErr = '';
  let searchErrWasAuth = false;
  let needsTokenBanner = false;
  let showTokenEditor = false;
  let tokenBusy = false;
  let tokenErr = '';
  let tokenDraft = '';
  let lastFailedRepo = '';
  let dismissedDlKey = '';
  let pollTimer = null;
  let armedDelete = null;
  let armedDeleteTimer = null;

  const parseDirectRepo = (raw) => {
    const t = (raw || '').trim().replace(/^https?:\/\/huggingface\.co\//i, '').replace(/^\/+|\/+$/g, '');
    if (!t || /\s/.test(t) || t.includes('..')) return '';
    const parts = t.split('/');
    if (parts.length !== 2 || !parts[0] || !parts[1]) return '';
    return `${parts[0]}/${parts[1]}`;
  };

  const fmtBytes = (b) => {
    const n = Number(b || 0);
    if (n <= 0) return '0 MB';
    if (n >= 1073741824) return `${(n / 1073741824).toFixed(2)} GB`;
    return `${(n / 1048576).toFixed(0)} MB`;
  };
  const fmtEta = (secs) => {
    if (secs == null || !Number.isFinite(secs) || secs <= 0) return '';
    const s = Math.round(secs);
    if (s < 60) return `~${s}s left`;
    const m = Math.floor(s / 60);
    const rem = s % 60;
    if (m < 60) return `~${m}m ${rem}s left`;
    const hr = Math.floor(m / 60);
    return `~${hr}h ${m % 60}m left`;
  };
  const cancelDownload = async (deletePartial = false) => {
    const r = await tool('local_models_cancel_download', { delete_partial: deletePartial }, 15000);
    if (r.ok === false || r.error) {
      toast(r.error || r.result?.error || 'Could not cancel download', 'error');
      return;
    }
    const data = r.result || r;
    if (data.status) st = data.status;
    stopPoll();
    toast(data.say || 'Download cancelled', 'info');
    if (body.isConnected) paint();
  };

  const stopPoll = () => {
    if (pollTimer) { clearInterval(pollTimer); pollTimer = null; }
  };

  const refresh = async () => {
    const r = await tool('local_models_status', {}, 25000);
    if (r.ok === false || r.error) {
      toast(r.error || r.result?.error || 'Could not load Local Model Manager', 'error');
      return;
    }
    st = r.result || r;
    if (!mlxOnlyInitialized && typeof st?.default_mlx_only === 'boolean') {
      mlxOnly = st.default_mlx_only;
      mlxOnlyInitialized = true;
    }
    const dl = st?.download_job;
    if (dl?.needs_hf_token && dl?.done && !dl?.ok) {
      needsTokenBanner = true;
      showTokenEditor = true;
      if (dl.repo_id) lastFailedRepo = dl.repo_id;
    } else if (dl?.running || dl?.ok) {
      needsTokenBanner = false;
    }
    if (dl?.running) {
      if (!pollTimer) pollTimer = setInterval(refresh, 2500);
    } else {
      stopPoll();
    }
    if (body.isConnected) paint();
  };

  const runSearch = async () => {
    searchBusy = true;
    searchErr = '';
    searchErrWasAuth = false;
    paint();
    const r = await tool('local_models_search', {
      query: searchQuery,
      sort: searchSort,
      mlx_only: mlxOnly,
      limit: 20,
    }, 30000);
    searchBusy = false;
    if (r.ok === false || r.error) {
      searchErr = r.error || r.result?.error || 'Hugging Face search failed';
    } else {
      const data = r.result || r;
      if (data.needs_hf_token) {
        needsTokenBanner = true;
        showTokenEditor = true;
        searchErrWasAuth = true;
      } else {
        needsTokenBanner = false;
      }
      if (data.error) searchErr = data.error;
      searchResults = Array.isArray(data.results) ? data.results : [];
    }
    if (body.isConnected) paint();
  };

  const startDownload = async (repoId) => {
    const clean = parseDirectRepo(repoId) || (repoId || '').trim();
    if (!clean) { toast('Enter a Hugging Face repo (owner/name)', 'error'); return; }
    needsTokenBanner = false;
    tokenErr = '';
    dismissedDlKey = '';
    const payload = { repo_id: clean };
    if (tokenDraft.trim()) payload.hf_token = tokenDraft.trim();
    const r = await tool('local_models_download', payload, 25000);
    if (r.ok === false || r.error) {
      const msg = r.error || r.result?.error || 'Download could not start';
      toast(msg, 'error');
      return;
    }
    const data = r.result || r;
    if (data.status) st = data.status;
    lastFailedRepo = '';
    toast(st?.default_mlx_only === false ? `Downloading ${clean}…` : `Downloading ${clean} into oMLX…`, 'info');
    if (!pollTimer) pollTimer = setInterval(refresh, 2500);
    paint();
  };

  const saveToken = async (val) => {
    const trimmed = (val || '').trim();
    tokenBusy = true;
    tokenErr = '';
    paint();
    const r = await tool('local_models_set_token', { hf_token: trimmed }, 15000);
    tokenBusy = false;
    if (r.ok === false || r.error) {
      tokenErr = r.error || r.result?.error || 'Could not save HF token';
      toast(tokenErr, 'error');
      if (body.isConnected) paint();
      return;
    }
    const data = r.result || r;
    if (data.status) st = data.status;
    tokenDraft = '';
    tokenErr = '';
    const hadAuthSearchErr = searchErrWasAuth;
    if (trimmed) {
      needsTokenBanner = false;
      showTokenEditor = false;
      searchErr = '';
      searchErrWasAuth = false;
    } else {
      showTokenEditor = false;
    }
    toast(data.say || 'Hugging Face token updated', 'ok');
    if (body.isConnected) paint();
    if (trimmed && hadAuthSearchErr) {
      runSearch();
    }
  };

  const paint = () => {
    if (!st) {
      body.replaceChildren(h('div.qb-loading', {}, 'Loading installed models, reliability stats & Hugging Face catalog…'));
      return;
    }

    const installed = Array.isArray(st.installed) ? st.installed : [];
    const stats = Array.isArray(st.stats) ? st.stats : [];
    const curated = Array.isArray(st.curated) ? st.curated : [];
    const dlJob = st.download_job || {};
    const ramGb = st.ram_gb || 0;
    const platform = st.platform || 'macos';
    const isAppleSi = st.default_mlx_only !== false;
    const runtimeLabel = isAppleSi ? 'oMLX' : 'Local Server';
    const hostLabel = platform === 'windows' ? 'Windows' : platform === 'linux' ? 'Linux' : 'Mac';

    // Header segmented tabs
    const tabBar = h('div.lm-tabs', {},
      h('button.lm-tab' + (activeTab === 'installed' ? '.on' : ''), {
        type: 'button',
        onclick: () => { activeTab = 'installed'; paint(); },
      }, `Installed & Reliability (${installed.filter((m) => m.is_chat_capable).length})`),
      h('button.lm-tab' + (activeTab === 'discover' ? '.on' : ''), {
        type: 'button',
        onclick: () => { activeTab = 'discover'; paint(); },
      }, 'Discover & Search Hugging Face'),
      h('span.lm-ram-pill', {}, `${ramGb ? `${ramGb} GB RAM` : (isAppleSi ? 'Local MLX' : 'Local Models')} · ${runtimeLabel} ${st.omlx_running ? 'Online' : 'Stopped'}`));

    // Live download progress card (real GB/total, %, MB/s, ETA, file count, Cancel & Resume!)
    const dlKey = `${dlJob.repo_id || ''}:${dlJob.stage || ''}:${dlJob.error || ''}:${dlJob.ok ? 1 : 0}:${dlJob.cancelled ? 1 : 0}`;
    let dlCard = null;
    if (dlJob.running || (dlJob.done && (dlJob.error || dlJob.ok || dlJob.cancelled) && dismissedDlKey !== dlKey)) {
      const dlBytes = Number(dlJob.downloaded_bytes || 0);
      const totBytes = Number(dlJob.total_bytes || 0);
      const pct = Number(dlJob.progress_pct || 0);
      const speed = Number(dlJob.speed_mb_s || 0);
      const eta = fmtEta(dlJob.eta_secs);
      const filesDone = Number(dlJob.files_done || 0);
      const filesTotal = Number(dlJob.files_total || 0);
      const metricBits = [];
      if (totBytes > 0) metricBits.push(`${fmtBytes(dlBytes)} / ${fmtBytes(totBytes)} (${pct}%)`);
      else if (dlBytes > 0) metricBits.push(`${fmtBytes(dlBytes)} downloaded`);
      if (dlJob.running && speed > 0.05) metricBits.push(`${speed.toFixed(1)} MB/s`);
      if (dlJob.running && eta) metricBits.push(eta);
      if (filesTotal > 0) metricBits.push(`${filesDone}/${filesTotal} files`);
      const logBox = h('pre.qw-log', {}, (dlJob.logs || []).slice(-8).join('\n'));
      dlCard = h('div.lm-dl' + (dlJob.error ? '.err' : dlJob.ok ? '.ok' : ''), {},
        h('div.lm-dl-h', {},
          h('b', {},
            dlJob.running
              ? `${dlJob.resumed ? 'Resuming' : 'Downloading'} ${dlJob.repo_id}…`
              : dlJob.ok
                ? `Installed ${dlJob.local_id}`
                : dlJob.cancelled
                  ? `Paused / Cancelled: ${dlJob.repo_id}`
                  : `Download failed: ${dlJob.repo_id}`),
          h('div', { style: 'display:inline-flex;align-items:center;gap:6px;flex:none' },
            dlJob.running && dlJob.resumed ? h('span.qb-pill.on', {}, 'Auto-resumed') : null,
            h('span.qb-pill' + (dlJob.ok ? '.on' : dlJob.error ? '.warn' : '.info'), {}, dlJob.running && totBytes > 0 ? `${pct}%` : (dlJob.stage || 'working')),
            dlJob.running ? h('button.btn.sm.err', {
              type: 'button',
              title: 'Cancel download (partial files stay on disk so you can resume anytime)',
              onclick: () => cancelDownload(false),
            }, 'Cancel') : null,
            !dlJob.running && (dlJob.error || dlJob.cancelled) && dlJob.repo_id ? h('button.btn.sm.pri', {
              type: 'button',
              onclick: () => startDownload(dlJob.repo_id),
            }, dlJob.cancelled ? 'Resume' : 'Retry') : null,
            !dlJob.running ? h('button.ib.sm', {
              type: 'button',
              title: 'Dismiss',
              'aria-label': 'Dismiss download status',
              html: icon('x'),
              onclick: () => { dismissedDlKey = dlKey; paint(); },
            }) : null)),
        metricBits.length ? h('div.lm-dl-metrics', {}, metricBits.join(' · ')) : null,
        dlJob.running ? h('div.qw-jbar', {}, h('i', { style: `width:${Math.max(4, pct || 10)}%` })) : null,
        dlJob.error ? h('div.lm-err', {},
          h('span', {}, dlJob.error),
          dlJob.repo_id && /gated|accept the license/i.test(dlJob.error) ? h('a.btn.sm.pri', {
            href: `https://huggingface.co/${dlJob.repo_id}`,
            target: '_blank',
            rel: 'noopener',
          }, 'Accept License on HF ↗') : null,
          dlJob.needs_hf_token ? h('button.btn.sm', {
            type: 'button',
            onclick: () => { needsTokenBanner = true; showTokenEditor = true; paint(); },
          }, st.hf_token_configured ? 'Update HF Token' : 'Add HF Token') : null) : null,
        (dlJob.logs && dlJob.logs.length) ? logBox : null);
    }

    // Compact HF Token pill OR expandable Token editor (only expanded on demand or auth error!)
    const tokChip = st.hf_token_configured
      ? h('button.lm-tok-chip.ok', {
        type: 'button',
        title: `Hugging Face Read Token saved (${st.hf_token_masked}). Click to replace or clear.`,
        onclick: () => { showTokenEditor = !showTokenEditor; tokenErr = ''; paint(); },
      }, `HF Token ✓ ${st.hf_token_masked || ''}`)
      : h('button.lm-tok-chip', {
        type: 'button',
        title: 'Add a Hugging Face Read Token for gated models & higher API limits',
        onclick: () => { showTokenEditor = !showTokenEditor; tokenErr = ''; paint(); },
      }, 'HF Token');

    let tokPanel = null;
    if (showTokenEditor || needsTokenBanner) {
      const tokInput = h('input', {
        type: 'password',
        value: tokenDraft,
        disabled: tokenBusy,
        placeholder: st.hf_token_configured
          ? `Saved (${st.hf_token_masked}) — paste a new hf_… token to replace`
          : 'Paste Hugging Face Read Token (hf_…)',
        oninput: (e) => { tokenDraft = e.target.value; if (tokenErr) { tokenErr = ''; } },
        onkeydown: (e) => { if (e.key === 'Enter' && tokInput.value.trim()) { e.preventDefault(); saveToken(tokInput.value); } },
      });
      tokPanel = h('div.lm-tok' + (needsTokenBanner ? '.warn' : ''), {},
        h('div.lm-tok-h', {},
          h('b', {}, needsTokenBanner
            ? (st.hf_token_configured ? 'Hugging Face Token Rejected or Gated Access Needed' : 'Hugging Face Read Token Required')
            : (st.hf_token_configured ? `Hugging Face Token (${st.hf_token_masked})` : 'Add Hugging Face Read Token')),
          h('div', { style: 'display:inline-flex;align-items:center;gap:8px' },
            h('a.lm-tok-link', {
              href: 'https://huggingface.co/settings/tokens',
              target: '_blank',
              rel: 'noopener noreferrer',
            }, 'Create Read Token ↗'),
            h('button.ib.sm', {
              type: 'button',
              title: 'Close token settings',
              'aria-label': 'Close token settings',
              html: icon('x'),
              onclick: () => { showTokenEditor = false; needsTokenBanner = false; tokenErr = ''; paint(); },
            }))),
        needsTokenBanner ? h('div.lm-tok-hint', {},
          st.hf_token_configured
            ? 'Your current token returned 401/403 for this request. If the repo is gated, accept its license on Hugging Face or paste an updated Read token below.'
            : 'This repo or API request requires a free Hugging Face Read token (stored privately with 0600 permissions).') : null,
        h('div.lm-tok-row', {},
          tokInput,
          h('button.btn.sm.pri', {
            type: 'button',
            disabled: tokenBusy,
            onclick: () => {
              if (!tokInput.value.trim()) { tokenErr = 'Paste a Hugging Face Read token (hf_…) first.'; paint(); return; }
              saveToken(tokInput.value);
            },
          }, tokenBusy ? 'Verifying…' : 'Save Token'),
          st.hf_token_configured ? h('button.btn.sm', {
            type: 'button',
            disabled: tokenBusy,
            onclick: () => saveToken(''),
          }, 'Clear') : null),
        tokenErr ? h('div.lm-err', {},
          h('span', {}, tokenErr),
          h('button.ib.sm', {
            type: 'button',
            title: 'Dismiss',
            html: icon('x'),
            onclick: () => { tokenErr = ''; paint(); },
          })) : null);
    }

    const contentKids = [tabBar];
    if (dlCard) contentKids.push(dlCard);

    if (activeTab === 'installed') {
      // 1. Installed Models List
      const instCards = installed.map((m) => {
        const isArmed = armedDelete === m.id;
        return h('div.lm-card' + (m.active ? '.active' : ''), {},
          h('div.lm-cmain', {},
            h('div.lm-ctitle', {},
              h('b', {}, m.id),
              m.active ? h('span.qw-obadge.on', {}, 'Active') : null,
              m.downloading ? h('span.qb-pill.info', {}, `Downloading ${dlJob.progress_pct ? `${dlJob.progress_pct}%` : '…'}`) : null,
              h('span.qb-pill', {}, m.quant || (isAppleSi ? 'MLX' : 'Local')),
              !m.is_chat_capable ? h('span.qb-pill', {}, m.model_type) : null),
            h('div.lm-cmeta', {},
              m.size_gb ? `${m.size_gb.toFixed(1)} GB` : 'Server model',
              m.max_model_len ? ` · ${fmtK(m.max_model_len)} max ctx` : '',
              m.downloading ? ' · Download in progress' : (m.loaded_in_server ? ` · Loaded in ${runtimeLabel}` : ' · On disk'),
              m.is_symlink ? ' · Symlink' : '')),
          h('div.lm-cacts', {},
            !m.active && m.is_chat_capable && !m.downloading ? h('button.btn.sm.pri', {
              type: 'button',
              onclick: async (ev) => {
                const btn = ev.currentTarget;
                btn.disabled = true;
                btn.textContent = 'Switching…';
                const fTab = focusedQwenTab();
                const r = await tool('local_models_select', fTab ? { model_id: m.id, tab: fTab.id } : { model_id: m.id }, 45000);
                if (r.ok === false || r.error) {
                  btn.disabled = false;
                  btn.textContent = 'Use Model';
                  toast(r.error || r.result?.error || 'Switch failed', 'error');
                } else {
                  st = r.result?.status || st;
                  toast(r.result?.say || `Active model: ${m.id}`, 'ok');
                  fetchQwen4Status(null);
                  paint();
                }
              },
            }, 'Use Model') : null,
            !m.active && !m.downloading ? h('button.btn.sm' + (isArmed ? '.err' : ''), {
              type: 'button',
              onclick: async () => {
                if (!isArmed) {
                  armedDelete = m.id;
                  clearTimeout(armedDeleteTimer);
                  armedDeleteTimer = setTimeout(() => { armedDelete = null; if (body.isConnected) paint(); }, 5000);
                  paint();
                  return;
                }
                armedDelete = null;
                clearTimeout(armedDeleteTimer);
                const r = await tool('local_models_delete', { model_id: m.id, delete_files: !m.is_symlink }, 25000);
                if (r.ok === false || r.error) toast(r.error || r.result?.error || 'Delete failed', 'error');
                else {
                  st = r.result?.status || st;
                  toast(r.result?.say || `Removed ${m.id}`, 'ok');
                  fetchQwen4Status(null);
                  paint();
                }
              },
            }, isArmed ? (m.is_symlink ? 'Confirm Unlink?' : 'Confirm Delete?') : 'Delete') : null));
      });

      contentKids.push(
        h('div.lm-sec-h', {},
          h('b', {}, 'Installed Local Models'),
          h('span', {}, isAppleSi ? `${installed.length} discovered in oMLX` : `${installed.length} discovered locally`)),
        instCards.length
          ? h('div.lm-list', {}, instCards)
          : h('div.qb-loading', {}, 'No local models detected yet — open Discover & Search Hugging Face to download one.'));

      // 2. Per-Model Usage History & Reliability Scorecard
      contentKids.push(
        h('div.lm-sec-h', {},
          h('b', {}, 'Model Usage History & Success/Failure Scorecard'),
          h('span', {}, isAppleSi ? 'Aggregated from oMLX logs' : 'Aggregated from local server logs')));

      if (stats.length) {
        const rows = stats.map((s) => {
          const rate = Number(s.success_rate_pct || 0);
          const rateCls = rate >= 98 ? 'ok' : rate >= 90 ? 'warn' : 'bad';
          return h('tr', {},
            h('td', {},
              h('div.lm-st-name', {},
                h('b', {}, s.model_id),
                s.active ? h('span.qw-obadge.on', {}, 'Active') : null),
              h('small.lm-st-sub', {}, s.last_used ? `Last used ${s.last_used}` : 'Historical')),
            h('td.r', {}, h('span.lm-rate.' + rateCls, {}, `${rate.toFixed(1)}%`)),
            h('td.r.mono', {}, `${fmtNum(s.success_turns)} / ${s.failed_turns}${s.oom_aborts ? ` (${s.oom_aborts} OOM)` : ''}`),
            h('td.r.mono', {}, `${Number(s.avg_tok_per_sec || 0).toFixed(1)} (${Number(s.peak_tok_per_sec || 0).toFixed(1)})`),
            h('td.r.mono', {}, fmtNum(s.total_output_tokens)),
            h('td.r.mono', {}, s.max_context_tokens ? fmtK(s.max_context_tokens) : '—'));
        });
        contentKids.push(h('div.lm-tbl-wrap', {},
          h('table.lm-tbl', {},
            h('thead', {}, h('tr', {},
              h('th', {}, 'Model'),
              h('th.r', {}, 'Success'),
              h('th.r', {}, 'OK / Fail'),
              h('th.r', {}, 'Avg (Peak) tok/s'),
              h('th.r', {}, 'Output Tok'),
              h('th.r', {}, 'Max Ctx'))),
            h('tbody', {}, rows))));
      } else {
        contentKids.push(h('div.qb-loading', {}, isAppleSi ? 'No completed local oMLX turns logged yet.' : 'No completed local model turns logged yet.'));
      }
    } else {
      // Discover & Live Hugging Face Search tab (unified search + direct owner/repo paste!)
      const directRepo = parseDirectRepo(searchQuery);
      const qIn = h('input', {
        type: 'text',
        value: searchQuery,
        placeholder: isAppleSi
          ? 'Search Hugging Face or paste owner/repo (e.g. Qwen4, dsif2012/Qwen4-35B-A3B-Uncensored-oQ4e-mtp)…'
          : 'Search Hugging Face or paste owner/repo (e.g. Qwen4, unsloth/Qwen4-35B-A3B-GGUF)…',
        oninput: (e) => {
          const prevDirect = !!parseDirectRepo(searchQuery);
          searchQuery = e.target.value;
          const nowDirect = !!parseDirectRepo(searchQuery);
          if (prevDirect !== nowDirect) {
            const pos = e.target.selectionStart;
            paint();
            const inp = body.querySelector('.lm-srow input');
            if (inp) { inp.focus(); if (pos != null) inp.setSelectionRange(pos, pos); }
          }
        },
        onkeydown: (e) => {
          if (e.key === 'Enter') {
            e.preventDefault();
            runSearch();
          }
        },
      });

      const sortSeg = h('div.qw-seg', {}, [
        ['trendingScore', 'Trending'],
        ['downloads', 'Downloads'],
        ['likes', 'Likes'],
      ].map(([val, lbl]) => h('button.qw-sb' + (searchSort === val ? '.on' : ''), {
        type: 'button',
        disabled: searchBusy,
        onclick: () => { searchSort = val; runSearch(); },
      }, lbl)));

      const mlxBtn = h('button.btn.sm' + (mlxOnly ? '.pri' : ''), {
        type: 'button',
        disabled: searchBusy,
        title: 'Filter Hugging Face search to Apple Silicon MLX-compatible repositories',
        onclick: () => { mlxOnly = !mlxOnly; mlxOnlyInitialized = true; runSearch(); },
      }, mlxOnly ? 'MLX Only ✓' : 'All Formats');

      contentKids.push(
        h('div.lm-search', {},
          h('div.lm-srow', {},
            qIn,
            directRepo ? h('button.btn.sm.pri', {
              type: 'button',
              disabled: !!dlJob.running,
              title: `Download ${directRepo} directly`,
              onclick: () => startDownload(directRepo),
            }, 'Download Repo') : null,
            h('button.btn.sm' + (directRepo ? '' : '.pri'), { type: 'button', disabled: searchBusy, onclick: runSearch }, searchBusy ? 'Searching…' : 'Search HF')),
          h('div.lm-sbar', {},
            h('span.lm-slbl', {}, 'Rank by:'),
            sortSeg,
            mlxBtn,
            searchResults !== null ? h('button.btn.sm', {
              type: 'button',
              onclick: () => { searchResults = null; searchQuery = ''; searchErr = ''; searchErrWasAuth = false; paint(); },
            }, 'Show Curated') : null,
            h('span', { style: 'flex:1' }),
            tokChip)));

      if (tokPanel) contentKids.push(tokPanel);

      if (lastFailedRepo && !dlJob.running && !dlJob.error && st.hf_token_configured) {
        contentKids.push(h('div.lm-retry-bar', {},
          h('span', {}, `Token updated — ready to retry ${lastFailedRepo}`),
          h('button.btn.sm.pri', { type: 'button', onclick: () => startDownload(lastFailedRepo) }, 'Retry Download'),
          h('button.ib.sm', { type: 'button', title: 'Dismiss', html: icon('x'), onclick: () => { lastFailedRepo = ''; paint(); } })));
      }

      if (searchErr) {
        contentKids.push(h('div.lm-err', {},
          h('span', {}, searchErr),
          h('div', { style: 'display:inline-flex;align-items:center;gap:6px;flex:none' },
            h('button.btn.sm', { type: 'button', onclick: runSearch }, 'Retry'),
            h('button.ib.sm', {
              type: 'button',
              title: 'Dismiss',
              html: icon('x'),
              onclick: () => { searchErr = ''; searchErrWasAuth = false; paint(); },
            }))));
      }

      const items = searchResults !== null ? searchResults : curated;
      const listHeading = searchResults !== null
        ? `Hugging Face Results (${items.length} ranked by ${searchSort === 'trendingScore' ? 'Trending' : searchSort})`
        : (isAppleSi ? 'Popular & Trending MLX Models (Curated)' : 'Popular Local Models — GGUF & vLLM (Curated)');
      contentKids.push(h('div.lm-sec-h', {}, h('b', {}, listHeading), h('span', {}, `${ramGb ? `Matched for ${ramGb} GB ${hostLabel}` : ''}`)));

      const cards = items.map((m) => {
        const fit = ramFitMeta(m.ram_fit, ramGb, platform, isAppleSi);
        return h('div.lm-card' + (m.installed ? '.active' : ''), {},
          h('div.lm-cmain', {},
            h('div.lm-ctitle', {},
              h('b', {}, m.name || m.local_id),
              m.tag ? h('span.qw-obadge.on', {}, m.tag) : null,
              h('span.lm-fit.' + fit.cls, {}, fit.text)),
            h('div.lm-crepo', {}, m.repo_id),
            h('div.lm-cmeta', {},
              m.summary || '',
              m.est_gb ? ` · ~${m.est_gb} GB` : '',
              m.downloads != null ? ` · ↓ ${fmtNum(m.downloads)}` : '',
              m.likes != null ? ` · ♥ ${fmtNum(m.likes)}` : '')),
          h('div.lm-cacts', {},
            h('a.btn.sm', {
              href: m.hf_url,
              target: '_blank',
              rel: 'noopener noreferrer',
              title: `Open ${m.repo_id} on Hugging Face`,
            }, '↗ HF'),
            m.installed
              ? h('span.qb-pill.on', {}, 'Installed ✓')
              : h('button.btn.sm.pri', {
                type: 'button',
                disabled: !!dlJob.running,
                onclick: () => startDownload(m.repo_id),
              }, dlJob.running && dlJob.repo_id === m.repo_id ? 'Downloading…' : 'Download')));
      });

      contentKids.push(
        cards.length
          ? h('div.lm-list', {}, cards)
          : h('div.qb-loading', {}, searchBusy ? 'Searching Hugging Face Hub…' : 'No matching models found. Try turning off MLX Only or broadening your query.'));
    }

    body.replaceChildren(...contentKids);
  };

  openSheet({
    kind: 'local-models',
    tall: true,
    wide: true,
    onClose: () => {
      stopPoll();
      clearTimeout(armedDeleteTimer);
    },
  },
  h('div.sh-title', {},
    h('span', { style: 'display:inline-flex;align-items:center;gap:8px' },
      h('span', { style: `width:22px;height:22px;display:inline-grid;place-items:center;color:${HCOLOR.qwen}`, html: hlogo('qwen') }),
      'Local Model Manager'),
    h('button.ib', { 'aria-label': 'Close', title: 'Close', onclick: closeSheet, html: icon('x') })),
  body);

  paint();
  refresh();
}

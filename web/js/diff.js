import { h, icon, toast } from './util.js';
import { tool } from './conn.js';
import { tabById } from './state.js';
import { openSheet, closeSheet } from './sheet.js';

function renderUnifiedDiff(text) {
  if (!text || !text.trim()) {
    return h('div.diff-empty', {}, 'Working tree is clean — no unstaged or staged diff.');
  }
  const lines = text.split('\n');
  const out = [];
  for (const line of lines) {
    let cls = 'dl';
    if (line.startsWith('diff --git ')) cls = 'dl file';
    else if (line.startsWith('@@')) cls = 'dl hunk';
    else if (line.startsWith('+++') || line.startsWith('---')) cls = 'dl meta';
    else if (line.startsWith('+')) cls = 'dl add';
    else if (line.startsWith('-')) cls = 'dl del';
    out.push(h('div.' + cls.replace(/ /g, '.'), {}, line || ' '));
  }
  return h('div.diff-code', {}, out);
}

export async function diffDrawer(tabId) {
  const t = tabById(tabId);
  if (!t) { toast('Pick a tab first', 'warn'); return; }

  const body = h('div.diff-body', {}, h('div.skel-stack', {}, h('div.skel-card', {}, h('span.skel-line.w60'), h('span.skel-line.w90'))));
  const fileSel = h('select.inl.diff-sel', { 'aria-label': 'Filter diff by file', hidden: true });
  const stats = h('span.diff-stats', {});
  const noteIn = h('input.diff-note-in', { type: 'text', placeholder: 'Send a review note straight to ' + t.name + '…' });
  const sendNote = async () => {
    const txt = noteIn.value.trim();
    if (!txt) return;
    noteIn.disabled = true;
    const prefix = fileSel.value ? `[Review on ${fileSel.value}] ` : '[Diff review] ';
    const r = await tool('send_prompt', { tab: t.id, text: prefix + txt }, 20000);
    noteIn.disabled = false;
    if (r?.ok === false) { toast(r.error || 'Could not send note', 'error'); return; }
    noteIn.value = '';
    toast('Sent review note to ' + t.name, 'ok');
    closeSheet();
  };
  noteIn.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); sendNote(); } });

  const load = async (file = '') => {
    body.replaceChildren(h('div.skel-stack', {}, h('div.skel-card', {}, h('span.skel-line.w60'), h('span.skel-line.w90'))));
    const args = { tab: t.id };
    if (file) args.file = file;
    const [stR, dfR] = await Promise.all([
      tool('git_status', { tab: t.id }, 15000),
      tool('git_diff', args, 15000),
    ]);
    const st = stR?.result || stR || {};
    const df = dfR?.result || dfR || {};
    const files = st.changes?.files || st.files || [];
    const added = st.changes?.added ?? st.added ?? null;
    const removed = st.changes?.removed ?? st.removed ?? null;
    const bits = [];
    if (st.branch) bits.push(st.branch);
    if (files.length) bits.push(files.length + ' file' + (files.length === 1 ? '' : 's'));
    if (added != null || removed != null) bits.push(`+${added || 0} -${removed || 0}`);
    stats.textContent = bits.join(' · ') || 'Git diff';

    if (!file && files.length) {
      fileSel.hidden = false;
      fileSel.replaceChildren(
        h('option', { value: '' }, `All changed files (${files.length})`),
        ...files.map((f) => {
          const p = typeof f === 'string' ? f : f.path;
          const d = typeof f === 'object' && (f.added != null || f.removed != null) ? ` (+${f.added || 0} -${f.removed || 0})` : '';
          return h('option', { value: p }, p + d);
        }),
      );
      fileSel.value = '';
    }
    const diffStr = typeof df === 'string' ? df : (df.diff || df.text || df.patch || '');
    body.replaceChildren(renderUnifiedDiff(diffStr));
  };
  fileSel.onchange = () => load(fileSel.value);

  openSheet({ kind: 'diff', wide: true, tall: true },
    h('div.sh-title', {},
      h('span', {}, 'Diff · ' + t.name),
      stats,
      h('button.ib', { type: 'button', title: 'Refresh diff', 'aria-label': 'Refresh diff', onclick: () => load(fileSel.value), html: icon('refresh') }),
      h('button.ib', { type: 'button', 'aria-label': 'Close', onclick: closeSheet, html: icon('x') })),
    h('div.diff-bar', {}, fileSel),
    body,
    h('div.diff-foot', {}, noteIn, h('button.btn.sm.pri', { type: 'button', onclick: sendNote }, 'Send to agent')));

  load();
}

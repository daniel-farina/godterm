// Pure recursive binary split-tree model for iTerm2-style split panes.
// Zero DOM dependencies so it can be unit-tested directly with Node.

export const MAX_PANES = 8;
export const MIN_RATIO = 0.15;
export const MAX_RATIO = 0.85;

export function leaf(pane) {
  return { type: 'leaf', pane };
}

export function splitNode(dir, a, b, ratio = 0.5) {
  return {
    type: 'split',
    dir: dir === 'col' ? 'col' : 'row',
    ratio: clampRatio(ratio),
    a,
    b,
  };
}

export function clampRatio(r) {
  const n = Number(r);
  if (!Number.isFinite(n)) return 0.5;
  return Math.max(MIN_RATIO, Math.min(MAX_RATIO, Math.round(n * 1000) / 1000));
}

export function leafIds(node, out = []) {
  if (!node) return out;
  if (node.type === 'leaf') {
    out.push(node.pane);
    return out;
  }
  leafIds(node.a, out);
  leafIds(node.b, out);
  return out;
}

export function containsLeaf(node, pane) {
  if (!node) return false;
  if (node.type === 'leaf') return node.pane === pane;
  return containsLeaf(node.a, pane) || containsLeaf(node.b, pane);
}

/**
 * Split `targetPane` by placing `newPane` on `side` ('left' | 'right' | 'top' | 'bottom').
 * Returns a new tree (does not mutate input).
 */
export function splitLeaf(node, targetPane, newPane, side = 'right', ratio = 0.5) {
  if (!node) return leaf(newPane);
  if (node.type === 'leaf') {
    if (node.pane !== targetPane) return node;
    const dir = (side === 'top' || side === 'bottom') ? 'col' : 'row';
    const first = (side === 'left' || side === 'top') ? leaf(newPane) : leaf(targetPane);
    const second = (side === 'left' || side === 'top') ? leaf(targetPane) : leaf(newPane);
    return splitNode(dir, first, second, ratio);
  }
  const a = splitLeaf(node.a, targetPane, newPane, side, ratio);
  const b = splitLeaf(node.b, targetPane, newPane, side, ratio);
  if (a === node.a && b === node.b) return node;
  return { ...node, a, b };
}

/**
 * Remove `pane` from the tree, collapsing its parent split so its sibling inherits 100% of the space.
 * Returns null if removing the sole root leaf.
 */
export function removeLeaf(node, pane) {
  if (!node) return null;
  if (node.type === 'leaf') {
    return node.pane === pane ? null : node;
  }
  const a = removeLeaf(node.a, pane);
  const b = removeLeaf(node.b, pane);
  if (!a && !b) return null;
  if (!a) return b;
  if (!b) return a;
  if (a === node.a && b === node.b) return node;
  return { ...node, a, b };
}

/**
 * Move an existing leaf `fromPane` to split `targetPane` on `side` ('left' | 'right' | 'top' | 'bottom').
 * If `fromPane === targetPane` or either is missing, returns `node` unchanged.
 */
export function moveLeaf(node, fromPane, targetPane, side) {
  if (!node || fromPane === targetPane) return node;
  if (!containsLeaf(node, fromPane) || !containsLeaf(node, targetPane)) return node;
  const pruned = removeLeaf(node, fromPane);
  if (!pruned) return node;
  return splitLeaf(pruned, targetPane, fromPane, side, 0.5);
}

/**
 * Find the next unused pane index in 0..maxPanes-1, or -1 if full.
 */
export function nextFreePane(node, maxPanes = MAX_PANES) {
  const used = new Set(leafIds(node));
  for (let i = 0; i < maxPanes; i++) {
    if (!used.has(i)) return i;
  }
  return -1;
}

/**
 * Build classic preset layouts (1, 2 side-by-side / stacked, 3, 4 2x2 grid, 6 3x2 grid).
 */
export function treeForCount(n, dir = 'row', order = null) {
  if (n <= 1) return treeForPreset('1', order);
  if (n === 2) return treeForPreset(dir === 'col' ? '2-row' : '2-col', order);
  if (n === 3) return treeForPreset('3-side', order);
  if (n === 6) return treeForPreset('6-grid', order);
  return treeForPreset('4-grid', order);
}

export function treeForPreset(preset, order = null) {
  const pick = (i) => (order && order[i] != null ? order[i] : i);
  switch (preset) {
    case '1':
      return leaf(pick(0));
    case '2-col':
      return splitNode('row', leaf(pick(0)), leaf(pick(1)), 0.5);
    case '2-row':
      return splitNode('col', leaf(pick(0)), leaf(pick(1)), 0.5);
    case '3-side':
      return splitNode('row', leaf(pick(0)), splitNode('col', leaf(pick(1)), leaf(pick(2)), 0.5), 0.5);
    case '3-col':
      return splitNode('row', leaf(pick(0)), splitNode('row', leaf(pick(1)), leaf(pick(2)), 0.5), 0.333);
    case '4-grid':
      return splitNode(
        'col',
        splitNode('row', leaf(pick(0)), leaf(pick(1)), 0.5),
        splitNode('row', leaf(pick(2)), leaf(pick(3)), 0.5),
        0.5,
      );
    case '6-grid':
      return splitNode(
        'row',
        splitNode('col', leaf(pick(0)), leaf(pick(3)), 0.5),
        splitNode(
          'row',
          splitNode('col', leaf(pick(1)), leaf(pick(4)), 0.5),
          splitNode('col', leaf(pick(2)), leaf(pick(5)), 0.5),
          0.5,
        ),
        0.333,
      );
    default:
      return leaf(pick(0));
  }
}

/**
 * Sanitize a persisted split tree so stale/invalid localStorage never breaks rendering.
 */
export function validateTree(raw, maxPanes = MAX_PANES) {
  const seen = new Set();
  function walk(n) {
    if (!n || typeof n !== 'object') return null;
    if (n.type === 'leaf') {
      const p = Number(n.pane);
      if (!Number.isInteger(p) || p < 0 || p >= maxPanes || seen.has(p)) return null;
      seen.add(p);
      return leaf(p);
    }
    if (n.type === 'split') {
      const a = walk(n.a);
      const b = walk(n.b);
      if (!a && !b) return null;
      if (!a) return b;
      if (!b) return a;
      return splitNode(n.dir === 'col' ? 'col' : 'row', a, b, n.ratio);
    }
    return null;
  }
  return walk(raw);
}

/**
 * Decide drop zone ('left' | 'right' | 'top' | 'bottom' | 'center') for a pointer at (clientX, clientY)
 * inside a pane's DOMRect.
 *
 * Ergonomics:
 * - Outer zones (~88% of the pane area) automatically offer a 50% half-view split along the closest edge,
 *   so dragging any tab into a single open window naturally offers a half split right away.
 * - Dead-center box (inner 28% x 28%) offers 'center' (replace tab or swap panes).
 * - When `allowH` / `allowV` is false (pane too narrow/short to split further in that axis),
 *   that axis falls back to the allowed axis or 'center'.
 */
export function detectDropZone(clientX, clientY, rect, opts = {}) {
  const { allowH = true, allowV = true, canSplit = true } = opts;
  if (!rect || rect.width <= 0 || rect.height <= 0) return 'center';
  if (!canSplit || (!allowH && !allowV)) return 'center';

  const nx = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
  const ny = Math.max(0, Math.min(1, (clientY - rect.top) / rect.height));

  // Inner center target: Replace / Swap
  const cx = 0.14; // 0.36 .. 0.64 -> 28% wide
  const cy = 0.14; // 0.36 .. 0.64 -> 28% tall
  if (Math.abs(nx - 0.5) <= cx && Math.abs(ny - 0.5) <= cy) {
    return 'center';
  }

  // Pick nearest edge among allowed axes
  const candidates = [];
  if (allowH) {
    candidates.push(['left', nx], ['right', 1 - nx]);
  }
  if (allowV) {
    candidates.push(['top', ny], ['bottom', 1 - ny]);
  }
  candidates.sort((a, b) => a[1] - b[1]);
  return candidates[0]?.[0] || 'center';
}

export function dropZoneLabel(zone, isPaneDrag = false) {
  switch (zone) {
    case 'left': return 'Split Left';
    case 'right': return 'Split Right';
    case 'top': return 'Split Up';
    case 'bottom': return 'Split Down';
    default: return isPaneDrag ? 'Swap panes' : 'Replace pane';
  }
}

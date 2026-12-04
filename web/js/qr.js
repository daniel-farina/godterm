// Zero-dependency ISO/IEC 18004 QR Code SVG generator (Byte mode, ECC Level L, Versions 1..10).
// Runs 100% locally in the browser — pairing URLs never leave your machine.

const VER_TABLE = [
  null,
  { size: 21, ecc: 7, groups: [[1, 19]], align: [] },
  { size: 25, ecc: 10, groups: [[1, 34]], align: [6, 18] },
  { size: 29, ecc: 15, groups: [[1, 55]], align: [6, 22] },
  { size: 33, ecc: 20, groups: [[1, 80]], align: [6, 26] },
  { size: 37, ecc: 26, groups: [[1, 108]], align: [6, 30] },
  { size: 41, ecc: 18, groups: [[2, 68]], align: [6, 34] },
  { size: 45, ecc: 20, groups: [[2, 78]], align: [6, 22, 38] },
  { size: 49, ecc: 24, groups: [[2, 97]], align: [6, 24, 42] },
  { size: 53, ecc: 30, groups: [[2, 116]], align: [6, 26, 46] },
  { size: 57, ecc: 18, groups: [[2, 68], [2, 69]], align: [6, 28, 50] },
];

const VER_INFO = { 7: 0x07c94, 8: 0x085bc, 9: 0x09a99, 10: 0x0a4d3 };

// GF(256) with primitive polynomial 0x11D
const EXP = new Uint8Array(512);
const LOG = new Uint8Array(256);
{
  let x = 1;
  for (let i = 0; i < 255; i++) {
    EXP[i] = x;
    LOG[x] = i;
    x <<= 1;
    if (x & 0x100) x ^= 0x11d;
  }
  for (let i = 255; i < 512; i++) EXP[i] = EXP[i - 255];
}

function gfMul(a, b) { return a && b ? EXP[LOG[a] + LOG[b]] : 0; }

function rsGen(deg) {
  let poly = [1];
  for (let i = 0; i < deg; i++) {
    const next = new Array(poly.length + 1).fill(0);
    const factor = EXP[i];
    for (let j = 0; j < poly.length; j++) {
      next[j] ^= poly[j];
      next[j + 1] ^= gfMul(poly[j], factor);
    }
    poly = next;
  }
  return poly;
}

function rsRemainder(data, eccLen) {
  const gen = rsGen(eccLen);
  const rem = new Uint8Array(eccLen);
  for (const b of data) {
    const factor = b ^ rem[0];
    rem.copyWithin(0, 1);
    rem[eccLen - 1] = 0;
    for (let i = 0; i < eccLen; i++) rem[i] ^= gfMul(gen[i + 1], factor);
  }
  return rem;
}

function formatBits(mask) {
  // ECC Level L = 01
  const data = (0b01 << 3) | mask;
  let rem = data << 10;
  for (let i = 14; i >= 10; i--) {
    if ((rem >> i) & 1) rem ^= 0x537 << (i - 10);
  }
  return ((data << 10) | rem) ^ 0x5412;
}

function buildCodewords(bytes) {
  let ver = 0;
  for (let v = 1; v < VER_TABLE.length; v++) {
    const cap = VER_TABLE[v].groups.reduce((s, [c, n]) => s + c * n, 0);
    const hdrBits = 4 + (v >= 10 ? 16 : 8);
    if (bytes.length * 8 + hdrBits <= cap * 8) { ver = v; break; }
  }
  if (!ver) throw new Error('Text too long for QR code');
  const spec = VER_TABLE[ver];
  const totalData = spec.groups.reduce((s, [c, n]) => s + c * n, 0);

  const bits = [];
  const pushBits = (val, n) => { for (let i = n - 1; i >= 0; i--) bits.push((val >> i) & 1); };
  pushBits(0b0100, 4); // Byte mode
  pushBits(bytes.length, ver >= 10 ? 16 : 8);
  for (const b of bytes) pushBits(b, 8);
  const maxBits = totalData * 8;
  for (let i = 0; i < 4 && bits.length < maxBits; i++) bits.push(0);
  while (bits.length % 8) bits.push(0);
  const data = [];
  for (let i = 0; i < bits.length; i += 8) {
    let b = 0;
    for (let j = 0; j < 8; j++) b = (b << 1) | bits[i + j];
    data.push(b);
  }
  let pad = 0;
  while (data.length < totalData) data.push(pad++ % 2 === 0 ? 0xec : 0x11);

  const blocks = [];
  const eccs = [];
  let off = 0;
  for (const [count, len] of spec.groups) {
    for (let i = 0; i < count; i++) {
      const blk = data.slice(off, off + len);
      off += len;
      blocks.push(blk);
      eccs.push(rsRemainder(blk, spec.ecc));
    }
  }
  const out = [];
  const maxLen = Math.max(...blocks.map((b) => b.length));
  for (let i = 0; i < maxLen; i++) for (const b of blocks) if (i < b.length) out.push(b[i]);
  for (let i = 0; i < spec.ecc; i++) for (const e of eccs) out.push(e[i]);
  return { ver, spec, codewords: out };
}

const MASKS = [
  (r, c) => (r + c) % 2 === 0,
  (r) => r % 2 === 0,
  (_, c) => c % 3 === 0,
  (r, c) => (r + c) % 3 === 0,
  (r, c) => (Math.floor(r / 2) + Math.floor(c / 3)) % 2 === 0,
  (r, c) => ((r * c) % 2) + ((r * c) % 3) === 0,
  (r, c) => (((r * c) % 2) + ((r * c) % 3)) % 2 === 0,
  (r, c) => (((r + c) % 2) + ((r * c) % 3)) % 2 === 0,
];

function penalty(grid, n) {
  let p = 0;
  for (let r = 0; r < n; r++) {
    let run = 1;
    for (let c = 1; c < n; c++) {
      if (grid[r][c] === grid[r][c - 1]) { run++; if (run === 5) p += 3; else if (run > 5) p++; }
      else run = 1;
    }
  }
  for (let c = 0; c < n; c++) {
    let run = 1;
    for (let r = 1; r < n; r++) {
      if (grid[r][c] === grid[r - 1][c]) { run++; if (run === 5) p += 3; else if (run > 5) p++; }
      else run = 1;
    }
  }
  for (let r = 0; r < n - 1; r++) {
    for (let c = 0; c < n - 1; c++) {
      const v = grid[r][c];
      if (v === grid[r][c + 1] && v === grid[r + 1][c] && v === grid[r + 1][c + 1]) p += 3;
    }
  }
  return p;
}

export function qrMatrix(text) {
  const bytes = new TextEncoder().encode(String(text));
  const { ver, spec, codewords } = buildCodewords(bytes);
  const n = spec.size;
  const mod = Array.from({ length: n }, () => new Uint8Array(n));
  const fn = Array.from({ length: n }, () => new Uint8Array(n));

  const setFn = (r, c, v) => { if (r >= 0 && r < n && c >= 0 && c < n) { mod[r][c] = v ? 1 : 0; fn[r][c] = 1; } };
  const finder = (r0, c0) => {
    for (let r = -1; r <= 7; r++) for (let c = -1; c <= 7; c++) {
      const dark = r >= 0 && r <= 6 && c >= 0 && c <= 6 && (r === 0 || r === 6 || c === 0 || c === 6 || (r >= 2 && r <= 4 && c >= 2 && c <= 4));
      setFn(r0 + r, c0 + c, dark);
    }
  };
  finder(0, 0);
  finder(0, n - 7);
  finder(n - 7, 0);

  for (let i = 8; i < n - 8; i++) {
    setFn(6, i, i % 2 === 0);
    setFn(i, 6, i % 2 === 0);
  }
  // Dark module
  setFn(n - 8, 8, 1);

  // Alignment patterns
  const pos = spec.align;
  for (let i = 0; i < pos.length; i++) {
    for (let j = 0; j < pos.length; j++) {
      if ((i === 0 && j === 0) || (i === 0 && j === pos.length - 1) || (i === pos.length - 1 && j === 0)) continue;
      const cr = pos[i], cc = pos[j];
      for (let r = -2; r <= 2; r++) for (let c = -2; c <= 2; c++) {
        setFn(cr + r, cc + c, Math.max(Math.abs(r), Math.abs(c)) !== 1);
      }
    }
  }

  // Reserve format info
  for (let i = 0; i < 9; i++) { setFn(8, i, 0); setFn(i, 8, 0); }
  for (let i = 0; i < 8; i++) { setFn(8, n - 1 - i, 0); setFn(n - 1 - i, 8, 0); }
  setFn(n - 8, 8, 1);

  // Version info (V7+)
  if (VER_INFO[ver]) {
    const vi = VER_INFO[ver];
    for (let i = 0; i < 18; i++) {
      const bit = (vi >> i) & 1;
      const a = Math.floor(i / 3), b = n - 11 + (i % 3);
      setFn(a, b, bit);
      setFn(b, a, bit);
    }
  }

  // Place data bits zigzag
  let bitIdx = 0;
  const totalBits = codewords.length * 8;
  for (let right = n - 1; right >= 1; right -= 2) {
    if (right === 6) right = 5;
    const up = ((right + 1) & 2) === 0;
    for (let k = 0; k < n; k++) {
      const r = up ? n - 1 - k : k;
      for (let dx = 0; dx < 2; dx++) {
        const c = right - dx;
        if (fn[r][c]) continue;
        let bit = 0;
        if (bitIdx < totalBits) bit = (codewords[bitIdx >> 3] >> (7 - (bitIdx & 7))) & 1;
        bitIdx++;
        mod[r][c] = bit;
      }
    }
  }

  // Pick best mask
  let bestMask = 0, bestScore = Infinity, bestGrid = null;
  for (let m = 0; m < 8; m++) {
    const g = mod.map((row, r) => row.map((v, c) => (fn[r][c] ? v : v ^ (MASKS[m](r, c) ? 1 : 0))));
    const fb = formatBits(m);
    for (let i = 0; i <= 5; i++) g[8][i] = (fb >> (14 - i)) & 1;
    g[8][7] = (fb >> 8) & 1;
    g[8][8] = (fb >> 7) & 1;
    g[7][8] = (fb >> 6) & 1;
    for (let i = 0; i <= 5; i++) g[5 - i][8] = (fb >> (5 - i)) & 1;
    for (let i = 0; i < 7; i++) g[n - 1 - i][8] = (fb >> (14 - i)) & 1;
    for (let i = 0; i < 8; i++) g[8][n - 8 + i] = (fb >> (7 - i)) & 1;
    const sc = penalty(g, n);
    if (sc < bestScore) { bestScore = sc; bestMask = m; bestGrid = g; }
  }
  return bestGrid;
}

export function qrSvg(text, quiet = 4) {
  const g = qrMatrix(text);
  const n = g.length;
  const full = n + quiet * 2;
  let d = '';
  for (let r = 0; r < n; r++) {
    for (let c = 0; c < n; c++) {
      if (g[r][c]) d += `M${c + quiet},${r + quiet}h1v1h-1z`;
    }
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${full} ${full}" shape-rendering="crispEdges" stroke="none" stroke-width="0" style="stroke:none;stroke-width:0;fill:none" role="img" aria-label="QR code to open GodTerm on your phone"><rect width="${full}" height="${full}" fill="#ffffff" stroke="none" rx="2"/><path d="${d}" fill="#111317" stroke="none"/></svg>`;
}

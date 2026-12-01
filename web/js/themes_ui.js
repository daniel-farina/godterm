import { h, emit, store, toast } from './util.js';
import { prefFont } from './term.js';

let styled = false;
function ensureStyle() {
  if (styled) return;
  styled = true;
  document.head.append(h('style', {}, `
.th-wrap{display:flex;flex-direction:column;gap:18px;min-width:0}
.th-bar{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:12px;padding:12px 14px;border-radius:14px;background:color-mix(in srgb,var(--panel2) 65%,var(--bg))}
.th-mode{display:flex;flex-direction:column;gap:4px}
.th-mode-lbl{font-size:11.5px;font-weight:600;text-transform:uppercase;letter-spacing:.05em;color:var(--dim)}
.th-seg{display:inline-flex;padding:3px;border-radius:10px;background:var(--bg);gap:2px}
.th-seg button{min-height:32px;padding:0 13px;border:0;border-radius:8px;background:none;color:var(--dim);font-size:13px;font-weight:500;transition:background .14s,color .14s}
.th-seg button:hover{color:var(--text)}
.th-seg button.on{background:var(--panel2);color:var(--text);font-weight:600;box-shadow:0 1px 3px rgba(0,0,0,.18)}
.th-font{display:flex;align-items:center;gap:10px}
.th-font-lbl{font-size:12.5px;color:var(--dim)}

.th-group{display:flex;flex-direction:column;gap:10px}
.th-gh{display:flex;align-items:baseline;justify-content:space-between;gap:8px;padding:0 2px}
.th-gh b{font-size:13.5px;font-weight:600;color:var(--text)}
.th-gh span{font-size:12px;color:var(--dim)}
.th-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,225px),1fr));gap:12px}

.th-card{position:relative;display:flex;flex-direction:column;gap:10px;padding:11px;border-radius:14px;border:1.5px solid var(--line);background:color-mix(in srgb,var(--bg) 65%,var(--panel));text-align:left;cursor:pointer;transition:transform .14s ease,border-color .14s ease,box-shadow .14s ease,background .14s ease}
.th-card:hover{transform:translateY(-1px);border-color:color-mix(in srgb,var(--accent) 55%,var(--line))}
.th-card.on{border-color:var(--accent);background:color-mix(in srgb,var(--accent) 7%,var(--panel));box-shadow:0 0 0 1px color-mix(in srgb,var(--accent) 35%,transparent)}

.th-mock{height:84px;border-radius:9px;overflow:hidden;display:grid;grid-template-columns:54px 1fr;border:1px solid rgba(128,128,128,.16);box-shadow:inset 0 1px 0 rgba(255,255,255,.04)}
.th-mside{display:flex;flex-direction:column;gap:5px;padding:7px 6px}
.th-mdots{display:flex;gap:3px;margin-bottom:2px}
.th-mdots i{width:5px;height:5px;border-radius:50%;opacity:.7}
.th-mtab{height:9px;border-radius:3px;opacity:.9}
.th-mtab.dim{width:72%;opacity:.35}
.th-mmain{display:flex;flex-direction:column;padding:7px 9px;gap:5px;font:10.5px/1.3 ui-monospace,"SF Mono",Menlo,monospace}
.th-mline{display:flex;align-items:center;gap:5px;white-space:nowrap;overflow:hidden}
.th-mdiff{padding:2px 5px;border-radius:3px;font-size:9.5px;width:fit-content}
.th-mcur{display:inline-block;width:5px;height:10px;border-radius:1px;vertical-align:-1px}

.th-meta{display:flex;align-items:center;justify-content:space-between;gap:8px}
.th-name{font-size:14px;font-weight:600;color:var(--text);display:flex;align-items:center;gap:6px}
.th-badge{font-size:10.5px;font-weight:600;padding:1px 7px;border-radius:999px;background:color-mix(in srgb,var(--accent) 18%,var(--panel2));color:var(--accent)}
.th-swatches{display:flex;align-items:center;gap:4px;flex:none}
.th-swatches i{width:11px;height:11px;border-radius:50%;box-shadow:inset 0 0 0 1px rgba(128,128,128,.28)}
.th-desc{font-size:12px;color:var(--dim);line-height:1.35}
`));
}

export function themesPanel() {
  ensureStyle();
  const gt = window.gtTheme;
  const themes = gt?.THEMES || [];
  const root = h('div.th-wrap');

  function render() {
    const mode = gt?.get() || 'dark';
    const curDark = gt?.getDark?.() || 'obsidian';
    const curLight = gt?.getLight?.() || 'parchment';
    const active = gt?.active?.() || themes[0];

    const seg = h('div.th-seg', { role: 'group', 'aria-label': 'Color mode' },
      [['dark', 'Dark'], ['light', 'Light'], ['system', 'Match system']].map(([m, label]) =>
        h('button', {
          type: 'button',
          class: mode === m ? 'on' : '',
          'aria-pressed': String(mode === m),
          onclick: () => {
            gt?.set(m);
            render();
          },
        }, label)));

    const fv = h('span.fv', {}, String(prefFont()));
    const paintFont = () => { fv.textContent = String(prefFont()); };
    const fontCtl = h('div.th-font', {},
      h('span.th-font-lbl', {}, 'Terminal text'),
      h('span.stepper', {},
        h('button.btn.sm', { type: 'button', onclick: () => { store.set('fontpref', Math.max(8, Math.round(prefFont()) - 1)); emit('layout'); paintFont(); } }, 'A-'),
        fv,
        h('button.btn.sm', { type: 'button', onclick: () => { store.set('fontpref', Math.min(30, Math.round(prefFont()) + 1)); emit('layout'); paintFont(); } }, 'A+'),
        h('button.btn.sm', { type: 'button', onclick: () => { store.set('fontpref', null); emit('layout'); paintFont(); } }, 'Reset')));

    const bar = h('div.th-bar', { 'data-q': 'theme dark light system mode appearance font text size zoom' },
      h('div.th-mode', {},
        h('span.th-mode-lbl', {}, `Appearance · Active: ${active?.name || 'Obsidian Sand'}`),
        seg),
      fontCtl);

    const card = (t) => {
      const v = t.vars;
      const isSelected = t.mode === 'light' ? curLight === t.id : curDark === t.id;
      const isLive = active?.id === t.id;

      const mock = h('div.th-mock', { style: `background:${v['--term']};color:${v['--text']}` },
        h('div.th-mside', { style: `background:${v['--panel']};border-right:1px solid ${v['--line']}` },
          h('div.th-mdots', {},
            h('i', { style: `background:${v['--err']}` }),
            h('i', { style: `background:${v['--warn']}` }),
            h('i', { style: `background:${v['--ok']}` })),
          h('div.th-mtab', { style: `background:${v['--panel2']};border-left:2px solid ${v['--accent']}` }),
          h('div.th-mtab.dim', { style: `background:${v['--dim']}` }),
          h('div.th-mtab.dim', { style: `background:${v['--dim']};width:55%` })),
        h('div.th-mmain', {},
          h('div.th-mline', {},
            h('span', { style: `color:${v['--accent']};font-weight:700` }, '❯'),
            h('span', { style: `color:${v['--text']}` }, 'godterm'),
            h('span', { style: `color:${v['--dim']}` }, '--web')),
          h('div.th-mdiff', { style: `background:color-mix(in srgb,${v['--ok']} 20%,${v['--term']});color:${v['--ok']}` }, '+ ready · 0 errors'),
          h('div.th-mline', { style: `margin-top:auto;color:${v['--dim']}` },
            h('span', {}, 'λ '),
            h('span.th-mcur', { style: `background:${v['--accent']}` }))));

      const swatches = h('div.th-swatches', {},
        [v['--bg'], v['--panel2'], v['--accent'], v['--ok'], v['--vox']].map((c) => h('i', { style: `background:${c}` })));

      return h('button.th-card' + (isLive ? '.on' : ''), {
        type: 'button',
        'data-q': `theme ${t.name} ${t.mode} ${t.desc}`.toLowerCase(),
        onpointerenter: (e) => { if (e.pointerType === 'mouse') gt?.preview?.(t.id); },
        onpointerleave: (e) => { if (e.pointerType === 'mouse') gt?.preview?.(null); },
        onclick: () => {
          gt?.pick?.(t.id);
          toast(`Theme: ${t.name}`);
          render();
        },
      },
      mock,
      h('div.th-meta', {},
        h('span.th-name', {}, t.name, isLive ? h('span.th-badge', {}, 'Active') : isSelected ? h('span.th-badge', {}, 'Saved') : null),
        swatches),
      h('div.th-desc', {}, t.desc));
    };

    const darkThemes = themes.filter((t) => t.mode === 'dark');
    const lightThemes = themes.filter((t) => t.mode === 'light');

    root.replaceChildren(
      bar,
      h('div.th-group', {},
        h('div.th-gh', {}, h('b', {}, 'Dark themes'), h('span', {}, 'Hover to live-preview · Click to apply')),
        h('div.th-grid', {}, darkThemes.map(card))),
      h('div.th-group', {},
        h('div.th-gh', {}, h('b', {}, 'Light themes'), h('span', {}, 'Low-glare daylight & paper palettes')),
        h('div.th-grid', {}, lightThemes.map(card))),
    );
  }

  render();
  return root;
}

(function () {
  var THEMES = [
    {
      id: 'obsidian',
      name: 'Obsidian Sand',
      mode: 'dark',
      desc: 'Warm graphite charcoal with muted golden-sand and sage.',
      vars: {
        '--bg': '#16181c', '--panel': '#1e2126', '--panel2': '#262a31', '--term': '#141619',
        '--frame': '#141619', '--code': '#141619', '--code-ink': '#dedbd4',
        '--text': '#dedbd4', '--dim': '#98958d', '--accent': '#c9a46a', '--accent-ink': '#16181c',
        '--ok': '#8fae7e', '--warn': '#d08a5a', '--busy': '#b9a25e', '--err': '#c98378', '--info': '#8fa3b0', '--vox': '#a493c4',
        '--line': 'rgba(255,255,255,.055)', '--line-soft': 'rgba(255,255,255,.035)',
        '--chip': 'rgba(255,255,255,.048)', '--chip-line': 'rgba(255,255,255,.06)', '--chip-text': '#dedbd4', '--chip-dim': '#a6a29a', '--chip-press': 'rgba(255,255,255,.08)'
      },
      xterm: {
        background: '#141619', foreground: '#dedbd4', cursor: '#c9a46a', cursorAccent: '#141619', selectionBackground: '#383d47',
        black: '#262a31', red: '#c98378', green: '#8fae7e', yellow: '#c9a46a', blue: '#7f99ad', magenta: '#a68ba8', cyan: '#7fa8a0', white: '#dedbd4',
        brightBlack: '#666a73', brightRed: '#d8968b', brightGreen: '#a4c193', brightYellow: '#d9b884', brightBlue: '#97afc1', brightMagenta: '#bba1bd', brightCyan: '#96bdb4', brightWhite: '#f0ede6'
      }
    },
    {
      id: 'midnight',
      name: 'Midnight Slate',
      mode: 'dark',
      desc: 'Deep navy-slate canvas with crisp periwinkle blue and seafoam.',
      vars: {
        '--bg': '#0f131a', '--panel': '#161b24', '--panel2': '#1e2532', '--term': '#0c1017',
        '--frame': '#0c1017', '--code': '#0c1017', '--code-ink': '#d8dee9',
        '--text': '#dde3ee', '--dim': '#8b96ab', '--accent': '#7aa2f7', '--accent-ink': '#0d1117',
        '--ok': '#73daca', '--warn': '#e0af68', '--busy': '#bb9af7', '--err': '#f7768e', '--info': '#7dcfff', '--vox': '#bb9af7',
        '--line': 'rgba(192,208,245,.065)', '--line-soft': 'rgba(192,208,245,.04)',
        '--chip': 'rgba(192,208,245,.055)', '--chip-line': 'rgba(192,208,245,.075)', '--chip-text': '#dde3ee', '--chip-dim': '#939fb5', '--chip-press': 'rgba(192,208,245,.10)'
      },
      xterm: {
        background: '#0c1017', foreground: '#dde3ee', cursor: '#7aa2f7', cursorAccent: '#0c1017', selectionBackground: '#28344a',
        black: '#1e2532', red: '#f7768e', green: '#73daca', yellow: '#e0af68', blue: '#7aa2f7', magenta: '#bb9af7', cyan: '#7dcfff', white: '#c0caf5',
        brightBlack: '#565f89', brightRed: '#ff899d', brightGreen: '#9ece6a', brightYellow: '#f0c584', brightBlue: '#8db0ff', brightMagenta: '#c7a9ff', brightCyan: '#97dbff', brightWhite: '#eef2ff'
      }
    },
    {
      id: 'oled',
      name: 'OLED Pitch',
      mode: 'dark',
      desc: 'True deep pitch-black contrast crafted for XDR & OLED screens.',
      vars: {
        '--bg': '#07080a', '--panel': '#0e1014', '--panel2': '#171a20', '--term': '#040506',
        '--frame': '#040506', '--code': '#040506', '--code-ink': '#e6e6e8',
        '--text': '#e6e6e8', '--dim': '#8a8d96', '--accent': '#e2b56b', '--accent-ink': '#07080a',
        '--ok': '#7ec699', '--warn': '#e59866', '--busy': '#d4b86a', '--err': '#e06c75', '--info': '#6cb6ff', '--vox': '#b392f0',
        '--line': 'rgba(255,255,255,.06)', '--line-soft': 'rgba(255,255,255,.038)',
        '--chip': 'rgba(255,255,255,.05)', '--chip-line': 'rgba(255,255,255,.07)', '--chip-text': '#e6e6e8', '--chip-dim': '#9699a3', '--chip-press': 'rgba(255,255,255,.09)'
      },
      xterm: {
        background: '#040506', foreground: '#e6e6e8', cursor: '#e2b56b', cursorAccent: '#040506', selectionBackground: '#262b36',
        black: '#171a20', red: '#e06c75', green: '#7ec699', yellow: '#e2b56b', blue: '#6cb6ff', magenta: '#b392f0', cyan: '#56d4dd', white: '#e6e6e8',
        brightBlack: '#5c6370', brightRed: '#ee828a', brightGreen: '#98d8b0', brightYellow: '#f0c884', brightBlue: '#8ac6ff', brightMagenta: '#c7acfa', brightCyan: '#7ce2ea', brightWhite: '#ffffff'
      }
    },
    {
      id: 'nordic',
      name: 'Nordic Pine',
      mode: 'dark',
      desc: 'Calm arctic slate paired with glacier frost and aurora sage.',
      vars: {
        '--bg': '#1b2028', '--panel': '#232933', '--panel2': '#2d3542', '--term': '#181c24',
        '--frame': '#181c24', '--code': '#181c24', '--code-ink': '#e5e9f0',
        '--text': '#e5e9f0', '--dim': '#949fb1', '--accent': '#88c0d0', '--accent-ink': '#181c24',
        '--ok': '#a3be8c', '--warn': '#d08770', '--busy': '#ebcb8b', '--err': '#bf616a', '--info': '#81a1c1', '--vox': '#b48ead',
        '--line': 'rgba(216,222,233,.06)', '--line-soft': 'rgba(216,222,233,.038)',
        '--chip': 'rgba(216,222,233,.052)', '--chip-line': 'rgba(216,222,233,.07)', '--chip-text': '#e5e9f0', '--chip-dim': '#9aa6b8', '--chip-press': 'rgba(216,222,233,.09)'
      },
      xterm: {
        background: '#181c24', foreground: '#e5e9f0', cursor: '#88c0d0', cursorAccent: '#181c24', selectionBackground: '#3b4252',
        black: '#2e3440', red: '#bf616a', green: '#a3be8c', yellow: '#ebcb8b', blue: '#81a1c1', magenta: '#b48ead', cyan: '#88c0d0', white: '#e5e9f0',
        brightBlack: '#616e88', brightRed: '#d07780', brightGreen: '#b5ce9f', brightYellow: '#f2d8a3', brightBlue: '#96b3d0', brightMagenta: '#c4a2be', brightCyan: '#9fd0de', brightWhite: '#eceff4'
      }
    },
    {
      id: 'mocha',
      name: 'Velvet Mocha',
      mode: 'dark',
      desc: 'Cozy espresso-plum surfaces with soft lavender and warm peach.',
      vars: {
        '--bg': '#161622', '--panel': '#1e1e2e', '--panel2': '#28283d', '--term': '#12121c',
        '--frame': '#12121c', '--code': '#12121c', '--code-ink': '#cdd6f4',
        '--text': '#cdd6f4', '--dim': '#9399b2', '--accent': '#cba6f7', '--accent-ink': '#161622',
        '--ok': '#a6e3a1', '--warn': '#fab387', '--busy': '#f9e2af', '--err': '#f38ba8', '--info': '#89b4fa', '--vox': '#f5c2e7',
        '--line': 'rgba(205,214,244,.06)', '--line-soft': 'rgba(205,214,244,.038)',
        '--chip': 'rgba(205,214,244,.052)', '--chip-line': 'rgba(205,214,244,.07)', '--chip-text': '#cdd6f4', '--chip-dim': '#9ca2bd', '--chip-press': 'rgba(205,214,244,.09)'
      },
      xterm: {
        background: '#12121c', foreground: '#cdd6f4', cursor: '#cba6f7', cursorAccent: '#12121c', selectionBackground: '#363850',
        black: '#28283d', red: '#f38ba8', green: '#a6e3a1', yellow: '#f9e2af', blue: '#89b4fa', magenta: '#cba6f7', cyan: '#94e2d5', white: '#cdd6f4',
        brightBlack: '#6c7086', brightRed: '#f7a1b8', brightGreen: '#b8ebb3', brightYellow: '#fceac4', brightBlue: '#a1c4fd', brightMagenta: '#dac0fa', brightCyan: '#acebe0', brightWhite: '#eef2ff'
      }
    },
    {
      id: 'rosepine',
      name: 'Rosé Pine',
      mode: 'dark',
      desc: 'Muted twilight plum with dusty rose-gold and deep pine teal.',
      vars: {
        '--bg': '#171522', '--panel': '#1f1d2e', '--panel2': '#29263c', '--term': '#14121d',
        '--frame': '#14121d', '--code': '#14121d', '--code-ink': '#e0def4',
        '--text': '#e0def4', '--dim': '#908caa', '--accent': '#ebbcba', '--accent-ink': '#171522',
        '--ok': '#9ccfd8', '--warn': '#f6c177', '--busy': '#f6c177', '--err': '#eb6f92', '--info': '#3e8fb0', '--vox': '#c4a7e7',
        '--line': 'rgba(224,222,244,.06)', '--line-soft': 'rgba(224,222,244,.038)',
        '--chip': 'rgba(224,222,244,.052)', '--chip-line': 'rgba(224,222,244,.07)', '--chip-text': '#e0def4', '--chip-dim': '#9894b3', '--chip-press': 'rgba(224,222,244,.09)'
      },
      xterm: {
        background: '#14121d', foreground: '#e0def4', cursor: '#ebbcba', cursorAccent: '#14121d', selectionBackground: '#393552',
        black: '#26233a', red: '#eb6f92', green: '#9ccfd8', yellow: '#f6c177', blue: '#3e8fb0', magenta: '#c4a7e7', cyan: '#ebbcba', white: '#e0def4',
        brightBlack: '#6e6a86', brightRed: '#f087a4', brightGreen: '#b2dce4', brightYellow: '#f9cf94', brightBlue: '#5ca7c7', brightMagenta: '#d4bdf0', brightCyan: '#f2cecc', brightWhite: '#f5f4fc'
      }
    },
    {
      id: 'parchment',
      name: 'Warm Parchment',
      mode: 'light',
      desc: 'Editorial cream paper with espresso ink and antique bronze.',
      vars: {
        '--bg': '#f4f1ea', '--panel': '#ece8df', '--panel2': '#e3ded3', '--term': '#f8f6f0',
        '--frame': '#f4f1ea', '--code': '#e3ded3', '--code-ink': '#2b2a27',
        '--text': '#2b2a27', '--dim': '#625e56', '--accent': '#745b2c', '--accent-ink': '#fbf9f4',
        '--ok': '#4a6940', '--warn': '#92532a', '--busy': '#726023', '--err': '#984b40', '--info': '#4f6878', '--vox': '#6d5a94',
        '--line': 'rgba(43,42,39,.075)', '--line-soft': 'rgba(43,42,39,.045)',
        '--chip': 'rgba(43,42,39,.05)', '--chip-line': 'rgba(43,42,39,.08)', '--chip-text': '#2b2a27', '--chip-dim': '#625e56', '--chip-press': 'rgba(0,0,0,.06)'
      },
      xterm: {
        background: '#f8f6f0', foreground: '#2b2a27', cursor: '#745b2c', cursorAccent: '#f8f6f0', selectionBackground: '#dcd5c5',
        black: '#2b2a27', red: '#984b40', green: '#4a6940', yellow: '#8a6824', blue: '#3e627d', magenta: '#6d5a94', cyan: '#3e6e68', white: '#e3ded3',
        brightBlack: '#78736a', brightRed: '#b0584c', brightGreen: '#5a7e4f', brightYellow: '#9e782b', brightBlue: '#4d7696', brightMagenta: '#816cac', brightCyan: '#4c847d', brightWhite: '#201f1c'
      }
    },
    {
      id: 'daylight',
      name: 'Daylight Studio',
      mode: 'light',
      desc: 'Crisp studio alabaster with deep slate ink and cobalt blue.',
      vars: {
        '--bg': '#f8fafc', '--panel': '#f1f5f9', '--panel2': '#e2e8f0', '--term': '#ffffff',
        '--frame': '#f8fafc', '--code': '#e2e8f0', '--code-ink': '#0f172a',
        '--text': '#0f172a', '--dim': '#526075', '--accent': '#2563eb', '--accent-ink': '#ffffff',
        '--ok': '#15803d', '--warn': '#b45309', '--busy': '#a16207', '--err': '#b91c1c', '--info': '#0369a1', '--vox': '#6d28d9',
        '--line': 'rgba(15,23,42,.075)', '--line-soft': 'rgba(15,23,42,.045)',
        '--chip': 'rgba(15,23,42,.048)', '--chip-line': 'rgba(15,23,42,.08)', '--chip-text': '#0f172a', '--chip-dim': '#526075', '--chip-press': 'rgba(15,23,42,.07)'
      },
      xterm: {
        background: '#ffffff', foreground: '#0f172a', cursor: '#2563eb', cursorAccent: '#ffffff', selectionBackground: '#dbeafe',
        black: '#0f172a', red: '#b91c1c', green: '#15803d', yellow: '#a16207', blue: '#2563eb', magenta: '#7c3aed', cyan: '#0e7490', white: '#e2e8f0',
        brightBlack: '#64748b', brightRed: '#dc2626', brightGreen: '#16a34a', brightYellow: '#ca8a04', brightBlue: '#3b82f6', brightMagenta: '#8b5cf6', brightCyan: '#0891b2', brightWhite: '#020617'
      }
    },
    {
      id: 'vellum',
      name: 'Solarized Vellum',
      mode: 'light',
      desc: 'Low-glare archival vellum inspired by classic Solarized Light.',
      vars: {
        '--bg': '#fdf6e3', '--panel': '#f4eed9', '--panel2': '#eae2c8', '--term': '#fefbf1',
        '--frame': '#fdf6e3', '--code': '#eae2c8', '--code-ink': '#3b4d54',
        '--text': '#3b4d54', '--dim': '#657b83', '--accent': '#268bd2', '--accent-ink': '#fdf6e3',
        '--ok': '#5a8a00', '--warn': '#cb4b16', '--busy': '#b58900', '--err': '#dc322f', '--info': '#2aa198', '--vox': '#6c71c4',
        '--line': 'rgba(59,77,84,.08)', '--line-soft': 'rgba(59,77,84,.048)',
        '--chip': 'rgba(59,77,84,.055)', '--chip-line': 'rgba(59,77,84,.085)', '--chip-text': '#3b4d54', '--chip-dim': '#657b83', '--chip-press': 'rgba(59,77,84,.08)'
      },
      xterm: {
        background: '#fefbf1', foreground: '#3b4d54', cursor: '#268bd2', cursorAccent: '#fefbf1', selectionBackground: '#e4dcc2',
        black: '#073642', red: '#dc322f', green: '#5a8a00', yellow: '#b58900', blue: '#268bd2', magenta: '#d33682', cyan: '#2aa198', white: '#eee8d5',
        brightBlack: '#657b83', brightRed: '#cb4b16', brightGreen: '#6ea100', brightYellow: '#c99800', brightBlue: '#3b9be0', brightMagenta: '#6c71c4', brightCyan: '#35b4aa', brightWhite: '#243338'
      }
    },
    {
      id: 'rosedawn',
      name: 'Rosé Dawn',
      mode: 'light',
      desc: 'Soft morning linen with plum-charcoal ink and terracotta rose.',
      vars: {
        '--bg': '#faf4ed', '--panel': '#f2e9e1', '--panel2': '#e8ddd3', '--term': '#fffaf3',
        '--frame': '#faf4ed', '--code': '#e8ddd3', '--code-ink': '#464261',
        '--text': '#464261', '--dim': '#797593', '--accent': '#b4637a', '--accent-ink': '#fffaf3',
        '--ok': '#286983', '--warn': '#ea9d34', '--busy': '#d7827e', '--err': '#b4637a', '--info': '#56949f', '--vox': '#907aa9',
        '--line': 'rgba(70,66,97,.075)', '--line-soft': 'rgba(70,66,97,.045)',
        '--chip': 'rgba(70,66,97,.052)', '--chip-line': 'rgba(70,66,97,.08)', '--chip-text': '#464261', '--chip-dim': '#797593', '--chip-press': 'rgba(70,66,97,.075)'
      },
      xterm: {
        background: '#fffaf3', foreground: '#464261', cursor: '#b4637a', cursorAccent: '#fffaf3', selectionBackground: '#eadfd6',
        black: '#464261', red: '#b4637a', green: '#286983', yellow: '#ea9d34', blue: '#56949f', magenta: '#907aa9', cyan: '#d7827e', white: '#f2e9e1',
        brightBlack: '#797593', brightRed: '#c4748b', brightGreen: '#367d99', brightYellow: '#f0ac4d', brightBlue: '#69a6b1', brightMagenta: '#a28dba', brightCyan: '#e29490', brightWhite: '#2f2c44'
      }
    }
  ];

  var BY_ID = {};
  for (var i = 0; i < THEMES.length; i++) BY_ID[THEMES[i].id] = THEMES[i];

  var sys = matchMedia('(prefers-color-scheme: light)');
  var currentActive = THEMES[0];

  function readStr(key, fallback) {
    try {
      var raw = localStorage.getItem(key);
      if (!raw) return fallback;
      var v = JSON.parse(raw);
      return typeof v === 'string' ? v : fallback;
    } catch (e) {
      return fallback;
    }
  }

  function pref() {
    var v = readStr('gt.theme', 'dark');
    return v === 'light' || v === 'system' ? v : 'dark';
  }

  function darkId() {
    var v = readStr('gt.theme.dark', 'obsidian');
    return BY_ID[v] && BY_ID[v].mode === 'dark' ? v : 'obsidian';
  }

  function lightId() {
    var v = readStr('gt.theme.light', 'parchment');
    return BY_ID[v] && BY_ID[v].mode === 'light' ? v : 'parchment';
  }

  function resolveTheme(modeOverride) {
    var p = modeOverride || pref();
    var m = p === 'system' ? (sys.matches ? 'light' : 'dark') : p;
    var id = m === 'light' ? lightId() : darkId();
    return BY_ID[id] || THEMES[0];
  }

  function applyThemeObj(th, prefMode) {
    if (!th) return;
    currentActive = th;
    var root = document.documentElement;
    root.setAttribute('data-theme', th.mode);
    root.setAttribute('data-preset', th.id);
    root.style.colorScheme = th.mode;
    var keys = Object.keys(th.vars);
    for (var i = 0; i < keys.length; i++) {
      root.style.setProperty(keys[i], th.vars[keys[i]]);
    }

    var darkBg = (BY_ID[darkId()] || THEMES[0]).vars['--panel'];
    var lightBg = (BY_ID[lightId()] || BY_ID.parchment).vars['--panel'];
    var ms = document.querySelectorAll('meta[name=theme-color]');
    var p = prefMode || pref();
    for (var j = 0; j < ms.length; j++) {
      var useLight = p === 'system' && ms[j].media ? /light/.test(ms[j].media) : th.mode === 'light';
      ms[j].setAttribute('content', useLight ? lightBg : darkBg);
    }
    var st = document.querySelector('meta[name=apple-mobile-web-app-status-bar-style]');
    if (st) st.setAttribute('content', th.mode === 'dark' ? 'black-translucent' : 'default');

    try {
      dispatchEvent(new CustomEvent('gt-theme', { detail: th }));
    } catch (e) {}
  }

  function apply(p) {
    applyThemeObj(resolveTheme(p), p);
  }

  apply(pref());
  sys.addEventListener('change', function () { if (pref() === 'system') apply('system'); });
  addEventListener('storage', function (e) {
    if (e.key === 'gt.theme' || e.key === 'gt.theme.dark' || e.key === 'gt.theme.light') apply(pref());
  });

  window.gtTheme = {
    THEMES: THEMES,
    get: pref,
    getDark: darkId,
    getLight: lightId,
    active: function () { return currentActive; },
    set: function (p) {
      try { localStorage.setItem('gt.theme', JSON.stringify(p)); } catch (e) {}
      apply(p);
    },
    pick: function (id) {
      var th = BY_ID[id];
      if (!th) return;
      try {
        localStorage.setItem(th.mode === 'light' ? 'gt.theme.light' : 'gt.theme.dark', JSON.stringify(th.id));
        var curMode = pref();
        if (curMode !== 'system' && curMode !== th.mode) {
          localStorage.setItem('gt.theme', JSON.stringify(th.mode));
        } else if (curMode === 'system') {
          var sysMode = sys.matches ? 'light' : 'dark';
          if (sysMode !== th.mode) localStorage.setItem('gt.theme', JSON.stringify(th.mode));
        }
      } catch (e) {}
      apply(pref());
    },
    preview: function (id) {
      if (!id) {
        apply(pref());
        return;
      }
      var th = BY_ID[id];
      if (th) applyThemeObj(th, th.mode);
    }
  };
})();

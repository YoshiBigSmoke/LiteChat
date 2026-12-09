// LiteChat appearance. Injected into web.whatsapp.com on load
// (see APPEARANCE_JS in linux/mod.rs and windows_app.rs).
//
//   - a palette button in WhatsApp's side bar (or Alt + T) opens the panel
//   - themes: recolour WhatsApp by overriding its own colour variables
//   - a startup animation, fonts, short animations, privacy blur
//
// It never reads chats or messages: it only adds CSS and its own panel.
// Choices are kept in localStorage (inside the LiteChat profile).
//
// How themes work: WhatsApp Web paints everything with CSS variables named
// --WDS-* (surface, content, accent, bubbles...) set on <html>. A theme is a
// small palette; tokens() turns it into overrides for those variables.
// WhatsApp's page forbids innerHTML (Trusted Types) and may forbid inline
// <style>, so the UI is built with createElement and constructable stylesheets.
(() => {
  'use strict';
  if (window.__litechatAppearance) return;
  window.__litechatAppearance = true;

  // Call windows are opened by WhatsApp itself: theme them, but no button/intro.
  const MAIN_WINDOW = !window.opener && window.top === window;

  // ---------------------------------------------------------------- settings

  const KEY = 'litechat:appearance';
  const DEFAULTS = {
    theme: 'whatsapp', // id from THEMES
    accent: '',        // '' = the theme's own accent, or a #rrggbb
    intro: 'feather',  // feather | ripple | curtain | none
    font: 'default',   // id from FONTS
    motion: true,      // short animations: messages, opening a chat, hover, press
    highlight: true,   // mark the open chat in the list
    blur: false,       // hide chats until the mouse is over them
    button: true,      // show the palette button (Alt + T always works)
  };

  function load() {
    try {
      return { ...DEFAULTS, ...JSON.parse(localStorage.getItem(KEY) || '{}') };
    } catch (_) {
      return { ...DEFAULTS };
    }
  }
  const settings = load();
  function save() {
    try {
      localStorage.setItem(KEY, JSON.stringify(settings));
    } catch (_) { /* private mode or full disk: the choice lasts until restart */ }
  }

  // ------------------------------------------------------------------ themes

  // bg: main background      surface: side panels, headers   raised: inputs, cards
  // text: main text          accent: buttons, links, badges  onAccent: text over accent
  // incoming / outgoing: message bubbles                     wallpaper: behind the chat
  const THEMES = [
    { id: 'whatsapp', name: 'WhatsApp' }, // no overrides
    { id: 'midnight', name: 'Midnight', dark: true, bg: '#0b1020', surface: '#111831', raised: '#1a2342', text: '#e6ebff', accent: '#6c8cff', onAccent: '#0b1020', incoming: '#1a2342', outgoing: '#2a3f8f', wallpaper: '#080c18' },
    { id: 'everforest', name: 'Everforest', dark: true, bg: '#2d353b', surface: '#343f44', raised: '#3d484d', text: '#d3c6aa', accent: '#a7c080', onAccent: '#2d353b', incoming: '#3d484d', outgoing: '#4a5a45', wallpaper: '#272e33' },
    { id: 'nord', name: 'Nord', dark: true, bg: '#2e3440', surface: '#3b4252', raised: '#434c5e', text: '#eceff4', accent: '#88c0d0', onAccent: '#2e3440', incoming: '#434c5e', outgoing: '#5e81ac', wallpaper: '#2a303b' },
    { id: 'dracula', name: 'Dracula', dark: true, bg: '#282a36', surface: '#2f3241', raised: '#44475a', text: '#f8f8f2', accent: '#bd93f9', onAccent: '#282a36', incoming: '#44475a', outgoing: '#5b4a8a', wallpaper: '#21222c' },
    { id: 'neon', name: 'Neon', dark: true, bg: '#1a1026', surface: '#241734', raised: '#2f1f45', text: '#f5e9ff', accent: '#ff4fd8', onAccent: '#1a1026', incoming: '#2f1f45', outgoing: '#6b1f7a', wallpaper: '#140b1e' },
    { id: 'black', name: 'Black', dark: true, bg: '#000000', surface: '#0b0b0b', raised: '#161616', text: '#f2f2f2', accent: '#21c063', onAccent: '#000000', incoming: '#161616', outgoing: '#0f3d2b', wallpaper: '#000000' },
    { id: 'sakura', name: 'Sakura', dark: false, bg: '#fff7fa', surface: '#ffeef4', raised: '#ffffff', text: '#3a2a33', accent: '#e0457b', onAccent: '#ffffff', incoming: '#ffffff', outgoing: '#ffd6e4', wallpaper: '#fdeaf1' },
    { id: 'latte', name: 'Latte', dark: false, bg: '#faf6ef', surface: '#f1eadf', raised: '#ffffff', text: '#3b322a', accent: '#c2702c', onAccent: '#ffffff', incoming: '#ffffff', outgoing: '#f3dcc0', wallpaper: '#f3ece0' },
  ];
  const ACCENTS = ['', '#21c063', '#2dd4bf', '#4f9dff', '#b388ff', '#ff5c8a', '#ff9f43', '#f6c945'];
  const FONTS = [
    { id: 'default', name: 'Default', css: '' },
    { id: 'system', name: 'System', css: 'system-ui, sans-serif' },
    { id: 'rounded', name: 'Rounded', css: 'ui-rounded, "Nunito", "Quicksand", "Comfortaa", "Varela Round", system-ui, sans-serif' },
    { id: 'serif', name: 'Serif', css: 'ui-serif, Georgia, "Noto Serif", serif' },
    { id: 'mono', name: 'Mono', css: 'ui-monospace, "JetBrains Mono", "Fira Code", "DejaVu Sans Mono", monospace' },
  ];
  const INTROS = [
    { id: 'feather', name: 'Feather' },
    { id: 'ripple', name: 'Ripple' },
    { id: 'curtain', name: 'Curtain' },
    { id: 'none', name: 'None' },
  ];
  // Colours of the panel itself while the theme is "WhatsApp".
  const NEUTRAL = { dark: true, bg: '#161717', surface: '#1d1f1f', raised: '#242626', text: '#fafafa', accent: '#21c063', onAccent: '#ffffff' };

  const theme = () => THEMES.find((t) => t.id === settings.theme) || THEMES[0];
  // The palette the panel and the intro are drawn with.
  function palette() {
    const t = theme();
    const p = t.bg ? { ...t } : { ...NEUTRAL };
    if (settings.accent) p.accent = settings.accent;
    return p;
  }

  // ------------------------------------------------------------------ colour

  const rgb = (hex) => {
    const n = parseInt(hex.slice(1), 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  };
  // t = 0 gives a, t = 1 gives b.
  const mix = (a, b, t) => a.map((v, i) => Math.round(v + (b[i] - v) * t));
  const luminance = ([r, g, b]) => (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;

  // Palette -> list of [variable, [r, g, b], alpha] for WhatsApp's tokens.
  function tokens() {
    const t = theme();
    const out = [];
    const set = (name, colour, alpha = 1) => out.push([`--WDS-${name}`, colour, alpha]);

    const accent = settings.accent ? rgb(settings.accent) : t.accent ? rgb(t.accent) : null;
    if (accent) {
      const onAccent = settings.accent
        ? (luminance(accent) > 0.55 ? [10, 10, 10] : [255, 255, 255])
        : rgb(t.onAccent);
      set('accent', accent);
      set('content-action-emphasized', accent);
      set('content-external-link', accent);
      set('persistent-always-branded', accent);
      set('persistent-activity-indicator', accent);
      set('content-on-accent', onAccent);
      if (t.bg) {
        const soft = mix(rgb(t.bg), accent, 0.24);
        set('accent-deemphasized', soft);
        set('components-filter-surface-selected', soft);
        set('secondary-positive-deemphasized', soft);
        set('accent-emphasized', mix(accent, rgb(t.text), 0.7));
      } else {
        set('accent-deemphasized', accent, 0.22);
        set('components-filter-surface-selected', accent, 0.22);
      }
    }
    if (!t.bg) return out;

    const bg = rgb(t.bg), surface = rgb(t.surface), raised = rgb(t.raised), text = rgb(t.text);
    set('surface-default', bg);
    set('surface-emphasized', surface);
    set('surface-elevated-default', surface);
    set('surface-elevated-emphasized', raised);
    set('surface-highlight', text, 0.1);
    set('surface-pressed', text, 0.2);
    set('surface-inverse', text);
    set('background-wash-plain', bg);
    set('background-wash-inset', bg);
    set('background-elevated-wash-plain', surface);
    set('background-elevated-wash-inset', surface);
    set('components-surface-nav-bar', surface);
    set('components-active-list-row', text, 0.1);
    set('components-badge-muted', text, 0.1);
    set('components-badge-muted-dot', text, 0.1);
    set('components-outline-profile-photo', text, 0.1);
    set('components-profile-photo-surface-gray', raised);
    set('content-default', text);
    set('content-action-default', text);
    set('content-deemphasized', text, 0.62);
    set('content-disabled', mix(bg, text, 0.3));
    set('content-inverse', bg);
    set('lines-divider', text, 0.1);
    set('lines-outline-deemphasized', text, 0.1);
    set('lines-outline-default', mix(bg, text, 0.45));
    set('systems-bubble-surface-incoming', rgb(t.incoming));
    set('systems-bubble-surface-outgoing', rgb(t.outgoing));
    set('systems-bubble-surface-system', surface);
    set('systems-bubble-surface-business', surface);
    set('systems-bubble-surface-e2e', surface);
    set('systems-bubble-content-deemphasized', text, 0.62);
    set('systems-chat-background-wallpaper', rgb(t.wallpaper));
    set('systems-chat-foreground-wallpaper', text, 0.06);
    set('systems-chat-surface-composer', raised);
    set('systems-chat-surface-tray', bg);
    return out;
  }

  // WhatsApp also keeps its brand green in variables whose names change with
  // every release (unread badges, counters, small icons). They are found by
  // value instead: one pass over the page's stylesheets once it has loaded.
  const BRAND_GREENS = new Set(['#21c063', '#1daa61', '#25d366', '#00a884', '#008069']);
  let brandVars = [];
  function findBrandVars() {
    const names = new Set();
    const walk = (rules) => {
      for (const rule of rules) {
        if (rule.style) {
          for (const prop of rule.style) {
            if (prop.startsWith('--') && BRAND_GREENS.has(rule.style.getPropertyValue(prop).trim().toLowerCase())) names.add(prop);
          }
        }
        if (rule.cssRules) walk(rule.cssRules);
      }
    };
    for (const s of document.styleSheets) {
      try { walk(s.cssRules); } catch (_) { /* a sheet we may not read */ }
    }
    brandVars = [...names];
  }

  const colour = (c, a) => (a >= 1 ? `rgb(${c.join(', ')})` : `rgba(${c.join(', ')}, ${a})`);

  // ------------------------------------------------------------- stylesheets

  // A stylesheet we can rewrite at will. Constructable sheets are not subject
  // to the page's Content-Security-Policy; <style> is the fallback.
  function sheet(root) {
    try {
      const s = new CSSStyleSheet();
      root.adoptedStyleSheets = [...root.adoptedStyleSheets, s];
      return (css) => s.replaceSync(css);
    } catch (_) {
      const el = document.createElement('style');
      (root === document ? document.head || document.documentElement : root).appendChild(el);
      return (css) => { el.textContent = css; };
    }
  }

  let writePageCss = null;

  function pageCss() {
    const t = theme();
    let css = '';

    const vars = tokens();
    if (vars.length) {
      // !important: WhatsApp sets these on <html> with a doubled class selector.
      css += ':root {\n';
      for (const [name, c, a] of vars) {
        css += `  ${name}: ${colour(c, a)} !important;\n  ${name}-RGB: ${c.join(', ')} !important;\n`;
      }
      css += '}\n';
    }
    const accent = settings.accent || t.accent;
    if (accent && brandVars.length) {
      css += `:root, body {\n${brandVars.map((name) => `  ${name}: ${accent} !important;\n`).join('')}}\n`;
    }
    if (t.bg) {
      // Older variables that some screens still use; they live on <body class="dark">.
      const bg = rgb(t.bg).join(', ');
      css += `:root, body, .dark, .light {
  --app-background: ${t.bg} !important;
  --app-background-deeper: ${t.bg} !important;
  --panel-background: ${t.surface} !important;
  --panel-background-deep: ${t.bg} !important;
  --panel-input-background: ${t.raised} !important;
  --compose-panel-background-hover: ${t.surface} !important;
  --empty-state-background: ${t.surface} !important;
  --avatar-background: ${t.surface} !important;
  --background-default-rgb: ${bg} !important;
  color-scheme: ${t.dark ? 'dark' : 'light'};
}\n`;
    }
    // A soft cross-fade while the theme changes (set for half a second by apply()).
    css += `:root[data-litechat-switching] * {
  transition: background-color .35s ease, color .35s ease, border-color .35s ease, fill .35s ease !important;
}\n`;

    const font = FONTS.find((f) => f.id === settings.font);
    if (font && font.css) {
      css += `body, #app, #app :not(code):not(pre):not(svg *) { font-family: ${font.css} !important; }\n`;
    }
    if (settings.motion) {
      // Kept cheap on purpose: only transform and opacity (no layout, no
      // repaint), all under 200 ms, nothing running while the app is idle.
      // Chat list rows are positioned by WhatsApp with their own transform,
      // so the hover moves the cell inside the row, never the row.
      css += `@keyframes litechat-pop {
  from { opacity: 0; transform: translateY(6px); }
}
@media (prefers-reduced-motion: no-preference) {
  #main [role="row"] { animation: litechat-pop var(--litechat-message, .18s) cubic-bezier(.2, .8, .2, 1) backwards; }
  /* Opening a chat: only the message list fades in, over the wallpaper. */
  #main [data-scrolltracepolicy] { animation: litechat-pop .18s cubic-bezier(.2, .8, .2, 1) backwards; }
  #pane-side [role="row"] > [role="gridcell"] { transition: transform .16s cubic-bezier(.2, .8, .2, 1); }
  #pane-side [role="row"]:hover > [role="gridcell"] { transform: translateX(4px); }
  #app button { transition: transform .12s ease-out; }
  #app button:active { transform: scale(.9); }
}\n`;
    }
    if (settings.highlight) {
      // The open chat (WhatsApp marks it with aria-selected): an accent bar
      // grows in on the left and a soft accent tint fades in behind its content. Both
      // are pseudo-elements animated with transform/opacity only.
      const open = '#pane-side [role="row"]:is([aria-selected="true"], :has([aria-selected="true"])) > [role="gridcell"]';
      const cell = '#pane-side [role="row"] > [role="gridcell"]';
      // isolation + z-index -1 keep the glow behind the photo and the text.
      css += `${cell} { isolation: isolate; }
${cell}::before, ${cell}::after {
  content: ""; position: absolute; pointer-events: none; opacity: 0;
}
${cell}::before {
  left: 3px; top: 20%; bottom: 20%; width: 4px; border-radius: 4px; z-index: 1;
  background: var(--WDS-accent, #21c063); transform: scaleY(0);
  transition: transform .26s cubic-bezier(.2, 1.3, .4, 1), opacity .16s ease;
}
${cell}::after {
  inset: 2px 6px; border-radius: 12px; z-index: -1;
  background: linear-gradient(90deg, rgba(var(--WDS-accent-RGB, 33, 192, 99), .16), rgba(var(--WDS-accent-RGB, 33, 192, 99), .03));
  transition: opacity .26s ease;
}
${open}::before { opacity: 1; transform: scaleY(1); }
${open}::after { opacity: 1; }
@media (prefers-reduced-motion: reduce) {
  ${cell}::before, ${cell}::after { transition: none; }
}\n`;
    }
    if (settings.blur) {
      // Privacy: chats are unreadable until the mouse is over them. No CSS
      // filter on purpose: blur() costs one off-screen layer per row and made
      // scrolling slow. Text is drawn as a soft smudge of itself instead
      // (transparent letters + their shadow), photos and media are faded out;
      // both are painted once, so scrolling stays as fast as without it.
      const hidden = ':is(#pane-side [role="row"], #main [role="row"]):not(:hover)';
      css += `${hidden} * {
  color: transparent !important;
  text-shadow: 0 0 9px rgba(var(--WDS-content-default-RGB, 128, 128, 128), .5) !important;
}
${hidden} :is(img, video, canvas, picture, svg) { opacity: .06 !important; }\n`;
    }
    return css;
  }

  function apply(animated) {
    if (!writePageCss) writePageCss = sheet(document);
    const root = document.documentElement;
    if (animated && root) {
      root.setAttribute('data-litechat-switching', '');
      clearTimeout(apply.timer);
      apply.timer = setTimeout(() => root.removeAttribute('data-litechat-switching'), 500);
    }
    writePageCss(pageCss());
    paintUi();
  }

  // ---------------------------------------------------------------------- UI

  const SVG = 'http://www.w3.org/2000/svg';
  function el(tag, props = {}, ...children) {
    const svg = ['svg', 'path', 'circle', 'g'].includes(tag);
    const node = svg ? document.createElementNS(SVG, tag) : document.createElement(tag);
    for (const [k, v] of Object.entries(props)) {
      if (k === 'on') for (const [ev, fn] of Object.entries(v)) node.addEventListener(ev, fn);
      else if (k === 'style') for (const [p, val] of Object.entries(v)) node.style.setProperty(p, val);
      else if (k === 'text') node.textContent = v;
      else node.setAttribute(k, v);
    }
    node.append(...children.filter(Boolean));
    return node;
  }

  // The LiteChat mark: a feather on a chat bubble.
  const logo = () =>
    el('svg', { viewBox: '0 0 100 100', class: 'logo', 'aria-hidden': 'true' },
      el('path', { class: 'bubble', d: 'M50 6a42 42 0 0 1 0 84c-7 0-13.600-1.700-19.400-4.700L10 92l6.800-19.800A42 42 0 0 1 50 6z' }),
      el('path', { class: 'plume', d: 'M34 68c1-22 14-37 35-40 0 20-11 35-31 39z' }),
      el('path', { class: 'quill', d: 'M30 74 62 37' }));

  const UI_CSS = `
:host { all: initial; }
* { box-sizing: border-box; }
.root {
  position: fixed; inset: 0; pointer-events: none; z-index: 2147483647;
  font: 14px/1.4 system-ui, sans-serif; color: var(--text);
}
button { font: inherit; color: inherit; border: 0; background: none; cursor: pointer; padding: 0; }
button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }

/* Button. It sits in WhatsApp's own side bar like one more of its icons
   (placeLaunch() gives it left/top) and stays invisible until then. */
.launch {
  position: absolute; left: 12px; top: 0; width: 40px; height: 40px;
  border-radius: 50%; display: grid; place-items: center; pointer-events: none;
  color: var(--WDS-content-deemphasized, var(--muted)); opacity: 0; visibility: hidden;
  transition: opacity .3s ease, transform .15s ease-out, background .15s, color .15s;
}
.launch.ready { opacity: 1; visibility: visible; pointer-events: auto; }
.launch:hover { background: var(--WDS-surface-highlight, var(--hover)); }
.launch:active { transform: scale(.9); }
.launch[aria-expanded="true"] { background: var(--accent); color: var(--on); }
.launch svg { width: 22px; height: 22px; fill: currentColor; }
.launch[hidden] { display: none; }

/* Panel. */
.panel {
  position: absolute; left: 62px; top: 16px; bottom: 16px; width: 320px; max-width: calc(100vw - 78px);
  display: flex; flex-direction: column; pointer-events: auto;
  background: var(--surface); border: 1px solid var(--line); border-radius: 18px;
  box-shadow: 0 18px 50px rgba(0, 0, 0, .45); overflow: hidden;
  transform-origin: 0 50%; animation: panel-in .28s cubic-bezier(.2, 1.2, .3, 1) both;
}
.panel.closing { animation: panel-out .16s ease-in both; }
@keyframes panel-in { from { opacity: 0; transform: translateX(-14px) scale(.96); } }
@keyframes panel-out { to { opacity: 0; transform: translateX(-10px) scale(.97); } }
.head { display: flex; align-items: center; gap: 10px; padding: 14px 16px; border-bottom: 1px solid var(--line); }
.head .logo { width: 26px; height: 26px; }
.head b { font-size: 15px; flex: 1; }
.close { width: 28px; height: 28px; border-radius: 50%; font-size: 18px; line-height: 1; }
.close:hover { background: var(--hover); }
.body { overflow-y: auto; padding: 6px 16px 16px; scrollbar-width: thin; }
h3 { margin: 16px 0 8px; font-size: 11px; font-weight: 600; letter-spacing: .08em; text-transform: uppercase; color: var(--muted); }
.note { margin: 8px 0 0; font-size: 12px; color: var(--muted); }
.note[hidden] { display: none; }

.themes { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; }
.theme { border-radius: 12px; padding: 4px 4px 6px; font-size: 12px; text-align: center; border: 2px solid transparent; transition: transform .15s, border-color .15s; }
.theme:hover { transform: translateY(-2px); }
.theme[aria-pressed="true"] { border-color: var(--accent); }
.swatch { display: block; height: 46px; border-radius: 8px; margin-bottom: 4px; position: relative; overflow: hidden; border: 1px solid var(--line); }
.swatch i { position: absolute; height: 9px; border-radius: 5px; }
.swatch .in { left: 6px; top: 8px; width: 46%; }
.swatch .out { right: 6px; top: 22px; width: 52%; }
.swatch .dot { right: 6px; bottom: 5px; width: 9px; }
.swatch.auto { background: linear-gradient(115deg, #fff 50%, #161717 50%); }

.dots { display: flex; gap: 8px; flex-wrap: wrap; }
.dot-btn { width: 26px; height: 26px; border-radius: 50%; border: 2px solid var(--surface); box-shadow: 0 0 0 1px var(--line); transition: transform .15s; }
.dot-btn:hover { transform: scale(1.15); }
.dot-btn[aria-pressed="true"] { box-shadow: 0 0 0 2px var(--text); }
.dot-btn.auto { background: conic-gradient(#ff5c8a, #f6c945, #21c063, #4f9dff, #b388ff, #ff5c8a); }

.seg { display: flex; flex-wrap: wrap; gap: 6px; }
.seg button { padding: 6px 12px; border-radius: 999px; background: var(--raised); font-size: 13px; transition: background .15s, color .15s; }
.seg button:hover { background: var(--hover); }
.seg button[aria-pressed="true"] { background: var(--accent); color: var(--on); }
.link { margin-top: 8px; font-size: 12px; color: var(--accent); }
.link:hover { text-decoration: underline; }

.row { display: flex; align-items: center; gap: 12px; width: 100%; padding: 9px 0; text-align: left; }
.row span { flex: 1; }
.row small { display: block; color: var(--muted); font-size: 12px; }
.switch { flex: none; width: 36px; height: 20px; border-radius: 10px; background: var(--hover); position: relative; transition: background .2s; }
.switch::after { content: ""; position: absolute; left: 2px; top: 2px; width: 16px; height: 16px; border-radius: 50%; background: var(--text); transition: transform .2s cubic-bezier(.2, 1.4, .4, 1), background .2s; }
.row[aria-checked="true"] .switch { background: var(--accent); }
.row[aria-checked="true"] .switch::after { transform: translateX(16px); background: var(--on); }
.foot { display: flex; align-items: center; justify-content: space-between; padding: 10px 16px; border-top: 1px solid var(--line); font-size: 12px; color: var(--muted); }
kbd { font: inherit; padding: 1px 6px; border-radius: 5px; background: var(--raised); color: var(--text); }

/* Startup animation. */
.intro { position: absolute; inset: 0; display: grid; place-items: center; pointer-events: auto; background: var(--bg); animation: intro-out .45s ease-in 1.7s forwards; }
.intro .stack { display: grid; justify-items: center; gap: 18px; position: relative; }
.intro .logo { width: 112px; height: 112px; overflow: visible; }
.logo .bubble { fill: var(--accent); }
.logo .plume { fill: var(--on); }
.logo .quill { fill: none; stroke: var(--on); stroke-width: 4; stroke-linecap: round; }
.word { font-size: 26px; font-weight: 650; letter-spacing: .02em; color: var(--text); }
.word span { display: inline-block; opacity: 0; transform: translateY(12px); animation: rise .4s cubic-bezier(.2, 1.3, .4, 1) forwards; }
.intro .bubble { transform-box: fill-box; transform-origin: 50% 50%; animation: pop .6s cubic-bezier(.2, 1.5, .4, 1) both; }
.intro .plume { opacity: 0; transform-box: fill-box; transform-origin: 0 100%; animation: plume .45s .45s cubic-bezier(.2, 1.3, .4, 1) forwards; }
.intro .quill { stroke-dasharray: 50; stroke-dashoffset: 50; animation: draw .4s .35s ease-out forwards; }
@keyframes pop { from { opacity: 0; transform: scale(.3); } }
@keyframes plume { from { opacity: 0; transform: rotate(-25deg) scale(.6); } to { opacity: 1; } }
@keyframes draw { to { stroke-dashoffset: 0; } }
@keyframes rise { to { opacity: 1; transform: none; } }
@keyframes intro-out { to { opacity: 0; transform: scale(1.06); visibility: hidden; } }

.ring { position: absolute; left: 50%; top: 56px; width: 112px; height: 112px; margin: -56px 0 0 -56px; border-radius: 50%; border: 2px solid var(--accent); opacity: 0; animation: ring 1.5s ease-out forwards; }
@keyframes ring { from { opacity: .7; transform: scale(.6); } to { opacity: 0; transform: scale(9); } }

.intro.curtain { background: none; animation: intro-out .01s linear 2.1s forwards; }
.half { position: absolute; top: 0; bottom: 0; width: 50.5%; background: var(--bg); animation: slide .65s cubic-bezier(.7, 0, .2, 1) 1.4s forwards; }
.half.l { left: 0; --to: -101%; border-right: 2px solid var(--accent); }
.half.r { right: 0; --to: 101%; border-left: 2px solid var(--accent); }
@keyframes slide { to { transform: translateX(var(--to)); } }
.intro.curtain .stack { animation: fade-out .3s ease-in 1.2s forwards; }
@keyframes fade-out { to { opacity: 0; transform: scale(.9); } }
`;

  let ui = null; // { root, launch, panel }

  function mountUi() {
    if (ui || !document.documentElement) return;
    const host = document.createElement('div');
    host.id = 'litechat-appearance';
    const shadow = host.attachShadow({ mode: 'open' });
    sheet(shadow)(UI_CSS);
    const root = el('div', { class: 'root' });
    shadow.appendChild(root);
    // Next to <body>, not inside it: WhatsApp never touches it there.
    document.documentElement.appendChild(host);
    ui = { host, root, launch: null, panel: null };

    if (MAIN_WINDOW) {
      ui.launch = el('button', {
        class: 'launch', title: 'Appearance (Alt + T)', 'aria-label': 'Appearance', 'aria-expanded': 'false',
        on: { click: () => togglePanel() },
      }, el('svg', { viewBox: '0 0 24 24', 'aria-hidden': 'true' },
        // A palette.
        el('path', { d: 'M12 3a9 9 0 1 0 0 18c1.100 0 2-.900 2-2 0-.500-.200-1-.500-1.300-.300-.400-.500-.800-.500-1.300 0-1.100.900-2 2-2h2.300A4.700 4.700 0 0 0 22 10.700C22 6.400 17.500 3 12 3zM6.500 12a1.500 1.500 0 1 1 0-3 1.500 1.500 0 0 1 0 3zm3-4a1.500 1.500 0 1 1 0-3 1.500 1.500 0 0 1 0 3zm5 0a1.500 1.500 0 1 1 0-3 1.500 1.500 0 0 1 0 3zm3 4a1.500 1.500 0 1 1 0-3 1.500 1.500 0 0 1 0 3z' })));
      root.appendChild(ui.launch);
      watchSideBar();
    }
    paintUi();
  }

  // WhatsApp's narrow bar of icons on the left edge, once it exists.
  function sideBar() {
    for (const bar of document.querySelectorAll('#app header')) {
      const r = bar.getBoundingClientRect();
      if (r.left < 8 && r.width > 0 && r.width <= 96 && r.height >= window.innerHeight * 0.6) return bar;
    }
    return null;
  }

  // Where the button goes: right under the top group of icons of that bar
  // (the start of its biggest empty stretch), so it does not move when the
  // window is resized. null while the bar or its icons are not drawn yet.
  function launchSpot() {
    const bar = sideBar();
    if (!bar) return null;
    const area = bar.getBoundingClientRect();
    const icons = [...bar.querySelectorAll('button, [role="button"]')]
      .map((b) => b.getBoundingClientRect())
      .filter((r) => r.height > 0)
      .sort((a, b) => a.top - b.top);
    if (icons.length < 3) return null;
    let top = area.top + 8, gap = 0, edge = area.top;
    for (const r of [...icons, { top: area.bottom, bottom: area.bottom }]) {
      if (r.top - edge > gap) { gap = r.top - edge; top = edge + 8; }
      edge = Math.max(edge, r.bottom);
    }
    return { bar, left: Math.round(area.left + area.width / 2 - 20), top: Math.round(top) };
  }

  function placeLaunch() {
    const spot = ui && ui.launch && launchSpot();
    if (!spot) return null;
    ui.launch.style.left = `${spot.left}px`;
    ui.launch.style.top = `${spot.top}px`;
    return spot;
  }

  // The button stays invisible until WhatsApp has drawn its side bar and the
  // icons in it have stopped moving; only then is it placed and faded in.
  // (On the login screen there is no bar: no button, Alt + T still works.)
  function watchSideBar() {
    const start = () => {
      const wait = new MutationObserver(() => {
        if (!document.getElementById('side')) return;
        wait.disconnect();
        // WhatsApp is drawing its interface: check a few times a second until
        // the spot is the same twice in a row. Gives up after 15 s.
        let last = '', tries = 0;
        const check = setInterval(() => {
          const spot = launchSpot();
          const now = spot ? `${spot.left},${spot.top}` : '';
          if (now && now === last) {
            clearInterval(check);
            placeLaunch();
            ui.launch.classList.add('ready');
            // The interface is up, so its stylesheets are too.
            findBrandVars();
            apply(false);
            // From here on it only follows real changes of the bar or the window.
            new ResizeObserver(placeLaunch).observe(spot.bar);
            window.addEventListener('resize', placeLaunch);
          } else if (++tries > 60) {
            clearInterval(check);
          }
          last = now;
        }, 250);
      });
      wait.observe(document.body, { childList: true, subtree: true });
    };
    if (document.body) start();
    else document.addEventListener('DOMContentLoaded', start, { once: true });
  }

  // Pushes the current palette into the panel/intro and refreshes the button.
  function paintUi() {
    if (!ui) return;
    const p = palette();
    const text = rgb(p.text);
    const on = settings.accent
      ? (luminance(rgb(p.accent)) > 0.55 ? '#0a0a0a' : '#ffffff')
      : p.onAccent;
    const vars = {
      '--bg': p.bg, '--surface': p.surface, '--raised': p.raised, '--text': p.text,
      '--accent': p.accent, '--on': on,
      '--muted': colour(text, 0.62), '--line': colour(text, 0.12), '--hover': colour(text, 0.14),
    };
    for (const [k, v] of Object.entries(vars)) ui.root.style.setProperty(k, v);
    if (ui.launch) ui.launch.hidden = !settings.button;
  }

  // Is WhatsApp itself in dark mode? Read from a colour no theme overrides.
  function whatsappIsDark() {
    const v = getComputedStyle(document.documentElement)
      .getPropertyValue('--WDS-components-profile-photo-surface-brown').trim();
    return /^#[0-9a-f]{6}$/i.test(v) ? luminance(rgb(v)) < 0.5 : null;
  }

  function buildPanel() {
    const set = (key, value, animated) => {
      settings[key] = value;
      save();
      apply(animated);
      refresh();
    };

    const themeButtons = THEMES.map((t) =>
      el('button', { class: 'theme', 'data-id': t.id, on: { click: () => set('theme', t.id, true) } },
        t.bg
          ? el('span', { class: 'swatch', style: { background: t.wallpaper } },
              el('i', { class: 'in', style: { background: t.incoming } }),
              el('i', { class: 'out', style: { background: t.outgoing } }),
              el('i', { class: 'dot', style: { background: t.accent } }))
          : el('span', { class: 'swatch auto' }),
        el('span', { text: t.name })));

    const accentButtons = ACCENTS.map((a) =>
      el('button', {
        class: a ? 'dot-btn' : 'dot-btn auto', 'data-id': a, title: a ? a : "Theme's own colour",
        'aria-label': a ? `Accent ${a}` : "Theme's own accent", style: a ? { background: a } : {},
        on: { click: () => set('accent', a, true) },
      }));

    const segment = (key, options) =>
      el('div', { class: 'seg', 'data-key': key }, ...options.map((o) =>
        el('button', { 'data-id': o.id, text: o.name, on: { click: () => set(key, o.id, false) } })));

    const toggle = (key, title, hint) =>
      el('button', { class: 'row', role: 'switch', 'data-key': key, on: { click: () => set(key, !settings[key], false) } },
        el('span', {}, document.createTextNode(title), el('small', { text: hint })),
        el('i', { class: 'switch' }));

    const hint = el('p', { class: 'note', hidden: '' });

    const panel = el('div', { class: 'panel', role: 'dialog', 'aria-label': 'LiteChat appearance' },
      el('div', { class: 'head' }, logo(), el('b', { text: 'Appearance' }),
        el('button', { class: 'close', 'aria-label': 'Close', text: '×', on: { click: () => togglePanel(false) } })),
      el('div', { class: 'body' },
        el('h3', { text: 'Theme' }),
        el('div', { class: 'themes' }, ...themeButtons),
        hint,
        el('h3', { text: 'Accent colour' }),
        el('div', { class: 'dots' }, ...accentButtons),
        el('h3', { text: 'Startup animation' }),
        segment('intro', INTROS),
        el('button', { class: 'link', text: 'Play it now', on: { click: () => playIntro(true) } }),
        el('h3', { text: 'Font' }),
        segment('font', FONTS),
        el('h3', { text: 'Extras' }),
        toggle('motion', 'Animations', 'Short and light: messages, opening a chat, hover'),
        toggle('highlight', 'Highlight the open chat', 'An accent bar and glow mark where you are'),
        toggle('blur', 'Privacy mode', 'Chats stay hidden until you point at them'),
        toggle('button', 'Show this button', 'Alt + T opens this panel either way')),
      el('div', { class: 'foot' },
        el('span', {}, el('kbd', { text: 'Alt' }), document.createTextNode(' + '), el('kbd', { text: 'T' })),
        el('button', {
          class: 'link', text: 'Reset', style: { 'margin-top': '0' },
          on: { click: () => { Object.assign(settings, DEFAULTS); save(); apply(true); refresh(); } },
        })));

    function refresh() {
      for (const b of themeButtons) b.setAttribute('aria-pressed', String(b.dataset.id === theme().id));
      for (const b of accentButtons) b.setAttribute('aria-pressed', String(b.dataset.id === settings.accent));
      for (const seg of panel.querySelectorAll('.seg')) {
        for (const b of seg.children) b.setAttribute('aria-pressed', String(b.dataset.id === settings[seg.dataset.key]));
      }
      for (const row of panel.querySelectorAll('.row')) row.setAttribute('aria-checked', String(!!settings[row.dataset.key]));
      // A dark theme over WhatsApp's light mode (or the reverse) leaves a few
      // odd colours behind: say how to fix it.
      const t = theme();
      const dark = whatsappIsDark();
      const mismatch = t.bg && dark !== null && dark !== t.dark;
      hint.hidden = !mismatch;
      if (mismatch) {
        const mode = t.dark ? 'Dark' : 'Light';
        hint.textContent = `${t.name} is a ${mode.toLowerCase()} theme. For the best result set WhatsApp to ${mode}: Settings → Chats → Theme.`;
      }
    }
    refresh();
    // Keys typed here must not reach WhatsApp (it would start a search).
    panel.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') togglePanel(false);
      e.stopPropagation();
    });
    return panel;
  }

  function togglePanel(open = !ui || !ui.panel) {
    mountUi();
    if (!ui) return;
    if (open && !ui.panel) {
      ui.panel = buildPanel();
      ui.root.appendChild(ui.panel);
      const first = ui.panel.querySelector('.theme[aria-pressed="true"]');
      if (first) first.focus({ preventScroll: true });
    } else if (!open && ui.panel) {
      const panel = ui.panel;
      ui.panel = null;
      panel.classList.add('closing');
      setTimeout(() => panel.remove(), 170);
    }
    if (ui.launch) ui.launch.setAttribute('aria-expanded', String(!!ui.panel));
  }

  // ------------------------------------------------------------------- intro

  function playIntro(force) {
    if (!MAIN_WINDOW || settings.intro === 'none') return;
    if (!force && window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    mountUi();
    if (!ui) return;
    const old = ui.root.querySelector('.intro');
    if (old) old.remove();

    const word = el('div', { class: 'word' }, ...[...'LiteChat'].map((ch, i) =>
      el('span', { text: ch, style: { 'animation-delay': `${0.7 + i * 0.045}s` } })));
    const stack = el('div', { class: 'stack' }, logo(), word);
    const intro = el('div', { class: `intro ${settings.intro}`, 'aria-hidden': 'true' });
    if (settings.intro === 'ripple') {
      for (const delay of [0.1, 0.35, 0.6]) {
        stack.prepend(el('i', { class: 'ring', style: { 'animation-delay': `${delay}s` } }));
      }
    }
    if (settings.intro === 'curtain') intro.append(el('i', { class: 'half l' }), el('i', { class: 'half r' }));
    intro.appendChild(stack);
    ui.root.appendChild(intro);
    // Removed when its own fade-out ends; the timer is the safety net.
    const done = () => intro.remove();
    intro.addEventListener('animationend', (e) => { if (e.target === intro) done(); });
    setTimeout(done, 3000);
  }

  // ------------------------------------------------------------------- start

  function start() {
    apply(false);
    if (!MAIN_WINDOW) return;
    mountUi();
    playIntro(false);

    // Alt + T, seen before WhatsApp sees it.
    window.addEventListener('keydown', (e) => {
      if (!e.altKey || e.ctrlKey || e.metaKey || e.shiftKey || e.isComposing) return;
      if (e.code !== 'KeyT') return;
      e.preventDefault();
      e.stopImmediatePropagation();
      togglePanel();
    }, true);
    // Opening a chat (mouse, or the synthetic click of Alt + arrows).
    let settle = 0;
    window.addEventListener('click', (e) => {
      const list = document.querySelector('#pane-side');
      if (!list || !list.contains(e.target)) return;
      // The message list fades in as a whole (see pageCss); its messages must
      // not also pop in one by one, so their animation lasts 0 s for a moment.
      const root = document.documentElement;
      root.style.setProperty('--litechat-message', '0s');
      clearTimeout(settle);
      settle = setTimeout(() => root.style.removeProperty('--litechat-message'), 700);
      // While WhatsApp swaps one chat for another, the area behind it shows
      // for an instant. Paint it like the chat wallpaper instead of flat grey.
      requestAnimationFrame(() => {
        const chat = document.querySelector('#main');
        if (chat && chat.parentElement) {
          chat.parentElement.style.backgroundColor = 'var(--WDS-systems-chat-background-wallpaper)';
        }
      });
    }, true);
    // A click anywhere else closes the panel.
    window.addEventListener('pointerdown', (e) => {
      if (ui && ui.panel && !e.composedPath().includes(ui.host)) togglePanel(false);
    }, true);
  }

  // On Windows this script can run before <html> exists.
  if (document.documentElement) start();
  else {
    const wait = new MutationObserver(() => {
      if (!document.documentElement) return;
      wait.disconnect();
      start();
    });
    wait.observe(document, { childList: true });
  }
})();

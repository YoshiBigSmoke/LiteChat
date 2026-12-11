// LiteChat keyboard shortcuts. Injected into web.whatsapp.com on load
// (see ATAJOS_JS in linux/mod.rs and CHAT_SHORTCUTS_JS in windows_app.rs).
//
//   Alt + ↓  or  Ctrl + Tab           opens the chat below in the list
//   Alt + ↑  or  Ctrl + Shift + Tab   opens the chat above
//   Alt + 1                           goes back to the first chat
//
// It neither reads nor touches messages: it finds the rows of the chat list
// and "clicks" the next one, just as you would with the mouse.
// Used by both versions (Linux and Windows).
// (Alt + H/J/K/L is not an option: Hyprland uses them to move the mouse.)
(() => {
  // Set by mod.rs: true only with LITECHAT_DIAGNOSTICS=1.
  const DIAGNOSTICO = __DIAGNOSTICO__;

  // In diagnostics mode, tell the terminal what happened. Only numbers and
  // structure: never contact names or messages.
  const reportar = (msg) => {
    if (DIAGNOSTICO && window.ipc) window.ipc.postMessage(`shortcuts: ${msg}`);
  };

  const esperar = (ms) => new Promise((listo) => setTimeout(listo, ms));

  // Rows of the chat list, top to bottom as they appear on screen.
  // WhatsApp only renders the ones that fit (plus a few) and positions them
  // with transform, so DOM order is useless: they are sorted by position.
  // Tries several "role" values in case WhatsApp changes its HTML.
  function filas() {
    const panel = document.querySelector('#pane-side');
    if (!panel) return [];
    for (const rol of ['row', 'option', 'listitem']) {
      const f = [...panel.querySelectorAll(`[role="${rol}"]`)].filter(
        (el) => el.getBoundingClientRect().height > 0,
      );
      if (f.length) {
        const arriba = (el) => el.getBoundingClientRect().top;
        return f.sort((a, b) => arriba(a) - arriba(b));
      }
    }
    return [];
  }

  // Last row we opened: fallback in case WhatsApp does not mark the open one.
  let ultima = null;

  // WhatsApp marks the open chat with aria-selected="true".
  function indiceActual(lista) {
    const i = lista.findIndex(
      (f) =>
        f.getAttribute('aria-selected') === 'true' ||
        f.querySelector('[aria-selected="true"]'),
    );
    return i >= 0 ? i : lista.indexOf(ultima);
  }

  // Point where a real click would land: the centre of the row (the name, away
  // from the photo, which opens statuses). If something covers it, centre the
  // row and retry.
  function puntoDeClic(fila) {
    for (const bloque of ['nearest', 'center']) {
      fila.scrollIntoView({ block: bloque });
      const r = fila.getBoundingClientRect();
      const x = r.left + r.width / 2;
      const y = r.top + r.height / 2;
      const el = document.elementFromPoint(x, y);
      // Small buttons inside the row (mute, the menu arrow): not those.
      const boton = el && el.closest('button, [role="button"]');
      const botonChico =
        boton && fila.contains(boton) && boton.getBoundingClientRect().width < r.width / 2;
      if (el && fila.contains(el) && !botonChico) return { el, x, y };
    }
    const r = fila.getBoundingClientRect();
    return { el: fila, x: r.left + r.width / 2, y: r.top + r.height / 2 };
  }

  // Same event sequence the browser sends for a mouse click.
  function abrir(fila) {
    const { el, x, y } = puntoDeClic(fila);
    const base = {
      bubbles: true,
      cancelable: true,
      composed: true,
      view: window,
      clientX: x,
      clientY: y,
      button: 0,
    };
    const puntero = { ...base, pointerId: 1, pointerType: 'mouse', isPrimary: true };
    el.dispatchEvent(new PointerEvent('pointerdown', { ...puntero, buttons: 1 }));
    el.dispatchEvent(new MouseEvent('mousedown', { ...base, buttons: 1 }));
    el.dispatchEvent(new PointerEvent('pointerup', puntero));
    el.dispatchEvent(new MouseEvent('mouseup', base));
    el.dispatchEvent(new MouseEvent('click', base));
    ultima = fila;
  }

  let ocupado = false;

  async function mover(paso) {
    if (ocupado) return; // key held down: do not stack jumps
    ocupado = true;
    try {
      let lista = filas();
      if (!lista.length) {
        reportar('chat list not found (#pane-side has no rows)');
        return;
      }
      let i = indiceActual(lista);
      if (i < 0) {
        // No chat open yet: start with the first one.
        abrir(lista[0]);
        reportar(`rows=${lista.length} none open -> opening the first one`);
        return;
      }
      if (!lista[i + paso]) {
        // The neighbour is not rendered yet: centre the current one so it shows up.
        lista[i].scrollIntoView({ block: 'center' });
        await esperar(120);
        lista = filas();
        i = indiceActual(lista);
      }
      const destino = i >= 0 ? lista[i + paso] : undefined;
      if (!destino) {
        reportar(`rows=${lista.length} current=${i}: already at the ${paso > 0 ? 'last' : 'first'} one`);
        return;
      }
      abrir(destino);
      if (DIAGNOSTICO) {
        await esperar(300);
        const marcado =
          destino.getAttribute('aria-selected') === 'true' ||
          !!destino.querySelector('[aria-selected="true"]');
        reportar(`rows=${lista.length} ${i} -> ${i + paso} whatsapp_marked_it_open=${marcado}`);
      }
    } finally {
      ocupado = false;
    }
  }

  // The element that scrolls the chat list: #pane-side today, but look around
  // the rows in case WhatsApp moves the scrolling somewhere else.
  function contenedorDeScroll(panel) {
    for (let el = filas()[0]; el && panel.contains(el); el = el.parentElement) {
      if (el.scrollTop > 0) return el;
    }
    return panel;
  }

  // Back to the top of the list, then open the first chat.
  async function primero() {
    if (ocupado) return;
    ocupado = true;
    try {
      const panel = document.querySelector('#pane-side');
      if (!panel) {
        reportar('chat list not found (no #pane-side)');
        return;
      }
      contenedorDeScroll(panel).scrollTop = 0;
      // Wait until WhatsApp has rendered the top rows: until then the rows we
      // see are still the old ones, far below the top of the list.
      for (let intentos = 0; intentos < 20; intentos++) {
        await esperar(50);
        const primera = filas()[0];
        const r = primera && primera.getBoundingClientRect();
        if (r && r.top < panel.getBoundingClientRect().top + r.height) {
          abrir(primera);
          reportar(`first chat opened after ${(intentos + 1) * 50} ms`);
          return;
        }
      }
      reportar('first chat: the top of the list never rendered');
    } finally {
      ocupado = false;
    }
  }

  // Which shortcut is this key press, if any.
  function atajo(e) {
    if (e.metaKey || e.isComposing) return null;
    if (e.altKey && !e.ctrlKey && !e.shiftKey) {
      if (e.key === 'ArrowDown') return () => mover(1);
      if (e.key === 'ArrowUp') return () => mover(-1);
      if (e.key === '1' || e.code === 'Digit1') return primero;
    }
    // With Shift held, some engines (WebKitGTK) do not report the key as
    // "Tab", so the physical key is checked too.
    if (e.ctrlKey && !e.altKey && (e.key === 'Tab' || e.code === 'Tab')) {
      return () => mover(e.shiftKey ? -1 : 1);
    }
    return null;
  }

  // Capture phase on window: we see the key before WhatsApp does and take
  // it away so nothing else happens with it. Every other key is left alone.
  window.addEventListener(
    'keydown',
    (e) => {
      const accion = atajo(e);
      if (!accion) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      accion();
    },
    true,
  );
})();

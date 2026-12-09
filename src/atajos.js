// Atajos de teclado de LiteChat. Se inyecta en web.whatsapp.com al cargar
// (ver ATAJOS_JS en linux/mod.rs y CHAT_SHORTCUTS_JS en windows_app.rs).
//
//   Alt + ↓   abre el chat de abajo en la lista
//   Alt + ↑   abre el chat de arriba
//
// No lee ni toca mensajes: busca las filas de la lista de chats y le da "clic"
// a la que sigue, igual que harías con el mouse.
// Lo usan las dos versiones (Linux y Windows).
// (Alt + H/J/K/L no se puede: Hyprland los usa para mover el mouse.)
(() => {
  // Lo cambia mod.rs: true solo con LITECHAT_DIAGNOSTICO=1.
  const DIAGNOSTICO = __DIAGNOSTICO__;

  // En modo diagnóstico avisa a la terminal qué pasó. Solo números y
  // estructura: nunca nombres de contactos ni mensajes.
  const reportar = (msg) => {
    if (DIAGNOSTICO && window.ipc) window.ipc.postMessage(`atajos: ${msg}`);
  };

  const esperar = (ms) => new Promise((listo) => setTimeout(listo, ms));

  // Filas de la lista de chats, de arriba abajo como se ven en pantalla.
  // WhatsApp solo dibuja las que caben (más unas pocas) y las acomoda con
  // transform, así que el orden en el DOM no sirve: se ordenan por posición.
  // Prueba varios "role" por si WhatsApp cambia su HTML.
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

  // Última fila que abrimos: respaldo por si WhatsApp no marca la abierta.
  let ultima = null;

  // WhatsApp marca el chat abierto con aria-selected="true".
  function indiceActual(lista) {
    const i = lista.findIndex(
      (f) =>
        f.getAttribute('aria-selected') === 'true' ||
        f.querySelector('[aria-selected="true"]'),
    );
    return i >= 0 ? i : lista.indexOf(ultima);
  }

  // Punto donde caería un clic real: el centro de la fila (el nombre, lejos de
  // la foto, que abre los estados). Si algo lo tapa, la centra y reintenta.
  function puntoDeClic(fila) {
    for (const bloque of ['nearest', 'center']) {
      fila.scrollIntoView({ block: bloque });
      const r = fila.getBoundingClientRect();
      const x = r.left + r.width / 2;
      const y = r.top + r.height / 2;
      const el = document.elementFromPoint(x, y);
      // Botoncitos dentro de la fila (silenciar, flechita del menú): esos no.
      const boton = el && el.closest('button, [role="button"]');
      const botonChico =
        boton && fila.contains(boton) && boton.getBoundingClientRect().width < r.width / 2;
      if (el && fila.contains(el) && !botonChico) return { el, x, y };
    }
    const r = fila.getBoundingClientRect();
    return { el: fila, x: r.left + r.width / 2, y: r.top + r.height / 2 };
  }

  // Misma secuencia de eventos que manda el navegador con un clic del mouse.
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
    if (ocupado) return; // tecla dejada apretada: no encimar saltos
    ocupado = true;
    try {
      let lista = filas();
      if (!lista.length) {
        reportar('no encontré la lista de chats (#pane-side sin filas)');
        return;
      }
      let i = indiceActual(lista);
      if (i < 0) {
        // Ningún chat abierto todavía: empezamos por el primero.
        abrir(lista[0]);
        reportar(`filas=${lista.length} ninguno abierto -> abro el primero`);
        return;
      }
      if (!lista[i + paso]) {
        // El vecino aún no está dibujado: centramos el actual para que aparezca.
        lista[i].scrollIntoView({ block: 'center' });
        await esperar(120);
        lista = filas();
        i = indiceActual(lista);
      }
      const destino = i >= 0 ? lista[i + paso] : undefined;
      if (!destino) {
        reportar(`filas=${lista.length} actual=${i}: ya estás en el ${paso > 0 ? 'último' : 'primero'}`);
        return;
      }
      abrir(destino);
      if (DIAGNOSTICO) {
        await esperar(300);
        const marcado =
          destino.getAttribute('aria-selected') === 'true' ||
          !!destino.querySelector('[aria-selected="true"]');
        reportar(`filas=${lista.length} ${i} -> ${i + paso} whatsapp_lo_marcó_abierto=${marcado}`);
      }
    } finally {
      ocupado = false;
    }
  }

  // Fase de captura en window: nos enteramos antes que WhatsApp y le
  // quitamos la tecla para que no haga nada más con ella.
  window.addEventListener(
    'keydown',
    (e) => {
      if (!e.altKey || e.ctrlKey || e.metaKey || e.shiftKey || e.isComposing) return;
      const paso = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
      if (!paso) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      mover(paso);
    },
    true,
  );
})();

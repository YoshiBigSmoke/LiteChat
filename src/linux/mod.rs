//! LiteChat para Linux: WhatsApp Web en una ventana nativa con WebKitGTK
//! (el motor web que ya trae tu sistema), en vez de un navegador completo.
//!
//! Partes:
//! - instancia.rs       instancia única + órdenes (`litechat --alternar`)
//! - web.rs             navegación, permisos y menú de WebKit
//! - notificaciones.rs  notificaciones nativas por D-Bus
//! - bandeja.rs         ícono de bandeja con punto de no leídos

mod bandeja;
mod instancia;
mod notificaciones;
mod web;

use std::fs::DirBuilder;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;

use gtk::glib;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::{run_return::EventLoopExtRunReturn, unix::WindowExtUnix},
    window::{Icon, UserAttentionType, WindowBuilder},
};
use tray_icon::menu::{MenuEvent, MenuId};
use webkit2gtk::WebViewExt;
use wry::{WebContext, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

use instancia::Orden;

/// Mensajes en la terminal (si lanzas `litechat` desde una).
macro_rules! log {
    ($($t:tt)*) => { eprintln!("[litechat] {}", format!($($t)*)) };
}
pub(crate) use log;

pub const APP_NAME: &str = "LiteChat";
/// Nombre del .desktop y "class" de la ventana en Hyprland.
pub const APP_ID: &str = "litechat";
const WHATSAPP_URL: &str = "https://web.whatsapp.com/";

/// Ícono 64x64 RGBA (pluma blanca en burbuja verde), el mismo de Windows.
pub const ICON_RGBA: &[u8] = include_bytes!("../../assets/icon64.rgba");
pub const ICON_SIZE: u32 = 64;
const ICON_PNG: &[u8] = include_bytes!("../../assets/litechat.png");

/// Atajos de teclado dentro de WhatsApp (Alt+↑/↓ = chat anterior/siguiente).
/// Vive en su propio archivo .js para leerlo y editarlo cómodo.
const ATAJOS_JS: &str = include_str!("../atajos.js");

/// Appearance panel: themes, startup animation, fonts (Alt+T or the palette
/// button in the side bar). Shared with Windows; see the top of the .js.
const APPEARANCE_JS: &str = include_str!("../appearance.js");

/// Solo en modo diagnóstico: cada 5 s manda a la terminal un resumen del
/// estado (sin texto de la página: nunca imprime chats ni mensajes) y, la
/// primera vez, lanza una notificación de prueba.
const DIAGNOSTICO_JS: &str = r#"(() => {
  // Sonido: cada vez que WhatsApp intenta reproducir algo, avisa si WebKit lo
  // dejó y si la ventana estaba visible. Solo el resultado, nunca el audio.
  // Si aquí dice OK y no oíste nada, el problema está fuera de LiteChat.
  const avisar = (m) => window.ipc.postMessage(
    `sonido: ${m} (página ${document.visibilityState}, foco=${document.hasFocus()})`);
  const play = HTMLMediaElement.prototype.play;
  HTMLMediaElement.prototype.play = function (...args) {
    const p = play.apply(this, args);
    const tipo = this.tagName.toLowerCase();
    Promise.resolve(p).then(
      () => avisar(`${tipo}.play() OK`),
      (e) => avisar(`${tipo}.play() FALLÓ: ${e.name}`));
    return p;
  };
  if (window.AudioBufferSourceNode) {
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...args) {
      avisar(`webaudio start (contexto ${this.context.state})`);
      return start.apply(this, args);
    };
  }

  // Llamadas: sigue cada conexión WebRTC paso a paso para ver dónde se
  // atora. Solo estados y tipos; nunca direcciones IP, claves ni audio.
  if (window.RTCPeerConnection) {
    const rtc = (m) => window.ipc.postMessage(`webrtc: ${m}`);
    const Original = window.RTCPeerConnection;
    let cuenta = 0;
    const lineas = (sdp) => (sdp || '').split('\n')
      .filter((l) => l.startsWith('m=')).map((l) => l.trim().split(' ').slice(0, 3).join(' ')).join(' | ');
    const tipo = (c) => {
      const p = (c || '').split(' ');
      const i = p.indexOf('typ');
      return i > 0 ? `${p[i + 1]}/${(p[2] || '').toLowerCase()}` : 'fin';
    };
    // Forma de una credencial ICE sin revelarla: largo y qué símbolos trae
    // fuera de los que permite el estándar (letras, dígitos, + y /).
    const forma = (sdp, clave) => {
      const m = (sdp || '').match(new RegExp(`a=${clave}:([^\\r\\n]+)`));
      if (!m) return `${clave}=ausente`;
      const raros = [...new Set(m[1].replace(/[A-Za-z0-9+/]/g, ''))].join('');
      return `${clave}(largo=${m[1].length}, símbolos_fuera_de_norma="${raros}")`;
    };
    const vigilar = (id, nombre, promesa) => {
      Promise.resolve(promesa).then(
        () => rtc(`#${id} ${nombre} OK`),
        (e) => rtc(`#${id} ${nombre} FALLÓ: ${e.name}: ${e.message}`));
      return promesa;
    };
    window.RTCPeerConnection = function (config, ...resto) {
      const id = ++cuenta;
      const servidores = ((config && config.iceServers) || []).flatMap((s) => [].concat(s.urls || s.url || []))
        .map((u) => u.split(':')[0] + (u.includes('transport=') ? '/' + u.split('transport=')[1] : ''));
      rtc(`#${id} nueva conexión: servidores=[${servidores.join(',')}] política=${(config && config.iceTransportPolicy) || 'all'}`);
      let pc;
      try { pc = new Original(config, ...resto); }
      catch (e) { rtc(`#${id} no se pudo crear: ${e.name}: ${e.message}`); throw e; }
      pc.addEventListener('signalingstatechange', () => rtc(`#${id} señalización=${pc.signalingState}`));
      pc.addEventListener('icegatheringstatechange', () => rtc(`#${id} recolección_ice=${pc.iceGatheringState}`));
      pc.addEventListener('iceconnectionstatechange', () => rtc(`#${id} ice=${pc.iceConnectionState}`));
      pc.addEventListener('connectionstatechange', () => rtc(`#${id} conexión=${pc.connectionState}`));
      pc.addEventListener('icecandidate', (e) => rtc(`#${id} candidato local ${e.candidate ? tipo(e.candidate.candidate) : 'fin'}`));
      pc.addEventListener('icecandidateerror', (e) => rtc(`#${id} error de candidato ${e.errorCode} ${e.errorText || ''}`));
      pc.addEventListener('track', (e) => rtc(`#${id} pista remota ${e.track.kind}`));
      const canal = (dc, quien) => {
        rtc(`#${id} canal de datos ${quien} "${dc.label}" estado=${dc.readyState}`);
        dc.addEventListener('open', () => rtc(`#${id} canal "${dc.label}" ABIERTO`));
        dc.addEventListener('close', () => rtc(`#${id} canal "${dc.label}" cerrado`));
        dc.addEventListener('error', (e) => rtc(`#${id} canal "${dc.label}" ERROR: ${e.error ? e.error.message : '?'}`));
      };
      pc.addEventListener('datachannel', (e) => canal(e.channel, 'remoto'));
      const envolver = (nombre, extra) => {
        const f = pc[nombre];
        if (typeof f !== 'function') return;
        pc[nombre] = function (...a) {
          let r;
          try { r = f.apply(pc, a); }
          catch (e) { rtc(`#${id} ${nombre} lanzó ${e.name}: ${e.message}`); throw e; }
          return extra ? extra(r, a) : r;
        };
      };
      envolver('createDataChannel', (dc) => { canal(dc, 'local'); return dc; });
      envolver('addTrack', (r, a) => { rtc(`#${id} addTrack ${a[0] && a[0].kind}`); return r; });
      envolver('addTransceiver', (r, a) => { rtc(`#${id} addTransceiver ${typeof a[0] === 'string' ? a[0] : a[0] && a[0].kind}`); return r; });
      envolver('createOffer', (p) => { Promise.resolve(p).then((d) => rtc(`#${id} oferta: ${lineas(d && d.sdp)}`), () => {}); return vigilar(id, 'createOffer', p); });
      envolver('createAnswer', (p) => { Promise.resolve(p).then((d) => rtc(`#${id} respuesta: ${lineas(d && d.sdp)}`), () => {}); return vigilar(id, 'createAnswer', p); });
      envolver('setLocalDescription', (p, a) => vigilar(id, `setLocalDescription(${a[0] ? a[0].type : 'implícita'})`, p));
      envolver('setRemoteDescription', (p, a) => { rtc(`#${id} descripción remota ${a[0] && a[0].type}: ${lineas(a[0] && a[0].sdp)} ${forma(a[0] && a[0].sdp, 'ice-ufrag')} ${forma(a[0] && a[0].sdp, 'ice-pwd')}`); return vigilar(id, 'setRemoteDescription', p); });
      envolver('addIceCandidate', (p, a) => vigilar(id, `addIceCandidate(${a[0] && a[0].candidate ? tipo(a[0].candidate) : 'fin'})`, p));
      envolver('close', (r) => { rtc(`#${id} cerrada`); return r; });
      return pc;
    };
    window.RTCPeerConnection.prototype = Original.prototype;
    Object.setPrototypeOf(window.RTCPeerConnection, Original);
  }

  let n = 0;
  const t = setInterval(() => {
    const perm = window.Notification ? Notification.permission : 'sin-api';
    const qr = !!document.querySelector('canvas');
    const sesion = !!document.querySelector('#pane-side');
    window.ipc.postMessage(`título="${document.title}" qr=${qr} sesión_iniciada=${sesion} permiso_notificaciones=${perm}`);
    if (n === 0) {
      // Lo que WhatsApp exige para llamadas (ver WAWebVoipGatingUtils).
      const hay = (x) => typeof window[x] !== 'undefined';
      window.ipc.postMessage(`llamadas: SharedArrayBuffer=${hay('SharedArrayBuffer')} Atomics=${hay('Atomics')} RTCPeerConnection=${hay('RTCPeerConnection')} crossOriginIsolated=${window.crossOriginIsolated} contexto_seguro=${window.isSecureContext} agente="${navigator.userAgent}"`);
    }
    if (n === 0 && perm === 'granted') {
      new Notification('LiteChat', { body: 'Prueba: las notificaciones funcionan' });
    }
    if (++n >= 6) clearInterval(t);
  }, 5000);
})();"#;

enum Evento {
    Titulo(String),
    Orden(Orden),
    Menu(MenuId),
}

struct Opciones {
    orden: Orden,
    oculto: bool,
}

fn ayuda() {
    println!(
        "LiteChat {} — cliente ligero de WhatsApp Web

Uso: litechat [opción]

  (sin opción)   abre LiteChat, o muestra la ventana si ya está abierto
  --oculto       arranca directo en la bandeja (para autoarranque)
  --alternar     muestra u oculta la ventana (ideal para un atajo de teclado)
  --ocultar      oculta la ventana
  --recargar     recarga WhatsApp Web
  --salir        cierra LiteChat por completo
  -h, --ayuda    esta ayuda
  -V, --version  versión

Atajos dentro de la ventana:
  Alt + ↓ / Alt + ↑   chat siguiente / anterior de la lista

Variables:
  LITECHAT_DIAGNOSTICO=1   imprime el estado (sesión, QR, permisos), cada
                           intento de sonar (y si funcionó) y manda una
                           notificación de prueba; no imprime tus chats
  LITECHAT_DEPURAR=1       activa el inspector web (clic derecho > Inspeccionar)
  LITECHAT_WEBKIT=/ruta    usa esa copia de WebKitGTK (con WebRTC, para llamadas);
                           LITECHAT_WEBKIT=0 fuerza el WebKit del sistema

Datos y sesión: {}",
        env!("CARGO_PKG_VERSION"),
        perfil().display()
    );
}

fn leer_opciones() -> Result<Opciones, String> {
    let mut op = Opciones { orden: Orden::Mostrar, oculto: false };
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--oculto" | "--hidden" => op.oculto = true,
            "--alternar" | "--toggle" => op.orden = Orden::Alternar,
            "--ocultar" => op.orden = Orden::Ocultar,
            "--recargar" => op.orden = Orden::Recargar,
            "--salir" | "--quit" => op.orden = Orden::Salir,
            "--mostrar" => op.orden = Orden::Mostrar,
            otro => return Err(otro.to_string()),
        }
    }
    Ok(op)
}

/// ~/.local/share/litechat (sesión de WhatsApp, caché, ícono de notificaciones).
fn perfil() -> PathBuf {
    glib::user_data_dir().join(APP_ID)
}

fn activado(var: &str) -> bool {
    std::env::var(var).is_ok_and(|v| !v.is_empty() && v != "0")
}

/// Variable que marca que ya se relanzó con el WebKit alterno (y cuál).
pub const WEBKIT_ACTIVO: &str = "LITECHAT_WEBKIT_ACTIVO";

/// Carpeta de un WebKitGTK compilado con WebRTC (para llamadas), si existe.
/// El WebKitGTK normal de las distros viene sin WebRTC; ver README.linux.md.
///   LITECHAT_WEBKIT=/ruta   usa esa copia      LITECHAT_WEBKIT=0   no usa ninguna
fn webkit_alterno() -> Option<PathBuf> {
    let candidatos: Vec<PathBuf> = match std::env::var("LITECHAT_WEBKIT") {
        Ok(v) if v == "0" || v.is_empty() => return None,
        Ok(v) => vec![PathBuf::from(v)],
        Err(_) => {
            let mut c = Vec::new();
            if let Some(casa) = std::env::var_os("HOME") {
                c.push(PathBuf::from(casa).join(".local/opt/webkitgtk-webrtc"));
            }
            c.push(PathBuf::from("/opt/litechat-webkit"));
            c
        }
    };
    candidatos
        .into_iter()
        .find(|d| d.join("lib/libwebkit2gtk-4.1.so.0").exists())
}

/// Las librerías se eligen al arrancar el proceso, así que para usar el WebKit
/// alterno LiteChat se relanza a sí mismo con LD_LIBRARY_PATH apuntando a él.
/// Si algo falla, sigue con el WebKit del sistema.
fn relanzar_con_webkit_alterno() {
    use std::os::unix::process::CommandExt;
    if std::env::var_os(WEBKIT_ACTIVO).is_some() {
        return; // ya estamos en el proceso relanzado
    }
    let Some(dir) = webkit_alterno() else { return };
    let Ok(yo) = std::env::current_exe() else { return };
    let mut rutas = vec![dir.join("lib")];
    if let Some(previas) = std::env::var_os("LD_LIBRARY_PATH") {
        rutas.extend(std::env::split_paths(&previas));
    }
    let Ok(ld) = std::env::join_paths(rutas) else { return };
    let mut orden = std::process::Command::new(yo);
    // Plugins de GStreamer propios de la copia (ver README.linux.md): el de
    // WebRTC parchado para aceptar las credenciales de WhatsApp. Van primero
    // y con registro aparte, para no alterar el GStreamer de otros programas.
    let plugins = dir.join("lib/gstreamer-1.0");
    if plugins.is_dir() {
        orden.env("GST_PLUGIN_PATH_1_0", &plugins);
        let cache = std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")));
        if let Some(cache) = cache {
            let cache = cache.join("litechat");
            let _ = std::fs::create_dir_all(&cache);
            orden.env("GST_REGISTRY_1_0", cache.join("gstreamer-registro.bin"));
        }
    }
    let error = orden
        .args(std::env::args_os().skip(1))
        .env("LD_LIBRARY_PATH", ld)
        .env(WEBKIT_ACTIVO, &dir)
        // WhatsApp exige SharedArrayBuffer para llamadas. WebKitGTK no lo
        // activa ni en páginas aisladas (crossOriginIsolated), como sí hace
        // Safari; se prende en el motor de JavaScript. Solo carga WhatsApp.
        .env("JSC_useSharedArrayBuffer", "1")
        .exec(); // solo regresa si falló
    log!("no pude usar el WebKit alterno de {} ({error}): sigo con el del sistema", dir.display());
}

pub fn main() -> i32 {
    relanzar_con_webkit_alterno();
    if let Some(a) = std::env::args().nth(1) {
        match a.as_str() {
            "-h" | "--ayuda" | "--help" => {
                ayuda();
                return 0;
            }
            "-V" | "--version" => {
                println!("litechat {}", env!("CARGO_PKG_VERSION"));
                return 0;
            }
            _ => {}
        }
    }
    let op = match leer_opciones() {
        Ok(op) => op,
        Err(malo) => {
            eprintln!("opción desconocida: {malo}  (usa --ayuda)");
            return 2;
        }
    };

    // Perfil privado (0700): ahí vive tu sesión de WhatsApp.
    let perfil = perfil();
    if let Err(e) = DirBuilder::new().recursive(true).mode(0o700).create(&perfil) {
        log!("no se pudo crear {}: {e}", perfil.display());
        return 1;
    }
    let socket = instancia::ruta_socket(&perfil);

    // ¿Ya hay un LiteChat corriendo? Le pasamos la orden y salimos.
    // (Con --oculto no hace nada: típico del autoarranque.)
    let orden_remota = if op.oculto { None } else { Some(op.orden) };
    match instancia::enviar(&socket, orden_remota.unwrap_or(Orden::Mostrar)) {
        Ok(true) => {
            log!("ya hay un LiteChat abierto: orden enviada");
            return 0;
        }
        Ok(false) => {}
        Err(e) => log!("no se pudo hablar con la otra instancia ({e}); arranco una nueva"),
    }
    match op.orden {
        Orden::Salir | Orden::Ocultar | Orden::Recargar if !op.oculto => {
            log!("LiteChat no está corriendo");
            return 1;
        }
        _ => {}
    }
    let _candado = match instancia::bloquear_perfil(&perfil) {
        Ok(c) => c,
        Err(e) => {
            log!("{e}");
            return 1;
        }
    };

    ejecutar(perfil, socket, op.oculto)
}

fn ejecutar(perfil: PathBuf, socket: PathBuf, oculto: bool) -> i32 {
    let diagnostico = activado("LITECHAT_DIAGNOSTICO");
    let depuracion = activado("LITECHAT_DEPURAR") || cfg!(debug_assertions);

    // Nombre del programa = "class" de la ventana en Wayland (Hyprland, waybar).
    glib::set_prgname(Some(APP_ID));
    glib::set_application_name(APP_NAME);

    let mut event_loop = EventLoopBuilder::<Evento>::with_user_event().build();

    // Órdenes de otras instancias -> bucle principal.
    let proxy = event_loop.create_proxy();
    if let Err(e) = instancia::escuchar(&socket, move |o| {
        let _ = proxy.send_event(Evento::Orden(o));
    }) {
        log!("sin socket de órdenes ({e}): una segunda instancia no podrá avisar a esta");
    }

    // Menú de la bandeja -> bucle principal.
    let proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        let _ = proxy.send_event(Evento::Menu(e.id));
    }));

    let window = match WindowBuilder::new()
        .with_title(APP_NAME)
        .with_visible(!oculto)
        .with_inner_size(LogicalSize::new(1100.0, 760.0))
        .with_min_inner_size(LogicalSize::new(480.0, 400.0))
        .with_window_icon(Icon::from_rgba(ICON_RGBA.to_vec(), ICON_SIZE, ICON_SIZE).ok())
        .build(&event_loop)
    {
        Ok(w) => w,
        Err(e) => {
            log!("no se pudo crear la ventana: {e}");
            return 1;
        }
    };
    let Some(contenedor) = window.default_vbox() else {
        log!("la ventana no tiene contenedor GTK");
        return 1;
    };

    // Ícono para las notificaciones (dunst lo muestra a la izquierda).
    let icono_notif = perfil.join("icono-notificacion.png");
    let _ = std::fs::write(&icono_notif, ICON_PNG);
    let proxy = event_loop.create_proxy();
    let notificador = notificaciones::Notificador::nuevo(&icono_notif, move || {
        let _ = proxy.send_event(Evento::Orden(Orden::Mostrar));
    });

    // Bandeja: solo si hay una barra que la muestre (p. ej. "tray" en waybar).
    let mut bandeja = if bandeja::hay_host() {
        let b = bandeja::Bandeja::crear();
        if b.is_some() {
            log!("ícono de bandeja listo: cerrar la ventana la manda a la bandeja");
        }
        b
    } else {
        log!("no hay bandeja del sistema (agrega \"tray\" a waybar): cerrar la ventana cierra LiteChat");
        None
    };
    if oculto && bandeja.is_none() {
        log!("--oculto sin bandeja: muestro la ventana para que no quede perdida");
        window.set_visible(true);
    }

    // Perfil persistente: el QR se escanea una sola vez.
    let mut contexto = WebContext::new(Some(perfil.clone()));
    let proxy_titulo = event_loop.create_proxy();
    let notif_descargas = notificador.clone();
    let mut constructor = WebViewBuilder::new_with_web_context(&mut contexto)
        .with_devtools(depuracion)
        .with_clipboard(true)
        // Deja sonar el aviso de mensaje nuevo de WhatsApp.
        .with_autoplay(true)
        .with_document_title_changed_handler(move |t| {
            let _ = proxy_titulo.send_event(Evento::Titulo(t));
        })
        .with_download_started_handler(|_url, destino| {
            log!("descargando en {}", destino.display());
            true
        })
        .with_download_completed_handler(move |_url, destino, ok| {
            let nombre = destino
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if ok {
                log!("descarga lista: {nombre}");
                notif_descargas.mostrar_simple("Descarga lista", &nombre);
            } else {
                log!("la descarga falló: {nombre}");
            }
        })
        .with_initialization_script_for_main_only(
            ATAJOS_JS.replace("__DIAGNOSTICO__", if diagnostico { "true" } else { "false" }),
            true,
        )
        .with_initialization_script_for_main_only(APPEARANCE_JS, true);
    if diagnostico {
        log!("MODO DIAGNÓSTICO: resumen del estado cada 5 s + notificación de prueba");
        constructor = constructor
            .with_initialization_script_for_main_only(DIAGNOSTICO_JS, true)
            .with_ipc_handler(|req| log!("diagnóstico: {}", req.body()));
    }
    let webview = match constructor.build_gtk(contenedor) {
        Ok(w) => w,
        Err(e) => {
            log!("no se pudo crear el WebView: {e}");
            return 1;
        }
    };

    let vista = webview.webview();
    web::configurar(&vista, depuracion);
    let n = notificador.clone();
    vista.connect_show_notification(move |_, notif| n.mostrar_web(notif));
    // Se carga hasta el final, ya con navegación y permisos configurados.
    vista.load_uri(WHATSAPP_URL);
    log!("abriendo {WHATSAPP_URL} (perfil: {})", perfil.display());

    let mut no_leidos = 0u32;
    let mut enfocada = !oculto;

    let codigo = event_loop.run_return(move |evento, _, flujo| {
        *flujo = ControlFlow::Wait;

        let mostrar = |w: &tao::window::Window| {
            w.set_visible(true);
            w.set_minimized(false);
            w.set_focus();
        };

        let mut orden = None;
        match evento {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                orden = Some(if bandeja.is_some() { Orden::Ocultar } else { Orden::Salir });
            }
            Event::WindowEvent { event: WindowEvent::Focused(f), .. } => enfocada = f,
            Event::UserEvent(Evento::Orden(o)) => orden = Some(o),
            Event::UserEvent(Evento::Menu(id)) => {
                orden = match bandeja.as_ref().and_then(|b| b.accion(&id)) {
                    Some(bandeja::Accion::Alternar) => Some(Orden::Alternar),
                    Some(bandeja::Accion::Recargar) => Some(Orden::Recargar),
                    Some(bandeja::Accion::Salir) => Some(Orden::Salir),
                    None => None,
                };
            }
            Event::UserEvent(Evento::Titulo(t)) => {
                // WhatsApp pone "(3) WhatsApp" cuando hay 3 chats sin leer.
                let n = no_leidos_de_titulo(&t);
                window.set_title(&if n > 0 { format!("({n}) {APP_NAME}") } else { APP_NAME.into() });
                if n != no_leidos {
                    if n > no_leidos && !enfocada && window.is_visible() {
                        window.request_user_attention(Some(UserAttentionType::Informational));
                    }
                    if let Some(b) = bandeja.as_mut() {
                        b.set_no_leidos(n);
                    }
                    no_leidos = n;
                }
            }
            _ => {}
        }

        match orden {
            Some(Orden::Mostrar) => mostrar(&window),
            Some(Orden::Ocultar) => {
                if bandeja.is_some() {
                    window.set_visible(false);
                } else {
                    log!("sin bandeja no oculto la ventana (no podrías recuperarla)");
                }
            }
            Some(Orden::Alternar) => {
                if window.is_visible() && enfocada && bandeja.is_some() {
                    window.set_visible(false);
                } else {
                    mostrar(&window);
                }
            }
            Some(Orden::Recargar) => {
                log!("recargando WhatsApp Web");
                vista.reload();
            }
            Some(Orden::Salir) => {
                log!("cerrando LiteChat");
                *flujo = ControlFlow::Exit;
            }
            None => {}
        }
    });

    let _ = std::fs::remove_file(&socket);
    codigo
}

/// "(3) WhatsApp" -> 3; cualquier otro título -> 0.
fn no_leidos_de_titulo(t: &str) -> u32 {
    t.strip_prefix('(')
        .and_then(|t| t.split(')').next())
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod pruebas {
    use super::{no_leidos_de_titulo, ATAJOS_JS};

    #[test]
    fn atajos_tiene_el_marcador_de_diagnostico() {
        // mod.rs lo reemplaza por true/false; si desaparece, el JS ni corre.
        assert_eq!(ATAJOS_JS.matches("__DIAGNOSTICO__").count(), 1);
    }

    #[test]
    fn titulos() {
        assert_eq!(no_leidos_de_titulo("(3) WhatsApp"), 3);
        assert_eq!(no_leidos_de_titulo("(120) WhatsApp"), 120);
        assert_eq!(no_leidos_de_titulo("WhatsApp"), 0);
        assert_eq!(no_leidos_de_titulo("(x) WhatsApp"), 0);
    }
}

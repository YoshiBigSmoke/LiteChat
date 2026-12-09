//! LiteChat for Linux: WhatsApp Web in a native window using WebKitGTK
//! (the web engine your system already ships) instead of a full browser.
//!
//! Parts:
//! - instancia.rs       single instance + commands (`litechat --toggle`)
//! - web.rs             WebKit navigation, permissions and context menu
//! - notificaciones.rs  native notifications over D-Bus
//! - bandeja.rs         tray icon with an unread dot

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

/// Messages on the terminal (if you launch `litechat` from one).
macro_rules! log {
    ($($t:tt)*) => { eprintln!("[litechat] {}", format!($($t)*)) };
}
pub(crate) use log;

pub const APP_NAME: &str = "LiteChat";
/// Name of the .desktop file and window "class" in Hyprland.
pub const APP_ID: &str = "litechat";
const WHATSAPP_URL: &str = "https://web.whatsapp.com/";

/// 64x64 RGBA icon (white feather on a green bubble), same as on Windows.
pub const ICON_RGBA: &[u8] = include_bytes!("../../assets/icon64.rgba");
pub const ICON_SIZE: u32 = 64;
const ICON_PNG: &[u8] = include_bytes!("../../assets/litechat.png");

/// Keyboard shortcuts inside WhatsApp (Alt+↑/↓ = previous/next chat).
/// Lives in its own .js file so it is easy to read and edit.
const ATAJOS_JS: &str = include_str!("../atajos.js");

/// Appearance panel: themes, startup animation, fonts (Alt+T or the palette
/// button in the side bar). Shared with Windows; see the top of the .js.
const APPEARANCE_JS: &str = include_str!("../appearance.js");

/// Diagnostics mode only: every 5 s it sends a state summary to the terminal
/// (no page text: it never prints chats or messages) and, the first time,
/// fires a test notification.
const DIAGNOSTICO_JS: &str = r#"(() => {
  // Sound: every time WhatsApp tries to play something, report whether WebKit
  // allowed it and whether the window was visible. Only the outcome, never the
  // audio. If this says OK and you heard nothing, the problem is outside LiteChat.
  const avisar = (m) => window.ipc.postMessage(
    `sound: ${m} (page ${document.visibilityState}, focus=${document.hasFocus()})`);
  const play = HTMLMediaElement.prototype.play;
  HTMLMediaElement.prototype.play = function (...args) {
    const p = play.apply(this, args);
    const tipo = this.tagName.toLowerCase();
    Promise.resolve(p).then(
      () => avisar(`${tipo}.play() OK`),
      (e) => avisar(`${tipo}.play() FAILED: ${e.name}`));
    return p;
  };
  if (window.AudioBufferSourceNode) {
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...args) {
      avisar(`webaudio start (context ${this.context.state})`);
      return start.apply(this, args);
    };
  }

  // Calls: follow each WebRTC connection step by step to see where it gets
  // stuck. Only states and types; never IP addresses, keys or audio.
  if (window.RTCPeerConnection) {
    const rtc = (m) => window.ipc.postMessage(`webrtc: ${m}`);
    const Original = window.RTCPeerConnection;
    let cuenta = 0;
    const lineas = (sdp) => (sdp || '').split('\n')
      .filter((l) => l.startsWith('m=')).map((l) => l.trim().split(' ').slice(0, 3).join(' ')).join(' | ');
    const tipo = (c) => {
      const p = (c || '').split(' ');
      const i = p.indexOf('typ');
      return i > 0 ? `${p[i + 1]}/${(p[2] || '').toLowerCase()}` : 'end';
    };
    // Shape of an ICE credential without revealing it: its length and which
    // symbols it has outside the ones the standard allows (letters, digits, + and /).
    const forma = (sdp, clave) => {
      const m = (sdp || '').match(new RegExp(`a=${clave}:([^\\r\\n]+)`));
      if (!m) return `${clave}=missing`;
      const raros = [...new Set(m[1].replace(/[A-Za-z0-9+/]/g, ''))].join('');
      return `${clave}(length=${m[1].length}, nonstandard_symbols="${raros}")`;
    };
    const vigilar = (id, nombre, promesa) => {
      Promise.resolve(promesa).then(
        () => rtc(`#${id} ${nombre} OK`),
        (e) => rtc(`#${id} ${nombre} FAILED: ${e.name}: ${e.message}`));
      return promesa;
    };
    window.RTCPeerConnection = function (config, ...resto) {
      const id = ++cuenta;
      const servidores = ((config && config.iceServers) || []).flatMap((s) => [].concat(s.urls || s.url || []))
        .map((u) => u.split(':')[0] + (u.includes('transport=') ? '/' + u.split('transport=')[1] : ''));
      rtc(`#${id} new connection: servers=[${servidores.join(',')}] policy=${(config && config.iceTransportPolicy) || 'all'}`);
      let pc;
      try { pc = new Original(config, ...resto); }
      catch (e) { rtc(`#${id} could not be created: ${e.name}: ${e.message}`); throw e; }
      pc.addEventListener('signalingstatechange', () => rtc(`#${id} signaling=${pc.signalingState}`));
      pc.addEventListener('icegatheringstatechange', () => rtc(`#${id} ice_gathering=${pc.iceGatheringState}`));
      pc.addEventListener('iceconnectionstatechange', () => rtc(`#${id} ice=${pc.iceConnectionState}`));
      pc.addEventListener('connectionstatechange', () => rtc(`#${id} connection=${pc.connectionState}`));
      pc.addEventListener('icecandidate', (e) => rtc(`#${id} local candidate ${e.candidate ? tipo(e.candidate.candidate) : 'end'}`));
      pc.addEventListener('icecandidateerror', (e) => rtc(`#${id} candidate error ${e.errorCode} ${e.errorText || ''}`));
      pc.addEventListener('track', (e) => rtc(`#${id} remote track ${e.track.kind}`));
      const canal = (dc, quien) => {
        rtc(`#${id} ${quien} data channel "${dc.label}" state=${dc.readyState}`);
        dc.addEventListener('open', () => rtc(`#${id} channel "${dc.label}" OPEN`));
        dc.addEventListener('close', () => rtc(`#${id} channel "${dc.label}" closed`));
        dc.addEventListener('error', (e) => rtc(`#${id} channel "${dc.label}" ERROR: ${e.error ? e.error.message : '?'}`));
      };
      pc.addEventListener('datachannel', (e) => canal(e.channel, 'remote'));
      const envolver = (nombre, extra) => {
        const f = pc[nombre];
        if (typeof f !== 'function') return;
        pc[nombre] = function (...a) {
          let r;
          try { r = f.apply(pc, a); }
          catch (e) { rtc(`#${id} ${nombre} threw ${e.name}: ${e.message}`); throw e; }
          return extra ? extra(r, a) : r;
        };
      };
      envolver('createDataChannel', (dc) => { canal(dc, 'local'); return dc; });
      envolver('addTrack', (r, a) => { rtc(`#${id} addTrack ${a[0] && a[0].kind}`); return r; });
      envolver('addTransceiver', (r, a) => { rtc(`#${id} addTransceiver ${typeof a[0] === 'string' ? a[0] : a[0] && a[0].kind}`); return r; });
      envolver('createOffer', (p) => { Promise.resolve(p).then((d) => rtc(`#${id} offer: ${lineas(d && d.sdp)}`), () => {}); return vigilar(id, 'createOffer', p); });
      envolver('createAnswer', (p) => { Promise.resolve(p).then((d) => rtc(`#${id} answer: ${lineas(d && d.sdp)}`), () => {}); return vigilar(id, 'createAnswer', p); });
      envolver('setLocalDescription', (p, a) => vigilar(id, `setLocalDescription(${a[0] ? a[0].type : 'implicit'})`, p));
      envolver('setRemoteDescription', (p, a) => { rtc(`#${id} remote description ${a[0] && a[0].type}: ${lineas(a[0] && a[0].sdp)} ${forma(a[0] && a[0].sdp, 'ice-ufrag')} ${forma(a[0] && a[0].sdp, 'ice-pwd')}`); return vigilar(id, 'setRemoteDescription', p); });
      envolver('addIceCandidate', (p, a) => vigilar(id, `addIceCandidate(${a[0] && a[0].candidate ? tipo(a[0].candidate) : 'end'})`, p));
      envolver('close', (r) => { rtc(`#${id} closed`); return r; });
      return pc;
    };
    window.RTCPeerConnection.prototype = Original.prototype;
    Object.setPrototypeOf(window.RTCPeerConnection, Original);
  }

  let n = 0;
  const t = setInterval(() => {
    const perm = window.Notification ? Notification.permission : 'no-api';
    const qr = !!document.querySelector('canvas');
    const sesion = !!document.querySelector('#pane-side');
    window.ipc.postMessage(`title="${document.title}" qr=${qr} logged_in=${sesion} notification_permission=${perm}`);
    if (n === 0) {
      // What WhatsApp requires for calls (see WAWebVoipGatingUtils).
      const hay = (x) => typeof window[x] !== 'undefined';
      window.ipc.postMessage(`calls: SharedArrayBuffer=${hay('SharedArrayBuffer')} Atomics=${hay('Atomics')} RTCPeerConnection=${hay('RTCPeerConnection')} crossOriginIsolated=${window.crossOriginIsolated} secure_context=${window.isSecureContext} user_agent="${navigator.userAgent}"`);
    }
    if (n === 0 && perm === 'granted') {
      new Notification('LiteChat', { body: 'Test: notifications work' });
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
        "LiteChat {} — lightweight WhatsApp Web client

Usage: litechat [option]

  (no option)    open LiteChat, or show the window if it is already running
  --hidden       start straight in the tray (for autostart)
  --toggle       show or hide the window (ideal for a keyboard shortcut)
  --hide         hide the window
  --reload       reload WhatsApp Web
  --quit         quit LiteChat completely
  -h, --help     this help
  -V, --version  version

Shortcuts inside the window:
  Alt + ↓ / Alt + ↑   next / previous chat in the list

Environment variables:
  LITECHAT_DIAGNOSTICS=1   print the state (session, QR, permissions), every
                           attempt to play a sound (and whether it worked) and
                           send a test notification; never prints your chats
  LITECHAT_DEBUG=1         enable the web inspector (right click > Inspect)
  LITECHAT_WEBKIT=/path    use that copy of WebKitGTK (with WebRTC, for calls);
                           LITECHAT_WEBKIT=0 forces the system WebKit

Data and session: {}",
        env!("CARGO_PKG_VERSION"),
        perfil().display()
    );
}

fn leer_opciones() -> Result<Opciones, String> {
    let mut op = Opciones { orden: Orden::Mostrar, oculto: false };
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            // English flags are the documented ones; the Spanish originals stay
            // as silent aliases so existing shortcuts and autostart entries keep working.
            "--hidden" | "--oculto" => op.oculto = true,
            "--toggle" | "--alternar" => op.orden = Orden::Alternar,
            "--hide" | "--ocultar" => op.orden = Orden::Ocultar,
            "--reload" | "--recargar" => op.orden = Orden::Recargar,
            "--quit" | "--salir" => op.orden = Orden::Salir,
            // Undocumented: the default action ("show"), spelled out.
            "--mostrar" => op.orden = Orden::Mostrar,
            otro => return Err(otro.to_string()),
        }
    }
    Ok(op)
}

/// ~/.local/share/litechat (WhatsApp session, cache, notification icon).
fn perfil() -> PathBuf {
    glib::user_data_dir().join(APP_ID)
}

fn activado(var: &str) -> bool {
    std::env::var(var).is_ok_and(|v| !v.is_empty() && v != "0")
}

/// Variable marking that we already re-executed with the alternate WebKit (and which one).
pub const WEBKIT_ACTIVO: &str = "LITECHAT_WEBKIT_ACTIVO";

/// Directory of a WebKitGTK built with WebRTC (for calls), if there is one.
/// The stock WebKitGTK in distros ships without WebRTC; see README.linux.md.
///   LITECHAT_WEBKIT=/path   use that copy      LITECHAT_WEBKIT=0   use none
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

/// Libraries are picked when the process starts, so to use the alternate
/// WebKit LiteChat re-executes itself with LD_LIBRARY_PATH pointing at it.
/// If anything fails, it carries on with the system WebKit.
fn relanzar_con_webkit_alterno() {
    use std::os::unix::process::CommandExt;
    if std::env::var_os(WEBKIT_ACTIVO).is_some() {
        return; // we are already the re-executed process
    }
    let Some(dir) = webkit_alterno() else { return };
    let Ok(yo) = std::env::current_exe() else { return };
    let mut rutas = vec![dir.join("lib")];
    if let Some(previas) = std::env::var_os("LD_LIBRARY_PATH") {
        rutas.extend(std::env::split_paths(&previas));
    }
    let Ok(ld) = std::env::join_paths(rutas) else { return };
    let mut orden = std::process::Command::new(yo);
    // GStreamer plugins bundled with that copy (see README.linux.md): the
    // WebRTC one, patched to accept WhatsApp's credentials. They go first and
    // use a separate registry, so other programs' GStreamer is left untouched.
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
        // WhatsApp requires SharedArrayBuffer for calls. WebKitGTK does not
        // enable it even on isolated pages (crossOriginIsolated), unlike
        // Safari; it is switched on in the JavaScript engine. Only WhatsApp is loaded.
        .env("JSC_useSharedArrayBuffer", "1")
        .exec(); // only returns if it failed
    log!("could not use the alternate WebKit at {} ({error}): falling back to the system one", dir.display());
}

pub fn main() -> i32 {
    relanzar_con_webkit_alterno();
    if let Some(a) = std::env::args().nth(1) {
        match a.as_str() {
            "-h" | "--help" | "--ayuda" => {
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
            eprintln!("unknown option: {malo}  (try --help)");
            return 2;
        }
    };

    // Private profile (0700): this is where your WhatsApp session lives.
    let perfil = perfil();
    if let Err(e) = DirBuilder::new().recursive(true).mode(0o700).create(&perfil) {
        log!("could not create {}: {e}", perfil.display());
        return 1;
    }
    let socket = instancia::ruta_socket(&perfil);

    // Is a LiteChat already running? Hand it the command and exit.
    // (With --hidden it does nothing: the usual autostart case.)
    let orden_remota = if op.oculto { None } else { Some(op.orden) };
    match instancia::enviar(&socket, orden_remota.unwrap_or(Orden::Mostrar)) {
        Ok(true) => {
            log!("LiteChat is already running: command sent");
            return 0;
        }
        Ok(false) => {}
        Err(e) => log!("could not talk to the other instance ({e}); starting a new one"),
    }
    match op.orden {
        Orden::Salir | Orden::Ocultar | Orden::Recargar if !op.oculto => {
            log!("LiteChat is not running");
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
    // English names are the documented ones; the Spanish originals are aliases.
    let diagnostico = activado("LITECHAT_DIAGNOSTICS") || activado("LITECHAT_DIAGNOSTICO");
    let depuracion =
        activado("LITECHAT_DEBUG") || activado("LITECHAT_DEPURAR") || cfg!(debug_assertions);

    // Program name = window "class" on Wayland (Hyprland, waybar).
    glib::set_prgname(Some(APP_ID));
    glib::set_application_name(APP_NAME);

    let mut event_loop = EventLoopBuilder::<Evento>::with_user_event().build();

    // Commands from other instances -> main loop.
    let proxy = event_loop.create_proxy();
    if let Err(e) = instancia::escuchar(&socket, move |o| {
        let _ = proxy.send_event(Evento::Orden(o));
    }) {
        log!("no command socket ({e}): a second instance will not be able to reach this one");
    }

    // Tray menu -> main loop.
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
            log!("could not create the window: {e}");
            return 1;
        }
    };
    let Some(contenedor) = window.default_vbox() else {
        log!("the window has no GTK container");
        return 1;
    };

    // Icon for notifications (dunst shows it on the left).
    let icono_notif = perfil.join("icono-notificacion.png");
    let _ = std::fs::write(&icono_notif, ICON_PNG);
    let proxy = event_loop.create_proxy();
    let notificador = notificaciones::Notificador::nuevo(&icono_notif, move || {
        let _ = proxy.send_event(Evento::Orden(Orden::Mostrar));
    });

    // Tray: only if a bar is there to show it (e.g. "tray" in waybar).
    let mut bandeja = if bandeja::hay_host() {
        let b = bandeja::Bandeja::crear();
        if b.is_some() {
            log!("tray icon ready: closing the window sends it to the tray");
        }
        b
    } else {
        log!("no system tray (add \"tray\" to waybar): closing the window quits LiteChat");
        None
    };
    if oculto && bandeja.is_none() {
        log!("--hidden without a tray: showing the window so it does not get lost");
        window.set_visible(true);
    }

    // Persistent profile: the QR code is scanned only once.
    let mut contexto = WebContext::new(Some(perfil.clone()));
    let proxy_titulo = event_loop.create_proxy();
    let notif_descargas = notificador.clone();
    let mut constructor = WebViewBuilder::new_with_web_context(&mut contexto)
        .with_devtools(depuracion)
        .with_clipboard(true)
        // Lets WhatsApp's new-message sound play.
        .with_autoplay(true)
        .with_document_title_changed_handler(move |t| {
            let _ = proxy_titulo.send_event(Evento::Titulo(t));
        })
        .with_download_started_handler(|_url, destino| {
            log!("downloading to {}", destino.display());
            true
        })
        .with_download_completed_handler(move |_url, destino, ok| {
            let nombre = destino
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if ok {
                log!("download finished: {nombre}");
                notif_descargas.mostrar_simple("Download finished", &nombre);
            } else {
                log!("download failed: {nombre}");
            }
        })
        .with_initialization_script_for_main_only(
            ATAJOS_JS.replace("__DIAGNOSTICO__", if diagnostico { "true" } else { "false" }),
            true,
        )
        .with_initialization_script_for_main_only(APPEARANCE_JS, true);
    if diagnostico {
        log!("DIAGNOSTICS MODE: state summary every 5 s + test notification");
        constructor = constructor
            .with_initialization_script_for_main_only(DIAGNOSTICO_JS, true)
            .with_ipc_handler(|req| log!("diagnostics: {}", req.body()));
    }
    let webview = match constructor.build_gtk(contenedor) {
        Ok(w) => w,
        Err(e) => {
            log!("could not create the WebView: {e}");
            return 1;
        }
    };

    let vista = webview.webview();
    web::configurar(&vista, depuracion);
    let n = notificador.clone();
    vista.connect_show_notification(move |_, notif| n.mostrar_web(notif));
    // Loaded last, once navigation and permissions are set up.
    vista.load_uri(WHATSAPP_URL);
    log!("opening {WHATSAPP_URL} (profile: {})", perfil.display());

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
                // WhatsApp sets "(3) WhatsApp" when 3 chats are unread.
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
                    log!("no tray, so the window is not hidden (you could not get it back)");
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
                log!("reloading WhatsApp Web");
                vista.reload();
            }
            Some(Orden::Salir) => {
                log!("quitting LiteChat");
                *flujo = ControlFlow::Exit;
            }
            None => {}
        }
    });

    let _ = std::fs::remove_file(&socket);
    codigo
}

/// "(3) WhatsApp" -> 3; any other title -> 0.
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
        // mod.rs replaces it with true/false; if it goes missing, the JS will not even run.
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

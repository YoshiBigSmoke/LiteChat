//! Ajustes de WebKitGTK: navegación, permisos, menú contextual.
//! Equivale a platform.rs (permisos y menú) + is_internal() de Windows.

use std::cell::Cell;
use std::time::{Duration, Instant};

use gtk::gio;
use gtk::prelude::*;
use webkit2gtk::{
    ContextMenuAction, ContextMenuExt, ContextMenuItemExt, NavigationPolicyDecision,
    NavigationPolicyDecisionExt, NotificationPermissionRequest, PermissionRequestExt,
    PolicyDecisionExt, PolicyDecisionType, SecurityOrigin, SettingsExt, URIRequestExt,
    UserMediaPermissionRequest,
    UserMediaPermissionRequestExt, WebContextExt, WebProcessTerminationReason, WebView,
    WebViewExt,
};

use super::log;

/// Host de una URL ("https://web.whatsapp.com/x" -> "web.whatsapp.com").
fn host(url: &str) -> &str {
    url.split("://")
        .nth(1)
        .and_then(|resto| resto.split(['/', '?', '#']).next())
        .map(|h| h.rsplit('@').next().unwrap_or(h)) // quita usuario:clave@
        .map(|h| h.split(':').next().unwrap_or(h)) // quita :puerto
        .unwrap_or("")
}

/// Dominios que se quedan dentro de la app; todo lo demás va al navegador.
/// (Misma lista que is_internal() en la versión de Windows.)
pub fn es_interna(url: &str) -> bool {
    if url.starts_with("about:") || url.starts_with("blob:") || url.starts_with("data:") {
        return true;
    }
    if !url.starts_with("https://") {
        return false;
    }
    let h = host(url);
    h == "whatsapp.com" || h.ends_with(".whatsapp.com") || h.ends_with(".whatsapp.net")
}

/// ¿La vista está mostrando WhatsApp Web? (para conceder permisos)
fn es_whatsapp(vista: &WebView) -> bool {
    vista
        .uri()
        .is_some_and(|u| u.starts_with("https://") && host(&u) == "web.whatsapp.com")
}

/// Abre enlaces externos en tu navegador predeterminado (xdg-open).
fn abrir_fuera(url: &str) {
    if !(url.starts_with("https://") || url.starts_with("http://") || url.starts_with("mailto:")) {
        log!("enlace con esquema no permitido, ignorado");
        return;
    }
    log!("abriendo enlace externo en el navegador: {}", host(url));
    if let Err(e) = gio::AppInfo::launch_default_for_uri(url, None::<&gio::AppLaunchContext>) {
        log!("no se pudo abrir el enlace: {e}");
    }
}

pub fn configurar(vista: &WebView, depuracion: bool) {
    if let Some(ajustes) = WebViewExt::settings(vista) {
        // Llamadas y notas de voz.
        ajustes.set_enable_webrtc(true);
        ajustes.set_enable_media_stream(true);
        // WhatsApp abre la pantalla de la llamada (colgar, silenciar) en una
        // ventana propia, y lo hace un momento después del clic; sin esto
        // WebKit la bloquea como "popup". ventanas_de_llamada() sigue
        // dejando pasar solo las de WhatsApp.
        ajustes.set_javascript_can_open_windows_automatically(true);
        // Caché de "atrás/adelante": inútil en una app de una sola página.
        ajustes.set_enable_page_cache(false);
        ajustes.set_enable_developer_extras(depuracion);
        // Con el WebKit alterno no se cambia el user agent: WebKit ya se
        // presenta a whatsapp.com como Safari, y WhatsApp admite llamadas ahí.
        // LITECHAT_USER_AGENT queda solo para experimentar.
        if let Ok(agente) = std::env::var("LITECHAT_USER_AGENT") {
            if !agente.trim().is_empty() {
                log!("user agent personalizado (LITECHAT_USER_AGENT)");
                ajustes.set_user_agent(Some(agente.trim()));
            }
        }
        if let Some(dir) = std::env::var_os(super::WEBKIT_ACTIVO) {
            log!("WebKit alterno con WebRTC: {}", dir.to_string_lossy());
        }
    }

    if let Some(contexto) = vista.context() {
        // Ortografía (necesita diccionarios: hunspell-es_mx, hunspell-en_us).
        contexto.set_spell_checking_enabled(true);
        contexto.set_spell_checking_languages(&["es_MX", "es_ES", "en_US"]);

        // Notificaciones ya concedidas a WhatsApp desde el arranque (como en
        // Windows): si no, WhatsApp solo avisa tras darle clic a su banner.
        // Se aplica ahora y cada vez que WebKit lance un proceso web nuevo.
        let conceder = |c: &webkit2gtk::WebContext| {
            let origen = SecurityOrigin::new("https", "web.whatsapp.com", 0);
            c.initialize_notification_permissions(&[&origen], &[]);
        };
        contexto.connect_initialize_notification_permissions(conceder);
        conceder(&contexto);
    }

    politica_de_navegacion(vista);
    permisos(vista, None);
    menu_contextual(vista, depuracion);
    ventanas_de_llamada(vista, depuracion);
    recuperar_si_se_cae(vista);
}

/// WhatsApp abre las llamadas de voz/video en una ventana propia
/// (window.open, a veces en blanco y la llena por script). Se permite solo si
/// la pide WhatsApp y apunta a WhatsApp; cualquier otra cosa va al navegador.
/// Equivale al with_new_window_req_handler de la versión de Windows (v0.2.2).
fn ventanas_de_llamada(vista: &WebView, depuracion: bool) {
    vista.connect_create(move |abridor, accion| {
        let url = accion
            .request()
            .and_then(|r| r.uri())
            .map(|u| u.to_string())
            .unwrap_or_default();
        if !es_whatsapp(abridor) || !(url.is_empty() || es_interna(&url)) {
            log!("ventana nueva rechazada (no es de WhatsApp): {}", host(&url));
            if accion.is_user_gesture() && !url.is_empty() {
                abrir_fuera(&url);
            }
            return None; // sin ventana nueva
        }
        log!("WhatsApp abrió una ventana propia (llamada)");

        // Vista "relacionada": comparte sesión y proceso con la principal.
        let nueva = WebView::with_related_view(abridor);
        if let Some(ajustes) = WebViewExt::settings(abridor) {
            nueva.set_settings(&ajustes);
        }
        politica_de_navegacion(&nueva);
        permisos(&nueva, Some(abridor.clone()));
        menu_contextual(&nueva, depuracion);
        // A propósito sin connect_create: una llamada no puede abrir más ventanas.

        let ventana = gtk::Window::new(gtk::WindowType::Toplevel);
        ventana.set_title("LiteChat");
        ventana.set_default_size(480, 720);
        ventana.add(&nueva);
        let v = ventana.clone();
        nueva.connect_ready_to_show(move |_| v.show_all());
        let v = ventana.clone();
        nueva.connect_close(move |_| v.close()); // window.close() al colgar
        Some(nueva.upcast())
    });
}

/// Si el proceso web de WebKit se cae (pasa a veces con videos o descargas),
/// la ventana se queda congelada o en blanco. Se recarga sola WhatsApp Web;
/// como mucho una vez cada 15 s para no entrar en un ciclo de caídas.
fn recuperar_si_se_cae(vista: &WebView) {
    let ultima = Cell::new(None::<Instant>);
    vista.connect_web_process_terminated(move |vista, razon| {
        let motivo = match razon {
            WebProcessTerminationReason::Crashed => "se cayó",
            WebProcessTerminationReason::ExceededMemoryLimit => "pasó el límite de memoria",
            WebProcessTerminationReason::TerminatedByApi => "lo cerró la app",
            _ => "motivo desconocido",
        };
        let reciente = ultima.get().is_some_and(|t| t.elapsed() < Duration::from_secs(15));
        if reciente {
            log!("el proceso web terminó otra vez ({motivo}): no recargo (usa litechat --recargar)");
            return;
        }
        log!("el proceso web terminó ({motivo}): recargando WhatsApp Web");
        ultima.set(Some(Instant::now()));
        vista.reload();
    });
}

/// Solo WhatsApp se carga dentro; los enlaces externos se abren afuera.
/// Únicamente si los abriste tú (clic): una página no puede lanzar pestañas sola.
fn politica_de_navegacion(vista: &WebView) {
    vista.connect_decide_policy(|_, decision, tipo| {
        if !matches!(
            tipo,
            PolicyDecisionType::NavigationAction | PolicyDecisionType::NewWindowAction
        ) {
            return false; // respuestas/descargas: comportamiento normal
        }
        let Some(accion) = decision
            .downcast_ref::<NavigationPolicyDecision>()
            .and_then(|d| d.navigation_action())
        else {
            return false;
        };
        let Some(url) = accion.request().and_then(|r| r.uri()) else { return false };

        if tipo == PolicyDecisionType::NavigationAction && es_interna(&url) {
            return false; // se carga normal dentro de la app
        }
        // Ventana nueva (target=_blank) o dominio externo: nunca dentro.
        decision.ignore();
        if accion.is_user_gesture() {
            abrir_fuera(&url);
        } else if tipo == PolicyDecisionType::NavigationAction {
            log!("navegación bloqueada (sin clic del usuario) hacia {}", host(&url));
        }
        true
    });
}

/// Notificaciones, micrófono y cámara: solo para web.whatsapp.com
/// (igual que la versión de Windows). Compartir pantalla y todo lo demás: no.
/// `abridor`: en una ventana de llamada, la vista que la abrió; mientras la
/// ventana sigue en blanco (about:blank) cuenta el origen de quien la abrió.
fn permisos(vista: &WebView, abridor: Option<WebView>) {
    vista.connect_permission_request(move |vista, solicitud| {
        let en_blanco = vista.uri().is_none_or(|u| u.is_empty() || u == "about:blank");
        let de_whatsapp =
            es_whatsapp(vista) || (en_blanco && abridor.as_ref().is_some_and(es_whatsapp));

        if solicitud.is::<NotificationPermissionRequest>() {
            if de_whatsapp {
                log!("permiso de notificaciones: concedido");
                solicitud.allow();
            } else {
                solicitud.deny();
            }
            return true;
        }

        if let Some(media) = solicitud.downcast_ref::<UserMediaPermissionRequest>() {
            // La API de Rust no expone este chequeo; se llama directo a la de C.
            let pantalla = unsafe {
                webkit2gtk::ffi::webkit_user_media_permission_is_for_display_device(
                    media.as_ptr(),
                ) != 0
            };
            let audio = media.is_for_audio_device();
            let video = media.is_for_video_device();
            if de_whatsapp && !pantalla && (audio || video) {
                log!(
                    "permiso de {}: concedido",
                    match (audio, video) {
                        (true, true) => "micrófono y cámara",
                        (true, false) => "micrófono",
                        _ => "cámara",
                    }
                );
                solicitud.allow();
            } else {
                log!("permiso de medios denegado (pantalla={pantalla})");
                solicitud.deny();
            }
            return true;
        }

        // Ubicación, bloqueo de puntero, DRM, etc.: no hacen falta.
        log!("permiso '{}' denegado", solicitud.type_().name());
        solicitud.deny();
        true
    });
}

/// Quita del clic derecho lo que es de navegador (atrás, recargar, abrir en
/// ventana nueva...). Copiar, pegar y ortografía se quedan.
fn menu_contextual(vista: &WebView, depuracion: bool) {
    vista.connect_context_menu(move |_, menu, _, _| {
        for item in menu.items() {
            let quitar = matches!(
                item.stock_action(),
                ContextMenuAction::GoBack
                    | ContextMenuAction::GoForward
                    | ContextMenuAction::Stop
                    | ContextMenuAction::Reload
                    | ContextMenuAction::OpenLink
                    | ContextMenuAction::OpenLinkInNewWindow
                    | ContextMenuAction::DownloadLinkToDisk
                    | ContextMenuAction::OpenImageInNewWindow
                    | ContextMenuAction::OpenFrameInNewWindow
                    | ContextMenuAction::OpenVideoInNewWindow
                    | ContextMenuAction::OpenAudioInNewWindow
            ) || (!depuracion && item.stock_action() == ContextMenuAction::InspectElement);
            if quitar {
                menu.remove(&item);
            }
        }
        // Separadores sobrantes al inicio, al final o repetidos.
        let mut previo_sep = true;
        let items = menu.items();
        for (i, item) in items.iter().enumerate() {
            let es_sep = item.is_separator();
            if es_sep && (previo_sep || i + 1 == items.len()) {
                menu.remove(item);
                continue;
            }
            previo_sep = es_sep;
        }
        false // mostrar el menú (ya limpio)
    });
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn dominios_internos() {
        assert!(es_interna("https://web.whatsapp.com/"));
        assert!(es_interna("https://static.whatsapp.net/rsrc.php"));
        assert!(es_interna("https://whatsapp.com/"));
        assert!(es_interna("blob:https://web.whatsapp.com/abc"));
        assert!(es_interna("about:blank"));
    }

    #[test]
    fn dominios_externos_y_trampas() {
        assert!(!es_interna("https://google.com/"));
        assert!(!es_interna("http://web.whatsapp.com/")); // sin TLS
        assert!(!es_interna("https://whatsapp.com.evil.io/"));
        assert!(!es_interna("https://evilwhatsapp.com/"));
        assert!(!es_interna("https://web.whatsapp.com@evil.io/"));
        assert!(!es_interna("https://evil.io/?u=web.whatsapp.com"));
        assert!(!es_interna("javascript:alert(1)"));
        assert!(!es_interna("file:///etc/passwd"));
    }

    #[test]
    fn host_quita_puerto_y_usuario() {
        assert_eq!(host("https://web.whatsapp.com:443/x"), "web.whatsapp.com");
        assert_eq!(host("https://a:b@web.whatsapp.com/"), "web.whatsapp.com");
    }
}

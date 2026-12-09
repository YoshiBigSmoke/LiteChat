//! WebKitGTK settings: navigation, permissions, context menu.
//! Equivalent to platform.rs (permissions and menu) + is_internal() on Windows.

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

/// Host of a URL ("https://web.whatsapp.com/x" -> "web.whatsapp.com").
fn host(url: &str) -> &str {
    url.split("://")
        .nth(1)
        .and_then(|resto| resto.split(['/', '?', '#']).next())
        .map(|h| h.rsplit('@').next().unwrap_or(h)) // strip user:password@
        .map(|h| h.split(':').next().unwrap_or(h)) // strip :port
        .unwrap_or("")
}

/// Domains that stay inside the app; everything else goes to the browser.
/// (Same list as is_internal() in the Windows version.)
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

/// Is the view showing WhatsApp Web? (used to grant permissions)
fn es_whatsapp(vista: &WebView) -> bool {
    vista
        .uri()
        .is_some_and(|u| u.starts_with("https://") && host(&u) == "web.whatsapp.com")
}

/// Opens external links in your default browser (xdg-open).
fn abrir_fuera(url: &str) {
    if !(url.starts_with("https://") || url.starts_with("http://") || url.starts_with("mailto:")) {
        log!("link with a disallowed scheme, ignored");
        return;
    }
    log!("opening external link in the browser: {}", host(url));
    if let Err(e) = gio::AppInfo::launch_default_for_uri(url, None::<&gio::AppLaunchContext>) {
        log!("could not open the link: {e}");
    }
}

pub fn configurar(vista: &WebView, depuracion: bool) {
    if let Some(ajustes) = WebViewExt::settings(vista) {
        // Calls and voice notes.
        ajustes.set_enable_webrtc(true);
        ajustes.set_enable_media_stream(true);
        // WhatsApp opens the call screen (hang up, mute) in its own window,
        // and does so a moment after the click; without this WebKit blocks
        // it as a "popup". ventanas_de_llamada() still only lets
        // WhatsApp's own windows through.
        ajustes.set_javascript_can_open_windows_automatically(true);
        // Back/forward cache: useless in a single-page app.
        ajustes.set_enable_page_cache(false);
        ajustes.set_enable_developer_extras(depuracion);
        // With the alternate WebKit the user agent is left alone: WebKit already
        // presents itself to whatsapp.com as Safari, and WhatsApp allows calls there.
        // LITECHAT_USER_AGENT is only there for experimenting.
        if let Ok(agente) = std::env::var("LITECHAT_USER_AGENT") {
            if !agente.trim().is_empty() {
                log!("custom user agent (LITECHAT_USER_AGENT)");
                ajustes.set_user_agent(Some(agente.trim()));
            }
        }
        if let Some(dir) = std::env::var_os(super::WEBKIT_ACTIVO) {
            log!("alternate WebKit with WebRTC: {}", dir.to_string_lossy());
        }
    }

    if let Some(contexto) = vista.context() {
        // Spell checking (needs dictionaries: hunspell-es_mx, hunspell-en_us).
        contexto.set_spell_checking_enabled(true);
        contexto.set_spell_checking_languages(&["es_MX", "es_ES", "en_US"]);

        // Notifications are granted to WhatsApp from startup (as on Windows):
        // otherwise WhatsApp only notifies after you click its banner.
        // Applied now and every time WebKit spawns a new web process.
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

/// WhatsApp opens voice/video calls in a window of its own (window.open,
/// sometimes blank and then filled in by script). It is allowed only if
/// WhatsApp asks for it and it points to WhatsApp; anything else goes to the browser.
/// Equivalent to with_new_window_req_handler in the Windows version (v0.2.2).
fn ventanas_de_llamada(vista: &WebView, depuracion: bool) {
    vista.connect_create(move |abridor, accion| {
        let url = accion
            .request()
            .and_then(|r| r.uri())
            .map(|u| u.to_string())
            .unwrap_or_default();
        if !es_whatsapp(abridor) || !(url.is_empty() || es_interna(&url)) {
            log!("new window rejected (not from WhatsApp): {}", host(&url));
            if accion.is_user_gesture() && !url.is_empty() {
                abrir_fuera(&url);
            }
            return None; // no new window
        }
        log!("WhatsApp opened a window of its own (call)");

        // "Related" view: shares session and process with the main one.
        let nueva = WebView::with_related_view(abridor);
        if let Some(ajustes) = WebViewExt::settings(abridor) {
            nueva.set_settings(&ajustes);
        }
        politica_de_navegacion(&nueva);
        permisos(&nueva, Some(abridor.clone()));
        menu_contextual(&nueva, depuracion);
        // No connect_create on purpose: a call cannot open more windows.

        let ventana = gtk::Window::new(gtk::WindowType::Toplevel);
        ventana.set_title("LiteChat");
        ventana.set_default_size(480, 720);
        ventana.add(&nueva);
        let v = ventana.clone();
        nueva.connect_ready_to_show(move |_| v.show_all());
        let v = ventana.clone();
        nueva.connect_close(move |_| v.close()); // window.close() on hang up
        Some(nueva.upcast())
    });
}

/// If WebKit's web process dies (it happens now and then with videos or
/// downloads), the window is left frozen or blank. WhatsApp Web is reloaded
/// automatically; at most once every 15 s to avoid a crash loop.
fn recuperar_si_se_cae(vista: &WebView) {
    let ultima = Cell::new(None::<Instant>);
    vista.connect_web_process_terminated(move |vista, razon| {
        let motivo = match razon {
            WebProcessTerminationReason::Crashed => "crashed",
            WebProcessTerminationReason::ExceededMemoryLimit => "exceeded the memory limit",
            WebProcessTerminationReason::TerminatedByApi => "terminated by the app",
            _ => "unknown reason",
        };
        let reciente = ultima.get().is_some_and(|t| t.elapsed() < Duration::from_secs(15));
        if reciente {
            log!("the web process ended again ({motivo}): not reloading (use litechat --reload)");
            return;
        }
        log!("the web process ended ({motivo}): reloading WhatsApp Web");
        ultima.set(Some(Instant::now()));
        vista.reload();
    });
}

/// Only WhatsApp loads inside; external links open outside.
/// And only if you opened them (click): a page cannot launch tabs by itself.
fn politica_de_navegacion(vista: &WebView) {
    vista.connect_decide_policy(|_, decision, tipo| {
        if !matches!(
            tipo,
            PolicyDecisionType::NavigationAction | PolicyDecisionType::NewWindowAction
        ) {
            return false; // responses/downloads: default behaviour
        }
        let Some(accion) = decision
            .downcast_ref::<NavigationPolicyDecision>()
            .and_then(|d| d.navigation_action())
        else {
            return false;
        };
        let Some(url) = accion.request().and_then(|r| r.uri()) else { return false };

        if tipo == PolicyDecisionType::NavigationAction && es_interna(&url) {
            return false; // loads normally inside the app
        }
        // New window (target=_blank) or external domain: never inside.
        decision.ignore();
        if accion.is_user_gesture() {
            abrir_fuera(&url);
        } else if tipo == PolicyDecisionType::NavigationAction {
            log!("navigation blocked (no user click) to {}", host(&url));
        }
        true
    });
}

/// Notifications, microphone and camera: only for web.whatsapp.com
/// (same as the Windows version). Screen sharing and everything else: no.
/// `abridor`: in a call window, the view that opened it; while the window is
/// still blank (about:blank) the opener's origin is the one that counts.
fn permisos(vista: &WebView, abridor: Option<WebView>) {
    vista.connect_permission_request(move |vista, solicitud| {
        let en_blanco = vista.uri().is_none_or(|u| u.is_empty() || u == "about:blank");
        let de_whatsapp =
            es_whatsapp(vista) || (en_blanco && abridor.as_ref().is_some_and(es_whatsapp));

        if solicitud.is::<NotificationPermissionRequest>() {
            if de_whatsapp {
                log!("notification permission: granted");
                solicitud.allow();
            } else {
                solicitud.deny();
            }
            return true;
        }

        if let Some(media) = solicitud.downcast_ref::<UserMediaPermissionRequest>() {
            // The Rust API does not expose this check; call the C one directly.
            let pantalla = unsafe {
                webkit2gtk::ffi::webkit_user_media_permission_is_for_display_device(
                    media.as_ptr(),
                ) != 0
            };
            let audio = media.is_for_audio_device();
            let video = media.is_for_video_device();
            if de_whatsapp && !pantalla && (audio || video) {
                log!(
                    "{} permission: granted",
                    match (audio, video) {
                        (true, true) => "microphone and camera",
                        (true, false) => "microphone",
                        _ => "camera",
                    }
                );
                solicitud.allow();
            } else {
                log!("media permission denied (screen={pantalla})");
                solicitud.deny();
            }
            return true;
        }

        // Location, pointer lock, DRM, etc.: not needed.
        log!("permission '{}' denied", solicitud.type_().name());
        solicitud.deny();
        true
    });
}

/// Removes browser-only entries from the right-click menu (back, reload,
/// open in new window...). Copy, paste and spell checking stay.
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
        // Leftover separators at the start, at the end, or repeated.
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
        false // show the (now cleaned up) menu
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
        assert!(!es_interna("http://web.whatsapp.com/")); // no TLS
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

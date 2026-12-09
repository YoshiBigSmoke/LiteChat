//! Native desktop notifications (dunst, mako, etc.).
//!
//! WhatsApp Web asks to show a notification -> WebKitGTK delivers it here
//! -> we send it over D-Bus to org.freedesktop.Notifications.
//! Equivalent to toast.rs on Windows:
//! - click ("default" action) -> the window is shown and WhatsApp opens that chat;
//! - when you read the chat, WhatsApp closes the notification and we remove it here.
//!
//! For privacy, the log never prints message contents.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use gtk::gio;
use gtk::glib::{self, ToVariant, Variant};
use webkit2gtk::{Notification, NotificationExt};

use super::{APP_ID, APP_NAME, log};

const DESTINO: &str = "org.freedesktop.Notifications";
const RUTA: &str = "/org/freedesktop/Notifications";

pub struct Notificador {
    bus: Option<gio::DBusConnection>,
    icono: String,
    /// WhatsApp notifications currently on screen, by D-Bus id.
    activas: Rc<RefCell<HashMap<u32, Notification>>>,
}

impl Notificador {
    /// `al_clic` runs on the UI thread when the user clicks.
    pub fn nuevo(icono: &Path, al_clic: impl Fn() + 'static) -> Rc<Self> {
        let activas: Rc<RefCell<HashMap<u32, Notification>>> = Rc::default();
        let bus = match gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>) {
            Ok(bus) => Some(bus),
            Err(e) => {
                log!("no D-Bus session bus, notifications will fall back to WebKit's own: {e}");
                None
            }
        };

        if let Some(bus) = &bus {
            // Click on the notification.
            let mapa = activas.clone();
            bus.signal_subscribe(
                Some(DESTINO),
                Some(DESTINO),
                Some("ActionInvoked"),
                Some(RUTA),
                None,
                gio::DBusSignalFlags::NONE,
                move |_, _, _, _, _, params| {
                    let Some((id, _accion)) = params.get::<(u32, String)>() else { return };
                    let notif = mapa.borrow_mut().remove(&id);
                    if let Some(notif) = notif {
                        log!("click on notification #{id}: opening the chat");
                        al_clic();
                        notif.clicked();
                    }
                },
            );
            // The user dismissed it or it expired: no need to keep it any longer.
            let mapa = activas.clone();
            bus.signal_subscribe(
                Some(DESTINO),
                Some(DESTINO),
                Some("NotificationClosed"),
                Some(RUTA),
                None,
                gio::DBusSignalFlags::NONE,
                move |_, _, _, _, _, params| {
                    if let Some((id, _razon)) = params.get::<(u32, u32)>() {
                        mapa.borrow_mut().remove(&id);
                    }
                },
            );
        }

        Rc::new(Self { bus, icono: icono.to_string_lossy().into_owned(), activas })
    }

    /// Shows a WhatsApp Web notification. Returns `false` if it could not
    /// (WebKit then uses its own mechanism).
    pub fn mostrar_web(&self, notif: &Notification) -> bool {
        let Some(bus) = self.bus.clone() else { return false };
        let titulo = notif.title().map(|t| t.to_string()).unwrap_or_default();
        let cuerpo = notif.body().map(|b| b.to_string()).unwrap_or_default();

        let activas = self.activas.clone();
        let notif = notif.clone();
        let bus_cerrar = bus.clone();
        self.notify(&bus, &titulo, &cuerpo, true, move |id| {
            log!("notification #{id} shown");
            // If WhatsApp closes it (you read the chat), we take it off the screen.
            notif.connect_closed(move |_| cerrar(&bus_cerrar, id));
            activas.borrow_mut().insert(id, notif);
        });
        true
    }

    /// LiteChat's own notification (for example, a finished download).
    pub fn mostrar_simple(&self, titulo: &str, cuerpo: &str) {
        if let Some(bus) = &self.bus {
            self.notify(bus, titulo, cuerpo, false, |_| {});
        }
    }

    fn notify(
        &self,
        bus: &gio::DBusConnection,
        titulo: &str,
        cuerpo: &str,
        con_accion: bool,
        al_mostrar: impl FnOnce(u32) + 'static,
    ) {
        // The body accepts markup (<b>, <a>...). We escape it so a message
        // from a contact cannot inject markup into the notification.
        let cuerpo = glib::markup_escape_text(cuerpo).to_string();
        let acciones: Vec<String> = if con_accion {
            vec!["default".into(), "Open".into()]
        } else {
            vec![]
        };
        let mut pistas: HashMap<String, Variant> = HashMap::new();
        pistas.insert("desktop-entry".into(), APP_ID.to_variant());
        pistas.insert("category".into(), "im.received".to_variant());
        let params = (
            APP_NAME,
            0u32,
            self.icono.as_str(),
            titulo,
            cuerpo.as_str(),
            acciones,
            pistas,
            -1i32,
        )
            .to_variant();

        bus.call(
            Some(DESTINO),
            RUTA,
            DESTINO,
            "Notify",
            Some(&params),
            Some(glib::VariantTy::new("(u)").unwrap()),
            gio::DBusCallFlags::NONE,
            5000,
            None::<&gio::Cancellable>,
            move |res| match res.map(|v| v.get::<(u32,)>()) {
                Ok(Some((id,))) => al_mostrar(id),
                Ok(None) => log!("unexpected reply from the notification service"),
                Err(e) => log!("could not show the notification: {e}"),
            },
        );
    }
}

fn cerrar(bus: &gio::DBusConnection, id: u32) {
    bus.call(
        Some(DESTINO),
        RUTA,
        DESTINO,
        "CloseNotification",
        Some(&(id,).to_variant()),
        None,
        gio::DBusCallFlags::NONE,
        5000,
        None::<&gio::Cancellable>,
        |_| {},
    );
}

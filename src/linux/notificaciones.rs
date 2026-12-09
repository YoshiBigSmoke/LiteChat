//! Notificaciones nativas de escritorio (dunst, mako, etc.).
//!
//! WhatsApp Web pide mostrar una notificación -> WebKitGTK la entrega aquí
//! -> la mandamos por D-Bus a org.freedesktop.Notifications.
//! Equivale al toast.rs de Windows:
//! - clic (acción "default") -> se muestra la ventana y WhatsApp abre ese chat;
//! - cuando lees el chat, WhatsApp cierra la notificación y aquí la quitamos.
//!
//! Por privacidad, el log nunca imprime el contenido de los mensajes.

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
    /// Notificaciones de WhatsApp en pantalla, por id de D-Bus.
    activas: Rc<RefCell<HashMap<u32, Notification>>>,
}

impl Notificador {
    /// `al_clic` se ejecuta en el hilo de la UI cuando el usuario hace clic.
    pub fn nuevo(icono: &Path, al_clic: impl Fn() + 'static) -> Rc<Self> {
        let activas: Rc<RefCell<HashMap<u32, Notification>>> = Rc::default();
        let bus = match gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>) {
            Ok(bus) => Some(bus),
            Err(e) => {
                log!("sin bus D-Bus de sesión, las notificaciones usarán el modo de WebKit: {e}");
                None
            }
        };

        if let Some(bus) = &bus {
            // Clic en la notificación.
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
                        log!("clic en notificación #{id}: abriendo el chat");
                        al_clic();
                        notif.clicked();
                    }
                },
            );
            // El usuario la descartó o expiró: ya no hace falta guardarla.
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

    /// Muestra una notificación de WhatsApp Web. Devuelve `false` si no se
    /// pudo (entonces WebKit usa su propio mecanismo).
    pub fn mostrar_web(&self, notif: &Notification) -> bool {
        let Some(bus) = self.bus.clone() else { return false };
        let titulo = notif.title().map(|t| t.to_string()).unwrap_or_default();
        let cuerpo = notif.body().map(|b| b.to_string()).unwrap_or_default();

        let activas = self.activas.clone();
        let notif = notif.clone();
        let bus_cerrar = bus.clone();
        self.notify(&bus, &titulo, &cuerpo, true, move |id| {
            log!("notificación #{id} mostrada");
            // Si WhatsApp la cierra (leíste el chat), la quitamos de la pantalla.
            notif.connect_closed(move |_| cerrar(&bus_cerrar, id));
            activas.borrow_mut().insert(id, notif);
        });
        true
    }

    /// Notificación propia de LiteChat (por ejemplo, descarga terminada).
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
        // El cuerpo admite marcado (<b>, <a>...). Lo escapamos para que un
        // mensaje de un contacto no pueda inyectar marcado en la notificación.
        let cuerpo = glib::markup_escape_text(cuerpo).to_string();
        let acciones: Vec<String> = if con_accion {
            vec!["default".into(), "Abrir".into()]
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
                Ok(None) => log!("respuesta inesperada del servicio de notificaciones"),
                Err(e) => log!("no se pudo mostrar la notificación: {e}"),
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

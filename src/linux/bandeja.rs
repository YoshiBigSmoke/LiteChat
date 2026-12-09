//! Ícono en la bandeja del sistema (StatusNotifierItem: waybar, KDE, etc.).
//!
//! En Linux, AppIndicator no avisa de clics sobre el ícono: todo va por el
//! menú (clic izquierdo o derecho lo abre, según tu barra).

use gtk::gio;
use gtk::glib;
use tray_icon::menu::{Menu, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use super::{APP_NAME, ICON_RGBA, ICON_SIZE, log};

pub enum Accion {
    Alternar,
    Recargar,
    Salir,
}

pub struct Bandeja {
    icono: TrayIcon,
    id_alternar: MenuId,
    id_recargar: MenuId,
    id_salir: MenuId,
    no_leidos: u32,
}

/// ¿Hay una barra escuchando íconos de bandeja? Sin ella, el ícono no se
/// vería y ocultar la ventana la dejaría "perdida".
pub fn hay_host() -> bool {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>) else {
        return false;
    };
    bus.call_sync(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "NameHasOwner",
        Some(&glib::ToVariant::to_variant(&("org.kde.StatusNotifierWatcher",))),
        Some(glib::VariantTy::new("(b)").unwrap()),
        gio::DBusCallFlags::NONE,
        2000,
        None::<&gio::Cancellable>,
    )
    .ok()
    .and_then(|v| v.get::<(bool,)>())
    .is_some_and(|(hay,)| hay)
}

impl Bandeja {
    pub fn crear() -> Option<Self> {
        let menu = Menu::new();
        let alternar = MenuItem::new(format!("Mostrar / ocultar {APP_NAME}"), true, None);
        let recargar = MenuItem::new("Recargar", true, None);
        let salir = MenuItem::new("Salir", true, None);
        menu.append_items(&[&alternar, &recargar, &PredefinedMenuItem::separator(), &salir])
            .ok()?;

        let icono = TrayIconBuilder::new()
            .with_tooltip(APP_NAME)
            .with_title(APP_NAME)
            .with_icon(icono_con_punto(0)?)
            .with_menu(Box::new(menu))
            .build()
            .map_err(|e| log!("no se pudo crear el ícono de bandeja: {e}"))
            .ok()?;

        Some(Self {
            icono,
            id_alternar: alternar.id().clone(),
            id_recargar: recargar.id().clone(),
            id_salir: salir.id().clone(),
            no_leidos: 0,
        })
    }

    pub fn accion(&self, id: &MenuId) -> Option<Accion> {
        if *id == self.id_alternar {
            Some(Accion::Alternar)
        } else if *id == self.id_recargar {
            Some(Accion::Recargar)
        } else if *id == self.id_salir {
            Some(Accion::Salir)
        } else {
            None
        }
    }

    /// Punto rojo en el ícono mientras haya chats sin leer.
    pub fn set_no_leidos(&mut self, n: u32) {
        if (n > 0) == (self.no_leidos > 0) {
            self.no_leidos = n;
            return; // el ícono no cambia (solo cambia el número)
        }
        self.no_leidos = n;
        if let Some(icono) = icono_con_punto(n) {
            let _ = self.icono.set_icon(Some(icono));
        }
    }
}

fn icono_con_punto(no_leidos: u32) -> Option<Icon> {
    let mut px = ICON_RGBA.to_vec();
    if no_leidos > 0 {
        let s = ICON_SIZE as f32;
        punto_rojo(&mut px, ICON_SIZE, s * 0.78, s * 0.22, s * 0.22);
    }
    Icon::from_rgba(px, ICON_SIZE, ICON_SIZE).ok()
}

/// Círculo rojo con borde suavizado, mezclado sobre el ícono (RGBA).
fn punto_rojo(px: &mut [u8], tam: u32, cx: f32, cy: f32, r: f32) {
    const ROJO: [f32; 3] = [229.0, 57.0, 53.0];
    for y in 0..tam {
        for x in 0..tam {
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let a = (r + 0.5 - d).clamp(0.0, 1.0);
            if a <= 0.0 {
                continue;
            }
            let i = ((y * tam + x) * 4) as usize;
            let base_a = px[i + 3] as f32 / 255.0;
            let out_a = a + base_a * (1.0 - a);
            for c in 0..3 {
                let dst = px[i + c] as f32;
                px[i + c] = ((ROJO[c] * a + dst * base_a * (1.0 - a)) / out_a.max(1e-6)) as u8;
            }
            px[i + 3] = (out_a * 255.0) as u8;
        }
    }
}

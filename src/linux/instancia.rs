//! Instancia única + órdenes desde la terminal.
//!
//! La primera instancia abre un socket Unix en $XDG_RUNTIME_DIR (carpeta
//! privada del usuario, 0700). Si lanzas `litechat` otra vez, la nueva
//! instancia se conecta, manda una orden ("mostrar", "alternar"...) y sale.
//! Así un atajo de Hyprland puede hacer `litechat --alternar`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::log;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orden {
    Mostrar,
    Ocultar,
    Alternar,
    Recargar,
    Salir,
}

impl Orden {
    fn texto(self) -> &'static str {
        match self {
            Orden::Mostrar => "mostrar",
            Orden::Ocultar => "ocultar",
            Orden::Alternar => "alternar",
            Orden::Recargar => "recargar",
            Orden::Salir => "salir",
        }
    }

    fn desde_texto(s: &str) -> Option<Self> {
        Some(match s.trim() {
            "mostrar" => Orden::Mostrar,
            "ocultar" => Orden::Ocultar,
            "alternar" => Orden::Alternar,
            "recargar" => Orden::Recargar,
            "salir" => Orden::Salir,
            _ => return None,
        })
    }
}

/// Socket en $XDG_RUNTIME_DIR; si no existe, dentro del perfil (también 0700).
/// Nunca en /tmp: ahí otro usuario podría adelantarse a crearlo.
pub fn ruta_socket(perfil: &Path) -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir).join("litechat.sock"),
        _ => perfil.join("litechat.sock"),
    }
}

/// Intenta mandar la orden a una instancia que ya está corriendo.
/// Ok(true) = había una y la recibió; Ok(false) = no hay ninguna corriendo.
pub fn enviar(socket: &Path, orden: Orden) -> io::Result<bool> {
    match UnixStream::connect(socket) {
        Ok(mut s) => {
            s.set_write_timeout(Some(Duration::from_secs(2)))?;
            writeln!(s, "{}", orden.texto())?;
            Ok(true)
        }
        // No existe el socket o quedó huérfano (la app se cerró de golpe).
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            Ok(false)
        }
        Err(e) => Err(e),
    }
}

/// Candado sobre el perfil: evita que dos WebKit abran la misma sesión
/// (por ejemplo si dos instancias arrancan al mismo tiempo).
/// Hay que mantener vivo el `File` mientras corra la app.
pub fn bloquear_perfil(perfil: &Path) -> io::Result<File> {
    let candado = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(perfil.join("perfil.lock"))?;
    candado
        .try_lock()
        .map_err(|_| io::Error::other("el perfil ya está en uso por otra instancia de LiteChat"))?;
    Ok(candado)
}

/// Abre el socket y atiende órdenes en un hilo aparte.
/// `al_recibir` se llama desde ese hilo: debe reenviar al hilo de la UI.
pub fn escuchar(socket: &Path, al_recibir: impl Fn(Orden) + Send + 'static) -> io::Result<()> {
    // Si quedó un socket huérfano de una ejecución anterior, se borra
    // (ya sabemos que nadie respondió en él y tenemos el candado del perfil).
    let _ = fs::remove_file(socket);
    let oyente = UnixListener::bind(socket)?;
    fs::set_permissions(socket, fs::Permissions::from_mode(0o600))?;
    log!("socket de órdenes listo en {}", socket.display());

    std::thread::spawn(move || {
        for conexion in oyente.incoming() {
            let Ok(conexion) = conexion else { continue };
            let _ = conexion.set_read_timeout(Some(Duration::from_secs(2)));
            let mut linea = String::new();
            if BufReader::new(conexion).read_line(&mut linea).is_ok() {
                match Orden::desde_texto(&linea) {
                    Some(orden) => al_recibir(orden),
                    None => log!("orden desconocida ignorada: {:?}", linea.trim()),
                }
            }
        }
    });
    Ok(())
}

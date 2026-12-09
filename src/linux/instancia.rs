//! Single instance + commands from the terminal.
//!
//! The first instance opens a Unix socket in $XDG_RUNTIME_DIR (the user's
//! private directory, 0700). If you launch `litechat` again, the new instance
//! connects, sends a command ("show", "toggle"...) and exits.
//! That is how a Hyprland keybind can run `litechat --toggle`.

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
    // Wire words sent over the socket. They stay in Spanish on purpose: they
    // are the protocol, and a newly installed binary must still be able to
    // command an older instance that is running (`litechat --quit` on upgrade).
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

/// Socket in $XDG_RUNTIME_DIR; if that is missing, inside the profile (also 0700).
/// Never in /tmp: another user could get there first and create it.
///
/// Under Flatpak every run sees its own $XDG_RUNTIME_DIR; the only thing they
/// share is the app/<id> subdirectory, so the socket goes there.
pub fn ruta_socket(perfil: &Path) -> PathBuf {
    let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()) else {
        return perfil.join("litechat.sock");
    };
    let dir = PathBuf::from(dir);
    if let Some(id) = std::env::var_os("FLATPAK_ID").filter(|i| !i.is_empty()) {
        let compartida = dir.join("app").join(id);
        if compartida.is_dir() {
            return compartida.join("litechat.sock");
        }
    }
    dir.join("litechat.sock")
}

/// Tries to send the command to an instance that is already running.
/// Ok(true) = there was one and it got it; Ok(false) = none is running.
pub fn enviar(socket: &Path, orden: Orden) -> io::Result<bool> {
    match UnixStream::connect(socket) {
        Ok(mut s) => {
            s.set_write_timeout(Some(Duration::from_secs(2)))?;
            writeln!(s, "{}", orden.texto())?;
            Ok(true)
        }
        // The socket does not exist or is stale (the app died abruptly).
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

/// Lock on the profile: keeps two WebKits from opening the same session
/// (for example if two instances start at the same time).
/// The `File` must be kept alive for as long as the app runs.
pub fn bloquear_perfil(perfil: &Path) -> io::Result<File> {
    let candado = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(perfil.join("perfil.lock"))?;
    candado
        .try_lock()
        .map_err(|_| io::Error::other("the profile is already in use by another LiteChat instance"))?;
    Ok(candado)
}

/// Opens the socket and serves commands on a separate thread.
/// `al_recibir` is called from that thread: it must forward to the UI thread.
pub fn escuchar(socket: &Path, al_recibir: impl Fn(Orden) + Send + 'static) -> io::Result<()> {
    // If a stale socket was left behind by a previous run, remove it
    // (we already know nobody answered on it and we hold the profile lock).
    let _ = fs::remove_file(socket);
    let oyente = UnixListener::bind(socket)?;
    fs::set_permissions(socket, fs::Permissions::from_mode(0o600))?;
    log!("command socket ready at {}", socket.display());

    std::thread::spawn(move || {
        for conexion in oyente.incoming() {
            let Ok(conexion) = conexion else { continue };
            let _ = conexion.set_read_timeout(Some(Duration::from_secs(2)));
            let mut linea = String::new();
            if BufReader::new(conexion).read_line(&mut linea).is_ok() {
                match Orden::desde_texto(&linea) {
                    Some(orden) => al_recibir(orden),
                    None => log!("unknown command ignored: {:?}", linea.trim()),
                }
            }
        }
    });
    Ok(())
}

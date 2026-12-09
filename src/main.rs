// LiteChat: cliente ligero de escritorio para WhatsApp Web.
// Windows usa WebView2 (código original en windows_app.rs);
// Linux usa WebKitGTK (port en linux/).
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod platform;
#[cfg(windows)]
mod toast;
#[cfg(windows)]
mod windows_app;

#[cfg(target_os = "linux")]
mod linux;

#[cfg(windows)]
fn main() -> wry::Result<()> {
    windows_app::main()
}

#[cfg(target_os = "linux")]
fn main() {
    std::process::exit(linux::main());
}

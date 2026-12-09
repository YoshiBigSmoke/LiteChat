// LiteChat: lightweight desktop client for WhatsApp Web.
// Windows uses WebView2 (original code in windows_app.rs);
// Linux uses WebKitGTK (port in linux/).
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

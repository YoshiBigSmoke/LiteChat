<p align="center">
  <img src="assets/litechat.png" width="112" alt="LiteChat icon">
</p>

<h1 align="center">LiteChat</h1>

<p align="center">
  A featherweight desktop client for WhatsApp Web, for <b>Linux</b> and <b>Windows</b>.<br>
  Written in Rust. About 1 MB on disk. Themes, animations and keyboard shortcuts included.
</p>

<p align="center">
  <a href="#install-on-linux">Install on Linux</a> ·
  <a href="#install-on-windows">Install on Windows</a> ·
  <a href="#make-it-yours">Themes</a> ·
  <a href="#features">Features</a>
</p>

<p align="center">
  <img src="docs/litechat.gif" width="820" alt="LiteChat starting up, messages arriving, switching chats, then the appearance panel changing themes and accent colours">
</p>

<p align="center"><sub>Recorded with sample chats on a demo page (<a href="docs/demo.html"><code>docs/demo.html</code></a>) running LiteChat's real appearance code.</sub></p>

---

LiteChat opens the **official WhatsApp Web** in a small native window. Instead of bundling a whole browser, it uses the web engine your system already has: **WebKitGTK** on Linux and **WebView2** on Windows. You sign in with a **QR code**, once, exactly like in the regular app.

This is a fork of [Casellus/LiteChat](https://github.com/Casellus/LiteChat), which is Windows-only. The fork adds the Linux version (including working voice calls), keyboard shortcuts and the appearance panel.

## Why

| | WhatsApp for Windows | LiteChat |
|---|---|---|
| Disk space | ~292 MB | **~1 MB** |
| RAM with chats open* | ~1,150–1,690 MB | **~600 MB** |

\* Measured on Windows by the original author, on the same PC and account, with chats already synced. The first login uses more memory for a few minutes while the chat history downloads.

- **Light**: one small binary and no bundled browser.
- **Private**: it only shows `web.whatsapp.com`. Microphone, camera and notifications are granted to WhatsApp and to nothing else. Links to other sites open in your own browser.
- **Yours**: pick a theme, an accent colour and a startup animation without touching a config file.

## Make it yours

Click the palette icon in WhatsApp's side bar, or press <kbd>Alt</kbd> + <kbd>T</kbd>.

<p align="center">
  <img src="docs/litechat-themes.png" width="860" alt="The Everforest, Dracula, Neon and Sakura themes, with the appearance panel open">
</p>

| | |
|---|---|
| **Themes** | WhatsApp (untouched), Midnight, Everforest, Nord, Dracula, Neon, Black, Sakura and Latte |
| **Accent colour** | The theme's own, or one of seven others. Unread badges and buttons follow it |
| **Startup animation** | Feather, Ripple, Curtain, or none |
| **Open chat highlight** | An accent bar and a soft tint mark the chat you are in |
| **Fonts** | Default, System, Rounded, Serif or Mono |
| **Animations** | Short and light: new messages, opening a chat, hover. One switch turns them all off |
| **Privacy mode** | Chats stay hidden until you point at them. Handy when someone is looking at your screen |

How it works: WhatsApp Web paints itself with CSS colour variables, and a theme only overrides those variables. No page markup is changed and no chat is ever read. Animations use `transform` and `opacity` only, last under a third of a second, and nothing runs while the app is idle. It is all in one file, [`src/appearance.js`](src/appearance.js), and your choices are stored locally in the LiteChat profile.

## Features

- **QR code login with a persistent session**: you scan the code only once.
- **Keyboard shortcuts**: <kbd>Alt</kbd> + <kbd>↓</kbd> / <kbd>Alt</kbd> + <kbd>↑</kbd> or <kbd>Ctrl</kbd> + <kbd>Tab</kbd> / <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>Tab</kbd> open the next / previous chat; <kbd>Alt</kbd> + <kbd>1</kbd> goes back to the first chat; <kbd>Alt</kbd> + <kbd>T</kbd> opens the appearance panel.
- **Native notifications**: Windows toasts on Windows; your notification daemon (dunst, mako, GNOME, KDE) on Linux. Clicking one opens LiteChat.
- **Voice and video calls** and voice messages. On Linux, calls need an extra one-time step: see [Calls on Linux](#calls-on-linux).
- **Tray icon** with a red dot for unread chats; closing the window hides it there and messages keep arriving.
- **Unread count** in the window title, for example `(3) LiteChat`.
- **Single instance**: launching LiteChat again just shows the existing window.
- **Clean right-click menu**: browser-only entries such as Back and Reload are removed. Copy, paste and spell check stay.
- Drag and drop files into chats.
- External links open in your default browser.

Windows only: taskbar badge and flashing, start with Windows, remembered window position, automatic low-memory mode while hidden.

## Install on Linux

LiteChat is built from source; it takes a couple of minutes.

**1. Install the requirements**

| Distro | Command |
|---|---|
| Arch | `sudo pacman -S --needed rust webkit2gtk-4.1 gtk3 libayatana-appindicator` |
| Debian / Ubuntu | `sudo apt install cargo libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev` |
| Fedora | `sudo dnf install cargo webkit2gtk4.1-devel gtk3-devel libayatana-appindicator-gtk3-devel` |

Rust 1.85 or newer is needed. If your distro ships an older one, install it from [rustup.rs](https://rustup.rs). LiteChat is developed and tested on Arch; the other package lists are the usual names for the same libraries.

**2. Build and install** (no `sudo`; everything goes under `~/.local`)

```bash
git clone https://github.com/YoshiBigSmoke/LiteChat.git
cd LiteChat
scripts/install-linux.sh
```

**3. Open it**

Launch **LiteChat** from your app menu, or run `litechat`. Scan the QR code with your phone (WhatsApp → Linked devices → Link a device). The session is kept in `~/.local/share/litechat`.

Good to know:

- The tray icon needs a bar that shows tray icons (in waybar, the `"tray"` module). Without one, closing the window quits LiteChat instead of hiding it.
- `litechat --help` lists the command-line options (show/hide for a keyboard shortcut, start hidden, reload, quit).
- To uninstall: `scripts/uninstall-linux.sh`. Add `--delete-data` to also remove the session.

More detail in [README.linux.md](README.linux.md).

### Calls on Linux

The WebKitGTK that distros ship is built without WebRTC, so WhatsApp greys out the call buttons. LiteChat can use a WebKitGTK built with WebRTC plus a patched GStreamer plugin, kept in their own directory without touching the system. There are three ways to get them, so nobody has to compile WebKitGTK:

- **Flatpak** (any distro): `LiteChat.flatpak` from the [releases](https://github.com/YoshiBigSmoke/LiteChat/releases) bundles both.
- **Arch Linux**: a prebuilt bundle in the same releases, unpacked into `/opt/litechat-webkit`.
- **Build them yourself** with the two scripts in `scripts/linux-calls/`.

The full explanation is in [README.linux.md](README.linux.md#voice-and-video-calls). Voice calls are tested on Arch Linux with the build-it-yourself route.

## Install on Windows

Requirements: Windows 10 or 11 with the **WebView2 Runtime** (built into Windows 11).

**Build this fork from source** (includes the appearance panel and the shortcuts). You need [Rust](https://rustup.rs) with the MSVC toolchain.

```powershell
git clone https://github.com/YoshiBigSmoke/LiteChat.git
cd LiteChat
cargo build --release
powershell -ExecutionPolicy Bypass -File scripts\install.ps1
```

The script installs LiteChat for the current user only, without administrator rights: it copies the app to `%LOCALAPPDATA%\Programs\LiteChat`, creates Start menu and Desktop shortcuts and adds LiteChat to **Settings → Installed apps**.

| Option | Effect |
|---|---|
| `-Autostart` | starts LiteChat with Windows |
| `-NoDesktopShortcut` | skips the Desktop shortcut |

**Or use a prebuilt release of the original project**: download the zip from [Casellus/LiteChat releases](https://github.com/Casellus/LiteChat/releases/latest), extract it and run `install.ps1`. Those builds do not include this fork's additions. The executable is not code-signed, so SmartScreen may warn on first launch: click **More info → Run anyway**.

To uninstall, use **Settings → Apps → Installed apps → LiteChat**. The session is kept in `%LOCALAPPDATA%\LiteChat` unless you run the uninstall script with `-RemoveData`.

> The Windows version of this fork is compile-checked but developed on Linux. If something is off on Windows, please open an issue.

## Development

```bash
cargo run        # debug build with the web inspector enabled
cargo test       # unit tests
cargo check --target x86_64-pc-windows-gnu   # from Linux: confirms the Windows version still compiles
```

| Path | Contents |
|---|---|
| `src/main.rs` | picks the Windows or the Linux version at compile time |
| `src/linux/` | Linux: window, WebKitGTK setup, tray, notifications, single instance |
| `src/windows_app.rs`, `src/platform.rs`, `src/toast.rs` | Windows: window, WebView2 tuning, tray, toasts |
| `src/appearance.js` | appearance panel, themes and animations (both platforms) |
| `src/atajos.js` | chat shortcuts (both platforms) |
| `scripts/` | install and uninstall scripts; Linux call support |

On Windows, extra WebView2 flags can be tried without rebuilding through the `LITECHAT_EXTRA_ARGS` environment variable.

## Ideas welcome

LiteChat is meant to be a more thoughtful way to use WhatsApp on the desktop, and it is still young. If you have an idea, a theme you would like, or something that feels off, [open an issue](https://github.com/YoshiBigSmoke/LiteChat/issues). Creative suggestions are as welcome as bug reports.

## Disclaimer

LiteChat is **not affiliated with WhatsApp or Meta**. It only displays the official `web.whatsapp.com` website and adds styling on top of it. It does not modify or intercept messages, which stay end-to-end encrypted, and it does not use unofficial WhatsApp libraries.

## License

[MIT](LICENSE). Original project by [Casellus](https://github.com/Casellus/LiteChat).

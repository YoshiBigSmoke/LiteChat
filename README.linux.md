# LiteChat on Linux

A port of [LiteChat](https://github.com/Casellus/LiteChat) (Windows / WebView2) to Linux
using **WebKitGTK**, the web engine the system already has. It opens the **official
WhatsApp Web** (`web.whatsapp.com`) in a native window. It uses no unofficial WhatsApp
libraries and intercepts no messages: it is the same site you would open in a browser,
end-to-end encrypted.

The `linux` branch tracks v0.2.2 of the original repository.

## Install

**Flatpak (any distro, calls included).** Download `LiteChat.flatpak` from the
[releases](https://github.com/YoshiBigSmoke/LiteChat/releases) and:

```bash
flatpak install --user LiteChat.flatpak
flatpak run io.github.yoshibigsmoke.LiteChat
```

**From source (installs into `~/.local`, no sudo):**

```bash
scripts/install-linux.sh                  # builds (--locked) and installs
scripts/uninstall-linux.sh                # removes the app, keeps your session
scripts/uninstall-linux.sh --delete-data  # also logs this PC out of WhatsApp
```

Requirements (Arch package names): `webkit2gtk-4.1 gtk3 libayatana-appindicator`, Rust 1.85+.
Optional: `gst-libav` (some videos), a `hunspell` dictionary for spell checking.
A source install does not have calls until you add the two pieces described in
[Voice and video calls](#voice-and-video-calls).

## Usage

| Command | What it does |
|---|---|
| `litechat` | opens the app, or shows the window if it is already running |
| `litechat --toggle` | shows/hides the window (handy for a compositor key binding) |
| `litechat --hidden` | starts directly in the tray (autostart) |
| `litechat --reload` | reloads WhatsApp Web |
| `litechat --quit` | quits completely |
| `litechat --help` | every option |

Inside the window, **Alt + ↓ / Alt + ↑** (or **Ctrl + Tab / Ctrl + Shift + Tab**) opens the
next / previous chat in the list and **Alt + 1** goes back to the first chat, no mouse needed.

The first time you scan the QR code with your phone; the session is kept in
`~/.local/share/litechat` (a 0700 directory) and it will not ask again.

## Same as on Windows

- Native notifications (dunst, mako, GNOME, KDE) with the permission already granted to
  WhatsApp; clicking one opens the window on that chat, and reading the chat clears it.
- Unread counter in the title, `(3) LiteChat`, and a red dot on the tray icon.
- Single instance: launching it again just shows the window.
- Microphone, camera and notifications **only** for `web.whatsapp.com`; screen sharing,
  location and everything else are denied.
- External links open in your browser (only when you clicked them).
- A context menu without browser entries (back, reload, open in new window).
- Downloads go to `~/Downloads`, with a notification when they finish.

## Linux differences

- **Tray:** it needs a bar that shows tray icons (in waybar, the `"tray"` module).
  Without one, closing the window quits the app, so it never ends up "lost".
  AppIndicator does not report clicks on the icon: everything goes through its menu.
- **Autostart:** there is no checkbox in the menu; use your compositor or desktop
  (run `litechat --hidden` at login).
- **Window:** the window class is `litechat` (for compositor window rules).
- **Calls:** they work, but need two pieces distros do not ship. See the next section.

## Voice and video calls

With a distro's stock WebKitGTK, WhatsApp greys out the call buttons or says "Your
browser doesn't support calling". There are four separate causes; LiteChat handles the
last two by itself:

| What is missing | Why | Fix |
|---|---|---|
| WebRTC (`RTCPeerConnection`) | WebKitGTK is built with `ENABLE_WEB_RTC=OFF` by default | a WebKitGTK built with WebRTC |
| WhatsApp's credentials are rejected | GStreamer's `webrtcbin` refuses the `=` in the base64 tokens WhatsApp uses as `ice-ufrag` / `ice-pwd`. The other phone rings, but the call stays on "Connecting" and then says "Your network may be blocking calls" | GStreamer's `webrtc` plugin with a [one-condition patch](scripts/linux-calls/ice-credentials-base64.patch) |
| `SharedArrayBuffer` | WebKitGTK never enables it, not even on cross-origin-isolated pages | LiteChat starts with `JSC_useSharedArrayBuffer=1` |
| The call window | WebKit blocks it as a popup | LiteChat lets WhatsApp, and only WhatsApp, open windows |

The first two never touch your system: they live in their own directory and only
LiteChat loads them. Pick one way to get them:

**1. Flatpak.** Nothing to do; the Flatpak above already bundles both.

**2. Arch Linux, prebuilt.** Download `litechat-webkit-webrtc-arch-x86_64.tar.zst` from
the [releases](https://github.com/YoshiBigSmoke/LiteChat/releases) and unpack it; it
only creates `/opt/litechat-webkit`:

```bash
sudo tar -C / --zstd -xf litechat-webkit-webrtc-arch-x86_64.tar.zst
litechat --quit; litechat
```

Arch is a rolling release: the patched plugin only loads with the GStreamer version it
was built against (see `/opt/litechat-webkit/VERSIONS.txt`). After a GStreamer update,
rebuild just the plugin, which takes a minute:

```bash
sudo env LITECHAT_WEBKIT_PREFIX=/opt/litechat-webkit scripts/linux-calls/build-gstreamer-plugin.sh
```

**3. Build it yourself (no sudo, installs into `~/.local/opt/webkitgtk-webrtc`):**

```bash
cd scripts/linux-calls
./build-webkit.sh              # WebKitGTK 2.54.4 with WebRTC (about 1.5 h, 20 GB of disk while building)
./build-gstreamer-plugin.sh    # the patched webrtc plugin (1 minute)
litechat --quit; litechat
```

On startup LiteChat looks for `~/.local/opt/webkitgtk-webrtc`, then `/opt/litechat-webkit`,
and re-executes itself with those libraries. The patched plugin is loaded with a private
GStreamer registry (`~/.cache/litechat/`), so no other program sees it.
`LITECHAT_WEBKIT=/some/path` picks another copy and `LITECHAT_WEBKIT=0` goes back to the
system WebKitGTK.

What has been tested, and what has not:

- **Tested on Arch Linux** (webkit2gtk-4.1 2.54.4, GStreamer 1.28.9): a voice call with
  audio in both directions, using the build-it-yourself route.
- **The Flatpak** is checked up to the point where WhatsApp accepts it: it starts, shows
  the QR code, loads its own WebKitGTK and the patched plugin, and reports
  `RTCPeerConnection` and `SharedArrayBuffer`. A call from inside the Flatpak has not
  been made yet. It has no tray icon yet, so closing the window quits it.
- **The Arch bundle** is built and checksummed by CI from the same scripts; it has not
  been installed on a second machine yet.
- **Video calls are untested.**
- The build scripts are written for Arch. On other distros the causes should be the
  same, but build package names differ and a cmake option or two may need adjusting;
  the Flatpak is the route meant for them.
- `LITECHAT_DIAGNOSTICS=1 litechat` prints `calls:` lines (what WhatsApp requires and
  what is there) and `webrtc:` lines (every step of the connection; states only, never
  IP addresses or credentials).
- Optional: microphone noise suppression uses GStreamer's `audiornnoise` element;
  calls work without it.

## Diagnostics

```bash
LITECHAT_DIAGNOSTICS=1 litechat   # state every 5 s (session, QR, permissions), every sound attempt, call steps, a test notification
LITECHAT_DEBUG=1 litechat         # web inspector (right click > Inspect Element)
```

Diagnostics mode **never prints page text** (no chats, no messages), and logs never
include the content of notifications.

## Code

| File | Contents |
|---|---|
| `src/main.rs` | picks Windows or Linux at compile time |
| `src/windows_app.rs` | the original Windows `main.rs` (no logic changes) |
| `src/linux/mod.rs` | window, WebView, tray and event loop |
| `src/atajos.js` | keyboard shortcuts (Alt+↑/↓, Ctrl+Tab, Alt+1) injected into WhatsApp Web (shared with Windows) |
| `src/appearance.js` | appearance panel: themes, fonts, startup animation (shared with Windows) |
| `src/linux/web.rs` | navigation, permissions, call window and context menu for WebKitGTK (+ domain tests) |
| `src/linux/notificaciones.rs` | notifications over D-Bus (`org.freedesktop.Notifications`) |
| `src/linux/bandeja.rs` | tray icon and unread dot |
| `src/linux/instancia.rs` | single instance and commands over a Unix socket in `$XDG_RUNTIME_DIR` |
| `scripts/linux-calls/` | build WebKitGTK with WebRTC and the patched GStreamer plugin |
| `packaging/flatpak/` | Flatpak manifest (bundles both) |
| `.github/workflows/linux-calls.yml` | builds the Arch bundle and the Flatpak, and publishes them on `linux-v*` tags |

```bash
cargo test                                   # tests (internal/external domains, titles)
cargo check --target x86_64-pc-windows-gnu   # confirms the Windows build still compiles
```

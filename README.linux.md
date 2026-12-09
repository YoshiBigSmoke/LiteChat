# LiteChat en Linux

Port de [LiteChat](https://github.com/Casellus/LiteChat) (Windows / WebView2) a Linux con
**WebKitGTK**, el motor web que ya trae el sistema. Abre el **WhatsApp Web oficial**
(`web.whatsapp.com`) en una ventana nativa. No usa librerías no oficiales de WhatsApp ni
intercepta mensajes: es la misma web que abrirías en un navegador, con cifrado de extremo a extremo.

Rama `linux` al día con la v0.2.2 del repo original (base auditada: `79e7a02`).

## Instalar

```bash
scripts/instalar-linux.sh          # compila (--locked) e instala en ~/.local, sin sudo
scripts/desinstalar-linux.sh       # quita la app, conserva tu sesión
scripts/desinstalar-linux.sh --borrar-datos   # también cierra la sesión en esta PC
```

Requisitos (Arch): `webkit2gtk-4.1 gtk3 libayatana-appindicator`, Rust 1.85+.
Opcionales: `gst-libav` (algunos videos), `hunspell-es_mx` (ortografía en español).

## Uso

| Comando | Qué hace |
|---|---|
| `litechat` | abre la app, o muestra la ventana si ya está abierta |
| `litechat --alternar` | muestra/oculta (ideal para un atajo de Hyprland) |
| `litechat --oculto` | arranca directo en la bandeja (autoarranque) |
| `litechat --recargar` | recarga WhatsApp Web |
| `litechat --salir` | cierra por completo |
| `litechat --ayuda` | todas las opciones |

Dentro de la ventana: **Alt + ↓ / Alt + ↑** abre el chat siguiente / anterior de la lista,
sin mouse (Alt + H/J/K/L no, porque Hyprland los usa para mover el mouse).

La primera vez escaneas el QR con tu teléfono; la sesión queda en
`~/.local/share/litechat` (carpeta 0700) y no vuelve a pedirlo.

## Qué hace igual que en Windows

- Notificaciones nativas (dunst/mako) con permiso ya concedido a WhatsApp; clic en
  la notificación → abre la ventana en ese chat; al leer el chat, la notificación se quita.
- Contador de no leídos en el título: `(3) LiteChat`, y punto rojo en el ícono de bandeja.
- Instancia única: lanzarlo otra vez solo muestra la ventana.
- Micrófono/cámara/notificaciones **solo** para `web.whatsapp.com`; compartir pantalla,
  ubicación y demás se niegan.
- Enlaces externos → tu navegador (solo si les diste clic tú).
- Clic derecho sin opciones de navegador (atrás, recargar, abrir en ventana nueva).
- Descargas a `~/Downloads` con aviso al terminar.

## Diferencias en Linux

- **Bandeja:** necesita una barra que muestre íconos (en waybar, el módulo `"tray"`).
  Sin bandeja, cerrar la ventana cierra la app (para que no quede "perdida").
  AppIndicator no avisa de clics en el ícono: todo va por su menú.
- **Autoarranque:** no hay casilla en el menú; usa tu compositor
  (en Hyprland: ejecutar `litechat --oculto` al iniciar).
- **Ventana:** el "class" en Hyprland es `litechat` (para reglas de ventana).
- **Llamadas de voz/video: no funcionan (todavía).** WhatsApp muestra los botones en
  gris o dice "Your browser doesn't support calling". No es el user agent: probado en
  Arch con `webkit2gtk-4.1` 2.54.4, la página no tiene `RTCPeerConnection` (WebRTC) ni
  activando `enable-webrtc`, y sin eso WhatsApp no puede llamar. Las notas de voz sí
  funcionan (usan el micrófono, no WebRTC).

## Diagnóstico

```bash
LITECHAT_DIAGNOSTICO=1 litechat   # estado cada 5 s (sesión, QR, permisos), cada intento de sonido + notificación de prueba
LITECHAT_DEPURAR=1 litechat       # inspector web (clic derecho > Inspeccionar elemento)
```

El modo diagnóstico **no imprime texto de la página** (ni chats ni mensajes), y los logs
nunca incluyen el contenido de las notificaciones.

## Código

| Archivo | Contenido |
|---|---|
| `src/main.rs` | elige Windows o Linux al compilar |
| `src/windows_app.rs` | `main.rs` original de Windows (sin cambios de lógica) |
| `src/linux/mod.rs` | ventana, WebView, bandeja y bucle de eventos |
| `src/atajos.js` | atajos de teclado (Alt+↑/↓) que se inyectan en WhatsApp Web (compartido con Windows) |
| `src/linux/web.rs` | navegación, permisos y menú de WebKitGTK (+ pruebas de dominios) |
| `src/linux/notificaciones.rs` | notificaciones por D-Bus (`org.freedesktop.Notifications`) |
| `src/linux/bandeja.rs` | ícono de bandeja y punto de no leídos |
| `src/linux/instancia.rs` | instancia única y órdenes por socket Unix en `$XDG_RUNTIME_DIR` |

```bash
cargo test                                   # pruebas (dominios internos/externos, títulos)
cargo check --target x86_64-pc-windows-gnu   # confirma que la versión de Windows sigue compilando
```

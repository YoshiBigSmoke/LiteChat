#!/usr/bin/env bash
# Compila el plugin WebRTC de GStreamer (webrtcbin) con un parche de una
# condición, para que las llamadas de WhatsApp conecten en LiteChat.
#
# Por qué: WhatsApp usa como credenciales ICE tokens en base64 que terminan
# en '='. GStreamer los rechaza ("invalid 'ice-ufrag' attribute") porque el
# estándar no permite ese símbolo; Chrome y Safari sí los aceptan.
#
# No toca el GStreamer del sistema: deja el plugin en
#   ~/.local/opt/webkitgtk-webrtc/lib/gstreamer-1.0/
# y LiteChat lo carga solo para sí mismo.
# Corre esto otra vez cada que tu distro actualice GStreamer.
set -euo pipefail

R='\033[0;31m'; G='\033[0;32m'; Y='\033[1;33m'; B='\033[0;34m'; C='\033[0;36m'; N='\033[0m'
titulo() { echo -e "\n${C}━━ $* ━━${N}"; }
ok()     { echo -e "  ${G}✔${N} $*"; }
err()    { echo -e "  ${R}✘${N} $*" >&2; }
warn()   { echo -e "  ${Y}!${N} $*"; }
info()   { echo -e "  ${B}·${N} $*"; }

AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RAIZ="${LITECHAT_LLAMADAS_DIR:-$HOME/.cache/litechat-llamadas}"
PREFIJO="$HOME/.local/opt/webkitgtk-webrtc"
DESTINO="$PREFIJO/lib/gstreamer-1.0"
MODULOS="gstreamer-base-1.0 gstreamer-sdp-1.0 gstreamer-app-1.0 gstreamer-webrtc-1.0 gstreamer-sctp-1.0 gstreamer-rtp-1.0 gio-2.0 gstreamer-webrtc-nice-1.0"

titulo "Plugin WebRTC de GStreamer con parche para WhatsApp"

# ── 1. Requisitos ────────────────────────────────────────────────
titulo "1/4 Revisando requisitos"
for cmd in gcc pkg-config curl patch gst-inspect-1.0; do
    if command -v "$cmd" >/dev/null; then ok "$cmd"; else err "falta $cmd"; exit 1; fi
done
for mod in $MODULOS; do
    if pkg-config --exists "$mod"; then ok "$mod"; else err "falta $mod (pkg-config)"; exit 1; fi
done
# Debe ser la MISMA versión que el GStreamer instalado.
VER="$(pkg-config --modversion gstreamer-webrtc-1.0)"
info "GStreamer instalado: $VER"

# ── 2. Código ────────────────────────────────────────────────────
titulo "2/4 Bajando gst-plugins-bad $VER"
mkdir -p "$RAIZ"
TAR="gst-plugins-bad-$VER.tar.xz"
FUENTE="$RAIZ/gst-plugins-bad-$VER"
URL="https://gstreamer.freedesktop.org/src/gst-plugins-bad"
if [ ! -f "$RAIZ/$TAR" ]; then
    curl -fL --progress-bar -o "$RAIZ/$TAR" "$URL/$TAR"
fi
curl -fsSL -o "$RAIZ/$TAR.sha256sum" "$URL/$TAR.sha256sum"
if (cd "$RAIZ" && sha256sum -c --quiet "$TAR.sha256sum"); then ok "sha256 correcto"
else err "el sha256 no coincide: borra $RAIZ/$TAR y vuelve a correr"; exit 1; fi
rm -rf "$FUENTE"
tar -xf "$RAIZ/$TAR" -C "$RAIZ"
ok "código en $FUENTE"

# ── 3. Parchar y compilar ────────────────────────────────────────
titulo "3/4 Parchando y compilando"
patch -d "$FUENTE" -p1 < "$AQUI/ice-credenciales-base64.patch"
ok "parche aplicado"
OBRA="$RAIZ/gst-build"; mkdir -p "$OBRA"
cat > "$OBRA/config.h" <<CONFIG
#define PACKAGE "gst-plugins-bad"
#define VERSION "$VER"
#define PACKAGE_VERSION "$VER"
#define GST_LICENSE "LGPL"
#define GST_PACKAGE_NAME "GStreamer Bad Plug-ins (parche LiteChat)"
#define GST_PACKAGE_ORIGIN "https://github.com/YoshiBigSmoke/LiteChat"
#define GETTEXT_PACKAGE "gst-plugins-bad-1.0"
CONFIG
# shellcheck disable=SC2046
gcc -shared -fPIC -O2 -w -o "$OBRA/libgstwebrtc.so" "$FUENTE"/ext/webrtc/*.c \
    -DHAVE_CONFIG_H -DGST_USE_UNSTABLE_API -I"$OBRA" -I"$FUENTE/gst-libs" -I"$FUENTE" \
    $(pkg-config --cflags --libs $MODULOS)
ok "compilado: $(du -h "$OBRA/libgstwebrtc.so" | cut -f1)"

# ── 4. Instalar y comprobar ──────────────────────────────────────
titulo "4/4 Instalando en $DESTINO"
mkdir -p "$DESTINO"
install -m755 "$OBRA/libgstwebrtc.so" "$DESTINO/"
usado="$(GST_PLUGIN_PATH_1_0="$DESTINO" GST_REGISTRY_1_0="$OBRA/registro-prueba.bin" \
    gst-inspect-1.0 webrtcbin 2>/dev/null | awk '/Filename/ {print $2}')"
if [ "$usado" = "$DESTINO/libgstwebrtc.so" ]; then ok "GStreamer usa el plugin parchado"
else err "GStreamer no tomó el plugin parchado (usa: ${usado:-ninguno})"; exit 1; fi
[ -f "$PREFIJO/lib/libwebkit2gtk-4.1.so.0" ] || warn "falta el WebKit con WebRTC: corre ./compilar-webkit.sh"
echo
info "Listo. Cierra LiteChat por completo (litechat --salir) y vuelve a abrirlo."
echo

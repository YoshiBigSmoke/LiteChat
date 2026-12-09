#!/usr/bin/env bash
# Builds GStreamer's WebRTC plugin (webrtcbin) with a one-condition patch,
# so WhatsApp calls can connect in LiteChat.
#
# Why: WhatsApp uses base64 tokens ending in '=' as ICE credentials.
# GStreamer rejects them ("invalid 'ice-ufrag' attribute") because the
# standard does not allow that character; Chrome and Safari accept them.
#
# It does not touch the system GStreamer: the plugin goes into
#   ~/.local/opt/webkitgtk-webrtc/lib/gstreamer-1.0/
# and only LiteChat loads it.
# Run this again whenever your distro updates GStreamer.
set -euo pipefail

R='\033[0;31m'; G='\033[0;32m'; Y='\033[1;33m'; B='\033[0;34m'; C='\033[0;36m'; N='\033[0m'
title() { echo -e "\n${C}━━ $* ━━${N}"; }
ok()    { echo -e "  ${G}✔${N} $*"; }
err()   { echo -e "  ${R}✘${N} $*" >&2; }
warn()  { echo -e "  ${Y}!${N} $*"; }
info()  { echo -e "  ${B}·${N} $*"; }

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WORK="${LITECHAT_CALLS_DIR:-$HOME/.cache/litechat-calls}"
# Install prefix. System-wide: LITECHAT_WEBKIT_PREFIX=/opt/litechat-webkit (needs write access there).
PREFIX="${LITECHAT_WEBKIT_PREFIX:-$HOME/.local/opt/webkitgtk-webrtc}"
DEST="$PREFIX/lib/gstreamer-1.0"
MODULES="gstreamer-base-1.0 gstreamer-sdp-1.0 gstreamer-app-1.0 gstreamer-webrtc-1.0 gstreamer-sctp-1.0 gstreamer-rtp-1.0 gio-2.0 gstreamer-webrtc-nice-1.0"

title "GStreamer WebRTC plugin, patched for WhatsApp"

# ── 1. Requirements ──────────────────────────────────────────────
title "1/4 Checking requirements"
for cmd in gcc pkg-config curl patch gst-inspect-1.0; do
    if command -v "$cmd" >/dev/null; then ok "$cmd"; else err "missing $cmd"; exit 1; fi
done
for mod in $MODULES; do
    if pkg-config --exists "$mod"; then ok "$mod"; else err "missing $mod (pkg-config)"; exit 1; fi
done
# Must be the SAME version as the installed GStreamer.
VER="$(pkg-config --modversion gstreamer-webrtc-1.0)"
info "installed GStreamer: $VER"

# ── 2. Source ────────────────────────────────────────────────────
title "2/4 Downloading gst-plugins-bad $VER"
mkdir -p "$WORK"
TAR="gst-plugins-bad-$VER.tar.xz"
SRC="$WORK/gst-plugins-bad-$VER"
URL="https://gstreamer.freedesktop.org/src/gst-plugins-bad"
if [ ! -f "$WORK/$TAR" ]; then
    curl -fL --progress-bar -o "$WORK/$TAR" "$URL/$TAR"
fi
curl -fsSL -o "$WORK/$TAR.sha256sum" "$URL/$TAR.sha256sum"
if (cd "$WORK" && sha256sum -c --quiet "$TAR.sha256sum"); then ok "sha256 matches"
else err "sha256 does not match: delete $WORK/$TAR and run this again"; exit 1; fi
rm -rf "$SRC"
tar -xf "$WORK/$TAR" -C "$WORK"
ok "source in $SRC"

# ── 3. Patch and build ───────────────────────────────────────────
title "3/4 Patching and building"
patch -d "$SRC" -p1 < "$HERE/ice-credentials-base64.patch"
ok "patch applied"
OUT="$WORK/gst-build"; mkdir -p "$OUT"
cat > "$OUT/config.h" <<CONFIG
#define PACKAGE "gst-plugins-bad"
#define VERSION "$VER"
#define PACKAGE_VERSION "$VER"
#define GST_LICENSE "LGPL"
#define GST_PACKAGE_NAME "GStreamer Bad Plug-ins (LiteChat patch)"
#define GST_PACKAGE_ORIGIN "https://github.com/YoshiBigSmoke/LiteChat"
#define GETTEXT_PACKAGE "gst-plugins-bad-1.0"
CONFIG
# shellcheck disable=SC2046
gcc -shared -fPIC -O2 -w -o "$OUT/libgstwebrtc.so" "$SRC"/ext/webrtc/*.c \
    -DHAVE_CONFIG_H -DGST_USE_UNSTABLE_API -I"$OUT" -I"$SRC/gst-libs" -I"$SRC" \
    $(pkg-config --cflags --libs $MODULES)
ok "built: $(du -h "$OUT/libgstwebrtc.so" | cut -f1)"

# ── 4. Install and verify ────────────────────────────────────────
title "4/4 Installing into $DEST"
mkdir -p "$DEST"
install -m755 "$OUT/libgstwebrtc.so" "$DEST/"
used="$(GST_PLUGIN_PATH_1_0="$DEST" GST_REGISTRY_1_0="$OUT/test-registry.bin" \
    gst-inspect-1.0 webrtcbin 2>/dev/null | awk '/Filename/ {print $2}')"
if [ "$used" = "$DEST/libgstwebrtc.so" ]; then ok "GStreamer picks the patched plugin"
else err "GStreamer did not pick the patched plugin (it uses: ${used:-none})"; exit 1; fi
[ -f "$PREFIX/lib/libwebkit2gtk-4.1.so.0" ] || warn "the WebRTC WebKit is missing: run ./build-webkit.sh"
echo
info "Done. Quit LiteChat completely (litechat --quit) and open it again."
echo

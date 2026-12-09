#!/usr/bin/env bash
# Builds WebKitGTK 2.54.4 (API 4.1, GTK 3) WITH WebRTC, for LiteChat calls.
#
# It does not touch the system WebKitGTK: it installs a separate copy,
# without sudo, into
#   ~/.local/opt/webkitgtk-webrtc      (or wherever LITECHAT_WEBKIT_PREFIX says)
# LiteChat finds it on startup. Tested on Arch Linux; on other distros the
# package names differ and a cmake option or two may need adjusting.
# You can interrupt it (Ctrl+C) and run it again: it resumes where it stopped.
#
# Usage:  ./build-webkit.sh            (4 parallel jobs)
#         JOBS=3 ./build-webkit.sh     (less load / less RAM)
set -euo pipefail

R='\033[0;31m'; G='\033[0;32m'; Y='\033[1;33m'; B='\033[0;34m'; C='\033[0;36m'; N='\033[0m'
title() { echo -e "\n${C}━━ $* ━━${N}"; }
ok()    { echo -e "  ${G}✔${N} $*"; }
err()   { echo -e "  ${R}✘${N} $*" >&2; }
warn()  { echo -e "  ${Y}!${N} $*"; }
info()  { echo -e "  ${B}·${N} $*"; }

# Working directory (source + build tree, about 20 GB). Override with LITECHAT_CALLS_DIR.
WORK="${LITECHAT_CALLS_DIR:-$HOME/.cache/litechat-calls}"
VER=2.54.4
SHA256=de57254e61b024d60f2a17455c7bcee50722a118f2b623afa0ad42ad1d2c0b6d   # from webkitgtk.org/releases/webkitgtk-$VER.tar.xz.sums
mkdir -p "$WORK"
SRC="$WORK/webkitgtk-$VER"
BUILD="$WORK/build"
# Install prefix. System-wide: LITECHAT_WEBKIT_PREFIX=/opt/litechat-webkit (needs write access there).
PREFIX="${LITECHAT_WEBKIT_PREFIX:-$HOME/.local/opt/webkitgtk-webrtc}"
JOBS="${JOBS:-4}"
LOG="$WORK/build.log"

title "WebKitGTK $VER with WebRTC, for LiteChat"
info "source:   $SRC"
info "build:    $BUILD"
info "prefix:   $PREFIX"
info "jobs:     $JOBS in parallel"
info "log:      $LOG"

# ── 1. Requirements ──────────────────────────────────────────────
title "1/4 Checking requirements"
missing=()
for pair in cmake:cmake ninja:ninja gperf:gperf unifdef:unifdef ld.lld:lld clang:clang ruby:ruby python3:python; do
    cmd="${pair%%:*}"; pkg="${pair##*:}"
    if command -v "$cmd" >/dev/null; then ok "$cmd"; else err "missing $cmd"; missing+=("$pkg"); fi
done
if command -v pacman >/dev/null; then
    if pacman -Q ruby-stdlib >/dev/null 2>&1; then ok "ruby-stdlib"; else err "missing ruby-stdlib"; missing+=(ruby-stdlib); fi
fi
for mod in gstreamer-webrtc-1.0 gstreamer-sdp-1.0 openssl gtk+-3.0 libsoup-3.0; do
    if pkg-config --exists "$mod"; then ok "$mod $(pkg-config --modversion "$mod")"
    else err "missing $mod (pkg-config)"; missing+=("$mod"); fi
done
if [ "${#missing[@]}" -gt 0 ]; then
    err "install what is missing and run this again (Arch package names):"
    echo -e "      ${Y}sudo pacman -S --needed ${missing[*]}${N}"
    exit 1
fi
if [ -d "$SRC" ]; then ok "source already downloaded"
else
    info "downloading webkitgtk-$VER.tar.xz (47 MB) from webkitgtk.org"
    curl -fL --progress-bar -o "$WORK/webkitgtk-$VER.tar.xz" "https://webkitgtk.org/releases/webkitgtk-$VER.tar.xz"
    if echo "$SHA256  $WORK/webkitgtk-$VER.tar.xz" | sha256sum -c --quiet; then ok "sha256 matches"
    else err "sha256 does not match: refusing to use it"; exit 1; fi
    info "extracting…"
    tar -xf "$WORK/webkitgtk-$VER.tar.xz" -C "$WORK"
    ok "source in $SRC"
fi
free=$(df --output=avail -BG "$WORK" | tail -1 | tr -dc 0-9)
if [ "$free" -lt 25 ]; then warn "only ${free}G free on disk (25G recommended)"; else ok "disk: ${free}G free"; fi

# ── 2. Configure ─────────────────────────────────────────────────
title "2/4 Configuring (cmake)"
export CC=clang CXX=clang++
export CFLAGS="-O2 -pipe -fcf-protection=none"       # the JIT crashes with CET
export CXXFLAGS="-O2 -pipe -fcf-protection=none"
export LDFLAGS="-fuse-ld=lld"
if [ -f "$BUILD/build.ninja" ]; then
    ok "already configured (delete $BUILD to start over)"
else
    cmake -S "$SRC" -B "$BUILD" -G Ninja \
        -D CMAKE_BUILD_TYPE=Release \
        -D CMAKE_INSTALL_PREFIX="$PREFIX" \
        -D CMAKE_INSTALL_LIBDIR=lib \
        -D CMAKE_INSTALL_LIBEXECDIR=lib \
        -D CMAKE_INSTALL_RPATH="$PREFIX/lib" \
        -D PORT=GTK \
        -D USE_GTK4=OFF \
        -D ENABLE_WEB_RTC=ON \
        -D ENABLE_MEDIA_STREAM=ON \
        -D USE_LIBRICE=OFF \
        -D ENABLE_MINIBROWSER=ON \
        -D ENABLE_DOCUMENTATION=OFF \
        -D ENABLE_INTROSPECTION=OFF \
        -D ENABLE_WEBDRIVER=OFF \
        -D ENABLE_SPEECH_SYNTHESIS=OFF \
        -D USE_FLITE=OFF \
        -D USE_LIBBACKTRACE=OFF \
        -D USE_SYSTEM_SYSPROF_CAPTURE=OFF \
        2>&1 | tee "$WORK/configure.log"
    ok "configured"
fi
if grep -q '^ENABLE_WEB_RTC:BOOL=ON' "$BUILD/CMakeCache.txt"; then ok "WebRTC: ENABLED"
else err "WebRTC did not end up enabled in CMakeCache.txt"; exit 1; fi

# ── 3. Build ─────────────────────────────────────────────────────
title "3/4 Building (about 1.5 h on a 4-core i5; longer on slower machines)"
info "ninja prints [done/total]; you can stop with Ctrl+C and resume later"
info "plug in the charger; the machine will get hot"
start=$(date +%s)
nice -n 15 ninja -C "$BUILD" -j "$JOBS" 2>&1 | tee -a "$LOG"
secs=$(( $(date +%s) - start ))
ok "built in $((secs/3600)) h $((secs%3600/60)) min"

# ── 4. Install ───────────────────────────────────────────────────
title "4/4 Installing into $PREFIX"
cmake --install "$BUILD" --strip 2>&1 | tail -3
if [ -f "$PREFIX/lib/libwebkit2gtk-4.1.so.0" ]; then ok "libwebkit2gtk-4.1.so.0 installed"
else err "the installed library is not there"; exit 1; fi
ok "size: $(du -sh "$PREFIX" | cut -f1)"
echo
info "Done. Next: ./build-gstreamer-plugin.sh"
echo

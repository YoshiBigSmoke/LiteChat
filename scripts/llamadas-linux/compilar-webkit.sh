#!/usr/bin/env bash
# Compila WebKitGTK 2.54.4 (API 4.1, GTK3) CON WebRTC para LiteChat.
#
# No toca el WebKitGTK del sistema: instala una copia aparte, sin sudo, en
#   ~/.local/opt/webkitgtk-webrtc
# LiteChat la detecta sola al arrancar. Probado en Arch Linux; en otras
# distros cambian los nombres de los paquetes y quizá alguna opción de cmake.
# Se puede interrumpir (Ctrl+C) y volver a correr: continúa donde se quedó.
#
# Uso:  ./compilar-webkit.sh            (4 trabajos en paralelo)
#       JOBS=3 ./compilar-webkit.sh     (menos carga / menos RAM)
set -euo pipefail

R='\033[0;31m'; G='\033[0;32m'; Y='\033[1;33m'; B='\033[0;34m'; C='\033[0;36m'; N='\033[0m'
titulo() { echo -e "\n${C}━━ $* ━━${N}"; }
ok()     { echo -e "  ${G}✔${N} $*"; }
err()    { echo -e "  ${R}✘${N} $*" >&2; }
warn()   { echo -e "  ${Y}!${N} $*"; }
info()   { echo -e "  ${B}·${N} $*"; }

# Carpeta de trabajo (código + build, ~20 GB). Cámbiala con LITECHAT_LLAMADAS_DIR.
RAIZ="${LITECHAT_LLAMADAS_DIR:-$HOME/.cache/litechat-llamadas}"
VER=2.54.4
SHA256=de57254e61b024d60f2a17455c7bcee50722a118f2b623afa0ad42ad1d2c0b6d   # de webkitgtk.org/releases/webkitgtk-$VER.tar.xz.sums
mkdir -p "$RAIZ"
FUENTE="$RAIZ/webkitgtk-$VER"
BUILD="$RAIZ/build"
PREFIJO="$HOME/.local/opt/webkitgtk-webrtc"
JOBS="${JOBS:-4}"
BITACORA="$RAIZ/compilacion.log"

titulo "WebKitGTK $VER con WebRTC — compilación para LiteChat"
info "código:    $FUENTE"
info "build:     $BUILD"
info "destino:   $PREFIJO"
info "trabajos:  $JOBS en paralelo"
info "bitácora:  $BITACORA"

# ── 1. Requisitos ────────────────────────────────────────────────
titulo "1/4 Revisando requisitos"
faltan=()
for par in cmake:cmake ninja:ninja gperf:gperf unifdef:unifdef ld.lld:lld clang:clang ruby:ruby python3:python; do
    cmd="${par%%:*}"; pkg="${par##*:}"
    if command -v "$cmd" >/dev/null; then ok "$cmd"; else err "falta $cmd"; faltan+=("$pkg"); fi
done
if command -v pacman >/dev/null; then
    if pacman -Q ruby-stdlib >/dev/null 2>&1; then ok "ruby-stdlib"; else err "falta ruby-stdlib"; faltan+=(ruby-stdlib); fi
fi
for mod in gstreamer-webrtc-1.0 gstreamer-sdp-1.0 openssl gtk+-3.0 libsoup-3.0; do
    if pkg-config --exists "$mod"; then ok "$mod $(pkg-config --modversion "$mod")"
    else err "falta $mod (pkg-config)"; faltan+=("$mod"); fi
done
if [ "${#faltan[@]}" -gt 0 ]; then
    err "instala lo que falta y vuelve a correr:"
    echo -e "      ${Y}sudo pacman -S --needed ${faltan[*]}${N}"
    exit 1
fi
if [ -d "$FUENTE" ]; then ok "código ya descargado"
else
    info "bajando webkitgtk-$VER.tar.xz (47 MB) de webkitgtk.org"
    curl -fL --progress-bar -o "$RAIZ/webkitgtk-$VER.tar.xz" "https://webkitgtk.org/releases/webkitgtk-$VER.tar.xz"
    if echo "$SHA256  $RAIZ/webkitgtk-$VER.tar.xz" | sha256sum -c --quiet; then ok "sha256 correcto"
    else err "el sha256 no coincide: no lo uso"; exit 1; fi
    info "extrayendo…"
    tar -xf "$RAIZ/webkitgtk-$VER.tar.xz" -C "$RAIZ"
    ok "código en $FUENTE"
fi
libre=$(df --output=avail -BG "$RAIZ" | tail -1 | tr -dc 0-9)
if [ "$libre" -lt 25 ]; then warn "solo ${libre}G libres en disco (se recomiendan 25G)"; else ok "disco: ${libre}G libres"; fi

# ── 2. Configurar ────────────────────────────────────────────────
titulo "2/4 Configurando (cmake)"
export CC=clang CXX=clang++
export CFLAGS="-O2 -pipe -fcf-protection=none"       # el JIT truena con CET
export CXXFLAGS="-O2 -pipe -fcf-protection=none"
export LDFLAGS="-fuse-ld=lld"
if [ -f "$BUILD/build.ninja" ]; then
    ok "ya estaba configurado (borra $BUILD para empezar de cero)"
else
    cmake -S "$FUENTE" -B "$BUILD" -G Ninja \
        -D CMAKE_BUILD_TYPE=Release \
        -D CMAKE_INSTALL_PREFIX="$PREFIJO" \
        -D CMAKE_INSTALL_LIBDIR=lib \
        -D CMAKE_INSTALL_LIBEXECDIR=lib \
        -D CMAKE_INSTALL_RPATH="$PREFIJO/lib" \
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
        2>&1 | tee "$RAIZ/configuracion.log"
    ok "configurado"
fi
if grep -q '^ENABLE_WEB_RTC:BOOL=ON' "$BUILD/CMakeCache.txt"; then ok "WebRTC: ACTIVADO"
else err "WebRTC no quedó activado en CMakeCache.txt"; exit 1; fi

# ── 3. Compilar ──────────────────────────────────────────────────
titulo "3/4 Compilando (1.5 h en un i5 de 4 núcleos; más en equipos lentos)"
info "ninja muestra [hechos/total]; puedes cortar con Ctrl+C y retomar después"
info "conecta el cargador; la laptop se va a calentar"
inicio=$(date +%s)
nice -n 15 ionice -c3 ninja -C "$BUILD" -j "$JOBS" 2>&1 | tee -a "$BITACORA"
seg=$(( $(date +%s) - inicio ))
ok "compilado en $((seg/3600)) h $((seg%3600/60)) min"

# ── 4. Instalar (sin sudo, en tu usuario) ────────────────────────
titulo "4/4 Instalando en $PREFIJO"
cmake --install "$BUILD" 2>&1 | tail -3
if [ -f "$PREFIJO/lib/libwebkit2gtk-4.1.so.0" ]; then ok "libwebkit2gtk-4.1.so.0 instalada"
else err "no encontré la librería instalada"; exit 1; fi
ok "tamaño: $(du -sh "$PREFIJO" | cut -f1)"
echo
info "Listo. Falta el plugin de GStreamer: ./compilar-plugin-gstreamer.sh"
echo

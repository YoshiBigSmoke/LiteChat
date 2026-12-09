#!/usr/bin/env bash
# Instala LiteChat para Linux en tu usuario (sin sudo):
#   binario  -> ~/.local/bin/litechat
#   ícono    -> ~/.local/share/icons/hicolor/256x256/apps/litechat.png
#   lanzador -> ~/.local/share/applications/litechat.desktop
# Uso: scripts/instalar-linux.sh
set -euo pipefail

R='\033[0;31m'; G='\033[0;32m'; Y='\033[1;33m'; B='\033[0;34m'; C='\033[0;36m'; N='\033[0m'
titulo() { echo -e "\n${C}━━ $* ━━${N}"; }
ok()     { echo -e "  ${G}✔${N} $*"; }
err()    { echo -e "  ${R}✘${N} $*" >&2; }
warn()   { echo -e "  ${Y}!${N} $*"; }
info()   { echo -e "  ${B}·${N} $*"; }

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DATOS="${XDG_DATA_HOME:-$HOME/.local/share}"
BIN_DIR="$HOME/.local/bin"
BIN="$BIN_DIR/litechat"
ICONO="$DATOS/icons/hicolor/256x256/apps/litechat.png"
DESKTOP="$DATOS/applications/litechat.desktop"

titulo "LiteChat para Linux — instalación"
info "proyecto: $RAIZ"

# ── 1. Requisitos ────────────────────────────────────────────────
titulo "1/4 Revisando requisitos"
faltan=0
if command -v cargo >/dev/null; then ok "cargo $(cargo --version | cut -d' ' -f2)"; else err "falta cargo (rustup)"; faltan=1; fi
for par in webkit2gtk-4.1:webkit2gtk-4.1 gtk+-3.0:gtk3; do
    mod="${par%%:*}"; pkg="${par##*:}"
    if pkg-config --exists "$mod"; then ok "$mod $(pkg-config --modversion "$mod")"
    else err "falta $mod  →  sudo pacman -S $pkg"; faltan=1; fi
done
if pkg-config --exists ayatana-appindicator3-0.1 || pkg-config --exists appindicator3-0.1; then
    ok "appindicator (ícono de bandeja)"
else
    warn "sin libayatana-appindicator: no habrá ícono de bandeja  →  sudo pacman -S libayatana-appindicator"
fi
if pacman -Q gst-libav >/dev/null 2>&1; then ok "gst-libav (videos)"
else warn "sin gst-libav: algunos videos podrían no reproducirse  →  sudo pacman -S gst-libav"; fi
if ls /usr/share/hunspell/es_* >/dev/null 2>&1; then ok "diccionario de español"
else warn "sin diccionario de español para ortografía  →  sudo pacman -S hunspell-es_mx"; fi
[ "$faltan" -eq 0 ] || { err "instala lo que falta y vuelve a correr el script"; exit 1; }

# ── 2. Compilar ──────────────────────────────────────────────────
titulo "2/4 Compilando (release, optimizado para tamaño)"
info "--locked: usa exactamente las versiones de Cargo.lock (las auditadas)"
( cd "$RAIZ" && cargo build --release --locked )
TAM=$(du -h "$RAIZ/target/release/litechat" | cut -f1)
ok "binario listo ($TAM)"

# ── 3. Instalar ──────────────────────────────────────────────────
titulo "3/4 Instalando en tu usuario"
install -Dm755 "$RAIZ/target/release/litechat" "$BIN";                    ok "binario   → $BIN"
install -Dm644 "$RAIZ/assets/litechat.png" "$ICONO";                       ok "ícono     → $ICONO"
mkdir -p "$(dirname "$DESKTOP")"
sed "s|@BIN@|$BIN|g" "$RAIZ/packaging/linux/litechat.desktop" > "$DESKTOP"; ok "lanzador  → $DESKTOP"
command -v update-desktop-database >/dev/null && update-desktop-database -q "$(dirname "$DESKTOP")" && ok "base de lanzadores actualizada"
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$DATOS/icons/hicolor" 2>/dev/null && ok "caché de íconos actualizada"

# ── 4. Estado ────────────────────────────────────────────────────
titulo "4/4 Listo"
if pgrep -x litechat >/dev/null; then
    warn "LiteChat ya está abierto: para usar la versión nueva →  litechat --salir && litechat"
fi
case ":$PATH:" in *":$BIN_DIR:"*) ok "$BIN_DIR está en tu PATH" ;; *) warn "$BIN_DIR no está en tu PATH (el lanzador funciona igual)";; esac
info "Ábrelo desde rofi (\"LiteChat\") o con:  litechat"
info "Ayuda y opciones:                        litechat --ayuda"
info "Tu sesión de WhatsApp vive en:           $DATOS/litechat"
echo

#!/usr/bin/env bash
# Installs LiteChat for Linux for your user (no sudo):
#   binary   -> ~/.local/bin/litechat
#   icon     -> ~/.local/share/icons/hicolor/256x256/apps/litechat.png
#   launcher -> ~/.local/share/applications/litechat.desktop
# Usage: scripts/install-linux.sh
set -euo pipefail

R='\033[0;31m'; G='\033[0;32m'; Y='\033[1;33m'; B='\033[0;34m'; C='\033[0;36m'; N='\033[0m'
title() { echo -e "\n${C}━━ $* ━━${N}"; }
ok()    { echo -e "  ${G}✔${N} $*"; }
err()   { echo -e "  ${R}✘${N} $*" >&2; }
warn()  { echo -e "  ${Y}!${N} $*"; }
info()  { echo -e "  ${B}·${N} $*"; }

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DATOS="${XDG_DATA_HOME:-$HOME/.local/share}"
BIN_DIR="$HOME/.local/bin"
BIN="$BIN_DIR/litechat"
ICONO="$DATOS/icons/hicolor/256x256/apps/litechat.png"
DESKTOP="$DATOS/applications/litechat.desktop"

title "LiteChat for Linux — install"
info "project: $RAIZ"

# ── 1. Requirements ──────────────────────────────────────────────
title "1/4 Checking requirements"
faltan=0
if command -v cargo >/dev/null; then ok "cargo $(cargo --version | cut -d' ' -f2)"; else err "cargo is missing (rustup)"; faltan=1; fi
for par in webkit2gtk-4.1:webkit2gtk-4.1 gtk+-3.0:gtk3; do
    mod="${par%%:*}"; pkg="${par##*:}"
    if pkg-config --exists "$mod"; then ok "$mod $(pkg-config --modversion "$mod")"
    else err "$mod is missing  →  sudo pacman -S $pkg"; faltan=1; fi
done
if pkg-config --exists ayatana-appindicator3-0.1 || pkg-config --exists appindicator3-0.1; then
    ok "appindicator (tray icon)"
else
    warn "no libayatana-appindicator: there will be no tray icon  →  sudo pacman -S libayatana-appindicator"
fi
if pacman -Q gst-libav >/dev/null 2>&1; then ok "gst-libav (videos)"
else warn "no gst-libav: some videos may not play  →  sudo pacman -S gst-libav"; fi
if ls /usr/share/hunspell/es_* >/dev/null 2>&1; then ok "Spanish dictionary"
else warn "no Spanish dictionary for spell checking  →  sudo pacman -S hunspell-es_mx"; fi
[ "$faltan" -eq 0 ] || { err "install what is missing and run the script again"; exit 1; }

# ── 2. Build ─────────────────────────────────────────────────────
title "2/4 Building (release, optimized for size)"
info "--locked: uses exactly the versions in Cargo.lock (the audited ones)"
( cd "$RAIZ" && cargo build --release --locked )
TAM=$(du -h "$RAIZ/target/release/litechat" | cut -f1)
ok "binary ready ($TAM)"

# ── 3. Install ───────────────────────────────────────────────────
title "3/4 Installing for your user"
install -Dm755 "$RAIZ/target/release/litechat" "$BIN";                    ok "binary    → $BIN"
install -Dm644 "$RAIZ/assets/litechat.png" "$ICONO";                       ok "icon      → $ICONO"
mkdir -p "$(dirname "$DESKTOP")"
sed "s|@BIN@|$BIN|g" "$RAIZ/packaging/linux/litechat.desktop" > "$DESKTOP"; ok "launcher  → $DESKTOP"
command -v update-desktop-database >/dev/null && update-desktop-database -q "$(dirname "$DESKTOP")" && ok "launcher database updated"
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$DATOS/icons/hicolor" 2>/dev/null && ok "icon cache updated"

# ── 4. Status ────────────────────────────────────────────────────
title "4/4 Done"
if pgrep -x litechat >/dev/null; then
    warn "LiteChat is already running: to use the new version →  litechat --quit && litechat"
fi
case ":$PATH:" in *":$BIN_DIR:"*) ok "$BIN_DIR is in your PATH" ;; *) warn "$BIN_DIR is not in your PATH (the launcher works anyway)";; esac
info "Open it from rofi (\"LiteChat\") or with:  litechat"
info "Help and options:                        litechat --help"
info "Your WhatsApp session lives in:          $DATOS/litechat"
echo

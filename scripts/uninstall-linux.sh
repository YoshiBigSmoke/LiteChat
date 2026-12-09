#!/usr/bin/env bash
# Uninstalls LiteChat for Linux. Keeps your WhatsApp session by default.
# Usage: scripts/uninstall-linux.sh [--delete-data]
set -euo pipefail

R='\033[0;31m'; G='\033[0;32m'; Y='\033[1;33m'; C='\033[0;36m'; N='\033[0m'
title() { echo -e "\n${C}━━ $* ━━${N}"; }
ok()    { echo -e "  ${G}✔${N} $*"; }
warn()  { echo -e "  ${Y}!${N} $*"; }
# "s" (Spanish for yes) is still accepted, as it was before the prompt was translated.
pausa() { read -r -p "  $* [y/N] " r; [[ "$r" =~ ^[yYsS]$ ]]; }

DATOS="${XDG_DATA_HOME:-$HOME/.local/share}"
PERFIL="$DATOS/litechat"

title "LiteChat — uninstall"
if pgrep -x litechat >/dev/null; then
    "$HOME/.local/bin/litechat" --quit 2>/dev/null || pkill -x litechat || true
    ok "LiteChat closed"
fi
for f in "$HOME/.local/bin/litechat" \
         "$DATOS/applications/litechat.desktop" \
         "$DATOS/icons/hicolor/256x256/apps/litechat.png"; do
    if [ -e "$f" ]; then rm -f "$f"; ok "removed $f"; else warn "not there: $f"; fi
done

# --borrar-datos is the original Spanish flag, kept as a silent alias.
if [ "${1:-}" = "--delete-data" ] || [ "${1:-}" = "--borrar-datos" ]; then
    warn "This logs you out of WhatsApp on this PC and deletes $PERFIL"
    if pausa "Delete the data and the session?"; then
        rm -rf -- "$PERFIL"; ok "data and session deleted"
    else
        ok "data kept"
    fi
else
    ok "session kept in $PERFIL (use --delete-data to remove it)"
fi
echo

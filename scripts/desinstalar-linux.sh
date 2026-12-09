#!/usr/bin/env bash
# Desinstala LiteChat para Linux. Por defecto conserva tu sesión de WhatsApp.
# Uso: scripts/desinstalar-linux.sh [--borrar-datos]
set -euo pipefail

R='\033[0;31m'; G='\033[0;32m'; Y='\033[1;33m'; C='\033[0;36m'; N='\033[0m'
titulo() { echo -e "\n${C}━━ $* ━━${N}"; }
ok()     { echo -e "  ${G}✔${N} $*"; }
warn()   { echo -e "  ${Y}!${N} $*"; }
pausa()  { read -r -p "  $* [s/N] " r; [[ "$r" =~ ^[sS]$ ]]; }

DATOS="${XDG_DATA_HOME:-$HOME/.local/share}"
PERFIL="$DATOS/litechat"

titulo "LiteChat — desinstalación"
if pgrep -x litechat >/dev/null; then
    "$HOME/.local/bin/litechat" --salir 2>/dev/null || pkill -x litechat || true
    ok "LiteChat cerrado"
fi
for f in "$HOME/.local/bin/litechat" \
         "$DATOS/applications/litechat.desktop" \
         "$DATOS/icons/hicolor/256x256/apps/litechat.png"; do
    if [ -e "$f" ]; then rm -f "$f"; ok "borrado $f"; else warn "no estaba: $f"; fi
done

if [ "${1:-}" = "--borrar-datos" ]; then
    warn "Esto cierra tu sesión de WhatsApp en esta PC y borra $PERFIL"
    if pausa "¿Borrar los datos y la sesión?"; then
        rm -rf -- "$PERFIL"; ok "datos y sesión borrados"
    else
        ok "datos conservados"
    fi
else
    ok "sesión conservada en $PERFIL (usa --borrar-datos para quitarla)"
fi
echo

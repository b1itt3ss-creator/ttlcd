#!/bin/sh
# ttlcd installer (per user). Usage:  ./install.sh [--service] [--sleep-hook]
#   binary  -> ~/.local/bin/ttlcd
#   menu    -> ~/.local/share/applications/ttlcd.desktop (+ icon)
#   udev    -> /etc/udev/rules.d/99-ttlcd.rules  (asks for sudo)
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
BIN="$HERE/ttlcd"
[ -f "$BIN" ] || BIN="$HERE/../../target/x86_64-unknown-linux-gnu/release/ttlcd"
[ -f "$BIN" ] || BIN="$HERE/../../target/release/ttlcd"
[ -f "$BIN" ] || { echo "binário ttlcd não encontrado"; exit 1; }

mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/64x64/apps"
install -m 755 "$BIN" "$HOME/.local/bin/ttlcd"
if [ -f "$HERE/ffmpeg" ]; then
  mkdir -p "$HOME/.local/lib/ttlcd"
  install -m 755 "$HERE/ffmpeg" "$HOME/.local/lib/ttlcd/ffmpeg"
  echo "✓ ffmpeg incluído (vídeos)"
fi
install -m 644 "$HERE/ttlcd.desktop" "$HOME/.local/share/applications/ttlcd.desktop"
install -m 644 "$HERE/ttlcd.png" "$HOME/.local/share/icons/hicolor/64x64/apps/ttlcd.png"
echo "✓ ttlcd instalado em ~/.local/bin (garanta que está no PATH)"

if [ ! -f /etc/udev/rules.d/99-ttlcd.rules ]; then
  echo "→ instalando regra udev (acesso ao LCD sem root)"
  sudo install -m 644 "$HERE/99-ttlcd.rules" /etc/udev/rules.d/99-ttlcd.rules
  sudo udevadm control --reload-rules && sudo udevadm trigger --subsystem-match=hidraw
fi

for a in "$@"; do
  case "$a" in
    --service)
      mkdir -p "$HOME/.config/systemd/user"
      install -m 644 "$HERE/ttlcd.service" "$HOME/.config/systemd/user/ttlcd.service"
      systemctl --user daemon-reload
      systemctl --user enable --now ttlcd.service
      echo "✓ serviço de usuário ativo (systemctl --user status ttlcd)" ;;
    --sleep-hook)
      sudo install -m 755 "$HERE/ttlcd-sleep" /usr/lib/systemd/system-sleep/ttlcd
      echo "✓ painel apaga/acende com suspensão" ;;
  esac
done
echo "Abra pelo menu (TT LCD) ou rode: ttlcd"

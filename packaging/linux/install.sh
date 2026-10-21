#!/bin/sh
# ttlcd installer (per user). Usage:  ./install.sh [--service] [--sleep-hook]
#   binary  -> ~/.local/bin/ttlcd
#   menu    -> ~/.local/share/applications/ttlcd.desktop (+ icon)
#   udev    -> /etc/udev/rules.d/70-ttlcd.rules  (asks for sudo)
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
BIN="$HERE/ttlcd"
[ -f "$BIN" ] || BIN="$HERE/../../target/x86_64-unknown-linux-gnu/release/ttlcd"
[ -f "$BIN" ] || BIN="$HERE/../../target/release/ttlcd"
[ -f "$BIN" ] || { echo "ttlcd binary not found"; exit 1; }

mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/64x64/apps"
install -m 755 "$BIN" "$HOME/.local/bin/ttlcd"
if [ -f "$HERE/ffmpeg" ]; then
  mkdir -p "$HOME/.local/lib/ttlcd"
  install -m 755 "$HERE/ffmpeg" "$HOME/.local/lib/ttlcd/ffmpeg"
  echo "✓ bundled ffmpeg installed (videos)"
fi
install -m 644 "$HERE/ttlcd.desktop" "$HOME/.local/share/applications/ttlcd.desktop"
install -m 644 "$HERE/ttlcd.png" "$HOME/.local/share/icons/hicolor/64x64/apps/ttlcd.png"
echo "✓ ttlcd installed in ~/.local/bin (make sure it is on your PATH)"

# udev rule: must be named 70-* so logind's "uaccess" grants the logged-in user access
# (older versions installed 99-ttlcd.rules, which runs too late and left the LCD root-only)
if [ ! -f /etc/udev/rules.d/70-ttlcd.rules ] || [ -f /etc/udev/rules.d/99-ttlcd.rules ]; then
  echo "→ installing udev rule (LCD access without root)"
  sudo install -m 644 "$HERE/70-ttlcd.rules" /etc/udev/rules.d/70-ttlcd.rules
  sudo rm -f /etc/udev/rules.d/99-ttlcd.rules
  sudo udevadm control --reload-rules
  sudo udevadm trigger --action=change --subsystem-match=hidraw
  sudo udevadm settle
fi
# check access to the panel right away
for dev in /sys/class/hidraw/hidraw*; do
  if grep -qi "HID_ID=0003:0000264A" "$dev/device/uevent" 2>/dev/null; then
    node="/dev/$(basename "$dev")"
    if [ -r "$node" ] && [ -w "$node" ]; then
      echo "✓ LCD found at $node and accessible without root"
    else
      echo "! LCD found at $node but not accessible yet: log out and back in (or replug the cooler's USB)"
    fi
  fi
done

for a in "$@"; do
  case "$a" in
    --service)
      mkdir -p "$HOME/.config/systemd/user"
      install -m 644 "$HERE/ttlcd.service" "$HOME/.config/systemd/user/ttlcd.service"
      systemctl --user daemon-reload
      systemctl --user enable --now ttlcd.service
      echo "✓ user service enabled (systemctl --user status ttlcd)" ;;
    --sleep-hook)
      sudo install -m 755 "$HERE/ttlcd-sleep" /usr/lib/systemd/system-sleep/ttlcd
      echo "✓ panel turns off/on with suspend" ;;
  esac
done
echo "Open it from the menu (TT LCD) or run: ttlcd"

#!/usr/bin/env bash
# Build and install the native player for the current user (Linux).
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "$(readlink -f -- "${BASH_SOURCE[0]}")")/../.." && pwd)"
BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
APP_DIR="$DATA_DIR/applications"
ICON_DIR="$DATA_DIR/icons/hicolor"

if ! (command -v mpv >/dev/null 2>&1 || ldconfig -p 2>/dev/null | grep -q 'libmpv\.so'); then
    echo "缺少 libmpv 运行库。请先安装：sudo apt install mpv" >&2
    exit 1
fi

cd "$ROOT"
cargo build --release

mkdir -p "$BIN_DIR" "$APP_DIR" \
    "$ICON_DIR/scalable/apps" "$ICON_DIR/256x256/apps" "$ICON_DIR/512x512/apps"
install -m 755 target/release/soon-player "$BIN_DIR/soon-player"
install -m 644 assets/icons/soon-player.svg "$ICON_DIR/scalable/apps/soon-player.svg"
install -m 644 assets/icons/soon-player-256.png "$ICON_DIR/256x256/apps/soon-player.png"
install -m 644 assets/icons/soon-player.png "$ICON_DIR/512x512/apps/soon-player.png"
ICON_PNG="$ICON_DIR/256x256/apps/soon-player.png"
rm -f "$APP_DIR/soon-player.desktop"
sed -e "s|^Exec=soon-player|Exec=$BIN_DIR/soon-player|" \
    -e "s|^TryExec=soon-player|TryExec=$BIN_DIR/soon-player|" \
    -e "s|^Icon=soon-player|Icon=$ICON_PNG|" \
    packaging/linux/soon-player.desktop > "$APP_DIR/soon-player.desktop"
chmod 644 "$APP_DIR/soon-player.desktop"

# Clean up legacy `soon` installation and refresh Desktop shortcut if present.
rm -f "$BIN_DIR/soon" "$APP_DIR/soon.desktop"
if [ -d "$HOME/Desktop" ] && { [ -f "$HOME/Desktop/Soon.desktop" ] || [ -f "$HOME/Desktop/Soon Player.desktop" ]; }; then
    rm -f "$HOME/Desktop/Soon.desktop"
    install -m 755 "$APP_DIR/soon-player.desktop" "$HOME/Desktop/Soon Player.desktop"
    if command -v gio >/dev/null 2>&1; then
        gio set "$HOME/Desktop/Soon Player.desktop" metadata::trusted true 2>/dev/null || true
    fi
fi

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$ICON_DIR" >/dev/null 2>&1 || true
fi

echo "已安装："
echo "  命令：$BIN_DIR/soon-player"
echo "  图标：$ICON_PNG"
echo "  桌面：$APP_DIR/soon-player.desktop"
echo "运行：soon-player 视频文件"

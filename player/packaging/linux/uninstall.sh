#!/usr/bin/env bash
# Uninstall Soon Player for the current user (Linux).
# Pass --purge to also remove user settings (~/.config/soon-player).
set -euo pipefail

BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/soon-player"
APP_DIR="$DATA_DIR/applications"
ICON_DIR="$DATA_DIR/icons/hicolor"

rm -f \
    "$BIN_DIR/soon-player" \
    "$BIN_DIR/soon" \
    "$APP_DIR/soon-player.desktop" \
    "$APP_DIR/soon.desktop" \
    "$ICON_DIR/scalable/apps/soon-player.svg" \
    "$ICON_DIR/256x256/apps/soon-player.png" \
    "$ICON_DIR/512x512/apps/soon-player.png" \
    "$HOME/Desktop/Soon Player.desktop" \
    "$HOME/Desktop/Soon.desktop"

if [ "${1:-}" = "--purge" ]; then
    rm -rf "$CONFIG_DIR"
    echo "已删除配置目录：$CONFIG_DIR"
fi

if command -v update-desktop-database >/dev/null 2>&1 && [ -d "$APP_DIR" ]; then
    update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1 && [ -d "$ICON_DIR" ]; then
    gtk-update-icon-cache -f -t "$ICON_DIR" >/dev/null 2>&1 || true
fi

echo "已卸载 Soon Player。"
if [ "${1:-}" != "--purge" ] && [ -d "$CONFIG_DIR" ]; then
    echo "保留用户配置：$CONFIG_DIR（如需一并清除请运行 $0 --purge）"
fi

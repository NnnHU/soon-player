#!/usr/bin/env bash
# Build a macOS .app bundle.
# Set LIBMPV_DYLIB to a libmpv.dylib path to bundle it; otherwise the app
# expects libmpv.dylib in the system/Homebrew library paths.
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
cargo build --release

APP="$ROOT/dist/Soon Player.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Frameworks" "$APP/Contents/Resources"
cp target/release/soon-player "$APP/Contents/MacOS/soon-player"
cp packaging/macos/Info.plist "$APP/Contents/Info.plist"

if command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1 && [ -f assets/icons/soon-player.png ]; then
    ICONSET="$ROOT/dist/soon-player.iconset"
    rm -rf "$ICONSET"
    mkdir -p "$ICONSET"
    for sz in 16 32 128 256 512; do
        sips -z "$sz" "$sz" assets/icons/soon-player.png --out "$ICONSET/icon_${sz}x${sz}.png" >/dev/null
        sz2=$((sz * 2))
        [ "$sz2" -le 512 ] && sips -z "$sz2" "$sz2" assets/icons/soon-player.png --out "$ICONSET/icon_${sz}x${sz}@2x.png" >/dev/null || true
    done
    iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/soon-player.icns"
    rm -rf "$ICONSET"
fi

if [ -n "${LIBMPV_DYLIB:-}" ] && [ -f "$LIBMPV_DYLIB" ]; then
    cp "$LIBMPV_DYLIB" "$APP/Contents/Frameworks/libmpv.dylib"
    install_name_tool -add_rpath "@executable_path/../Frameworks" "$APP/Contents/MacOS/soon-player" 2>/dev/null || true
    codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true
else
    echo "提示：未设置 LIBMPV_DYLIB，未打包 libmpv.dylib。"
    echo "      可安装 Homebrew mpv（提供 libmpv），或设置 LIBMPV_DYLIB 重新打包。"
fi

echo "已生成：$APP"

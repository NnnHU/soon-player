#!/usr/bin/env bash
# 统计“当前 mpv+uosc 基线”和“新播放器前端”的手写代码行数。
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "$(readlink -f -- "${BASH_SOURCE[0]}")")/../.." && pwd)"
PLAYER="$ROOT/player"

count_files() {
    if [ "$#" -eq 0 ]; then
        echo 0
        return
    fi
    cat "$@" | wc -l
}

if [ -d "$ROOT/legacy-mpv" ]; then
    mapfile -t uosc_files < <(find "$ROOT/legacy-mpv/config/scripts/uosc" -name '*.lua' -type f 2>/dev/null | sort)
    mapfile -t conf_files < <(printf '%s\n' \
        "$ROOT/legacy-mpv/config/mpv.conf" \
        "$ROOT/legacy-mpv/config/input.conf" \
        "$ROOT/legacy-mpv/config/script-opts/uosc.conf")
    uosc_lines=$(count_files "${uosc_files[@]}")
    conf_lines=$(count_files "${conf_files[@]}")
else
    # The old mpv + uosc archive is not published; use its recorded line counts.
    uosc_lines=10680
    conf_lines=431
fi
baseline=$((uosc_lines + conf_lines))

mapfile -t new_files < <(find "$PLAYER/src" -name '*.rs' -type f | sort)
new_lines=$(count_files "${new_files[@]}")
target=$((baseline / 2))

echo "基线（uosc Lua + 配置） : $baseline 行"
echo "  其中 uosc Lua          : $uosc_lines 行"
echo "  其中 mpv/input/uosc 配置: $conf_lines 行"
echo "新播放器手写 Rust 代码    : $new_lines 行"
echo "目标（基线 50%）          : $target 行"
if [ "$new_lines" -le "$target" ]; then
    echo "结果：PASS（代码量为基线的 $(awk -v n="$new_lines" -v b="$baseline" 'BEGIN { printf "%.1f%%", (n / b) * 100 }')）"
else
    echo "结果：FAIL（超出目标 $((new_lines - target)) 行）"
    exit 1
fi

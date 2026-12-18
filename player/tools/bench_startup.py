#!/usr/bin/env python3
"""Startup benchmark for mpv+uosc vs soon-player.

By default this runs both players inside a nested Xephyr display, so repeated
test windows do not flash on your real desktop. Use --direct to run on the
current DISPLAY (this will open visible windows).
"""
from __future__ import annotations

import argparse
import os
import re
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PLAYER = ROOT / "target" / "release" / "soon-player"
VIDEO = Path("/tmp/soon-bench-one-frame.mp4")
DISPLAY = ":42"


def ensure_video() -> None:
    if VIDEO.exists():
        return
    before = time.time()
    subprocess.run(
        [
            "ffmpeg", "-hide_banner", "-loglevel", "error", "-y",
            "-f", "lavfi", "-i", "testsrc2=size=1920x1080:rate=60",
            "-frames:v", "1", "-c:v", "libx264", "-preset", "ultrafast",
            "-pix_fmt", "yuv420p", str(VIDEO),
        ],
        check=True,
    )
    print(f"generated {VIDEO} in {time.time() - before:.1f}s")


def run_once(cmd: list[str], env: dict[str, str], timeout: float = 30.0) -> tuple[float, float | None, str]:
    start = time.perf_counter()
    proc = subprocess.run(cmd, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout)
    wall_ms = (time.perf_counter() - start) * 1000.0
    text = proc.stderr.decode(errors="replace") + proc.stdout.decode(errors="replace")
    internal = None
    match = re.search(r"FIRST_FRAME_MS\s+([0-9.]+)", text)
    if match:
        internal = float(match.group(1))
    else:
        # mpv --msg-time logs: [  0.579586] VO: [gpu] ...
        for line in text.splitlines():
            if "VO: [gpu]" in line:
                ts = re.match(r"\s*\[\s*([0-9.]+)\]", line)
                if ts:
                    internal = float(ts.group(1)) * 1000.0
                    break
    return wall_ms, internal, text


def summarize(name: str, walls: list[float], internals: list[float]) -> float:
    wall_med = statistics.median(walls)
    print(f"\n{name}")
    print(f"  wall median : {wall_med:8.1f} ms  (min {min(walls):.1f}, max {max(walls):.1f})")
    if internals:
        print(f"  first frame : {statistics.median(internals):8.1f} ms  (min {min(internals):.1f}, max {max(internals):.1f})")
    return wall_med


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--direct", action="store_true", help="use the current DISPLAY instead of Xephyr")
    args = parser.parse_args()

    ensure_video()
    if not PLAYER.exists():
        print(f"missing {PLAYER}; run: cargo build --release", file=sys.stderr)
        return 1

    xephyr = None
    env = dict(os.environ)
    if not args.direct:
        xephyr = subprocess.Popen(
            ["Xephyr", DISPLAY, "-screen", "1280x720", "-ac", "-noreset", "-br"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        time.sleep(1.2)
        env["DISPLAY"] = DISPLAY
        print(f"using Xephyr {DISPLAY} (no flashing on the real desktop)")
    else:
        print(f"using current DISPLAY={env.get('DISPLAY')} (visible windows)")

    home = os.path.expanduser("~")
    baseline = [
        "mpv", f"--config-dir={home}/.config/mpv", "--msg-time", "--msg-level=all=info",
        "--frames=1", "--no-audio", "--keep-open=no", "--idle=no",
        "--force-window=no", str(VIDEO),
    ]
    candidate = [str(PLAYER), "--benchmark-first-frame", "--no-single-instance", str(VIDEO)]

    try:
        base_walls, base_internal = [], []
        new_walls, new_internal = [], []
        for _ in range(args.runs):
            wall, internal, _ = run_once(baseline, env)
            base_walls.append(wall)
            if internal is not None:
                base_internal.append(internal)
            wall, internal, _ = run_once(candidate, env)
            new_walls.append(wall)
            if internal is not None:
                new_internal.append(internal)
    finally:
        if xephyr is not None and xephyr.poll() is None:
            xephyr.terminate()
            try:
                xephyr.wait(timeout=2)
            except subprocess.TimeoutExpired:
                xephyr.kill()

    base_wall = summarize("mpv + uosc", base_walls, base_internal)
    new_wall = summarize("soon-player", new_walls, new_internal)
    print("\nwall ratio new/baseline = %.2f (target <= 0.50)" % (new_wall / base_wall))
    if base_internal and new_internal:
        ratio = statistics.median(new_internal) / statistics.median(base_internal)
        print("first-frame ratio new/baseline = %.2f (target <= 0.50)" % ratio)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

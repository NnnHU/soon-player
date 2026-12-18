#!/usr/bin/env python3
"""Generate Soon Player Chinese ink-wash icons (SVG, PNG, ICO, 64x64 RGBA)."""
from __future__ import annotations

import math
from pathlib import Path

import cairo
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "icons"
OUT.mkdir(parents=True, exist_ok=True)


def rounded_rect_path(ctx: cairo.Context, x: float, y: float, w: float, h: float, r: float) -> None:
    ctx.new_sub_path()
    ctx.arc(x + w - r, y + r, r, -math.pi / 2, 0)
    ctx.arc(x + w - r, y + h - r, r, 0, math.pi / 2)
    ctx.arc(x + r, y + h - r, r, math.pi / 2, math.pi)
    ctx.arc(x + r, y + r, r, math.pi, 3 * math.pi / 2)
    ctx.close_path()


def enso_points(cx: float, cy: float, radius: float, scale: float, steps: int = 180):
    """Organic enso brush outline with rounded entry (藏锋) and tapered flying-white tail."""
    start_a = -math.pi * 0.66
    sweep = math.pi * 1.86
    outer: list[tuple[float, float]] = []
    inner: list[tuple[float, float]] = []
    for i in range(steps + 1):
        t = i / steps
        a = start_a + sweep * t
        # Smooth semicircular brush-head entry (藏锋), organic belly, graceful taper
        if t < 0.055:
            u = t / 0.055
            pressure = math.sqrt(max(0.0, 1.0 - (1.0 - u) ** 2)) * 0.94
        elif t < 0.68:
            pressure = 0.94 + 0.12 * math.sin((t - 0.055) * 4.5) - 0.06 * math.cos(t * 11.0)
        else:
            u = (t - 0.68) / 0.32
            pressure = max(0.03, 0.88 * (1.0 - u) ** 1.45)
        wobble = (1.6 * math.sin(t * 15.0) + 0.9 * math.cos(t * 8.0)) * scale
        half_w = (22.5 * pressure) * scale
        r_mid = radius + wobble
        outer.append((cx + math.cos(a) * (r_mid + half_w), cy + math.sin(a) * (r_mid + half_w)))
        inner.append((cx + math.cos(a) * (r_mid - half_w), cy + math.sin(a) * (r_mid - half_w)))

    dry1, dry2 = [], []
    for i in range(int(steps * 0.62), int(steps * 0.92)):
        t = i / steps
        a = start_a + sweep * t
        dry1.append((cx + math.cos(a) * (radius + 5.0 * scale), cy + math.sin(a) * (radius + 5.0 * scale)))
    for i in range(int(steps * 0.72), int(steps * 0.96)):
        t = i / steps
        a = start_a + sweep * t
        dry2.append((cx + math.cos(a) * (radius - 3.5 * scale), cy + math.sin(a) * (radius - 3.5 * scale)))

    return outer + list(reversed(inner)), dry1, dry2


def seal_glyph_path_512() -> str:
    """Extract pure vector SVG path of '瞬' in Noto Serif CJK SC Bold centered in the seal."""
    surf = cairo.ImageSurface(cairo.FORMAT_ARGB32, 512, 512)
    ctx = cairo.Context(surf)
    ctx.select_font_face("Noto Serif CJK SC", cairo.FONT_SLANT_NORMAL, cairo.FONT_WEIGHT_BOLD)
    ctx.set_font_size(52.0)
    ext = ctx.text_extents("瞬")
    sx, sy, sw = 340.0, 324.0, 88.0
    tx = sx + (sw - ext.width) / 2.0 - ext.x_bearing
    ty = sy + (sw - ext.height) / 2.0 - ext.y_bearing
    ctx.move_to(tx, ty)
    ctx.text_path("瞬")
    parts: list[str] = []
    for kind, pts in ctx.copy_path():
        if kind == cairo.PATH_MOVE_TO:
            parts.append(f"M {pts[0]:.2f} {pts[1]:.2f}")
        elif kind == cairo.PATH_LINE_TO:
            parts.append(f"L {pts[0]:.2f} {pts[1]:.2f}")
        elif kind == cairo.PATH_CURVE_TO:
            parts.append(f"C {pts[0]:.2f} {pts[1]:.2f}, {pts[2]:.2f} {pts[3]:.2f}, {pts[4]:.2f} {pts[5]:.2f}")
        elif kind == cairo.PATH_CLOSE_PATH:
            parts.append("Z")
    return " ".join(parts)


def render_png(size: int) -> Image.Image:
    surf = cairo.ImageSurface(cairo.FORMAT_ARGB32, size, size)
    ctx = cairo.Context(surf)
    s = size / 512.0

    pad = 20.0 * s
    w = size - 2 * pad
    r = 108.0 * s
    rounded_rect_path(ctx, pad, pad, w, w, r)
    ctx.save()
    ctx.clip()

    # Aged xuan paper (熟宣) radial warm backdrop
    bg = cairo.RadialGradient(size * 0.36, size * 0.28, 30 * s, size * 0.5, size * 0.52, size * 0.72)
    bg.add_color_stop_rgb(0.0, 0.96, 0.94, 0.89)
    bg.add_color_stop_rgb(0.62, 0.91, 0.88, 0.815)
    bg.add_color_stop_rgb(1.0, 0.84, 0.80, 0.725)
    ctx.set_source(bg)
    ctx.paint()

    # Subtle ink-bleed aura behind enso
    aura = cairo.RadialGradient(256 * s, 246 * s, 95 * s, 256 * s, 246 * s, 195 * s)
    aura.add_color_stop_rgba(0.0, 0.16, 0.19, 0.21, 0.0)
    aura.add_color_stop_rgba(0.6, 0.16, 0.19, 0.21, 0.06)
    aura.add_color_stop_rgba(1.0, 0.16, 0.19, 0.21, 0.0)
    ctx.set_source(aura)
    ctx.paint()

    # Distant mountain silhouette (远峰)
    ctx.new_path()
    ctx.move_to(0, size)
    ctx.line_to(0, 344 * s)
    ctx.line_to(62 * s, 294 * s)
    ctx.curve_to(92 * s, 272 * s, 118 * s, 286 * s, 152 * s, 326 * s)
    ctx.curve_to(215 * s, 355 * s, 285 * s, 348 * s, 348 * s, 314 * s)
    ctx.curve_to(396 * s, 286 * s, 434 * s, 266 * s, 472 * s, 298 * s)
    ctx.line_to(512 * s, 322 * s)
    ctx.line_to(512 * s, size)
    ctx.close_path()
    m1 = cairo.LinearGradient(0, 270 * s, 0, size)
    m1.add_color_stop_rgba(0.0, 0.21, 0.26, 0.28, 0.26)
    m1.add_color_stop_rgba(0.55, 0.21, 0.26, 0.28, 0.07)
    m1.add_color_stop_rgba(1.0, 0.21, 0.26, 0.28, 0.0)
    ctx.set_source(m1)
    ctx.fill()

    # Misty white band between far and near mountains (云岚)
    mist = cairo.LinearGradient(0, 330 * s, 0, 420 * s)
    mist.add_color_stop_rgba(0.0, 0.95, 0.93, 0.88, 0.0)
    mist.add_color_stop_rgba(0.45, 0.95, 0.93, 0.88, 0.55)
    mist.add_color_stop_rgba(1.0, 0.95, 0.93, 0.88, 0.0)
    ctx.set_source(mist)
    ctx.rectangle(0, 330 * s, size, 95 * s)
    ctx.fill()

    # Near ink mountain ridge (近峦)
    ctx.new_path()
    ctx.move_to(0, size)
    ctx.line_to(0, 416 * s)
    ctx.curve_to(72 * s, 382 * s, 134 * s, 368 * s, 206 * s, 404 * s)
    ctx.curve_to(272 * s, 436 * s, 355 * s, 408 * s, 436 * s, 378 * s)
    ctx.curve_to(472 * s, 364 * s, 495 * s, 372 * s, 512 * s, 384 * s)
    ctx.line_to(512 * s, size)
    ctx.close_path()
    m2 = cairo.LinearGradient(0, 366 * s, 0, size)
    m2.add_color_stop_rgba(0.0, 0.12, 0.14, 0.16, 0.34)
    m2.add_color_stop_rgba(1.0, 0.12, 0.14, 0.16, 0.11)
    ctx.set_source(m2)
    ctx.fill()

    # Enso ink-brush ring
    cx, cy = 254.0 * s, 246.0 * s
    ring_pts, dry1, dry2 = enso_points(cx, cy, 144.0 * s, s)
    ctx.new_path()
    ctx.move_to(*ring_pts[0])
    for pt in ring_pts[1:]:
        ctx.line_to(*pt)
    ctx.close_path()
    grad = cairo.LinearGradient(cx - 144 * s, cy - 144 * s, cx + 144 * s, cy + 144 * s)
    grad.add_color_stop_rgba(0.0, 0.08, 0.085, 0.095, 0.96)
    grad.add_color_stop_rgba(0.58, 0.13, 0.14, 0.155, 0.92)
    grad.add_color_stop_rgba(1.0, 0.23, 0.24, 0.26, 0.72)
    ctx.set_source(grad)
    ctx.fill()

    # Flying-white dry brush streaks (飞白)
    ctx.set_line_cap(cairo.LINE_CAP_ROUND)
    for dry, lw, alpha in ((dry1, 3.8 * s, 0.52), (dry2, 2.4 * s, 0.42)):
        ctx.set_source_rgba(0.93, 0.90, 0.84, alpha)
        ctx.set_line_width(lw)
        ctx.new_path()
        ctx.move_to(*dry[0])
        for pt in dry[1:]:
            ctx.line_to(*pt)
        ctx.stroke()

    # Ink play triangle (optically centered, gentle calligraphic curves)
    p1 = (cx - 46.0 * s, cy - 66.0 * s)
    p2 = (cx - 46.0 * s, cy + 66.0 * s)
    p3 = (cx + 74.0 * s, cy)
    ctx.new_path()
    ctx.move_to(p1[0], p1[1] + 10 * s)
    ctx.curve_to(p1[0] - 4 * s, p1[1] - 4 * s, p1[0] + 6 * s, p1[1] - 7 * s, p1[0] + 16 * s, p1[1] - 1 * s)
    ctx.curve_to(cx + 12 * s, cy - 36 * s, cx + 46 * s, cy - 18 * s, p3[0] - 6 * s, p3[1] - 6 * s)
    ctx.curve_to(p3[0] + 7 * s, p3[1] - 1 * s, p3[0] + 7 * s, p3[1] + 5 * s, p3[0] - 6 * s, p3[1] + 10 * s)
    ctx.curve_to(cx + 44 * s, cy + 24 * s, cx + 10 * s, cy + 40 * s, p2[0] + 16 * s, p2[1] + 1 * s)
    ctx.curve_to(p2[0] + 4 * s, p2[1] + 7 * s, p2[0] - 4 * s, p2[1] + 3 * s, p2[0], p2[1] - 10 * s)
    ctx.curve_to(p1[0] + 2 * s, cy + 16 * s, p1[0] + 2 * s, cy - 16 * s, p1[0], p1[1] + 10 * s)
    ctx.close_path()
    tri_grad = cairo.LinearGradient(p1[0], p1[1], p3[0], p2[1])
    tri_grad.add_color_stop_rgb(0.0, 0.09, 0.095, 0.105)
    tri_grad.add_color_stop_rgb(1.0, 0.20, 0.21, 0.225)
    ctx.set_source(tri_grad)
    ctx.fill()

    # Traditional cinnabar chop seal (朱砂印章 「瞬」)
    sx, sy, sw = 340.0 * s, 324.0 * s, 88.0 * s
    rounded_rect_path(ctx, sx, sy, sw, sw, 14.0 * s)
    seal_grad = cairo.LinearGradient(sx, sy, sx + sw, sy + sw)
    seal_grad.add_color_stop_rgb(0.0, 0.79, 0.23, 0.17)
    seal_grad.add_color_stop_rgb(1.0, 0.65, 0.16, 0.12)
    ctx.set_source(seal_grad)
    ctx.fill()

    ctx.set_source_rgba(0.96, 0.94, 0.89, 0.90)
    ctx.set_line_width(3.6 * s)
    rounded_rect_path(ctx, sx + 8.5 * s, sy + 8.5 * s, sw - 17 * s, sw - 17 * s, 6.5 * s)
    ctx.stroke()

    ctx.select_font_face("Noto Serif CJK SC", cairo.FONT_SLANT_NORMAL, cairo.FONT_WEIGHT_BOLD)
    ctx.set_font_size(52.0 * s)
    ext = ctx.text_extents("瞬")
    tx = sx + (sw - ext.width) / 2.0 - ext.x_bearing
    ty = sy + (sw - ext.height) / 2.0 - ext.y_bearing
    ctx.set_source_rgba(0.97, 0.95, 0.90, 0.96)
    ctx.move_to(tx, ty)
    ctx.show_text("瞬")

    ctx.restore()

    # Subtle outer ink hairline border
    rounded_rect_path(ctx, pad + 1.5 * s, pad + 1.5 * s, w - 3 * s, w - 3 * s, r - 1.5 * s)
    ctx.set_source_rgba(0.14, 0.14, 0.15, 0.22)
    ctx.set_line_width(3.0 * s)
    ctx.stroke()

    surf.flush()
    buf = bytes(surf.get_data())
    return Image.frombuffer("RGBA", (size, size), buf, "raw", "BGRA", 0, 1).copy()


def build_svg() -> str:
    ring_pts, dry1, dry2 = enso_points(254.0, 246.0, 144.0, 1.0, steps=140)
    ring_d = "M " + " L ".join(f"{x:.1f} {y:.1f}" for x, y in ring_pts) + " Z"
    dry1_d = "M " + " L ".join(f"{x:.1f} {y:.1f}" for x, y in dry1)
    dry2_d = "M " + " L ".join(f"{x:.1f} {y:.1f}" for x, y in dry2)
    glyph_d = seal_glyph_path_512()

    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">
  <defs>
    <clipPath id="card">
      <rect x="20" y="20" width="472" height="472" rx="108" ry="108"/>
    </clipPath>
    <radialGradient id="paper" cx="36%" cy="28%" r="72%">
      <stop offset="0%" stop-color="#f5f0e3"/>
      <stop offset="62%" stop-color="#e8e0d0"/>
      <stop offset="100%" stop-color="#d6ccb9"/>
    </radialGradient>
    <radialGradient id="aura" cx="50%" cy="48%" r="38%">
      <stop offset="0%" stop-color="#293036" stop-opacity="0"/>
      <stop offset="60%" stop-color="#293036" stop-opacity="0.06"/>
      <stop offset="100%" stop-color="#293036" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="m1" x1="0" y1="270" x2="0" y2="512" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#364247" stop-opacity="0.26"/>
      <stop offset="55%" stop-color="#364247" stop-opacity="0.07"/>
      <stop offset="100%" stop-color="#364247" stop-opacity="0"/>
    </linearGradient>
    <linearGradient id="mist" x1="0" y1="330" x2="0" y2="420" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#f2ede0" stop-opacity="0"/>
      <stop offset="45%" stop-color="#f2ede0" stop-opacity="0.55"/>
      <stop offset="100%" stop-color="#f2ede0" stop-opacity="0"/>
    </linearGradient>
    <linearGradient id="m2" x1="0" y1="366" x2="0" y2="512" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#1f2429" stop-opacity="0.34"/>
      <stop offset="100%" stop-color="#1f2429" stop-opacity="0.11"/>
    </linearGradient>
    <linearGradient id="ink" x1="110" y1="102" x2="398" y2="390" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#141618" stop-opacity="0.96"/>
      <stop offset="58%" stop-color="#212427" stop-opacity="0.92"/>
      <stop offset="100%" stop-color="#3b3d42" stop-opacity="0.72"/>
    </linearGradient>
    <linearGradient id="tri" x1="208" y1="180" x2="328" y2="312" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#17181b"/>
      <stop offset="100%" stop-color="#33363a"/>
    </linearGradient>
    <linearGradient id="seal" x1="340" y1="324" x2="428" y2="412" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#c93b2b"/>
      <stop offset="100%" stop-color="#a6291f"/>
    </linearGradient>
  </defs>
  <g clip-path="url(#card)">
    <rect x="0" y="0" width="512" height="512" fill="url(#paper)"/>
    <rect x="0" y="0" width="512" height="512" fill="url(#aura)"/>
    <path d="M 0 512 L 0 344 L 62 294 C 92 272, 118 286, 152 326 C 215 355, 285 348, 348 314 C 396 286, 434 266, 472 298 L 512 322 L 512 512 Z" fill="url(#m1)"/>
    <rect x="0" y="330" width="512" height="95" fill="url(#mist)"/>
    <path d="M 0 512 L 0 416 C 72 382, 134 368, 206 404 C 272 436, 355 408, 436 378 C 472 364, 495 372, 512 384 L 512 512 Z" fill="url(#m2)"/>
    <path d="{ring_d}" fill="url(#ink)"/>
    <path d="{dry1_d}" fill="none" stroke="#ede6d6" stroke-opacity="0.52" stroke-width="3.8" stroke-linecap="round"/>
    <path d="{dry2_d}" fill="none" stroke="#ede6d6" stroke-opacity="0.42" stroke-width="2.4" stroke-linecap="round"/>
    <path d="M 208 190 C 204 176, 214 173, 224 179 C 266 210, 300 228, 322 240 C 335 245, 335 251, 322 256 C 298 270, 264 286, 224 313 C 212 319, 204 315, 208 302 C 210 262, 210 230, 208 190 Z" fill="url(#tri)"/>
    <rect x="340" y="324" width="88" height="88" rx="14" ry="14" fill="url(#seal)"/>
    <rect x="348.5" y="332.5" width="71" height="71" rx="6.5" ry="6.5" fill="none" stroke="#f5f0e3" stroke-opacity="0.90" stroke-width="3.6"/>
    <path d="{glyph_d}" fill="#f7f2e6" fill-opacity="0.96"/>
  </g>
  <rect x="21.5" y="21.5" width="469" height="469" rx="106.5" ry="106.5" fill="none" stroke="#242426" stroke-opacity="0.22" stroke-width="3"/>
</svg>
'''


def main() -> None:
    (OUT / "soon-player.svg").write_text(build_svg(), encoding="utf-8")
    img512 = render_png(512)
    img512.save(OUT / "soon-player.png")
    img256 = img512.resize((256, 256), Image.Resampling.LANCZOS)
    img256.save(OUT / "soon-player-256.png")
    img512.save(
        OUT / "soon-player.ico",
        format="ICO",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    img64 = img512.resize((64, 64), Image.Resampling.LANCZOS)
    (OUT / "soon-player-64.rgba").write_bytes(img64.tobytes("raw", "RGBA"))
    print("Generated refined ink-wash icons in", OUT)


if __name__ == "__main__":
    main()

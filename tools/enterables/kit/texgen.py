"""Procedural CC0 texture generator for the Tetra Walk-In Kit.

Everything written by this module is original generated art dedicated to the
public domain under CC0 1.0.  No external images, fonts-as-art or assets are
downloaded.  Text is rasterised with the operating system's Georgia / Segoe UI
fonts for signs and lore posters (text itself is original Tetra-flavoured copy).

Run with any Python 3 that has Pillow + numpy (both are in the bundled runtime):
    python tools/enterables/kit/texgen.py
Outputs JPEG/PNG files into tools/enterables/textures/.
"""
from __future__ import annotations

import math
import os
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

KIT_DIR = Path(__file__).resolve().parent
TOOL_ROOT = KIT_DIR.parent
TEX_DIR = TOOL_ROOT / "textures"

FONTS = {
    "serif": [r"C:\Windows\Fonts\georgia.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf"],
    "serif_b": [r"C:\Windows\Fonts\georgiab.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf"],
    "sans": [r"C:\Windows\Fonts\segoeui.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"],
    "sans_b": [r"C:\Windows\Fonts\segoeuib.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"],
    "mono": [r"C:\Windows\Fonts\consola.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"],
    "mono_b": [r"C:\Windows\Fonts\consolab.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf"],
}


def font(kind, size):
    for p in FONTS[kind]:
        if os.path.exists(p):
            try:
                return ImageFont.truetype(p, size)
            except Exception:
                pass
    return ImageFont.load_default(size=size)


# ----------------------------------------------------------------------------
# small numeric helpers
# ----------------------------------------------------------------------------
def _np_img(arr):
    return Image.fromarray((np.clip(arr, 0.0, 1.0) * 255.0 + 0.5).astype(np.uint8), "RGB")


def _to_arr(img):
    return np.asarray(img.convert("RGB"), dtype=np.float32) / 255.0


def _save(img, name, quality=88):
    TEX_DIR.mkdir(parents=True, exist_ok=True)
    path = TEX_DIR / name
    if name.lower().endswith((".jpg", ".jpeg")):
        img.convert("RGB").save(path, "JPEG", quality=quality, subsampling=1, optimize=True)
    else:
        img.convert("RGB").save(path, "PNG", optimize=True)
    return path


def periodic_noise(size, cells, rng, octaves=3, persist=0.55, resample=Image.Resampling.BICUBIC):
    """Seamlessly tiling value noise in [0, 1].  ``cells`` = (cy, cx) or scalar."""
    if isinstance(cells, int):
        cells = (cells, cells)
    cy, cx = cells
    total = np.zeros((size, size), dtype=np.float32)
    amp = 1.0
    norm = 0.0
    for o in range(octaves):
        gy = max(1, int(round(cy * (2 ** o))))
        gx = max(1, int(round(cx * (2 ** o))))
        grid = rng.random((gy, gx)).astype(np.float32)
        tiled = np.tile(grid, (3, 3))
        im = Image.fromarray((tiled * 255).astype(np.uint8), "L")
        big = im.resize((size * 3, size * 3), resample)
        arr = np.asarray(big, dtype=np.float32)[size:2 * size, size:2 * size] / 255.0
        total += amp * arr
        norm += amp
        amp *= persist
    return total / norm


def _grad(y0, y1, x0, x1, size):
    """Vertical gradient field over a size x size image (values 0..1 along y)."""
    yy = np.linspace(0.0, 1.0, size, dtype=np.float32)[:, None]
    return y0 + (y1 - y0) * yy + np.zeros((1, size), dtype=np.float32)


def _rgb(hexstr):
    hexstr = hexstr.lstrip("#")
    return np.array([int(hexstr[i:i + 2], 16) / 255.0 for i in (0, 2, 4)], dtype=np.float32)


def _mix(a, b, t):
    return a * (1.0 - t[..., None]) + b * t[..., None]


def _add_grain(rgb, rng, amount=0.035, blur=0.0):
    n = rng.normal(0.0, 1.0, rgb.shape[:2]).astype(np.float32)
    if blur > 0:
        n = np.asarray(Image.fromarray(((n * 0.5 + 0.5).clip(0, 1) * 255).astype(np.uint8)).filter(
            ImageFilter.GaussianBlur(blur)), dtype=np.float32) / 127.5 - 1.0
    return rgb + n[..., None] * amount


# ----------------------------------------------------------------------------
# tiling plaster / masonry
# ----------------------------------------------------------------------------
def make_plaster(name, base, shade, seed, streaks=True):
    rng = np.random.default_rng(seed)
    S = 512
    base = np.array(base, dtype=np.float32)
    shade = np.array(shade, dtype=np.float32)
    lo = periodic_noise(S, 3, rng, 4)
    mid = periodic_noise(S, 12, rng, 3)
    hi = periodic_noise(S, 56, rng, 2)
    rgb = np.broadcast_to(base, (S, S, 3)).copy()
    rgb *= (0.84 + 0.28 * lo[..., None])
    rgb = _mix(rgb, np.broadcast_to(shade, (S, S, 3)), np.clip((mid - 0.50) * 1.8, 0, 1) * 0.55)
    if streaks:
        vert = periodic_noise(S, (2, 40), rng, 2) - 0.5
        rgb += vert[..., None] * 0.045
    rgb += (hi[..., None] - 0.5) * 0.08
    # sparse dark pores / trowel pits
    pits = rng.random((S, S)) < 0.0018
    rgb[pits] *= 0.72
    # a few hairline cracks
    pil = _np_img(rgb)
    d = ImageDraw.Draw(pil, "RGBA")
    for _ in range(3):
        x = rng.integers(40, S - 40)
        y = rng.integers(40, S - 40)
        pts = [(x, y)]
        for _ in range(rng.integers(4, 9)):
            x += rng.integers(-12, 13)
            y += rng.integers(5, 16)
            pts.append((x, y))
        d.line(pts, fill=(60, 48, 36, 46), width=1)
    rgb = _add_grain(_to_arr(pil), rng, 0.018)
    return _save(_np_img(rgb), name)


def make_brick(name, seed):
    rng = np.random.default_rng(seed)
    S = 512
    rows, cols = 16, 8
    rh, cw = S // rows, S // cols
    yy, xx = np.mgrid[0:S, 0:S]
    row = yy // rh
    off = (row % 2) * (cw // 2)
    bx = (xx + off) % cw
    by = yy % rh
    col = ((xx + off) % S) // cw
    mortar = (bx < 3) | (by < 3)
    bid = (row * cols + col).astype(np.int32)
    tone = rng.random(rows * cols).astype(np.float32)[bid]
    hue = rng.random(rows * cols).astype(np.float32)[bid]
    base = np.array((0.56, 0.30, 0.21), dtype=np.float32)
    light = np.array((0.72, 0.43, 0.29), dtype=np.float32)
    dark = np.array((0.34, 0.17, 0.13), dtype=np.float32)
    rgb = _mix(np.broadcast_to(dark, (S, S, 3)), np.broadcast_to(light, (S, S, 3)), tone)
    rgb = _mix(rgb, np.broadcast_to(base, (S, S, 3)), hue * 0.45)
    # edge bevel lighting inside each brick
    rgb += (((bx >= 3) & (bx < 6)) | ((by >= 3) & (by < 6)))[..., None] * 0.07
    rgb -= (((bx >= cw - 3) & (bx < cw)) | ((by >= rh - 3) & (by < rh)))[..., None] * 0.08
    mort = np.array((0.60, 0.55, 0.47), dtype=np.float32)
    rgb = np.where(mortar[..., None], mort * (0.85 + 0.25 * periodic_noise(S, 20, rng, 2)[..., None]), rgb)
    rgb = _add_grain(rgb, rng, 0.045)
    rgb *= (0.86 + 0.26 * periodic_noise(S, 4, rng, 3))[..., None]
    return _save(_np_img(rgb), name)


def make_stone(name, seed):
    rng = np.random.default_rng(seed)
    S = 512
    rows = 5
    rh = S // rows
    rgb = np.zeros((S, S, 3), dtype=np.float32)
    rgb[:] = np.array((0.25, 0.23, 0.20), dtype=np.float32)  # mortar
    base = np.array((0.50, 0.47, 0.42), dtype=np.float32)
    for r in range(rows):
        y0, y1 = r * rh, (r + 1) * rh
        widths = []
        remaining = S
        while remaining > 0:
            w = int(rng.integers(66, 150))
            if remaining - w < 64:
                w = remaining
            widths.append(w)
            remaining -= w
        x = int(rng.integers(0, 40))
        for w in widths:
            for shift in (0, -S):
                xa, xb = x + shift + 3, x + shift + w - 2
                if xb <= 0 or xa >= S:
                    continue
                xa, xb = max(0, xa), min(S, xb)
                tone = 0.72 + 0.42 * rng.random()
                tint = rng.random(3).astype(np.float32) * 0.08
                block = np.clip(base * tone + (tint - 0.04), 0, 1)
                rgb[y0 + 3:y1 - 2, xa:xb] = block
                # bevel light / shadow
                rgb[y0 + 3:y0 + 6, xa:xb] = np.clip(rgb[y0 + 3:y0 + 6, xa:xb] * 1.16, 0, 1)
                rgb[y1 - 5:y1 - 2, xa:xb] *= 0.72
                rgb[y0 + 3:y1 - 2, xa:xa + 3] *= 1.10
                rgb[y0 + 3:y1 - 2, xb - 3:xb] *= 0.76
            x += w
    n = periodic_noise(S, (18, 9), rng, 3)
    rgb *= (0.80 + 0.40 * n)[..., None]
    rgb = _add_grain(rgb, rng, 0.05)
    # mossy damp patches near mortar
    moss = np.clip(periodic_noise(S, 4, rng, 3) - 0.58, 0, 1) * 1.6
    rgb = _mix(rgb, np.broadcast_to(np.array((0.27, 0.33, 0.19), dtype=np.float32), (S, S, 3)), moss * 0.35)
    return _save(_np_img(rgb), name)


# ----------------------------------------------------------------------------
# timber
# ----------------------------------------------------------------------------
def _wood_grain(S, rng, long_axis="x"):
    """Streaky anisotropic grain in [0,1]; streaks run along long_axis."""
    if long_axis == "x":
        a = periodic_noise(S, (34, 5), rng, 3)
        b = periodic_noise(S, (110, 9), rng, 2)
        c = periodic_noise(S, (8, 3), rng, 2)
    else:
        a = periodic_noise(S, (5, 34), rng, 3)
        b = periodic_noise(S, (9, 110), rng, 2)
        c = periodic_noise(S, (3, 8), rng, 2)
    return np.clip(a * 0.50 + b * 0.30 + c * 0.35, 0, 1)


def make_wood_floor(name, seed):
    rng = np.random.default_rng(seed)
    S = 512
    boards, bw = 8, 64
    yy, xx = np.mgrid[0:S, 0:S]
    board = xx // bw
    bx = xx % bw
    tone = rng.random(boards).astype(np.float32)[board]
    base_d = np.array((0.36, 0.24, 0.13), dtype=np.float32)
    base_l = np.array((0.62, 0.44, 0.26), dtype=np.float32)
    rgb = _mix(np.broadcast_to(base_d, (S, S, 3)), np.broadcast_to(base_l, (S, S, 3)), 0.25 + 0.65 * tone)
    grain = _wood_grain(S, rng, "y")
    rgb *= (0.78 + 0.44 * grain[..., None])
    # board seams (u edges) + staggered end joints
    rgb[bx < 2] *= 0.32
    rgb[bx == 2] *= 1.12
    for b in range(boards):
        jy = int(rng.integers(60, S - 60))
        rows = np.where(board == b)[0]
        # end joint: dark line segment across this board only
        sel = (board == b) & (np.abs(yy - jy) < 2)
        rgb[sel] *= 0.42
    # knots
    for _ in range(5):
        kx, ky = rng.integers(20, S - 20), rng.integers(20, S - 20)
        r2 = ((xx - kx) ** 2 + (yy - ky) ** 2)
        mask = r2 < 90
        rgb[mask] *= 0.72
    # worn lacquer highlight
    sheen = periodic_noise(S, 3, rng, 2)
    rgb *= (0.90 + 0.20 * sheen)[..., None]
    rgb = _add_grain(rgb, rng, 0.03)
    return _save(_np_img(rgb), name)


def make_wood_siding(name, seed):
    rng = np.random.default_rng(seed)
    S = 512
    boards, bh = 8, 64
    yy, xx = np.mgrid[0:S, 0:S]
    board = yy // bh
    by = yy % bh
    tone = rng.random(boards).astype(np.float32)[board]
    dark = np.array((0.27, 0.21, 0.15), dtype=np.float32)
    light = np.array((0.49, 0.39, 0.28), dtype=np.float32)
    rgb = _mix(np.broadcast_to(dark, (S, S, 3)), np.broadcast_to(light, (S, S, 3)), 0.2 + 0.7 * tone)
    grain = _wood_grain(S, rng, "x")
    rgb *= (0.74 + 0.50 * grain[..., None])
    # clapboard bevel: dark shadow at bottom of each board, highlight at top
    rgb[by < 5] *= 1.22
    rgb[by >= bh - 7] *= 0.55
    rgb[by == 0] *= 0.55
    # weather staining
    stain = periodic_noise(S, (5, 5), rng, 3)
    rgb = _mix(rgb, np.broadcast_to(np.array((0.30, 0.35, 0.27), dtype=np.float32), (S, S, 3)), np.clip(stain - 0.5, 0, 1) * 0.7)
    rgb = _add_grain(rgb, rng, 0.035)
    return _save(_np_img(rgb), name)


def make_wood_furniture(name, seed, dark=False):
    rng = np.random.default_rng(seed)
    S = 512
    if dark:
        d = np.array((0.17, 0.11, 0.065), dtype=np.float32)
        l = np.array((0.38, 0.26, 0.15), dtype=np.float32)
    else:
        d = np.array((0.34, 0.22, 0.115), dtype=np.float32)
        l = np.array((0.66, 0.46, 0.255), dtype=np.float32)
    grain = _wood_grain(S, rng, "x")
    fine = periodic_noise(S, (110, 14), rng, 2)
    t = np.clip((grain - 0.25) * 1.15 + (fine - 0.5) * 0.38, 0, 1)
    rgb = _mix(np.broadcast_to(d, (S, S, 3)), np.broadcast_to(l, (S, S, 3)), t)
    # long directional streaks
    streak = periodic_noise(S, (7, 64), rng, 2) - 0.5
    rgb += streak[..., None] * 0.07
    rgb = _add_grain(rgb, rng, 0.026)
    return _save(_np_img(rgb), name)


# ----------------------------------------------------------------------------
# roofing
# ----------------------------------------------------------------------------
def make_roof_terracotta(name, seed):
    rng = np.random.default_rng(seed)
    S = 512
    bg = (52, 30, 20)
    img = Image.new("RGB", (S, S), bg)
    d = ImageDraw.Draw(img, "RGBA")
    rows, cols = 8, 8
    cw, ch = S // cols, S // rows
    for r in range(rows + 1):
        y0 = r * ch
        off = cw // 2 if r % 2 else 0
        for c in range(-1, cols + 1):
            x0 = c * cw + off
            tone = rng.random()
            col = (
                int((0.46 + 0.30 * tone) * 255),
                int((0.22 + 0.17 * tone) * 255),
                int((0.13 + 0.10 * tone) * 255),
            )
            # tile body (rounded bottom) overlapping the next row
            d.rounded_rectangle([x0 + 3, y0 - 6, x0 + cw - 2, y0 + ch + 14], radius=17, fill=col + (255,))
            # shade right edge
            d.line([(x0 + cw - 8, y0 + 2), (x0 + cw - 6, y0 + ch + 4)], fill=(40, 22, 14, 120), width=4)
            # top highlight
            d.arc([x0 + 8, y0 - 10, x0 + cw - 8, y0 + 34], 200, 340, fill=(240, 190, 150, 85), width=3)
            # dark lip at the bottom
            d.arc([x0 + 6, y0 + ch - 6, x0 + cw - 6, y0 + ch + 20], 20, 160, fill=(38, 19, 12, 170), width=5)
    arr = _to_arr(img)
    arr *= (0.86 + 0.28 * periodic_noise(S, 5, rng, 3))[..., None]
    # lichen patches
    moss = np.clip(periodic_noise(S, 7, rng, 3) - 0.62, 0, 1) * 2.2
    arr = _mix(arr, np.broadcast_to(np.array((0.43, 0.42, 0.26), dtype=np.float32), (S, S, 3)), moss * 0.35)
    arr = _add_grain(arr, rng, 0.035)
    return _save(_np_img(arr), name)


def make_roof_slate(name, seed):
    rng = np.random.default_rng(seed)
    S = 512
    img = Image.new("RGB", (S, S), (20, 23, 27))
    d = ImageDraw.Draw(img, "RGBA")
    rows, cols = 8, 7
    cw, ch = S // cols, S // rows
    for r in range(rows + 1):
        y0 = r * ch
        off = cw // 2 if r % 2 else 0
        for c in range(-1, cols + 1):
            x0 = c * cw + off
            tone = rng.random()
            col = (int((0.20 + 0.20 * tone) * 255), int((0.24 + 0.22 * tone) * 255), int((0.28 + 0.24 * tone) * 255))
            d.rounded_rectangle([x0 + 2, y0 - 4, x0 + cw - 2, y0 + ch + 8], radius=5, fill=col + (255,))
            d.line([(x0 + 4, y0 + ch + 3), (x0 + cw - 3, y0 + ch + 3)], fill=(10, 12, 15, 200), width=4)
            d.line([(x0 + 4, y0 + 1), (x0 + cw - 4, y0 + 1)], fill=(160, 178, 195, 60), width=2)
    arr = _to_arr(img)
    arr *= (0.84 + 0.32 * periodic_noise(S, 6, rng, 3))[..., None]
    arr = _add_grain(arr, rng, 0.028)
    return _save(_np_img(arr), name)


def make_roof_metal(name, seed):
    rng = np.random.default_rng(seed)
    S = 512
    yy, xx = np.mgrid[0:S, 0:S]
    ribs = 18
    wave = np.sin(xx / S * ribs * 2 * math.pi)
    u = (xx % (S / ribs)) / (S / ribs)
    # corrugated profile: bright ridge, dark valley, specular edge
    prof = 0.62 + 0.30 * wave + 0.14 * np.cos(u * 2 * math.pi)
    base = np.array((0.43, 0.47, 0.48), dtype=np.float32)
    rgb = prof[..., None] * base[None, None, :]
    streak = periodic_noise(S, (4, 28), rng, 3)
    rgb *= (0.80 + 0.38 * streak)[..., None]
    # rust streaks down the sheet
    rust = np.clip(periodic_noise(S, (2, 26), rng, 3) - 0.58, 0, 1) * 2.4
    rgb = _mix(rgb, np.broadcast_to(np.array((0.40, 0.23, 0.13), dtype=np.float32), (S, S, 3)), rust * 0.55)
    # panel lap seams
    for sy in (170, 340):
        rgb[sy:sy + 4] *= 0.5
        rgb[sy + 4:sy + 6] += 0.10
    # screw heads
    for sy in (40, 210, 380):
        for sx in range(14, S, 36):
            rgb[sy - 3:sy + 3, sx - 3:sx + 3] *= 0.55
    rgb = _add_grain(rgb, rng, 0.022)
    return _save(_np_img(rgb), name)


# ----------------------------------------------------------------------------
# metals
# ----------------------------------------------------------------------------
def make_metal_iron(name, seed):
    rng = np.random.default_rng(seed)
    S = 512
    lo = periodic_noise(S, 5, rng, 4)
    hi = periodic_noise(S, 40, rng, 2)
    base = np.array((0.16, 0.165, 0.18), dtype=np.float32)
    rgb = np.broadcast_to(base, (S, S, 3)).copy() * (0.72 + 0.62 * lo[..., None])
    rgb += (hi[..., None] - 0.5) * 0.06
    rust = np.clip(periodic_noise(S, 6, rng, 3) - 0.60, 0, 1) * 2.5
    rgb = _mix(rgb, np.broadcast_to(np.array((0.40, 0.23, 0.12), dtype=np.float32), (S, S, 3)), rust * 0.55)
    # scratches
    pil = _np_img(rgb)
    d = ImageDraw.Draw(pil, "RGBA")
    for _ in range(26):
        x, y = rng.integers(0, S), rng.integers(0, S)
        ln = rng.integers(8, 46)
        ang = rng.uniform(0, math.pi)
        d.line([(x, y), (x + ln * math.cos(ang), y + ln * math.sin(ang))], fill=(190, 195, 205, 42), width=1)
    rgb = _add_grain(_to_arr(pil), rng, 0.03)
    return _save(_np_img(rgb), name)


def make_metal_brass(name, seed):
    rng = np.random.default_rng(700 + seed)
    S = 512
    streak = periodic_noise(S, (9, 50), rng, 3)
    lo = periodic_noise(S, 4, rng, 3)
    base = np.array((0.62, 0.45, 0.20), dtype=np.float32)
    rgb = np.broadcast_to(base, (S, S, 3)).copy() * (0.68 + 0.62 * streak[..., None])
    tarnish = np.clip(lo - 0.56, 0, 1) * 2.0
    rgb = _mix(rgb, np.broadcast_to(np.array((0.28, 0.24, 0.15), dtype=np.float32), (S, S, 3)), tarnish * 0.5)
    rgb += (streak[..., None] - 0.5) * 0.12
    rgb = _add_grain(rgb, rng, 0.02)
    return _save(_np_img(rgb), name)


# ----------------------------------------------------------------------------
# fabrics, wallpaper, tiles
# ----------------------------------------------------------------------------
def _diamond(d, cx, cy, rx, ry, fill=None, outline=None, width=1):
    pts = [(cx, cy - ry), (cx + rx, cy), (cx, cy + ry), (cx - rx, cy)]
    if fill is not None:
        d.polygon(pts, fill=fill)
    if outline is not None:
        d.line(pts + [pts[0]], fill=outline, width=width)


def make_rug(name, seed, palette):
    """Hand-woven geometric rug, 512 x 384, full-UV (non-tiling)."""
    rng = np.random.default_rng(seed)
    W, H = 512, 384
    field, border, cream, accent, dark = palette
    img = Image.new("RGB", (W, H), field)
    d = ImageDraw.Draw(img, "RGBA")
    # borders
    d.rectangle([0, 0, W - 1, H - 1], outline=dark, width=10)
    d.rectangle([12, 12, W - 13, H - 13], outline=border, width=18)
    d.rectangle([34, 34, W - 35, H - 35], outline=cream, width=3)
    d.rectangle([42, 42, W - 43, H - 43], fill=field)
    d.rectangle([42, 42, W - 43, H - 43], outline=accent, width=3)
    # border running diamonds
    for x in range(58, W - 48, 32):
        _diamond(d, x, 24, 9, 9, fill=accent)
        _diamond(d, x, H - 25, 9, 9, fill=accent)
        _diamond(d, x, 24, 4, 4, fill=cream)
        _diamond(d, x, H - 25, 4, 4, fill=cream)
    for y in range(56, H - 48, 32):
        _diamond(d, 24, y, 9, 9, fill=accent)
        _diamond(d, W - 25, y, 9, 9, fill=accent)
        _diamond(d, 24, y, 4, 4, fill=cream)
        _diamond(d, W - 25, y, 4, 4, fill=cream)
    # central medallion
    cx, cy = W // 2, H // 2
    _diamond(d, cx, cy, 128, 108, fill=dark)
    _diamond(d, cx, cy, 118, 98, fill=cream)
    _diamond(d, cx, cy, 106, 88, fill=border)
    _diamond(d, cx, cy, 88, 72, fill=field)
    _diamond(d, cx, cy, 70, 56, fill=accent)
    _diamond(d, cx, cy, 50, 40, fill=dark)
    _diamond(d, cx, cy, 30, 24, fill=cream)
    _diamond(d, cx, cy, 12, 10, fill=border)
    # corner medallions
    for (qx, qy) in ((92, 88), (W - 93, 88), (92, H - 89), (W - 93, H - 89)):
        _diamond(d, qx, qy, 42, 36, fill=dark)
        _diamond(d, qx, qy, 34, 28, fill=accent)
        _diamond(d, qx, qy, 20, 16, fill=cream)
        _diamond(d, qx, qy, 8, 7, fill=field)
    # scattered guls
    for (qx, qy) in ((170, 92), (W - 171, 92), (170, H - 93), (W - 171, H - 93), (128, H // 2), (W - 129, H // 2)):
        _diamond(d, qx, qy, 20, 18, fill=cream)
        _diamond(d, qx, qy, 13, 12, fill=dark)
        _diamond(d, qx, qy, 6, 5, fill=accent)
    for x in range(120, W - 100, 46):
        _diamond(d, x, 60, 5, 5, fill=accent)
        _diamond(d, x, H - 61, 5, 5, fill=accent)
    arr = _to_arr(img)
    # weave: horizontal thread ribs + vertical warp + wool noise
    yy, xx = np.mgrid[0:H, 0:W]
    weave = 0.92 + 0.055 * np.sin(yy * 1.9) + 0.035 * np.sin(xx * 1.6)
    arr *= weave[..., None]
    arr *= (0.84 + 0.30 * periodic_noise(512, 6, rng, 3)[:H, :W])[..., None]
    # worn patches
    wear = np.clip(periodic_noise(512, 5, rng, 3)[:H, :W] - 0.62, 0, 1) * 2.0
    arr = _mix(arr, np.broadcast_to(np.array((0.60, 0.50, 0.38), dtype=np.float32), (H, W, 3)), wear * 0.28)
    arr = _add_grain(arr, rng, 0.04)
    return _save(_np_img(arr), name)


def make_blanket(name, seed):
    rng = np.random.default_rng(seed)
    S = 512
    yy, xx = np.mgrid[0:S, 0:S]
    red = np.array((0.47, 0.17, 0.13), dtype=np.float32)
    green = np.array((0.13, 0.22, 0.15), dtype=np.float32)
    cream = np.array((0.78, 0.69, 0.52), dtype=np.float32)
    rgb = np.broadcast_to(red, (S, S, 3)).copy()
    # tartan: two sets of bands, blended
    def band(v, period, widths):
        m = np.zeros_like(v, dtype=np.float32)
        for start, width in widths:
            m = np.maximum(m, ((v % period) >= start) & ((v % period) < start + width))
        return m.astype(np.float32)
    bx = band(xx, 128, [(6, 14), (72, 26)])
    by = band(yy, 128, [(6, 14), (72, 26)])
    rgb = np.where((bx > 0)[..., None], _mix(rgb, np.broadcast_to(green, (S, S, 3)), np.full((S, S), 0.8)), rgb)
    rgb = np.where((by > 0)[..., None], _mix(rgb, np.broadcast_to(green, (S, S, 3)), np.full((S, S), 0.8)), rgb)
    bxc = band(xx, 128, [(90, 4), (38, 4)])
    byc = band(yy, 128, [(90, 4), (38, 4)])
    rgb = np.where((np.maximum(bxc, byc) > 0)[..., None], np.broadcast_to(cream, (S, S, 3)), rgb)
    # twill weave
    twill = 0.83 + 0.16 * (0.5 + 0.5 * np.sin((xx + yy) * 2.4)) + 0.08 * (0.5 + 0.5 * np.sin((xx - yy) * 1.8))
    rgb *= twill[..., None]
    rgb *= (0.84 + 0.28 * periodic_noise(S, 5, rng, 3))[..., None]
    rgb = _add_grain(rgb, rng, 0.04)
    return _save(_np_img(rgb), name)


def make_linen(name, seed):
    rng = np.random.default_rng(seed)
    S = 512
    yy, xx = np.mgrid[0:S, 0:S]
    base = np.array((0.86, 0.81, 0.69), dtype=np.float32)
    rgb = np.broadcast_to(base, (S, S, 3)).copy()
    weave = 0.965 + 0.03 * np.sin(yy * 2.3) + 0.02 * np.sin(xx * 2.1)
    rgb *= weave[..., None]
    folds = periodic_noise(S, (4, 9), rng, 3) - 0.5
    rgb += folds[..., None] * 0.09
    rgb *= (0.92 + 0.16 * periodic_noise(S, 4, rng, 3))[..., None]
    rgb = _add_grain(rgb, rng, 0.025)
    return _save(_np_img(rgb), name)


def make_wallpaper(name, seed):
    rng = np.random.default_rng(seed)
    S = 512
    yy, xx = np.mgrid[0:S, 0:S]
    cream = np.array((0.80, 0.76, 0.62), dtype=np.float32)
    sage = np.array((0.47, 0.53, 0.40), dtype=np.float32)
    stripe = ((xx % 64) < 32).astype(np.float32)
    rgb = np.where(stripe[..., None] > 0.5, np.broadcast_to(sage, (S, S, 3)), np.broadcast_to(cream, (S, S, 3)))
    # thin pinstripes
    rgb[(xx % 64) == 31] *= 0.62
    rgb[(xx % 64) == 32] *= 0.72
    rgb[(xx % 64) == 0] *= 0.92
    # small motif on cream stripes
    for gy in range(32, S, 64):
        for gx in range(48, S, 64):
            cx, cy = gx, gy
            mask = (np.abs(xx - cx) / 9 + np.abs(yy - cy) / 13) <= 1.0
            rgb[mask] = rgb[mask] * 0.45 + np.array((0.45, 0.34, 0.22), dtype=np.float32) * 0.55
            mask2 = (np.abs(xx - cx) / 3.5 + np.abs(yy - cy) / 5) <= 1.0
            rgb[mask2] = np.array((0.78, 0.65, 0.42), dtype=np.float32)
    # aging, water stains
    rgb *= (0.82 + 0.32 * periodic_noise(S, 4, rng, 4))[..., None]
    stain = np.clip(periodic_noise(S, 3, rng, 3) - 0.56, 0, 1) * 2.0
    rgb = _mix(rgb, np.broadcast_to(np.array((0.52, 0.44, 0.30), dtype=np.float32), (S, S, 3)), stain * 0.35)
    # vertical seam every 128 px
    rgb[(xx % 128) == 0] *= 0.72
    rgb = _add_grain(rgb, rng, 0.028)
    return _save(_np_img(rgb), name)


def make_tile_kitchen(name, seed):
    rng = np.random.default_rng(seed)
    S = 512
    n = 8
    cell = S // n
    yy, xx = np.mgrid[0:S, 0:S]
    tx, ty = xx // cell, yy // cell
    bx, by = xx % cell, yy % cell
    grout = (bx < 4) | (by < 4)
    checker = ((tx + ty) % 2 == 0)
    cream = np.array((0.84, 0.81, 0.70), dtype=np.float32)
    blue = np.array((0.52, 0.64, 0.68), dtype=np.float32)
    rgb = np.where(checker[..., None], np.broadcast_to(cream, (S, S, 3)), np.broadcast_to(blue, (S, S, 3)))
    tone = rng.random((n, n)).astype(np.float32)[ty, tx]
    rgb *= (0.90 + 0.18 * tone)[..., None]
    # glaze: highlight top-left, shade bottom-right
    hl = ((bx - 4) < 10) & ((by - 4) < 8)
    rgb[hl] += 0.10
    rgb[(bx > cell - 7) | (by > cell - 7)] *= 0.86
    rgb = np.where(grout[..., None], np.broadcast_to(np.array((0.30, 0.28, 0.25), dtype=np.float32), (S, S, 3)), rgb)
    rgb *= (0.94 + 0.12 * periodic_noise(S, 5, rng, 2))[..., None]
    rgb = _add_grain(rgb, rng, 0.018)
    return _save(_np_img(rgb), name)


# ----------------------------------------------------------------------------
# signs, posters, wall art (full-UV)
# ----------------------------------------------------------------------------
def _fit_font(kind, text, max_width, start_size, min_size=14):
    size = start_size
    while size > min_size:
        f = font(kind, size)
        if f.getlength(text) <= max_width:
            return f
        size -= 2
    return font(kind, min_size)


def _tracked(d, xy, text, fnt, fill, tracking=2):
    x, y = xy
    for ch in text:
        d.text((x, y), ch, font=fnt, fill=fill)
        x += fnt.getlength(ch) + tracking
    return x


def _tracked_width(fnt, text, tracking=2):
    return sum(fnt.getlength(c) + tracking for c in text) - tracking


def make_sign(name, title, subtitle, accent_hex, seed, emblem="triangle"):
    rng = np.random.default_rng(seed)
    W, H = 512, 176
    wood = np.array((0.43, 0.31, 0.19), dtype=np.float32)
    arr = np.broadcast_to(wood, (H, W, 3)).copy()
    grain = _wood_grain(512, rng, "x")[:H, :W]
    arr *= (0.78 + 0.48 * grain[..., None])
    # planks
    arr[58:61] *= 0.5
    arr[117:120] *= 0.5
    pil = _np_img(arr)
    d = ImageDraw.Draw(pil, "RGBA")
    accent = tuple(int(c * 255) for c in _rgb(accent_hex)) + (255,)
    cream = (238, 228, 202, 255)
    gold = (214, 178, 104, 255)
    # painted border
    d.rectangle([6, 6, W - 7, H - 7], outline=(34, 22, 12, 220), width=5)
    d.rectangle([11, 11, W - 12, H - 12], outline=accent, width=3)
    # emblem plate
    if emblem == "triangle":
        ex, ey = 58, H // 2
        d.polygon([(ex, ey - 34), (ex + 34, ey + 28), (ex - 34, ey + 28)], fill=(28, 24, 20, 235), outline=gold, width=3)
        d.polygon([(ex, ey - 14), (ex + 17, ey + 20), (ex - 17, ey + 20)], fill=accent)
        d.polygon([(ex, ey - 14), (ex, ey + 20), (ex + 17, ey + 20)], fill=(245, 232, 200, 255))
        tx0 = 108
    else:
        tx0 = 40
    # title
    f_title = _fit_font("serif_b", title, W - tx0 - 28, 48, 22)
    tw = f_title.getlength(title)
    d.text((tx0 + (W - tx0 - 28 - tw) / 2, 22), title, font=f_title, fill=cream)
    # rule
    d.line([(tx0 + 10, 92), (W - 34, 92)], fill=gold, width=2)
    # subtitle
    if subtitle:
        f_sub = _fit_font("serif", subtitle, W - tx0 - 44, 25, 13)
        sw = f_sub.getlength(subtitle)
        d.text((tx0 + (W - tx0 - 28 - sw) / 2, 108), subtitle, font=f_sub, fill=gold)
    # wear: scratches + vignette + grain
    out = _to_arr(pil)
    yy, xx = np.mgrid[0:H, 0:W]
    vig = 1.0 - 0.45 * (((xx - W / 2) / (W / 2)) ** 2 + ((yy - H / 2) / (H / 2)) ** 2)
    out *= np.clip(vig, 0.58, 1.0)[..., None]
    out *= (0.85 + 0.30 * periodic_noise(512, (5, 8), rng, 3)[:H, :W])[..., None]
    out = _add_grain(out, rng, 0.03)
    return _save(_np_img(out), name, quality=92)


def _draw_emblem(d, kind, cx, cy, s, ink, accent):
    if kind == "triangle":
        d.polygon([(cx, cy - s), (cx + s * 0.95, cy + s * 0.78), (cx - s * 0.95, cy + s * 0.78)], outline=ink, width=max(3, s // 14))
        d.polygon([(cx, cy - s * 0.42), (cx + s * 0.46, cy + s * 0.56), (cx - s * 0.46, cy + s * 0.56)], fill=accent)
        d.polygon([(cx, cy - s * 0.42), (cx, cy + s * 0.56), (cx + s * 0.46, cy + s * 0.56)], fill=ink)
    elif kind == "train":
        d.rectangle([cx - s, cy - s * 0.45, cx + s * 0.0, cy + s * 0.38], fill=ink)
        d.rectangle([cx - s * 0.92, cy - s * 0.72, cx - s * 0.3, cy - s * 0.35], fill=ink)
        d.rectangle([cx + s * 0.12, cy - s * 0.1, cx + s * 0.95, cy + s * 0.38], fill=accent)
        d.ellipse([cx - s * 0.8, cy + s * 0.3, cx - s * 0.36, cy + s * 0.74], fill=ink)
        d.ellipse([cx - s * 0.1, cy + s * 0.3, cx + s * 0.34, cy + s * 0.74], fill=ink)
        d.ellipse([cx + s * 0.48, cy + s * 0.3, cx + s * 0.92, cy + s * 0.74], fill=ink)
        d.line([(cx - s, cy + s * 0.86), (cx + s * 1.1, cy + s * 0.86)], fill=ink, width=max(3, s // 12))
        d.line([(cx - s * 1.05, cy + s * 1.02), (cx + s * 1.15, cy + s * 1.02)], fill=ink, width=max(2, s // 18))
    elif kind == "lamp":
        d.ellipse([cx - s * 0.22, cy - s * 0.22, cx + s * 0.22, cy + s * 0.66], fill=accent, outline=ink, width=3)
        d.rectangle([cx - s * 0.42, cy - s * 0.42, cx + s * 0.42, cy - s * 0.2], fill=ink)
        d.arc([cx - s * 0.36, cy - s * 0.95, cx + s * 0.36, cy - s * 0.2], 180, 360, fill=ink, width=max(3, s // 12))
        for dx in (-1, 0, 1):
            d.line([(cx + dx * s * 0.58, cy - s * 0.42), (cx + dx * s * 0.58, cy + s * 0.5)], fill=ink, width=max(2, s // 20))
    elif kind == "hammer":
        d.line([(cx - s * 0.7, cy + s * 0.85), (cx + s * 0.35, cy - s * 0.2)], fill=ink, width=max(6, s // 7))
        d.rectangle([cx + s * 0.05, cy - s * 0.8, cx + s * 0.95, cy - s * 0.38], fill=accent, outline=ink, width=3)
        d.line([(cx - s * 0.55, cy - s * 0.35), (cx + s * 0.5, cy - s * 0.35)], fill=ink, width=max(4, s // 12))
    elif kind == "grain":
        for i in range(-2, 3):
            d.arc([cx + i * s * 0.24 - s * 0.4, cy - s * 0.9, cx + i * s * 0.24 + s * 0.4, cy + s * 0.8], 200, 340, fill=accent if i % 2 else ink, width=max(3, s // 12))
        d.line([(cx, cy + s * 0.3), (cx, cy + s)], fill=ink, width=max(3, s // 12))


def make_poster(name, kicker, title, body, palette, seed, emblem="triangle", footer=""):
    rng = np.random.default_rng(seed)
    W, H = 384, 512
    paper, ink, accent, muted = [tuple(int(c * 255) for c in _rgb(h)) for h in palette]
    arr = np.broadcast_to(np.array(paper, dtype=np.float32) / 255.0, (H, W, 3)).copy()
    arr *= (0.86 + 0.26 * periodic_noise(512, 5, rng, 3)[:H, :W])[..., None]
    pil = _np_img(arr)
    d = ImageDraw.Draw(pil, "RGBA")
    ink4 = ink + (255,)
    acc4 = accent + (255,)
    mut4 = muted + (255,)
    # border
    d.rectangle([14, 14, W - 15, H - 15], outline=ink4, width=5)
    d.rectangle([24, 24, W - 25, H - 25], outline=acc4, width=2)
    # top kicker
    fk = font("sans_b", 17)
    kw = _tracked_width(fk, kicker, 3)
    _tracked(d, ((W - kw) / 2, 40), kicker, fk, acc4, 3)
    # emblem
    _draw_emblem(d, emblem, W // 2, 122, 46, ink4, acc4)
    # title (may wrap on " / ")
    ty = 190
    for part in title.split("/"):
        part = part.strip()
        ft = _fit_font("serif_b", part, W - 70, 46, 22)
        tw = ft.getlength(part)
        d.text(((W - tw) / 2, ty), part, font=ft, fill=ink4)
        ty += 44
    # rule
    d.line([(70, ty + 8), (W - 70, ty + 8)], fill=ink4, width=2)
    ty += 26
    # body (wrap with measured words)
    fb = font("sans", 18)
    for paragraph in body:
        words = paragraph.split()
        line = ""
        for wd in words:
            trial = (line + " " + wd).strip()
            if fb.getlength(trial) > W - 84:
                lw = fb.getlength(line)
                d.text(((W - lw) / 2, ty), line, font=fb, fill=ink4)
                ty += 24
                line = wd
            else:
                line = trial
        lw = fb.getlength(line)
        d.text(((W - lw) / 2, ty), line, font=fb, fill=ink4)
        ty += 32
    # footer
    if footer:
        ff = font("serif", 15)
        fw = ff.getlength(footer)
        d.text(((W - fw) / 2, H - 62), footer, font=ff, fill=mut4)
    # paper aging: stains, fold lines, foxing
    out = _to_arr(pil)
    yy, xx = np.mgrid[0:H, 0:W]
    vig = 1.0 - 0.30 * (((xx - W / 2) / (W / 2)) ** 2 + ((yy - H / 2) / (H / 2)) ** 2) ** 1.3
    out *= np.clip(vig, 0.68, 1.0)[..., None]
    stain = np.clip(periodic_noise(512, 3, rng, 3)[:H, :W] - 0.55, 0, 1) * 2.0
    out = _mix(out, np.broadcast_to(np.array((0.63, 0.50, 0.34), dtype=np.float32), (H, W, 3)), stain * 0.35)
    out[254:257] *= 0.80
    out[253:255] += 0.04
    fox = rng.random((H, W)) < 0.0016
    out[fox] *= 0.72
    out = _add_grain(out, rng, 0.028)
    return _save(_np_img(out), name, quality=93)


def make_art_meadow(name, seed):
    """Small painted landscape for cottage / tenement walls."""
    rng = np.random.default_rng(seed)
    W, H = 384, 288
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    u = xx / W
    v = yy / H
    img = np.zeros((H, W, 3), dtype=np.float32)
    # sky gradient: warm cream near horizon to pale blue
    top = np.array((0.46, 0.62, 0.72), dtype=np.float32)
    hor = np.array((0.93, 0.84, 0.66), dtype=np.float32)
    sky = _mix(np.broadcast_to(top, (H, W, 3)), np.broadcast_to(hor, (H, W, 3)), np.clip(v / 0.62, 0, 1) ** 1.4)
    img[:] = sky
    # sun
    sx, sy, sr = W * 0.70, H * 0.32, 26
    dist = np.sqrt((xx - sx) ** 2 + (yy - sy) ** 2)
    glow = np.clip(1.0 - dist / (sr * 4.2), 0, 1) ** 2
    img = _mix(img, np.broadcast_to(np.array((1.0, 0.90, 0.66), dtype=np.float32), (H, W, 3)), np.clip(glow * 0.85, 0, 1))
    img[dist < sr] = np.array((1.0, 0.94, 0.78), dtype=np.float32)
    # clouds
    cl = periodic_noise(512, (7, 4), rng, 4)[:H, :W]
    clm = np.clip((cl - 0.55) * 2.4, 0, 1) * (v < 0.5)
    img = _mix(img, np.broadcast_to(np.array((0.96, 0.92, 0.84), dtype=np.float32), (H, W, 3)), clm * 0.55)
    # hills: three ridgelines
    def ridge(base, amp, freq, phase, color, y_from):
        yline = base - amp * np.sin(u * freq * math.pi + phase) - 0.04 * np.sin(u * freq * 2.3 * math.pi + phase * 2)
        mask = (v > yline) & (v >= y_from)
        arr = np.broadcast_to(np.array(color, dtype=np.float32), (H, W, 3)) * (0.88 + 0.24 * periodic_noise(512, 5, rng, 3)[:H, :W])[..., None]
        return mask, arr
    for base, amp, freq, phase, color, yfrom in [
        (0.58, 0.055, 2.2, 0.4, (0.42, 0.50, 0.46), 0.0),
        (0.66, 0.07, 1.6, 1.8, (0.40, 0.50, 0.30), 0.0),
        (0.78, 0.06, 2.8, 0.9, (0.58, 0.58, 0.27), 0.0),
        (0.90, 0.045, 1.9, 2.4, (0.34, 0.42, 0.20), 0.0),
    ]:
        mask, arr = ridge(base, amp, freq, phase, color, yfrom)
        img = np.where(mask[..., None], arr, img)
    # winding path to horizon
    pathmask = (np.abs(xx - (W * 0.44 + (v - 0.72) * W * 0.08)) < (v - 0.70) * 70) & (v > 0.71)
    img[pathmask] = np.array((0.78, 0.67, 0.47), dtype=np.float32) * 0.95
    # trees on left ridge
    for (tx, ty, ts) in [(58, 176, 26), (86, 182, 20), (36, 188, 18), (300, 178, 17), (330, 186, 22)]:
        ll = np.abs(xx - tx) < (yy - ty) * 0.42 + 3
        mask = (yy > ty - ts * 0.2) & (yy < ty + ts * 0.9) & ll
        img[mask] = np.array((0.16, 0.24, 0.14), dtype=np.float32)
        img[(np.abs(xx - tx) < 2.5) & (yy > ty + ts * 0.7) & (yy < ty + ts * 1.3)] = np.array((0.24, 0.17, 0.10), dtype=np.float32)
    # brush texture + canvas grain + vignette
    brush = periodic_noise(512, (24, 9), rng, 3)[:H, :W] - 0.5
    img += brush[..., None] * 0.045
    img = np.asarray(Image.fromarray((np.clip(img, 0, 1) * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(0.5)), dtype=np.float32)[..., :3] / 255.0
    vig = 1.0 - 0.34 * (((xx - W / 2) / (W / 2)) ** 2 + ((yy - H / 2) / (H / 2)) ** 2)
    img *= np.clip(vig, 0.62, 1.0)[..., None]
    img = _add_grain(img, rng, 0.035)
    return _save(_np_img(img), name, quality=93)


def make_art_harbor(name, seed):
    rng = np.random.default_rng(seed)
    W, H = 384, 288
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    u, v = xx / W, yy / H
    img = np.zeros((H, W, 3), dtype=np.float32)
    # dusk sky
    top = np.array((0.26, 0.34, 0.48), dtype=np.float32)
    mid = np.array((0.78, 0.55, 0.46), dtype=np.float32)
    low = np.array((0.96, 0.74, 0.44), dtype=np.float32)
    t = np.clip(v / 0.56, 0, 1)
    sky = _mix(np.broadcast_to(top, (H, W, 3)), np.broadcast_to(mid, (H, W, 3)), np.clip(t * 1.7, 0, 1))
    sky = _mix(sky, np.broadcast_to(low, (H, W, 3)), np.clip((t - 0.55) * 2.2, 0, 1))
    img[:] = sky
    # sun low over water
    sx, sy = W * 0.62, H * 0.52
    dist = np.sqrt((xx - sx) ** 2 + ((yy - sy) * 1.3) ** 2)
    img[dist < 24] = np.array((1.0, 0.86, 0.58), dtype=np.float32)
    glow = np.clip(1.0 - dist / 110, 0, 1) ** 2
    img = _mix(img, np.broadcast_to(np.array((1.0, 0.80, 0.52), dtype=np.float32), (H, W, 3)), glow * 0.5)
    # sea
    sea_mask = v > 0.56
    seacol = np.array((0.17, 0.28, 0.36), dtype=np.float32)
    sea = np.broadcast_to(seacol, (H, W, 3)).copy()
    # horizontal wave streaks + sun path reflection
    waves = periodic_noise(512, (40, 6), rng, 3)[:H, :W] - 0.5
    sea += waves[..., None] * 0.10
    refl = np.exp(-((xx - sx) / (30 + (v - 0.56) * 90)) ** 2) * (0.5 + 0.5 * np.sin(v * 140 + xx * 0.2)) * 0.7
    sea = _mix(sea, np.broadcast_to(np.array((1.0, 0.72, 0.40), dtype=np.float32), (H, W, 3)), np.clip(refl, 0, 1) * (v > 0.57))
    img = np.where(sea_mask[..., None], sea, img)
    # headland silhouette left
    hline = 0.56 + 0.09 * np.exp(-((u - 0.10) / 0.22) ** 2) - 0.15 * (u < 0.02)
    hmask = (v > hline - 0.012) & (u < 0.42) & (v < 0.66)
    img[hmask] = np.array((0.15, 0.16, 0.18), dtype=np.float32)
    # cliff tower
    img[(np.abs(xx - 92) < 9) & (yy > 118) & (yy < 162)] = np.array((0.22, 0.20, 0.20), dtype=np.float32)
    img[(np.abs(xx - 92) < 11) & (yy > 112) & (yy < 120)] = np.array((0.30, 0.26, 0.22), dtype=np.float32)
    img[(np.abs(xx - 92) < 4) & (yy > 102) & (yy < 116)] = np.array((1.0, 0.82, 0.48), dtype=np.float32)
    # sailboat
    bx, by = W * 0.60, H * 0.66
    img[(np.abs(xx - bx) < 26) & (yy > by) & (yy < by + 7)] = np.array((0.12, 0.10, 0.10), dtype=np.float32)
    sail = (yy < by) & (yy > by - 30) & (xx > bx - 16) & (xx < bx + 14) & (np.abs(xx - (bx - 2)) < (by - yy) * 0.55)
    img[sail] = np.array((0.92, 0.85, 0.70), dtype=np.float32)
    img[(np.abs(xx - (bx - 2)) < 1.4) & (yy > by - 32) & (yy < by)] = np.array((0.18, 0.13, 0.10), dtype=np.float32)
    # birds
    for (qx, qy) in [(150, 70), (176, 60), (136, 88), (290, 82), (312, 66)]:
        bm = (np.abs(yy - (qy - np.abs(xx - qx) * 0.35)) < 1.8) & (np.abs(xx - qx) < 9)
        img[bm] = np.array((0.16, 0.14, 0.16), dtype=np.float32)
    brush = periodic_noise(512, (22, 8), rng, 3)[:H, :W] - 0.5
    img += brush[..., None] * 0.045
    img = np.asarray(Image.fromarray((np.clip(img, 0, 1) * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(0.5)), dtype=np.float32)[..., :3] / 255.0
    vig = 1.0 - 0.36 * (((xx - W / 2) / (W / 2)) ** 2 + ((yy - H / 2) / (H / 2)) ** 2)
    img *= np.clip(vig, 0.62, 1.0)[..., None]
    img = _add_grain(img, rng, 0.035)
    return _save(_np_img(img), name, quality=93)


def make_grass(name, seed):
    rng = np.random.default_rng(seed)
    S = 512
    lo = periodic_noise(S, 4, rng, 4)
    mid = periodic_noise(S, 14, rng, 3)
    blades = periodic_noise(S, (90, 22), rng, 2)
    dark = np.array((0.22, 0.29, 0.12), dtype=np.float32)
    light = np.array((0.48, 0.52, 0.23), dtype=np.float32)
    t = np.clip(lo * 0.5 + mid * 0.35 + blades * 0.25, 0, 1)
    rgb = _mix(np.broadcast_to(dark, (S, S, 3)), np.broadcast_to(light, (S, S, 3)), t)
    dry = np.clip(periodic_noise(S, 6, rng, 3) - 0.58, 0, 1) * 2.0
    rgb = _mix(rgb, np.broadcast_to(np.array((0.55, 0.46, 0.27), dtype=np.float32), (S, S, 3)), dry * 0.3)
    rgb = _add_grain(rgb, rng, 0.04)
    return _save(_np_img(rgb), name)


# ----------------------------------------------------------------------------
# build everything
# ----------------------------------------------------------------------------
def generate_all(verbose=True):
    TEX_DIR.mkdir(parents=True, exist_ok=True)
    made = []

    def note(p):
        made.append(p.name)
        if verbose:
            print("  tex", p.name, p.stat().st_size, "bytes")

    note(make_plaster("plaster_cream.jpg", (0.87, 0.79, 0.64), (0.62, 0.52, 0.38), 11))
    note(make_plaster("plaster_ochre.jpg", (0.79, 0.62, 0.39), (0.52, 0.38, 0.23), 12))
    note(make_plaster("plaster_sage.jpg", (0.60, 0.64, 0.49), (0.38, 0.43, 0.31), 13))
    note(make_plaster("plaster_interior.jpg", (0.86, 0.81, 0.70), (0.66, 0.60, 0.48), 14, streaks=False))
    note(make_brick("brick_red.jpg", 21))
    note(make_stone("stone_base.jpg", 22))
    note(make_wood_floor("wood_floor.jpg", 31))
    note(make_wood_siding("wood_siding.jpg", 32))
    note(make_wood_furniture("wood_furniture.jpg", 33))
    note(make_wood_furniture("wood_dark.jpg", 34, dark=True))
    note(make_roof_terracotta("roof_terracotta.jpg", 41))
    note(make_roof_slate("roof_slate.jpg", 42))
    note(make_roof_metal("roof_metal.jpg", 43))
    note(make_metal_iron("metal_iron.jpg", 51))
    note(make_metal_brass("metal_brass.jpg", 52))
    note(make_rug("rug_red.jpg", 61, ("#7d2d24", "#3a1a18", "#d9c69b", "#c99a4c", "#232d3d")))
    note(make_rug("rug_blue.jpg", 62, ("#283a4c", "#1a232c", "#d8c9a3", "#b8873f", "#5a2f24")))
    note(make_blanket("fabric_blanket.jpg", 63))
    note(make_linen("fabric_linen.jpg", 64))
    note(make_wallpaper("wallpaper_stripe.jpg", 65))
    note(make_tile_kitchen("tile_kitchen.jpg", 66))

    note(make_sign("sign_cottage.png", "WILLOW COTTAGE", "HOME OF THE WILLOW FAMILY", "#b07a3a", 71))
    note(make_sign("sign_tenement.png", "HARBOR ROW  ·  NO. 12", "ROOMS TO LET  ·  INQUIRE WITHIN", "#8e4c39", 72))
    note(make_sign("sign_workshop.png", "TINKER & SONS", "REPAIRS  ·  HARDWARE  ·  FITTINGS", "#cf9440", 73, emblem="hammer"))
    note(make_sign("sign_tavern.png", "THE COPPER KETTLE", "ALES  ·  STEW  ·  ROOMS", "#c98b37", 74, emblem="lamp"))

    note(make_poster("poster_rail.png", "VEGAB RAIL", "THE LINE / RUNS ON", [
        "Night freights leave the Lower Third at dusk.",
        "Mind the signals, keep clear of the tracks, and buy your ticket before the bell.",
    ], ("#e2d5b5", "#26313c", "#9c472e", "#6a5f4c"), 81, emblem="train", footer="VEGAB RAILWAY  ·  LOWER THIRD STATION"))
    note(make_poster("poster_morker.png", "MÖRKER WATCH", "LAMPS LIT / BY DUSK", [
        "Tallow, oil and dry wood are sold at the quarter store.",
        "Report a dead lamp to the wardens. Keep a light in every window.",
    ], ("#2a221d", "#e6d7b4", "#d08c3b", "#a08c6f"), 82, emblem="lamp", footer="LOWER THIRD WARDENS"))
    note(make_poster("poster_harvest.png", "INNANGAARD", "HARVEST / FAIR", [
        "Grain, cider and song on the Lower Third green.",
        "Bring a lantern. Stay for the stew. All are welcome.",
    ], ("#d9b978", "#3a2a1c", "#8a3a25", "#5e4a2c"), 83, emblem="grain", footer="FIRST FULL MOON OF BLOOM"))
    note(make_poster("poster_tenants.png", "HARBOR ROW", "TENANTS' / NOTICE", [
        "Rents are due at first bell. No open fires after curfew.",
        "Keep the stair and the yard clear. Repairs: leave word at No. 12.",
    ], ("#ded5be", "#2f2c27", "#7a3a2c", "#635844"), 84, emblem="triangle", footer="BY ORDER OF THE STEWARD"))
    note(make_poster("poster_hardware.png", "TINKER & SONS", "TOOLS / SHARPENED", [
        "Locks, hinges, lamp frames and good iron nails.",
        "Work done while you wait. Bring the broken thing.",
    ], ("#d4bd8e", "#2c241b", "#8a4a28", "#5c4c34"), 85, emblem="hammer", footer="WORKSHOP  ·  LOWER THIRD"))

    note(make_art_meadow("art_meadow.png", 91))
    note(make_art_harbor("art_harbor.png", 92))
    note(make_grass("grass.jpg", 95))
    if verbose:
        print("generated", len(made), "textures in", TEX_DIR)
    return made


def contact_sheet(out_path=None, thumb=192, cols=6):
    from PIL import Image as _I
    files = sorted(p for p in TEX_DIR.iterdir() if p.suffix.lower() in (".jpg", ".png"))
    if not files:
        return None
    rows = (len(files) + cols - 1) // cols
    sheet = _I.new("RGB", (cols * thumb, rows * (thumb + 22)), (24, 22, 20))
    from PIL import ImageDraw as _D
    dr = _D.Draw(sheet)
    for i, p in enumerate(files):
        im = _I.open(p).convert("RGB")
        im.thumbnail((thumb - 8, thumb - 8))
        x = (i % cols) * thumb + 4
        y = (i // cols) * (thumb + 22) + 4
        sheet.paste(im, (x, y))
        dr.text((x, y + thumb - 2), p.name[:28], fill=(230, 225, 210))
    if out_path:
        Path(out_path).parent.mkdir(parents=True, exist_ok=True)
        sheet.save(out_path)
    return sheet


if __name__ == "__main__":
    print("Tetra Walk-In Kit texture generator (CC0)")
    generate_all()
    root = TOOL_ROOT.parents[1]
    out = Path(os.environ.get("TETRA_PREVIEW_DIR", str(root / ".tools" / "enterables-preview"))) / "textures-contact.png"
    try:
        contact_sheet(out)
        print("contact sheet:", out)
    except Exception as exc:  # pragma: no cover - preview only
        print("contact sheet skipped:", exc)

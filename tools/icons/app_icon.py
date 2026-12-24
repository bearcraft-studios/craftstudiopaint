"""Makes Craft Studio Paint's app icon for every platform from one master drawing, the bear
(assets/icons/app/craftstudiopaint.svg, kept exactly as drawn), and a small drawing made here from
it for 16 to 32 px (assets/icons/app/craftstudiopaint-small.svg: the head's outline thicker, the
snout only a nose and a mouth), and from that the app's flat mark in one colour
(assets/icons/app/craftstudiopaint-mark.svg). The interface's logo (AppLogo) isn't made from the
mark: tools/icons/draw_icons.py draws it from the master, the bear in a rounded frame, so run that
after this when the bear changes. Every tile behind the bear is black. Puts in place:

- Windows: assets/icons/app/craftstudiopaint.ico, 16 to 256 px (the small drawing to 32 px), which
  desktop/build.rs puts in the .exe;
- macOS: assets/icons/app/craftstudiopaint.icns, 16 to 1024 px, the bear on a black rounded square
  on Apple's icon grid (packaging/macos/package.sh puts it in the .app);
- Linux: assets/icons/app/hicolor/<n>x<n>/apps/craftstudiopaint.png, 16 to 512 px, the same tiles
  as Windows' (packaging/linux/package.sh puts them in the AppImage, the .deb and the .tar.gz);
- the window's icon (the desktop app sets it at run time): assets/icons/app/craftstudiopaint-128.png;
- Android: the adaptive icon's foreground at each density
  (android/app/src/main/res/mipmap-*/ic_launcher_foreground.png), the bear inside the 66 dp safe
  circle, and its themed layer (res/drawable/ic_launcher_monochrome.xml), the same outline in one
  colour; the background is black (res/values/themes.xml);
- iPad and iPhone: assets/icons/app/craftstudiopaint-ios.png, 1024 px, the bear on a black square with
  nothing clear in it (the system rounds its corners; ios/build-rust.sh puts it in the app).

It draws the SVG itself (only what the master uses: paths of M, L, C and Z, rectangles, clip
paths, linear and radial gradients), so it needs no browser: Python 3 with numpy and Pillow. Run
from anywhere:

    python tools/icons/app_icon.py [--previews DIR]

--previews also writes pictures to look at into DIR: the Android icon under round and squircle
masks and themed, the .ico's frames magnified beside the full drawing at the same size, the macOS
icon, and the small drawing.
"""

import argparse
import io
import math
import os
import re
import struct
import xml.etree.ElementTree as ET

import numpy as np
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
APP = os.path.join(ROOT, 'assets', 'icons', 'app')
MASTER = os.path.join(APP, 'craftstudiopaint.svg')
SMALL_SVG = os.path.join(APP, 'craftstudiopaint-small.svg')
MARK_SVG = os.path.join(APP, 'craftstudiopaint-mark.svg')
ICO = os.path.join(APP, 'craftstudiopaint.ico')
ICNS = os.path.join(APP, 'craftstudiopaint.icns')
WINDOW_PNG = os.path.join(APP, 'craftstudiopaint-128.png')
IOS_PNG = os.path.join(APP, 'craftstudiopaint-ios.png')
RES = os.path.join(ROOT, 'android', 'app', 'src', 'main', 'res')

SVG_NS = '{http://www.w3.org/2000/svg}'
BLACK = (0.0, 0.0, 0.0)

# The Windows and Linux tile: the whole square, its corners rounded by an eighth of its side; the
# bear 80 % of its width (the small drawing 14 px of 16, 21 of 24, 28 of 32).
TILE_ROUND = 1 / 8
FULL_FILL = 0.80
SMALL_PX = {16: 14, 24: 21, 32: 28}
ICO_SIZES = [16, 24, 32, 48, 64, 128, 256]
# Linux's icon theme (hicolor) sizes, a folder each
HICOLOR = os.path.join(APP, 'hicolor')
HICOLOR_SIZES = [16, 24, 32, 48, 64, 128, 256, 512]

# Apple's grid (1024 px): the rounded square 824 px from 100 px in, its corners 185.4 px round, a
# shadow 28 px soft and 12 px down at half strength; the bear 600 px across on it.
MAC_SQUARE = (100.0, 824.0, 185.4)
MAC_SHADOW = (28.0, 12.0, 0.5)
MAC_BEAR = 600.0
# (type, pixels, drawing) for each picture in the .icns
ICNS_ENTRIES = [
    (b'icp4', 16, 'small'), (b'icp5', 32, 'small'), (b'ic11', 32, 'small'), (b'ic12', 64, 'full'),
    (b'ic07', 128, 'full'), (b'ic13', 256, 'full'), (b'ic08', 256, 'full'), (b'ic14', 512, 'full'),
    (b'ic09', 512, 'full'), (b'ic10', 1024, 'full'),
]

# iPad and iPhone: the bear's width of the whole square's, clear of the corners the system rounds.
IOS_FILL = 0.72

# Android: the foreground is 108 dp square, its safe zone the middle circle 66 dp across.
ANDROID_DP = 108.0
ANDROID_SAFE = 66.0
DENSITIES = [('mdpi', 1.0), ('hdpi', 1.5), ('xhdpi', 2.0), ('xxhdpi', 3.0), ('xxxhdpi', 4.0)]

# The small drawing, in the master's units: the head's outline thickened inwards by RING_GROW; a
# nose, an oval narrowed towards its foot (centre x, y, half width, half height, how much
# narrower its foot); a mouth: a short line down from inside the nose, then two round lobes
# (their radius, and where each ends: its angle up from its foot's far side, in radians).
RING_GROW = 36.0
NOSE = (512.0, 590.0, 120.0, 74.0, 0.3)
MOUTH_WIDTH = 62.0
MOUTH_TOP = 640.0
MOUTH_JOIN = 684.0
MOUTH_LOBE = 58.0
LOBE_END = 0.5


# ---- the master: paths, paints and the groups they are drawn in ----

def parse_path(d):
    """An SVG path of absolute M, L, C and Z as its subpaths: (start, [segment], closed), each
    segment ('L', end) or ('C', c1, c2, end)."""
    toks = re.findall(r'[A-Za-z]|[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?', d)
    subs, i, cmd = [], 0, None
    while i < len(toks):
        t = toks[i]
        if t.isalpha():
            if t not in 'MLCZ':
                raise ValueError(f'path command {t} is not drawn here')
            cmd, i = t, i + 1
            if cmd == 'Z':
                subs[-1][2] = True
            continue
        n = [float(v) for v in toks[i:i + {'M': 2, 'L': 2, 'C': 6}[cmd]]]
        i += len(n)
        if cmd == 'M':
            subs.append([(n[0], n[1]), [], False])
            cmd = 'L'
        elif cmd == 'L':
            subs[-1][1].append(('L', (n[0], n[1])))
        else:
            subs[-1][1].append(('C', (n[0], n[1]), (n[2], n[3]), (n[4], n[5])))
    return [tuple(s) for s in subs]


def flatten(subpaths, step=2.0):
    """Each subpath as an (N, 2) array of points, curves cut into chords about `step` units long."""
    out = []
    for start, segs, _ in subpaths:
        pts = [start]
        for seg in segs:
            if seg[0] == 'L':
                pts.append(seg[1])
                continue
            p0 = np.array(pts[-1])
            c1, c2, p3 = (np.array(p) for p in seg[1:])
            reach = np.linalg.norm(c1 - p0) + np.linalg.norm(c2 - c1) + np.linalg.norm(p3 - c2)
            t = np.linspace(0.0, 1.0, max(2, math.ceil(reach / step)) + 1)[1:, None]
            pts.extend(map(tuple, (1 - t) ** 3 * p0 + 3 * (1 - t) ** 2 * t * c1 + 3 * (1 - t) * t ** 2 * c2 + t ** 3 * p3))
        a = np.array(pts, dtype=np.float64)
        if np.allclose(a[0], a[-1]):
            a = a[:-1]
        out.append(a)
    return out


def signed_area(p):
    """The shoelace area: positive for an outline running clockwise on the screen (y down), whose
    inside is then on its right."""
    x, y = p[:, 0], p[:, 1]
    return 0.5 * float(np.sum(x * np.roll(y, -1) - np.roll(x, -1) * y))


def hex_rgb(s):
    s = s.strip().lstrip('#')
    if len(s) == 3:
        s = ''.join(c * 2 for c in s)
    return tuple(int(s[k:k + 2], 16) / 255.0 for k in (0, 2, 4))


def offset_of(v):
    v = v.strip()
    return float(v[:-1]) / 100.0 if v.endswith('%') else float(v)


class Paint:
    """A flat colour or a gradient (user-space units), evaluated as straight RGB and alpha."""

    def __init__(self, kind, stops=None, rgb=None, geom=None):
        self.kind, self.stops, self.rgb, self.geom = kind, stops, rgb, geom

    def at(self, ux, uy):
        if self.kind == 'flat':
            shape = ux.shape
            return (np.broadcast_to(np.array(self.rgb, np.float32), shape + (3,)), np.ones(shape, np.float32))
        if self.kind == 'radial':
            cx, cy, r = self.geom
            t = np.hypot(ux - cx, uy - cy) / r
        else:
            x1, y1, x2, y2 = self.geom
            dx, dy = x2 - x1, y2 - y1
            t = ((ux - x1) * dx + (uy - y1) * dy) / (dx * dx + dy * dy)
        t = np.clip(t, 0.0, 1.0)
        offs = np.array([s[0] for s in self.stops])
        rgb = np.stack([np.interp(t, offs, [s[1][k] for s in self.stops]) for k in range(3)], -1)
        alpha = np.interp(t, offs, [s[2] for s in self.stops])
        return rgb.astype(np.float32), alpha.astype(np.float32)


def flat(rgb):
    return Paint('flat', rgb=rgb)


class Shape:
    """What a layer covers: everything ('all'), filled outlines ('fill', by the nonzero or even-odd
    rule), stroked polylines ('stroke', round ends and joins) or any of several ('union', its
    contours the shapes)."""

    def __init__(self, kind, contours=None, rule='nonzero', width=0.0, closed=False):
        self.kind, self.contours, self.rule, self.width, self.closed = kind, contours, rule, width, closed


EVERYWHERE = Shape('all')


def load_master(path=MASTER):
    """The master's groups, in order: (clip shape, [(layer shape, paint)]), and its path data by
    clip path id (for the Android layers)."""
    root = ET.parse(path).getroot()
    paints, clips, clip_d = {}, {}, {}
    for el in root.iter():
        tag = el.tag.replace(SVG_NS, '')
        if tag in ('radialGradient', 'linearGradient'):
            if el.get('gradientUnits') != 'userSpaceOnUse' or el.get('fx') or el.get('fy') or el.get('gradientTransform'):
                raise ValueError(f'gradient {el.get("id")}: only user-space gradients without a focus or transform')
            stops = [(offset_of(s.get('offset')), hex_rgb(s.get('stop-color')), float(s.get('stop-opacity', '1')))
                     for s in el if s.tag.replace(SVG_NS, '') == 'stop']
            if tag == 'radialGradient':
                geom = tuple(float(el.get(k)) for k in ('cx', 'cy', 'r'))
                paints[el.get('id')] = Paint('radial', stops, geom=geom)
            else:
                geom = tuple(float(el.get(k)) for k in ('x1', 'y1', 'x2', 'y2'))
                paints[el.get('id')] = Paint('linear', stops, geom=geom)
        elif tag == 'clipPath':
            (p,) = [c for c in el if c.tag.replace(SVG_NS, '') == 'path']
            d = p.get('d')
            clip_d[el.get('id')] = d
            # inside a clip path the rule is clip-rule's (fill-rule counts for nothing there)
            clips[el.get('id')] = Shape('fill', flatten(parse_path(d)), p.get('clip-rule', 'nonzero'))
    groups = []
    for g in root:
        if g.tag.replace(SVG_NS, '') != 'g':
            continue
        clip = clips[re.fullmatch(r'url\(#(.+)\)', g.get('clip-path')).group(1)]
        layers = []
        for el in g:
            tag = el.tag.replace(SVG_NS, '')
            fill = el.get('fill')
            m = re.fullmatch(r'url\(#(.+)\)', fill)
            paint = paints[m.group(1)] if m else flat(hex_rgb(fill))
            if tag == 'rect':
                # the master's rectangles cover it all (the group's clip shapes them)
                if any(float(el.get(k, '0')) > 0 for k in ('x', 'y')) or min(float(el.get(k)) for k in ('width', 'height')) < 1024:
                    raise ValueError('a rectangle short of the whole drawing')
                layers.append((EVERYWHERE, paint))
            elif tag == 'path':
                layers.append((Shape('fill', flatten(parse_path(el.get('d'))), el.get('fill-rule', 'nonzero')), paint))
            else:
                raise ValueError(f'<{tag}> is not drawn here')
        groups.append((clip, layers))
    return groups, clip_d


# ---- drawing ----

class Place:
    """Where the drawing lands: pixel = unit * scale + (ox, oy), on an n x n picture."""

    def __init__(self, n, scale, ox, oy):
        self.n, self.scale, self.ox, self.oy = n, scale, ox, oy

    def px(self, pts):
        return pts * self.scale + np.array([self.ox, self.oy])


def samples_for(n):
    """Samples a side within each pixel: enough for 64 levels of coverage and more when small."""
    return int(min(16, max(8, 4096 // n)))


def fill_coverage(contours, rule, n, ss):
    """How much of each pixel the filled contours (pixel units) cover: ss x ss samples a pixel,
    counted along each row of samples from the crossings of the edges."""
    x0 = np.concatenate([c[:, 0] for c in contours])
    y0 = np.concatenate([c[:, 1] for c in contours])
    x1 = np.concatenate([np.roll(c[:, 0], -1) for c in contours])
    y1 = np.concatenate([np.roll(c[:, 1], -1) for c in contours])
    keep = y0 != y1
    x0, y0, x1, y1 = x0[keep], y0[keep], x1[keep], y1[keep]
    dirs = np.where(y1 > y0, 1, -1).astype(np.int16)
    # sample row j sits at y = (j + 0.5) / ss; an edge crosses the rows with min <= y < max
    jlo = np.ceil(np.minimum(y0, y1) * ss - 0.5).astype(np.int64)
    jhi = np.ceil(np.maximum(y0, y1) * ss - 0.5).astype(np.int64) - 1
    w = n * ss
    cov = np.zeros((n, n), np.float32)
    band = max(1, (1 << 22) // (w * ss))
    for r0 in range(0, n, band):
        r1 = min(n, r0 + band)
        s0, s1 = r0 * ss, r1 * ss
        a, b = np.maximum(jlo, s0), np.minimum(jhi, s1 - 1)
        count = b - a + 1
        m = count > 0
        if not m.any():
            continue
        count = count[m]
        idx = np.repeat(np.nonzero(m)[0], count)
        rows = np.repeat(a[m], count) + (np.arange(len(idx)) - np.repeat(np.cumsum(count) - count, count))
        ys = (rows + 0.5) / ss
        xs = x0[idx] + (ys - y0[idx]) * (x1[idx] - x0[idx]) / (y1[idx] - y0[idx])
        # a sample is right of a crossing at x when (i + 0.5) / ss > x
        cols = np.clip(np.floor(xs * ss - 0.5).astype(np.int64) + 1, 0, w)
        diff = np.zeros((s1 - s0, w + 1), np.int16)
        np.add.at(diff, (rows - s0, cols), dirs[idx])
        wind = np.cumsum(diff[:, :w], axis=1, dtype=np.int16)
        inside = (wind != 0) if rule == 'nonzero' else ((wind & 1) == 1)
        cov[r0:r1] = inside.reshape(r1 - r0, ss, n, ss).sum(axis=(1, 3), dtype=np.uint16) / float(ss * ss)
    return cov


def stroke_coverage(lines, half, closed, n):
    """How much of each pixel a stroke covers: its half width less the pixel centre's distance to
    the polylines (pixel units), round at the ends and joins."""
    ys, xs = np.mgrid[0:n, 0:n].astype(np.float32) + 0.5
    best = np.full((n, n), np.inf, np.float32)
    for line in lines:
        pts = np.vstack([line, line[:1]]) if closed else line
        for (ax, ay), (bx, by) in zip(pts[:-1], pts[1:]):
            dx, dy = bx - ax, by - ay
            l2 = dx * dx + dy * dy
            t = np.clip(((xs - ax) * dx + (ys - ay) * dy) / l2, 0, 1) if l2 > 0 else 0.0
            best = np.minimum(best, np.hypot(xs - ax - t * dx, ys - ay - t * dy))
    return np.clip(half - best + 0.5, 0.0, 1.0)


def coverage(shape, place):
    n = place.n
    if shape.kind == 'all':
        return np.ones((n, n), np.float32)
    if shape.kind == 'fill':
        return fill_coverage([place.px(c) for c in shape.contours], shape.rule, n, samples_for(n))
    if shape.kind == 'stroke':
        return stroke_coverage([place.px(c) for c in shape.contours], shape.width * place.scale / 2, shape.closed, n)
    if shape.kind == 'union':
        return np.maximum.reduce([coverage(s, place) for s in shape.contours])
    raise ValueError(shape.kind)


def draw(groups, place, under=None):
    """The groups drawn in order over `under` (premultiplied RGBA floats, n x n x 4; clear if
    None), each group's layers composited, then cut to its clip."""
    n = place.n
    out = np.zeros((n, n, 4), np.float32) if under is None else under.copy()
    ys, xs = np.mgrid[0:n, 0:n].astype(np.float64) + 0.5
    ux, uy = (xs - place.ox) / place.scale, (ys - place.oy) / place.scale
    for clip, layers in groups:
        buf = np.zeros((n, n, 4), np.float32)
        for shape, paint in layers:
            rgb, alpha = paint.at(ux, uy)
            a = alpha * coverage(shape, place)
            buf = np.concatenate([rgb * a[..., None], a[..., None]], -1) + buf * (1 - a[..., None])
        buf *= coverage(clip, place)[..., None]
        out = buf + out * (1 - buf[..., 3:4])
    return out


def to_image(pm):
    """Premultiplied floats as an 8-bit straight RGBA picture."""
    a = pm[..., 3:4]
    rgb = np.where(a > 0, pm[..., :3] / np.maximum(a, 1e-8), 0)
    return Image.fromarray(np.round(np.concatenate([rgb, a], -1).clip(0, 1) * 255).astype(np.uint8), 'RGBA')


def rounded_square(x, y, side, radius, step=0.5):
    """A rounded square's outline, as points."""
    pts = []
    for cx, cy, a0 in ((x + side - radius, y + radius, -90), (x + side - radius, y + side - radius, 0),
                       (x + radius, y + side - radius, 90), (x + radius, y + radius, 180)):
        k = max(4, math.ceil(radius * math.pi / 2 / step))
        for t in np.linspace(a0, a0 + 90, k + 1):
            pts.append((cx + radius * math.cos(math.radians(t)), cy + radius * math.sin(math.radians(t))))
    return np.array(pts)


# ---- the small drawing ----

def thickened_ring(outer, inner, grow):
    """The head's ring with its inner edge moved `grow` units into the hole: each point of the
    inner outline along its normal (the outline is smooth and its tightest turn wider than
    `grow`, which the caller checks)."""
    into_hole = 1.0 if signed_area(inner) > 0 else -1.0
    tangent = np.roll(inner, -1, 0) - np.roll(inner, 1, 0)
    tangent /= np.linalg.norm(tangent, axis=1, keepdims=True)
    # (tx, ty) turned a quarter: with y down, (-ty, tx) points right of the way the outline runs
    normal = np.stack([-tangent[:, 1], tangent[:, 0]], 1) * into_hole
    return [outer, inner + normal * grow]


def crosses_itself(p):
    """Whether a closed outline crosses itself (any two edges not side by side meet)."""
    def cross(u, v):
        return u[..., 0] * v[..., 1] - u[..., 1] * v[..., 0]

    a, b = p, np.roll(p, -1, 0)
    n = len(p)
    for i in range(n):
        j = np.arange(i + 2, n if i else n - 1)
        if not len(j):
            continue
        d1 = cross(b[i] - a[i], a[j] - a[i])
        d2 = cross(b[i] - a[i], b[j] - a[i])
        d3 = cross(b[j] - a[j], a[i] - a[j])
        d4 = cross(b[j] - a[j], b[i] - a[j])
        if np.any((d1 * d2 < 0) & (d3 * d4 < 0)):
            return True
    return False


def nose_outline(cx, cy, rx, ry, narrow, k=96):
    """An oval, its lower half drawn in towards its foot by `narrow`."""
    t = np.linspace(0, 2 * math.pi, k, endpoint=False)
    squeeze = 1 - narrow * np.maximum(0, np.sin(t))
    return np.stack([cx + rx * np.cos(t) * squeeze, cy + ry * np.sin(t)], 1)


def mouth_line():
    """The mouth's lines: two round lobes hanging from MOUTH_JOIN on either side of the middle
    (each from the middle round its foot and up its far side to LOBE_END), and the line from the
    middle up into the nose."""
    cx, r = NOSE[0], MOUTH_LOBE
    turn = np.linspace(math.pi, LOBE_END, 25)
    left = np.stack([cx - r - r * np.cos(turn), MOUTH_JOIN + r * np.sin(turn)], 1)
    right = np.stack([cx + r + r * np.cos(turn), MOUTH_JOIN + r * np.sin(turn)], 1)
    return left, right, np.array([(cx, MOUTH_JOIN), (cx, MOUTH_TOP)])


def small_drawing(groups):
    """The small drawing's groups: the head's colours in the thickened ring, the face's in the
    nose and mouth (the colours only: not the master's shading in the ears and curls)."""
    (head_clip, head_layers), (_, face_layers) = groups
    outer, inner = head_clip.contours
    ring = thickened_ring(outer, inner, RING_GROW)
    if crosses_itself(ring[1][::4]):
        raise ValueError('the thickened outline crosses itself: RING_GROW is too big')
    snout = Shape('union', [Shape('fill', [nose_outline(*NOSE)]),
                            Shape('stroke', list(mouth_line()), width=MOUTH_WIDTH)])

    def colours(layers):
        return [(shape, paint) for shape, paint in layers if shape.kind == 'all']

    return [(Shape('fill', ring, 'evenodd'), colours(head_layers)), (snout, colours(face_layers))], ring


def simplified(points, within=0.25):
    """The polyline's points with those dropped that lie within `within` units of the line their
    neighbours left make (Ramer, Douglas and Peucker)."""
    keep = np.zeros(len(points), bool)
    keep[0] = keep[-1] = True
    todo = [(0, len(points) - 1)]
    while todo:
        i, j = todo.pop()
        if j <= i + 1:
            continue
        a, b = points[i], points[j]
        ab = b - a
        span = np.hypot(*ab)
        mid = points[i + 1:j]
        if span == 0:
            far = np.hypot(*(mid - a).T)
        else:
            far = np.abs(ab[0] * (mid[:, 1] - a[1]) - ab[1] * (mid[:, 0] - a[0])) / span
        k = int(np.argmax(far))
        if far[k] > within:
            keep[i + 1 + k] = True
            todo += [(i, i + 1 + k), (i + 1 + k, j)]
    return points[keep]


def small_svg(groups, ring, master_text):
    """The small drawing as an SVG beside the master (to look at; this script draws its own)."""
    defs = re.search(r'<defs>(.*)</defs>', master_text, re.S).group(1)
    # the master's gradients, without its clip paths
    grads = '\n'.join(m.group(0) for m in re.finditer(r'\s*<(radial|linear)Gradient\b.*?</\1Gradient>', defs, re.S))

    def d_of(contours):
        return ' '.join('M ' + ' L '.join(f'{x:.1f} {y:.1f}' for x, y in simplified(c)) + ' Z' for c in contours)

    def polyline(p):
        return 'M ' + ' L '.join(f'{x:.2f} {y:.2f}' for x, y in p)

    def rects(group):
        inside = re.search(rf'<g id="{group}"[^>]*>(.*?)</g>', master_text, re.S).group(1)
        return ''.join(m.group(0) for m in re.finditer(r'\s*<rect [^>]*/>', inside))
    lobes = mouth_line()
    return f'''<?xml version="1.0" encoding="UTF-8"?>
<!-- The app icon's small drawing (16 to 32 px), made by tools/icons/app_icon.py from craftstudiopaint.svg: the head's outline {RING_GROW:g} units thicker inside, the snout only a nose and a mouth. Generated: change the script and run it again. -->
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">
  <defs>
    <clipPath id="clip-head-small">
      <path clip-rule="evenodd" d="{d_of(ring)}"/>
    </clipPath>
    <mask id="mask-snout" maskUnits="userSpaceOnUse" x="0" y="0" width="1024" height="1024">
      <path fill="#fff" d="{d_of([nose_outline(*NOSE)])}"/>
      <g fill="none" stroke="#fff" stroke-width="{MOUTH_WIDTH:g}" stroke-linecap="round" stroke-linejoin="round">
        {''.join(f'<path d="{polyline(p)}"/>' for p in lobes)}
      </g>
    </mask>
{grads}
  </defs>
  <g id="bear-head" clip-path="url(#clip-head-small)">{rects('bear-head')}
  </g>
  <g id="bear-snout" mask="url(#mask-snout)">{rects('bear-face')}
  </g>
</svg>
'''


def mark_svg(ring):
    """The app's mark: the small drawing's shapes flat, in the colour they are drawn in
    (`currentColor`). (The interface's AppLogo icon is drawn from the master instead, by
    tools/icons/draw_icons.py.)"""
    def d_of(contours):
        return ' '.join('M ' + ' L '.join(f'{x:.1f} {y:.1f}' for x, y in simplified(c, 0.5)) + ' Z' for c in contours)

    def polyline(p):
        return 'M ' + ' L '.join(f'{x:.1f} {y:.1f}' for x, y in simplified(p, 0.5))

    lines = '\n'.join(f'    <path d="{polyline(p)}"/>' for p in mouth_line())
    return f'''<?xml version="1.0" encoding="UTF-8"?>
<!-- The app's mark, flat in one colour, for the interface: the small drawing (craftstudiopaint-small.svg) without its colours, the head's outline and the snout. Made by tools/icons/app_icon.py (the interface's AppLogo icon is drawn from the master instead, by tools/icons/draw_icons.py). Generated: change the script and run it again. -->
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024" fill="currentColor">
  <path id="head" fill-rule="evenodd" d="{d_of(ring)}"/>
  <path id="nose" d="{d_of([nose_outline(*NOSE)])}"/>
  <g id="mouth" fill="none" stroke="currentColor" stroke-width="{MOUTH_WIDTH:g}" stroke-linecap="round" stroke-linejoin="round">
{lines}
  </g>
</svg>
'''


# ---- placing the bear ----

def ink_box(groups):
    """The bear's extent in its own units: the head's outer outline (left, top, right, bottom)."""
    outer = groups[0][0].contours[0]
    return outer[:, 0].min(), outer[:, 1].min(), outer[:, 0].max(), outer[:, 1].max()


def on_tile(n, drawing, width_px):
    """`drawing` (its groups) on a black tile n px square, its corners rounded, the bear
    `width_px` across, in the middle."""
    l, t, r, b = ink_box(drawing)
    s = width_px / (r - l)
    place = Place(n, s, n / 2 - s * (l + r) / 2, n / 2 - s * (t + b) / 2)
    tile = coverage(Shape('fill', [rounded_square(0, 0, n, n * TILE_ROUND, step=0.25)]), Place(n, 1.0, 0, 0))
    under = np.zeros((n, n, 4), np.float32)
    under[..., 3] = tile
    return to_image(draw(drawing, place, under))


def picture(n, kind, full, small):
    """The Windows and Linux icon n px square."""
    if kind == 'small':
        return on_tile(n, small, SMALL_PX.get(n, round(n * 0.875)))
    return on_tile(n, full, n * FULL_FILL)


def ios_picture(n, drawing):
    """The iPad's and iPhone's icon n px square: the bear on black to every corner, nothing clear."""
    l, t, r, b = ink_box(drawing)
    s = n * IOS_FILL / (r - l)
    under = np.zeros((n, n, 4), np.float32)
    under[..., 3] = 1.0
    place = Place(n, s, n / 2 - s * (l + r) / 2, n / 2 - s * (t + b) / 2)
    return to_image(draw(drawing, place, under)).convert('RGB')


def box_blur(a, reach, axis):
    """Each value the mean of those `reach` either side of it along `axis` (zero past the edges)."""
    pad = [(0, 0), (0, 0)]
    pad[axis] = (reach + 1, reach)
    c = np.cumsum(np.pad(a, pad), axis)
    span = 2 * reach + 1
    return (np.take(c, range(span, c.shape[axis]), axis) - np.take(c, range(0, c.shape[axis] - span), axis)) / span


def mac_picture(n, drawing):
    """The macOS icon n px square: the bear on a black rounded square with Apple's margins and
    shadow."""
    k = n / 1024.0
    inset, side, radius = (v * k for v in MAC_SQUARE)
    blur, drop, strength = MAC_SHADOW
    base = Place(n, 1.0, 0, 0)
    square = coverage(Shape('fill', [rounded_square(inset, inset, side, radius, step=0.25)]), base)
    # the shadow: the square's coverage moved down and softened (a box blur thrice is near a
    # Gaussian's)
    shadow = np.zeros_like(square)
    dy = drop * k
    whole, part = int(math.floor(dy)), dy - math.floor(dy)
    shadow[whole:] += square[:n - whole] * (1 - part)
    shadow[whole + 1:] += square[:n - whole - 1] * part
    reach = max(1, round(blur * k / 2))
    for _ in range(3):
        shadow = box_blur(box_blur(shadow, reach, 0), reach, 1)
    under = np.zeros((n, n, 4), np.float32)
    under[..., 3] = shadow * strength
    under = np.concatenate([np.zeros((n, n, 3), np.float32), square[..., None]], -1) + under * (1 - square[..., None])
    l, t, r, b = ink_box(drawing)
    s = MAC_BEAR * k / (r - l)
    place = Place(n, s, n / 2 - s * (l + r) / 2, n / 2 - s * (t + b) / 2)
    return to_image(draw(drawing, place, under))


def safe_circle(groups):
    """The circle round the bear about the middle of its extent (the ears reach it): centre
    (x, y) and radius, in the bear's units."""
    pts = np.vstack(groups[0][0].contours)
    l, t, r, b = ink_box(groups)
    cx, cy = (l + r) / 2, (t + b) / 2
    return cx, cy, float(np.hypot(pts[:, 0] - cx, pts[:, 1] - cy).max())


def android_place(groups, density):
    """The bear's place on the 108 dp foreground at `density` px a dp: in the middle, its circle
    the 66 dp safe circle, so no launcher's mask cuts its ears."""
    cx, cy, radius = safe_circle(groups)
    s_dp = ANDROID_SAFE / 2 / radius
    n = round(ANDROID_DP * density)
    s = s_dp * density
    return Place(n, s, n / 2 - s * cx, n / 2 - s * cy), (s_dp, ANDROID_DP / 2 - s_dp * cx, ANDROID_DP / 2 - s_dp * cy)


def monochrome_xml(clip_d, dp_place):
    s, tx, ty = dp_place
    head, face = clip_d['clip-head'], clip_d['clip-face']
    return f'''<?xml version="1.0" encoding="utf-8"?>
<!-- The themed icon: the bear's outline in one colour, which the launcher tints; the same place as the foreground's bear (assets/icons/app/craftstudiopaint.svg). Generated by tools/icons/app_icon.py. -->
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <group
        android:scaleX="{s:.6f}"
        android:scaleY="{s:.6f}"
        android:translateX="{tx:.4f}"
        android:translateY="{ty:.4f}">
        <!-- the head -->
        <path
            android:fillColor="#FFFFFFFF"
            android:fillType="evenOdd"
            android:pathData="{head}" />
        <!-- the face -->
        <path
            android:fillColor="#FFFFFFFF"
            android:pathData="{face}" />
    </group>
</vector>
'''


ADAPTIVE_XML = '''<?xml version="1.0" encoding="utf-8"?>
<!-- The app's icon: the rainbow bear (assets/icons/app/craftstudiopaint.svg) on black; its layers made by tools/icons/app_icon.py. -->
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/ic_launcher_background" />
    <foreground android:drawable="@mipmap/ic_launcher_foreground" />
    <monochrome android:drawable="@drawable/ic_launcher_monochrome" />
</adaptive-icon>
'''


# ---- files ----

def png_bytes(img):
    buf = io.BytesIO()
    img.save(buf, 'PNG', optimize=True)
    return buf.getvalue()


def write_ico(path, frames):
    """An .ico of PNG frames (Windows Vista and later read them at every size)."""
    data = [png_bytes(f) for f in frames]
    head = struct.pack('<HHH', 0, 1, len(frames))
    offset = 6 + 16 * len(frames)
    entries = b''
    for f, d in zip(frames, data):
        w = f.size[0]
        entries += struct.pack('<BBBBHHII', w % 256, w % 256, 0, 0, 1, 32, len(d), offset)
        offset += len(d)
    with open(path, 'wb') as fh:
        fh.write(head + entries + b''.join(data))


def write_icns(path, entries):
    """An .icns of PNG pictures, with its table of contents."""
    body = [(kind, png_bytes(img)) for kind, img in entries]
    toc = b''.join(kind + struct.pack('>I', len(d) + 8) for kind, d in body)
    chunks = b'TOC ' + struct.pack('>I', len(toc) + 8) + toc
    chunks += b''.join(kind + struct.pack('>I', len(d) + 8) + d for kind, d in body)
    with open(path, 'wb') as fh:
        fh.write(b'icns' + struct.pack('>I', len(chunks) + 8) + chunks)


def write_text(path, text):
    with open(path, 'w', encoding='utf-8', newline='\n') as fh:
        fh.write(text)


# ---- previews ----

def squircle(n, power=4.0):
    """A squircle mask n px square (|x|^power + |y|^power <= 1), its edge supersampled."""
    k = 4
    ys, xs = (np.mgrid[0:n * k, 0:n * k] + 0.5) / (n * k) * 2 - 1
    inside = (np.abs(xs) ** power + np.abs(ys) ** power) <= 1
    return inside.reshape(n, k, n, k).mean(axis=(1, 3))


def circle(n):
    k = 4
    ys, xs = (np.mgrid[0:n * k, 0:n * k] + 0.5) / (n * k) * 2 - 1
    return (np.hypot(xs, ys) <= 1).reshape(n, k, n, k).mean(axis=(1, 3))


def on_page(img, page=(154, 160, 166)):
    bg = Image.new('RGBA', img.size, page + (255,))
    bg.alpha_composite(img)
    return bg


def previews(out, full, small, groups, clip_d):
    os.makedirs(out, exist_ok=True)
    # Android: the foreground over black at 4 px a dp; the launcher shows the middle 72 dp
    place, _ = android_place(groups, 4.0)
    under = np.zeros((place.n, place.n, 4), np.float32)
    under[..., 3] = 1.0
    layer = to_image(draw(full, place, under))
    seen = layer.crop((72, 72, 360, 360))
    sheet = Image.new('RGBA', (288 * 3 + 80, 288 + 40), (154, 160, 166, 255))
    for k, mask in enumerate((circle(288), squircle(288))):
        a = Image.fromarray(np.round(mask * 255).astype(np.uint8))
        icon = seen.copy()
        icon.putalpha(a)
        sheet.alpha_composite(icon, (20 + k * 308, 20))
        icon.save(os.path.join(out, ['android-circle.png', 'android-squircle.png'][k]))
    # the whole layer with its safe circle (66 dp) and the masks' reach (72 dp) marked
    marked = layer.copy()
    px = np.array(marked)
    ys, xs = np.mgrid[0:432, 0:432] + 0.5
    rr = np.hypot(xs - 216, ys - 216)
    px[np.abs(rr - 132) < 1.0] = (255, 255, 255, 255)
    px[np.abs(rr - 144) < 1.0] = (255, 80, 80, 255)
    Image.fromarray(px).save(os.path.join(out, 'android-layer-safe-zone.png'))
    # themed: the monochrome layer tinted on a pale themed background
    mono_groups = [(Shape('fill', flatten(parse_path(clip_d['clip-head'])), 'evenodd'), [(EVERYWHERE, flat((0.16, 0.2, 0.33)))]),
                   (Shape('fill', flatten(parse_path(clip_d['clip-face']))), [(EVERYWHERE, flat((0.16, 0.2, 0.33)))])]
    under = np.zeros((place.n, place.n, 4), np.float32)
    under[...] = (0.84, 0.88, 1.0, 1.0)
    themed = to_image(draw(mono_groups, place, under)).crop((72, 72, 360, 360))
    themed.putalpha(Image.fromarray(np.round(circle(288) * 255).astype(np.uint8)))
    themed.save(os.path.join(out, 'android-themed.png'))
    sheet.alpha_composite(themed, (20 + 2 * 308, 20))
    sheet.save(os.path.join(out, 'android-sheet.png'))
    # the .ico's small frames, magnified 8 times, beside the full drawing at the same size
    rows = []
    for n in (16, 24, 32):
        s_img = picture(n, 'small', full, small)
        f_img = picture(n, 'full', full, small)
        s_img.save(os.path.join(out, f'ico-{n}-small.png'))
        f_img.save(os.path.join(out, f'ico-{n}-full.png'))
        rows.append((n, s_img, f_img))
    w = 20 + 2 * (32 * 8 + 20) + 2 * (32 + 20)
    h = 20 + sum(n * 8 + 20 for n, _, _ in rows)
    for page, name in (((154, 160, 166), 'ico-small-vs-full.png'), ((255, 255, 255), 'ico-small-vs-full-on-white.png')):
        sheet = Image.new('RGBA', (w, h), page + (255,))
        y = 20
        for n, s_img, f_img in rows:
            sheet.alpha_composite(s_img.resize((n * 8, n * 8), Image.NEAREST), (20, y))
            sheet.alpha_composite(f_img.resize((n * 8, n * 8), Image.NEAREST), (40 + 32 * 8, y))
            sheet.alpha_composite(s_img, (60 + 2 * 32 * 8, y))
            sheet.alpha_composite(f_img, (80 + 2 * 32 * 8 + 32, y))
            y += n * 8 + 20
        sheet.save(os.path.join(out, name))
    # the macOS icon, and the small drawing big
    mac = mac_picture(1024, full)
    mac.save(os.path.join(out, 'macos-1024.png'))
    on_page(mac.resize((512, 512), Image.LANCZOS), (236, 236, 236)).save(os.path.join(out, 'macos-512-on-light.png'))
    on_page(mac.resize((512, 512), Image.LANCZOS), (40, 40, 44)).save(os.path.join(out, 'macos-512-on-dark.png'))
    on_page(mac_picture(32, small), (236, 236, 236)).resize((256, 256), Image.NEAREST).save(os.path.join(out, 'macos-32-small-x8.png'))
    on_tile(512, small, 512 * FULL_FILL).save(os.path.join(out, 'small-drawing-512.png'))
    on_tile(512, full, 512 * FULL_FILL).save(os.path.join(out, 'full-drawing-512.png'))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('--previews', help='also write pictures to look at into this folder')
    ap.add_argument('--master-only', help='only draw the master, 1024 px clear, into this PNG (to compare)')
    args = ap.parse_args()
    groups, clip_d = load_master()
    if args.master_only:
        to_image(draw(groups, Place(1024, 1.0, 0, 0))).save(args.master_only)
        return
    outer, inner = groups[0][0].contours
    # the Android clip paths keep the master's nonzero rule: its ring's outlines turn opposite ways
    if signed_area(outer) * signed_area(inner) >= 0:
        raise ValueError("the head's outlines turn the same way: the themed layer would fill its hole")
    small, ring = small_drawing(groups)
    with open(MASTER, encoding='utf-8') as fh:
        write_text(SMALL_SVG, small_svg(small, ring, fh.read()))
    write_text(MARK_SVG, mark_svg(ring))

    write_ico(ICO, [picture(n, 'small' if n in SMALL_PX else 'full', groups, small) for n in ICO_SIZES])
    write_icns(ICNS, [(kind, mac_picture(n, small if art == 'small' else groups)) for kind, n, art in ICNS_ENTRIES])
    picture(128, 'full', groups, small).save(WINDOW_PNG, optimize=True)
    ios_picture(1024, groups).save(IOS_PNG, optimize=True)
    for n in HICOLOR_SIZES:
        folder = os.path.join(HICOLOR, f'{n}x{n}', 'apps')
        os.makedirs(folder, exist_ok=True)
        picture(n, 'small' if n in SMALL_PX else 'full', groups, small).save(
            os.path.join(folder, 'craftstudiopaint.png'), optimize=True)

    for name, density in DENSITIES:
        place, dp_place = android_place(groups, density)
        folder = os.path.join(RES, f'mipmap-{name}')
        os.makedirs(folder, exist_ok=True)
        to_image(draw(groups, place)).save(os.path.join(folder, 'ic_launcher_foreground.png'), optimize=True)
    write_text(os.path.join(RES, 'drawable', 'ic_launcher_monochrome.xml'), monochrome_xml(clip_d, dp_place))
    write_text(os.path.join(RES, 'mipmap-anydpi', 'ic_launcher.xml'), ADAPTIVE_XML)
    stale = os.path.join(RES, 'drawable', 'ic_launcher_foreground.xml')
    if os.path.exists(stale):
        os.remove(stale)
    cx, cy, radius = safe_circle(groups)
    print(f'icons made: the bear {ink_box(groups)}, its circle ({cx:.1f}, {cy:.1f}) r {radius:.1f}')
    if args.previews:
        previews(args.previews, groups, small, groups, clip_d)
        print(f'previews in {args.previews}')


if __name__ == '__main__':
    main()

"""Draws Craft Studio Paint's own interface icons from plain geometry (docs/icons/STYLE_GUIDE.md) and
puts them in place: an SVG master per icon (assets/icons/craftstudiopaint/<name>.svg, a 24-unit
grid) and the core's table of the same shapes (crates/core/src/ui/icon_data.rs), which both apps
draw through the core. The app's logo (AppLogo) is the app icon's bear in a rounded frame, read
from the icon's master, assets/icons/app/craftstudiopaint.svg: run this again when it changes.
Needs nothing beyond Python 3. Run from anywhere:

    python tools/icons/draw_icons.py
"""

import math
import os
import re
import xml.etree.ElementTree as ElementTree

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
MASTERS = os.path.join(ROOT, 'assets', 'icons', 'craftstudiopaint')
TABLE = os.path.join(ROOT, 'crates', 'core', 'src', 'ui', 'icon_data.rs')
APP_ICON = os.path.join(ROOT, 'assets', 'icons', 'app', 'craftstudiopaint.svg')
# openly licensed icon sets' SVGs used here, each set in its own folder with its licence
VENDORED = os.path.join(ROOT, 'assets', 'icons', 'third_party')

W = 0.8  # half a line's width (lines are 1.6 units)
GAP = 1.2  # a knockout's width


# ---- primitives: each a dict; 'cut' ones take away from what was drawn before them ----

def cap(a, b, r=W):
    """A line from a to b, r each side, round ends."""
    return {'k': 'cap', 'p': [a[0], a[1], b[0], b[1]], 'r': r}


def dot(c, r):
    return {'k': 'disc', 'p': [c[0], c[1]], 'r': r}


def ring(c, r, w=W):
    """A circle's outline: radius r to the middle of its line, w each side."""
    return {'k': 'ring', 'p': [c[0], c[1], r], 'r': w}


def arc(c, r, a0, a1, w=W):
    """Part of a circle's outline from angle a0 to a1 (degrees, clockwise on the screen from +x),
    round ends."""
    return {'k': 'arc', 'p': [c[0], c[1], r, a0, a1], 'r': w}


def poly(pts, r=0.0):
    """A filled polygon, its corners rounded by r (it grows by r)."""
    return {'k': 'poly', 'p': [v for p in pts for v in p], 'r': r}


def shaded(pts, a=(0, 0), b=(24, 24), alpha=(1.0, 0.0), r=0.0):
    """A filled polygon (corners rounded by r) whose ink fades along a line: `alpha[0]` of solid at
    `a` and before it, `alpha[1]` at `b` and past it (a gradient's picture, or a part shown dimmed
    with both the same)."""
    return {'k': 'ramp', 'p': [a[0], a[1], alpha[0], b[0], b[1], alpha[1]] + [v for p in pts for v in p], 'r': r}


def _ramp_points(v):
    """A ramp's numbers as its points (its line's two ends, then its polygon's corners)."""
    return [(v[0], v[1]), (v[3], v[4])] + list(zip(v[6::2], v[7::2]))


def _ramp_numbers(v, pts):
    return [pts[0][0], pts[0][1], v[2], pts[1][0], pts[1][1], v[5]] + [c for pt in pts[2:] for c in pt]


def line(pts, r=W, closed=False):
    """A polyline of capsules."""
    seq = list(pts) + ([pts[0]] if closed else [])
    return [cap(a, b, r) for a, b in zip(seq, seq[1:])]


def box(x0, y0, x1, y1, r=0.0):
    """A filled rectangle with corners rounded by r (inside its bounds)."""
    return poly([(x0 + r, y0 + r), (x1 - r, y0 + r), (x1 - r, y1 - r), (x0 + r, y1 - r)], r)


def frame(x0, y0, x1, y1, w=W):
    """A rectangle's outline, its line centred on the bounds."""
    return line([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], w, True)


def cut(prims):
    prims = prims if isinstance(prims, list) else [prims]
    return [dict(p, cut=True) for p in prims]


def flat(items):
    out = []
    for it in items:
        if isinstance(it, list):
            out.extend(flat(it))
        else:
            out.append(it)
    return out


def moved(prims, dx, dy):
    out = []
    for p in flat(prims):
        q = dict(p)
        v = list(p['p'])
        if p['k'] in ('cap', 'poly'):
            v = [x + (dx if i % 2 == 0 else dy) for i, x in enumerate(v)]
        elif p['k'] == 'ramp':
            v = _ramp_numbers(v, [(x + dx, y + dy) for x, y in _ramp_points(v)])
        else:
            v[0] += dx
            v[1] += dy
        q['p'] = v
        out.append(q)
    return out


def turned(prims, deg, about=(12, 12)):
    """Turned clockwise on the screen by deg round `about`."""
    a = math.radians(deg)
    ca, sa = math.cos(a), math.sin(a)

    def tp(x, y):
        x, y = x - about[0], y - about[1]
        return (about[0] + x * ca - y * sa, about[1] + x * sa + y * ca)
    out = []
    for p in flat(prims):
        q = dict(p)
        v = list(p['p'])
        if p['k'] in ('cap', 'poly'):
            pts = [tp(v[i], v[i + 1]) for i in range(0, len(v), 2)]
            v = [c for pt in pts for c in pt]
        elif p['k'] == 'ramp':
            v = _ramp_numbers(v, [tp(x, y) for x, y in _ramp_points(v)])
        else:
            v[0], v[1] = tp(v[0], v[1])
            if p['k'] == 'arc':
                v[3] += deg
                v[4] += deg
        q['p'] = v
        out.append(q)
    return out


def mirrored(prims, axis=12):
    """Mirrored left to right across x = axis."""
    out = []
    for p in flat(prims):
        q = dict(p)
        v = list(p['p'])
        if p['k'] in ('cap', 'poly'):
            v = [2 * axis - x if i % 2 == 0 else x for i, x in enumerate(v)]
            if p['k'] == 'poly':
                pts = [(v[i], v[i + 1]) for i in range(0, len(v), 2)][::-1]
                v = [c for pt in pts for c in pt]
        elif p['k'] == 'ramp':
            pts = [(2 * axis - x, y) for x, y in _ramp_points(v)]
            v = _ramp_numbers(v, pts[:2] + pts[2:][::-1])
        else:
            v[0] = 2 * axis - v[0]
            if p['k'] == 'arc':
                v[3], v[4] = 180 - v[4], 180 - v[3]
        q['p'] = v
        out.append(q)
    return out


def scaled(prims, s, about=(12, 12)):
    out = []
    for p in flat(prims):
        q = dict(p)
        v = list(p['p'])
        if p['k'] in ('cap', 'poly'):
            v = [about[i % 2] + (x - about[i % 2]) * s for i, x in enumerate(v)]
        elif p['k'] == 'ramp':
            v = _ramp_numbers(v, [(about[0] + (x - about[0]) * s, about[1] + (y - about[1]) * s) for x, y in _ramp_points(v)])
        else:
            v[0] = about[0] + (v[0] - about[0]) * s
            v[1] = about[1] + (v[1] - about[1]) * s
            if p['k'] in ('ring', 'arc'):
                v[2] *= s
        q['p'] = v
        q['r'] = p['r'] * s
        out.append(q)
    return out


def stretched(prims, sx, sy, about=(12, 12)):
    """Lines and polygons scaled by sx across and sy down round `about`; an arc becomes the
    lines along it (a stretched circle is no longer one)."""
    out = []
    for p in flat(prims):
        if p['k'] == 'arc':
            c, rr, a0, a1 = (p['p'][0], p['p'][1]), p['p'][2], p['p'][3], p['p'][4]
            out += stretched(line(arc_pts(c, rr, a0, a1, max(2, int(abs(a1 - a0) / 10))), p['r']), sx, sy, about)
            continue
        if p['k'] not in ('cap', 'poly'):
            raise ValueError(f"can't stretch a {p['k']}")
        out.append(dict(p, p=[about[i % 2] + (x - about[i % 2]) * (sx, sy)[i % 2] for i, x in enumerate(p['p'])]))
    return out


def along(prims, tip=(4.5, 19.5)):
    """A drawing made along +x (its working end at the origin) laid on the diagonal from lower
    left to upper right, its working end at `tip`."""
    return moved(turned(prims, -45, (0, 0)), tip[0], tip[1])


def arrowhead(tip, direction, size=3.2, spread=0.75):
    """A filled triangle pointing along direction to tip, size long, spread * size wide each side."""
    dx, dy = direction
    n = math.hypot(dx, dy) or 1.0
    dx, dy = dx / n, dy / n
    bx, by = tip[0] - dx * size, tip[1] - dy * size
    w = size * spread
    return poly([tip, (bx - dy * w, by + dx * w), (bx + dy * w, by - dx * w)], 0.3)


def arc_arrow(c, r, a0, a1, w=W, head=3.0):
    """An arc from a0 to a1 with an arrowhead at a1 pointing along it."""
    a = math.radians(a1)
    tip_angle = a1 + (8 if a1 > a0 else -8)
    t = math.radians(tip_angle)
    tip = (c[0] + r * math.cos(t), c[1] + r * math.sin(t))
    sgn = 1 if a1 > a0 else -1
    direction = (-math.sin(a) * sgn, math.cos(a) * sgn)
    return [arc(c, r, a0, a1, w), arrowhead(tip, direction, head)]


# ---- icons from openly licensed sets (assets/icons/third_party/<set>/, ATTRIBUTION.md) ----
#
# Such an icon's SVG is read and redrawn in this file's shapes: its strokes as lines of our own
# weight with round ends (the family's), circles and round arcs as rings and arcs, curves as short
# lines along them, its fills as polygons (a hole cut out of what it is in).

def _floats(text):
    return [float(v) for v in re.findall(r'[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?', text or '')]


def _path_segments(d):
    """An SVG path's subpaths: each a list of segments ('L', a, b), ('C', a, c1, c2, b),
    ('A', a, rx, ry, phi, large, sweep, b), and whether it was closed."""
    tokens = re.findall(r'[MmLlHhVvCcSsQqTtAaZz]|[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?', d)
    subs, segs = [], []
    cur = start = (0.0, 0.0)
    last_c = last_q = None
    cmd = None
    i = 0

    def num():
        nonlocal i
        v = float(tokens[i])
        i += 1
        return v

    def flag():
        # arc flags may be packed together ("011"): take one digit
        nonlocal i
        t = tokens[i]
        if len(t) > 1 and t[0] in '01' and t.lstrip('+-').replace('.', '', 1).isdigit():
            tokens[i] = t[1:]
            return float(t[0])
        i += 1
        return float(t)

    while i < len(tokens):
        t = tokens[i]
        if re.match(r'[A-Za-z]', t):
            cmd = t
            i += 1
            if cmd in 'Zz':
                if segs or cur != start:
                    if cur != start:
                        segs.append(('L', cur, start))
                    subs.append((segs, True))
                segs = []
                cur = start
                last_c = last_q = None
                continue
        rel = cmd.islower()
        o = cur if rel else (0.0, 0.0)
        c = cmd.upper()
        if c == 'M':
            if segs:
                subs.append((segs, False))
                segs = []
            cur = start = (o[0] + num(), o[1] + num())
            cmd = 'l' if rel else 'L'
            last_c = last_q = None
            continue
        if c == 'L':
            b = (o[0] + num(), o[1] + num())
            segs.append(('L', cur, b))
            cur, last_c, last_q = b, None, None
        elif c == 'H':
            b = ((cur[0] if rel else 0.0) + num(), cur[1])
            segs.append(('L', cur, b))
            cur, last_c, last_q = b, None, None
        elif c == 'V':
            b = (cur[0], (cur[1] if rel else 0.0) + num())
            segs.append(('L', cur, b))
            cur, last_c, last_q = b, None, None
        elif c in 'CS':
            if c == 'C':
                c1 = (o[0] + num(), o[1] + num())
            else:
                c1 = (2 * cur[0] - last_c[0], 2 * cur[1] - last_c[1]) if last_c else cur
            c2 = (o[0] + num(), o[1] + num())
            b = (o[0] + num(), o[1] + num())
            segs.append(('C', cur, c1, c2, b))
            cur, last_c, last_q = b, c2, None
        elif c in 'QT':
            if c == 'Q':
                q = (o[0] + num(), o[1] + num())
            else:
                q = (2 * cur[0] - last_q[0], 2 * cur[1] - last_q[1]) if last_q else cur
            b = (o[0] + num(), o[1] + num())
            c1 = (cur[0] + 2 / 3 * (q[0] - cur[0]), cur[1] + 2 / 3 * (q[1] - cur[1]))
            c2 = (b[0] + 2 / 3 * (q[0] - b[0]), b[1] + 2 / 3 * (q[1] - b[1]))
            segs.append(('C', cur, c1, c2, b))
            cur, last_c, last_q = b, None, q
        elif c == 'A':
            rx, ry, phi = num(), num(), num()
            large, sweep = flag(), flag()
            b = (o[0] + num(), o[1] + num())
            segs.append(('A', cur, abs(rx), abs(ry), phi, large, sweep, b))
            cur, last_c, last_q = b, None, None
        else:
            i += 1
    if segs:
        subs.append((segs, False))
    return subs


def _arc_centre(a, rx, ry, phi, large, sweep, b):
    """An SVG arc's centre and its start and end angles (degrees, as the screen turns), its radii
    as scaled up when too small; None for a flat one."""
    if rx == 0 or ry == 0 or a == b:
        return None
    t = math.radians(phi)
    ct, st = math.cos(t), math.sin(t)
    dx, dy = (a[0] - b[0]) / 2, (a[1] - b[1]) / 2
    x1, y1 = ct * dx + st * dy, -st * dx + ct * dy
    lam = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry)
    if lam > 1:
        rx, ry = rx * math.sqrt(lam), ry * math.sqrt(lam)
    num_ = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1
    den = rx * rx * y1 * y1 + ry * ry * x1 * x1
    k = math.sqrt(max(0.0, num_ / den)) if den else 0.0
    if large == sweep:
        k = -k
    cx1, cy1 = k * rx * y1 / ry, -k * ry * x1 / rx
    cx = ct * cx1 - st * cy1 + (a[0] + b[0]) / 2
    cy = st * cx1 + ct * cy1 + (a[1] + b[1]) / 2
    a0 = math.degrees(math.atan2((y1 - cy1) / ry, (x1 - cx1) / rx))
    a1 = math.degrees(math.atan2((-y1 - cy1) / ry, (-x1 - cx1) / rx))
    sweep_deg = (a1 - a0) % 360
    if not sweep:
        sweep_deg -= 360
    if sweep_deg == 0:
        sweep_deg = 360 if sweep else -360
    return (cx, cy), rx, ry, phi, a0, a0 + sweep_deg


def _seg_points(seg, step=0.6):
    """Points along a segment, about `step` units apart (its own units)."""
    kind = seg[0]
    if kind == 'L':
        return [seg[1], seg[2]]
    if kind == 'C':
        a, c1, c2, b = seg[1:]
        rough = math.dist(a, c1) + math.dist(c1, c2) + math.dist(c2, b)
        n = max(2, int(math.ceil(rough / step)))
        out = []
        for k in range(n + 1):
            u = k / n
            v = 1 - u
            out.append((v ** 3 * a[0] + 3 * v * v * u * c1[0] + 3 * v * u * u * c2[0] + u ** 3 * b[0],
                        v ** 3 * a[1] + 3 * v * v * u * c1[1] + 3 * v * u * u * c2[1] + u ** 3 * b[1]))
        return out
    a, rx, ry, phi, large, sweep, b = seg[1:]
    got = _arc_centre(a, rx, ry, phi, large, sweep, b)
    if got is None:
        return [a, b]
    c, rx, ry, phi, a0, a1 = got
    n = max(2, int(math.ceil(abs(math.radians(a1 - a0)) * max(rx, ry) / step)))
    t = math.radians(phi)
    out = []
    for k in range(n + 1):
        e = math.radians(a0 + (a1 - a0) * k / n)
        x, y = rx * math.cos(e), ry * math.sin(e)
        out.append((c[0] + x * math.cos(t) - y * math.sin(t), c[1] + x * math.sin(t) + y * math.cos(t)))
    return out


def _inside(pt, pts):
    inside = False
    n = len(pts)
    for i in range(n):
        (xi, yi), (xj, yj) = pts[i], pts[i - 1]
        if (yi > pt[1]) != (yj > pt[1]) and pt[0] < (xj - xi) * (pt[1] - yi) / (yj - yi) + xi:
            inside = not inside
    return inside


def _style(el, inherited):
    got = dict(inherited)
    for key in ('fill', 'stroke', 'stroke-width'):
        if el.get(key) is not None:
            got[key] = el.get(key)
    for part in (el.get('style') or '').split(';'):
        if ':' in part:
            k, v = (x.strip() for x in part.split(':', 1))
            if k in ('fill', 'stroke', 'stroke-width'):
                got[k] = v
    return got


def ink_bounds(prims):
    """How far shapes' ink reaches (left, top, right, bottom), cuts left out."""
    xs, ys = [], []
    for p in flat(prims):
        if p.get('cut'):
            continue
        v, r = p['p'], p['r']
        if p['k'] in ('cap', 'poly'):
            pts = list(zip(v[0::2], v[1::2]))
        elif p['k'] == 'ramp':
            pts = _ramp_points(v)[2:]
        elif p['k'] == 'disc':
            pts = [(v[0], v[1])]
        elif p['k'] == 'ring':
            pts, r = [(v[0], v[1])], r + v[2]
        else:
            n = max(2, int(abs(v[4] - v[3]) / 5))
            pts = [(v[0] + v[2] * math.cos(math.radians(v[3] + (v[4] - v[3]) * i / n)),
                    v[1] + v[2] * math.sin(math.radians(v[3] + (v[4] - v[3]) * i / n))) for i in range(n + 1)]
        xs += [x - r for x, _ in pts] + [x + r for x, _ in pts]
        ys += [y - r for _, y in pts] + [y + r for _, y in pts]
    return min(xs), min(ys), max(xs), max(ys)


def fitted(prims, size, centre=(12, 12)):
    """A drawing scaled so its ink spans `size` units along its longer side, its middle at
    `centre`; its lines, rings and arcs (and gaps cut round them) keep their weight."""
    prims = flat(prims)
    x0, y0, x1, y1 = ink_bounds(prims)
    f = size / max(x1 - x0, y1 - y0)
    c = ((x0 + x1) / 2, (y0 + y1) / 2)
    out = moved(scaled(prims, f, c), centre[0] - c[0], centre[1] - c[1])
    return [dict(q, r=p['r']) if q['k'] in ('cap', 'arc', 'ring') else q for p, q in zip(prims, out)]


def vendored(set_name, name, r=None, fit=None, scale=1.0, about=(12, 12), shift=(0.0, 0.0), skip=()):
    """The icon `name` of the openly licensed set `set_name` (its SVG in
    assets/icons/third_party/<set>/), redrawn in this file's shapes: every stroke a line r each side
    (the family's weight, whatever the set's), fills as solid shapes; its square fitted to our
    24 units, then scaled by `scale` round `about` and moved by `shift`, or with `fit` its ink
    scaled to that many units across its longer side and centred. `skip` leaves out the SVG's
    drawn elements by their place in it (from 0)."""
    r = T if r is None else r
    root = ElementTree.parse(os.path.join(VENDORED, set_name, f'{name}.svg')).getroot()
    vb = _floats(root.get('viewBox')) or [0, 0, 24, 24]
    k0 = 24.0 / max(vb[2], vb[3])

    def to24(pt):
        x, y = (pt[0] - vb[0]) * k0, (pt[1] - vb[1]) * k0
        return (about[0] + (x - about[0]) * scale + shift[0], about[1] + (y - about[1]) * scale + shift[1])

    k = k0 * scale
    out = []
    drawn = [-1]

    def stroke_seg(seg):
        if seg[0] == 'A':
            got = _arc_centre(*seg[1:])
            if got is not None and abs(got[1] - got[2]) < 1e-3 * max(got[1], 1.0):
                c, rr, _, _, a0, a1 = got
                return [arc(to24(c), rr * k, min(a0, a1), max(a0, a1), r)]
        pts = [to24(q) for q in _seg_points(seg)]
        return [cap(a, b, r) for a, b in zip(pts, pts[1:])]

    def fill_polys(polys):
        polys = [ps for ps in polys if len(ps) >= 3]
        depth = [sum(1 for j, other in enumerate(polys) if j != i and _inside(ps[0], other)) for i, ps in enumerate(polys)]
        shapes = []
        for d in sorted(set(depth)):
            for ps, dp in zip(polys, depth):
                if dp == d:
                    shapes.append(dict(poly(ps), cut=True) if d % 2 else poly(ps))
        return shapes

    def walk(el, style):
        tag = el.tag.split('}')[-1]
        st = _style(el, style)
        if tag in ('svg', 'g'):
            for ch in el:
                walk(ch, st)
            return
        if tag not in ('path', 'line', 'polyline', 'polygon', 'circle', 'ellipse', 'rect'):
            return
        drawn[0] += 1
        if drawn[0] in skip:
            return
        stroked = st.get('stroke', 'none') not in ('none', 'transparent')
        filled = st.get('fill', 'black') not in ('none', 'transparent')
        f = lambda key: float(el.get(key) or 0)
        if tag == 'circle' or (tag == 'ellipse' and abs(f('rx') - f('ry')) < 1e-6):
            c, rr = to24((f('cx'), f('cy'))), (f('r') if tag == 'circle' else f('rx')) * k
            if filled:
                out.append(dot(c, rr + (r if stroked else 0.0)))
            elif stroked:
                out.append(ring(c, rr, r))
            return
        if tag == 'rect':
            x, y, w, h = f('x'), f('y'), f('width'), f('height')
            rad = min(f('rx') or f('ry'), w / 2, h / 2)
            (x0, y0), (x1, y1) = to24((x, y)), to24((x + w, y + h))
            if filled:
                out.append(box(x0, y0, x1, y1, rad * k))
            if stroked:
                lines = rounded_frame(x0, y0, x1, y1, rad * k, r) if rad > 0 else frame(x0, y0, x1, y1, r)
                out.extend(lines)
            return
        if tag == 'line':
            subs = [([('L', (f('x1'), f('y1')), (f('x2'), f('y2')))], False)]
        elif tag in ('polyline', 'polygon'):
            v = _floats(el.get('points'))
            pts = list(zip(v[0::2], v[1::2]))
            subs = [([('L', a, b) for a, b in zip(pts, pts[1:])] + ([('L', pts[-1], pts[0])] if tag == 'polygon' else []), tag == 'polygon')]
        elif tag == 'ellipse':
            cx, cy, rx, ry = f('cx'), f('cy'), f('rx'), f('ry')
            a, b = (cx + rx, cy), (cx - rx, cy)
            subs = [([('A', a, rx, ry, 0, 0, 1, b), ('A', b, rx, ry, 0, 0, 1, a)], True)]
        else:
            subs = _path_segments(el.get('d') or '')
        if filled:
            polys = []
            for segs, _ in subs:
                pts = []
                for seg in segs:
                    q = _seg_points(seg)
                    pts.extend(q if not pts else q[1:])
                polys.append([to24(q) for q in pts])
            out.extend(fill_polys(polys))
        if stroked:
            for segs, _ in subs:
                for seg in segs:
                    out.extend(stroke_seg(seg))

    walk(root, {'fill': root.get('fill', 'black'), 'stroke': root.get('stroke', 'none')})
    out = [{k_: v_ for k_, v_ in q.items() if k_ != 'stroke'} for q in out]
    return fitted(out, fit) if fit else out


# ---- the icons (our own ideas: see the style guide's tables) ----

def sheet(x0, y0, x1, y1, fold=3.5):
    """A page's outline with its top right corner folded."""
    return line([(x0, y0), (x1 - fold, y0), (x1, y0 + fold), (x1, y1), (x0, y1)], W, True) + [cap((x1 - fold, y0), (x1 - fold, y0 + fold)), cap((x1 - fold, y0 + fold), (x1, y0 + fold))]


def plus_at(c, s=3.0, r=W):
    return [cap((c[0] - s, c[1]), (c[0] + s, c[1]), r), cap((c[0], c[1] - s), (c[0], c[1] + s), r)]


def plus_badge(c, s=3.2):
    """A plus with a knockout round it, for a corner."""
    return cut(dot(c, s + 1.4)) + plus_at(c, s, W)


def folder(x0=3, y0=6, x1=21, y1=19):
    return line([(x0, y0), (x0 + 6, y0), (x0 + 8, y0 + 2), (x1, y0 + 2), (x1, y1), (x0, y1)], W, True)


def bin_icon():
    # a lid with its handle over a tapering body with three lines down it
    return [cap((5, 6.5), (19, 6.5)), cap((10, 4), (14, 4)), cap((10, 4), (10, 6.5)), cap((14, 4), (14, 6.5))] + \
        line([(6.5, 6.5), (7.5, 20), (16.5, 20), (17.5, 6.5)]) + \
        [cap((9.6, 10), (9.9, 16.5)), cap((12, 10), (12, 16.5)), cap((14.4, 10), (14.1, 16.5))]


def rounded_frame(x0, y0, x1, y1, rad, w=W, gap=None):
    """A rectangle's outline with round corners, its line centred on the bounds; `gap` leaves the top
    edge open between two x's."""
    top = [cap((x0 + rad, y0), (x1 - rad, y0), w)] if gap is None else \
        [cap((x0 + rad, y0), (gap[0], y0), w), cap((gap[1], y0), (x1 - rad, y0), w)]
    return top + [cap((x1, y0 + rad), (x1, y1 - rad), w), cap((x1 - rad, y1), (x0 + rad, y1), w),
                  cap((x0, y1 - rad), (x0, y0 + rad), w),
                  arc((x0 + rad, y0 + rad), rad, 180, 270, w), arc((x1 - rad, y0 + rad), rad, 270, 360, w),
                  arc((x1 - rad, y1 - rad), rad, 0, 90, w), arc((x0 + rad, y1 - rad), rad, 90, 180, w)]


def sparkle(c, r, inner=0.28):
    pts = []
    for k in range(8):
        a = math.pi / 4 * k - math.pi / 2
        rr = r if k % 2 == 0 else r * inner
        pts.append((c[0] + rr * math.cos(a), c[1] + rr * math.sin(a)))
    return poly(pts, 0.2)


def drop(c, r, h):
    """A drop, its point up, its round part of radius r centred at c, h tall above it."""
    pts = [(c[0], c[1] - h)]
    for k in range(0, 13):
        a = math.radians(-30 + 240 * k / 12)
        pts.append((c[0] + r * math.cos(a), c[1] + r * math.sin(a)))
    return pts


def dashed_rect(x0, y0, x1, y1, n=3):
    out = []
    for (ax, ay), (bx, by) in (((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))):
        for k in range(n):
            t0, t1 = (k + 0.15) / n, (k + 0.65) / n
            out.append(cap((ax + (bx - ax) * t0, ay + (by - ay) * t0), (ax + (bx - ax) * t1, ay + (by - ay) * t1)))
    return out


def rounded_pts(x0, y0, x1, y1, rad, n=6):
    """A rectangle's corners rounded by rad, as a polygon's points (clockwise from its top left)."""
    pts = []
    for cx, cy, a0 in ((x0 + rad, y0 + rad, 180), (x1 - rad, y0 + rad, 270), (x1 - rad, y1 - rad, 0), (x0 + rad, y1 - rad, 90)):
        pts += [(cx + rad * math.cos(math.radians(a0 + 90 * i / n)), cy + rad * math.sin(math.radians(a0 + 90 * i / n)))
                for i in range(n + 1)]
    return pts


def dashed_path(pts, dash, gap, r=W):
    """Dashes `dash` long with `gap` between them along a polyline, from its first point."""
    out, on, left = [], True, dash
    for a, b in zip(pts, pts[1:]):
        n = math.hypot(b[0] - a[0], b[1] - a[1])
        t = 0.0
        while n - t > 1e-9:
            step = min(left, n - t)
            if on:
                p0 = (a[0] + (b[0] - a[0]) * t / n, a[1] + (b[1] - a[1]) * t / n)
                p1 = (a[0] + (b[0] - a[0]) * (t + step) / n, a[1] + (b[1] - a[1]) * (t + step) / n)
                if out and out[-1]['p'][2:] == [p0[0], p0[1]]:
                    out[-1] = cap((out[-1]['p'][0], out[-1]['p'][1]), p1, r)
                else:
                    out.append(cap(p0, p1, r))
            t += step
            left -= step
            if left <= 1e-9:
                on = not on
                left = dash if on else gap
    return out


def teardrop(tip, c, rad, n=16):
    """A solid drop's points: a round end of radius rad about c, tapering to a point at tip."""
    d = math.hypot(c[0] - tip[0], c[1] - tip[1])
    back = math.atan2(tip[1] - c[1], tip[0] - c[0])
    half = math.acos(min(1.0, rad / d))
    return [tip] + [(c[0] + rad * math.cos(back + half + (2 * math.pi - 2 * half) * i / n),
                     c[1] + rad * math.sin(back + half + (2 * math.pi - 2 * half) * i / n)) for i in range(n + 1)]


# the tool palette: outlines 1 unit thick (measured: the reference's tool and command bar icons draw
# 1.5 px lines at 150 %, their ink 27 px square), small solid parts where they are the point

T = 0.5  # half a tool icon's line (1 unit: 1.5 px at 150 %, as measured)


def outline(pts, r=T):
    return line(pts, r, True)


def capsule_outline(u0, u1, h, r=T):
    """An outline along +x from u0 to u1, h each side, its far end round."""
    return [cap((u0, -h), (u1, -h), r), cap((u0, h), (u1, h), r), cap((u0, -h), (u0, h), r), arc((u1, 0), h, -90, 90, r)]


def sym(side):
    """A shape along +x, mirrored about it: its upper side's (x, y) points from one end to the other
    (y up from the axis), as a polygon's points."""
    return [(u, -h) for u, h in side] + [(u, h) for u, h in reversed(side)]


def dim(prims_or_pts, share, r=0.0):
    """A polygon's points laid at `share` of the ink (a part shown dimmed)."""
    return shaded(prims_or_pts, alpha=(share, share), r=r)


def dim_line(a, b, share, w=0.5):
    """A straight line w each side laid at `share` of the ink (a hidden edge)."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    n = math.hypot(dx, dy) or 1.0
    nx, ny = -dy / n * w, dx / n * w
    return dim([(a[0] + nx, a[1] + ny), (b[0] + nx, b[1] + ny), (b[0] - nx, b[1] - ny), (a[0] - nx, a[1] - ny)], share)


def tool_pen():
    # a nib on the diagonal, its point at the lower left: two straight sides out from a solid point to
    # its shoulders and in a little to a solid holder wider than it, a slit up its middle ending in a
    # longer breather slot (measured on the tool palette: 28 px of ink)
    nib = outline(sym([(0, 0), (9.95, 4.4), (17.7, 3.65)]))
    point = [poly(sym([(0, 0), (2.8, 1.24)]), 0.0)]
    slit = [cap((2.8, 0), (9.2, 0), T), cap((9.2, 0), (12.1, 0), 0.84)]
    holder = [box(17.2, -4.55, 21.0, 4.55, 0.35)]
    return fitted(along(nib + point + slit + holder, (3.6, 20.4)), 18.4)


def tool_pencil():
    # a pencil sharpened along its whole length on the diagonal, its point at the lower left: two
    # straight sides from the point to a solid end, the lead solid, the end's foot cut in two round
    # lobes either side of a rounded tooth, like a heart's top (measured: 27 px of ink)
    sides = [cap((0, 0), (15.4, -4.55), T), cap((0, 0), (15.4, 4.55), T)]
    lead = [poly(sym([(0, 0), (4.6, 1.36)]), 0.0)]
    end = [box(14.25, -4.7, 21.7, 4.7, 1.25)]
    lobes = cut([dot((14.8, -2.45), 1.15), dot((14.8, 2.4), 1.3)])
    tooth = [dot((15.5, 1.1), 0.8)]
    return fitted(along(end + lobes + tooth + sides + lead, (3.6, 20.4)), 17.8)


def tool_brush():
    # a round brush on the diagonal, its point at the lower left: a solid point of paint, its top edge
    # in two teeth, the bristles' outline an oval leaning a little off the handle's line, and a solid
    # end of the handle (measured: 27 px of ink)
    c, a, b, lean = 11.45, 6.0, 4.0, math.radians(-9.75)

    def at(t):
        x, y = a * math.cos(math.radians(t)), b * math.sin(math.radians(t))
        return (c + x * math.cos(lean) - y * math.sin(lean), x * math.sin(lean) + y * math.cos(lean))
    bulb = line([at(7.5 * i) for i in range(49)], T)
    handle = [box(16.65, -3.1, 21.6, 2.5, 0.5)]
    tip = [poly([(0, 0), (7.7, -3.4), (6.5, 0.45), (8.7, 0.9), (8.1, 2.8), (6.9, 4.5)], 0.15)]
    return fitted(along(bulb + handle + tip, (3.6, 20.4)), 17.7)


def tool_eraser():
    # an eraser block on the slant: its working end at the lower left an outline a little narrower than
    # the solid rest, its lowest corner on the end of a line along the floor (measured: 26 px of ink)
    block = turned(rounded_frame(T, -4.8, 7.0, 4.8, 1.2, T) + [box(6.0, -5.95, 16.4, 5.95, 0.98)], -45, (0, 0))
    _, _, _, low = ink_bounds(block)
    cx, _ = turned([dot((T + 1.2, 3.6), 0.1)], -45, (0, 0))[0]['p']
    floor = [cap((cx, low - 0.44), (cx + 9.85, low - 0.44), T)]
    return fitted(block + floor, 17.4)


def tool_airbrush():
    # a spray bottle: a solid domed top over a body's outline, a solid nozzle on top, and the mist a
    # staggered grid of dots fanning out to its upper left (measured: 27 x 28 px of ink)
    x0, x1, top, waist, foot = 7.85, 20.1, 11.05, 16.3, 20.7
    cx, rx = (x0 + x1) / 2, (x1 - x0) / 2 + T
    dome_y = 15.2
    dome = [poly([(cx + rx * math.cos(math.radians(a)), dome_y + (dome_y - top) * math.sin(math.radians(a)))
                  for a in range(180, 361, 10)] + [(cx + rx, waist), (cx - rx, waist)], 0.0)]
    body = line([(x0, waist - 0.3), (x0, foot), (x1, foot), (x1, waist - 0.3)], T)
    nozzle = [box(13.05, 5.4, 15.9, 10.2, 0.55)]
    mist = []
    for col, (x, rows) in enumerate(((3.8, (3.45, 6.1, 9.05, 12.0)), (6.4, (4.75, 7.4, 10.7)), (9.0, (6.1, 9.05)),
                                     (11.0, (7.65,)))):
        for k, y in enumerate(rows):
            small = col == 0 and k % 2 == 1
            mist.append(dot((x, y), 0.55 if small else 0.82))
    return dome + body + nozzle + mist


def sparkle_pts(c, r, inner=0.28):
    pts = []
    for k in range(8):
        a = math.pi / 4 * k - math.pi / 2
        rr = r if k % 2 == 0 else r * inner
        pts.append((c[0] + rr * math.cos(a), c[1] + rr * math.sin(a)))
    return pts


def tool_decoration():
    # two solid four-point sparkles with long thin points: a big one at the upper left, a small one at
    # the lower right (measured: 26 px of ink)
    return [poly(sparkle_pts((10.1, 9.9), 6.9, 0.2), 0.15), poly(sparkle_pts((16.9, 16.75), 3.4, 0.26), 0.12)]


def outline_outside(pts, others, r=T):
    """A closed polygon's outline, its stretches inside any of `others` left out (the outline of
    shapes laid together)."""
    inside = lambda q: any(_inside(q, o) for o in others)
    out = []
    n = len(pts)
    for i in range(n):
        a, b = pts[i], pts[(i + 1) % n]
        at = lambda t: (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
        ia, ib = inside(a), inside(b)
        if ia and ib:
            continue
        if not ia and not ib:
            out.append(cap(a, b, r))
            continue
        lo, hi = 0.0, 1.0
        for _ in range(30):
            mid = (lo + hi) / 2
            if inside(at(mid)) == ia:
                lo = mid
            else:
                hi = mid
        out.append(cap(at(hi), b, r) if ia else cap(a, at(lo), r))
    return out


def tool_blend():
    # two drops side by side, run together: the outline round both (a notch between their round
    # ends, the dip between their points high), inside them colour fading from the left drop into
    # the right one (measured: 27 x 25 px)
    left = teardrop((7.9, 5.1), (8.1, 15.05), 4.95, 24)
    right = teardrop((16.1, 5.1), (15.9, 15.05), 4.95, 24)
    fade = [shaded(left, (2.9, 12), (20.0, 12), (0.85, 0.0)), shaded(right, (2.9, 12), (20.0, 12), (0.85, 0.0))]
    return fitted(fade + outline_outside(left, [right]) + outline_outside(right, [left]), 18.1)


def tool_liquify():
    # a rounded frame round a grid: a line down its left third and two across, the line down its
    # middle pushed out to the right in a bow (the picture pushed about; measured: 27 px of ink)
    x0, x1, rad = 3.65, 20.4, 2.3
    out = rounded_frame(x0, x0, x1, x1, rad, T)
    out += [cap((8.6, x0), (8.6, x1), T), cap((x0, 8.6), (x1, 8.6), T), cap((x0, 15.6), (x1, 15.6), T)]
    half = [(12.55, 3.65), (13.4, 5.0), (14.5, 6.55), (15.9, 8.0), (16.85, 9.4), (17.35, 10.6), (17.55, 12.02)]
    bow = half + [(x, 24.04 - y) for x, y in reversed(half[:-1])]
    return out + line(bow, T)


def tool_selection():
    # a lasso: a loop leaning back, its lower right a run of three short dashes, a small loop of the
    # rope at its lower left and the rope's end running off along the bottom (measured: 27 px of ink)
    c, rx, ry, lean = (12.57, 10.63), 8.35, 6.8, math.radians(-26.5)

    def at(t):
        x, y = rx * math.cos(math.radians(t)), ry * math.sin(math.radians(t))
        return (c[0] + x * math.cos(lean) - y * math.sin(lean), c[1] + x * math.sin(lean) + y * math.cos(lean))
    loop = line([at(102 + 279.5 * k / 48) for k in range(49)], T)
    dashes = []
    for t0 in (397.9, 419.25, 440.6):
        dashes += line([at(t0 + 5.0 * k / 4) for k in range(5)], T)
    knot = [ring((9.45, 15.8), 2.05, T)]
    rope = line([(12.1, 17.1), (10.7, 19.1), (7.9, 20.2), (3.7, 20.3)], 0.53)
    return loop + dashes + knot + rope


def select_rectangle():
    # the rectangle selection: a dashed rectangle
    out = []
    x0, y0, x1, y1, n = 3.6, 4.4, 20.4, 19.6, 4
    for (ax, ay), (bx, by) in (((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))):
        for k in range(n):
            t0, t1 = (k + 0.12) / n, (k + 0.62) / n
            out.append(cap((ax + (bx - ax) * t0, ay + (by - ay) * t0), (ax + (bx - ax) * t1, ay + (by - ay) * t1), T))
    return out


def tool_auto_select():
    # a magic wand: a solid star of eight thin rays about as long as one another, the wand running from
    # its middle to the lower left in place of its eighth ray (measured: 27 px of ink)
    c, inner = (14.4, 9.2), 2.55
    pts = []
    for a in range(-90, 270, 45):
        rr = inner if a == 135 else 7.5
        pts.append((c[0] + rr * math.cos(math.radians(a)), c[1] + rr * math.sin(math.radians(a))))
        pts.append((c[0] + inner * math.cos(math.radians(a + 22.5)), c[1] + inner * math.sin(math.radians(a + 22.5))))
    return fitted([poly(pts, 0.15), cap(c, (3.4, 20.0), T)], 17.8)


def tool_fill():
    # a bucket tipped over, a box a little longer than wide stood on its corner: its upper half an
    # outline, its top corner round, solid paint lying level across its lower half and running out over
    # its left corner and down (measured: 27 px of ink)
    c, a, b, k = (13.15, 12.5), 6.85, 5.45, math.sqrt(0.5)
    top, right = (c[0] - k * (a - b), c[1] - k * (a + b)), (c[0] + k * (a + b), c[1] + k * (a - b))
    bottom, left = (c[0] + k * (a - b), c[1] + k * (a + b)), (c[0] - k * (a + b), c[1] - k * (a - b))
    apex, round_ = (top[0], top[1] + 1.4 * math.sqrt(2)), 1.4
    rim = [cap(left, (apex[0] - k * round_, apex[1] - k * round_), T), arc(apex, round_, 225, 315, T),
           cap((apex[0] + k * round_, apex[1] - k * round_), right, T)]
    level = c[1] - 1.95

    def on(p, q):
        t = (level - p[1]) / (q[1] - p[1])
        return (p[0] + (q[0] - p[0]) * t, level)
    paint = poly([on(left, top), on(top, right), right, bottom, left], T)
    pour = cap((4.9, 13.05), (4.7, 16.3), 1.5)
    return rim + [paint, pour]


RAMP_SOLID = 0.28  # how much of a ramp's strip is solid, from its left


def ramp(x0, y0, x1, y1):
    """A strip filled solid at its left, thinning to empty in bars toward its right."""
    w = x1 - x0
    out = [box(x0, y0, x0 + RAMP_SOLID * w, y1)]
    for a, b in ((0.37, 0.47), (0.57, 0.635), (0.735, 0.775)):
        out.append(box(x0 + a * w, y0, x0 + b * w, y1))
    return out


GRADIENT_FADE = (0.95, 0.0)  # the gradient tool's fade: how much ink at its lower left and its upper right


def tool_gradient():
    # a rounded square, its inside a smooth fade from nearly solid at its lower left to clear past its
    # middle toward its upper right (measured: 24 px of ink)
    x0, y0, x1, y1, rad = 4.5, 4.8, 19.3, 19.6, 1.4
    inside = shaded(rounded_pts(x0, y0, x1, y1, rad), (7.75, 16.25), (16.4, 7.6), GRADIENT_FADE)
    return rounded_frame(x0, y0, x1, y1, rad, T) + [inside]


def tool_operation():
    # an object and a pointer: a box seen from above one corner, its near edges solid and its hidden
    # ones dimmed, a solid pointer over its lower right with a gap round it (measured: 25 x 27 px)
    top, ul, ur, near = (10.8, 3.8), (4.9, 6.9), (16.7, 6.9), (10.8, 10.0)
    ll, lr, bottom, back = (4.9, 14.2), (16.7, 14.2), (10.8, 17.3), (10.8, 11.1)
    hidden = [dim_line(top, near, 0.49, T), dim_line(back, ll, 0.49, T), dim_line(back, lr, 0.49, T)]
    edges = line([top, ur, lr, bottom, ll, ul], T, True) + [cap(ul, near, T), cap(ur, near, T), cap(near, bottom, T)]
    pointer = [(14.45, 11.75), (14.45, 19.55), (16.0, 18.15), (17.5, 20.95), (19.3, 20.15), (17.9, 17.4), (20.85, 16.85)]
    return hidden + edges + cut(poly(pointer, 0.25 + 1.1)) + [poly(pointer, 0.25)]

def tool_figure():
    # a straight line
    return [cap((3.6, 20.4), (20.4, 3.6), T)]


def tool_text():
    # a capital A in a heavy line: two legs meeting in a flat top, a bar across (measured: 23 x 27 px,
    # the legs 4 px across)
    c, y0, y1, top, foot, leg, r = 12.0, 3.3, 20.75, 1.15, 7.4, 2.35, 0.15
    k = (foot - top) / (y1 - y0)
    left = [(c - top, y0), (c + top, y0), (c - foot + leg, y1), (c - foot, y1)]
    bar = [(c - top - k * (14.6 - y0), 14.6), (c + top + k * (14.6 - y0), 14.6), (c + top + k * (17.1 - y0), 17.1),
           (c - top - k * (17.1 - y0), 17.1)]
    return [poly(left, r), poly([(2 * c - x, y) for x, y in reversed(left)], r), poly(bar, r)]

def bend(a, c, b, n=8):
    """Points along a quadratic curve from a to b drawn toward c."""
    return [((1 - t) ** 2 * a[0] + 2 * (1 - t) * t * c[0] + t * t * b[0], (1 - t) ** 2 * a[1] + 2 * (1 - t) * t * c[1] + t * t * b[1])
            for t in (i / n for i in range(n + 1))]


def tool_balloon():
    # an oval speech balloon, its tail an outline at its lower left: from the rim out to a point and
    # back in along a curve (measured: 27 x 23 px)
    c, rx, ry = (12.5, 10.5), 8.4, 6.4
    at = lambda a: (c[0] + rx * math.cos(math.radians(a)), c[1] + ry * math.sin(math.radians(a)))
    rim = line([at(120 + 335 * i / 56) for i in range(57)], T)
    point = (5.6, 18.9)
    tail = line(bend(at(95), (9.0, 18.9), point) + bend(point, (7.3, 18.2), at(120))[1:], T)
    return rim + tail

def tool_ruler():
    # a set square: a solid right-angled triangle, its right angle at the upper left, a triangle cut out
    # of its middle (measured: 26 px of ink, the band round the hole 3.3 px wide)
    r = 0.35
    outer = [(3.45 + r, 3.45 + r), (20.6 - r * 2.414, 3.45 + r), (3.45 + r, 20.6 - r * 2.414)]
    hole = [(6.75, 6.75), (13.65, 6.75), (6.75, 13.65)]
    return [poly(outer, r)] + cut(poly(hole, 0.0))

def tool_correct_line():
    # a line's control point: a solid square, its two lines running off along the top and down the
    # left, a pointer's solid head at its lower right aimed at it, its two back points drawn out long
    # (measured: 27 px of ink)
    point = [box(3.5, 3.5, 8.7, 8.7, 1.15)]
    lines = [cap((6.1, 6.1), (20.4, 6.1), T), cap((6.1, 6.1), (6.1, 19.9), T)]
    pointer = [poly([(9.9, 9.9), (20.0, 13.9), (15.0, 15.1), (13.9, 20.2)], 0.45)]
    return lines + point + pointer


def tool_move():
    # a solid open hand, its four fingers spread a little with gaps between them and its thumb out to
    # the upper left (measured: 24 x 25 px)
    fingers = [cap((9.45, 11.4), (8.75, 6.1), 1.0), cap((12.3, 11.4), (12.3, 5.15), 1.0), cap((15.1, 11.4), (15.3, 6.1), 1.0),
               cap((17.1, 12.4), (18.7, 8.75), 0.95)]
    palm = [(8.3, 11.2), (18.1, 11.6), (18.0, 13.6), (17.0, 15.6), (16.3, 17.6), (15.0, 19.6), (13.9, 20.25), (10.9, 20.25),
            (9.4, 19.6), (8.3, 17.6), (7.4, 15.6), (6.0, 14.2)]
    thumb = [cap((7.9, 14.4), (5.0, 11.6), 1.15)]
    return [poly(palm, 0.3)] + fingers + thumb

def tool_eyedropper():
    # a dropper on the diagonal, its tip at the lower left: a glass tube's outline tapering to a fine
    # tip, a little colour dimmed in it at the tip lying level, a solid collar wider than the tube and
    # a solid rubber bulb with a round end (measured on the tool palette: the bulb 6 px across, the
    # collar 11, the tube 9, the whole 27 px of ink)
    tube = outline(sym([(0, 0), (5.5, 2.1), (15.0, 2.1)]))
    # the colour's top a level line once the dropper lies on the diagonal (u - v constant)
    colour = [dim([(0, 0), (4.34, -1.66), (8.1, 2.1), (5.5, 2.1)], 0.51)]
    collar = [box(14.4, -3.5, 16.6, 3.5, 0.35)]
    bulb = [cap((17.95, 0), (21.9, 0), 1.8)]
    return fitted(along(colour + tube + collar + bulb, (3.6, 20.4)), 17.7)


def tool_downloads():
    # the tool palette's first slot: a ring round a solid arrow pointing down (measured: the ring
    # 27 px across in a 1.5 px line, the arrow's shaft 3 px wide, its head 12 px wide)
    return [ring((12, 12), 8.4, T), box(11.0, 7.6, 13.0, 12.9, 0.0), poly([(8.6, 12.6), (15.4, 12.6), (12.0, 16.9)], 0.15)]


def pencil_solid():
    """The pencil drawn solid (the layer row's editing mark)."""
    body = line([(5.5, -2.6), (17.5, -2.6), (17.5, 2.6), (5.5, 2.6)], W)
    tip = [poly([(0, 0), (5.5, -2.6), (5.5, 2.6)], 0.25)]
    lead = cut(poly([(0.6, 0), (2.4, -0.85), (2.4, 0.85)], 0.1))
    band = [cap((15, -2.6), (15, 2.6))]
    return along(body + tip + lead + band, (4.0, 20.0))

def letter_t():
    """A capital T with small serifs (the text direction marks)."""
    return [cap((5, 5), (19, 5), 1.1), cap((12, 5), (12, 20), 1.2), cap((9, 20), (15, 20), 0.9), cap((5, 5), (5, 7.5), 0.9), cap((19, 5), (19, 7.5), 0.9)]


def thin(fn):
    """A drawing with its standard lines thinned to the tool icons' weight (the command bar)."""
    def drawn():
        return [dict(p, r=T) if p['k'] in ('cap', 'ring', 'arc') and abs(p['r'] - W) < 1e-6 else p for p in flat(fn())]
    return drawn


def menu():
    return [cap((5, 6.5), (19, 6.5), 1.0), cap((5, 12), (19, 12), 1.0), cap((5, 17.5), (19, 17.5), 1.0)]


def touch():
    # a finger drawing on a screen: a rounded screen's outline at the lower left, a solid hand come in
    # from the upper right over its corner, its finger pointing down to the screen's middle and the
    # knuckle of the next beside it, a curl drawn from the fingertip round to the left and up
    # (measured on the command bar: 27 x 26 px of ink)
    screen = rounded_frame(3.1, 7.7, 17.0, 19.6, 1.7, T)
    knuckle = (17.15, 9.7)
    finger = [(11.9, 6.0), (16.5, 7.8), (10.3, 15.0), (9.9, 15.0)]
    hand = [box(12.5, 3.3, 20.4, 9.6, 2.1), poly(finger, 0.3)]
    curl = [cap((10.1, 15.0), (7.47 + 2.4 * math.cos(math.radians(25)), 15.1 + 2.4 * math.sin(math.radians(25))), T),
            arc((7.47, 15.1), 2.4, 25, 256, T)]
    return screen + cut(dot(knuckle, 2.95)) + [dot(knuckle, 1.95)] + cut(poly(finger, 0.3)) + hand + curl


def new_doc():
    return sheet(5, 3, 17, 21) + plus_badge((17.5, 17.5))


def open_folder():
    back = line([(3, 19), (3, 5), (9, 5), (11, 7), (18, 7), (18, 10)])
    front = line([(3, 19), (6.5, 10), (21.5, 10), (18, 19)], W, True)
    return back + front


def save():
    tray = line([(4, 13), (4, 20), (20, 20), (20, 13)])
    return tray + [cap((12, 3), (12, 13.5))] + [arrowhead((12, 16.5), (0, 1), 4.0)]


def chevron(direction, size=4.0, c=(12, 12), r=W):
    dx, dy = direction
    tip = (c[0] + dx * size / 2, c[1] + dy * size / 2)
    a = (c[0] - dx * size / 2 - dy * size, c[1] - dy * size / 2 + dx * size)
    b = (c[0] - dx * size / 2 + dy * size, c[1] - dy * size / 2 - dx * size)
    return [cap(a, tip, r), cap(tip, b, r)]


def user_arrow():
    """The user's own arrow (an Android vector drawable on a 216-unit grid): a line back, a half
    circle up, a line on to an arrowhead pointing left; drawn in the command bar's lighter line
    (1.1 units, the drawable's are 2.2), its head the same size, its corners sharper."""
    s = 24 / 216
    r = 0.55
    p = lambda x, y: (x * s, y * s)
    out = [cap(p(42, 175), p(139, 175), r), arc(p(139, 124.5), 50.5 * s, -90, 90, r), cap(p(139, 74), p(82, 74), r)]
    out.append(poly([p(28 + 4, 74), p(82, 74 - 34), p(82, 74 + 34)], 0.3))
    return out


def undo():
    return user_arrow()


def redo():
    return mirrored(user_arrow())


def clear():
    # a burst of dashes flying out from the middle (the layer's drawing cleared away)
    out = []
    for k in range(8):
        a = math.radians(22.5 + 45 * k)
        r0 = 3.6 if k % 2 == 0 else 5.4
        out.append(cap((12 + r0 * math.cos(a), 12 + r0 * math.sin(a)), (12 + 8.6 * math.cos(a), 12 + 8.6 * math.sin(a))))
    return out


def flip_h():
    # a triangle's outline and the same solid, their points at a thin solid line between them, which
    # stands well past both (measured on the command bar: 29 x 26 px)
    left = line([(3.05, 7.0), (9.8, 12), (3.05, 17.0)], T, True)
    right = [poly([(21.2, 6.6), (13.75, 12), (21.2, 17.4)], 0.15)]
    return left + right + [cap((12, 4.3), (12, 19.7), 0.58)]


def flip_v():
    # the solid triangle over the line, its outline under it, the line not far past them (measured on
    # the navigator: 19 x 23 px)
    top = [poly([(6.05, 2.4), (12, 10.15), (17.95, 2.4)], 0.15)]
    foot = line([(7.0, 20.65), (12, 14.4), (17.0, 20.65)], T, True)
    return top + foot + [cap((4.7, 12), (19.3, 12), 0.7)]


def chevrons(direction):
    dx, _ = direction
    return chevron(direction, 3.6, (12 - dx * 2.6, 12)) + chevron(direction, 3.6, (12 + dx * 2.6, 12))


def chevrons_v(dy):
    """Two chevrons one over the other, pointing up (dy -1) or down (1)."""
    return chevron((0, dy), 3.6, (12, 12 - dy * 2.6)) + chevron((0, dy), 3.6, (12, 12 + dy * 2.6))


def dock_chevron(direction):
    """The dock header's chevron: thin, 7.9 units tall, half as wide (measured: the right strip's
    single chevron 7 x 12 px of ink at 150 % in a 1.3 px line)."""
    return chevron(direction, 3.95, (12, 12), T)


def field_chevron_down():
    """The tablet's fields' down arrow: a thin V, its arms at 45 degrees with round ends meeting in a
    sharp point (the measured arrow's ink 25.9 x 15 px in a 2.9 px line); on the grid 20 units
    across between the ends' outer edges, its line 2.22 units wide, its ink's middle the grid's."""
    h = 1.112  # half the line
    d = 10.0 - h  # each arm's run across, from its end's middle to the point's
    q = h * math.sqrt(2)  # how far the point's edges stand from its middle line, up and down
    cy = 12 - (h + d + q) / 2 + h  # the ends' middles
    py = cy + d  # the point's middle line
    s = h / math.sqrt(2)
    l, r = (12 - d, cy), (12 + d, cy)
    pts = [(l[0] - s, l[1] + s), (12, py + q), (r[0] + s, r[1] + s), (r[0] - s, r[1] - s), (12, py - q),
           (l[0] + s, l[1] - s)]
    return [poly(pts), dot(l, h), dot(r, h)]


def dock_chevrons(direction):
    """Two dock chevrons side by side, 5.01 units apart (measured: their points 6.8 px apart at 150 %,
    the one in front where it was)."""
    dx, _ = direction
    return chevron(direction, 3.95, (12 - dx * 2.22, 12), T) + chevron(direction, 3.95, (12 + dx * 2.79, 12), T)


def grip():
    """A dock header's grip: three fine lines (measured: 1 px lines 3 px apart, 18 px tall at 150 %)."""
    # (drawn 12 units square: 2.963 grid units apart are 3 px at 150 %)
    return [cap((12 - 2.963, 3.6), (12 - 2.963, 20.4), 0.55), cap((12, 3.6), (12, 20.4), 0.55),
            cap((12 + 2.963, 3.6), (12 + 2.963, 20.4), 0.55)]


def tab_tool_group():
    rows = []
    for y in (6, 12, 18):
        rows += [dot((5.5, y), 1.5), cap((9.5, y), (19.5, y))]
    return rows


def tab_tool_settings():
    return [cap((4, 8), (20, 8)), cap((4, 16), (20, 16)), dot((9, 8), 2.6), dot((15, 16), 2.6)] + cut([dot((9, 8), 1.2), dot((15, 16), 1.2)])


def tab_brush_size():
    return [dot((5, 12), 1.4), dot((10.5, 12), 2.4), dot((17.5, 12), 3.8)]


def tab_colour_wheel():
    # the wheel itself: a ring round a solid square
    return [ring((12, 12), 8.0, W), box(8.5, 8.5, 15.5, 15.5, 0.6)]


def tab_colour_slider():
    # three colour bars stacked, each a top line and a left edge over a colour fading in to the right,
    # a small solid mark pointing up at its left; the third's top only, the rest under a back tab's
    # foot (measured: 21 px wide, 7.5 px apart)
    out = []
    for k, top in enumerate((5.65, 12.0, 18.35)):
        out.append(cap((4.5, top), (20.4, top), 0.55))
        if k == 2:
            continue
        out += [cap((3.96, top + 0.5), (3.96, top + 3.2), 0.55),
                shaded([(6.0, top + 0.5), (20.95, top + 0.5), (20.95, top + 3.5), (6.0, top + 3.5)], (10.5, 0), (20.95, 0), (0.0, 0.95)),
                poly([(7.75, top + 1.75), (9.7, top + 4.05), (5.8, top + 4.05)], 0.15)]
    return out


def tab_colour_set():
    out = []
    for i in range(3):
        for j in range(3):
            x, y = 4.5 + i * 5.5, 4.5 + j * 5.5
            out.append(box(x, y, x + 4, y + 4, 0.5))
    return out


def tab_intermediate():
    # four corner colours and the mixes between them: a square at each corner joined to the next along
    # the sides, the last one filled
    out = []
    for x, y in ((3.5, 3.5), (15.5, 3.5), (3.5, 15.5)):
        out += frame(x, y, x + 5, y + 5, 0.7)
    out.append(box(14.8, 14.8, 21.2, 21.2, 0.6))
    out += [cap((9.2, 6), (14.8, 6), 0.7), cap((6, 9.2), (6, 14.8), 0.7), cap((18, 9.2), (18, 14.8), 0.7),
            cap((9.2, 18), (14.8, 18), 0.7)]
    return out


def tab_approximate():
    # a colour among its neighbours: a three-by-three grid of small squares, the middle one filled
    out = []
    for y in (3.5, 9.8, 16.1):
        for x in (3.5, 9.8, 16.1):
            if (x, y) == (9.8, 9.8):
                out.append(box(x - 0.3, y - 0.3, x + 4.7, y + 4.7, 0.5))
            else:
                out += frame(x, y, x + 4.4, y + 4.4, 0.6)
    return out


def tab_information():
    # a letter i in a ring: facts about the canvas
    return [ring((12, 12), 8.5), dot((12, 7.7), 1.3), cap((12, 10.9), (12, 16.7), 1.0)]


INFO_BOX = (4.5, 4.5, 19.5, 19.5)
# the readouts' arrows: a line along a side a pixel inside the square, small heads (2.9 long, 7 px
# across at 150 %) whose tips stand a pixel past the square's rim
INFO_ARROW = 5.5
INFO_HEAD = (2.9, 0.95)
INFO_TIP = 21.0
INFO_DASH = 1.17


def info_box(skip=(), top=INFO_BOX[1], left=INFO_BOX[0]):
    # the Information palette's readouts: a square of short dashes (what is measured), a dash at each
    # corner and two more along each side, as long as the gaps between them; the sides named in
    # `skip` left for an arrow, which moves that side to `top` or `left`
    x0, y0, x1, y1 = left, top, INFO_BOX[2], INFO_BOX[3]
    sides = (('top', (x0, y0), (x1, y0)), ('right', (x1, y0), (x1, y1)), ('bottom', (x1, y1), (x0, y1)),
             ('left', (x0, y1), (x0, y0)))
    out = []
    for k, (name, (ax, ay), (bx, by)) in enumerate(sides):
        if name in skip:
            continue
        n = math.hypot(bx - ax, by - ay)
        ux, uy = (bx - ax) / n, (by - ay) / n
        h = INFO_DASH / 2
        for t in (1 / 3, 2 / 3):
            cx, cy = ax + (bx - ax) * t, ay + (by - ay) * t
            out.append(cap((cx - ux * h, cy - uy * h), (cx + ux * h, cy + uy * h), 0.6))
        # the side's parts of the corners at its two ends (none where the side next to it is an arrow's)
        if sides[k - 1][0] not in skip:
            out.append(cap((ax, ay), (ax + ux * INFO_DASH, ay + uy * INFO_DASH), 0.6))
        if sides[(k + 1) % 4][0] not in skip:
            out.append(cap((bx, by), (bx - ux * INFO_DASH, by - uy * INFO_DASH), 0.6))
    return out


def info_x():
    # across: an arrow along the square's top from its left, to the right
    y = INFO_ARROW
    return info_box(('top',), top=y) + [cap((INFO_BOX[0], y), (INFO_TIP - INFO_HEAD[0], y), 0.6),
                                        arrowhead((INFO_TIP, y), (1, 0), *INFO_HEAD)]


def info_y():
    # down: an arrow down the square's left from its top
    x = INFO_ARROW
    return info_box(('left',), left=x) + [cap((x, INFO_BOX[1]), (x, INFO_TIP - INFO_HEAD[0]), 0.6),
                                          arrowhead((x, INFO_TIP), (0, 1), *INFO_HEAD)]


def info_h():
    # a width: a double arrow along the square's top
    y, back = INFO_ARROW, 24 - INFO_TIP
    return info_box(('top',), top=y) + [cap((back + INFO_HEAD[0], y), (INFO_TIP - INFO_HEAD[0], y), 0.6),
                                        arrowhead((back, y), (-1, 0), *INFO_HEAD),
                                        arrowhead((INFO_TIP, y), (1, 0), *INFO_HEAD)]


def info_v():
    # a height: a double arrow down the square's left
    x, back = INFO_ARROW, 24 - INFO_TIP
    return info_box(('left',), left=x) + [cap((x, back + INFO_HEAD[0]), (x, INFO_TIP - INFO_HEAD[0]), 0.6),
                                          arrowhead((x, back), (0, -1), *INFO_HEAD),
                                          arrowhead((x, INFO_TIP), (0, 1), *INFO_HEAD)]


def info_l():
    # a length: an arrow across the square from its bottom right to its top left, the head filling
    # that corner
    x0, y0, x1, y1 = INFO_BOX
    tip = x0 - 0.3
    return info_box() + [cap((x1, y1), (6.6, 6.6), 0.6), arrowhead((tip, tip), (-1, -1), *INFO_HEAD)]


def tab_colour_history():
    # a strip of film on its side, solid, its sprocket holes cut out down both sides and its middle
    # frames shown in shades: the upper one half, the middle one whole, the lower one a quarter (the
    # colours used); ending on a back tab's foot (measured: 21 x 16 px at 150 %)
    x0, x1, y0, y1, w0, w1 = 3.13, 20.9, 5.2, 18.8, 8.2, 15.8
    holes = [box(x - 0.85, y - 0.85, x + 0.85, y + 0.85) for x in (5.65, 18.4) for y in (7.77, 12.0, 16.2)]
    windows = [(6.9, 11.1, 0.5), (16.2, y1, 0.25)]
    out = [box(x0, y0, x1, y1, 1.0)] + cut(holes + [box(w0, a, w1, b) for a, b, _ in windows])
    return out + [dim([(w0, a), (w1, a), (w1, b), (w0, b)], share) for a, b, share in windows]


def tab_navigator():
    return frame(3.5, 5, 20.5, 19) + [box(9, 9, 16, 15, 0.6)]


def sheets():
    # the top sheet's outline over the next one's edge (outlines, as the strip's measured icons are)
    top = line([(12, 3.5), (20.5, 8.5), (12, 13.5), (3.5, 8.5)], W, True)
    mid = line([(3.5, 12.5), (12, 17.5), (20.5, 12.5)])
    return top + mid


def tab_layer():
    return sheets() + line([(3.5, 16.5), (12, 21), (20.5, 16.5)])


TAB_FACE_FOOT = 19.25  # where a tab behind the front one ends, on an icon's grid (its icons stop there)


def tab_layer_property():
    # a layer (a wide diamond's outline) over the next one's lower edges, a ring and a dot at their
    # lower right, all ending on a back tab's foot (measured: 22 px wide at 150 %)
    w, foot = 0.55, TAB_FACE_FOOT
    top = line([(12.4, 5.8), (20.4, 11.1), (12.4, 16.4), (4.3, 11.1)], w, True)
    under = line([(4.3, 14.1), (12.4, 19.4), (14.0, 18.35)], w)
    marks = [ring((15.9, 18.35), 1.35, w), dot((21.0, 18.35), 1.75)]
    gap = cut([dot((15.9, 18.35), 2.5), dot((21.0, 18.35), 2.55)])
    return top + under + gap + marks + cut([box(0, foot, 24, 24)])


def tab_history():
    # going back over what was done: a line from a solid head at the upper left pointing back, turning
    # round at the right and running back along the bottom, a line across the middle from the turn
    # bending down at the left; ending on a back tab's foot (measured: 17 px tall at 150 %)
    w = 0.55
    return [poly([(4.65, 8.0), (8.6, 4.95), (8.6, 11.05)], 0.15), cap((8.4, 8.0), (16.75, 8.0), w),
            arc((16.75, 12.75), 4.75, -90, 90, w), cap((16.75, 17.5), (9.05, 17.5), w), cap((17.5, 12.3), (7.6, 12.3), w),
            arc((7.6, 14.5), 2.2, 180, 270, w), cap((5.4, 14.5), (5.4, 18.55), w)]


# the navigator's buttons: lines 1.25 units thick (measured: 1.5 px where it draws its pictures 28 px
# a side), the zoom buttons' ring 23 px across
NAV = 0.62
NAV_RING = 8.85  # the zoom buttons' ring, to the middle of its line (measured: 23 px across)


def zoom_out():
    return [ring((12, 12), NAV_RING, NAV), cap((7.05, 12), (16.95, 12), 0.6)]


def zoom_in():
    return [ring((12, 12), NAV_RING, NAV)] + plus_at((12, 12), 4.95, 0.6)


def actual_size():
    # a ring round a solid square
    return [ring((12, 12), NAV_RING, NAV), box(7.75, 7.75, 16.25, 16.25, 0.8)]


def corner_head(apex, dx, dy, leg=4.4):
    """A solid arrowhead with a right angle at `apex`, its legs `leg` long back along x by dx and
    along y by dy (each 1 or -1): an arrow along a diagonal ending in a box's corner."""
    return poly([apex, (apex[0] + dx * leg, apex[1]), (apex[0], apex[1] + dy * leg)], 0.15)


def fit():
    # a rounded square with a two-headed arrow across it from its upper left to its lower right, the
    # heads solid right angles in its corners (measured on the navigator: 19 px of ink)
    x0, x1 = 5.0, 19.0
    return (rounded_frame(x0, x0, x1, x1, 1.9, NAV) + [cap((8.4, 8.4), (15.6, 15.6), NAV)]
            + [corner_head((7.05, 7.05), 1, 1, 4.55), corner_head((16.95, 16.95), -1, -1, 4.55)])


def rotate_right():
    # Rotate left mirrored: a ring turning clockwise, a solid head at its right pointing down
    return mirrored(rotate_left())


def rotate_left():
    # a ring turning anticlockwise: open at its lower left, from its bottom up round its right and
    # over its top to a solid head at its left pointing down (measured on the navigator: 21 x 19 px)
    c, r = (13.25, 12.0), 7.05
    head = poly([(c[0] - r - 3.05, c[1] - 0.6), (c[0] - r + 3.05, c[1] - 0.6), (c[0] - r, c[1] + 4.0)], 0.2)
    return [arc(c, r, 185, 453, NAV), head]


def reset_rotation():
    # a dial back at its start: a ring, its last quarter (the upper left) only dots, a needle up from
    # a solid hub to where the ring starts
    c, r = (12.0, 12.0), 8.3
    dots = [dot((c[0] + r * math.cos(math.radians(a)), c[1] + r * math.sin(math.radians(a))), 0.8) for a in (204, 229, 254)]
    return [arc(c, r, -90, 180, NAV), cap(c, (c[0], c[1] - r), NAV), dot(c, 2.0)] + dots


def new_raster():
    return sheet(4, 3, 16, 19) + plus_badge((17.5, 17.5))


def new_vector():
    pts = [(4 + 13 * t, 16 - 9 * math.sin(t * math.pi)) for t in [k / 20 for k in range(21)]]
    return line(pts) + [box(2.5, 14.5, 5.5, 17.5, 0.3), box(15.5, 14.5, 18.5, 17.5, 0.3)] + plus_badge((18, 6.5))


def new_folder():
    return folder(3, 5, 19, 18) + plus_badge((18, 17.5))


CLIP_DIM = 0.5  # how much ink the layer under a clipped one lays (its picture's dimmed part)


def clip():
    # clipped to the layer below: the lower layer's square dimmed at the lower left, the clipped
    # layer's square at the upper right solid only where it lies over it, the rest of its edge dashed
    lo, hi = (3.4, 8.6, 15.4, 20.6), (8.6, 3.4, 20.6, 15.4)
    rad = 1.6
    under = shaded(rounded_pts(*lo, rad), alpha=(CLIP_DIM, CLIP_DIM), r=0.0)
    over = poly(rounded_pts(hi[0], lo[1], lo[2], hi[3], 0.8), 0.0)
    gap = cut(poly(rounded_pts(hi[0] - 1.0, lo[1] - 1.0, lo[2], hi[3] + 1.0, 1.0), 0.0))
    edge = dashed_path([(hi[0], lo[1] - 1.2), (hi[0], hi[1] + rad)] + [
        (hi[0] + rad - rad * math.cos(math.radians(a)), hi[1] + rad - rad * math.sin(math.radians(a))) for a in (30, 60, 90)] +
        [(hi[2] - rad, hi[1])] + [(hi[2] - rad + rad * math.sin(math.radians(a)), hi[1] + rad - rad * math.cos(math.radians(a))) for a in (30, 60, 90)] +
        [(hi[2], hi[3] - rad)] + [(hi[2] - rad + rad * math.cos(math.radians(a)), hi[3] - rad + rad * math.sin(math.radians(a))) for a in (30, 60, 90)] +
        [(lo[2] + 1.2, hi[3])], 1.7, 1.1, T)
    return [under] + gap + [over] + edge


def reference():
    # a lighthouse: a solid tower narrowing upward, a lamp room's posts between a roof and a gallery,
    # a small cap on the roof and two beams out from each side (measured on the layer palette: 21 x
    # 20 px)
    c = 11.97
    tower = [poly([(c - 1.45, 10.3), (c + 1.45, 10.3), (c + 2.95, 19.15), (c - 2.95, 19.15)], 0.1)]
    room = [cap((c - 3.3, 6.25), (c + 3.3, 6.25), 0.5), cap((c - 3.3, 9.8), (c + 3.3, 9.8), 0.5),
            cap((c - 1.65, 6.25), (c - 1.65, 9.8), 0.5), cap((c + 1.65, 6.25), (c + 1.65, 9.8), 0.5),
            poly([(c - 1.0, 6.0), (c + 1.0, 6.0), (c, 4.75)], 0.25)]
    beams = []
    for k in (-1, 1):
        beams += [cap((c + k * 3.0, 6.05), (c + k * 7.25, 4.6), 0.45), cap((c + k * 2.2, 9.95), (c + k * 7.05, 11.65), 0.45)]
    return tower + room + beams


def arc_pts(c, r, a0, a1, n=8):
    """Points along a circle of radius r about c from angle a0 to a1 (degrees, clockwise on the
    screen from +x), for a polygon's edge."""
    return [(c[0] + r * math.cos(math.radians(a0 + (a1 - a0) * i / n)), c[1] + r * math.sin(math.radians(a0 + (a1 - a0) * i / n)))
            for i in range(n + 1)]


def draft():
    # a pen's nib pointing down, its top solid down to a heart's top (a big round lobe, a small one
    # and a tooth between them), its point solid, and from its point a scribble running off to the
    # right in a loop (measured on the layer palette: 21 x 20 px)
    x0, x1, top, knee, tip = 5.75, 12.4, 4.9, 10.6, (9.25, 18.45)
    nib = [(x0, top), (x1, top), (x1, knee), tip, (x0, knee)]
    solid = poly([(x0, top), (x1, top), (x1, 9.7)] + arc_pts((11.65, 9.7), 0.5, 360, 200) + [(10.05, 10.45)] +
                 arc_pts((8.0, 9.1), 1.25, 340, 180) + [(x0, 9.1)], 0.0)
    point = poly([(7.45, 14.4), (10.9, 14.4), tip], 0.0)
    scribble = line([tip, (11.9, 18.6), (13.95, 18.3), (14.9, 17.55), (14.65, 16.45), (13.65, 16.0), (12.9, 16.55),
                     (13.35, 15.6), (14.85, 15.1), (16.55, 15.35), (18.05, 16.25), (19.1, 17.35)], 0.6)
    return [solid, point] + line(nib, 0.5, True) + scribble


def lock():
    return [box(5, 11, 19, 20, 1.2), arc((12, 11), 4.2, 180, 360)] + cut(dot((12, 15.5), 1.4))


def lock_mark():
    """The tablet's layer rows' lock mark: a padlock taller than Lock, its shackle standing high on
    the body, a keyhole with its slot cut out; ink 18 units tall and 13.64 across round the middle
    (the measured mark's 33 x 25 px box)."""
    half = 25.0 / 33.0 * 9.0
    legs = [cap((x, 8.2), (x, 12.0), 1.0) for x in (7.8, 16.2)]
    return ([box(12 - half, 11.4, 12 + half, 21.0, 1.4), arc((12, 8.2), 4.2, 180, 360, 1.0)] + legs
            + cut([dot((12, 15.6), 1.5), cap((12, 15.6), (12, 18.2), 0.6)]))


def lock_alpha():
    # a checker's dimmed squares (the clear pixels), a solid padlock over its lower left corner with a
    # gap round it (measured on the layer palette: 21 x 21 px, the squares 6 px a side)
    x0, y0, k = 6.31, 4.24, 4.44
    cells = [dim([(x0 + i * k, y0 + j * k), (x0 + (i + 1) * k, y0 + j * k), (x0 + (i + 1) * k, y0 + (j + 1) * k),
                  (x0 + i * k, y0 + (j + 1) * k)], 0.72) for i, j in ((0, 0), (2, 0), (1, 1), (0, 2), (2, 2))]
    body = box(4.45, 14.05, 12.15, 19.75, 0.7)
    shackle = [arc((8.3, 12.75), 2.45, 180, 360, 0.55), cap((5.85, 12.75), (5.85, 14.3), 0.55),
               cap((10.75, 12.75), (10.75, 14.3), 0.55)]
    gap = cut([box(3.7, 13.3, 12.9, 20.5, 1.4)] + [dict(q, r=q['r'] + 0.75) for q in shackle])
    return cells + gap + [body] + shackle


def mask():
    # a solid square, its corners barely round, with a round hole (what the mask leaves showing;
    # measured: 21 px a side, the hole 11.5 px across)
    return [box(4.22, 4.22, 19.78, 19.78, 1.4)] + cut(dot((12, 12), 4.25))


def layer_colour():
    return [box(3.5, 3.5, 14.5, 14.5, 1.0)] + cut(box(8.3, 8.3, 21.5, 21.5, 1.0)) + frame(9.5, 9.5, 20.5, 20.5)


def delete():
    return bin_icon()


def eye():
    upper = arc((12, 19), 11, 220, 320)
    lower = arc((12, 5), 11, 40, 140)
    return [upper, lower, dot((12, 12), 3.2)]


def pen_edit():
    # a solid pencil on the diagonal, its point at the lower left a little apart from its body, over a
    # line along the bottom (measured on the layer rows: 21 x 20 px)
    pencil = along([poly([(0, 0), (3.3, -1.85), (3.3, 1.85)], 0.0), box(3.85, -1.85, 16.3, 1.85, 0.8)], (5.6, 17.6))
    return pencil + [cap((5.0, 18.95), (19.4, 18.95), 0.55)]


def paper():
    return sheet(5, 3, 19, 21)


def duplicate():
    # two round-cornered boxes, the front one down to the right over the other with a plus in it
    return (rounded_frame(4, 4, 14.5, 14.5, 2.5) + cut([box(8.3, 8.3, 21.2, 21.2, 3.2)])
            + rounded_frame(9.5, 9.5, 20, 20, 2.5) + plus_at((14.75, 14.75), 2.6, 0.7))


def transfer_down():
    return sheet(6, 2.5, 18, 12, 3) + [cap((12, 12), (12, 16.5)), arrowhead((12, 20), (0, 1), 3.4), cap((4, 21.2), (20, 21.2))]


def merge_down():
    # two round-cornered squares, one up to the right behind one down to the left, their corners
    # where they meet left open, an arrow from the back one down into the front one (measured on the
    # layer palette: 25 px of ink)
    rad = 1.5
    f0, f1 = (3.72, 10.35), (13.69, 20.31)
    b0, b1 = (10.39, 3.68), (20.35, 13.65)
    front = [cap((f0[0] + rad, f0[1]), (b0[0], f0[1]), T), arc((f0[0] + rad, f0[1] + rad), rad, 180, 270, T),
             cap((f0[0], f0[1] + rad), (f0[0], f1[1] - rad), T), arc((f0[0] + rad, f1[1] - rad), rad, 90, 180, T),
             cap((f0[0] + rad, f1[1]), (f1[0] - rad, f1[1]), T), arc((f1[0] - rad, f1[1] - rad), rad, 0, 90, T),
             cap((f1[0], f1[1] - rad), (f1[0], 15.3), T)]
    back = [cap((b0[0], f0[1]), (b0[0], b0[1] + rad), T), arc((b0[0] + rad, b0[1] + rad), rad, 180, 270, T),
            cap((b0[0] + rad, b0[1]), (b1[0] - rad, b0[1]), T), arc((b1[0] - rad, b0[1] + rad), rad, 270, 360, T),
            cap((b1[0], b0[1] + rad), (b1[0], b1[1] - rad), T), arc((b1[0] - rad, b1[1] - rad), rad, 0, 90, T),
            cap((b1[0] - rad, b1[1]), (13.6, b1[1]), T)]
    arrow = [cap((12.85, 11.35), (8.3, 15.7), T), corner_head((6.46, 17.54), 1, -1, 3.9)]
    return fitted(front + back + arrow, 18.5)


def apply_mask():
    return frame(3, 6, 12.5, 15.5) + [dot((7.75, 10.75), 2.4), cap((13.5, 10.75), (17.5, 10.75)), arrowhead((21, 10.75), (1, 0), 3.2), cap((3, 19.5), (21, 19.5))]


def fit_navigator():
    # two round-cornered squares overlapping at their corners drawn as one outline, a two-headed arrow
    # across both from the upper left to the lower right, its heads solid right angles (measured on
    # the navigator: 21 px of ink)
    a0, a1, b0, b1, rad = 3.8, 13.9, 10.15, 20.25, 1.3
    w = NAV
    rim = [cap((a0 + rad, a0), (a1 - rad, a0), w), arc((a1 - rad, a0 + rad), rad, 270, 360, w), cap((a1, a0 + rad), (a1, b0), w),
           cap((a1, b0), (b1 - rad, b0), w), arc((b1 - rad, b0 + rad), rad, 270, 360, w), cap((b1, b0 + rad), (b1, b1 - rad), w),
           arc((b1 - rad, b1 - rad), rad, 0, 90, w), cap((b1 - rad, b1), (b0 + rad, b1), w), arc((b0 + rad, b1 - rad), rad, 90, 180, w),
           cap((b0, b1 - rad), (b0, a1), w), cap((b0, a1), (a0 + rad, a1), w), arc((a0 + rad, a1 - rad), rad, 90, 180, w),
           cap((a0, a1 - rad), (a0, a0 + rad), w), arc((a0 + rad, a0 + rad), rad, 180, 270, w)]
    return rim + [cap((7.5, 7.5), (16.55, 16.55), w), corner_head((5.67, 5.67), 1, 1), corner_head((18.37, 18.37), -1, -1)]


def tone():
    out = []
    for i in range(4):
        for j in range(4):
            out.append(dot((4.5 + i * 5, 4.5 + j * 5), 0.7 + 0.45 * (i + j) / 2))
    return out


def border():
    return [ring((12, 12), 8.3, 1.0), dot((12, 12), 4.6)]


def check():
    return [cap((5, 12.5), (10, 17.5), 1.1), cap((10, 17.5), (19, 6.5), 1.1)]


def menu_arrow():
    """The desktop menus' submenu chevron, a grid unit a pixel at 150 % (measured: two 45-degree
    strokes 1.6 px wide meeting in a point, the ink 8 x 16 px, fitted to the measured pixels)."""
    tip, leg = (16.197, 12.0), 6.398
    return [cap((tip[0] - leg, tip[1] - leg), tip, 0.796), cap(tip, (tip[0] - leg, tip[1] + leg), 0.796)]


def menu_tick():
    """The desktop menus' tick, a grid unit a pixel at 150 % (measured: a short stroke down to the
    turn and a long one up from it, 2.6 px wide, the ink 14 px square, fitted to the measured pixels)."""
    turn = (10.865, 17.245)
    return [cap((7.249, 12.986), turn, 1.31), cap(turn, (17.75, 6.75), 1.31)]


def close():
    return [cap((6, 6), (18, 18), 0.9), cap((18, 6), (6, 18), 0.9)]


def swap():
    return arc_arrow((12, 12), 7, 200, 340, W, 3.0) + arc_arrow((12, 12), 7, 20, 160, W, 3.0)


def support():
    # a round speech balloon's outline, its tail at the lower left, a question mark in it (help
    # from the maker)
    c, r = (12.6, 10.8), 7.8
    a0, a1 = 112, 152
    end = lambda a: (c[0] + r * math.cos(math.radians(a)), c[1] + r * math.sin(math.radians(a)))
    tail = (4.6, 20.6)
    bubble = [arc(c, r, a1, a0 + 360, T), cap(end(a0), tail, T), cap(end(a1), tail, T)]
    mark = [arc((12.6, 8.4), 2.4, 190, 405, 0.6)] + line([(14.3, 10.1), (12.6, 11.6), (12.6, 12.9)], 0.6) + [dot((12.6, 15.3), 0.85)]
    return bubble + mark


def mode_switch():
    # the round button that changes the mode: a card, its lower right half solid, between two
    # arrows turning round it (one over the top and down the left, the other under the foot and up
    # the right), in the thin lines of the command bar
    card = [cap((8.2 + 1.4, 6.4), (15.8 - 1.4, 6.4), T), cap((15.8, 6.4 + 1.4), (15.8, 17.6 - 1.4), T),
            cap((15.8 - 1.4, 17.6), (8.2 + 1.4, 17.6), T), cap((8.2, 17.6 - 1.4), (8.2, 6.4 + 1.4), T),
            arc((9.6, 7.8), 1.4, 180, 270, T), arc((14.4, 7.8), 1.4, 270, 360, T),
            arc((14.4, 16.2), 1.4, 0, 90, T), arc((9.6, 16.2), 1.4, 90, 180, T),
            poly([(14.5, 8.6), (14.5, 16.3), (9.5, 16.3)], 0.3)]
    over = [cap((19.6, 9.8), (19.6, 6.2), T), arc((16.0, 6.2), 3.6, 270, 360, T), cap((16.0, 2.6), (8.0, 2.6), T),
            arc((8.0, 6.2), 3.6, 180, 270, T), cap((4.4, 6.2), (4.4, 9.4), T), arrowhead((4.4, 12.0), (0, 1), 2.8)]
    under = [cap((4.4, 14.2), (4.4, 17.8), T), arc((8.0, 17.8), 3.6, 90, 180, T), cap((8.0, 21.4), (16.0, 21.4), T),
             arc((16.0, 17.8), 3.6, 0, 90, T), cap((19.6, 17.8), (19.6, 14.6), T), arrowhead((19.6, 12.0), (0, -1), 2.8)]
    return card + over + under


def question():
    # a round speech bubble, its tail at the lower left, a question mark cut out of it
    bubble = [dot((12.5, 11), 9.0), poly([(5.2, 15.0), (3.0, 21.5), (10.5, 18.8)])]
    mark = cut([arc((12.5, 8.4), 3.0, 180, 400, 1.15)] + line([(14.8, 10.3), (12.5, 12.2), (12.5, 13.6)], 1.15)
               + [dot((12.5, 16.6), 1.35)])
    return bubble + mark


# ---- selection, fill, gradient and text settings; the selection launcher ----

def minus_at(c, s=3.0, r=W):
    return [cap((c[0] - s, c[1]), (c[0] + s, c[1]), r)]


def sel_new():
    return [box(5, 5, 19, 19, 1.0)]


def sel_add():
    return frame(3.5, 3.5, 14.5, 14.5) + [box(8, 8, 20.5, 20.5, 0.8)] + cut(dot((16.5, 16.5), 3.6)) + plus_at((16.5, 16.5), 2.6, 0.8)


def sel_remove():
    return frame(3.5, 3.5, 14.5, 14.5) + [box(8, 8, 20.5, 20.5, 0.8)] + cut(dot((16.5, 16.5), 3.6)) + minus_at((16.5, 16.5), 2.6, 0.8)


def sel_intersect():
    return frame(3.5, 3.5, 15, 15) + frame(9, 9, 20.5, 20.5) + [box(9, 9, 15, 15)]


def aa_none():
    pts = [(7, 4), (17, 4), (17, 7), (20, 7), (20, 17), (17, 17), (17, 20), (7, 20), (7, 17), (4, 17), (4, 7), (7, 7)]
    return [poly(pts)]


def aa_weak():
    return [dot((12, 12), 8.0)]


def aa_middle():
    return [dot((12, 12), 6.8), ring((12, 12), 8.2, 0.5)]


def aa_strong():
    return [dot((12, 12), 5.4), ring((12, 12), 7.4, 0.6), ring((12, 12), 9.2, 0.35)]


def lasso_single():
    pts = [(12 + 8 * math.cos(t) - 1.5 * math.sin(2 * t), 11 + 6.5 * math.sin(t)) for t in [k / 24 * 2 * math.pi for k in range(25)]]
    return line(pts, W)


def lasso_multi():
    pts = [(10 + 7 * math.cos(t), 10 + 6 * math.sin(t)) for t in [k / 20 * 1.6 * math.pi for k in range(21)]]
    return line(pts, W) + [cap((16, 17), (20.5, 17), 0.7), cap((16, 20.5), (20.5, 20.5), 0.7), cap((16, 17), (16, 20.5), 0.7), cap((20.5, 17), (20.5, 20.5), 0.7)]


def aspect_ratio():
    return frame(3.5, 6, 20.5, 18) + [cap((9, 15), (15, 9), 0.7), dot((9.5, 9.5), 1.1), dot((14.5, 14.5), 1.1)]


def aspect_length():
    return frame(3.5, 6, 20.5, 18) + [cap((6.5, 12), (17.5, 12), 0.7), arrowhead((5.5, 12), (-1, 0), 2.4), arrowhead((18.5, 12), (1, 0), 2.4)]


def refer_all():
    # three layers stacked, each in front of the one under it (a gap round it)
    out = []
    for y in (17.0, 12.0, 7.0):
        sheet_ = layer_sheet((12, y), 8.0, 3.6)
        out += cut([poly(sheet_, 0.7 + GAP)]) + line(sheet_, 0.7, True)
    return out


def refer_reference():
    return [cap((12, 4), (12, 20)), cap((6, 20), (18, 20)), cap((5, 8), (19, 8)), cap((7, 8), (5, 14)), cap((7, 8), (9, 14)), cap((5, 14), (9, 14), 0.6), cap((17, 8), (15, 14)), cap((17, 8), (19, 14)), cap((15, 14), (19, 14), 0.6)]


def refer_selected():
    return frame(4, 4, 20, 20) + [cap((8, 12.5), (11, 15.5), 1.0), cap((11, 15.5), (16.5, 8.5), 1.0)]


def refer_folder():
    return folder(3, 6, 21, 19)


def scale_rect():
    return [cap((5, 5), (13, 13)), arrowhead((5, 5), (-1, -1), 3.2), box(13, 13, 20, 20)]


def quarter(c, r):
    pts = [c] + [(c[0] + r * math.cos(math.radians(a)), c[1] + r * math.sin(math.radians(a))) for a in range(180, 271, 10)]
    return poly(pts)


def scale_round():
    return [cap((5, 5), (10, 10)), arrowhead((5, 5), (-1, -1), 3.2), quarter((20, 20), 8)]


def scale_darkest():
    return [cap((5, 5), (11, 11)), arrowhead((5, 5), (-1, -1), 3.2), box(13, 13, 20, 20), box(17, 9, 21, 13), box(9, 17, 13, 21)]


def grad_line():
    return frame(4, 4, 20, 20) + [cap((7, 12), (17, 12)), arrowhead((18.5, 12), (1, 0), 2.6)]


def grad_circle():
    return [ring((12, 12), 8.5), dot((12, 12), 1.6), cap((12, 12), (17, 12), 0.7)]


def grad_ellipse():
    pts = [(12 + 9 * math.cos(t), 12 + 6 * math.sin(t)) for t in [k / 32 * 2 * math.pi for k in range(33)]]
    return line(pts, W) + [dot((12, 12), 1.6)]


def edge_bands(pattern):
    out = frame(3.5, 5, 20.5, 19)
    for i, v in enumerate(pattern):
        x = 4.5 + i * 3.75
        if v:
            out.append(box(x, 6, x + 3.0 * v, 18))
    return out


def edge_none():
    return edge_bands([1, 0.75, 0.5, 0.25])


def edge_repeat():
    return edge_bands([1, 0.5, 1, 0.5])


def edge_reverse():
    return edge_bands([1, 0.5, 0.5, 1])


def edge_not_draw():
    return edge_bands([1, 0.5, 0, 0]) + [cap((15, 7), (19, 17), 0.6)]


def letter_b():
    return [cap((8, 5), (8, 19), 1.3)] + [arc((11.5, 8.5), 3.5, -90, 90, 1.3), arc((12, 15.5), 3.5, -90, 90, 1.3), cap((8, 5), (11.5, 5), 1.3), cap((8, 12), (12, 12), 1.3), cap((8, 19), (12, 19), 1.3)]


def letter_i():
    return [cap((13, 5), (10, 19), 1.0), cap((10.5, 5), (16, 5), 0.8), cap((7.5, 19), (13, 19), 0.8)]


def letter_u():
    return [cap((7, 4), (7, 13)), cap((17, 4), (17, 13)), arc((12, 13), 5, 0, 180), cap((5, 20.5), (19, 20.5))]


def letter_s():
    # an S (its upper bowl open to the lower right, its lower one to the upper left) struck through
    return [arc((12, 8.25), 3.75, 90, 330), arc((12, 15.75), 3.75, 270, 510), cap((4, 12), (20, 12), 0.7)]


def align_rows(xs):
    return [cap((x0, y), (x1, y)) for (x0, x1), y in zip(xs, (5, 9.5, 14, 18.5))]


def align_left():
    return align_rows([(4, 20), (4, 14), (4, 18), (4, 12)])


def align_centre():
    return align_rows([(4, 20), (7, 17), (5, 19), (8, 16)])


def align_right():
    return align_rows([(4, 20), (10, 20), (6, 20), (12, 20)])


def text_horizontal():
    return scaled(letter_t(), 0.7, (8, 9)) + [cap((4, 19.5), (18, 19.5)), arrowhead((20.5, 19.5), (1, 0), 2.4)]


def text_vertical():
    return scaled(letter_t(), 0.7, (9, 8)) + [cap((19.5, 4), (19.5, 18)), arrowhead((19.5, 20.5), (0, 1), 2.4)]


def corner_square():
    return [cap((5, 5), (12, 12)), arrowhead((5, 5), (-1, -1), 3.2), box(12, 12, 20, 20)]


def corner_round():
    return [cap((5, 5), (10, 10)), arrowhead((5, 5), (-1, -1), 3.2), quarter((20, 20), 8)]


def deselect():
    return dashed_rect(4, 4, 20, 20) + [cap((5, 5), (19, 19), 0.9)]


def crop():
    return [cap((7, 3), (7, 17)), cap((7, 17), (21, 17)), cap((3, 7), (17, 7)), cap((17, 7), (17, 21))]


def invert():
    return dashed_rect(4, 4, 20, 20) + [poly([(20, 4), (20, 20), (4, 20)])]


def blur_border():
    """A selection's edge blurred: a dashed square, a band round it fading out from it."""
    lo, hi, d = 7.5, 16.5, 4.5
    bands = []
    for (a, b, c, e), (f0, f1) in (
            (((lo, lo), (hi, lo), (hi + d, lo - d), (lo - d, lo - d)), ((12, lo), (12, lo - d))),
            (((hi, lo), (hi, hi), (hi + d, hi + d), (hi + d, lo - d)), ((hi, 12), (hi + d, 12))),
            (((hi, hi), (lo, hi), (lo - d, hi + d), (hi + d, hi + d)), ((12, hi), (12, hi + d))),
            (((lo, hi), (lo, lo), (lo - d, lo - d), (lo - d, hi + d)), ((lo, 12), (lo - d, 12)))):
        bands.append(shaded([a, b, c, e], f0, f1, (0.55, 0.0)))
    return bands + cut([box(lo - 1.2, lo - 1.2, hi + 1.2, hi + 1.2)]) + dashed_rect(lo, lo, hi, hi, 2)


def expand():
    # a dashed square, arrows out from its corners
    return dashed_rect(7.5, 7.5, 16.5, 16.5, 2) + [cap((6.6, 6.6), (5.0, 5.0)), arrowhead((2.8, 2.8), (-1, -1), 3.0),
                                                   cap((17.4, 17.4), (19.0, 19.0)), arrowhead((21.2, 21.2), (1, 1), 3.0)]


def shrink():
    return dashed_rect(3, 3, 21, 21) + [cap((6, 6), (8.5, 8.5)), arrowhead((10.5, 10.5), (1, 1), 2.8), cap((18, 18), (15.5, 15.5)), arrowhead((13.5, 13.5), (-1, -1), 2.8)]


def delete_outside():
    out = dashed_rect(7, 7, 17, 17)
    for a in range(0, 360, 45):
        t = math.radians(a)
        out.append(cap((12 + 8.0 * math.cos(t), 12 + 8.0 * math.sin(t)), (12 + 9.9 * math.cos(t), 12 + 9.9 * math.sin(t)), 0.7))
    return out


def cut_paste():
    # scissors at the left, a page at the right clear of them
    return ([ring((5.4, 17.8), 2.3, 0.7), ring((11.0, 17.8), 2.3, 0.7), cap((6.8, 15.9), (12.0, 4.0), 0.8),
             cap((9.6, 15.9), (4.4, 4.0), 0.8)] + sheet(14.5, 9.0, 21.0, 20.0, 2.2))


def copy_paste():
    return frame(3.5, 3.5, 13, 15) + [box(6, 6, 10.5, 12.5)] + sheet(12, 9, 21, 21, 2.5)


def cut_icon():
    # scissors: two finger rings at the foot, the blades crossing up to their points
    return [ring((7.5, 17.5), 3.0), ring((16.5, 17.5), 3.0), cap((9.6, 15.4), (16.2, 3.5)), cap((14.4, 15.4), (7.8, 3.5))]


def copy_icon():
    # two pages, the front one's corner folded (Duplicate's carries a plus, this one none)
    return line([(4, 7.5), (4, 21), (14.5, 21)]) + sheet(8, 3, 20, 17.5, 3.5)


def paste_icon():
    # a clipboard: its board, the clip at its top, two lines of what is on it
    board = line([(8.6, 5), (5, 5), (5, 21), (19, 21), (19, 5), (15.4, 5)])
    return board + [box(8.6, 2.8, 15.4, 7.4, 1.0), cap((8.5, 12), (15.5, 12)), cap((8.5, 16.5), (13.5, 16.5))]


def select_all():
    # a dashed square, its whole inside solid
    return dashed_rect(3.5, 3.5, 20.5, 20.5) + [box(7.5, 7.5, 16.5, 16.5, 0.8)]


def reselect():
    # a dashed square and, at its lower right, an arrow turning round (the last selection back)
    return dashed_rect(3.0, 3.0, 13.5, 13.5, 2) + arc_arrow((16.2, 16.0), 4.0, 250, 500, W, 2.8)


def merged_into(top, x=12.0):
    """Layers merged down into one: `top` over an arrow down to a solid layer, the column at x."""
    return flat(top) + [cap((x, 10.6), (x, 12.6)), arrowhead((x, 15.4), (0, 1), 2.8), poly(layer_sheet((x, 19.0), 7.0, 2.9), 0.3)]


def open_eye(c, hw=6.5):
    """An open eye's outline and its pupil, hw half its width."""
    k = hw / 6.5
    rr = 8.0 * k
    h = rr * math.cos(math.radians(54))
    return [arc((c[0], c[1] + h), rr, 234, 306), arc((c[0], c[1] - h), rr, 54, 126), dot(c, 1.7 * k)]


def merge_visible():
    # the visible layers (an open eye) merged down into one solid layer
    return merged_into(open_eye((12.0, 5.8), 6.8))


def flatten():
    # a stack of pages pressed into one: two outlines above, an arrow down, one solid page
    top = line(layer_sheet((12, 5.4), 6.5, 2.8), W, True)
    under = line([(5.5, 8.3), (12, 11.1), (18.5, 8.3)])
    page = poly(layer_sheet((12, 19.1), 6.2, 2.6), 0.3)
    return top + under + [cap((12, 12.4), (12, 13.6)), arrowhead((12, 15.6), (0, 1), 2.4)] + [page]


def save_as():
    # Save's tray and arrow, moved left, and a pen writing at the top right (kept under a new name)
    tray = line([(4, 13), (4, 20), (20, 20), (20, 13)])
    pen = [cap((15.0, 11.0), (20.0, 6.0), 1.1), poly([(13.1, 12.9), (13.9, 10.2), (15.8, 12.1)], 0.2)]
    return tray + [cap((9.5, 3), (9.5, 12.5)), arrowhead((9.5, 15.5), (0, 1), 3.4)] + pen


def close_doc():
    # a page and, over its lower right corner, a cross in a gap of its own (the document put away)
    page = sheet(4, 3, 16, 20)
    return page + cut(dot((17.5, 17.5), 4.4)) + [cap((15.2, 15.2), (19.8, 19.8)), cap((19.8, 15.2), (15.2, 19.8))]


def revert():
    # a page with an arrow turning back round inside it (the last saved state back)
    return sheet(5, 3, 19, 21) + arc_arrow((12, 13.5), 4.0, 20, -250, W, 2.6)


def canvas_size():
    # the canvas's outline with a two-headed arrow across it, corner to corner (its size changed)
    body = [cap((9.2, 14.8), (14.8, 9.2))]
    return frame(3.5, 3.5, 20.5, 20.5) + body + [arrowhead((7.0, 17.0), (-1, 1), 3.0), arrowhead((17.0, 7.0), (1, -1), 3.0)]


def image_resolution():
    # a square of pixels, every other one solid (the picture's pixels counted again)
    out = frame(4, 4, 20, 20)
    s = 4.0
    for i in range(4):
        for j in range(4):
            if (i + j) % 2 == 0:
                out.append(box(4 + i * s, 4 + j * s, 4 + (i + 1) * s, 4 + (j + 1) * s))
    return out


def grid_icon():
    # a square cut in thirds each way
    out = frame(3.5, 3.5, 20.5, 20.5)
    for t in (9.17, 14.83):
        out += [cap((t, 3.5), (t, 20.5)), cap((3.5, t), (20.5, t))]
    return out


def ruler_bar():
    # rulers along the top and the left, their marks reaching in from the canvas's side
    edge = line([(3, 3), (21, 3), (21, 8), (8, 8), (8, 21), (3, 21)], W, True)
    marks = [cap((x, 8), (x, 5.2)) for x in (12, 16.5)] + [cap((8, y), (5.2, y)) for y in (12, 16.5)]
    return edge + marks


def quick_mask():
    # a solid sheet with a round hole in it (what the mask leaves open)
    return [box(3.5, 5, 20.5, 19, 1.0)] + cut(dot((12, 12), 4.6))


def colour_gamut():
    # a dashed ring round a drop (the pixels of one colour chosen)
    out = [arc((12, 12), 8.5, a, a + 24) for a in range(0, 360, 40)]
    return out + [poly(drop((12, 14.2), 3.3, 7.6), 0.3)]


def preferences():
    # a gear: a ring with eight square teeth, a small ring in its middle
    return cog((12, 12), 9.0, 8, W) + [ring((12, 12), 2.4)]


def tone_curve():
    # a graph's frame and an S-shaped curve rising across it
    pts = []
    for k in range(17):
        t = k / 16
        e = t * t * (3 - 2 * t)
        e = e * e * (3 - 2 * e)
        pts.append((5.5 + 13 * t, 18.5 - 13 * e))
    return frame(3.5, 3.5, 20.5, 20.5) + line(pts)


def brightness_contrast():
    # a disc, its left half solid (light and dark side by side)
    return [dot((12, 12), 8.0)] + cut(box(12, 2, 22, 22)) + [ring((12, 12), 8.0)]


def hue_saturation():
    # three rings overlapping (colours mixed)
    return [ring((12, 8.6), 5.0), ring((8.4, 14.8), 5.0), ring((15.6, 14.8), 5.0)]


def gaussian_blur():
    # a solid dot fading out in rings of smaller dots (softened)
    out = [dot((12, 12), 3.0)]
    for k in range(8):
        t = math.radians(k * 45)
        out.append(dot((12 + 6.3 * math.cos(t), 12 + 6.3 * math.sin(t)), 1.1))
    for k in range(12):
        t = math.radians(k * 30 + 15)
        out.append(dot((12 + 9.4 * math.cos(t), 12 + 9.4 * math.sin(t)), 0.7))
    return out


def level_correction():
    # a histogram's bars over a line, three marks under it (shadows, middle, highlights)
    out = []
    for i, h in enumerate([4, 7, 11, 14, 10, 6, 9, 5]):
        x = 4 + i * 2.0
        out.append(box(x, 16 - h, x + 1.5, 16))
    out.append(cap((3.5, 17.4), (20.5, 17.4)))
    for x in (4.8, 12, 19.2):
        out.append(poly([(x, 18.8), (x - 1.6, 21.2), (x + 1.6, 21.2)], 0.2))
    return out


# ---- more bar commands: transforms, the view's turns, snaps, layers, corrections and filters ----

def layer_sheet(c, hw=7.0, hh=3.3):
    """A layer seen from above: a flat diamond's corners round c (as Flatten's pages)."""
    return [(c[0], c[1] - hh), (c[0] + hw, c[1]), (c[0], c[1] + hh), (c[0] - hw, c[1])]


def two_way(a, b, head=2.6):
    """A line from a to b with a head at each end."""
    d = (b[0] - a[0], b[1] - a[1])
    n = math.hypot(*d)
    u = (d[0] / n, d[1] / n)
    inset = head * 0.8
    body = cap((a[0] + u[0] * inset, a[1] + u[1] * inset), (b[0] - u[0] * inset, b[1] - u[1] * inset))
    return [body, arrowhead(a, (-u[0], -u[1]), head), arrowhead(b, u, head)]


def free_transform():
    # a frame pulled out of square, a handle on each corner (each corner moved on its own)
    pts = [(4.5, 6.0), (19.0, 3.8), (20.0, 19.5), (6.0, 17.2)]
    return line(pts, W, True) + [dot(p, 1.6) for p in pts]


def flip_layer_h():
    # a layer and a two-headed arrow across under it (the layer turned over left to right)
    return line(layer_sheet((12, 7.5)), W, True) + two_way((3.5, 17.5), (20.5, 17.5))


def flip_layer_v():
    # a layer and a two-headed arrow up and down beside it
    return line(layer_sheet((9, 12), 6.0, 2.9), W, True) + two_way((19.5, 3.5), (19.5, 20.5))


def turn_mark(c, a_end, length=13.5):
    # the turns' angle: a line out to the right of c, a line at a_end degrees, a corner mark at c
    t = math.radians(a_end)
    return [cap(c, (c[0] + length, c[1])), cap(c, (c[0] + length * math.cos(t), c[1] + length * math.sin(t)))]


def rotate_90():
    # a right angle, its corner marked, and an arrow turning a quarter round it
    c = (6.0, 18.0)
    mark = line([(6.0, 14.6), (9.4, 14.6), (9.4, 18.0)], T)
    return turn_mark(c, -90, 14.0) + mark + arc_arrow(c, 9.5, -90, -20, W, 2.8)


def rotate_180():
    # a straight line across and an arrow turning half round over it
    return [cap((2.5, 16.5), (21.5, 16.5))] + arc_arrow((12, 16.5), 8.0, 180, 340, W, 2.8)


def rotate_270():
    # a right angle and an arrow turning three quarters round its corner, the long way
    c = (11.0, 12.0)
    return turn_mark(c, -90, 9.0) + arc_arrow(c, 6.0, 18, 246, W, 2.6)


def magnet():
    # a magnet over the thing it snaps to: a bow opening down, its two poles solid
    out = [arc((12, 8.5), 4.6, 180, 360), cap((7.4, 8.5), (7.4, 10.0)), cap((16.6, 8.5), (16.6, 10.0))]
    return out + [box(6.0, 10.0, 8.8, 12.6, 0.4), box(15.2, 10.0, 18.0, 12.6, 0.4)]


def snap_rulers():
    # a magnet over a ruler, its marks reaching down from its top
    return magnet() + frame(3.5, 15.5, 20.5, 20.5) + [cap((x, 15.5), (x, 17.8)) for x in (7.75, 12, 16.25)]


def snap_special():
    # a magnet over two curved guides (rulers that aren't straight)
    return magnet() + [arc((12, 29), 14.5, 238, 302), arc((12, 29), 10.0, 236, 304)]


def snap_grid():
    # a magnet over a strip of grid
    out = magnet() + [cap((3, 15.5), (21, 15.5)), cap((3, 20.5), (21, 20.5))]
    return out + [cap((x, 14.5), (x, 21.5)) for x in (6, 12, 18)]


def snap_guides():
    # a magnet over a dashed guide line across
    return magnet() + [cap((3.0 + 4.0 * k, 18.0), (5.4 + 4.0 * k, 18.0)) for k in range(5)]


def snap_canvas():
    # a magnet over a canvas's corner, a small box set into it
    return magnet() + [cap((4.0, 14.5), (4.0, 20.5)), cap((4.0, 20.5), (20.0, 20.5)), box(6.5, 15.5, 10.5, 18.5, 0.4)]


def layer_above():
    # two layers, the upper solid, and an arrow up beside them (the layer above chosen)
    return [poly(layer_sheet((10, 7.5)), 0.4)] + line(layer_sheet((10, 15.5)), W, True) + [
        cap((20.0, 20.5), (20.0, 6.5)), arrowhead((20.0, 3.5), (0, -1), 2.8)]


def layer_below():
    # two layers, the lower solid, and an arrow down beside them
    return line(layer_sheet((10, 8.5)), W, True) + [poly(layer_sheet((10, 16.5)), 0.4)] + [
        cap((20.0, 3.5), (20.0, 17.5)), arrowhead((20.0, 20.5), (0, 1), 2.8)]


def rasterize():
    # a smooth curve between two points on the left, a stair of pixels on the right (lines made pixels)
    curve = line([(3.5, 19.0), (4.6, 14.6), (6.8, 11.0), (9.4, 8.2)])
    nodes = [box(2.2, 17.7, 4.8, 20.3), box(8.1, 6.9, 10.7, 9.5)]
    stair = [box(12.0 + 2.6 * i, 17.6 - 3.2 * i, 14.6 + 2.6 * i, 20.8 - 3.2 * i) for i in range(4)]
    return curve + nodes + stair


def convert_layer():
    # a layer outlined, an arrow turning down from it to a solid one (a layer made another kind)
    a = line(layer_sheet((8.5, 7.0), 5.5, 2.8), W, True)
    b = [poly(layer_sheet((14.5, 18.0), 5.5, 2.8), 0.4)]
    return a + b + arc_arrow((13.5, 9.5), 5.5, -60, 50, W, 2.6)


def paste_shown():
    # the part of the canvas on screen, dashed, an arrow down into a solid piece in its middle
    return dashed_rect(3, 3, 21, 21, 3) + [cap((12, 6.5), (12, 10.5)), arrowhead((12, 13.4), (0, 1), 2.8),
                                           box(8.5, 14.3, 15.5, 17.8, 0.5)]


def half_disc(c, r, a0, a1, n=12):
    """A solid part of a disc from angle a0 to a1 (degrees), closed through c's line."""
    return poly([(c[0] + r * math.cos(math.radians(a0 + (a1 - a0) * k / n)),
                  c[1] + r * math.sin(math.radians(a0 + (a1 - a0) * k / n))) for k in range(n + 1)], 0.0)


def posterize():
    # a frame and a solid stair rising across it (smooth tones cut into a few steps)
    steps = [(3.5, 20.5), (3.5, 15.0), (9.2, 15.0), (9.2, 9.5), (14.8, 9.5), (14.8, 4.0), (20.5, 4.0), (20.5, 20.5)]
    return frame(3.5, 4.0, 20.5, 20.5) + [poly(steps)]


def reverse_gradient():
    # a card, its left half solid with a round hole, its right half open with a solid half disc
    card = frame(3.5, 5, 20.5, 19)
    return card + [box(3.5, 5, 12, 19)] + cut(half_disc((12, 12), 4.2, 90, 270)) + [half_disc((12, 12), 4.2, -90, 90)]


def colour_balance():
    # a beam on a point, an open weight at one end and a solid one at the other (colours weighed)
    return [poly([(12, 12.6), (8.8, 20), (15.2, 20)], 0.3), cap((3, 13.5), (21, 10.5)),
            ring((5.5, 9.6), 2.5), dot((18.5, 7.4), 3.3)]


def binarize():
    # a square cut corner to corner, its lower half solid (every pixel black or white)
    return frame(3.5, 3.5, 20.5, 20.5) + [poly([(3.5, 3.5), (20.5, 20.5), (3.5, 20.5)])]


def gradient_map():
    # a strip fading from solid to empty, three stops under it (its tones given colours)
    out = frame(3.5, 4.5, 20.5, 12.5) + ramp(3.5, 4.5, 20.5, 12.5)
    for x in (5.5, 12, 18.5):
        out.append(poly([(x, 15.0), (x - 2.2, 19.5), (x + 2.2, 19.5)], 0.3))
    return out


def colour_match():
    # a solid square and an open one, an arrow turning from the first to the second (colours taken over)
    return [box(3.5, 3.5, 11.5, 11.5, 1.0)] + frame(12.5, 12.5, 20.5, 20.5) + arc_arrow((12.5, 11.5), 7.0, -84, -12, W, 2.6)


def soft_edge(cols, rows):
    # dots fading to the right of a solid edge: each column's dots smaller
    out = []
    for i, (x, r) in enumerate(cols):
        for y in rows:
            out.append(dot((x, y + (1.8 if i % 2 else 0.0)), r))
    return out


def blur():
    # a solid edge breaking up into smaller and smaller dots to its right (softened)
    return [box(3.5, 4, 9, 20)] + soft_edge([(11.8, 1.2), (15.6, 0.95), (19.4, 0.7)], (5.5, 9.5, 13.5, 17.5))


def blur_strong():
    # the same edge breaking up sooner, into more columns of dots
    cols = [(9.4, 1.2), (12.4, 1.0), (15.4, 0.85), (18.4, 0.7), (21.0, 0.55)]
    return [box(3.5, 4, 7, 20)] + soft_edge(cols, (4.8, 8.4, 12.0, 15.6, 19.2))


def motion_blur():
    # a solid disc moving right, three lines trailing behind it
    return [dot((16, 12), 4.6), cap((3.5, 7.5), (10.5, 7.5)), cap((2.5, 12), (9.5, 12)), cap((3.5, 16.5), (10.5, 16.5))]


def radial_blur():
    # a dot with lines bursting out from it, long and short in turn
    out = [dot((12, 12), 2.0)]
    for k in range(12):
        t = math.radians(k * 30)
        r1 = 9.5 if k % 2 == 0 else 7.5
        out.append(cap((12 + 4.6 * math.cos(t), 12 + 4.6 * math.sin(t)), (12 + r1 * math.cos(t), 12 + r1 * math.sin(t))))
    return out


def line_width():
    # three lines across, each heavier than the one above
    return [cap((4, 5.5), (20, 5.5), 0.5), cap((4, 11.5), (20, 11.5), 1.1), cap((4, 18.2), (20, 18.2), 1.9)]


def panorama():
    # a wide strip bent round (a picture wrapped into a view all round)
    top = arc((12, 30), 22, 245, 295)
    bottom = arc((12, 37), 22, 245, 295)
    ends = []
    for a in (245, 295):
        t = math.radians(a)
        ends.append(cap((12 + 22 * math.cos(t), 30 + 22 * math.sin(t)), (12 + 22 * math.cos(t), 37 + 22 * math.sin(t))))
    return [top, bottom] + ends


def curved_surface():
    # a frame with upright lines crowding to its sides (a sheet round a drum)
    out = frame(3.5, 4, 20.5, 20)
    for a in (-52, -25, 0, 25, 52):
        x = 12 + 8.5 * math.sin(math.radians(a))
        out.append(cap((x, 4), (x, 20)))
    return out


def fish_eye():
    # a circle and the lines across it bowed out (seen through a round lens)
    out = [ring((12, 12), 8.5), cap((12, 3.5), (12, 20.5)), cap((3.5, 12), (20.5, 12))]
    out += [arc((16.875, 12), 10.875, 136.4, 223.6), arc((7.125, 12), 10.875, -43.6, 43.6)]
    return out + [arc((12, 16.875), 10.875, 226.4, 313.6), arc((12, 7.125), 10.875, 46.4, 133.6)]


def geometric_distortion():
    # a square, its sides bowed out, and a cross through it (the picture bent like a lens)
    side = [arc((12, 19.6), 16.0, 244.63, 295.37)]
    out = side + turned(side, 90) + turned(side, 180) + turned(side, 270)
    return out + [cap((12, 6.5), (12, 17.5)), cap((6.5, 12), (17.5, 12))]


def pinch():
    # a square, its sides drawn in toward a dot in its middle
    side = [arc((12, -7.55), 14.05, 55.3, 124.7)]
    return side + turned(side, 90) + turned(side, 180) + turned(side, 270) + [dot((12, 12), 1.8)]


def polar_coordinates():
    # two rings and four spokes between them round a dot (a picture wrapped round a middle)
    out = [ring((12, 12), 8.5), ring((12, 12), 4.2), dot((12, 12), 1.2)]
    for a in (45, 135, 225, 315):
        t = math.radians(a)
        out.append(cap((12 + 4.2 * math.cos(t), 12 + 4.2 * math.sin(t)), (12 + 8.5 * math.cos(t), 12 + 8.5 * math.sin(t))))
    return out


def ripple():
    # a drop's rings spreading on water round a dot
    return [dot((12, 12), 1.8), ring((12, 12), 5.0), ring((12, 12), 8.6)]


def twirl():
    # a spiral winding out from the middle
    pts = []
    for k in range(37):
        t = k / 36
        a = math.radians(-90 + t * 600)
        r = 1.0 + 8.0 * t
        pts.append((12 + r * math.cos(a), 12 + r * math.sin(a)))
    return line(pts)


def wave():
    # three wavy lines across
    out = []
    for y in (6.5, 12, 17.5):
        out += line([(3.5 + 17 * k / 24, y + 2.0 * math.sin(k / 24 * 2 * math.pi * 1.5)) for k in range(25)])
    return out


def zig_zag():
    # two zigzag lines across
    out = []
    for y in (8, 16):
        out += line([(3.5 + 17 * k / 6, y + (-2.2 if k % 2 else 2.2)) for k in range(7)])
    return out


def mosaic():
    # a square of tiles with gaps, some solid, some open
    out = []
    solid = {(0, 0), (2, 0), (1, 1), (0, 2), (2, 2)}
    for i in range(3):
        for j in range(3):
            x, y = 3.5 + i * 6, 3.5 + j * 6
            out += [box(x, y, x + 5, y + 5, 0.6)] if (i, j) in solid else frame(x + 0.5, y + 0.5, x + 4.5, y + 4.5)
    return out


def perlin_noise():
    # dots of many sizes scattered like cloud
    spots = [(5.0, 5.5, 1.8), (11.0, 4.5, 1.0), (17.5, 6.0, 2.4), (7.5, 11.0, 2.6), (14.0, 11.5, 1.2),
             (19.5, 13.0, 1.0), (4.5, 17.0, 1.0), (10.5, 18.0, 1.6), (16.5, 18.5, 2.3)]
    return [dot((x, y), r) for x, y, r in spots]


def peak(c, hw, h):
    return [(c[0], c[1] - h), (c[0] + hw, c[1]), (c[0] - hw, c[1])]


def sharpen():
    # a solid peak with a sharp point
    return [poly(peak((12, 20), 7.5, 16.5))]


def sharpen_more():
    # two sharp peaks, a gap between them
    back = peak((8, 20), 5.5, 13.0)
    front = peak((15.5, 20), 6.0, 16.5)
    return [poly(back)] + cut(poly(front, GAP)) + [poly(front)]


def unsharp_mask():
    # a solid peak inside a larger outline of itself (its edges made stronger)
    return line(peak((12, 20.8), 9.0, 18.5), W, True) + [poly(peak((12, 17.6), 4.5, 9.4))]


def scale_rotate():
    out = frame(5, 5, 19, 19)
    for x, y in ((5, 5), (19, 5), (5, 19), (19, 19), (12, 5), (12, 19), (5, 12), (19, 12)):
        out.append(dot((x, y), 1.6))
    return out


def cog(c, r, n_teeth=6, w=None):
    """A cog: a ring (w each side, by default a sixth of r) with square teeth reaching to r."""
    out = [ring(c, r * 0.62, r * 0.16 if w is None else w)]
    for k in range(n_teeth):
        t = math.radians(k * 360 / n_teeth + (180 / n_teeth if n_teeth == 8 else 0))
        u, n = (math.cos(t), math.sin(t)), (-math.sin(t), math.cos(t))
        h = r * (0.17 if n_teeth <= 6 else 0.13)
        a0, a1 = r * 0.6, r
        out.append(poly([(c[0] + u[0] * a0 + n[0] * h, c[1] + u[1] * a0 + n[1] * h),
                         (c[0] + u[0] * a1 + n[0] * h * 0.8, c[1] + u[1] * a1 + n[1] * h * 0.8),
                         (c[0] + u[0] * a1 - n[0] * h * 0.8, c[1] + u[1] * a1 - n[1] * h * 0.8),
                         (c[0] + u[0] * a0 - n[0] * h, c[1] + u[1] * a0 - n[1] * h)], r * 0.05))
    return out


def launcher_settings():
    # a dashed frame (the launcher's selection) and a cog over its lower right corner
    # (the dashes the cog would cover left out whole, so no stub of one shows beside it)
    c = (16.5, 16.5)
    near = lambda q: min(math.dist(c, (q['p'][0], q['p'][1])), math.dist(c, (q['p'][2], q['p'][3])))
    return [q for q in dashed_rect(3, 3.5, 14.5, 13, 2) if near(q) > 7.2] + cog(c, 5.5)


# The app's logo, measured at 150 % on the companion button (the command bar's): a rounded square
# 27 px across in a 1.5 px line, its corners about 3 px round outside, the mark in it 1.5 px in from
# the line at its sides. Ours as measured, in units: the frame 18 across (as far as the command bar's
# icons reach) in the bar's 1-unit line, its corners 2.1 round outside; in it the app icon's bear in
# the same line, a margin of 1.04 from the frame's line at its sides (13.92 across, centred).
LOGO_FRAME = 18.0
LOGO_ROUND = 2.1
LOGO_MARGIN = 1.04


def _outline_area(pts):
    """The shoelace area: more than 0 for an outline running clockwise on the screen (y down)."""
    return 0.5 * sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(pts, pts[1:] + pts[:1]))


def _outline_length(pts):
    return sum(math.dist(a, b) for a, b in zip(pts, pts[1:] + pts[:1]))


def _outline_moved(pts, d):
    """A closed outline (smooth, its points close together) moved d out from its inside, or in
    where d is less than 0: each point along its corner's normal."""
    s = 1.0 if _outline_area(pts) > 0 else -1.0
    out = []
    for a, b, c in zip(pts[-1:] + pts[:-1], pts, pts[1:] + pts[:1]):
        nx = ny = 0.0
        for p, q in ((a, b), (b, c)):
            n = math.dist(p, q) or 1.0
            nx, ny = nx + s * (q[1] - p[1]) / n, ny - s * (q[0] - p[0]) / n
        n = math.hypot(nx, ny) or 1.0
        out.append((b[0] + d * nx / n, b[1] + d * ny / n))
    return out


def _thinned(pts, tol):
    """A polyline with the points it can lose while staying within tol of them left out."""
    if len(pts) < 3:
        return list(pts)
    (ax, ay), (bx, by) = pts[0], pts[-1]
    n = math.hypot(bx - ax, by - ay)
    far, k = -1.0, 0
    for i in range(1, len(pts) - 1):
        x, y = pts[i]
        d = abs((bx - ax) * (ay - y) - (by - ay) * (ax - x)) / n if n else math.hypot(x - ax, y - ay)
        if d > far:
            far, k = d, i
    if far <= tol:
        return [pts[0], pts[-1]]
    return _thinned(pts[:k + 1], tol)[:-1] + _thinned(pts[k:], tol)


def _outline_thinned(pts, tol):
    far = max(range(len(pts)), key=lambda i: math.dist(pts[0], pts[i]))
    return _thinned(pts[:far + 1], tol)[:-1] + _thinned(pts[far:] + pts[:1], tol)[:-1]


def _app_icon_outlines(clip, step=4.0):
    """The outlines of the clip path `clip` of the app icon's master, as points about `step` of its
    units apart."""
    with open(APP_ICON, encoding='utf-8') as fh:
        text = fh.read()
    d = re.search(r'<clipPath id="%s">\s*<path d="([^"]*)"' % clip, text).group(1)
    out = []
    for segs, _ in _path_segments(d):
        pts = [segs[0][1]]
        for seg in segs:
            pts += _seg_points(seg, step)[1:]
        out.append(pts[:-1] if math.dist(pts[0], pts[-1]) < 1e-6 else pts)
    return out


def app_logo():
    # the app icon's bear (assets/icons/app/craftstudiopaint.svg, read as drawn) in a rounded
    # frame: the head's outline with its ears, the snout's two cheeks curling up at the top and the
    # nose over them; its lines made the command bar's weight, each outline moved out (or in) by as
    # much, and placed in the middle of the frame
    head, hole = _app_icon_outlines('clip-head')
    snout, = _app_icon_outlines('clip-face')
    # the head's line is as wide all round: the ring's area over its middle's length
    ring = abs(_outline_area(head)) - abs(_outline_area(hole))
    band = ring / ((_outline_length(head) + _outline_length(hole)) / 2)
    xs, ys = [x for x, _ in head], [y for _, y in head]
    weight = 2 * T
    k = (LOGO_FRAME - 2 * weight - 2 * LOGO_MARGIN - weight) / (max(xs) - min(xs) - band)
    grow = (weight / k - band) / 2
    cx, cy = (max(xs) + min(xs)) / 2, (max(ys) + min(ys)) / 2

    def placed(pts, d):
        edge = _outline_moved(pts, d)
        return _outline_thinned([(12 + (x - cx) * k, 12 + (y - cy) * k) for x, y in edge], 0.01)

    bear = [poly(placed(head, grow))] + cut(poly(placed(hole, -grow))) + [poly(placed(snout, grow))]
    a, b = 12 - LOGO_FRAME / 2 + T, 12 + LOGO_FRAME / 2 - T
    return bear + rounded_frame(a, a, b, b, LOGO_ROUND - T, T)


def hide_palettes():
    # a rounded square with a two-way arrow across it from corner to corner (every palette folded
    # away, the canvas given the room)
    out = line([(5.5, 4.5), (18.5, 4.5), (19.5, 5.5), (19.5, 18.5), (18.5, 19.5), (5.5, 19.5), (4.5, 18.5), (4.5, 5.5)], W, True)
    out += [cap((8.5, 15.5), (15.5, 8.5))]
    out += [cap((8, 16), (8, 12)), cap((8, 16), (12, 16)), cap((16, 8), (12, 8)), cap((16, 8), (16, 12))]
    return out


def more_chevron():
    # a wide, shallow chevron down (the command bar's buttons that didn't fit, listed under it)
    return [cap((4.9, 8.7), (12, 15.3), 0.9), cap((12, 15.3), (19.1, 8.7), 0.9)]


def phone():
    # a handset: a tall rounded outline, a speaker line at its top and a grid of keys
    out = frame(7.0, 3.2, 17.0, 20.8, 0.8) + [cap((10.6, 5.7), (13.4, 5.7), 0.6)]
    for row in range(4):
        for col in range(3):
            out.append(dot((9.5 + 2.5 * col, 9.0 + 2.6 * row), 0.75))
    return out


def bar_settings():
    # a window with a wrench over its lower right corner (the command bar's own settings)
    out = frame(3.5, 4, 17, 15.5) + [cap((3.5, 7.2), (17, 7.2))]
    key = moved(scaled(wrench(), 0.62), 3.6, 3.6)
    gap = [dict(q, r=q['r'] + 1.2) for q in key if not q.get('cut') and q['k'] in ('cap', 'ring')]
    head = [q for q in key if q['k'] == 'ring'][0]['p']
    return out + cut(gap + [dot((head[0], head[1]), head[2])]) + key


def tab_sub_view():
    # a framed picture: a sun and a hill (a reference picture beside the canvas)
    return frame(3, 5, 21, 19, 0.8) + [dot((8.5, 9.5), 1.6), poly([(5, 17), (10, 12), (13, 15), (16, 11.5), (19.5, 17)], 0.4)]


def material_folder():
    # a folder's outline: what each material palette holds
    return folder(3, 4.5, 21, 20)


def material_pattern():
    # a folder holding a tile of a pattern: four small diamonds
    out = material_folder()
    for cx, cy in ((9.5, 10.5), (14.5, 10.5), (9.5, 15.5), (14.5, 15.5)):
        out.append(poly([(cx, cy - 1.7), (cx + 1.7, cy), (cx, cy + 1.7), (cx - 1.7, cy)]))
    return out


def material_body():
    # a folder holding a standing figure: a head, a body and legs apart
    r = 0.6
    return material_folder() + [dot((12, 9.4), 1.4), cap((12, 11.2), (12, 14.6), r), cap((9, 12.3), (15, 12.3), r),
                                cap((12, 14.6), (10.2, 17.6), r), cap((12, 14.6), (13.8, 17.6), r)]


def material_head():
    # a folder holding a head and shoulders
    return material_folder() + [ring((12, 11.6), 2.5, 0.6), arc((12, 20.4), 4.6, 205, 335, 0.6)]


def material_pose():
    # a folder holding a figure with an arm raised
    r = 0.6
    return material_folder() + [dot((11.4, 9.4), 1.3), cap((11.4, 11.1), (11.4, 14.6), r),
                                cap((11.4, 12.2), (8.8, 13.8), r), cap((11.4, 12.2), (14.8, 9.4), r),
                                cap((11.4, 14.6), (9.6, 17.6), r), cap((11.4, 14.6), (13.6, 17.4), r)]


def timeline():
    # a strip of frames with keys: a frame, the current frame's line, two frames' lines and two keys
    out = line([(4, 4.5), (20, 4.5), (20, 19.5), (4, 19.5)], W, True)
    out += [cap((8, 5), (8, 19), 0.75), cap((11.5, 5), (11.5, 19), 0.35), cap((16.5, 5), (16.5, 19), 0.35)]
    for cy in (9.6, 14.4):
        out.append(poly([(14, cy - 1.9), (15.9, cy), (14, cy + 1.9), (12.1, cy)]))
    return out


# the colour settings dialog's ways of picking (outlines in the tool icons' line; our own glyphs
# for: a square and its bar, a ring round a square, a disc, a grid of tiles, a strip of tiles)

def pick_square():
    return frame(5, 5, 19, 19, T) + [ring((8.6, 8.6), 1.3, T)]


def pick_wheel():
    return [ring((12, 12), 8, T)] + frame(8.2, 8.2, 15.8, 15.8, T) + [ring((7.4, 7.4), 1.1, T)]


def pick_wheel_hls():
    # the ring round a triangle pointing right (the hue circle list's HLS)
    a, b, c = (8.6, 7.0), (8.6, 17.0), (17.2, 12.0)
    return [ring((12, 12), 8, T), cap(a, b, T), cap(b, c, T), cap(c, a, T)]


def pick_disc():
    return [ring((12, 12), 8, T), ring((9.6, 9.0), 1.3, T)]


def pick_grid():
    out = frame(4.5, 4.5, 19.5, 19.5, T)
    for k in (9.5, 14.5):
        out += [cap((k, 4.5), (k, 19.5), T), cap((4.5, k), (19.5, k), T)]
    return out + [box(10.6, 10.6, 13.4, 13.4)]


def pick_strip():
    out = frame(4.5, 5.5, 19.5, 18.5, T)
    for k in (9.5, 14.5):
        out.append(cap((k, 5.5), (k, 18.5), T))
    return out + [box(5.6, 10.8, 8.4, 13.2), box(15.6, 10.8, 18.4, 13.2)]


def unlocked():
    return [box(5, 11, 19, 20, 1.2), arc((12, 11), 4.2, 180, 300)] + cut(dot((12, 15.5), 1.4))


def colour_main():
    return [box(3, 3, 15, 15, 0.5)] + cut(box(12, 12, 22, 22)) + frame(13, 13, 20.5, 20.5, 0.6)


def colour_sub():
    return frame(3.5, 3.5, 14.5, 14.5, 0.6) + cut(box(9, 9, 22, 22)) + [box(10, 10, 21, 21, 0.5)]


def colour_own():
    return [box(4, 4, 20, 20, 0.8)]

def wrench():
    return [cap((5.5, 18.5), (13.2, 10.8), 1.5), ring((16, 8), 4.3, 1.4)] + cut(poly([(16, 8), (23, 1), (23, 8.5)]))


def wrench_light():
    """The wrench in a palette's small buttons, its head at the upper left (Lucide: wrench, mirrored)."""
    return mirrored(vendored('lucide', 'wrench', r=W, fit=17.0))


def download_tray():
    # an arrow with an open head down into a round-cornered box through a gap in its top (measured on
    # the desktop: the box about 16.3 units wide and 15 tall, the arrow's head a V 2 units under its
    # middle, lines about 1.3 units)
    return [cap((12, 3.6), (12, 15.0), F), cap((8.9, 11.4), (12, 15.0), F), cap((15.1, 11.4), (12, 15.0), F)] + \
        rounded_frame(4.5, 6.0, 19.5, 19.7, 2.1, F, (9.7, 14.3))


# the tablet's tool group foot: its own copies of the three pictures, in lines about 2.5 px wide at
# the foot's size (1.27 units; measured: heavier than the command bar's, lighter than our standard),
# their ink as wide and as tall as measured (about 33 to 35 px of the 47 px the foot draws a picture)
F = 0.635


def foot_download():
    # an arrow with an open head down into a round-cornered box through a gap in its top
    return [cap((12, 5.0), (12, 14.8), F), cap((9.0, 11.85), (12, 14.8), F), cap((15.0, 11.85), (12, 14.8), F)] + \
        rounded_frame(4.33, 6.29, 19.67, 20.13, 1.6, F, (8.83, 15.17))


def foot_duplicate():
    # two round-cornered boxes, the back one hidden behind the front one, a plus in the front one
    return (rounded_frame(3.75, 3.75, 15.95, 16.2, 1.6, F) + cut([box(7.9 - F, 7.6 - F, 19.9 + F, 20.2 + F, 1.6 + F)])
            + rounded_frame(7.9, 7.6, 19.9, 20.2, 1.6, F) + plus_at((13.9, 13.9), 3.05, F))


def foot_bin():
    # a handle over a lid over a straight body round at its foot, three thinner lines down it
    handle = [cap((8.83, 4.42), (8.83, 6.29), F), cap((15.17, 4.42), (15.17, 6.29), F), cap((9.43, 3.82), (14.57, 3.82), F),
              arc((9.43, 4.42), 0.6, 180, 270, F), arc((14.57, 4.42), 0.6, 270, 360, F)]
    body = [cap((6.29, 6.29), (6.29, 18.13), F), cap((17.71, 6.29), (17.71, 18.13), F), cap((8.29, 20.13), (15.71, 20.13), F),
            arc((8.29, 18.13), 2.0, 90, 180, F), arc((15.71, 18.13), 2.0, 0, 90, F)]
    return handle + [cap((5.02, 6.29), (18.98, 6.29), F)] + body + \
        [cap((x, 8.52), (x, 17.66), 0.33) for x in (8.95, 12.0, 15.05)]


def select_check():
    # a ticked box with a solid one stacked behind it, down to the right, cut away a unit round the
    # front box (the tablet's measures: the front box 28 px of a 35 px picture, the gap 2 px)
    return ([box(8.4, 8.4, 21.3, 21.3, 2.5)] + cut([box(2.2, 2.2, 18.7, 18.7, 1.8)]) + frame(4, 4, 16.9, 16.9)
            + [cap((7.2, 10.8), (9.6, 13.3), 0.9), cap((9.6, 13.3), (14.1, 8.0), 0.9)])


def colour_add():
    # a drop of colour (Tabler: droplet-plus's drop, a little wider than drawn there), a disc at its
    # lower right dimmed to the measured share of the ink, with a gap round it and a plus cut out of it
    c = (20.25, 19.05)
    drop_ = stretched(vendored('tabler', 'droplet-plus', r=0.625, skip=(2, 3)), 0.95, 0.9)
    disc = [dim(arc_pts(c, 4.2, 0, 360, 32)[:-1], 0.79, 0.25)]
    return fitted(drop_ + cut(dot(c, 4.75)) + disc + cut(plus_at(c, 2.55, 0.6)), 17.5)


def colour_replace():
    # a colour put in another's place: an arrow in from the upper left, turning down into an open box
    # through a gap in its top
    box_ = rounded_frame(5.2, 8.6, 19.4, 20.6, 2.0, F, (9.9, 16.1))
    bend = (10.6, 7.2)
    arrow = [cap((3.4, 4.6), (bend[0], 4.6), F), arc(bend, 2.6, 270, 360, F), cap((bend[0] + 2.6, bend[1]), (bend[0] + 2.6, 13.6), F),
             arrowhead((bend[0] + 2.6, 15.9), (0, 1), 3.2, 0.7)]
    return box_ + arrow


def frame_panels():
    # a page of three panels: a wide one on top, two side by side under it
    return frame(3.5, 3.5, 20.5, 10) + frame(3.5, 13, 10.5, 20.5) + frame(13.5, 13, 20.5, 20.5)


def frame_divide():
    # a panel cut in two by a slanted gap
    return line([(3.5, 3.5), (20.5, 3.5), (20.5, 8.5), (3.5, 12.5)], W, True) +         line([(3.5, 16), (20.5, 12), (20.5, 20.5), (3.5, 20.5)], W, True)


def balloon_tail():
    # a balloon's outline and its tail, solid, running down from it to a point
    tail = [(7.5, 11.5), (12.5, 11.5), (5.5, 20.5)]
    return rounded_frame(3.5, 3.5, 20.5, 13.5, 5.0) + cut([poly(tail, GAP)]) + [poly(tail, 0.3)]


def thought_tail():
    # three shrinking bubbles in a row, down to the right
    return [ring((7, 6.5), 3.2), ring((13, 12.5), 2.3), ring((18, 17.5), 1.4)]


def focus_lines():
    # lines along rays toward a clear middle, from the edges
    out = []
    for a in range(0, 360, 30):
        t = math.radians(a + 15)
        d = (math.cos(t), math.sin(t))
        out.append(cap((12 + 5.0 * d[0], 12 + 5.0 * d[1]), (12 + 10.5 * d[0], 12 + 10.5 * d[1]), 0.7))
    return out


def speed_lines():
    # level streaks, each heavy at its right end and drawn out to a point at its left, staggered
    out = []
    for x0, x1, y in ((4.0, 17.5, 5.0), (8.0, 20.5, 9.5), (3.5, 15.5, 14.0), (9.0, 20.0, 18.5)):
        out.append(poly([(x0, y), (x1, y - 1.0), (x1, y + 1.0)], 0.2))
    return out


def flash():
    # a star of long thin spikes round a point
    pts = []
    for i in range(16):
        t = math.radians(i * 22.5 - 90)
        r = 10.0 if i % 2 == 0 else 3.2
        pts.append((12 + r * math.cos(t), 12 + r * math.sin(t)))
    return [poly(pts)]


def image_material():
    # a picture (a hill under a sun) in a frame with a corner turned
    return frame(3.5, 4.5, 20.5, 19.5) + [poly([(5.5, 17.5), (10.5, 10.5), (14, 14.5), (16, 12.5), (18.5, 17.5)]), dot((16, 8.5), 1.6)]


def justify_lines(last):
    # four lines filling the width, the last one short at the left, middle or right (or full)
    out = [cap((4, y), (20, y), 0.7) for y in (5, 9.5, 14)]
    span = {'left': (4, 13), 'centre': (8, 16), 'right': (11, 20), 'all': (4, 20)}[last]
    out.append(cap((span[0], 18.5), (span[1], 18.5), 0.7))
    return out


def image_list():
    # a picture list: three by three dots
    return [dot((x, y), 1.8) for y in (6, 12, 18) for x in (6, 12, 18)]


def figure_rect():
    return frame(4, 6, 20, 18)


def figure_ellipse():
    return [ring((12, 12), 8)]


def figure_polygon():
    pts = [(12 + 8.5 * math.cos(math.radians(a - 90)), 12 + 8.5 * math.sin(math.radians(a - 90))) for a in range(0, 360, 60)]
    return line(pts, W, True)


def correction():
    # a sun, half its disc solid (a correction: light and dark)
    out = [dot((12, 12), 5.6)] + cut(poly([(3, 3), (21, 21), (3, 21)])) + [ring((12, 12), 5.6, 0.8)]
    for a in range(0, 360, 45):
        t = math.radians(a)
        out.append(cap((12 + 8.0 * math.cos(t), 12 + 8.0 * math.sin(t)), (12 + 9.4 * math.cos(t), 12 + 9.4 * math.sin(t)), 0.8))
    return out


# ---- the tool groups' own icons (a group of another tool shows its tool's icon) ----

def group_thick_paint():
    # a flat brush: a wide square tuft, solid at its working end, a ferrule with a crimp, a handle
    tuft = outline([(0, -3.4), (6.6, -3.4), (6.6, 3.4), (0, 3.4)]) + [box(0, -3.4, 2.6, 3.4, 0.3)]
    ferrule = outline([(6.6, -3.4), (10.6, -2.6), (10.6, 2.6), (6.6, 3.4)]) + [cap((8.6, -3.0), (8.6, 3.0), T)]
    handle = [cap((10.6, -1.6), (18.6, -1.1), T), cap((10.6, 1.6), (18.6, 1.1), T), arc((18.6, 0), 1.1, -90, 90, T)]
    return along(tuft + ferrule + handle, (4.6, 19.4))


def group_background():
    # blades of grass on the ground
    blades = [line([(4.5, 20.5), (5.2, 15), (3.6, 9.5)]), line([(9.2, 20.5), (9.6, 12.5), (8.2, 4.5)]),
              line([(14.2, 20.5), (14.2, 12), (16.2, 5.5)]), line([(18.8, 20.5), (18.4, 15.5), (20.6, 10.5)])]
    return blades + [cap((3, 20.5), (21, 20.5))]


def group_hatching():
    # a diamond crossed by lines along its sides
    out = line([(12, 3), (21, 12), (12, 21), (3, 12)], W, True)
    for a, b in (((15, 6), (6, 15)), ((18, 9), (9, 18)), ((9, 6), (18, 15)), ((6, 9), (15, 18))):
        out.append(cap(a, b, 0.6))
    return out


def group_ruled_line():
    # four ruled lines
    return [cap((3.5, y), (20.5, y), 0.6) for y in (5, 10, 15, 20)]

# the expression colour pictures, each in layers of one colour that the core tints (Color red, green
# and blue; Gray dark and light; Monochrome light); 18 units across for the tablet's 35 px
EXPRESSION_DISC = 5.6
EXPRESSION_DISCS = [(12.0, 8.085), (7.57, 15.915), (16.43, 15.915)]


def expression_disc(k):
    # three discs in a triangle, chained: each cut a knockout round the ones drawn over it
    out = [dot(EXPRESSION_DISCS[k], EXPRESSION_DISC)]
    for c in EXPRESSION_DISCS[k + 1:]:
        out += cut(dot(c, EXPRESSION_DISC + GAP))
    return out


def expression_grey_light():
    # a thin ring round a disc split down its middle by a knockout: the ring and the right half
    return [dot((12, 12), 6.8)] + cut(box(2, 2, 12 + GAP / 2, 22)) + [ring((12, 12), 8.5, T)]


def expression_grey_dark():
    # the disc's left half
    return [dot((12, 12), 6.8)] + cut(box(12 - GAP / 2, 2, 22, 22))


def expression_mono():
    # a thin square frame round a solid half, cut on the diagonal from its lower left to its upper right
    return frame(3.5, 3.5, 20.5, 20.5, T) + [poly([(18.8, 5.2), (18.8, 18.8), (5.2, 18.8)])]


# ---- the menus' other lines: Edit > Transform's own, New Correction Layer, File, Window and Help ----

def scale_only():
    # a small frame in a bigger one's corner marks, an arrow from its corner out to the big one's
    marks = line([(3.5, 7.0), (3.5, 3.5), (7.0, 3.5)]) + line([(17.0, 20.5), (20.5, 20.5), (20.5, 17.0)])
    return frame(3.5, 11.0, 13.0, 20.5) + marks + [cap((13.0, 11.0), (18.2, 5.8)), arrowhead((20.5, 3.5), (0.7071, -0.7071), 2.8)]


def rotate_only():
    # a square turned a little and an arrow turning round it
    return turned(frame(7.5, 7.5, 16.5, 16.5), 20) + arc_arrow((12, 12), 9.6, 200, 320, W, 2.8)


def distort():
    # an uneven four-sided shape, one corner held and pulled out by an arrow
    pts = [(3.5, 4.5), (17.0, 3.5), (12.0, 12.5), (3.5, 19.0)]
    return line(pts, W, True) + [dot((12.0, 12.5), 1.6), cap((14.0, 14.5), (18.4, 18.9)),
                                 arrowhead((20.5, 21.0), (0.7071, 0.7071), 2.8)]


def skew():
    # a slanted frame (a square's top slid along) and an arrow over it along its top
    return line([(9.0, 9.0), (20.5, 9.0), (15.0, 20.5), (3.5, 20.5)], W, True) + [
        cap((9.0, 4.0), (18.0, 4.0)), arrowhead((20.8, 4.0), (1, 0), 2.6)]


def perspective():
    # a floor going away: a frame narrow at its top, its middle lines meeting far off
    out = line([(8.0, 4.0), (16.0, 4.0), (21.0, 20.0), (3.0, 20.0)], W, True)
    return out + [cap((12.0, 4.0), (12.0, 20.0)), cap((5.6, 11.5), (18.4, 11.5)), dot((8.0, 4.0), 1.5), dot((16.0, 4.0), 1.5)]


def mesh():
    # a frame and a net of bent lines across it, points where they cross
    rows = [line([(3.5, 9.0), (8.5, 7.5), (14.5, 10.0), (20.5, 8.5)]), line([(3.5, 15.0), (9.5, 16.5), (15.0, 14.0), (20.5, 15.5)])]
    cols = [line([(9.0, 3.5), (7.8, 8.0), (10.0, 15.8), (8.5, 20.5)]), line([(15.0, 3.5), (14.6, 9.8), (16.2, 14.6), (15.0, 20.5)])]
    return frame(3.5, 3.5, 20.5, 20.5) + rows + cols


def puppet_warp():
    # a bent strip held by three pins (solid dots in gaps of their own) along its middle
    mid = [(3.6 + 16.8 * t, 15.8 - 8.6 * t + 3.4 * math.sin(math.pi * t * 2)) for t in [k / 24 for k in range(25)]]
    def off(d):
        out = []
        for i, q in enumerate(mid):
            a, b = mid[max(i - 1, 0)], mid[min(i + 1, len(mid) - 1)]
            n = math.hypot(b[0] - a[0], b[1] - a[1])
            out.append((q[0] - (b[1] - a[1]) / n * d, q[1] + (b[0] - a[0]) / n * d))
        return out
    edge = off(-2.6) + off(2.6)[::-1]
    pins = [mid[2], mid[12], mid[22]]
    return line(edge, W, True) + cut([dot(q, 2.4) for q in pins]) + [dot(q, 1.5) for q in pins]


def badged(fn, s=0.74):
    """A New ... line: its kind's own picture made smaller at the upper left, a plus at the lower
    right with a gap round it, the picture's lines keeping their weight."""
    def drawn():
        own = scaled(flat(fn()), s, (2.4, 2.4))
        own = [dict(q, r=W) if q['k'] in ('cap', 'ring', 'arc') and abs(q['r'] - W * s) < 1e-6 else
               dict(q, r=T) if q['k'] in ('cap', 'ring', 'arc') and abs(q['r'] - T * s) < 1e-6 else q for q in own]
        # the picture's corner cleared square round the plus (a round gap left specks of it)
        c, k = (18.3, 18.3), 3.0
        return own + cut([box(c[0] - k - 1.4, c[1] - k - 1.4, 24.0, 24.0)]) + plus_at(c, k)
    return drawn


def new_correction(fn):
    """A New Correction Layer line: its correction's picture smaller at the upper left, a plus at the
    lower right."""
    return badged(fn)


def export_sheet(mark):
    """A file written out: a page with the format's mark, an arrow leaving it at the lower right
    through the page's corner, cut away round it (no stub of the corner left under the arrow)."""
    return sheet(3.5, 3.0, 16.0, 20.5) + cut([box(11.3, 15.2, 23.5, 23.5)]) + flat(mark) + [
        cap((11.0, 17.6), (18.8, 17.6)), arrowhead((21.5, 17.6), (1, 0), 2.8)]


def export_craft():
    # our project file: a brush stroke swept across the page
    return export_sheet([line([(6.0, 13.0), (7.8, 8.5), (9.8, 11.0), (12.2, 6.5)])])


def export_clip():
    # a paper clip on the page
    return export_sheet([line([(7.0, 14.0), (7.0, 6.5), (11.5, 6.5), (11.5, 12.5), (9.25, 12.5), (9.25, 9.0)])])


def export_bmp():
    # four pixels in a square
    return export_sheet([box(6.0 + 3.2 * i, 6.5 + 3.2 * j, 8.6 + 3.2 * i, 9.1 + 3.2 * j) for i in range(2) for j in range(2)])


def export_jpeg():
    # a photo: hills under a sun
    return export_sheet([poly([(5.5, 13.5), (8.8, 9.0), (10.6, 11.2), (11.8, 10.0), (13.8, 13.5)]), dot((7.4, 6.8), 1.3)])


def export_png():
    # a see-through checker
    return export_sheet([box(5.5 + 2.4 * i, 5.5 + 2.4 * j, 7.9 + 2.4 * i, 7.9 + 2.4 * j) for i in range(3) for j in range(3) if (i + j) % 2 == 0])


def export_tiff():
    # two pages, one behind the other
    return export_sheet(frame(7.5, 8.5, 13.0, 14.0, T) + line([(6.0, 12.5), (6.0, 6.0), (11.5, 6.0)], T))


def export_tga():
    # a solid square with a round hole (its clear part)
    return export_sheet([box(5.8, 5.8, 13.2, 13.2)] + cut([dot((9.5, 9.5), 2.2)]))


def export_webp():
    # a globe
    return export_sheet([ring((9.5, 9.5), 3.8, T), cap((5.7, 9.5), (13.3, 9.5), T), cap((9.5, 5.7), (9.5, 13.3), T)])


def export_psd():
    # three layers stacked
    return export_sheet([line(layer_sheet((9.5, y), 3.9, 1.8), T, True) for y in (7.0, 10.0, 13.0)])


def export_psb():
    # two big layers stacked, solid
    return export_sheet([poly(layer_sheet((9.5, 8.2), 4.4, 2.2), 0.3)] + cut([poly(layer_sheet((9.5, 11.8), 5.6, 3.0))]) +
                        [poly(layer_sheet((9.5, 12.2), 4.4, 2.2), 0.3)])


def export_pdf():
    # lines of print
    return export_sheet([cap((6.0, y), (x, y), T) for y, x in ((7.0, 12.0), (10.0, 13.0), (13.0, 9.5))])


def batch_export():
    # pages one behind another, an arrow leaving them
    back = line([(5.5, 6.0), (15.5, 6.0), (15.5, 17.0)]) + line([(7.5, 3.5), (18.0, 3.5), (18.0, 14.5)])
    return frame(3.5, 8.5, 13.5, 20.5) + back + [cap((15.0, 19.5), (19.3, 19.5)), arrowhead((22.0, 19.5), (1, 0), 2.6)]


def new_from_clipboard():
    # a clipboard with a plus on it
    return frame(4.5, 5.5, 19.5, 21.0) + [box(8.5, 3.0, 15.5, 7.0, 0.6)] + plus_at((12, 14.0), 3.6)


def quit_app():
    # a door frame open on its right, an arrow going out through it
    door = line([(13.0, 7.0), (13.0, 3.5), (3.5, 3.5), (3.5, 20.5), (13.0, 20.5), (13.0, 17.0)])
    return door + [cap((8.0, 12.0), (18.6, 12.0)), arrowhead((21.4, 12.0), (1, 0), 2.8)]


def about():
    # a ring round a small i
    return [ring((12, 12), 8.6), dot((12, 7.9), 1.2), cap((12, 11.0), (12, 16.5))]


def share_log():
    # a list on a page and an arrow leaving it up to the right
    rows = [cap((6.5, y), (11.0, y)) for y in (10.0, 13.5, 17.0)]
    return frame(3.5, 6.5, 13.5, 20.5) + rows + [cap((15.0, 9.0), (18.5, 5.5)), arrowhead((20.5, 3.5), (0.7071, -0.7071), 2.8)]


def simple_mode():
    # a screen with one big round button in it (fewer controls)
    return rounded_frame(3.5, 3.5, 20.5, 20.5, 3.0) + [ring((12, 12), 4.2), dot((12, 12), 1.6)]


def reset_layout():
    # a window and an arrow turning back inside it
    return frame(3.5, 4.0, 20.5, 20.5) + [cap((3.5, 8.0), (20.5, 8.0))] + arc_arrow((12, 14.2), 3.6, 330, 120, W, 2.4)


def layout_desktop():
    # a monitor on its stand
    return frame(3.0, 4.0, 21.0, 16.0) + [cap((12, 16.0), (12, 19.5)), cap((7.5, 20.0), (16.5, 20.0))]


def layout_tablet():
    # a tablet held upright
    return rounded_frame(5.5, 3.0, 18.5, 21.0, 2.2) + [cap((10.0, 18.0), (14.0, 18.0))]


def command_bar():
    # a window with a band of buttons across its top
    return frame(3.0, 5.0, 21.0, 19.0) + [cap((3.0, 10.0), (21.0, 10.0))] + [dot((x, 7.5), 1.0) for x in (6.5, 9.8, 13.1)]


def advanced_settings():
    # three sliders, each with its knob
    return [cap((4.0, y), (20.0, y)) for y in (6.5, 12.0, 17.5)] + [dot((x, y), 2.0) for x, y in ((15.0, 6.5), (8.0, 12.0), (12.5, 17.5))]


def hide_title_bar():
    # a window, its top band dashed away above it, an arrow up
    dashes = [cap((x, 4.5), (x + 3.0, 4.5)) for x in (3.5, 10.5, 17.5)]
    return frame(3.5, 8.5, 20.5, 20.5) + dashes + [cap((12, 18.0), (12, 14.0)), arrowhead((12, 11.4), (0, -1), 2.6)]


def always_tabs():
    # a window with two tabs on its top, the first solid
    return frame(3.0, 9.0, 21.0, 20.5) + [box(3.0, 5.0, 10.5, 9.0, 0.4)] + line([(11.5, 9.0), (11.5, 5.0), (19.0, 5.0), (19.0, 9.0)])


def show_tools():
    # the tool palette: four buttons, one chosen
    return frame(4.0, 4.0, 11.0, 11.0) + [box(13.0, 4.0, 20.0, 11.0, 0.5)] + frame(4.0, 13.0, 11.0, 20.0) + frame(13.0, 13.0, 20.0, 20.0)


def show_tool_sliders():
    # the tool sliders: three bars, each filled part way
    out = []
    for y, x in ((4.0, 15.0), (10.25, 9.0), (16.5, 12.5)):
        out += frame(3.5, y, 20.5, y + 3.5) + [box(3.5, y, x, y + 3.5)]
    return out


def show_brush_size():
    # the brush size palette: three dots growing up the diagonal (taller than its tab's row)
    return [dot((5.5, 18.5), 1.6), dot((10.5, 13.0), 2.6), dot((16.8, 7.0), 3.9)]


# ---- the menus' other lines: View's, Edit's and Layer's last ones ----

def dashed_ring(c, r, n=8):
    return [arc(c, r, k * 360 / n + 9, (k + 1) * 360 / n - 9) for k in range(n)]


def dashed_poly(pts, n=2):
    out = []
    for a, b in zip(pts, pts[1:] + pts[:1]):
        for k in range(n):
            t0, t1 = (k + 0.2) / n, (k + 0.7) / n
            out.append(cap((a[0] + (b[0] - a[0]) * t0, a[1] + (b[1] - a[1]) * t0), (a[0] + (b[0] - a[0]) * t1, a[1] + (b[1] - a[1]) * t1)))
    return out


def lay(c, hw=7.0, hh=3.3):
    """A layer's outline seen from above."""
    return line(layer_sheet(c, hw, hh), W, True)


def closed_eye(c, hw=5.0):
    """A shut eye: its lid's curve and three lashes."""
    r = hw / math.sin(math.radians(55))
    o = (c[0], c[1] - r * math.cos(math.radians(55)))
    lashes = [cap((o[0] + r * math.cos(math.radians(a)), o[1] + r * math.sin(math.radians(a))),
                  (o[0] + (r + 2.2) * math.cos(math.radians(a)), o[1] + (r + 2.2) * math.sin(math.radians(a)))) for a in (60, 90, 120)]
    return [arc(o, r, 35, 145)] + lashes


def x_badge(c, s=2.4):
    return cut(dot(c, s + 1.8)) + [cap((c[0] - s, c[1] - s), (c[0] + s, c[1] + s)), cap((c[0] + s, c[1] - s), (c[0] - s, c[1] + s))]


def minus_badge(c, s=3.2):
    return cut(dot(c, s + 1.4)) + minus_at(c, s, W)


def corner_marks(x0=3.5, y0=3.5, x1=20.5, y1=20.5, m=4.0):
    """A transform's box: its four corners only."""
    return (line([(x0, y0 + m), (x0, y0), (x0 + m, y0)]) + line([(x1 - m, y0), (x1, y0), (x1, y0 + m)])
            + line([(x1, y1 - m), (x1, y1), (x1 - m, y1)]) + line([(x0 + m, y1), (x0, y1), (x0, y1 - m)]))


def launcher_bar():
    """A launcher: a short bar of three buttons under what it serves."""
    return frame(3.5, 16.5, 20.5, 21.0) + [cap((9.2, 16.5), (9.2, 21.0)), cap((14.8, 16.5), (14.8, 21.0))]


def zoom_200():
    # a lens over a square grown to twice its size: the small one solid in the big one's corner
    return [ring((10.0, 10.0), 6.5), cap((14.8, 14.8), (20.5, 20.5), 1.3)] + frame(6.6, 6.6, 13.2, 13.2) + [box(6.6, 9.9, 9.9, 13.2)]


def reset_display():
    # a lens with an arrow turning back round inside it (the view's zoom and turn put back)
    return [ring((10.0, 10.0), 6.5), cap((14.8, 14.8), (20.5, 20.5), 1.3)] + arc_arrow((10.0, 10.0), 3.3, 330, 80, W, 2.3)


def print_size():
    # a page over a ruler with its marks
    ticks = [cap((x, 18.5), (x, 20.0)) for x in (6.5, 9.5, 12.5, 15.5, 18.5)]
    return sheet(6.5, 3.0, 17.5, 15.5, 3.0) + frame(3.5, 18.0, 20.5, 21.5) + ticks


def scroll_bar():
    # a window with a bar down its right side, its thumb solid
    return frame(3.5, 3.5, 20.5, 20.5) + [cap((16.0, 3.5), (16.0, 20.5)), box(17.2, 7.0, 19.3, 12.5, 0.4)]


def selection_border():
    # a selection's dashed edge round an open eye
    eye_ = [arc((12.0, 15.6), 5.6, 225, 315), arc((12.0, 8.4), 5.6, 45, 135), dot((12.0, 12.0), 1.4)]
    return dashed_ring((12.0, 12.0), 8.5) + eye_


def selection_launcher():
    # a dashed selection over its launcher
    return dashed_rect(4.5, 3.5, 19.5, 13.5) + launcher_bar()


def text_launcher():
    # a letter over its launcher
    return scaled(letter_t(), 0.55, (12.0, 3.5)) + launcher_bar()


def grid_settings():
    # a grid with a slider along its foot and one up its side
    lines_ = [cap((7.2, 3.5), (7.2, 14.5)), cap((10.8, 3.5), (10.8, 14.5)), cap((3.5, 7.2), (14.5, 7.2)), cap((3.5, 10.8), (14.5, 10.8))]
    sliders = [cap((3.5, 19.0), (20.5, 19.0)), dot((14.0, 19.0), 1.8), cap((19.0, 3.5), (19.0, 15.0)), dot((19.0, 8.0), 1.8)]
    return frame(3.5, 3.5, 14.5, 14.5) + lines_ + sliders


def to_drawing_colour():
    # an outlined shape turned solid: a ring, an arrow round to a disc
    return [ring((7.0, 7.0), 4.0), dot((17.0, 17.0), 4.0), cap((12.5, 5.5), (18.0, 5.5)), cap((18.0, 5.5), (18.0, 8.6)),
            arrowhead((18.0, 11.2), (0, 1), 2.6)]


def brightness_to_opacity():
    # a square half solid, its other half a few see-through squares
    return frame(3.5, 3.5, 20.5, 20.5) + [poly([(3.5, 3.5), (3.5, 20.5), (20.5, 20.5)]), box(13.0, 4.5, 16.5, 8.0), box(16.5, 8.0, 19.5, 11.5)]


def transform_ok():
    # a transform's corners and a tick
    return corner_marks() + line([(7.5, 12.5), (10.8, 15.8), (16.8, 8.2)])


def transform_cancel():
    # a transform's corners and a cross
    return corner_marks() + [cap((8.5, 8.5), (15.5, 15.5)), cap((15.5, 8.5), (8.5, 15.5))]


def pick_screen_colour():
    # a screen on its stand, a crosshair picking on it
    aim = [ring((12.0, 10.0), 2.8), cap((12.0, 5.6), (12.0, 7.0)), cap((12.0, 13.0), (12.0, 14.4)), cap((7.6, 10.0), (9.0, 10.0)),
           cap((15.0, 10.0), (16.4, 10.0))]
    return frame(3.5, 4.0, 20.5, 16.0) + [cap((12.0, 16.0), (12.0, 19.5)), cap((8.0, 20.0), (16.0, 20.0))] + aim


def new_layer_of(mark):
    """A New Layer line: the kind's mark at the upper left, a plus at the lower right."""
    return badged(mark)


def new_gradient():
    # the Gradient tool's picture: a rounded square fading across
    return tool_gradient()


def new_fill():
    return [box(3.5, 3.5, 20.5, 20.5, 2.0)]


def new_tone():
    return rounded_frame(3.5, 3.5, 20.5, 20.5, 2.0) + [dot((x, y), 1.5) for x in (8.0, 12.0, 16.0) for y in (8.0, 12.0, 16.0)]


def new_text():
    return letter_t()


def new_frame_folder():
    return folder(3.0, 4.5, 21.0, 19.5) + [cap((11.0, 10.0), (11.0, 16.5)), cap((11.0, 13.0), (17.0, 13.0))]


def perspective_ruler():
    # a vanishing point on the horizon, lines running down from it, one across them
    rays = [cap((12.0, 4.5), (x, 20.5)) for x in (3.5, 12.0, 20.5)]
    return [cap((3.5, 4.5), (20.5, 4.5)), dot((12.0, 4.5), 1.6), cap((6.7, 15.0), (17.3, 15.0))] + rays


def group_layer():
    # a folder holding a layer
    return folder(3.0, 4.5, 21.0, 20.0) + lay((12.0, 14.5), 5.0, 2.4)


def ungroup_layer():
    # a layer rising out of a folder
    return (folder(3.0, 11.0, 21.0, 21.0) + lay((12.0, 4.6), 5.5, 2.4) + cut([cap((12.0, 11.0), (12.0, 15.5), 1.6)])
            + [cap((12.0, 18.5), (12.0, 12.4)), arrowhead((12.0, 9.6), (0, -1), 2.6)])


def delete_empty():
    # an empty layer (its outline only), crossed out
    return lay((10.5, 9.5), 7.5, 4.0) + x_badge((18.0, 18.0), 2.8)


def delete_hidden():
    # a hidden layer (a shut eye), crossed out
    return closed_eye((10.5, 6.6), 7.0) + x_badge((18.0, 18.0), 2.8)


def hide_drafts():
    # a shut eye over the draft layer's mark (a nib drawing a scribble)
    return closed_eye((12.0, 3.8), 6.6) + fitted(draft(), 11.0, (12.0, 16.0))


def mask_outside():
    # everything round the dashed selection covered
    return [box(3.5, 3.5, 20.5, 20.5, 1.0)] + cut(dot((12.0, 12.0), 6.2)) + dashed_ring((12.0, 12.0), 4.6, 6)


def mask_selection():
    # the dashed selection itself covered
    return frame(3.5, 3.5, 20.5, 20.5) + [dot((12.0, 12.0), 4.4)] + dashed_ring((12.0, 12.0), 6.4)


def edit_mask():
    # a mask's thumbnail and a pen on it
    pen = [cap((14.8, 19.2), (20.6, 13.4), 1.3), poly([(12.6, 21.4), (13.4, 18.2), (15.8, 20.6)], 0.2)]
    return frame(3.5, 3.5, 15.0, 15.0) + [dot((9.25, 9.25), 3.0)] + cut(cap((14.8, 19.2), (20.6, 13.4), 2.5)) + pen


def layer_name():
    # a layer and a typing cursor
    return lay((10.0, 14.0), 7.0, 3.3) + [cap((18.5, 4.0), (18.5, 16.0)), cap((16.5, 4.0), (20.5, 4.0)), cap((16.5, 16.0), (20.5, 16.0))]


def selection_from(badge):
    """A selection taken from a layer: a solid layer in a dashed edge, a badge saying how."""
    def drawn():
        if badge is None:
            return dashed_rect(3.5, 3.5, 20.5, 20.5, 2) + [poly(layer_sheet((12.0, 12.0), 5.5, 2.6))]
        return dashed_rect(3.5, 3.5, 17.0, 17.0, 2) + [poly(layer_sheet((10.25, 10.25), 4.5, 2.2))] + badge
    return drawn


def lines_tones():
    # a drawn line beside a tone's dots
    return line([(3.5, 18.5), (6.5, 8.0), (9.5, 14.0), (12.0, 5.0)]) + [dot((x, y), 1.1) for x in (15.5, 19.0) for y in (7.5, 12.0, 16.5)]


def merge_visible_new():
    # the visible layers merged into a new solid layer: the eye, the arrow and the layer, a plus
    return merged_into(open_eye((9.5, 5.8), 5.8), 9.5) + plus_at((19.2, 6.2), 2.6)


def layer_moved(up, far):
    """A layer and an arrow beside it (to the top or bottom: against a bar)."""
    def drawn():
        y = 15.0 if up else 9.0
        out = lay((9.5, y), 6.5, 3.1)
        a, tip = (19.0, 20.0), (19.0, 4.5) if not far else (19.0, 6.5)
        if not up:
            a, tip = (19.0, 4.0), (19.0, 19.5) if not far else (19.0, 17.5)
        d = (0, -1) if up else (0, 1)
        out += [cap(a, (tip[0], tip[1] - d[1] * 2.4)), arrowhead(tip, d, 2.8)]
        if far:
            yb = 3.5 if up else 20.5
            out.append(cap((15.5, yb), (21.5, yb)))
        return out
    return drawn


def pen_at(tip, n=7.0):
    """A pen up the diagonal, its nib on tip, a knockout round its barrel."""
    a, b = (tip[0] + 2.2, tip[1] - 2.2), (tip[0] + n, tip[1] - n)
    nib = poly([tip, (tip[0] + 0.8, tip[1] - 3.2), (tip[0] + 3.2, tip[1] - 0.8)], 0.2)
    return cut(cap(a, b, 2.5)) + [cap(a, b, 1.3), nib]


def outline_selection():
    # a pen tracing a dashed selection's edge with a solid line
    return dashed_rect(3.5, 3.5, 18.5, 18.5) + line([(10.5, 18.5), (3.5, 18.5), (3.5, 3.5), (18.5, 3.5)]) + pen_at((11.0, 18.5))


def vectors_selected(within):
    """Vector lines picked by a dashed selection: one lying in it, or one running out of it."""
    def drawn():
        if within:
            path = [(7.0, 16.5), (11.0, 8.5), (16.5, 13.0)]
            return dashed_rect(3.5, 3.5, 20.5, 20.5) + line(path) + [dot(p, 1.7) for p in path]
        path = [(6.5, 11.0), (12.5, 8.0), (20.5, 20.5)]
        return dashed_rect(3.5, 3.5, 15.0, 15.0) + line(path) + [dot(p, 1.7) for p in path]
    return drawn


def selection_layer(to_layer):
    """A selection kept as a layer (a dashed edge, an arrow down to a layer) or the other way."""
    def drawn():
        arrow = [cap((12.0, 9.5), (12.0, 12.0)), arrowhead((12.0, 14.6), (0, 1), 2.2)]
        if to_layer:
            return dashed_rect(5.0, 3.0, 19.0, 8.0, 2) + arrow + [poly(layer_sheet((12.0, 18.6), 6.5, 2.6))]
        return [poly(layer_sheet((12.0, 5.4), 6.5, 2.6))] + arrow + dashed_rect(5.0, 16.0, 19.0, 21.0, 2)
    return drawn


def canvas_turned(a0, a1):
    """A page turned on the canvas: a page with its corner folded, an arrow round over it."""
    def drawn():
        return sheet(8.5, 10.0, 15.5, 20.5, 2.6) + arc_arrow((12.0, 14.5), 8.0, a0, a1, W, 2.8)
    return drawn


def canvas_flipped(across):
    """A page flipped on the canvas: a page cut by a dashed fold, a two-headed arrow beside it."""
    def drawn():
        if across:
            fold = [cap((12.0, y), (12.0, y + 1.8)) for y in (8.0, 11.6, 15.2, 18.8)]
            return sheet(5.0, 9.0, 19.0, 20.5, 3.0) + fold + two_way((3.5, 4.0), (20.5, 4.0))
        fold = [cap((x, 12.0), (x + 1.8, 12.0)) for x in (2.4, 5.8, 9.2, 12.6)]
        return sheet(3.5, 5.0, 14.5, 19.0, 3.0) + fold + two_way((19.5, 3.5), (19.5, 20.5))
    return drawn


def canvas_properties():
    """Edit > Canvas Properties: a page with its corner folded, a cog over its lower right corner
    with a gap round it."""
    c = (16.4, 16.4)
    return sheet(3.5, 2.8, 16.0, 20.6, 3.2) + cut(dot(c, 6.7)) + cog(c, 5.4)


def divide_equally():
    # three panels of one width, a line of evenly spaced marks under them
    panels = []
    for x in (3.5, 9.5, 15.5):
        panels += frame(x, 3.5, x + 5.0, 15.0)
    return panels + [cap((3.5, 19.0), (20.5, 19.0))] + [cap((x, 17.2), (x, 20.8)) for x in (3.5, 9.17, 14.83, 20.5)]


def mask_on_off():
    # a mask over a switch, its knob on
    return frame(6.5, 3.0, 17.5, 12.5) + [dot((12.0, 7.75), 2.8)] + rounded_frame(5.0, 15.0, 19.0, 21.0, 3.0) + [dot((16.0, 18.0), 1.9)]


MASK_SHOWN = 0.45  # how much ink the masked area lays when it is shown (dimmed)


def show_mask_area():
    # the masked part shown: a frame dimmed round a clear disc
    return ([shaded([(3.5, 3.5), (20.5, 3.5), (20.5, 20.5), (3.5, 20.5)], alpha=(MASK_SHOWN, MASK_SHOWN))]
            + cut(dot((12.0, 12.0), 5.6)) + frame(3.5, 3.5, 20.5, 20.5) + [ring((12.0, 12.0), 4.4)])


def link(c, deg, half=2.6, r=2.2):
    """A chain's link: a stadium along deg."""
    t = math.radians(deg)
    u, n = (math.cos(t), math.sin(t)), (-math.sin(t), math.cos(t))
    a, b = (c[0] - u[0] * half, c[1] - u[1] * half), (c[0] + u[0] * half, c[1] + u[1] * half)
    sides = [cap((p[0] + n[0] * s * r, p[1] + n[1] * s * r), (q[0] + n[0] * s * r, q[1] + n[1] * s * r)) for s in (1, -1) for p, q in ((a, b),)]
    return sides + [arc(b, r, deg - 90, deg + 90), arc(a, r, deg + 90, deg + 270)]


def mask_link():
    # a mask and, off its lower right corner, a chain of two links (each cut clear of what it crosses)
    a, b = link((13.6, 17.6), -45, 2.2, 1.9), link((17.6, 13.6), -45, 2.2, 1.9)
    clear = lambda ls: cut([dict(q, r=q['r'] + 1.0) for q in ls])
    return frame(3.5, 3.5, 12.5, 12.5) + [dot((8.0, 8.0), 2.4)] + clear(a) + a + clear(b) + b


def show_layer():
    # an open eye over a layer
    eye_ = [arc((12.0, 13.6), 7.0, 230, 310), arc((12.0, 3.4), 7.0, 50, 130), dot((12.0, 8.5), 1.7)]
    return eye_ + lay((12.0, 16.5), 8.0, 3.8)


def palette_in_folder():
    # a folder showing its layer's colour: a solid swatch in it
    return folder(3.0, 4.5, 21.0, 20.0) + [box(8.5, 10.5, 15.5, 16.5, 0.6)]


def palette_on_canvas():
    # a canvas on an easel, a solid swatch on it
    legs = [cap((12.0, 15.0), (12.0, 21.0)), cap((8.0, 15.0), (5.5, 21.0)), cap((16.0, 15.0), (18.5, 21.0))]
    return frame(4.0, 3.5, 20.0, 15.0) + legs + [box(8.5, 6.5, 15.5, 12.0, 0.6)]


def intersect_badge(c, s=2.2):
    """The overlap's sign (an arch on two legs), a knockout round it."""
    return cut(dot(c, s + 2.0)) + [cap((c[0] - s, c[1] + s), (c[0] - s, c[1])), arc(c, s, 180, 360), cap((c[0] + s, c[1]), (c[0] + s, c[1] + s))]


def merge_selected():
    # the chosen layers (a stack of two, a tick beside them) merged down into one solid layer
    stack = lay((9.5, 5.2), 6.0, 2.6) + line([(3.5, 7.8), (9.5, 10.4), (15.5, 7.8)])
    return merged_into(stack, 9.5) + line([(16.4, 5.6), (18.2, 7.6), (21.4, 3.4)])


def modifier_keys():
    # a key with a shift arrow on it, a pointer pressing in front of its corner (what keys held make
    # of a press)
    key = rounded_frame(3, 3, 16.5, 16.5, 2.5)
    shift = line([(9.75, 5.6), (13.6, 9.6), (11.5, 9.6), (11.5, 13.2), (8.0, 13.2), (8.0, 9.6), (5.9, 9.6)], W, True)
    pointer = [(14.0, 12.5), (14.0, 20.8), (16.1, 18.8), (17.6, 21.9), (19.2, 21.1), (17.7, 18.1), (20.6, 17.9)]
    return key + shift + cut([poly(pointer, GAP)]) + [poly(pointer, 0.3)]


ICONS = [
    # the tool palette
    ('ToolPen', tool_pen), ('ToolPencil', tool_pencil), ('ToolBrush', tool_brush), ('ToolEraser', tool_eraser),
    ('ToolAirbrush', tool_airbrush), ('ToolDecoration', tool_decoration), ('ToolBlend', tool_blend),
    ('ToolLiquify', tool_liquify), ('ToolSelection', tool_selection), ('ToolAutoSelect', tool_auto_select),
    ('ToolFill', tool_fill), ('ToolGradient', tool_gradient), ('ToolOperation', tool_operation),
    ('ToolFigure', tool_figure), ('ToolText', tool_text), ('ToolBalloon', tool_balloon), ('ToolRuler', tool_ruler),
    ('ToolCorrectLine', tool_correct_line), ('ToolMove', tool_move), ('ToolEyedropper', tool_eyedropper),
    # the tool groups
    ('GroupThickPaint', group_thick_paint), ('GroupBackground', group_background),
    ('GroupHatching', group_hatching), ('GroupRuledLine', group_ruled_line),
    # the command bar
    ('Menu', menu), ('Touch', thin(touch)), ('New', thin(new_doc)), ('Open', thin(open_folder)), ('Save', thin(save)),
    ('Undo', thin(undo)), ('Redo', thin(redo)), ('Clear', thin(clear)), ('FlipHorizontal', thin(flip_h)),
    ('FlipVertical', thin(flip_v)),
    # small controls
    ('ChevronLeft', lambda: chevron((-1, 0))), ('ChevronRight', lambda: chevron((1, 0))),
    ('ChevronUp', lambda: chevron((0, -1))), ('ChevronDown', lambda: chevron((0, 1))),
    ('ChevronsLeft', lambda: chevrons((-1, 0))), ('ChevronsRight', lambda: chevrons((1, 0))),
    ('DockChevronLeft', lambda: dock_chevron((-1, 0))), ('DockChevronRight', lambda: dock_chevron((1, 0))),
    ('DockChevronsLeft', lambda: dock_chevrons((-1, 0))), ('DockChevronsRight', lambda: dock_chevrons((1, 0))),
    ('Grip', grip), ('Check', check), ('Close', close), ('Swap', swap), ('Question', thin(question)),
    # palette tabs
    ('TabToolGroup', tab_tool_group), ('TabToolSettings', tab_tool_settings), ('TabBrushSize', tab_brush_size),
    ('TabColourWheel', tab_colour_wheel), ('TabColourSlider', tab_colour_slider), ('TabColourSet', tab_colour_set),
    ('TabColourHistory', tab_colour_history), ('TabNavigator', tab_navigator), ('TabLayer', tab_layer),
    ('TabLayerProperty', tab_layer_property), ('TabHistory', tab_history),
    # the navigator
    ('ZoomOut', thin(zoom_out)), ('ZoomIn', thin(zoom_in)), ('ActualSize', thin(actual_size)), ('Fit', thin(fit)),
    ('RotateLeft', thin(rotate_left)), ('RotateRight', thin(rotate_right)), ('ResetRotation', thin(reset_rotation)),
    # the layer palette
    # (its flag and action buttons and the rows' eye in the tool icons' 1 unit line: measured, the
    # reference's draw 1.5 px lines at 150 %, ours were 2.4)
    ('NewRaster', thin(new_raster)), ('NewVector', thin(new_vector)), ('NewFolder', thin(new_folder)),
    ('Clip', thin(clip)), ('Reference', thin(reference)), ('Draft', thin(draft)), ('Lock', thin(lock)),
    ('LockAlpha', thin(lock_alpha)), ('Mask', thin(mask)), ('LayerColour', thin(layer_colour)),
    ('Delete', thin(delete)), ('Eye', thin(eye)), ('PenEdit', thin(pen_edit)), ('Folder', folder),
    ('Paper', paper), ('Duplicate', thin(duplicate)), ('TransferDown', thin(transfer_down)),
    ('MergeDown', thin(merge_down)), ('ApplyMask', thin(apply_mask)), ('FitNavigator', thin(fit_navigator)),
    ('Tone', tone), ('Border', border),
    # the selection, fill, gradient and text tools' settings
    ('SelNew', sel_new), ('SelAdd', sel_add), ('SelRemove', sel_remove), ('SelIntersect', sel_intersect),
    ('AaNone', aa_none), ('AaWeak', aa_weak), ('AaMiddle', aa_middle), ('AaStrong', aa_strong),
    ('LassoSingle', lasso_single), ('LassoMulti', lasso_multi), ('AspectRatio', aspect_ratio),
    ('AspectLength', aspect_length), ('ReferAll', refer_all), ('ReferReference', refer_reference),
    ('ReferSelected', refer_selected), ('ReferFolder', refer_folder), ('ScaleRect', scale_rect),
    ('ScaleRound', scale_round), ('ScaleDarkest', scale_darkest), ('GradLine', grad_line),
    ('GradCircle', grad_circle), ('GradEllipse', grad_ellipse), ('EdgeNone', edge_none),
    ('EdgeRepeat', edge_repeat), ('EdgeReverse', edge_reverse), ('EdgeNotDraw', edge_not_draw),
    ('Bold', letter_b), ('Italic', letter_i), ('Underline', letter_u), ('Strike', letter_s),
    ('AlignLeft', align_left), ('AlignCentre', align_centre), ('AlignRight', align_right),
    ('TextHorizontal', text_horizontal), ('TextVertical', text_vertical), ('CornerSquare', corner_square),
    ('CornerRound', corner_round), ('ColourMain', colour_main), ('ColourSub', colour_sub), ('ColourOwn', colour_own),
    ('Unlocked', unlocked), ('PickSquare', pick_square), ('PickWheel', pick_wheel), ('PickWheelHls', pick_wheel_hls),
    ('PickDisc', pick_disc),
    ('PickGrid', pick_grid), ('PickStrip', pick_strip),
    # the selection launcher
    ('Deselect', deselect), ('Crop', crop), ('Invert', invert), ('Expand', expand), ('Shrink', shrink),
    ('DeleteOutside', delete_outside), ('CutPaste', cut_paste), ('CopyPaste', copy_paste),
    ('ScaleRotate', thin(scale_rotate)), ('LauncherSettings', launcher_settings),
    # the command bar's other buttons
    ('AppLogo', app_logo), ('HidePalettes', thin(hide_palettes)), ('MoreChevron', more_chevron),
    ('Phone', thin(phone)), ('BarSettings', thin(bar_settings)), ('Support', support),
    # the round button that changes the mode
    ('ModeSwitch', mode_switch),
    # the right icon strip's other palettes
    ('TabSubView', tab_sub_view), ('MaterialPattern', material_pattern), ('MaterialBody', material_body),
    ('MaterialHead', material_head), ('MaterialPose', material_pose), ('Timeline', timeline),
    # the advanced settings, sub tool management, correction layers, rulers
    ('Wrench', wrench_light), ('DownloadTray', download_tray), ('SelectCheck', select_check), ('Correction', correction),
    # the tablet's tool group foot, heavier than the command bar's
    ('FootDownload', foot_download), ('FootDuplicate', foot_duplicate), ('FootDelete', foot_bin),
    # the colour set's foot
    ('ColourAdd', colour_add), ('ColourReplace', colour_replace),
    # frame borders
    ('FramePanels', frame_panels), ('FrameDivide', frame_divide),
    # balloons, focus and speed lines, flashes, image materials, justified text, figures
    ('BalloonTail', balloon_tail), ('ThoughtTail', thought_tail), ('FocusLines', focus_lines),
    ('SpeedLines', speed_lines), ('Flash', flash), ('ImageMaterial', image_material),
    ('JustifyLeft', lambda: justify_lines('left')), ('JustifyCentre', lambda: justify_lines('centre')),
    ('JustifyRight', lambda: justify_lines('right')), ('JustifyAll', lambda: justify_lines('all')),
    ('FigureRect', figure_rect), ('FigureEllipse', figure_ellipse), ('FigurePolygon', figure_polygon),
    # the Sub View's image list
    ('ImageList', image_list),
    # the tablet's layer rows' lock mark
    ('LockMark', lock_mark),
    # the tablet's fields' down arrow
    ('FieldChevronDown', field_chevron_down),
    # commands Command Bar Settings puts on the bar
    ('Cut', thin(cut_icon)), ('Copy', thin(copy_icon)), ('Paste', thin(paste_icon)), ('SelectAll', thin(select_all)),
    ('Reselect', thin(reselect)), ('MergeVisible', thin(merge_visible)), ('Flatten', thin(flatten)),
    ('SaveAs', thin(save_as)), ('CloseDoc', thin(close_doc)), ('Revert', thin(revert)),
    ('CanvasSize', thin(canvas_size)), ('ImageResolution', thin(image_resolution)), ('Grid', thin(grid_icon)),
    ('RulerBar', thin(ruler_bar)), ('QuickMask', thin(quick_mask)), ('ColourGamut', thin(colour_gamut)),
    ('Preferences', thin(preferences)), ('ToneCurve', thin(tone_curve)),
    ('BrightnessContrast', thin(brightness_contrast)), ('HueSaturation', thin(hue_saturation)),
    ('GaussianBlur', thin(gaussian_blur)), ('LevelCorrection', thin(level_correction)),
    ('FreeTransform', thin(free_transform)), ('FlipLayerHorizontal', thin(flip_layer_h)),
    ('FlipLayerVertical', thin(flip_layer_v)), ('Rotate90', thin(rotate_90)), ('Rotate180', thin(rotate_180)),
    ('Rotate270', thin(rotate_270)), ('SnapRulers', thin(snap_rulers)), ('SnapSpecial', thin(snap_special)),
    ('SnapGrid', thin(snap_grid)), ('LayerAbove', thin(layer_above)), ('LayerBelow', thin(layer_below)),
    ('Rasterize', thin(rasterize)), ('ConvertLayer', thin(convert_layer)), ('PasteShown', thin(paste_shown)),
    ('Posterize', thin(posterize)), ('ReverseGradient', thin(reverse_gradient)),
    ('ColourBalance', thin(colour_balance)), ('Binarize', thin(binarize)), ('GradientMap', thin(gradient_map)),
    ('ColourMatch', thin(colour_match)), ('Blur', thin(blur)), ('BlurStrong', thin(blur_strong)),
    ('MotionBlur', thin(motion_blur)), ('RadialBlur', thin(radial_blur)), ('LineWidth', thin(line_width)),
    ('Panorama', thin(panorama)), ('CurvedSurface', thin(curved_surface)), ('FishEye', thin(fish_eye)),
    ('GeometricDistortion', thin(geometric_distortion)), ('Pinch', thin(pinch)),
    ('PolarCoordinates', thin(polar_coordinates)), ('Ripple', thin(ripple)), ('Twirl', thin(twirl)),
    ('Wave', thin(wave)), ('ZigZag', thin(zig_zag)), ('Mosaic', thin(mosaic)), ('PerlinNoise', thin(perlin_noise)),
    ('Sharpen', thin(sharpen)), ('SharpenMore', thin(sharpen_more)), ('UnsharpMask', thin(unsharp_mask)),
    # the menus' other lines Command Bar Settings puts on the bar
    ('Scale', thin(scale_only)), ('Rotate', thin(rotate_only)), ('Distort', thin(distort)), ('Skew', thin(skew)),
    ('Perspective', thin(perspective)), ('Mesh', thin(mesh)),
    ('NewBrightnessContrast', thin(new_correction(brightness_contrast))),
    ('NewHueSaturation', thin(new_correction(hue_saturation))), ('NewPosterize', thin(new_correction(posterize))),
    ('NewReverseGradient', thin(new_correction(reverse_gradient))),
    ('NewLevelCorrection', thin(new_correction(level_correction))), ('NewToneCurve', thin(new_correction(tone_curve))),
    ('NewColourBalance', thin(new_correction(colour_balance))), ('NewBinarize', thin(new_correction(binarize))),
    ('NewGradientMap', thin(new_correction(gradient_map))),
    ('NewFromClipboard', thin(new_from_clipboard)), ('ExportCraft', thin(export_craft)),
    ('ExportClip', thin(export_clip)), ('ExportBmp', thin(export_bmp)), ('ExportJpeg', thin(export_jpeg)),
    ('ExportPng', thin(export_png)), ('ExportTiff', thin(export_tiff)), ('ExportTga', thin(export_tga)),
    ('ExportWebp', thin(export_webp)), ('ExportPsb', thin(export_psb)), ('ExportPsd', thin(export_psd)),
    ('ExportPdf', thin(export_pdf)), ('BatchExport', thin(batch_export)), ('Quit', thin(quit_app)),
    ('About', thin(about)), ('ShareLog', thin(share_log)), ('SimpleMode', thin(simple_mode)),
    ('ResetLayout', thin(reset_layout)), ('LayoutDesktop', thin(layout_desktop)),
    ('LayoutTablet', thin(layout_tablet)), ('CommandBar', thin(command_bar)),
    ('AdvancedSettings', thin(advanced_settings)), ('HideTitleBar', thin(hide_title_bar)),
    ('AlwaysTabs', thin(always_tabs)), ('ShowTools', thin(show_tools)), ('ShowToolSliders', thin(show_tool_sliders)),
    ('ShowBrushSize', show_brush_size),
    ('Zoom200', thin(zoom_200)), ('ResetDisplay', thin(reset_display)), ('PrintSize', thin(print_size)),
    ('ScrollBar', thin(scroll_bar)), ('SelectionBorder', thin(selection_border)),
    ('SelectionLauncher', thin(selection_launcher)), ('TextLauncher', thin(text_launcher)),
    ('GridSettings', thin(grid_settings)), ('ToDrawingColour', thin(to_drawing_colour)),
    ('BrightnessToOpacity', thin(brightness_to_opacity)), ('TransformOk', thin(transform_ok)),
    ('TransformCancel', thin(transform_cancel)), ('PickScreenColour', thin(pick_screen_colour)),
    ('NewGradientLayer', thin(new_layer_of(new_gradient))), ('NewFillLayer', thin(new_layer_of(new_fill))),
    ('NewToneLayer', thin(new_layer_of(new_tone))), ('NewTextLayer', thin(new_layer_of(new_text))),
    ('NewFrameFolder', thin(new_layer_of(new_frame_folder))), ('PerspectiveRuler', thin(perspective_ruler)),
    ('GroupLayer', thin(group_layer)), ('UngroupLayer', thin(ungroup_layer)), ('DeleteEmpty', thin(delete_empty)),
    ('DeleteHidden', thin(delete_hidden)), ('HideDrafts', thin(hide_drafts)), ('MaskOutside', thin(mask_outside)),
    ('MaskSelection', thin(mask_selection)), ('EditMask', thin(edit_mask)), ('LayerName', thin(layer_name)),
    ('SelectionFromLayer', thin(selection_from(None))),
    ('SelectionAddLayer', thin(selection_from(plus_badge((18.5, 18.5), 2.8)))),
    ('SelectionRemoveLayer', thin(selection_from(minus_badge((18.5, 18.5), 2.8)))),
    ('LinesTones', thin(lines_tones)), ('MergeVisibleNew', thin(merge_visible_new)),
    ('LayerTop', thin(layer_moved(True, True))), ('LayerUp', thin(layer_moved(True, False))),
    ('LayerDown', thin(layer_moved(False, False))), ('LayerBottom', thin(layer_moved(False, True))),
    # the Intermediate Color palette's tab
    ('TabIntermediate', tab_intermediate),
    # the Approximate Color palette's tab
    ('TabApproximate', tab_approximate),
    # the Information palette's tab and its readouts' pictures
    ('TabInformation', tab_information), ('InfoX', info_x), ('InfoY', info_y), ('InfoH', info_h), ('InfoV', info_v),
    ('InfoL', info_l),
    # the basic expression colour's pictures (drawn in layers)
    ('ExpressionRed', lambda: expression_disc(0)), ('ExpressionGreen', lambda: expression_disc(1)),
    ('ExpressionBlue', lambda: expression_disc(2)), ('ExpressionGreyLight', expression_grey_light),
    ('ExpressionGreyDark', expression_grey_dark), ('ExpressionMono', expression_mono),
    # the last Edit and Layer lines Command Bar Settings puts on the bar
    ('OutlineSelection', thin(outline_selection)),
    ('CanvasClockwise', thin(canvas_turned(200, 300))), ('CanvasHalf', thin(canvas_turned(180, 360))),
    ('CanvasAnticlockwise', thin(canvas_turned(340, 240))), ('CanvasFlipHorizontal', thin(canvas_flipped(True))),
    ('CanvasFlipVertical', thin(canvas_flipped(False))), ('DivideEqually', thin(divide_equally)),
    ('MaskOnOff', thin(mask_on_off)), ('ShowMaskArea', thin(show_mask_area)), ('MaskLink', thin(mask_link)),
    ('ShowLayer', thin(show_layer)), ('PaletteInFolder', thin(palette_in_folder)),
    ('PaletteOnCanvas', thin(palette_on_canvas)),
    ('SelectionIntersectLayer', thin(selection_from(intersect_badge((18.5, 18.5))))),
    ('MergeSelected', thin(merge_selected)),
    # File > Modifier Key Settings
    ('ModifierKeys', thin(modifier_keys)),
    # Edit > Transform > Puppet warp
    ('PuppetWarp', thin(puppet_warp)),
    # Select > Select Overlapping Vectors, Select Vectors Within Area, the selection layers
    ('SelectVectorsOverlapping', thin(vectors_selected(False))),
    ('SelectVectorsWithin', thin(vectors_selected(True))),
    ('ToSelectionLayer', thin(selection_layer(True))),
    ('SelectionLayerToSelection', thin(selection_layer(False))),
    # Puppet warp's Order: a pin's area to the front / to the back
    ('ChevronsUp', lambda: chevrons_v(-1)), ('ChevronsDown', lambda: chevrons_v(1)),
    # Select > Blur border
    ('BlurBorder', thin(blur_border)),
    # View > Snap: Show guides when snapping, Snap to canvas edge/inner border
    ('SnapGuides', thin(snap_guides)), ('SnapCanvas', thin(snap_canvas)),
    # the rectangle selection's sub tools (the Selection area tool's own picture is a lasso)
    ('SelectRectangle', select_rectangle),
    # Edit > Canvas Properties
    ('CanvasProperties', thin(canvas_properties)),
    # the desktop menus' submenu chevron and tick
    ('MenuArrow', menu_arrow), ('MenuTick', menu_tick),
    # the tool palette's first slot (downloads)
    ('ToolDownloads', tool_downloads),
]


# ---- output ----

def svg_prim(p):
    v, r = p['p'], p['r']
    k = p['k']
    if k == 'cap':
        return f'<line x1="{v[0]:.3f}" y1="{v[1]:.3f}" x2="{v[2]:.3f}" y2="{v[3]:.3f}" stroke-width="{2 * r:.3f}" stroke-linecap="round"/>'
    if k == 'disc':
        return f'<circle cx="{v[0]:.3f}" cy="{v[1]:.3f}" r="{r:.3f}" stroke="none"/>'
    if k == 'ring':
        return f'<circle cx="{v[0]:.3f}" cy="{v[1]:.3f}" r="{v[2]:.3f}" fill="none" stroke-width="{2 * r:.3f}"/>'
    if k == 'arc':
        cx, cy, rr, a0, a1 = v
        x0, y0 = cx + rr * math.cos(math.radians(a0)), cy + rr * math.sin(math.radians(a0))
        x1, y1 = cx + rr * math.cos(math.radians(a1)), cy + rr * math.sin(math.radians(a1))
        large = 1 if abs(a1 - a0) % 360 > 180 else 0
        sweep = 1 if a1 > a0 else 0
        return f'<path d="M{x0:.3f},{y0:.3f} A{rr:.3f},{rr:.3f} 0 {large},{sweep} {x1:.3f},{y1:.3f}" fill="none" stroke-width="{2 * r:.3f}" stroke-linecap="round"/>'
    if k == 'ramp':
        pts = ' '.join(f'{x:.3f},{y:.3f}' for x, y in _ramp_points(v)[2:])
        paint = f'url(#{p["shade"]})'
        return f'<polygon points="{pts}" fill="{paint}" stroke="{paint}" stroke-width="{2 * r:.3f}" stroke-linejoin="round"/>'
    pts = ' '.join(f'{v[i]:.3f},{v[i + 1]:.3f}' for i in range(0, len(v), 2))
    return f'<polygon points="{pts}" stroke-width="{2 * r:.3f}" stroke-linejoin="round"/>'


def svg_shade(p, name):
    """A ramp's fade as an SVG gradient of the icon's colour."""
    v = p['p']
    return (f'<linearGradient id="{name}" gradientUnits="userSpaceOnUse" x1="{v[0]:.3f}" y1="{v[1]:.3f}" '
            f'x2="{v[3]:.3f}" y2="{v[4]:.3f}"><stop offset="0" stop-color="currentColor" stop-opacity="{v[2]:.3f}"/>'
            f'<stop offset="1" stop-color="currentColor" stop-opacity="{v[5]:.3f}"/></linearGradient>')


def svg(prims):
    """Shapes in order; a cut takes away from everything before it (an SVG mask)."""
    body = ''
    n = 0
    shades = []
    for p in prims:
        if p['k'] == 'ramp':
            p = dict(p, shade=f'g{len(shades) + 1}')
            shades.append(svg_shade(p, p['shade']))
        if p.get('cut'):
            n += 1
            body = (f'<mask id="m{n}" maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24">'
                    f'<rect width="24" height="24" fill="white"/><g fill="black" stroke="black">{svg_prim(p)}</g></mask>'
                    f'<g mask="url(#m{n})">{body}</g>')
        else:
            body += svg_prim(p)
    defs = f'<defs>{"".join(shades)}</defs>' if shades else ''
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor" stroke="currentColor">\n'
            f'  {defs}{body}\n</svg>\n')


def rust_prim(p):
    v = p['p']
    nums = ', '.join(f'{x:.3f}' for x in v)
    cut_ = 'true' if p.get('cut') else 'false'
    k = {'cap': 'Cap', 'disc': 'Disc', 'ring': 'Ring', 'arc': 'Arc', 'poly': 'Poly', 'ramp': 'Ramp'}[p['k']]
    return f'        Prim {{ kind: Kind::{k}, cut: {cut_}, r: {p["r"]:.3f}, v: &[{nums}] }},'


def main():
    os.makedirs(MASTERS, exist_ok=True)
    out = ['//! The icons\' shapes on a 24-unit grid, as `tools/icons/draw_icons.py` drew them (our own',
           '//! drawings, docs/icons/STYLE_GUIDE.md). Generated: change the script and run it again rather',
           '//! than editing this file.',
           '',
           '// points that land near a constant (6.283 near a full turn) are coordinates, not those constants',
           '#![allow(clippy::excessive_precision, clippy::approx_constant)]',
           '',
           'use super::icons::{Kind, Prim};',
           '',
           '/// Every icon the interface shows (to the apps, its number in `Icon::ALL`: see `icons.rs`).',
           '#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]',
           'pub enum Icon {']
    for name, _ in ICONS:
        out.append(f'    {name},')
    out += ['}', '', 'impl Icon {', '    /// Every icon, in the table\'s order.', '    pub const ALL: [Icon; %d] = [' % len(ICONS)]
    for name, _ in ICONS:
        out.append(f'        Icon::{name},')
    # (rustfmt left out: it would reflow only the arms whose lines all fit its width)
    out += ['    ];', '}', '', '/// The shapes of `icon`, in order (a cut takes away from what is drawn before it).',
            '#[rustfmt::skip]', 'pub(super) fn shapes(icon: Icon) -> &\'static [Prim] {', '    match icon {']
    for name, fn in ICONS:
        prims = flat(fn())
        snake = ''.join('_' + c.lower() if c.isupper() else c for c in name).lstrip('_')
        with open(os.path.join(MASTERS, f'{snake}.svg'), 'w', encoding='utf-8', newline='\n') as f:
            f.write(svg(prims))
        out.append(f'        Icon::{name} => &[')
        out += [rust_prim(p) for p in prims]
        out.append('        ],')
    out += ['    }', '}', '']
    with open(TABLE, 'w', encoding='utf-8', newline='\n') as f:
        f.write('\n'.join(out))
    print(f'{len(ICONS)} icons drawn')


if __name__ == '__main__':
    main()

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
    return [dict(p, cut=True) for p in flat([prims])]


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


def plus_at(c, s=3.0, r=W):
    return [cap((c[0] - s, c[1]), (c[0] + s, c[1]), r), cap((c[0], c[1] - s), (c[0], c[1] + s), r)]


def rounded_frame(x0, y0, x1, y1, rad, w=W, gap=None):
    """A rectangle's outline with round corners, its line centred on the bounds; `gap` leaves the top
    edge open between two x's."""
    top = [cap((x0 + rad, y0), (x1 - rad, y0), w)] if gap is None else \
        [cap((x0 + rad, y0), (gap[0], y0), w), cap((gap[1], y0), (x1 - rad, y0), w)]
    return top + [cap((x1, y0 + rad), (x1, y1 - rad), w), cap((x1 - rad, y1), (x0 + rad, y1), w),
                  cap((x0, y1 - rad), (x0, y0 + rad), w),
                  arc((x0 + rad, y0 + rad), rad, 180, 270, w), arc((x1 - rad, y0 + rad), rad, 270, 360, w),
                  arc((x1 - rad, y1 - rad), rad, 0, 90, w), arc((x0 + rad, y1 - rad), rad, 90, 180, w)]


def rounded_pts(x0, y0, x1, y1, rad, n=6):
    """A rectangle's corners rounded by rad, as a polygon's points (clockwise from its top left)."""
    pts = []
    for cx, cy, a0 in ((x0 + rad, y0 + rad, 180), (x1 - rad, y0 + rad, 270), (x1 - rad, y1 - rad, 0), (x0 + rad, y1 - rad, 90)):
        pts += [(cx + rad * math.cos(math.radians(a0 + 90 * i / n)), cy + rad * math.sin(math.radians(a0 + 90 * i / n)))
                for i in range(n + 1)]
    return pts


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


def sparkle_pts(c, r, inner=0.28):
    pts = []
    for k in range(8):
        a = math.pi / 4 * k - math.pi / 2
        rr = r if k % 2 == 0 else r * inner
        pts.append((c[0] + rr * math.cos(a), c[1] + rr * math.sin(a)))
    return pts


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


GRADIENT_FADE = (0.95, 0.0)  # the gradient tool's fade: how much ink at its lower left and its upper right


def tool_gradient():
    # a rounded square, its inside a smooth fade from nearly solid at its lower left to clear past its
    # middle toward its upper right (measured: 24 px of ink)
    x0, y0, x1, y1, rad = 4.5, 4.8, 19.3, 19.6, 1.4
    inside = shaded(rounded_pts(x0, y0, x1, y1, rad), (7.75, 16.25), (16.4, 7.6), GRADIENT_FADE)
    return rounded_frame(x0, y0, x1, y1, rad, T) + [inside]


def tool_figure():
    # a straight line
    return [cap((3.6, 20.4), (20.4, 3.6), T)]


def bend(a, c, b, n=8):
    """Points along a quadratic curve from a to b drawn toward c."""
    return [((1 - t) ** 2 * a[0] + 2 * (1 - t) * t * c[0] + t * t * b[0], (1 - t) ** 2 * a[1] + 2 * (1 - t) * t * c[1] + t * t * b[1])
            for t in (i / n for i in range(n + 1))]


def tool_correct_line():
    # a line's control point: a solid square, its two lines running off along the top and down the
    # left, a pointer's solid head at its lower right aimed at it, its two back points drawn out long
    # (measured: 27 px of ink)
    point = [box(3.5, 3.5, 8.7, 8.7, 1.15)]
    lines = [cap((6.1, 6.1), (20.4, 6.1), T), cap((6.1, 6.1), (6.1, 19.9), T)]
    pointer = [poly([(9.9, 9.9), (20.0, 13.9), (15.0, 15.1), (13.9, 20.2)], 0.45)]
    return lines + point + pointer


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


def thin(fn):
    """A drawing with its standard lines thinned to the tool icons' weight (the command bar)."""
    def drawn():
        return [dict(p, r=T) if p['k'] in ('cap', 'ring', 'arc') and abs(p['r'] - W) < 1e-6 else p for p in flat(fn())]
    return drawn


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


def flip_h():
    # a triangle's outline and the same solid, their points at a thin solid line between them, which
    # stands well past both (measured on the command bar: 29 x 26 px)
    left = line([(3.05, 7.0), (9.8, 12), (3.05, 17.0)], T, True)
    right = [poly([(21.2, 6.6), (13.75, 12), (21.2, 17.4)], 0.15)]
    return left + right + [cap((12, 4.3), (12, 19.7), 0.58)]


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


def arc_pts(c, r, a0, a1, n=8):
    """Points along a circle of radius r about c from angle a0 to a1 (degrees, clockwise on the
    screen from +x), for a polygon's edge."""
    return [(c[0] + r * math.cos(math.radians(a0 + (a1 - a0) * i / n)), c[1] + r * math.sin(math.radians(a0 + (a1 - a0) * i / n)))
            for i in range(n + 1)]


def lock_mark():
    """The tablet's layer rows' lock mark: a padlock taller than Lock, its shackle standing high on
    the body, a keyhole with its slot cut out; ink 18 units tall and 13.64 across round the middle
    (the measured mark's 33 x 25 px box)."""
    half = 25.0 / 33.0 * 9.0
    legs = [cap((x, 8.2), (x, 12.0), 1.0) for x in (7.8, 16.2)]
    return ([box(12 - half, 11.4, 12 + half, 21.0, 1.4), arc((12, 8.2), 4.2, 180, 360, 1.0)] + legs
            + cut([dot((12, 15.6), 1.5), cap((12, 15.6), (12, 18.2), 0.6)]))


def mask():
    # a solid square, its corners barely round, with a round hole (what the mask leaves showing;
    # measured: 21 px a side, the hole 11.5 px across)
    return [box(4.22, 4.22, 19.78, 19.78, 1.4)] + cut(dot((12, 12), 4.25))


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


def swap():
    return arc_arrow((12, 12), 7, 200, 340, W, 3.0) + arc_arrow((12, 12), 7, 20, 160, W, 3.0)


def question():
    # a round speech bubble, its tail at the lower left, a question mark cut out of it
    bubble = [dot((12.5, 11), 9.0), poly([(5.2, 15.0), (3.0, 21.5), (10.5, 18.8)])]
    mark = cut([arc((12.5, 8.4), 3.0, 180, 400, 1.15)] + line([(14.8, 10.3), (12.5, 12.2), (12.5, 13.6)], 1.15)
               + [dot((12.5, 16.6), 1.35)])
    return bubble + mark


# ---- selection, fill, gradient and text settings; the selection launcher ----


# ---- more bar commands: transforms, the view's turns, snaps, layers, corrections and filters ----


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
    weight = 2 * T
    bear = _bear(LOGO_FRAME - 2 * weight - 2 * LOGO_MARGIN - weight)
    a, b = 12 - LOGO_FRAME / 2 + T, 12 + LOGO_FRAME / 2 - T
    return bear + rounded_frame(a, a, b, b, LOGO_ROUND - T, T)


def app_mark():
    # the app logo's bear alone, larger without its frame (the app's own settings)
    return _bear(18.0 - 2 * T)


def _bear(across):
    """The app icon's bear, its head's outline `across` wide between its lines' middles."""
    head, hole = _app_icon_outlines('clip-head')
    snout, = _app_icon_outlines('clip-face')
    # the head's line is as wide all round: the ring's area over its middle's length
    ring = abs(_outline_area(head)) - abs(_outline_area(hole))
    band = ring / ((_outline_length(head) + _outline_length(hole)) / 2)
    xs, ys = [x for x, _ in head], [y for _, y in head]
    weight = 2 * T
    k = across / (max(xs) - min(xs) - band)
    grow = (weight / k - band) / 2
    cx, cy = (max(xs) + min(xs)) / 2, (max(ys) + min(ys)) / 2

    def placed(pts, d):
        edge = _outline_moved(pts, d)
        return _outline_thinned([(12 + (x - cx) * k, 12 + (y - cy) * k) for x, y in edge], 0.01)

    return [poly(placed(head, grow))] + cut(poly(placed(hole, -grow))) + [poly(placed(snout, grow))]


def hide_palettes():
    # a rounded square with a two-way arrow across it from corner to corner (every palette folded
    # away, the canvas given the room)
    out = line([(5.5, 4.5), (18.5, 4.5), (19.5, 5.5), (19.5, 18.5), (18.5, 19.5), (5.5, 19.5), (4.5, 18.5), (4.5, 5.5)], W, True)
    out += [cap((8.5, 15.5), (15.5, 8.5))]
    out += [cap((8, 16), (8, 12)), cap((8, 16), (12, 16)), cap((16, 8), (12, 8)), cap((16, 8), (16, 12))]
    return out


# the colour settings dialog's ways of picking (outlines in the tool icons' line; our own glyphs
# for: a square and its bar, a ring round a square, a disc, a grid of tiles, a strip of tiles)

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


def image_material():
    # a picture (a hill under a sun) in a frame with a corner turned
    return frame(3.5, 4.5, 20.5, 19.5) + [poly([(5.5, 17.5), (10.5, 10.5), (14, 14.5), (16, 12.5), (18.5, 17.5)]), dot((16, 8.5), 1.6)]


def image_list():
    # a picture list: three by three dots
    return [dot((x, y), 1.8) for y in (6, 12, 18) for x in (6, 12, 18)]


def correction():
    # a sun, half its disc solid (a correction: light and dark)
    out = [dot((12, 12), 5.6)] + cut(poly([(3, 3), (21, 21), (3, 21)])) + [ring((12, 12), 5.6, 0.8)]
    for a in range(0, 360, 45):
        t = math.radians(a)
        out.append(cap((12 + 8.0 * math.cos(t), 12 + 8.0 * math.sin(t)), (12 + 9.4 * math.cos(t), 12 + 9.4 * math.sin(t)), 0.8))
    return out


# ---- the tool groups' own icons (a group of another tool shows its tool's icon) ----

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

# ---- the menus' other lines: View's, Edit's and Layer's last ones ----


# ---- pictures drawn in the interface's own units ----
# The pictures below are drawn on a 24-unit square whose unit is the interface's (1.5 px at 150 %),
# their lines a unit thick, then scaled to the grid for the size their slot draws them at.


LIVE = 22.9  # how far across a drawing may reach: nearly the whole grid, for the few measured that big


def pic(prims, size=18.0, s=1.0):
    """A picture in the interface's units as its slot (`size` units, drawn 1.35 as big) shows it a unit a
    unit; `s` for one shown at another scale. The menus' and the command bar's pictures (18 units) stand
    where they stand in their own square, the palettes' smaller ones in the middle of the grid."""
    out = scaled(flat([prims]), 24.0 * s / (1.35 * size))
    if size == 18.0 and s == 1.0:
        return out
    x0, y0, x1, y1 = ink_bounds(out)
    out = moved(out, 12 - (x0 + x1) / 2, 12 - (y0 + y1) / 2)
    return scaled(out, min(1.0, LIVE / max(x1 - x0, y1 - y0)))


def rod(a, b, w=1.0):
    """A line w thick with square ends."""
    n = math.hypot(b[0] - a[0], b[1] - a[1]) or 1.0
    dx, dy = (b[1] - a[1]) / n * w / 2, -(b[0] - a[0]) / n * w / 2
    return poly([(a[0] + dx, a[1] + dy), (b[0] + dx, b[1] + dy), (b[0] - dx, b[1] - dy), (a[0] - dx, a[1] - dy)])


def path(pts, w=1.0, closed=False):
    """A line through `pts` w thick, its ends square, its joints round."""
    if closed or len(pts) < 2:
        return line(pts, w / 2, closed)
    if len(pts) < 4:
        return [rod(a, b, w) for a, b in zip(pts, pts[1:])] + [dot(p, w / 2) for p in pts[1:-1]]
    return [rod(pts[0], pts[1], w)] + line(pts[1:-1], w / 2) + [rod(pts[-2], pts[-1], w)]


def bent(c, r, a0, a1, n=8):
    """Points along a circle's arc from angle a0 to a1 (degrees, clockwise on the screen)."""
    return [(c[0] + r * math.cos(math.radians(a0 + (a1 - a0) * i / n)),
             c[1] + r * math.sin(math.radians(a0 + (a1 - a0) * i / n))) for i in range(n + 1)]


def corners(pts, rad, n=5, closed=True):
    """`pts` with each corner rounded by rad (one radius, or one a corner); open lines keep their ends."""
    out = []
    m = len(pts)
    rads = rad if isinstance(rad, (list, tuple)) else [rad] * m
    for i, p in enumerate(pts):
        if not closed and i in (0, m - 1) or rads[i] <= 0:
            out.append(p)
            continue
        a, b = pts[i - 1], pts[(i + 1) % m]
        la, lb = math.hypot(a[0] - p[0], a[1] - p[1]), math.hypot(b[0] - p[0], b[1] - p[1])
        ua, ub = ((a[0] - p[0]) / la, (a[1] - p[1]) / la), ((b[0] - p[0]) / lb, (b[1] - p[1]) / lb)
        ang = math.acos(max(-1.0, min(1.0, ua[0] * ub[0] + ua[1] * ub[1])))
        d = min(rads[i] / math.tan(ang / 2), la * 0.5, lb * 0.5)
        s, e = (p[0] + ua[0] * d, p[1] + ua[1] * d), (p[0] + ub[0] * d, p[1] + ub[1] * d)
        for k in range(n + 1):
            t = k / n
            out.append(((1 - t) ** 2 * s[0] + 2 * t * (1 - t) * p[0] + t * t * e[0],
                        (1 - t) ** 2 * s[1] + 2 * t * (1 - t) * p[1] + t * t * e[1]))
    return out


def edge(x0, y0, x1, y1, rad=1.5, w=1.0):
    """A round-cornered rectangle's outline, its line's middle on the bounds."""
    return path(corners([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], rad), w, True)


def smooth(pts, sharp=(), n=3, closed=False):
    """A round curve through `pts` (n steps between two), but for a corner at each place in `sharp`."""
    m, out = len(pts), []
    for i in range(m if closed else m - 1):
        a, b = pts[i], pts[(i + 1) % m]
        before = a if (i in sharp or (i == 0 and not closed)) else pts[i - 1]
        after = b if ((i + 1) % m in sharp or (i == m - 2 and not closed)) else pts[(i + 2) % m]
        for k in range(n):
            t = k / n
            out.append(tuple(0.5 * (2 * a[c] + (b[c] - before[c]) * t + (2 * before[c] - 5 * a[c] + 4 * b[c] - after[c]) * t * t
                                    + (3 * a[c] - before[c] - 3 * b[c] + after[c]) * t ** 3) for c in (0, 1)))
    return out if closed else out + [pts[-1]]


def slab(x0, y0, x1, y1, rad=0.0):
    """A solid rectangle, its corners rounded by rad."""
    return box(x0, y0, x1, y1, rad)


def tint(pts, share, r=0.0):
    """A solid polygon laid at a share of the ink."""
    return shaded(pts, (0, 0), (1, 0), (share, share), r)


def tint_disc(c, r, share):
    return tint(bent(c, r, 0, 360, 32)[:-1], share)


def tint_slab(x0, y0, x1, y1, share, rad=0.0):
    return tint([(x0 + rad, y0 + rad), (x1 - rad, y0 + rad), (x1 - rad, y1 - rad), (x0 + rad, y1 - rad)], share, rad)


def tri(a, b, c):
    return poly([a, b, c])


BADGE = 0.77  # how much of the ink a badge's disc lays


def plus_disc(c=(18.5, 18.5), r=4.55, arm=3.6, w=1.15, clear=None):
    """A lighter disc with a plus cut out of it, the drawing round it cleared `clear` wide."""
    out = cut([dot(c, r + clear)]) if clear else []
    return out + [tint_disc(c, r, BADGE)] + cut([cap((c[0] - arm + w / 2, c[1]), (c[0] + arm - w / 2, c[1]), w / 2),
                                                 cap((c[0], c[1] - arm + w / 2), (c[0], c[1] + arm - w / 2), w / 2)])


def corner_mark(x=22.05, y=22.0, s=5.9, clear=1.15):
    """The small solid triangle at a picture's lower right that says it stands for its menu."""
    return cut([poly([(x - s - clear * 1.6, y + 0.4), (x + 0.4, y - s - clear * 1.6), (x + 0.5, y + 0.5)])]) + \
        [poly([(x - s, y), (x, y - s), (x, y)])]


def fold(x, y, s=5.4, w=1.0):
    """A page's lower left corner folded up: a solid flap s across, its outer edge at x, its foot at y."""
    return poly([(x, y - s), (x + s * 0.64, y - s), (x + s * 0.87, y - s * 0.92), (x + s, y - s * 0.74), (x + s, y),
                 (x + s * 0.77, y), (x, y - s * 0.8)])


# ---- files ----

def page_open(x0, y0, x1, y1, right=None, foot=None, f=5.0):
    """A page's outline with its lower left corner folded; its right side ends at `right`, its foot at `foot`
    (both its whole length when not given). Bounds are its line's middle."""
    right_, foot_ = right or y1, foot or x1
    out = [path(corners([(x0, y1 - f + 0.6), (x0, y0), (x1, y0), (x1, right_)], 1.4, closed=False))]
    if right is None and foot is None:
        out = [path(corners([(x0, y1 - f + 0.6), (x0, y0), (x1, y0), (x1, y1), (x0 + f - 0.6, y1)], 1.1, closed=False))]
    elif foot:
        out.append(rod((x0 + f - 0.6, y1), (foot_, y1)))
    return out + [fold(x0 - 0.5, y1 + 0.6, f)]


def page_clock():
    """A page with a clock at its lower right (a file opened lately)."""
    page = page_open(5.2, 3.0, 17.0, 19.0, right=11.4, foot=11.6)
    return pic([page, ring((16.9, 16.9), 4.0, 0.55), cap((16.9, 14.6), (16.9, 17.1), 0.5), cap((16.9, 17.1), (18.6, 17.1), 0.5)])


def filter_rings():
    """Three rings over each other (filters laid one on another)."""
    return pic([ring(c, 4.6, 0.6) for c in ((12.0, 8.4), (8.6, 14.4), (15.4, 14.4))] + [ring((12.0, 12.2), 9.4, 0.65)])


def more_dots():
    """Three dots in a row (more of what a card holds)."""
    return [dot((x, 12.0), 1.55) for x in (5.6, 12.0, 18.4)]


def add_plain():
    """A bare plus."""
    return [slab(4.4, 11.0, 19.6, 13.0, 0.4), slab(11.0, 4.4, 13.0, 19.6, 0.4)]


def move_ways():
    """Four ways to move: a cross of two lines, a solid head at each end."""
    heads = [[(12, 2.6), (15.1, 6.7), (8.9, 6.7)], [(12, 21.4), (15.1, 17.3), (8.9, 17.3)],
             [(2.6, 12), (6.7, 15.1), (6.7, 8.9)], [(21.4, 12), (17.3, 15.1), (17.3, 8.9)]]
    return [cap((12, 6), (12, 18), 0.75), cap((6, 12), (18, 12), 0.75)] + [poly(h, 0.2) for h in heads]


def brush_kinds():
    """A flat brush with a drip under it beside a round one (the kinds of brush to pick from)."""
    flat = [slab(3.0, 4.2, 12.4, 10.4, 1.0), slab(4.4, 11.8, 11.0, 14.0, 0.4), slab(6.6, 13.6, 8.8, 20.4, 0.9)]
    round_ = [slab(16.4, 10.6, 19.6, 20.4, 1.2), poly([(16.6, 9.2), (19.4, 9.2), (19.9, 6.0), (18.0, 2.8), (16.1, 6.0)], 0.3)]
    return flat + round_


def new_doc():
    return pic([page_open(6.5, 3.5, 18.6, 19.4, right=12.9, foot=13.1), plus_disc((18.55, 18.5))])


def open_folder():
    back = path(corners([(5.2, 19.4), (4.5, 18.9), (4.5, 4.5), (10.3, 4.5), (11.9, 6.7), (12.9, 6.3)], [0, 0.5, 1.4, 0.8, 0.4, 0], closed=False))
    arrow_ = path([(12.5, 11.2), (12.5, 9.6)] + bent((15.6, 9.5), 3.1, 180, 270) + [(18.5, 6.6)])
    return pic([back, arrow_, tri((18.0, 3.95), (21.15, 6.4), (18.2, 8.85)),
                poly(corners([(8.0, 11.0), (22.2, 11.0), (19.9, 20.1), (4.8, 19.9), (5.3, 18.9)], [1.0, 0.4, 1.2, 0, 0]))])


def save():
    lid = [path(corners([(3.9, 14.8), (7.7, 6.4), (10.4, 6.6)], 1.6, closed=False)), path(corners([(14.6, 6.6), (17.2, 6.4), (21.1, 14.6)], 1.6, closed=False))]
    base = corners([(3.4, 15.5), (21.7, 15.5), (21.5, 19.6), (3.4, 19.4)], [0.7, 0.7, 1.4, 1.4])
    return pic([lid, tint(base, 0.56), path(base, 1.0, True), rod((12.5, 2.9), (12.5, 10.1)), tri((9.6, 9.9), (15.4, 9.9), (12.5, 12.9))])


def save_as():
    base = corners([(3.4, 11.6), (10.4, 11.5), (10.5, 15.5), (3.5, 15.5)], [0.5, 0, 0, 1.8])
    lid = path(corners([(3.5, 11.4), (6.8, 4.5), (15.2, 4.5), (18.3, 9.3)], [0, 1.2, 1.2, 0], closed=False))
    page = corners([(10.5, 9.5), (19.5, 9.5), (19.5, 20.5), (10.5, 20.5)], 1.2)
    return pic([tint(base, 0.52), path(base, 1.1, True), lid, cut([poly(page)]), page_open(10.5, 9.5, 19.5, 20.5, f=4.1),
                rod((11.0, 14.0), (15.3, 14.0)), tri((14.9, 11.4), (18.1, 14.0), (15.1, 16.5))])


def pages(stub=7.6, foot=15.0, x=4.0, left_gap=None):
    """Two pages one behind the other, the front one's right side open from `stub` to `foot` (its left side
    too, with `left_gap`)."""
    back = path(corners([(x + 0.4, 15.8), (x + 0.5, 3.3), (x + 11.5, 3.5), (x + 11.5, 5.4)], [0, 1.3, 1.5, 0], closed=False))
    front = path(corners([(x + 2.5, 16.9), (x + 2.5, 5.3), (x + 13.5, 5.5), (x + 13.5, stub)], [0, 1.4, 1.4, 0], closed=False))
    low = path(corners([(x + 13.5, foot), (x + 13.5, 20.7), (x + 4.6, 20.5)], 1.4, closed=False))
    flap = poly([(x, 15.0), (x + 2.2, 15.0), (x + 2.4, 17.0), (x + 4.9, 17.0), (x + 5.6, 17.3), (x + 6.0, 18.0), (x + 6.0, 21.0), (x + 4.9, 21.0), (x, 16.1)])
    gap = [] if left_gap is None else cut([box(x + 1.9, left_gap[0], x + 3.1, left_gap[1])])
    return [back, front, gap, low, flap]


BASE, TALL, XH = 12.9, 5.0, 3.72  # the letters' foot, their tall strokes' height, their short letters'
PEN = 1.08  # their strokes


def bowl(x, squeeze=0.0):
    """A round letter's ring, its left edge at x."""
    return ring((x + 1.87, BASE - 1.76), 1.42, 0.55)


def stem(x, top, foot=BASE):
    return box(x, top, x + PEN, foot)


def word(letters):
    """Small heavy letters for a file's kind: (letter, its left edge) pairs."""
    out = []
    top = BASE - XH
    for ch, x in letters:
        if ch == 'b':
            out += [stem(x, BASE - TALL), bowl(x)]
        elif ch == 'p':
            out += [stem(x, top, BASE + 1.25), bowl(x)]
        elif ch == 'd':
            out += [stem(x + 2.66, BASE - TALL), bowl(x)]
        elif ch == 'g':
            out += [bowl(x), path([(x + 3.28, top), (x + 3.28, BASE)] + bent((x + 2.2, BASE - 0.05), 1.08, 0, 90, 4) + [(x + 1.3, BASE + 0.95), (x + 0.45, BASE + 0.55)], PEN)]
        elif ch == 'a':
            out += [ring((x + 1.5, BASE - 1.15), 0.72, 0.45), path([(x + 0.35, top + 1.2)] + bent((x + 1.9, top + 1.45), 0.95, 215, 360, 6) + [(x + 2.85, BASE)], PEN)]
        elif ch == 'e':
            out += [bowl(x), cut([poly([(x + 1.9, BASE - 1.6), (x + 4.2, BASE - 1.6), (x + 4.2, BASE - 1.1), (x + 2.9, BASE - 1.1)])]), box(x + 0.6, BASE - 2.1, x + 3.6, BASE - 1.45)]
        elif ch == 's':
            out += [path([(x + 3.3, top + 1.25), (x + 2.7, top + 0.65), (x + 1.8, top + 0.5), (x + 0.95, top + 0.8), (x + 0.95, top + 1.35), (x + 1.85, top + 1.8),
                          (x + 2.75, top + 2.15), (x + 3.0, top + 2.75), (x + 2.5, BASE - 0.55), (x + 1.7, BASE - 0.48), (x + 0.9, BASE - 0.65), (x + 0.3, BASE - 1.15)], 1.0)]
        elif ch == 'n':
            out += [stem(x, top), path([(x + 0.6, BASE - 2.2)] + bent((x + 1.8, BASE - 2.1), 1.12, 190, 360, 6) + [(x + 2.92, BASE)], PEN)]
        elif ch == 'm':
            out += [stem(x, top), path([(x + 0.6, BASE - 2.3)] + bent((x + 1.65, BASE - 2.2), 0.98, 190, 360, 6) + [(x + 2.63, BASE)], PEN),
                    path([(x + 2.7, BASE - 2.3)] + bent((x + 3.8, BASE - 2.2), 0.98, 190, 360, 6) + [(x + 4.78, BASE)], PEN)]
        elif ch == 't':
            out += [path([(x + 1.05, BASE - 4.6), (x + 1.05, BASE - 1.2), (x + 1.35, BASE - 0.6), (x + 2.5, BASE - 0.45)], PEN), box(x, top + 0.05, x + 2.45, top + 0.95)]
        elif ch == 'f':
            out += [path([(x + 1.15, BASE), (x + 1.15, BASE - 3.6), (x + 1.45, BASE - 4.3), (x + 2.6, BASE - 4.45)], PEN), box(x, top + 0.05, x + 2.4, top + 0.95)]
        elif ch == 'i':
            out += [stem(x, top), box(x, BASE - 5.0, x + PEN, BASE - 4.15)]
        elif ch == 'j':
            out += [path([(x + 1.2, top), (x + 1.2, BASE + 0.2), (x + 0.8, BASE + 0.7), (x, BASE + 0.75)], PEN), box(x + 0.66, BASE - 5.0, x + 1.74, BASE - 4.15)]
        elif ch == 'w':
            out += [path([(x + 0.5, top), (x + 1.55, BASE)], 1.0), path([(x + 1.55, BASE), (x + 2.65, top)], 1.0), path([(x + 2.65, top), (x + 3.75, BASE)], 1.0),
                    path([(x + 3.75, BASE), (x + 4.8, top)], 1.0)]
    return out


def export_clip():
    return pic([pages(7.8, 14.1), [dot((x, 11.0), 1.18) for x in (10.0, 14.0, 18.1)]])


def export_bmp():
    return pic([pages(7.5, 15.6), word([('b', 7.55), ('m', 12.13), ('p', 18.5)])])


def export_jpeg():
    return pic([pages(7.5, 16.1), word([('j', 8.3), ('p', 11.3), ('g', 15.8)])])


def export_png():
    return pic([pages(7.5, 16.1), word([('p', 8.3), ('n', 13.0), ('g', 17.2)])])


def export_tiff():
    return pic([pages(6.4, 14.6), word([('t', 8.0), ('i', 11.65), ('f', 13.75), ('f', 16.9)])])


def export_tga():
    return pic([pages(6.9, 14.9), word([('t', 8.0), ('g', 11.3), ('a', 16.4)])])


def export_webp():
    return pic([pages(6.9, 15.0, 3.0, (7.9, 14.0)), word([('w', 4.7), ('e', 10.1), ('b', 14.25), ('p', 18.4)])])


def export_psb():
    return pic([pages(6.3, 15.0), word([('p', 7.8), ('s', 12.3), ('b', 17.0)])])


def export_psd():
    return pic([pages(6.3, 15.0), word([('p', 8.05), ('s', 12.4), ('d', 17.1)])])


def gear():
    """A thin ring with twelve short teeth, three spokes to its middle."""
    c = (12.5, 12.5)
    tooth = [rod(*bent(c, r_, a, a, 1)[:1], *bent(c, 9.55, a, a, 1)[:1]) for r_ in (6.9,) for a in range(0, 360, 30)]
    return [ring(c, 7.05, 0.5), tooth, [rod(c, bent(c, 6.9, a, a, 1)[0]) for a in (0, 120, 240)]]


def preferences():
    return pic([gear(), corner_mark()])


def wrench_pts(c=(0.0, 0.0), s=1.0):
    pts = [(12.4, 11.8), (13.6, 11.2), (14.5, 11.15), (15.6, 11.2), (17.2, 12.3), (17.85, 13.7), (18.0, 15.6), (18.2, 16.3), (20.7, 18.8), (21.0, 19.3),
           (20.7, 20.1), (19.9, 20.95), (19.5, 21.1), (19.05, 20.9), (16.6, 18.5), (15.4, 18.0), (13.4, 17.8), (12.2, 17.1), (11.3, 15.8), (11.15, 14.5),
           (11.2, 13.7), (13.9, 15.5), (15.2, 15.45), (15.2, 13.75)]
    return [(c[0] + (x - 12) * s, c[1] + (y - 12) * s) for x, y in pts]


def bar_settings():
    win = [path(corners([(14.9, 19.6), (4.5, 19.5), (4.5, 4.5), (19.5, 4.5), (19.6, 14.8)], 1.4, closed=False)), slab(4.6, 4.6, 19.8, 7.0, 0.3),
           cut([cap((5.4, 5.4), (6.5, 5.5), 0.5)])]
    return pic([win, path(wrench_pts((12, 12)), 1.0, True)])


def about():
    c = (12.0, 12.0)
    return pic([ring(c, 8.55, 0.5), dot((12, 7.4), 2.05), box(10.5, 11.05, 13.5, 18.0), corner_mark()])


def mode_turn(reach=1.4):
    """Two arrows turning round, one over the top and down the left, the other under the foot and up the right; their
    heads reach out to `reach` from the square's sides."""
    over = [path([(4.2, 8.0)] + bent((8.9, 6.5), 4.1, 180, 270, 8) + bent((15.1, 6.6), 4.1, 270, 360, 8) + [(19.8, 8.8)]), tri((reach, 7.9), (8.9 - reach, 7.9), (4.4, 12.0))]
    return [over, turned(flat(over), 180)]


def mode_card():
    """A card cut from corner to corner, its upper left half solid."""
    card = corners([(8.45, 6.5), (15.5, 6.5), (15.5, 17.5), (8.4, 17.5)], 1.0)
    return [path(card, 1.05, True), poly([(8.5, 6.5), (15.0, 6.5), (14.9, 7.2), (9.0, 17.0), (8.5, 17.0)])]


def simple_mode():
    return pic([mode_turn(), mode_card()])


def mode_switch():
    # the tablet's round button: the same picture, its ink as wide as tall there (77 x 78 px, measured)
    return pic([mode_turn(1.75), mode_card()])


# ---- editing ----

def cut_icon():
    return pic([poly(corners([(5.75, 4.9), (6.8, 2.8), (7.2, 3.4), (11.4, 9.7), (9.7, 11.8)], [0.4, 0.6, 0.2, 0.2, 0])),
                poly(corners([(17.3, 2.6), (18.2, 5.0), (9.7, 19.8), (9.1, 15.1)], [0.8, 0.8, 0, 0])),
                poly(corners([(14.2, 14.0), (15.1, 15.3), (14.0, 19.2), (12.6, 16.7)], [0.3, 0, 0, 0.4])),
                cut([dot((7.45, 18), 2.0), dot((16.55, 18), 2.0)]), ring((7.45, 18), 2.45, 0.6), ring((16.55, 18), 2.45, 0.6)])


def copy_icon():
    back = path(corners([(8.4, 16.6), (5.5, 16.5), (5.4, 4.35), (15.5, 4.55), (15.5, 7.2)], 1.9, closed=False))
    return pic([back, slab(7.9, 6.95, 19.1, 20.0, 2.05), [cut([cap((10.5, y), (16.5, y), 0.52)]) for y in (10.5, 13.5, 16.55)]])


def paste_icon():
    board = [path(corners([(5.5, 6.6), (5.4, 19.4), (9.9, 19.6)], 1.5, closed=False)), path(corners([(18.4, 6.4), (18.5, 6.8), (18.6, 9.9)], 0.5, closed=False))]
    clip_ = poly(corners([(7.0, 9.0), (6.9, 4.9), (17.15, 4.9), (16.95, 9.0)], [0.2, 2.4, 2.4, 0.2]))
    return pic([board, clip_, dot((12.05, 5.0), 2.3), cut([dot((12.05, 4.9), 1.45)]), slab(11.05, 11.0, 20.05, 21.15, 1.6),
                [cut([cap((13.0, y), (18.1, y), 0.45)]) for y in (13.6, 16.0, 18.5)]])


def clear():
    c = (12.0, 12.0)
    return pic([[cap(bent(c, 6.05, a, a, 1)[0], bent(c, 8.5, a, a, 1)[0], 0.61) for a in range(15, 375, 30)]])


def edit_menu():
    """The Edit menu's own picture: a pencil over a line. The commands without a picture of their own show it."""
    return pic([poly([(5.65, 15.0), (16.15, 4.55), (19.1, 7.25), (8.5, 17.85)]), dot((17.45, 5.9), 1.9),
                tri((4.9, 16.0), (7.65, 18.4), (3.75, 19.8)), path([(3.05, 20.6), (17.5, 20.6)]), corner_mark()])


def to_opacity():
    c = (12.0, 12.0)
    cells = [[(14, 9.9), (16.5, 7.4), (17, 7.8), (17, 11), (14, 11)], [(17, 7.1), (19, 5.5), (19, 8.0), (17, 7.8)], [(11, 12.9), (13.1, 11), (14, 11), (14, 14), (11, 14)],
             [(17, 11), (21, 11), (21, 14), (17, 14)], [(7.2, 16.5), (10.3, 14), (11, 14), (11, 17), (7.8, 17)], [(14, 14), (17, 14), (17, 17), (14, 17)],
             [(11, 17), (14, 17), (14, 21), (11, 21)], [(17, 17), (20, 17), (20, 20), (17, 20)], [(5, 19.5), (7.1, 17), (8.0, 17), (7.8, 20), (5, 20)]]
    half = [(12 + 8.6 * math.cos(math.radians(a)), 12 + 8.6 * math.sin(math.radians(a))) for a in range(135, 316, 10)]
    return pic([tint([(p[0] + 0.15, p[1] + 0.15) for p in half], 0.51), [poly(q) for q in cells], cut([ring(c, 12.55, 3.5)]), ring(c, 8.55, 0.5)])


def page_marks():
    """A page's four edges drawn on past its corners in thin lines."""
    return [rod((2, 4.2), (22, 4.2), 0.42), rod((2, 19.8), (22, 19.8), 0.42), rod((4.2, 2), (4.2, 22), 0.42), rod((19.8, 2), (19.8, 22), 0.42)]


def image_resolution():
    return pic([page_marks(), path([(6.45, 4.45), (17.55, 4.45), (17.55, 19.55), (6.45, 19.55)], 0.95, True), tri((7.85, 5.9), (11.35, 6.1), (8.05, 9.4)),
                tri((16.1, 18.0), (12.55, 18.0), (16.05, 14.5))])


def canvas_size():
    return pic([page_marks(), path([(4.45, 6.45), (19.55, 6.5), (19.55, 17.55), (4.45, 17.5)], 0.95, True), tri((9.4, 7.9), (14.6, 7.9), (12, 10.95)),
                tri((9.4, 16.1), (14.5, 16.05), (12, 13.0))])


def file_menu():
    """The File menu's own picture: a folder with a page in it. The commands without a picture of their own show it."""
    back = path(corners([(9.4, 4.4), (4.4, 4.5), (4.5, 19.2), (6.0, 19.4)], [0, 1.6, 0.8, 0], closed=False))
    page = path(corners([(8.6, 11.1), (10.5, 5.6), (14.5, 4.3), (19.9, 6.3), (18.0, 11.4)], [0, 0.8, 0.7, 1.0, 0], closed=False))
    flap = poly(corners([(10.4, 6.6), (11.0, 5.2), (14.0, 4.2), (14.1, 6.2), (13.3, 7.5), (12.1, 7.3)], [0, 0.5, 0, 0, 0.5, 0]))
    return pic([back, page, flap, poly(corners([(8.1, 10.9), (22.4, 11.1), (19.8, 20.05), (4.8, 20.05)], [0.6, 0.5, 0.8, 0])), corner_mark()])


def handles(pts, lines, r=1.35):
    return [path(q) for q in lines] + [dot(p, r) for p in pts]


def scale_rotate():
    l, m, r, t, y, b = 5.45, 12.0, 18.55, 7.5, 13.5, 19.55
    return pic(handles([(l, t), (m, t), (r, t), (l, y), (r, y), (l, b), (m, b), (r, b), (m, 3.45)], [[(l, t), (r, t), (r, b), (l, b), (l, t)], [(m, 3.4), (m, t)]]))


def free_transform():
    p = [(5.5, 8.5), (11.95, 6.6), (18.5, 5.0), (18.05, 12.45), (17.5, 19.5), (11.5, 19.5), (5.5, 19.5), (5.4, 14.0)]
    return pic(handles(p, [p + p[:1]]))


def mesh():
    a = [[(5.0, 5.5), (11.55, 6.95), (19.5, 4.5)], [(6.45, 12.5), (11.55, 13.5), (16.55, 12.5)], [(5.0, 19.5), (11.5, 19.5), (18.0, 19.5)]]
    return pic(handles(sum(a, []), a + [[r[k] for r in a] for k in range(3)]))


def puppet_warp():
    m = (7.4, 16.6)
    net = [path([(10.4, 10.05), (7.5, 9.0), (3.4, 13.0), (3.4, 20.6), (12.0, 20.6), (15.05, 16.5), (13.95, 13.6)])] + \
        [path([m, p]) for p in ((3.1, 12.6), (7.5, 8.9), (3.4, 20.6), (12.1, 20.6), (15.2, 16.5))]
    pin = corners([(11.5, 6.45), (12.4, 5.6), (14.0, 5.7), (18.5, 1.8), (22.2, 5.6), (18.4, 9.8), (18.5, 11.5), (17.5, 12.5)], [0.4, 0.4, 0.8, 2.0, 2.0, 0.8, 0.4, 0.4])
    return pic([net, cap((10.0, 14.0), (14.7, 9.3), 0.72), poly(pin)])


def transform_ok():
    return pic([ring((12, 12), 7.55, 0.5), path([(8.25, 11.25), (11.5, 14.55), (18.55, 8.0)], 1.2)])


def transform_cancel():
    return pic([cap((5.5, 5.5), (18.5, 18.5), 0.62), cap((18.5, 5.5), (5.5, 18.5), 0.62)])


# ---- corrections: each in a round-cornered frame ----

L0, L1 = 4.45, 19.5  # the frame's sides, to the middle of its line


def framed():
    return edge(L0, L0, L1, L1, 1.5)


def up_mark(y, h=2.9, hw=2.1, gap=0.8):
    """A small solid triangle pointing up with a clear rim, its tip at (12, y)."""
    return cut([poly([(12 - hw - gap * 1.5, y + h + 0.1), (12 - gap * 0.35, y - gap * 1.6), (12 + gap * 0.35, y - gap * 1.6), (12 + hw + gap * 1.5, y + h + 0.1)])]) + \
        [tri((12 - hw, y + h), (12, y), (12 + hw, y + h))]


def brightness_contrast():
    c = (12.0, 12.0)
    rays = [rod(bent(c, 5.65 if a % 90 else 5.65, a, a, 1)[0], bent(c, 7.45 if a % 90 else 7.3, a, a, 1)[0]) for a in range(0, 360, 45)]
    return pic([framed(), rays, ring(c, 4.5, 0.53), poly(bent(c, 4.6, -45, 135, 14))])


def hue_saturation():
    def band(y, a, b):
        return shaded([(5, y), (19, y), (19, y + 2), (5, y + 2)], (5, y), (19, y), (a, b))
    return pic([band(4.95, 0.53, 0.48), band(10.0, -0.01, 0.8), band(15.0, 0.82, -0.02), up_mark(6.1), up_mark(11.15), up_mark(16.25), framed()])


def steps_grid(xs, ys, shares):
    return [tint_slab(xs[i], ys[j], xs[i + 1], ys[j + 1], shares[j][i]) for j in range(3) for i in range(3) if shares[j][i] > 0]


def posterize():
    return pic([steps_grid([4.7, 10.15, 14.05, 19.2], [4.7, 9.85, 14.1, 19.2], [[1, 0.75, 0.52], [0.75, 0.52, 0.27], [0.52, 0.27, 0]]), framed()])


def reverse_gradient():
    c = (12.0, 12.0)
    return pic([poly([(19.0, 5.0), (19.8, 19.4), (4.6, 19.4)]), cut([dot(c, 4.5)]), poly(bent(c, 4.55, 135, 315, 14)), framed()])


def level_correction():
    return pic([poly([(4.6, 12.95), (7, 12.95), (7, 14.95), (9, 14.95), (9, 17.05), (11, 17.05), (11, 4.6), (13, 4.6), (13, 9), (15, 9), (15, 12.95), (17, 12.95), (17, 16),
                      (19.4, 16), (19.4, 19.4), (4.6, 19.4)]), framed()])


def tone_curve():
    bits = [box(x - 0.45, 6.95, x + 0.47, 7.9) for x in (10.5, 12.5, 14.5, 16.55)] + [box(7.0, y - 0.45, 7.9, y + 0.5) for y in (10.5, 12.45, 14.5, 16.5)]
    curve = [(8.4, 19.6), (8.55, 17.2), (9.0, 15.2), (10.2, 12.6), (12.15, 10.6), (14.2, 9.4), (16.4, 8.55), (19.5, 8.45)]
    return pic([framed(), cut([box(18.8, 6.9, 20.2, 8.0), box(6.9, 18.8, 8.0, 20.2)]), box(18.0, 6.1, 19.2, 7.9), box(6.0, 18.05, 7.9, 19.2), slab(6.0, 6.0, 9.0, 9.0, 0.4), bits, path(curve, 1.05)])


def colour_balance():
    return pic([[rod((4.6, y), (19.4, y)) for y in (6.45, 11.5, 16.55)], up_mark(6.15), up_mark(11.15), up_mark(16.3), framed()])


def binarize():
    return pic([poly([(4.6, 4.6), (17, 4.6), (17, 9.3), (13, 9.1), (13, 12.95), (9.05, 12.95), (9.05, 17.3), (4.6, 17.2)]), framed()])


def gradient_map():
    top = path(corners([(4.45, 18.4), (4.55, 4.5), (19.5, 4.5), (19.55, 18.4)], 1.4, closed=False))
    return pic([shaded([(4.6, 4.6), (19.4, 4.6), (19.4, 15.3), (4.6, 15.3)], (4.6, 0), (17.9, 0), (0.85, 0.05)), top, rod((4.6, 15.6), (19.4, 15.5)),
                cut([tri((3.2, 20.6), (6.3, 15.9), (9.8, 20.6)), tri((14.2, 20.6), (17.7, 15.9), (20.8, 20.6))]), tri((4.45, 20.05), (6.5, 17.0), (8.35, 19.95)),
                tri((15.65, 20.05), (17.5, 17.0), (19.45, 19.95)), rod((9.2, 19.55), (14.8, 19.55), 0.93)])


def colour_match():
    c = (12.0, 12.0)
    return pic([tint([(19.2, 5.2), (19.2, 19.2), (5.2, 19.2)], 0.35), cut([poly([(8.6, 19.2), (12, 16.3), (13.9, 18.6), (19.2, 13.9), (19.2, 19.2)])]),
                tint([(8.8, 19.4), (12, 16.3), (13.9, 18.2), (19.0, 13.9), (19.2, 19.2)], 0.67), rod((19.05, 5.0), (5.05, 19.0), 1.1), cut([dot(c, 3.6)]),
                tint(bent(c, 3.5, 180, 360, 12), 0.35), tint(bent(c, 3.5, 0, 180, 12), 0.67), ring(c, 3.5, 0.55), framed()])


# ---- filters ----

def glint(c, r, inner=0.2):
    """A four-pointed star with hollow sides."""
    out = []
    for k in range(4):
        a = math.radians(90 * k - 90)
        b = math.radians(90 * k - 45)
        out += [(c[0] + r * math.cos(a), c[1] + r * math.sin(a)), (c[0] + r * 0.65 * math.cos(a + 0.33), c[1] + r * 0.45 * math.sin(a + 0.33)),
                (c[0] + r * 0.54 * math.cos(b), c[1] + r * 0.34 * math.sin(b)), (c[0] + r * 0.65 * math.cos(a + math.pi / 2 - 0.33), c[1] + r * 0.47 * math.sin(a + math.pi / 2 - 0.28))]
    return poly(out, 0.05)


def wand(a, b, c, d, r):
    """A wand's two parts: the handle from a (round) to b (square), the tip from c (square) to d (round)."""
    return [rod(a, b, 2 * r), dot(a, r), rod(c, d, 2 * r), dot(d, r)]


def filter_menu():
    """The Filter menu's own picture: a wand and four stars. The filters show it."""
    return pic([wand((4.95, 19.05), (12.05, 11.95), (13.0, 11.0), (15.05, 8.95), 1.07), glint((10.5, 6.45), 2.65), glint((18.55, 5.45), 2.65), glint((6.45, 11.5), 2.65),
                glint((18.55, 12.5), 2.65), corner_mark()])


def mosaic():
    grid_ = steps_grid([6, 10, 14, 18], [6, 10, 14, 18], [[0.52, 0.75, 1], [0.26, 0.52, 0.75], [0.75, 0.26, 0]])
    return pic([framed(), grid_, cut([cap((12.2, 21.2), (17.5, 15.8), 1.3), dot((14.6, 14.6), 2.1), box(13.2, 17.0, 21, 21), box(18.0, 11.6, 21, 21)]),
                wand((13.5, 20.6), (17.4, 16.7), (17.7, 16.2), (18.55, 15.55), 0.72), glint((15.0, 15.0), 1.25), glint((20.1, 14.0), 1.3), glint((19.1, 19.05), 1.15)])


# ---- layers ----

def layers_three(front=False, back=False):
    """Three sheets one over another, seen on their corner; the top or the lowest one solid."""
    def low(y):
        return corners([(6.1, 10.6 + y), (4.5, 12.2 + y), (12, 17.35 + y), (19.8, 12.0 + y), (17.4, 10.4 + y)], [0, 1.0, 2.0, 1.0, 0], closed=False)
    top = corners([(12, 3.05), (19.75, 8.5), (12, 13.75), (4.25, 8.5)], [2.0, 1.0, 2.0, 1.0])
    return [poly(top, 0.5) if front else path(top, 1.0, True), path(low(0)), path(low(3.5))]


def layer_menu():
    """The Layer menu's own picture: three sheets. The commands without a picture of their own show it."""
    return pic([layers_three(), corner_mark()])


def convert_layer():
    sheet_ = path(corners([(12.15, 19.5), (4.5, 19.55), (4.45, 4.45), (19.5, 4.45), (19.6, 13.0)], [0, 1.7, 1.6, 1.6, 0], closed=False))
    c = (17.5, 17.55)
    turn = [path(bent(c, 3.55, 195, 318, 10)), tri((18.1, 16.8), (22.0, 16.8), (21.4, 13.0))]
    return pic([tint([(5, 14.2), (9.8, 19.2), (5, 19.2)], 0.25), sheet_, rod((4.4, 14.0), (9.8, 19.4)), turn, turned(flat(turn), 180, c)])


def phone():
    keys = [(8.95, 5.4), (12.0, 5.4), (15.1, 5.4), (8.95, 8.45), (12.0, 8.45), (8.95, 11.5), (12.0, 11.5), (15.1, 11.5), (8.95, 14.5)]
    body = corners([(5.95, 2.4), (18.05, 2.4), (18.05, 21.6), (5.95, 21.6)], 1.3)
    return pic([path(body, 0.93, True), poly(corners([(6.05, 18.5), (17.95, 18.55), (17.95, 21.5), (6.05, 21.5)], [0, 0, 1.0, 1.0])),
                [box(x - 1.02, y - 1.0, x + 1.0, y + 1.02) for x, y in keys]])


# ---- selections: a dashed frame ----

def dashes(x0, y0, x1, y1, skip=(), w=1.0):
    """A dashed rectangle (bounds: its line's middle): a bent dash at each corner, dashes 2 units long between,
    evenly spaced. `skip` leaves parts out: 'tl', 'tr', 'br', 'bl' a corner, or a side and a dash's place from
    its left or top ('t0', 'r2')."""
    out = []
    for name, cx, cy, sx, sy in (('tl', x0, y0, 1, 1), ('tr', x1, y0, -1, 1), ('br', x1, y1, -1, -1), ('bl', x0, y1, 1, -1)):
        if name not in skip:
            out.append(path(corners([(cx + 1.5 * sx, cy), (cx, cy), (cx, cy + 1.5 * sy)], 1.1, closed=False), w))
    for side, a, b in (('t', x0, x1), ('b', x0, x1), ('l', y0, y1), ('r', y0, y1)):
        n = 3 if b - a > 13.5 else 2 if b - a > 8 else 1
        g = (b - a + 1 - 4 - 2 * n) / (n + 1)
        for k in range(n):
            s = a + 1.5 + g + k * (2 + g)
            if f'{side}{k}' not in skip:
                at = {'t': y0, 'b': y1, 'l': x0, 'r': x1}[side]
                out.append(rod((s + 0.000, at), (s + 2.000, at), w) if side in 'tb' else rod((at, s + 0.000), (at, s + 2.000), w))
    return out


S0, S1 = 4.45, 19.55  # a selection's frame


def select_all():
    return pic([dashes(S0, S0, S1, S1), slab(5.95, 5.95, 12.95, 13.0, 0.6), dot((14.0, 14.0), 4.05)])


def deselect():
    return pic([dashes(S0, S0, S1, S1, ('tl', 'br')), rod((3.15, 3.1), (20.85, 20.9), 1.0)])


def invert():
    slant = [((18.7, 4.7), (17.65, 5.9)), ((16.5, 7.0), (15.0, 8.5)), ((13.8, 9.7), (12.3, 11.2)), ((11.15, 12.4), (9.6, 13.85)), ((8.4, 15.1), (6.95, 16.55)), ((5.9, 17.6), (4.7, 18.8))]
    return pic([dashes(S0, S0, S1, S1, ('tr', 'br', 'bl', 'r0', 'r1', 'r2', 'b0', 'b1', 'b2')), rod((18.0, S0), (19.0, S0)), rod((S0, 18.0), (S0, 19.0)),
                [rod(a, b) for a, b in slant], poly(corners([(19.95, 6.55), (20.05, 20.05), (6.6, 19.95)], [0, 0.4, 0]))])


def expand():
    return pic([dashes(6.5, 6.5, 17.5, 17.5), rod((17.4, 6.6), (19.6, 4.4), 1.0), rod((6.6, 17.4), (4.4, 19.6), 1.0),
                tri((17.0, 2.85), (21.15, 2.9), (21.1, 7.0)), tri((2.85, 17.0), (2.9, 21.15), (7.0, 21.15))])


def shrink():
    return pic([dashes(S0, S0, S1, S1), rod((17.8, 6.15), (14.4, 9.65), 1.0), rod((6.1, 17.9), (9.65, 14.4), 1.0),
                tri((13.0, 7.0), (12.95, 11.0), (17.1, 11.05)), tri((6.9, 12.95), (11.05, 13.0), (11.0, 17.0))])


def select_menu():
    """The Select menu's own picture: a dashed frame. The commands without a picture of their own show it."""
    return pic([dashes(S0, S0, S1, S1, ('br',)), corner_mark()])


def colour_gamut():
    return pic([dashes(S0, S0, S1, S1), tint_slab(6.0, 6.0, 18.0, 18.0, 0.51, 0.2)])


def quick_mask():
    c = (12.0, 12.0)
    # its hatching: slanting lines 2 units apart down the side, cut off at the frame
    lines = []
    for k in range(13):
        y0 = 7.4 + 2.0 * k
        low = max(0.0, y0 - 19.4)
        high = min(14.8, y0 - 4.6)
        if high > low + 0.3:
            lines.append(rod((4.6 + low, y0 - low), (4.6 + high, y0 - high), 0.6))
    body = path(corners([(S0 + 0.05, S0 + 0.05), (S1, S0 + 0.05), (S1, S1), (S0 + 0.04, S1)], 2.0), 1.0, True)
    clear_ = cut([poly([(14.3, 15.3), (18.9, 14.7), (18.9, 13.6), (24, 13.6), (24, 24), (13.6, 24), (13.2, 20.0), (15.6, 18.0), (15.6, 17.4), (14.0, 17.4)])])
    return pic([lines, cut([dot(c, 3.6)]), ring(c, 4.0, 0.5), body, clear_, rod((15.05, 16.55), (20.1, 16.55), 0.95), tri((19.95, 13.95), (23.15, 16.55), (20.05, 19.0)),
                rod((16.9, 20.6), (21.95, 20.55), 1.15), tri((17.05, 18.0), (13.95, 20.65), (17.05, 22.95))])


def small_folder():
    out = corners([(12.4, 20.7), (12.45, 12.3), (15.9, 12.5), (17.1, 13.4), (20.75, 13.4), (20.75, 20.7)], [0.9, 0.9, 0.4, 0.4, 0.9, 0.9])
    return [path(out, 0.85, True), poly(corners([(12.45, 15.0), (20.55, 15.0), (20.55, 20.5), (12.45, 20.5)], [0, 0, 0.9, 0.9]))]


def to_selection_layer():
    turn = path([(6.0, S0)] + bent((5.5, 5.55), 1.1, 270, 180, 5) + [(S0, 10.2)] + bent((7.65, 10.25), 3.3, 180, 90, 6) + [(8.3, 13.5)])
    return pic([dashes(S0, S0, S1, S1, ('tl', 'br', 'l0', 'l1', 'r1', 'r2', 'b1', 'b2')), turn, tri((7.85, 10.9), (10.95, 13.5), (8.05, 15.95)), small_folder()])


def selection_layer_to_selection():
    back = path(corners([(3.25, 11.4), (3.25, 3.2), (6.8, 3.3), (7.8, 4.35), (11.65, 4.35), (11.65, 7.4)], [0, 0.9, 0.4, 0.4, 0.8, 0], closed=False), 0.75)
    turn = path([(10.5, 11.6), (10.5, 12.0)] + bent((13.85, 12.1), 3.5, 180, 90, 6) + [(15.2, 15.5)])
    return pic([dashes(S0, S0, S1, S1, ('tl', 't0', 't1', 'l0', 'l1')), back, poly(corners([(5.55, 7.0), (14.05, 6.95), (11.9, 12.05), (3.3, 11.95)], [0.5, 0.3, 0.5, 0.2])), turn,
                tri((15.0, 13.05), (18.1, 15.5), (14.95, 18.1))])


def crop():
    marks = [rod((2, 4.2), (22, 4.2), 0.42), rod((2, 19.8), (22, 19.8), 0.42)] + [rod((x, a), (x, b), 0.42) for x in (4.2, 19.8) for a, b in ((2, 5.5), (18.5, 22))]
    return pic([marks, dashes(S0, 6.45, S1, 17.55)])


def delete_outside():
    c = (13.5, 13.5)
    return pic([tint_slab(4.0, 4.0, 16.0, 16.0, 0.25), dashes(4.5, 4.5, 15.5, 15.5), [cap(bent(c, 5.05, a, a, 1)[0], bent(c, 7.0, a, a, 1)[0], 0.5) for a in range(-45, 136, 30)]])


# ---- the view ----

def reset_display():
    c = (9.5, 9.5)
    arrow_ = [rod((9.5, 7.0), (9.5, 3.6)), tri((6.95, 4.0), (9.5, 0.95), (12.05, 4.0))]
    d = (18.05, 18.05)
    dial = [dot(d, 1.5), path([d, (18.05, 13.2)], 0.85), path([(18.05, 13.6)] + bent(d, 4.55, -90, 182, 24), 0.78), dot((15.5, 14.35), 0.5), dot((14.0, 16.0), 0.5)]
    return pic([dot(c, 1.5), [turned(flat(arrow_), a, c) for a in (0, 90, 180, 270)], cut([dot(d, 5.4)]), dial])


def print_size():
    b = []
    for sx in (0, 1):
        for sy in (0, 1):
            b.append(path([(abs(24.0 * sx - p[0]), abs(24.0 * sy - p[1])) for p in corners([(6.25, 3.45), (3.45, 3.4), (3.4, 6.25)], 0.3, closed=False)], 1.12))
    sheet_ = path(corners([(7.4, 11.4), (7.5, 7.1), (9.3, 5.4), (16.6, 5.45), (16.5, 11.4)], [0, 0, 0, 1.0, 0], closed=False))
    return pic([b, sheet_, poly([(7.4, 7.9), (9.9, 7.9), (9.9, 5.0)]), slab(4.9, 11.0, 19.1, 18.05, 1.2), cut([dot((13.5, 13.0), 0.8), dot((16.55, 13.0), 0.78), slab(5.9, 15.0, 18.1, 17.0, 0.7)]),
                box(7.0, 16.1, 17.0, 18.0)])


def selection_border():
    return pic([edge(4.45, 4.45, 19.55, 19.55, 1.7), dashes(6.45, 6.45, 17.5, 17.5)])


def selection_launcher():
    g = (17.55, 17.55)
    teeth = [cap(bent(g, 4.0, a, a, 1)[0], bent(g, 4.9, a, a, 1)[0], 0.65) for a in range(0, 360, 45)]
    bar_ = [tint_slab(4.7, 16.7, 7.3, 19.2, 0.6), tint_slab(7.8, 16.9, 10.1, 19.2, 0.5), rod((4.07, 16.5), (11.5, 16.55), 0.9), rod((4.07, 19.5), (12.9, 19.5), 1.02),
            rod((4.5, 16.2), (4.5, 19.9), 1.0), rod((7.65, 16.2), (7.45, 19.9), 0.85), rod((10.3, 16.2), (10.7, 19.9), 1.1)]
    return pic([dashes(S0, S0, S1, 14.5), bar_, cut([dot(g, 5.2)]), dot(g, 4.0), teeth, cut([dot(g, 2.5)])])


def grid_icon():
    return pic([[rod((a, 3.45), (a, 20.55), 1.15) for a in (6.95, 12.0, 17.05)], [rod((3.45, a), (20.55, a), 1.15) for a in (6.95, 12.0, 17.05)]])


def ruler_bar():
    at = (10.2, 13.25, 16.4, 19.4)
    return pic([box(2.85, 2.85, 7.0, 6.95), slab(7.7, 2.85, 21.15, 6.95, 0.2), slab(2.85, 7.7, 6.95, 21.15, 0.2), cut([box(a - 0.3, 4.9, a + 0.5, 7.2) for a in at] + [box(4.9, a - 0.3, 7.3, a + 0.5) for a in at])])


def view_menu():
    """The View menu's own picture: rulers along a grid. The commands without a picture of their own show it."""
    at = (10.4, 13.45, 16.55, 19.55)
    return pic([box(4.0, 4.0, 7.0, 6.95), slab(7.7, 4.0, 21.1, 6.95, 0.2), slab(4.0, 7.7, 6.95, 21.1, 0.2), cut([box(a - 0.45, 5.95, a + 0.3, 7.2) for a in at] + [box(6.0, a - 0.45, 7.2, a + 0.3) for a in at]),
                [rod((x, 8.0), (x, y), 0.5) for x, y in ((10.2, 19.8), (14.3, 20.0), (18.3, 18.6))], [rod((8.0, y), (x, y), 0.53) for y, x in ((10.25, 20.0), (14.3, 20.0), (18.25, 18.6))], corner_mark()])


def lens(inside):
    c = (10.5, 10.5)
    return [ring(c, 7.1, 0.55), rod((15.25, 15.3), (20.55, 20.5), 2.0), cut([dot(c, 6.5)]), ring(c, 7.1, 0.55), inside]


def zoom_200():
    return pic(lens(slab(7.0, 6.95, 14.05, 14.05, 0.9)))


def turn_dots(degs):
    return [dot(bent((11.95, 12.0), 7.55, a, a, 1)[0], 0.78) for a in degs]


def turn_arc(to):
    return path([(12.0, 12.3), (12.0, 4.4)] + bent((11.95, 12.0), 7.6, -90, to, max(6, int((to + 90) / 12))), 1.05)


def quarter_mark(x, y, across=True):
    """The small diamond a turning arrow passes at each quarter."""
    return poly([(x - 2.05, y), (x, y - 1.45), (x + 1.95, y), (x, y + 1.45)]) if across else poly([(x - 1.4, y), (x, y - 1.95), (x + 1.4, y), (x, y + 1.95)])


def rotate_90():
    return pic([turn_dots([248 - 30.05 * k for k in range(8)]), turn_arc(-22), tri((15.55, 9.05), (22.05, 9.0), (19.1, 13.5))])


def rotate_180():
    return pic([turn_dots([248 - 30.05 * k for k in range(5)]), turn_arc(68), quarter_mark(19.6, 12.0), tri((15.0, 15.55), (14.95, 22.1), (10.55, 19.0))])


def rotate_270():
    return pic([turn_dots([248, 218]), turn_arc(160), quarter_mark(19.6, 12.0), quarter_mark(12.0, 19.6, False), tri((1.9, 15.0), (8.45, 14.95), (5.0, 10.6))])


def small_eye(c, s=1.0):
    """A shut-cornered eye: its upper lid bent in at both ends, its pupil."""
    lid = [(-3.8, 2.0), (-4.8, 0.8), (-5.1, 0.0), (-4.5, -1.1), (-2.6, -2.4), (0, -3.05), (2.6, -2.4), (4.5, -1.1), (5.1, 0.0), (4.8, 0.9), (3.8, 1.8)]
    return [path([(c[0] + x * s, c[1] + y * s) for x, y in lid]), dot(c, 2.05 * s)]


def snap_guides():
    return pic([path([(4.45, 21.1), (4.45, 4.45), (21.1, 4.45)], 0.93), rod((17.55, 4.5), (17.5, 12.95), 1.0), rod((4.5, 17.55), (9.9, 17.5), 1.0), small_eye((17.55, 18.45))])


def snap_pen():
    """The pencil the snap commands share, its point at (11.7, 12.4)."""
    return [rod((13.8, 10.2), (20.0, 4.0), 2.45), dot((20.1, 3.95), 1.33), tri((12.6, 10.0), (14.05, 11.35), (11.65, 12.45))]


def snap_rulers():
    return pic([path([(12.8, 19.6), (4.45, 19.5), (4.5, 5.5), (11.4, 12.45)]), tint([(12.6, 19.4), (18.6, 19.35), (18.6, 19.75), (12.6, 19.75)], 0.75),
                tint([(11.3, 12.0), (18.6, 19.4), (18.4, 19.7), (11.2, 12.5)], 0.7), snap_pen()])


def snap_special():
    half = [(3.4, 12.5)] + [(12 + 8.75 * math.cos(math.radians(a)), 11.9 + 8.7 * math.sin(math.radians(a))) for a in range(170, 89, -10)]
    thin = [(12 + 8.7 * math.cos(math.radians(a)), 12.0 + 8.6 * math.sin(math.radians(a))) for a in range(90, 5, -10)] + [(20.6, 12.5), (11.8, 12.55)]
    return pic([path([(12.0, 12.5)] + half), scaled(flat([path(thin, 0.27)]), 1.0), snap_pen()])


def snap_grid():
    return pic([[rod((x, y0), (x, 21.0), 0.2) for x, y0 in ((6.4, 5.9), (15.4, 11.4))], [rod((3.05, y), (21.0, y), 0.25) for y in (12.55, 18.5)],
                path([(12.4, 12.45), (6.45, 12.45), (6.5, 18.55), (20.9, 18.55)], 1.05), snap_pen()])


def magnet():
    u = [(17.7, 11.6), (20.3, 14.3)] + bent((17.6, 17.6), 4.25, -38, 135, 14) + [(11.45, 17.55), (13.5, 15.65), (15.8, 17.8)] + bent((17.45, 17.5), 1.5, 130, -45, 10) + [(15.55, 13.5)]
    return [poly(u), cut([poly([(17.4, 12.25), (16.3, 13.6), (17.55, 14.75), (18.7, 13.25)]), poly([(13.5, 16.3), (12.15, 17.55), (13.45, 18.7), (14.7, 17.4)])])]


def snap_canvas():
    return pic([path([(21.1, 6.5), (6.45, 6.45), (6.5, 21.1)], 1.0), path([(21.1, 9.5), (9.5, 9.5), (9.5, 21.1)], 0.95), rod((9.5, 2.85), (9.5, 6.4), 0.95), rod((2.85, 9.45), (6.5, 9.55), 0.95), magnet()])


# ---- more of the layer menu ----

def hide_drafts():
    nib = [(3.5, 11.2), (3.3, 4.1), (4.1, 3.35), (10.9, 3.4), (11.5, 4.1), (11.5, 11.0), (7.5, 20.6)]
    top = [(3.2, 3.4), (11.7, 3.4), (11.6, 7.4), (10.8, 8.3), (10.2, 9.6), (8.8, 10.05), (7.8, 9.5), (6.9, 8.1), (6.0, 7.0), (5.3, 6.9), (4.8, 7.2), (4.0, 8.8), (3.2, 10.0)]
    tail = path([(9.8, 16.4), (12.6, 13.9), (15.5, 12.7), (17.6, 12.4), (17.4, 11.4), (16.7, 10.1), (15.5, 9.4), (17.6, 9.15), (20.6, 9.6), (21.9, 10.8)], 1.0)
    eye_ = [path([(15.8, 16.15), (18.0, 15.95), (20.7, 16.9), (22.1, 18.4), (22.8, 19.6), (21.6, 21.3)], 0.95), path([(13.6, 17.6), (12.5, 19.2), (12.6, 20.2), (14.2, 21.8)], 1.0),
            poly([(17.0, 17.3), (19.1, 17.2), (20.0, 18.8), (19.8, 20.0)]), poly([(15.2, 18.9), (15.1, 20.4), (16.0, 21.8), (18.0, 21.8)])]
    return pic(moved([path(nib, 1.0, True), poly(top), tri((4.9, 14.95), (10.1, 15.0), (7.5, 21.2)), tail, eye_, cap((13.3, 15.35), (20.3, 22.3), 0.5)], -0.35, 0))


def rasterize():
    half = [(12 + 8 * math.cos(math.radians(a)), 12 + 8 * math.sin(math.radians(a))) for a in range(142, 309, 8)]
    return pic([poly(half), poly([(16.9, 8.0), (18, 8), (18, 15.9), (16, 16.1), (16, 18.1), (7.1, 18.1)]), tint([(18, 10), (20, 10), (20, 14.1), (18, 14.1)], 0.5),
                tint([(18, 8), (20, 8), (20, 10), (18, 10)], 0.3), tint([(18, 14.1), (20, 14.1), (20, 16.1), (18, 16.1)], 0.28), tint([(16, 16.1), (18, 16.1), (18, 18.1), (16, 18.1)], 0.3),
                tint([(10, 17.9), (16, 18.1), (16, 20), (10, 20)], 0.5)])


def layer_above():
    return pic(layers_three(front=True))


def layer_below():
    top = corners([(12, 3.05), (19.75, 8.5), (12, 13.85), (4.25, 8.5)], [2.1, 1.0, 2.1, 1.0])
    mid_ = corners([(6.3, 10.5), (4.4, 12.1), (12, 17.35), (19.7, 12.0), (17.5, 10.5)], [0, 1.0, 1.6, 1.0, 0], closed=False)
    low = corners([(6.2, 13.3), (4.0, 16.0), (12, 21.45), (20.6, 15.6), (17.6, 13.5), (12, 17.5)], [0, 0.8, 2.0, 1.0, 0, 1.2])
    return pic([path(top, 1.0, True), path(mid_), poly(low)])


CUBE = [(17.55, 13.55), (21.65, 15.4), (21.65, 20.7), (17.55, 22.55), (13.45, 20.7), (13.45, 15.4)]


def cube():
    """The box standing for a layer that keeps its settings, the drawing round it cleared."""
    halo = [(18.05 + (x - 17.55) * 1.48, 18.35 + (y - 18.05) * 1.4) for x, y in CUBE]
    return [cut([poly(halo)]), path(corners(CUBE, 0.7), 0.95, True), path([(13.4, 15.6), (17.55, 17.5), (21.7, 15.6)], 0.8), rod((17.55, 17.5), (17.55, 22.4), 0.85)]


def new_gradient_layer():
    return pic([shaded(rounded_pts(4.6, 4.55, 19.4, 19.4, 1.5), (6.1, 17.9), (16.9, 7.4), (1.12, 0.0)), edge(4.5, 4.5, 19.55, 19.5, 1.6), cube()])


def new_fill_layer():
    return pic([dot((12.0, 12.0), 9.05), cube()])


def new_foil_layer():
    """A fill layer's disc with light lying across it: a wide gleam and a narrow one, on the slant."""
    def gleam(x, w):
        return rod((x - 9, 21), (x + 9, 3), w)
    return pic([dot((12.0, 12.0), 9.05), cut([gleam(8.5, 2.3), gleam(12.1, 1.0)]), cube()])


def new_tone_layer():
    xs, ys = [4.95, 8.45, 12.0, 15.55, 19.05], [4.95, 8.45, 12.0, 15.55, 19.05]
    return pic([[dot((x, y), 1.4) for i, x in enumerate(xs) for j, y in enumerate(ys) if (i + j) % 2 == 0 and (i, j) != (4, 4)], plus_disc((18.55, 18.55), clear=1.02)])


def frame_panels():
    return [edge(4.5, 4.5, 19.6, 19.55, 1.4), rod((4.6, 9.5), (19.4, 9.5), 0.95), rod((4.6, 14.5), (12.4, 14.5), 0.95), rod((13.5, 9.7), (11.5, 19.4), 1.05)]


def new_frame_folder():
    return pic([frame_panels(), cube()])


def new_3d_layer():
    """A box seen from above a corner, and the plus of a new layer."""
    rim = [(11.0, 3.6), (18.6, 7.4), (18.6, 15.2), (11.0, 19.0), (3.4, 15.2), (3.4, 7.4)]
    return pic([path(rim, 1.1, True), path([(3.4, 7.4), (11.0, 11.2), (18.6, 7.4)], 1.0), rod((11.0, 11.2), (11.0, 19.0), 1.0), plus_disc((18.55, 18.55), clear=1.0)])


def cube_3d():
    top = [(12.0, 3.4), (20.0, 7.4), (12.0, 11.4), (4.0, 7.4)]
    return pic([poly(top), path([(4.0, 7.4), (4.0, 16.4), (12.0, 20.5), (20.0, 16.4), (20.0, 7.4)], 1.1), rod((12.0, 11.4), (12.0, 20.4), 1.1)])


def sphere_3d():
    c = (12.0, 12.0)
    belt = [(12.0 + 8.0 * math.cos(math.radians(a)), 12.0 + 2.9 * math.sin(math.radians(a))) for a in range(0, 181, 12)]
    return pic([ring(c, 8.4, 1.1), path(belt, 1.0), dot((8.9, 7.8), 1.3)])


def prism_3d():
    top = [(7.6, 3.8), (16.4, 3.8), (20.2, 6.6), (16.4, 9.4), (7.6, 9.4), (3.8, 6.6)]
    return pic([path(top, 1.0, True), path([(3.8, 6.6), (3.8, 17.2), (7.6, 20.2), (16.4, 20.2), (20.2, 17.2), (20.2, 6.6)], 1.0), rod((7.6, 9.4), (7.6, 20.0), 1.0), rod((16.4, 9.4), (16.4, 20.0), 1.0)])


def pyramid_3d():
    return pic([path([(12.0, 3.6), (20.6, 16.2), (13.6, 20.4), (3.4, 16.8)], 1.1, True), poly([(12.0, 4.4), (13.4, 19.6), (4.4, 16.6)])])


def plane_3d():
    return pic([poly([(6.4, 4.6), (17.6, 7.2), (17.6, 20.0), (6.4, 16.6)])])


def polygon_3d():
    return pic([path([(12.0 + 8.6 * math.sin(math.radians(a)), 12.0 - 8.6 * math.cos(math.radians(a))) for a in range(0, 360, 60)], 1.2, True)])


def small_camera(c, s=1.0):
    """A camera from its side: its body and the horn of its lens, `s` as large about c."""
    body = box(4.2, 7.4, 14.0, 16.6, 1.4)
    horn = poly([(14.8, 11.0), (20.2, 7.6), (20.2, 16.4), (14.8, 13.0)])
    return moved(scaled(flat([body, horn]), s, (12.2, 12.0)), c[0] - 12.2, c[1] - 12.0)


def small_cube(c, s=1.0):
    """A block seen from above a corner, its top filled."""
    top = poly([(12.0, 3.4), (20.0, 7.4), (12.0, 11.4), (4.0, 7.4)])
    rim = path([(4.0, 7.4), (4.0, 16.4), (12.0, 20.5), (20.0, 16.4), (20.0, 7.4)], 1.1 / s)
    return moved(scaled(flat([top, rim, rod((12.0, 11.4), (12.0, 20.4), 1.1 / s)]), s), c[0] - 12.0, c[1] - 12.0)


def four_ways(reach=9.4, size=3.0):
    """Arrowheads pointing out of the middle, up, down and to both sides."""
    c = 12.0
    return [arrowhead((c, c - reach), (0, -1), size), arrowhead((c, c + reach), (0, 1), size),
            arrowhead((c - reach, c), (-1, 0), size), arrowhead((c + reach, c), (1, 0), size)]


def camera_3d():
    return pic([small_camera((12.0, 12.0))])


def light_3d():
    rays = [rod((12.0 + 5.6 * math.cos(a), 12.0 + 5.6 * math.sin(a)), (12.0 + 8.9 * math.cos(a), 12.0 + 8.9 * math.sin(a)), 1.2)
            for a in (math.radians(k * 45) for k in range(8))]
    return pic([dot((12.0, 12.0), 3.6), rays])


def turn_camera_3d():
    return pic([small_camera((12.0, 12.0), 0.55), arc_arrow((12.0, 12.0), 8.3, 200, 330, 1.1), arc_arrow((12.0, 12.0), 8.3, 20, 150, 1.1)])


def move_camera_3d():
    return pic([small_camera((12.0, 12.0), 0.55), four_ways()])


def camera_near_3d():
    return pic([small_camera((9.0, 12.0), 0.68), rod((18.8, 6.4), (18.8, 17.6), 1.2), arrowhead((18.8, 3.2), (0, -1), 3.4), arrowhead((18.8, 20.8), (0, 1), 3.4)])


def move_plane_3d():
    return pic([small_cube((12.0, 12.0), 0.48), four_ways()])


def turn_view_3d():
    def oval(a0, a1, upright):
        pts = [(8.4 * math.cos(math.radians(a)), 3.4 * math.sin(math.radians(a))) for a in range(a0, a1 + 1, 12)]
        return path([(12.0 + (y if upright else x), 12.0 + (x if upright else y)) for x, y in pts], 1.1)
    return pic([oval(0, 180, False), oval(0, 180, True), arrowhead((20.6, 9.2), (0.1, -1), 3.2), arrowhead((9.4, 3.4), (-1, -0.1), 3.2), dot((12.0, 12.0), 1.8)])


def turn_plane_3d():
    return pic([edge(8.6, 8.6, 15.4, 15.4, 1.1), arc_arrow((12.0, 12.0), 8.4, -60, 235, 1.1)])


def turn_space_3d():
    belt = [(12.6 + 7.8 * math.cos(math.radians(a)), 16.6 + 3.4 * math.sin(math.radians(a))) for a in range(-20, 185, 12)]
    return pic([small_cube((12.6, 9.2), 0.62), path(belt, 1.1), arrowhead((4.6, 13.2), (0.1, -1), 3.2)])


def snap_move_3d():
    return pic([small_cube((12.0, 9.4), 0.7), rod((3.2, 20.2), (20.8, 20.2), 1.3), arrowhead((5.2, 18.4), (0, 1), 3.0), arrowhead((18.8, 18.4), (0, 1), 3.0)])


def snap_3d():
    return pic([small_cube((8.6, 8.6), 0.62), magnet()])


def object_list_3d():
    return pic([[rod((9.0, y), (20.4, y), 1.3) for y in (5.6, 12.0, 18.4)], [box(3.6, y - 1.7, 7.0, y + 1.7) for y in (5.6, 12.0, 18.4)]])


def focus_target():
    return pic([ring((12.0, 12.0), 6.2, 1.2), dot((12.0, 12.0), 1.9), rod((12.0, 2.8), (12.0, 7.4), 1.2), rod((12.0, 16.6), (12.0, 21.2), 1.2), rod((2.8, 12.0), (7.4, 12.0), 1.2), rod((16.6, 12.0), (21.2, 12.0), 1.2)])


def ground_3d():
    return pic([small_cube((12.0, 7.6), 0.5), rod((12.0, 13.2), (12.0, 16.4), 1.2), arrowhead((12.0, 19.0), (0, 1), 3.2), rod((4.0, 20.4), (20.0, 20.4), 1.4)])


def reset_scale_3d():
    return pic([edge(3.6, 8.4, 15.6, 20.4, 1.1), box(3.6, 14.6, 9.4, 20.4), rod((20.2, 3.8), (13.4, 10.6), 1.2), arrowhead((11.6, 12.4), (-1, 1), 3.6)])


def reset_rotation_3d():
    return pic([small_cube((12.0, 12.6), 0.46), arc_arrow((12.0, 12.0), 8.4, 250, -40, 1.1)])


def object_launcher():
    return pic([small_cube((12.0, 8.2), 0.6), edge(3.4, 16.0, 20.6, 21.0, 1.0), [dot((x, 18.5), 0.8) for x in (7.2, 10.4, 13.6, 16.8)]])


POINTER_3D = [(6.0, 3.6), (18.4, 13.0), (12.6, 13.8), (15.4, 19.4), (12.9, 20.6), (10.2, 15.0), (6.0, 18.8)]


def pickable_3d():
    return pic([poly(POINTER_3D)])


def unpickable_3d():
    return pic([path(POINTER_3D, 1.0, True), cut([rod((3.0, 6.2), (20.4, 20.0), 2.8)]), rod((3.0, 6.2), (20.4, 20.0), 1.2)])


def light_side_3d():
    """The light's ball half lit: from the front or from behind."""
    half = [(12.0, 12.0)] + [(12.0 + 7.4 * math.cos(math.radians(a)), 12.0 + 7.4 * math.sin(math.radians(a))) for a in range(-90, 91, 10)]
    return pic([ring((12.0, 12.0), 7.9, 1.1), poly(half)])


def perspective_ruler():
    square = [poly(corners([(2.85, 2.85), (12.15, 2.85), (12.15, 3.8), (3.9, 12.15), (2.85, 12.15)], [1.2, 0, 0, 0, 0])), cut([tri((4.95, 5.1), (8.7, 4.7), (4.85, 8.45))])]
    web = [rod((15.05, 2.9), (5.85, 12.1), 1.1), tri((5.2, 12.7), (7.9, 10.0), (8.0, 13.1)), rod((6.9, 11.9), (13.3, 18.4), 1.1), rod((11.4, 6.3), (16.0, 11.0), 1.1), rod((16.3, 11.8), (6.9, 21.1), 1.1),
           dot((16.55, 11.5), 1.5), rod((7.0, 11.5), (20.3, 11.55), 0.55), rod((11.5, 6.2), (11.55, 20.2), 0.55)]
    return pic([square, web, plus_disc((18.55, 18.55), clear=0.9)])


# ---- the layer palette (its pictures are drawn smaller than the menus') ----

def sheet_open(fold_tint=0.25):
    """A layer: a sheet with its lower left corner folded, its right side and foot open at the lower right."""
    return [tint([(4.6, 13.6), (9.0, 18.3), (4.6, 18.3)], fold_tint), path(corners([(11.9, 18.4), (4.3, 18.4), (4.4, 5.5), (17.25, 5.5), (17.35, 13.0)], [0, 1.8, 1.6, 1.6, 0], closed=False), 1.05),
            rod((4.2, 13.4), (9.3, 18.4), 1.05)]


def small_plus(c=(16.4, 17.35)):
    return plus_disc(c, 3.47, 2.55, 1.05, 0.97)


def new_raster():
    return pic([sheet_open(), small_plus()], 16)


def new_vector():
    box_ = corners([(10.85, 7.95), (14.25, 9.8), (14.3, 14.3), (10.55, 15.8), (7.35, 13.9), (7.4, 9.8)], 0.4)
    return pic([sheet_open(), path(box_, 0.95, True), path([(7.6, 9.9), (10.95, 11.55), (13.9, 9.9)], 0.75), rod((10.95, 11.3), (10.75, 15.5), 0.75), small_plus()], 16)


def new_folder():
    out = corners([(3.35, 17.4), (3.3, 5.65), (8.0, 5.45), (9.4, 7.45), (16.2, 7.55), (16.1, 13.4)], [0, 0.9, 0.6, 0.4, 0.9, 0], closed=False)
    return pic([path(out, 1.05), poly(corners([(3.1, 8.95), (16.55, 9.0), (16.55, 18.0), (3.1, 17.9)], [0, 0, 0, 0.8])), cut([box(12.4, 15.0, 17.5, 18.5)]), small_plus((16.2, 17.45))], 16)


def transfer_down():
    front = corners([(9.4, 4.5), (18.45, 4.55), (18.35, 13.45), (9.5, 13.55)], 1.7)
    back = path(corners([(9.2, 10.45), (3.45, 10.6), (3.45, 19.55), (12.15, 19.4), (12.35, 17.9)], [0, 1.45, 1.8, 0.8, 0], closed=False), 0.95)
    turn = path([(13.45, 12.0), (13.4, 13.9)] + bent((10.65, 13.7), 2.7, 0, 90, 6) + [(8.8, 16.6)], 1.0)
    return pic([back, path(front, 0.95, True), tint_slab(11.95, 7.0, 15.95, 11.0, 0.75), cut([box(11.9, 12.4, 14.85, 14.3)]), turn, tri((9.0, 13.85), (6.0, 16.6), (9.0, 18.85))], 16)


def apply_mask():
    back = path(corners([(16.1, 8.1), (15.9, 5.55), (4.15, 5.55), (4.15, 18.4), (10.2, 18.5)], [0, 1.4, 1.6, 1.6, 0], closed=False), 1.0)
    return pic([back, slab(10.6, 9.0, 20.55, 19.0, 2.05), cut([dot((15.6, 14.0), 2.5)]), rod((8.5, 12.5), (10.8, 12.5), 1.05), tri((8.55, 10.15), (5.6, 12.5), (8.55, 14.8))], 16)


def mask_slab():
    return [slab(4.0, 4.0, 20.0, 20.0, 1.1), cut([dot((12.0, 12.0), 4.5)])]


def mask_command():
    return pic(mask_slab())


def mask_on_off():
    c = (18.55, 18.55)
    return pic([mask_slab(), cut([dot(c, 6.0)]), dot(c, 4.5), cut([path([(16.1, 18.2), (18.6, 20.6), (22.4, 16.2)], 1.3)])])


def show_mask_area():
    lid = [(13.6, 20.2), (12.55, 19.3), (12.3, 18.4), (13.4, 17.2), (15.1, 15.35), (17.55, 15.45), (20.0, 15.55), (21.7, 17.2), (22.4, 18.4), (22.35, 19.3), (21.5, 20.2)]
    return pic([mask_slab(), cut([path(lid, 2.7), dot((17.55, 18.45), 3.2), poly(lid)]), small_eye((17.55, 18.45))])


def delete():
    return pic([path(corners([(9.65, 8.0), (9.45, 5.55), (14.3, 5.5), (14.6, 7.4)], [0, 1.2, 1.1, 0], closed=False), 1.0), rod((6.2, 7.5), (17.85, 7.55), 1.0),
                path(corners([(7.5, 7.4), (7.55, 18.5), (16.45, 18.4), (16.5, 7.4)], [0, 1.95, 1.95, 0], closed=False), 1.0), [rod((x, 9.0), (x, 16.75), 0.75) for x in (9.65, 11.97, 14.35)]], 16)


def layer_colour():
    front = corners([(4.8, 5.9), (14.65, 6.0), (14.6, 15.85), (4.75, 15.75)], 1.7)
    back = path(corners([(15.0, 9.0), (17.65, 9.0), (17.65, 18.85), (7.9, 18.85), (7.75, 16.1)], [0, 1.4, 1.6, 1.4, 0], closed=False))
    return pic([back, tint(front, 0.52), path(front, 1.1, True)], 16)


def border():
    return pic([ring((12, 12), 6.45, 0.5)], 16)


def eye():
    """An open eye: its upper lid, bent in at both ends, over a solid pupil."""
    lid = [(6.65, 13.6), (5.8, 12.95), (5.45, 11.4), (7.3, 9.5), (9.5, 8.3), (12.0, 7.85), (14.5, 8.3), (16.7, 9.5), (18.45, 11.3), (18.35, 12.75), (17.4, 13.6)]
    return pic([path(lid), dot((12.0, 11.9), 3.0)], 16)


# ---- the sub tool groups ----

def flash():
    c, pts = (12.0, 12.0), []
    for k in range(12):
        for a, r in ((-90 + 30 * k, 8.15), (-90 + 30 * k + 8, 5.9), (-90 + 30 * k + 15, 4.7), (-90 + 30 * k + 22, 5.9)):
            pts.append(bent(c, r, a, a, 1)[0])
    return pic([poly(pts)], 15)


def focus_lines():
    c = (12.0, 12.0)
    axis = [tri((10.95, 4.0), (13.05, 4.0), (12.0, 9.5))]
    corner_ = [poly([(3.9, 5.35), (5.3, 3.8), (9.6, 9.6)])]
    small = [tri((7.85, 4.0), (9.25, 4.0), (9.85, 6.6))]
    small += [tri((14.8, 4.0), (16.1, 4.0), (14.05, 6.8))]
    return pic([[turned(axis + corner_ + small, a, c) for a in (0, 90, 180, 270)]], 15)


def speed_lines():
    pts = [(4.0, 4.25)]
    for k in range(3):
        y = 4.2 + 5.12 * k
        pts += [(20.8, y + 0.8), (10.0, y + 1.8), (13.75, y + 2.5), (5.4, y + 3.5), (9.15, y + 4.45), (7.0, y + 5.12)]
    pts[-1] = (4.0, 19.85)
    return pic([poly(pts)], 15)


def tail_dots(n_top=8, n_side=3):
    return [box(x - 0.34, 4.75, x + 0.55, 5.55) for x in [6.4 + 2.02 * k for k in range(n_top)]] + [box(20.2, y - 0.32, 21.05, y + 0.57) for y in [7.02 + 2.02 * k for k in range(n_side)]]


def balloon_tail():
    """A balloon's tail pulled down from its edge, the balloon's other edges dots."""
    return pic([path([(4.4, 4.8), (4.8, 6.8), (6.0, 8.6), (7.9, 10.1), (10.0, 11.2), (12.55, 12.25), (12.1, 14.3), (10.9, 16.2), (9.1, 18.1), (7.2, 19.4), (5.6, 20.1), (8.6, 20.0),
                      (11.3, 19.3), (14.0, 18.0), (15.9, 16.2), (17.0, 14.6), (17.6, 13.15), (20.9, 13.15)], 1.05), tail_dots()], 16)


def frame_divide():
    top = path(corners([(5.65, 12.4), (5.65, 4.65), (18.8, 4.65), (18.7, 8.7)], [0, 1.2, 1.2, 0], closed=False), 1.0)
    low = path(corners([(5.65, 15.8), (5.65, 19.75), (18.7, 19.75), (18.8, 11.9)], [0, 1.2, 1.3, 0], closed=False), 1.0)
    return pic([top, low, cap((3.4, 13.25), (20.4, 8.3), 0.5), cap((3.6, 16.2), (20.8, 11.2), 0.5)], 16)


def group_thick_paint():
    return pic([poly(corners([(18.35, 2.9), (21.7, 6.2), (20.3, 7.8), (16.8, 14.2), (10.4, 7.4), (14.8, 5.3)], [0.4, 0.4, 0.6, 0, 0, 0.6])),
                path([(11.4, 7.6), (7.2, 10.3), (4.8, 12.9)], 1.0), path([(16.8, 13.2), (14.0, 17.5), (11.1, 20.0)], 1.0),
                poly([(3.4, 14.35), (5.0, 12.0), (6.7, 12.5), (7.3, 13.7), (8.8, 14.5), (9.9, 15.9), (11.0, 16.5), (11.7, 17.6), (12.9, 18.1), (11.7, 20.1), (10.1, 21.0)])], 15)


def group_background():
    blades = [[(7.1, 5.75), (9.5, 7.1), (10.9, 8.7), (12.3, 11.4), (13.2, 13.9), (13.95, 20.3), (11.6, 20.3), (9.9, 16.2), (9.0, 12.0), (8.2, 8.0)],
              [(19.6, 5.75), (17.7, 7.2), (15.7, 9.6), (14.2, 12.7), (14.2, 15.0), (14.8, 17.2), (14.8, 20.3), (15.3, 20.3), (16.2, 17.2), (17.4, 14.8), (17.6, 12.0), (18.2, 9.0)],
              [(3.85, 11.2), (6.5, 12.4), (8.3, 14.8), (9.4, 17.0), (10.4, 20.3), (7.3, 20.3), (6.7, 16.2), (5.6, 13.2)],
              [(22.65, 11.2), (20.3, 12.6), (18.4, 14.8), (17.1, 17.4), (16.4, 20.3), (19.4, 20.3), (20.0, 16.2), (21.1, 13.2)]]
    return pic([poly(b) for b in blades], 15)


def group_hatching():
    one = [rod((11.95, 2.9), (20.95, 11.9), 0.9), rod((7.3, 4.3), (19.85, 16.8), 0.9), rod((4.15, 7.2), (16.85, 19.9), 0.9), rod((2.7, 11.8), (12.35, 21.4), 0.9)]
    return pic([one, mirrored(one), dot((12, 3.05), 0.55), dot((20.95, 12), 0.5), dot((12, 20.95), 0.5), dot((3.05, 12), 0.5)], 15)


def group_ruled_line():
    return pic([[rod((3.0, y), (21.0, y), 0.95) for y in (5.95, 10.0, 14.0, 18.05)]], 15)


# ---- the palettes' pictures ----

TAB_S, STRIP_S = 0.74, 0.877  # the palettes' tabs and the right icon strip show their pictures smaller


def big_pen():
    """The Tool palette's pencil."""
    return [rod((6.1, 18.1), (19.85, 4.35), 4.8), dot((19.8, 4.45), 2.42), tri((3.65, 17.3), (6.75, 20.5), (1.95, 22.3))]


def show_tools():
    return pic(big_pen(), 18, STRIP_S)


def tab_tool_group():
    tree = [path(corners([(22.6, 14.1), (13.75, 14.15), (13.75, 23.0), (22.6, 23.2)], [0, 2.2, 2.0, 0], closed=False), 1.15), rod((13.75, 18.6), (22.6, 18.6), 1.15), [dot((22.8, y), 1.65) for y in (14.1, 18.6, 23.0)]]
    return pic([moved(flat(big_pen()), 0.12, 0.07), cut([poly(corners([(26, 13.0), (12.4, 12.6), (12.0, 26), (26, 26)], [0, 3.2, 0, 0]))]), tree], 14, 0.83 * TAB_S)


def tab_tool_settings():
    return pic([rod((1.95, 8.9), (5.2, 9.0), 1.05), rod((9.2, 8.9), (22.05, 9.0), 1.1), dot((9.15, 8.9), 2.85), rod((1.95, 15.65), (12.0, 15.65), 1.1), rod((16, 15.6), (22.05, 15.65), 1.1),
                dot((16.0, 15.65), 2.85)], 14, TAB_S)


def tab_tool_sliders():
    """Two sliders standing side by side: the size's narrowing downward, its knob low; the opacity's
    even and fading downward, its knob high."""
    size = [poly(corners([(5.6, 4.0), (10.0, 4.0), (8.5, 20.2), (7.1, 20.2)], [1.2, 1.2, 0.5, 0.5])), cut([dot((7.8, 13.4), 3.05)]), dot((7.8, 13.4), 2.15)]
    fade = [shaded(corners([(13.2, 4.0), (15.6, 4.0), (15.6, 20.2), (13.2, 20.2)], 0.9), (0, 10.5), (0, 20.2), (1.0, 0.25)), cut([dot((14.4, 8.7), 3.05)]), dot((14.4, 8.7), 2.15)]
    return pic([size, fade], 14, TAB_S)


def brush_size():
    """Two rings run together, the second bigger, an arrow both ways across them."""
    a, b = (6.25, 12.3), (15.4, 12.3)
    return [path(bent(a, 5.6, 58, 300, 26), 1.15), path(bent(b, 7.95, 198, 502, 36), 1.15), rod((5.5, 12.25), (14.5, 12.35), 1.15), tri((2.85, 12.35), (6.35, 9.5), (6.35, 14.95)),
            tri((13.7, 7.15), (13.7, 17.4), (19.3, 12.35))]


def tab_brush_size():
    return pic(brush_size(), 14, TAB_S)


def show_brush_size():
    return pic(brush_size(), 18, STRIP_S)


def tab_colour_wheel():
    sq = corners([(6.95, 7.35), (17.1, 7.3), (17.05, 17.45), (6.95, 17.45)], 1.1)
    return pic([ring((11.95, 12.4), 9.65, 0.63), shaded(sq, (7.7, 16.6), (15.9, 8.5), (1.1, 0.0)), path(sq, 1.2, True)], 14, TAB_S)


def tab_colour_slider():
    out = []
    for k in range(3):
        y = 6.75 * k
        out += [path(corners([(3.65, 7.8 + y), (3.65, 3.95 + y), (20.55, 3.95 + y), (20.45, 7.85 + y)], [0, 1.1, 1.1, 0], closed=False), 1.15),
                shaded([(9.0, 4.4 + y), (20.0, 4.2 + y), (20.0, 7.95 + y), (9.0 + 1.0, 7.85 + y)], (9.6, 0), (20.6, 0), (0.05, 0.85)), tri((4.75, 9.1 + y), (7.05, 5.6 + y), (9.15, 8.9 + y))]
    return pic(out, 14, TAB_S)


def tab_colour_set():
    xs, ys = [(4.1, 8.55), (9.7, 14.3), (15.45, 19.85)], [(4.5, 8.95), (10.05, 14.7), (15.85, 20.25)]
    share = [[0, 1, 0.5], [0.3, 0, 0.3], [1, 0.51, 0]]
    cells = [tint_slab(xs[i][0], ys[j][0], xs[i][1], ys[j][1], share[j][i]) for j in range(3) for i in range(3) if 0 < share[j][i] < 1]
    block = [slab(3.0, 3.35, 21.0, 21.4, 1.45), cut([box(a, c, b, d) for j, (c, d) in enumerate(ys) for i, (a, b) in enumerate(xs) if share[j][i] < 1])]
    return pic([block, cells, box(10.8, 11.2, 13.2, 13.55)], 14, TAB_S)


def tab_intermediate():
    def b(x, y):
        return corners([(x, y), (x + 6.8, y), (x + 6.9, y + 6.9), (x, y + 6.9)], 1.4)
    tl, tr, bl, br = b(2.9, 3.2), b(14.3, 3.2), b(2.9, 14.65), b(14.3, 14.65)
    return pic([rod((10.0, 6.85), (14.0, 6.65), 1.1), rod((10.0, 18.0), (14.0, 18.0), 1.1), rod((6.35, 10.4), (6.35, 14.4), 1.2), rod((17.55, 10.4), (17.75, 14.4), 1.2), path(tl, 1.15, True),
                tint(tr, 0.5), path(tr, 1.25, True), tint(bl, 0.5), path(bl, 1.15, True), poly(br, 0.5)], 14, TAB_S)


def tab_approximate():
    back = path(corners([(6.65, 8.0), (6.95, 3.9), (20.4, 4.0), (20.4, 8.0)], [0, 1.8, 1.8, 0], closed=False), 1.15)
    front = corners([(3.45, 7.25), (20.4, 7.25), (20.4, 20.9), (3.45, 20.9)], [1.8, 0.2, 1.8, 1.8])
    return pic([shaded([(6.6, 7.3), (20.4, 7.3), (20.4, 20.0), (19.5, 20.9), (6.6, 20.9)], (8.7, 18.4), (18.2, 8.8), (1.0, 0.0)), back, path(front, 1.05, True), rod((6.75, 7.0), (6.75, 20.9), 1.0)], 14, TAB_S)


def tab_colour_history():
    sep = [rod((a, y), (b, y), 1.15) for a, b in ((3.6, 7.0), (17.0, 20.4)) for y in (7.3, 10.65, 14.1, 17.5)]
    return pic([tint_slab(6.9, 3.9, 17.1, 8.95, 0.5), box(6.9, 8.9, 17.1, 15.85), tint_slab(6.9, 15.6, 17.1, 20.9, 0.27), edge(3.5, 3.95, 20.5, 20.8, 1.8, 1.15), rod((6.85, 4.0), (6.95, 20.9), 1.15),
                rod((17.15, 4.0), (17.05, 20.9), 1.15), sep], 14, TAB_S)


def tab_navigator():
    back = path(corners([(4.4, 7.2), (2.65, 7.8), (2.65, 20.8), (17.9, 20.9), (18.5, 19.0)], [0, 1.4, 1.7, 1.4, 0], closed=False), 1.15)
    return pic([back, edge(4.85, 3.9, 21.8, 18.65, 1.9, 1.1), tint_slab(6.55, 5.6, 20.05, 17.0, 0.48)], 18, STRIP_S)


def tab_sub_view():
    hills = [(5.8, 15.6), (9.2, 12.6), (11.25, 14.35), (14.75, 10.65), (18.0, 13.9), (18.0, 18.4), (5.8, 18.4)]
    return pic([tint(hills, 0.53), edge(3.5, 3.95, 20.5, 20.85, 1.8, 1.15), path([(5.85, 4.0), (5.65, 18.7), (18.3, 18.7), (18.3, 4.0)], 1.0)], 18, STRIP_S)


def tab_layer():
    return pic(layers_three(), 14, 1.11 * TAB_S)


def tab_layer_property():
    sheets_ = [path(corners([(15.2, 12.3), (20.8, 8.3), (12, 2.55), (3.3, 8.35), (11.3, 13.95)], [0, 1.2, 2.0, 1.02, 0], closed=False), 1.15), rod((17.8, 10.4), (20.4, 12.1), 1.15),
               path(corners([(5.8, 10.7), (3.4, 12.4), (11.35, 17.95)], [0, 1.0, 0], closed=False), 1.15), path(corners([(5.6, 14.7), (3.55, 16.45), (11.6, 22.1)], [0, 0.9, 0], closed=False), 1.12)]
    marks = [ring((15.45, 15.8), 1.85, 0.42), tint_disc((21.1, 15.8), 2.25, 0.74), [dot(p, 0.72) for p in ((14.1, 20.05), (16.8, 20.05), (15.45, 21.4), (14.1, 22.75), (16.8, 22.75))],
             path([(19.3, 19.55), (22.9, 19.6), (23.0, 23.1), (19.25, 23.1)], 0.9, True)]
    return pic([sheets_, marks], 14, TAB_S)


def tab_history():
    a = path([(6.0, 5.0), (15.7, 5.05)] + bent((15.55, 10.1), 5.1, -90, 90, 14) + [(8.0, 15.3)], 1.12)
    b = path([(16.0, 9.5), (8.4, 9.5)] + bent((8.4, 14.65), 5.1, 270, 90, 14) + [(17.9, 19.7)], 1.1)
    return pic([a, b, dot((8.0, 15.25), 0.55), dot((16.0, 9.5), 0.55), tri((1.9, 4.95), (6.3, 1.85), (6.3, 8.5)), tri((17.65, 16.4), (17.65, 22.9), (22.05, 19.7))], 14, TAB_S)


def tab_information():
    return pic([ring((12.0, 12.3), 9.6, 0.56), dot((12.0, 7.2), 2.25), box(10.3, 11.1, 13.7, 19.1)], 14, TAB_S)


def timeline():
    thin = [tint([(x - 0.28, 4.2), (x + 0.3, 4.2), (x + 0.25, 20.5), (x - 0.3, 20.5)], 0.5) for x in (10.3, 14.85, 18.2)]
    keys = [poly([(12.6 - 2.3, y), (12.5, y - 2.35), (12.7 + 2.3, y), (12.5, y + 2.1)]) for y in (9.0, 15.75)]
    return pic([thin, edge(3.55, 3.85, 20.45, 20.75, 1.8, 1.15), rod((6.85, 4.0), (6.95, 20.7), 1.15), keys], 18, STRIP_S)


def material_folder():
    """A folder: a solid tab over its outline."""
    return [path(corners([(2.45, 4.6), (2.4, 20.8), (21.55, 20.8), (21.55, 6.2), (11.5, 6.2)], [0, 1.6, 1.4, 1.6, 0], closed=False), 1.1),
            poly(corners([(1.85, 3.4), (10.4, 3.4), (12.8, 6.75), (2.05, 6.75)], [1.5, 0.9, 0.3, 0]))]


def material_pattern():
    share = [[1, 1, 0.5], [0.5, 1, 0.77], [1, 0.77, 1]]
    return pic([material_folder(), [tint_disc((x, y), 1.3, share[j][i]) for j, y in enumerate((9.0, 13.4, 17.7)) for i, x in enumerate((7.5, 11.8, 16.1))]], 18, STRIP_S)


def material_body():
    body = [(7.7, 12.9), (8.55, 13.1), (9.3, 14.7), (9.8, 16.3), (10.2, 19.0), (6.3, 19.0), (6.3, 16.5), (6.8, 14.9)]
    side = [(13.2, 11.9), (11.6, 13.6), (11.2, 15.8), (11.3, 17.0), (12.0, 18.8)]
    return pic([material_folder(), dot((8.1, 11.4), 2.0), poly(body), path(bent((14.1, 10.6), 2.35, 125, 415, 14), 0.9), path(side, 0.95), path([(28.25 - x, y) for x, y in side], 0.85)], 18, STRIP_S)


def material_head():
    skull = [(9.4, 16.0), (6.8, 15.8), (7.6, 13.2), (7.4, 11.4), (8.2, 9.1), (9.9, 7.5), (12.3, 7.1), (14.6, 7.6), (16.3, 9.2), (16.6, 11.0), (16.3, 12.8)]
    ear = [(14.6, 12.2), (16.9, 12.8), (17.0, 13.9), (16.5, 15.3), (15.5, 16.1), (14.6, 16.4), (14.8, 18.2), (15.5, 20.7)]
    chin = [(7.9, 16.1), (8.1, 18.2), (8.8, 18.7), (10.4, 18.8), (11.8, 18.4), (13.4, 17.3)]
    return pic([material_folder(), path(smooth(skull, (1,), 2), 1.1), path(ear, 1.05), path(chin, 1.15), path([(9.1, 13.6), (9.8, 12.5), (12.3, 12.5)], 0.95), tint([(10.5, 19.2), (13.0, 18.1), (12.2, 20.6), (10.6, 20.6)], 0.5)],
               18, STRIP_S)


def material_pose():
    side = [(12.0, 10.4), (14.2, 10.35), (17.5, 10.15), (17.5, 10.8), (13.5, 12.2), (13.6, 15.3), (15.2, 19.05), (13.3, 18.85), (12.0, 15.85)]
    return pic([material_folder(), dot((11.8, 8.85), 1.6), poly(side + [(24 - x, y) for x, y in side[::-1]])], 18, STRIP_S)


# ---- the tool settings' choices ----

def square_behind():
    return [slab(5.4, 5.4, 15.4, 15.4, 1.1), cut([slab(9.35, 9.4, 21, 21, 2.1)])]


def sel_new():
    return pic(slab(6.1, 6.1, 17.95, 17.95, 0.7), 15)


def sel_add():
    return pic([square_behind(), slab(10.45, 10.45, 19.4, 19.4, 0.9), cut([cap((12.5, 14.85), (17.3, 14.85), 0.53), cap((14.85, 12.5), (14.85, 17.3), 0.53)])], 15)


def sel_remove():
    return pic([square_behind(), edge(10.9, 10.95, 18.9, 18.9, 0.8), cap((13.0, 14.85), (16.8, 14.85), 0.55)], 15)


def sel_intersect():
    a = path(corners([(14.8, 8.4), (15.0, 5.9), (5.9, 5.9), (5.9, 14.75), (8.4, 14.95)], [0, 1.3, 1.3, 1.1, 0], closed=False))
    return pic([a, path([(24.8 - x, 24.85 - y) for x, y in corners([(14.8, 8.5), (15.0, 6.1), (5.9, 5.9), (5.9, 14.95), (8.4, 14.95)], [0, 1.3, 1.3, 1.3, 0], closed=False)]), slab(9.35, 9.4, 15.45, 15.4, 0.2)], 15)


def lasso_single():
    loop = [(12.05, 20.1), (10.3, 19.95), (7.75, 19.1), (6.05, 17.15), (5.55, 14.8), (5.95, 13.0), (7.3, 11.25), (9.4, 10.55), (11.0, 10.35), (11.85, 9.25), (12.5, 7.75), (13.05, 6.6), (14.15, 5.5), (16.1, 4.95),
            (17.8, 5.5), (19.1, 6.8), (19.5, 8.2), (19.5, 12.55)]
    return pic([path(smooth(loop, (), 2)), [box(x - 0.55, y - 0.67, x + 0.5, y + 0.29) for x, y in ((19.55, 14.2), (18.5, 15.15), (17.5, 16.15), (16.5, 17.15), (15.55, 18.2), (14.6, 19.2), (13.6, 20.2))]], 15)


def lasso_multi():
    loop = [(8.4, 19.45), (6.2, 18.4), (5.1, 16.7), (4.85, 14.9), (5.4, 12.8), (6.8, 11.4), (8.5, 10.8), (10.6, 10.6), (11.4, 9.1), (11.9, 7.9), (12.8, 6.2), (14.4, 5.35), (15.2, 5.15), (17.1, 5.6), (18.4, 6.9), (19.0, 8.8)]
    return pic([path(smooth(loop, (), 2)), [box(x - 0.55, y - 0.52, x + 0.5, y + 0.52) for x, y in ((18.9, 10.3), (16.9, 11.3), (14.9, 16.25), (9.95, 19.25), (11.9, 19.25), (13.9, 19.25))],
                slab(12.4, 11.75, 15.4, 14.7, 0.2), slab(15.4, 17.45, 18.3, 20.5, 0.2)], 15)


def aspect_ratio():
    c = (12.25, 12.6)
    return pic([tint_disc(c, 7.4, 0.26), path(bent(c, 7.2, 180, 270, 10), 1.0), rod((2.65, 12.45), (7.6, 12.4), 1.07), rod((12.05, 3.2), (12.05, 7.9), 1.05),
                cut([path([(18.75, 11.4), (11.7, 20)], 3.2)]), rod((18.1, 12.3), (11.75, 19.7), 1.0), ring((12.55, 13.9), 1.5, 0.5), ring((17.5, 17.85), 1.45, 0.53)], 15)


def aspect_length():
    c = (9.7, 10.05)
    p = path([(11.0, 20.1), (11.0, 13.5), (13.9, 13.5)] + bent((13.5, 15.0), 1.5, -90, 90, 6) + [(11.2, 16.5)], 1.02)
    return pic([tint(rounded_pts(4.5, 5.0, 18.5, 18.6, 3.7), 0.26), path([(4.75, 10.6)] + bent(c, 4.85, 180, 270, 10) + [(10.1, 5.05)], 1.1), rod((2.65, 10.55), (7.5, 10.5), 1.0),
                rod((10.05, 3.1), (10.0, 8.0), 1.0), p, rod((14.5, 14.9), (18.65, 19.7), 1.0), rod((18.8, 15.1), (14.75, 19.7), 1.0)], 15)


def refer_all():
    # the three sheets flatter and closer together than the menus'
    top = corners([(12, 5.6), (18.6, 10.3), (12, 15.0), (5.4, 10.3)], [1.4, 0.9, 1.4, 0.9])
    low = corners([(7.1, 12.2), (5.3, 13.2), (12, 17.9), (18.7, 13.2), (16.9, 12.2)], [0, 0.9, 1.4, 0.9, 0], closed=False)
    return pic([path(top, 1.0, True), path(low), moved(flat(path(low)), 0, 2.9)], 15)


def refer_selected():
    return pic([tint([(5.6, 14.6), (10.0, 18.9), (5.6, 18.9)], 0.25), edge(5.5, 5.9, 18.5, 18.85, 1.8), rod((5.75, 14.1), (10.5, 18.9), 1.05), path([(8.6, 11.0), (11.25, 13.75), (16.5, 8.1)], 1.2)], 15)


def refer_folder():
    out = corners([(5.8, 18.75), (5.7, 5.5), (11.0, 5.35), (12.6, 7.6), (20.2, 7.7), (20.3, 18.7)], [1.0, 1.0, 0.6, 0.4, 1.0, 1.0])
    return pic([path(out, 1.2, True), poly(corners([(5.1, 9.3), (20.7, 9.2), (20.9, 19.0), (5.1, 18.8)], [0, 0, 1.0, 1.0]))], 15, 0.89)


def scaling(outline_, head, shaft, square, shade_=None):
    out = [tint(shade_, 0.25)] if shade_ else []
    x, y = head
    return pic(out + [path(outline_), tri((x, y), (x + 4.0, y), (x, y + 4.05)), rod((x + 1.6, y + 1.6), shaft, 1.0), slab(*square, 0.2)], 15)


def scale_rect():
    return scaling([(4.7, 19.0), (4.65, 5.5), (18.0, 5.5)], (6.1, 7.0), (13.95, 14.8), (13.1, 13.95, 18.1, 19.0))


def scale_round():
    return scaling([(5.95, 19.0), (5.95, 12.2)] + bent((12.55, 12.2), 6.7, 180, 270, 10) + [(19.35, 5.55)], (8.5, 8.1), (15.3, 14.9), (14.35, 13.95, 19.4, 19.0))


def scale_darkest():
    edge_ = [(8.25, 18.75), (8.2, 11.5), (14.2, 5.5), (21.7, 5.5)]
    return scaling(edge_, (11.7, 8.9), (17.7, 14.8), (16.65, 13.8, 21.75, 18.9), [(8.9, 18.95), (8.9, 11.5), (14.4, 6.0), (21.8, 6.0), (21.6, 18.85)])


def grad_line():
    half = path(corners([(5.95, 9.9), (5.95, 5.45), (18.85, 5.5), (18.85, 9.9)], [0, 1.55, 1.5, 0], closed=False))
    return pic([half, path([(x, 24.75 - y) for x, y in corners([(5.95, 9.9), (5.85, 5.4), (18.8, 5.45), (18.85, 9.9)], [0, 1.8, 1.5, 0], closed=False)]), rod((4.45, 12.45), (18.9, 12.35), 0.55),
                rod((4.6, 12.4), (7.35, 12.35), 0.9), rod((5.95, 10.85), (5.9, 13.95), 1.1), dot((18.9, 12.4), 1.25)], 15)


def middle_mark(c):
    return [rod((c[0] - 1.4, c[1]), (c[0] + 1.5, c[1]), 0.85), rod((c[0], c[1] - 1.5), (c[0], c[1] + 1.6), 1.05)]


def grad_circle():
    c = (12.35, 12.4)
    return pic([ring(c, 6.95, 0.5), middle_mark(c), rod(c, (19.2, 19.2), 0.5), dot((19.35, 19.35), 1.25)], 15)


def grad_ellipse():
    c = (12.65, 12.4)
    return pic([path([(c[0] + 7.95 * math.cos(math.radians(a)), c[1] + 5.95 * math.sin(math.radians(a))) for a in range(0, 360, 10)], 1.0, True), middle_mark(c), rod(c, (19.95, 17.7), 0.5), dot((20.15, 17.85), 1.25)], 15)


def edge_bars(shares, x=5.05):
    """Four upright bars, the outer ones round at the outer side, each at its share of the ink."""
    out = []
    for k, s in enumerate(shares):
        a = x + 3.92 * k
        pts = corners([(a, 4.5), (a + 2.95, 4.6), (a + 2.95, 19.3), (a, 19.3)], [1.6 if k == 0 else 0, 1.6 if k == 3 else 0, 1.6 if k == 3 else 0, 1.6 if k == 0 else 0])
        out.append(poly(pts) if s >= 1 else tint(pts, s))
    return pic(out, 15)


def edge_none():
    return edge_bars([0.5, 0.5, 1, 1])


def edge_repeat():
    return edge_bars([0.5, 1, 0.5, 1])


def edge_reverse():
    return edge_bars([0.5, 1, 1, 0.5])


def edge_not_draw():
    cells = [(5.3, 4.6), (7.25, 6.55), (5.3, 8.5), (7.25, 10.5), (5.3, 12.45), (7.25, 14.5), (5.3, 16.5), (16.2, 4.6), (18.1, 6.55), (16.2, 8.5), (18.1, 10.5), (16.15, 12.45), (18.1, 14.5), (16.15, 16.5)]
    mid_ = tint(corners([(9.15, 4.8), (12.25, 4.6), (12.2, 19.3), (9.2, 19.3)], [1.6, 0, 0, 1.6]), 0.5)
    return pic([[tint_slab(x, y, x + 1.95, y + 1.95, 0.5) for x, y in cells], cut([box(9.2, 4, 16.2, 20)]), mid_, poly(corners([(13.15, 4.6), (16.15, 4.8), (16.2, 19.2), (13.1, 19.4)], [0, 1.8, 1.6, 0]))], 15)


def letter_b():
    outer = [(6.85, 6.0), (7.5, 5.3), (13.9, 5.3), (16.1, 5.9), (17.5, 7.7), (17.8, 9.9), (17.3, 11.2), (16.6, 11.9), (17.7, 13.2), (18.3, 15.1), (18.0, 17.0), (16.6, 18.6), (14.6, 19.3), (7.5, 19.3), (6.85, 18.6)]
    return pic([poly(outer), cut([poly(corners([(9.85, 7.1), (14.6, 7.5), (14.6, 11.4), (9.85, 11.2)], [0, 1.6, 1.8, 0])), poly(corners([(9.85, 13.3), (15.1, 13.3), (15.2, 17.3), (9.85, 17.4)], [0, 1.8, 2.0, 0]))])], 15)


def letter_i():
    return pic([cap((10.6, 5.95), (16.45, 5.9), 0.53), cap((7.7, 18.8), (13.3, 18.8), 0.6), poly([(11.9, 5.8), (14.8, 6.2), (12.1, 18.9), (9.2, 18.5)])], 15)


def letter_u():
    return pic([path([(8.75, 5.3), (8.75, 12.6)] + bent((12.8, 12.85), 4.0, 180, 0, 12) + [(16.8, 5.3)], 2.0), cap((6.4, 18.75), (19.2, 18.75), 0.53)], 15)


def letter_s():
    top = [(16.75, 9.1), (16.1, 7.5), (14.5, 6.4), (12.8, 6.15), (10.7, 6.5), (9.1, 7.8), (8.9, 10.2), (10.0, 11.1), (11.6, 11.9)]
    low = [(8.5, 15.5), (8.95, 17.0), (10.5, 18.25), (13.0, 18.65), (15.3, 18.1), (16.7, 16.6), (16.8, 14.4), (15.3, 14.0)]
    return pic([path(top, 1.6), path(low, 1.6), rod((4.8, 11.9), (20.6, 11.9), 1.0)], 15)


def align_rows(spans):
    return pic([cap((a + 0.5, y), (b - 0.5, y), 0.47) for (a, b), y in zip(spans, (6.5, 9.5, 12.5, 15.45, 18.5))], 15)


def align_left():
    return align_rows([(6.2, r) for r in (21.1, 13.7, 15.7, 18.6, 11.65)])


def align_centre():
    return align_rows([(12.8 - h, 12.8 + h) for h in (7.95, 3.5, 4.5, 7.0, 2.5)])


def align_right():
    return align_rows([(l, 21.05) for l in (6.1, 13.55, 11.5, 8.6, 15.6)])


def letter_a(x, top=9.2, foot=18.6, half=3.85):
    return [rod((x - 0.12, top), (x - half, foot), 1.35), rod((x + 0.12, top), (x + half, foot), 1.35), rod((x - 2.3, 15.85), (x + 2.3, 15.95), 1.4), dot((x, top + 0.3), 0.75)]


def text_horizontal():
    return pic([rod((5.6, 7.25), (18.0, 7.35), 0.9), tri((17.55, 4.9), (20.45, 7.35), (17.55, 9.7)), rod((5.7, 10.3), (11.7, 10.3), 1.07), rod((5.6, 13.25), (10.6, 13.3), 1.0), rod((5.6, 16.2), (9.3, 16.3), 0.9),
                letter_a(14.95)], 15)


def text_vertical():
    return pic([letter_a(9.05), rod((8.1, 5.8), (8.0, 7.4), 0.85), rod((11.0, 5.8), (11.05, 8.1), 0.95), rod((14.0, 6.0), (14.0, 14.9), 1.07), rod((17.0, 5.9), (17.0, 18.0), 0.88), tri((14.55, 17.85), (19.4, 17.8), (17.0, 20.75))], 15)


def figure_rect():
    return pic(edge(4.45, 4.35, 19.55, 19.45, 1.1), 15)


def figure_ellipse():
    return pic(ring((12, 12), 8.55, 0.5), 15)


def figure_polygon():
    return pic(path(corners([(12.0, 2.85), (19.5, 7.3), (19.55, 16.5), (12.0, 21.0), (4.45, 16.5), (4.5, 7.3)], 1.85), 1.0, True), 15)


def unlocked():
    return pic([path([(6.75, 10.9), (6.8, 8.5)] + bent((9.3, 8.55), 2.47, 180, 360, 10) + [(11.82, 11.0)]), slab(9.4, 10.6, 17.15, 16.65, 0.9)], 13)


# ---- the colour settings' ways of picking ----

def small_ring(c):
    return [cut([dot(c, 2.0)]), ring(c, 1.5, 0.55)]


def pick_square():
    sq = corners([(6.0, 6.0), (18.85, 6.0), (18.75, 18.8), (6.0, 18.8)], 1.7)
    return pic([tint(sq, 0.52), path(sq, 1.2, True), small_ring((9.9, 9.9))], 19)


def pick_wheel():
    sq = [(8.8, 8.8), (15.85, 9.0), (15.85, 15.85), (9.0, 15.85)]
    return pic([ring((12.4, 12.4), 6.95, 0.5), tint(sq, 0.5), path(sq, 0.85, True), small_ring((8.85, 8.9))], 19)


def pick_disc():
    c = (12.3, 12.3)
    return pic([tint_disc(c, 6.9, 0.5), ring(c, 6.95, 0.5), small_ring((9.8, 9.8))], 19)


def pick_grid():
    xs, ys = [(6.5, 9.8), (10.45, 14.35), (15.0, 18.25)], [(6.5, 10.0), (10.45, 14.35), (14.8, 18.25)]
    share = [[0, 1, 0.75], [0.5, 0, 0.5], [1, 0.75, 0]]
    cells = [tint_slab(xs[i][0], ys[j][0], xs[i][1], ys[j][1], share[j][i]) for j in range(3) for i in range(3) if 0 < share[j][i] < 1]
    return pic([slab(5.4, 5.4, 19.4, 19.4, 1.45), cut([box(a, c, b, d) for j, (c, d) in enumerate(ys) for i, (a, b) in enumerate(xs) if share[j][i] < 1]), cells, box(11.35, 11.35, 13.35, 13.4)], 19)


def pick_strip():
    holes = [box(a, y, a + 1.55, y + 1.5) for a in (6.6, 16.6) for y in (6.6, 9.9, 13.2, 16.5)]
    return pic([slab(5.4, 5.3, 19.4, 19.3, 1.45), cut([holes, box(9.5, 6.4, 15.25, 10.2), box(9.45, 14.3, 15.35, 18.2)]), tint_slab(9.3, 6.4, 15.5, 10.4, 0.5), tint_slab(9.3, 14.1, 15.5, 18.3, 0.25)], 19)


def pick_wheel_hls():
    c = (12.1, 12.3)
    return pic([ring(c, 6.7, 0.75), path(corners([(9.7, 7.4), (17.5, 12.3), (9.5, 17.3)], 0.2), 1.0, True)], 19)


def wrench():
    pts = [(7.65, 6.55), (9.0, 5.75), (9.9, 5.7), (11.85, 5.7), (13.8, 7.2), (14.7, 8.7), (14.9, 10.6), (15.3, 12.4), (18.7, 15.85), (19.0, 16.4), (18.4, 17.45), (17.2, 18.5), (16.5, 18.6), (13.0, 15.1), (11.5, 14.5),
           (10.0, 14.5), (8.1, 13.9), (6.4, 12.15), (5.85, 9.7), (6.1, 9.0), (9.6, 11.3), (10.5, 11.3), (11.45, 10.9), (11.25, 8.95)]
    return pic(path(smooth(pts, (0, 13, 19, 23), 2, True), 1.0, True), 14)


# ---- the rest ----

def clip():
    """Clip to the layer below: the layer under dimmed, the clipped one solid where it lies over it, the rest of its
    edge dashed."""
    under = [tint(corners([(5.0, 9.4), (15.1, 9.4), (14.9, 19.35), (5.0, 19.2)], [2.0, 0, 2.2, 2.2]), 0.5), cut([slab(6.95, 4.0, 21.0, 17.35, 1.9)])]
    ends = [path(corners([(8.5, 9.7), (8.7, 6.2), (10.0, 5.8)], [0, 1.2, 0], closed=False)), path(corners([(17.0, 5.75), (18.05, 6.2), (18.6, 7.3)], [0, 1.2, 0], closed=False)),
            path(corners([(18.55, 14.3), (18.05, 15.45), (17.0, 15.85)], [0, 1.2, 0], closed=False))]
    return pic([under, poly(corners([(8.05, 9.25), (14.9, 9.3), (15.1, 16.2), (8.15, 16.15)], [0, 2.1, 0.2, 0.4])), ends, [rod((x, 5.8), (x + 2.0, 5.8)) for x in (11.0, 13.9)],
                [rod((18.45, y), (18.45, y + 1.8)) for y in (8.5, 11.45)], rod((15.0, 15.65), (15.8, 15.85))], 16)


def lock():
    return pic([path([(9.7, 10.8), (9.6, 8.5)] + bent((12.05, 8.5), 2.55, 180, 360, 10) + [(14.6, 10.8)]), slab(7.1, 10.45, 17.1, 18.3, 1.45)], 16)


def pen_edit():
    return pic([poly([(7.45, 14.2), (15.5, 6.1), (17.8, 8.2), (9.6, 16.4)]), dot((16.5, 7.3), 1.45), tri((7.0, 15.0), (8.8, 16.9), (5.8, 17.95)), cap((6.0, 18.35), (18.75, 18.4), 0.53)], 15)


def refer_reference():
    return scaled(reference(), 16 / 15)


def colour_add():
    drop_ = [(16.0, 12.8), (14.9, 10.0), (13.3, 7.8), (11.0, 5.2), (8.25, 8.1), (6.4, 11.0), (6.0, 12.9), (6.1, 14.4), (7.1, 16.35), (9.1, 17.8), (11.2, 18.15), (12.95, 17.6)]
    return pic([path(smooth(drop_, (3,))), plus_disc((17.4, 17.1), 3.47, 2.55, 1.02)], 14)


def colour_replace():
    box_ = [path(corners([(9.95, 8.05), (7.4, 8.45), (7.5, 18.05), (17.35, 18.1), (17.35, 8.35), (14.95, 8.15)], [0, 1.4, 1.55, 1.7, 1.3, 0], closed=False), 1.02)]
    return pic([box_, path([(5.1, 5.15), (9.6, 5.15)] + bent((9.3, 8.3), 3.15, -90, 0, 6) + [(12.35, 11.2)], 1.05), tri((9.9, 10.6), (14.75, 10.65), (12.45, 13.6))], 14)


def select_rectangle():
    return pic(dashes(4.45, 4.45, 19.55, 19.55, w=0.93), 16)


def tone():
    xs, ys = [7.05, 9.5, 12.0, 14.5, 16.95], [7.05, 9.5, 12.0, 14.5, 16.95]
    return pic([[dot((x, y), 1.17) for i, x in enumerate(xs) for j, y in enumerate(ys) if (i + j) % 2 == 0]], 16)


def open_board():
    """A clipboard's clip and the foot of its board, the rest behind what lies in front of it."""
    return [poly(corners([(14.0, 11.6), (14.0, 9.3), (20.05, 9.4), (20.05, 11.7)], [0.2, 0.8, 0.8, 0.2])), dot((17.05, 9.35), 1.85), cut([dot((17.05, 9.15), 0.85)]),
            path(corners([(12.5, 17.5), (12.7, 19.3), (21.5, 19.1), (21.5, 9.9)], [0, 1.2, 1.1, 0], closed=False), 0.95)]


def cut_paste():
    s = [[(5.9, 4.9), (6.6, 3.0), (7.4, 3.4), (11.4, 9.6), (9.8, 11.8)], [(17.1, 2.8), (18.1, 5.0), (9.8, 19.8), (8.9, 15.6)], [(14.2, 14.1), (15.5, 15.3), (14.6, 18.6), (12.6, 16.6)]]
    blades = [poly([(6.3 + (x - 7.45) * 0.8, 14.5 + (y - 18.0) * 0.79) for x, y in p]) for p in s]
    rings = [cut([dot((x, 14.45), 1.9)]) + [ring((x, 14.5), 1.85, 0.5)] for x in (6.4, 13.6)]
    return pic([open_board(), cut([poly([(14.0, 13.0), (16.6, 13.0), (16.6, 17.0), (12.0, 17.2)])]), blades, rings])


def copy_paste():
    back = path(corners([(6.4, 14.3), (4.7, 13.9), (4.65, 4.15), (12.65, 4.2), (12.65, 7.0)], [0, 1.2, 1.1, 1.1, 0], closed=False), 1.0)
    return pic([back, open_board(), cut([box(13.0, 8.0, 15.2, 13.0)]), slab(6.2, 6.7, 14.15, 16.65, 1.25), [cut([cap((8.2, y), (12.15, y), 0.47)]) for y in (9.15, 11.65, 14.15)]])


def menu():
    return pic([slab(5.05, y - 1.0, 18.95, y + 1.0, 0.53) for y in (7.0, 12.0, 17.0)])


def support():
    """A round speech balloon's outline open at its upper right, an arrow leaving there, a question mark in it."""
    c = (12.1, 11.8)
    balloon = path(bent(c, 7.55, -26, 112, 18) + [(4.5, 20.3), (6.1, 16.4)] + bent(c, 7.55, 158, 302, 18))
    mark = [(9.15, 9.4), (10.1, 7.8), (11.2, 7.5), (12.0, 7.35), (14.0, 7.8), (14.95, 9.2), (14.7, 10.2), (13.5, 11.4), (12.2, 12.5), (12.2, 13.4)]
    out = tint([(16.55, 7.8), (16.15, 7.1), (19.3, 3.85), (17.3, 3.75), (17.1, 2.65), (21.2, 2.7), (21.3, 6.55), (20.1, 6.95), (20.1, 4.7)], 0.75)
    return pic([balloon, path(mark, 1.7), dot((12.1, 15.8), 1.2), out])


def flip_v():
    return pic([tri((7.2, 4.5), (16.9, 4.4), (12.0, 10.9)), rod((5.6, 12.0), (18.4, 12.0), 0.88), path([(12.05, 14.0), (8.1, 19.0), (15.9, 19.0)], 1.1, True)], 14)


def rotate_left():
    c = (12.85, 11.85)
    return pic([arc(c, 5.5, -165, 89, 0.5), tri((4.85, 10.8), (10.3, 10.85), (7.35, 15.3))], 14)


def rotate_right():
    return mirrored(rotate_left())


def reset_rotation():
    c = (12.35, 12.5)
    return pic([path([c, (12.3, 5.6)], 0.85), path([(12.7, 6.4)] + bent(c, 6.5, -84, 180, 26), 0.95), dot(c, 2.0), [dot(p, 0.6) for p in ((9.85, 6.5), (7.75, 7.9), (6.3, 10.0))]], 14)


# ---- commands the captures don't show: the same lines, corners and badges ----

def delete_command():
    return pic([path(corners([(9.65, 8.0), (9.45, 5.55), (14.3, 5.5), (14.6, 7.4)], [0, 1.2, 1.1, 0], closed=False), 1.0), rod((6.2, 7.5), (17.85, 7.55), 1.0),
                path(corners([(7.5, 7.4), (7.55, 18.5), (16.45, 18.4), (16.5, 7.4)], [0, 1.95, 1.95, 0], closed=False), 1.0), [rod((x, 9.0), (x, 16.75), 0.75) for x in (9.65, 11.97, 14.35)]], 17.99)


def group_layer():
    out = corners([(4.45, 18.5), (4.55, 4.5), (10.0, 4.4), (11.6, 6.45), (19.6, 6.5), (19.4, 13.5)], [0, 1.2, 0.8, 0.5, 1.4, 0], closed=False)
    return pic([path(out, 1.0), poly(corners([(4.05, 8.6), (19.9, 8.6), (19.9, 20.1), (4.05, 19.95)], [0, 0, 0, 1.0])), plus_disc((18.55, 18.55), clear=1.0)])


def paper():
    return pic([path(corners([(6.25, 15.7), (6.3, 3.95), (18.35, 3.9), (18.35, 20.1), (10.3, 20.05)], 1.35, closed=False)), fold(5.75, 20.8)])


def export_craft():
    """Our own file's kind: the pages, a brush's stroke across the front one."""
    return pic([pages(7.8, 13.9), poly([(8.9, 12.9), (10.4, 10.2), (13.4, 8.7), (19.4, 8.5), (19.6, 9.3), (15.6, 10.3), (13.2, 11.6), (11.2, 13.4), (9.6, 13.8)], 0.15)])


def export_pdf():
    return pic([pages(6.3, 14.8), word([('p', 8.05), ('d', 12.55), ('f', 17.2)])])


def new_text_layer():
    return pic([path(corners([(5.0, 7.6), (5.0, 4.5), (17.0, 4.5), (17.0, 7.6)], 0.2, closed=False), 1.3), rod((11.0, 4.5), (11.0, 18.4), 2.0), rod((8.4, 18.3), (12.9, 18.3), 1.2), plus_disc(clear=1.0)])


def edit_mask():
    return pic([mask_slab(), cut([cap((12.8, 20.2), (20.8, 12.2), 2.9)]), rod((14.7, 18.6), (20.4, 12.9), 2.65), dot((20.5, 12.8), 1.33), tri((13.6, 18.2), (15.15, 19.75), (12.5, 20.9))])


def lines_tones():
    xs = (13.5, 16.0, 18.5)
    return pic([path([(4.5, 17.4), (5.2, 12.8), (7.2, 9.4), (9.9, 6.6)], 1.1), path([(8.2, 19.4), (8.8, 15.4), (10.4, 12.2)], 1.1), [dot((x + (1.25 if j % 2 else 0), y), 0.95) for j, y in enumerate((5.0, 7.5, 10.0, 12.5, 15.0, 17.5))
                                                                                                            for x in xs if x + (1.25 if j % 2 else 0) < 20]])


def batch_export():
    turn = path([(13.0, 13.9), (18.4, 13.9)])
    return pic([pages(7.8, 19.0), cut([box(12.4, 11.2, 24, 16.6)]), turn, tri((18.2, 11.4), (22.2, 13.9), (18.2, 16.4))])


def quit_icon():
    return pic([path(corners([(13.5, 7.4), (13.5, 4.5), (4.5, 4.5), (4.5, 19.5), (13.5, 19.5), (13.5, 16.6)], [0, 1.5, 1.5, 1.5, 1.5, 0], closed=False)), rod((8.6, 12.0), (18.2, 12.0)), tri((18.0, 9.2), (22.0, 12.0), (18.0, 14.8))])


def share_log():
    return pic([page_open(4.5, 4.5, 16.5, 20.4, right=20.4), path([(16.5, 12), (16.5, 18.9), (15.2, 20.4), (9.0, 20.4)]), [rod((7.4, y), (b, y)) for y, b in ((8.4, 11.4), (11.4, 13.4), (14.4, 13.4))],
                cut([box(12.6, 2.6, 22, 10.6)]), rod((12.8, 10.2), (18.6, 4.4)), tri((15.6, 3.0), (21.0, 3.0), (21.0, 8.4))])


def window(band=7.0):
    return [edge(4.55, 4.5, 19.45, 19.45, 1.3), box(4.3, 4.9, 19.7, band)]


def reset_layout():
    d = (17.6, 17.6)
    return pic([window(), cut([dot(d, 5.6)]), path([(17.6, 13.2)] + bent(d, 4.4, -90, 182, 20), 0.95), dot(d, 1.45), path([d, (17.6, 13.2)], 0.9), dot((15.1, 13.9), 0.5), dot((13.7, 15.5), 0.5)])


def workspace(badge=None, clear=5.4):
    # a window with a palette's column down its left: Window > Workspace's pictures, a badge at the foot
    return [window(), rod((9.4, 7.0), (9.4, 19.4), 0.9)] + ([cut([dot((17.6, 17.6), clear)])] + badge if badge else [])


def workspace_register():
    return pic(workspace([rod((17.6, 13.8), (17.6, 21.4)), rod((13.8, 17.6), (21.4, 17.6))]))


def workspace_manage():
    return pic([window(), [[dot((7.7, y), 1.0), rod((10.6, y), (16.6, y), 1.1)] for y in (9.9, 13.2, 16.5)]])


def workspace_import_settings():
    ticks = [[edge(6.7, y - 1.9, 10.5, y + 1.9, 0.5), rod((12.7, y), (17.0, y), 1.1)] for y in (10.1, 15.7)]
    return pic([window(), ticks, path([(7.5, 10.0), (8.4, 11.0), (9.9, 9.0)], 0.9), path([(7.5, 15.6), (8.4, 16.6), (9.9, 14.6)], 0.9)])


def workspace_reload():
    d = (17.6, 17.6)
    return pic(workspace([path(bent(d, 3.7, -30, 250, 20), 1.1), tri((17.9, 11.4), (17.9, 16.4), (14.6, 13.6))]))


def workspace_import():
    return pic(workspace([rod((17.6, 12.6), (17.6, 18.4)), tri((14.4, 17.6), (20.8, 17.6), (17.6, 21.6))]))


def workspace_export():
    return pic(workspace([rod((17.6, 21.4), (17.6, 16.0)), tri((14.4, 16.8), (20.8, 16.8), (17.6, 12.8))]))


def workspace_illustration():
    # two columns at the left, a picture on the canvas
    return pic([window(), rod((7.6, 7.0), (7.6, 19.4), 0.9), rod((10.6, 7.0), (10.6, 19.4), 0.9), dot((16.6, 10.1), 1.3), tri((11.6, 18.2), (15.0, 12.6), (18.4, 18.2))])


def workspace_comic():
    # a column at each side, a page's frames on the canvas
    return pic([window(), rod((7.4, 7.0), (7.4, 19.4), 0.9), rod((16.6, 7.0), (16.6, 19.4), 0.9), box(9.2, 8.7, 14.8, 12.2), box(9.2, 13.6, 11.5, 17.9), box(12.7, 13.6, 14.8, 17.9)])


def layout_desktop():
    return pic([edge(3.5, 4.5, 20.5, 16.0, 1.3), rod((12, 16.0), (12, 19.4), 1.6), rod((7.8, 19.5), (16.2, 19.5))])


def layout_tablet():
    return pic([edge(5.5, 3.5, 18.5, 20.5, 1.5), rod((10.5, 18.2), (13.5, 18.2), 0.9)])


def command_bar():
    return pic([edge(4.55, 4.5, 19.45, 19.45, 1.3), rod((4.6, 9.5), (19.4, 9.5)), [box(x, 6.1, x + 2, 8.0) for x in (6.3, 9.6, 12.9)]])


def advanced_settings():
    # the button that opens it in the tool settings is a wrench (Lucide: wrench, mirrored)
    return mirrored(vendored('lucide', 'wrench', r=T, fit=17.0))


def hide_title_bar():
    return pic([path(corners([(4.5, 9.5), (4.5, 19.5), (19.5, 19.5), (19.5, 9.5)], [0, 1.5, 1.5, 0], closed=False)), rod((4.5, 10.0), (19.5, 10.0)), dashes(4.5, 4.5, 19.5, 7.4, ('br', 'bl', 'b0', 'b1', 'b2', 'l0', 'r0')),
                rod((12, 17.0), (12, 14.0)), tri((9.4, 14.6), (12, 11.8), (14.6, 14.6))])


def always_tabs():
    return pic([path(corners([(4.5, 9.5), (4.5, 19.5), (19.5, 19.5), (19.5, 9.5)], [1.2, 1.5, 1.5, 1.2]), 1.0, True), slab(4.0, 4.1, 11.4, 9.8, 1.0), path(corners([(12.9, 9.4), (12.9, 4.6), (19.5, 4.6), (19.5, 9.4)], [0, 1.2, 1.2, 0], closed=False))])


def tool_sliders():
    return pic([[edge(3.6, y - 1.6, 20.4, y + 1.6, 0.4), box(3.6, y - 1.6, x, y + 1.6)] for y, x in ((6.0, 14.5), (12.0, 9.5), (18.0, 17.0))])


def scroll_bar():
    return pic([window(), rod((15.5, 7.0), (15.5, 19.4)), slab(16.6, 8.6, 18.4, 13.4, 0.6)])


def pick_screen():
    # a screen on its stand with a drop of its colour (Tabler: droplet-plus's drop)
    drop_ = fitted(vendored('tabler', 'droplet-plus', r=T, skip=(2, 3)), 8.2, (12, 10.2))
    return [pic([edge(3.5, 3.5, 20.5, 17.0, 1.3), rod((12, 17.0), (12, 20.4), 1.6), rod((7.8, 20.5), (16.2, 20.5))]), drop_]


def close_doc():
    return pic(path([(15.2, 4.75), (7.5, 12.0), (15.05, 19.1)], 1.5))


def frame_panels_group():
    return pic(frame_panels(), 15)


def merge_down():
    back = path(corners([(9.4, 12.2), (9.5, 4.5), (18.45, 4.55), (18.35, 13.45), (11.8, 13.5)], [0, 1.6, 1.75, 1.6, 0], closed=False), 0.95)
    front = path(corners([(9.1, 10.55), (3.4, 10.5), (3.5, 19.5), (12.4, 19.45), (12.4, 15.0)], [0, 1.8, 1.8, 1.6, 0], closed=False), 0.95)
    return pic([back, front, rod((11.75, 11.15), (7.8, 15.1), 1.0), tri((6.0, 13.1), (10.0, 17.05), (5.85, 17.0))], 16)


def aa_none():
    return pic([box(5.8, 10.45, 19.8, 14.35), box(10.85, 5.4, 14.75, 19.4), box(7.75, 7.35, 17.8, 17.4)], 15)


def aa_weak():
    return pic(dot((12, 12), 6.95), 15)


def aa_middle():
    c = (12.0, 12.0)
    return pic([tint_disc(c, 7.45, 0.5), dot(c, 5.5)], 15)


def aa_strong():
    c = (12.0, 12.0)
    return pic([tint_disc(c, 8.5, 0.27), tint_disc(c, 6.6, 0.64), dot(c, 4.0)], 15)


def more_chevron():
    return pic(path([(6.55, 9.1), (12.15, 14.65), (17.75, 9.1)], 1.32), 24)


def colour_main():
    """The main colour chosen: its square before the other's."""
    return pic([edge(13.0, 13.0, 20.4, 20.4, 0.3), cut([box(3.6, 3.6, 19.2, 19.2)]), box(4.4, 4.4, 18.2, 18.2)], 15)


def colour_sub():
    return pic([box(4.4, 4.4, 12.0, 12.0), cut([box(8.8, 8.8, 21, 21)]), edge(9.9, 9.9, 20.4, 20.4, 0.3)], 15)


def colour_own():
    return pic(box(5.0, 5.0, 19.0, 19.0), 15)


# ---- the tool palette's and the layer marks, their numbers settled on the larger captures ----

def tool_airbrush():
    # a spray bottle: a solid domed top over a body's outline, a solid nozzle on top, and the mist a
    # staggered grid of dots fanning out to its upper left (measured: 27 x 28 px of ink)
    x0, x1, top, waist, foot = 8.25, 20.1, 11.25, 16.2, 20.6
    cx, rx = (x0 + x1) / 2, (x1 - x0) / 2 + T
    dome_y = 15.3
    dome = [poly([(cx + rx * math.cos(math.radians(a)), dome_y + (dome_y - top) * math.sin(math.radians(a)))
                  for a in range(180, 361, 10)] + [(cx + rx, waist), (cx - rx, waist)], 0.03)]
    body = line([(x0, waist - 0.3), (x0, foot), (x1, foot), (x1, waist - 0.3)], T)
    nozzle = [box(12.7, 5.2, 15.75, 10.15, 0.8)]
    mist = []
    for col, (x, rows) in enumerate(((3.8, (3.2, 6.2, 9.25, 12.2)), (6.2, (4.7, 7.75, 10.7)), (8.75, (6.2, 9.25)),
                                     (11.2, (7.75,)))):
        for k, y in enumerate(rows):
            small = col == 0 and k % 2 == 1
            mist.append(dot((x, y), 0.75 if small else 0.77))
    return dome + body + nozzle + mist


def tool_downloads():
    # the tool palette's first slot: a ring round a solid arrow pointing down (measured: the ring
    # 27 px across in a 1.5 px line, the arrow's shaft 3 px wide, its head 12 px wide)
    return [ring((12, 12), 8.45, T), box(11.05, 8.0, 12.95, 12.9, 0.0), poly([(9.0, 12.2), (15.0, 12.2), (12.0, 16.3)], 0.2)]


def tool_selection():
    # a lasso: a loop leaning back, its lower right a run of three short dashes, a small loop of the
    # rope at its lower left and the rope's end running off along the bottom (measured: 27 px of ink)
    c, rx, ry, lean = (12.57, 10.63), 8.35, 6.8, math.radians(-26.7)

    def at(t):
        x, y = rx * math.cos(math.radians(t)), ry * math.sin(math.radians(t))
        return (c[0] + x * math.cos(lean) - y * math.sin(lean), c[1] + x * math.sin(lean) + y * math.cos(lean))
    loop = line([at(102 + 279.5 * k / 48) for k in range(49)], T)
    dashes = []
    for t0 in (397.9, 419.85, 440.6):
        dashes += line([at(t0 + 5.2 * k / 4) for k in range(5)], T)
    knot = [ring((9.45, 15.9), 2.05, T)]
    rope = line([(12.1, 16.7), (10.9, 19.1), (8.5, 20.2), (3.5, 20.4)], 0.53)
    return loop + dashes + knot + rope


def tool_liquify():
    # a rounded frame round a grid: a line down its left third and two across, the line down its
    # middle pushed out to the right in a bow (the picture pushed about; measured: 27 px of ink)
    x0, x1, rad = 3.65, 20.5, 2.85
    out = rounded_frame(x0, x0, x1, x1, rad, T)
    out += [cap((8.6, x0), (8.6, x1), T), cap((x0, 8.6), (x1, 8.6), T), cap((x0, 15.6), (x1, 15.6), T)]
    half = [(12.55, 3.65), (12.8, 5.0), (14.2, 6.55), (15.9, 8.0), (17.05, 9.4), (17.55, 11.0), (17.55, 12.02)]
    bow = half + [(x, 24.14 - y) for x, y in reversed(half[:-1])]
    return out + line(bow, T)


def tool_operation():
    # an object and a pointer: a box seen from above one corner, its near edges solid and its hidden
    # ones dimmed, a solid pointer over its lower right with a gap round it (measured: 25 x 27 px)
    top, ul, ur, near = (10.8, 3.85), (4.85, 6.9), (16.75, 6.85), (10.8, 9.9)
    ll, lr, bottom, back = (4.85, 14.3), (16.9, 14.2), (10.8, 17.3), (10.8, 11.3)
    hidden = [dim_line(top, near, 0.59, T), dim_line(back, ll, 0.69, T), dim_line(back, lr, 0.49, T)]
    edges = line([top, ur, lr, bottom, ll, ul], T, True) + [cap(ul, near, T), cap(ur, near, T), cap(near, bottom, T)]
    pointer = [(14.45, 12.05), (14.45, 20.15), (16.4, 17.55), (18.1, 21.15), (19.55, 20.55), (17.7, 16.8), (21.05, 16.85)]
    return hidden + edges + cut(poly(pointer, 0.25 + 1.1)) + [poly(pointer, 0.24)]

def tool_decoration():
    # two solid four-point sparkles with long thin points: a big one at the upper left, a small one at
    # the lower right (measured: 26 px of ink)
    return [poly(sparkle_pts((10.0, 9.85), 7.2, 0.21), 0.17), poly(sparkle_pts((17.0, 16.8), 3.55, 0.31), 0.07)]


def tool_ruler():
    # a set square: a solid right-angled triangle, its right angle at the upper left, a triangle cut out
    # of its middle (measured: 26 px of ink, the band round the hole 3.3 px wide)
    r = 0.5
    outer = [(3.4 + r, 3.25 + r), (21.2 - r * 2.61, 3.45 + r), (3.45 + r, 21.0 - r * 2.21)]
    hole = [(6.5, 6.4), (13.9, 6.45), (6.5, 13.85)]
    return [poly(outer, r)] + cut(poly(hole, 0.15))

def tool_text():
    # a capital A in a heavy line: two legs meeting in a flat top, a bar across (measured: 23 x 27 px,
    # the legs 4 px across)
    c, y0, y1, top, foot, leg, r = 12.0, 3.25, 20.8, 1.1, 7.6, 2.2, 0.1
    k = (foot - top) / (y1 - y0)
    left = [(c - top, y0), (c + top, y0), (c - foot + leg, y1), (c - foot, y1)]
    bar = [(c - top - k * (14.6 - y0), 14.9), (c + top + k * (14.6 - y0), 14.85), (c + top + k * (17.1 - y0), 17.2),
           (c - top - k * (17.1 - y0), 17.15)]
    return [poly(left, r), poly([(2 * c - x, y) for x, y in reversed(left)], r), poly(bar, r)]

def tool_move():
    # a solid open hand, its four fingers spread a little with gaps between them and its thumb out to
    # the upper left (measured: 24 x 25 px)
    fingers = [cap((9.75, 11.4), (8.6, 6.25), 0.97), cap((12.2, 11.4), (12.15, 5.35), 0.88), cap((14.8, 11.4), (15.4, 6.1), 1.0),
               cap((17.3, 12.4), (18.7, 9.25), 1.05)]
    palm = [(8.9, 11.4), (18.1, 11.8), (17.6, 13.6), (16.6, 15.6), (15.9, 17.6), (15.0, 19.4), (13.9, 20.25), (11.5, 20.15),
            (10.0, 19.6), (8.5, 17.6), (7.6, 15.6), (6.3, 14.2)]
    thumb = [cap((7.9, 14.4), (5.0, 12.0), 1.15)]
    return [poly(palm, 0.3)] + fingers + thumb

def tool_balloon():
    # an oval speech balloon, its tail an outline at its lower left: from the rim out to a point and
    # back in along a curve (measured: 27 x 23 px)
    c, rx, ry = (12.5, 10.5), 8.45, 6.45
    at = lambda a: (c[0] + rx * math.cos(math.radians(a)), c[1] + ry * math.sin(math.radians(a)))
    rim = line([at(120 + 335 * i / 56) for i in range(57)], T)
    point = (5.55, 18.95)
    tail = line(bend(at(95), (9.3, 18.9), point) + bend(point, (7.3, 18.2), at(120))[1:], T)
    return rim + tail

def draft():
    # a pen's nib pointing down, its top solid down to a heart's top (a big round lobe, a small one
    # and a tooth between them), its point solid, and from its point a scribble running off to the
    # right in a loop (measured on the layer palette: 21 x 20 px)
    x0, x1, top, knee, tip = 5.85, 12.45, 5.0, 10.6, (9.1, 18.85)
    nib = [(x0, top), (x1, top), (x1, knee), tip, (x0, knee)]
    solid = poly([(x0, top), (x1, top), (x1, 9.7)] + arc_pts((11.75, 9.7), 0.5, 360, 200) + [(10.15, 10.45)] +
                 arc_pts((8.0, 9.1), 1.25, 340, 180) + [(x0, 9.1)], 0.0)
    point = poly([(7.45, 14.4), (10.9, 14.4), tip], 0.03)
    scribble = line([tip, (11.3, 18.3), (14.55, 18.6), (15.4, 18.15), (14.45, 16.45), (13.65, 16.0), (13.5, 15.95),
                     (13.05, 15.5), (14.85, 15.3), (16.35, 15.35), (18.15, 16.25), (19.1, 17.15)], 0.55)
    return [solid, point] + line(nib, 0.55, True) + scribble


def reference():
    # a lighthouse: a solid tower narrowing upward, a lamp room's posts between a roof and a gallery,
    # a small cap on the roof and two beams out from each side (measured on the layer palette: 21 x
    # 20 px)
    c = 11.97
    tower = [poly([(c - 1.15, 10.2), (c + 1.2, 10.1), (c + 3.25, 19.2), (c - 3.2, 19.15)], 0.05)]
    room = [cap((c - 3.3, 6.25), (c + 3.3, 6.25), 0.5), cap((c - 3.1, 10.0), (c + 2.8, 9.7), 0.5),
            cap((c - 1.55, 6.25), (c - 1.65, 9.8), 0.53), cap((c + 1.7, 6.25), (c + 1.65, 9.8), 0.53),
            poly([(c - 1.0, 6.0), (c + 1.0, 6.0), (c, 4.95)], 0.25)]
    beams = []
    for k in (-1, 1):
        beams += [cap((c + k * 2.5, 6.25), (c + k * 7.35, 4.75), 0.55), cap((c + k * 2.2, 9.95), (c + k * 7.15, 11.45), 0.55)]
    return tower + room + beams


def lock_alpha():
    # a checker's dimmed squares (the clear pixels), a solid padlock over its lower left corner with a
    # gap round it (measured on the layer palette: 21 x 21 px, the squares 6 px a side)
    x0, y0, k = 6.36, 4.24, 4.44
    cells = [dim([(x0 + i * k, y0 + j * k), (x0 + (i + 1) * k, y0 + j * k), (x0 + (i + 1) * k, y0 + (j + 1) * k),
                  (x0 + i * k, y0 + (j + 1) * k)], 0.77) for i, j in ((0, 0), (2, 0), (1, 1), (0, 2), (2, 2))]
    body = box(4.15, 14.15, 11.85, 19.75, 0.93)
    shackle = [arc((8.05, 12.8), 2.4, 180, 360, 0.55), cap((5.85, 12.75), (5.75, 14.3), 0.45),
               cap((10.15, 12.95), (10.35, 14.3), 0.55)]
    gap = cut([box(3.7, 13.3, 12.9, 20.5, 1.4)] + [dict(q, r=q['r'] + 0.95) for q in shackle])
    return cells + gap + [body] + shackle


def duplicate():
    """Two round-cornered boxes, the back one open behind the front one, a plus in the front one."""
    return pic([path(corners([(15.3, 8.3), (15.3, 5.55), (5.65, 5.55), (5.65, 15.4), (8.3, 15.4)], [0, 1.3, 1.3, 1.3, 0], closed=False)), edge(8.6, 8.6, 18.5, 18.5, 1.3),
                rod((10.6, 13.5), (16.5, 13.5)), rod((13.55, 10.55), (13.55, 16.45))], 14)


def justified(a, b):
    """Four whole lines of text and the last from a to b."""
    return pic([cap((x0 + 0.45, y), (x1 - 0.45, y), 0.47) for (x0, x1), y in zip([(4.65, 19.35)] * 4 + [(a, b)], (6.0, 9.0, 12.0, 15.0, 18.0))], 15)


def justify_left():
    return justified(4.65, 10.7)


def justify_centre():
    return justified(9.0, 15.0)


def justify_right():
    return justified(13.3, 19.35)


def justify_all():
    return justified(4.65, 19.35)


# ---- small controls, their lines as thin against their size as measured ----

def chevron(direction, size=4.2, c=(12, 12), r=0.6):
    dx, dy = direction
    tip = (c[0] + dx * size / 2, c[1] + dy * size / 2)
    a = (c[0] - dx * size / 2 - dy * size, c[1] - dy * size / 2 + dx * size)
    b = (c[0] - dx * size / 2 + dy * size, c[1] - dy * size / 2 - dx * size)
    return [cap(a, tip, r), cap(tip, b, r)]


def chevrons(direction):
    dx, _ = direction
    return chevron(direction, 3.8, (12 - dx * 2.6, 12)) + chevron(direction, 3.8, (12 + dx * 2.6, 12))


def chevrons_v(dy):
    """Two chevrons one over the other, pointing up (dy -1) or down (1)."""
    return chevron((0, dy), 3.8, (12, 12 - dy * 2.6)) + chevron((0, dy), 3.8, (12, 12 + dy * 2.6))


def check():
    # the menus' tick, as heavy
    return moved(scaled(menu_tick(), 1.15), -0.55, 0)


def close():
    return [cap((5.7, 5.7), (18.3, 18.3), 0.6), cap((18.3, 5.7), (5.7, 18.3), 0.6)]


def quick_access():
    """A ring with a pointer's arrow in it aimed at its upper left, the arrow's shaft running out over
    the ring's lower right (things to hand at once)."""
    head = [(8.3, 8.3), (15.1, 9.4), (9.4, 15.1)]
    return pic([ring((11.6, 11.6), 8.7), poly(head, 0.3), rod((11.4, 11.4), (20.6, 20.6), 2.0)])


def material_illustration():
    """A folder holding a five-pointed star (the illustrations' material palette)."""
    star = [(12.0 + (4.7 if k % 2 == 0 else 2.0) * math.sin(math.radians(36 * k)), 13.9 - (4.7 if k % 2 == 0 else 2.0) * math.cos(math.radians(36 * k))) for k in range(10)]
    return pic([material_folder(), poly(star, 0.2)], 18, STRIP_S)


def material_cube():
    """A folder holding a box seen from above a corner (the 3D material palette)."""
    rim = [(12.0, 9.3), (16.1, 11.3), (16.1, 16.2), (12.0, 18.2), (7.9, 16.2), (7.9, 11.3)]
    return pic([material_folder(), path(rim, 0.95, True), path([(7.9, 11.3), (12.0, 13.3), (16.1, 11.3)], 0.9), rod((12.0, 13.3), (12.0, 18.2), 0.9)], 18, STRIP_S)


def dock_width():
    """Two upright edges, an arrow between them pointing out to each (the dock's width kept)."""
    return pic([rod((4.4, 5.0), (4.4, 19.0), 1.6), rod((19.6, 5.0), (19.6, 19.0), 1.6), cap((9.4, 12.0), (14.6, 12.0)),
                arrowhead((6.6, 12.0), (-1, 0), 3.3), arrowhead((17.4, 12.0), (1, 0), 3.3)])


def lock_height():
    """An arrow up and down beside a padlock (the palettes' heights kept)."""
    legs = [cap((x, 10.0), (x, 12.0), 0.85) for x in (13.1, 18.3)]
    return pic([cap((6.4, 8.6), (6.4, 15.4)), arrowhead((6.4, 4.6), (0, -1), 3.3), arrowhead((6.4, 19.4), (0, 1), 3.3),
                box(11.6, 12.0, 19.8, 19.2, 1.0), arc((15.7, 10.0), 2.6, 180, 360, 0.85)] + legs)


def magnifier():
    """A magnifying glass (a search field's)."""
    return pic([ring((10.3, 10.3), 5.7, 0.85), cap((14.9, 14.9), (19.6, 19.6), 1.15)])


def search_options():
    """Three lines, a knob on each at its own place (what a search looks through)."""
    return pic([[rod((3.6, y), (20.4, y), 1.1) for y in (6.6, 12.0, 17.4)], [dot((x, y), 2.3) for x, y in ((15.4, 6.6), (8.2, 12.0), (13.2, 17.4))]])


def folder_pane():
    """A window with a list down its left side (the folders shown beside the materials)."""
    return pic([edge(3.8, 5.0, 20.2, 19.0, 1.5, 1.2), rod((10.0, 5.0), (10.0, 19.0), 1.1), [rod((5.7, y), (8.2, y), 1.1) for y in (8.6, 12.0, 15.4)]])


def sort_list():
    """Four squares, the last an arrow down (how a list shows and in what order)."""
    return pic([[slab(x, y, x + 5.6, y + 5.6, 0.4) for x, y in ((4.6, 4.6), (13.4, 4.6), (4.6, 13.4))], rod((16.2, 13.0), (16.2, 17.0), 1.6), tri((12.8, 15.8), (19.6, 15.8), (16.2, 20.0))])


def tag_filter():
    """A label with its hole, a funnel over its corner (the tags a list is narrowed to)."""
    tag = corners([(3.4, 11.0), (8.2, 5.2), (19.8, 5.2), (19.8, 16.8), (8.2, 16.8)], 1.3)
    funnel = [(12.2, 12.6), (21.8, 12.6), (18.3, 16.8), (18.3, 21.4), (15.7, 20.0), (15.7, 16.8)]
    return pic([path(tag, 1.2, True), dot((8.6, 11.0), 1.4), cut([poly(funnel, 1.2)]), poly(funnel, 0.2)])


def open_out():
    """A box open at its upper right corner, an arrow going out through it (somewhere else opened)."""
    box_ = path(corners([(12.0, 6.0), (4.8, 6.0), (4.8, 19.2), (18.0, 19.2), (18.0, 12.0)], [0, 1.8, 1.8, 1.8, 0], closed=False), 1.2)
    return pic([box_, rod((10.4, 13.6), (19.0, 5.0), 1.2), path([(14.0, 4.4), (19.6, 4.4), (19.6, 10.0)], 1.2)])


def heart():
    """A solid heart (favourites)."""
    return pic([poly(corners([(12.0, 20.0), (4.2, 12.0), (4.2, 7.6), (6.6, 5.2), (9.6, 5.2), (12.0, 7.8), (14.4, 5.2), (17.4, 5.2), (19.8, 7.6), (19.8, 12.0)], [0.4, 1.6, 1.8, 1.6, 1.6, 0, 1.6, 1.6, 1.8, 1.6]))])


def save_picture():
    """A picture with hills in it before another one, an arrow coming down into it through its top (the
    work saved as a picture)."""
    back = edge(3.6, 4.6, 17.4, 18.2, 1.8, 1.3)
    front = [cut([slab(5.7, 6.7, 21.3, 21.5, 1.8)]), edge(6.4, 7.4, 20.6, 20.8, 1.8, 1.3)]
    hills = tint([(7.2, 20.1), (7.2, 17.4), (10.2, 14.6), (13.0, 17.0), (16.6, 13.6), (19.8, 16.6), (19.8, 20.1)], 0.55)
    arrow = [cut([slab(10.9, 2.0, 16.1, 13.6)]), rod((13.5, 2.0), (13.5, 14.0), 1.4),
             path([(9.9, 10.9), (13.5, 14.6), (17.1, 10.9)], 1.4)]
    return pic([back, front, hills, arrow])


def work_only():
    """A line from the lower left to the upper right, an open arrowhead at each end (the canvas to
    the whole screen)."""
    head = 4.2
    return pic([cap((5.6, 18.4), (18.4, 5.6)),
                cap((18.4, 5.6), (18.4 - head, 5.6)), cap((18.4, 5.6), (18.4, 5.6 + head)),
                cap((5.6, 18.4), (5.6 + head, 18.4)), cap((5.6, 18.4), (5.6, 18.4 - head))])


def switch_arrows():
    """Two arrows round a circle, one down at the upper right, one up at the lower left (leaving the
    upper left and lower right for the two tools they trade)."""
    w = 0.55
    return pic([arc((12.0, 12.0), 8.0, -80, -18, w), poly([(19.9, 14.0), (17.4, 10.3), (22.4, 10.3)], 0.15),
                arc((12.0, 12.0), 8.0, 100, 162, w), poly([(4.1, 10.0), (1.6, 13.7), (6.6, 13.7)], 0.15)])


def page_box(x0, y0, x1, y1, w=1.1, r=0.7):
    """A page's outline standing alone (a work's page, or a strip of them)."""
    return path(corners([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], r), w, True)


def story_information():
    """A page with a line of words and its number under it (what a work prints outside its pages)."""
    return pic([page_box(5.0, 3.2, 19.3, 16.4), rod((5.0, 19.9), (12.8, 19.9), 1.4), slab(16.2, 18.4, 19.3, 21.5, 0.6)])


def page_by_page():
    """Two pages side by side (a work's pages shown one by one)."""
    return pic([page_box(3.3, 6.0, 10.6, 18.2), page_box(13.7, 6.0, 21.0, 18.2)])


def strip(x0, x1, y0=3.0, y1=21.2):
    """Pages one under the other with only a line between them."""
    third = (y1 - y0) / 3
    return [tint_slab(x0, y0, x1, y1, 0.4, 0.7), page_box(x0, y0, x1, y1)] + [rod((x0, y0 + third * k), (x1, y0 + third * k), 0.9) for k in (1, 2)]


def webtoon_view():
    """A strip of pages (a webtoon's view)."""
    return pic([strip(7.6, 16.7)])


def export_webtoon():
    """A strip of pages with an arrow out of it."""
    return pic([strip(3.6, 11.2), rod((13.4, 12.1), (18.0, 12.1), 1.4), tri((17.4, 8.7), (21.6, 12.1), (17.4, 15.5))])


def webtoon_way(left):
    """Two strips with an arrow under them, the way they follow each other."""
    a, b, c = (4.0, 8.2, 20.3) if left else (20.3, 16.1, 4.0)
    return pic([page_box(4.4, 2.9, 10.4, 14.2), rod((4.4, 8.5), (10.4, 8.5), 0.9), page_box(13.9, 2.9, 19.9, 14.2), rod((13.9, 8.5), (19.9, 8.5), 0.9),
                rod((b, 18.7), (c, 18.7), 1.4), tri((b, 15.9), (a, 18.7), (b, 21.5))])


def split_list():
    """A round-cornered box cut across its middle, two short lines at the left of each half (a list
    in two panes)."""
    out = edge(4.0, 4.5, 20.0, 19.5, 1.8, 1.0) + [rod((4.0, 12.0), (20.0, 12.0), 1.0)]
    return pic(out + [rod((6.6, y), (9.0, y), 1.0) for y in (7.3, 9.5, 14.5, 16.7)])


def pin():
    """A push pin on the slant: a solid round head, a collar's outline, a needle down to the lower
    left (the palette stays out)."""
    head = [(13.6, 4.0), (20.0, 10.4), (17.4, 11.6), (12.4, 6.6)]
    collar = [(12.4, 6.6), (17.4, 11.6), (14.6, 15.4), (8.6, 9.4)]
    return pic([poly(head, 0.6), path(collar + [collar[0]], 1.6), cap((11.6, 12.4), (5.0, 19.0), 0.8)])


# ---- the Timeline palette's tool row (our own drawings of each button's idea) ----

def tl_sheet(x0=5.0, y0=5.0, x1=17.0, y1=17.0):
    """A cel: a sheet's outline with a dotted band along its top (a strip's sprocket holes)."""
    return [frame(x0, y0, x1, y1, T)] + [dot((x, y0 + 2.3), 0.55) for x in (x0 + 3.0, (x0 + x1) / 2, x1 - 3.0)]


def tl_plus():
    return [cut([dot((17.5, 17.5), 4.4)]), ring((17.5, 17.5), 3.3, T)] + plus_at((17.5, 17.5), 1.7, T)


def tl_graph():
    # a curve over a small grid in a box
    grid = [cap((4.5, y), (19.5, y), 0.25) for y in (9.5, 14.5)] + [cap((x, 4.5), (x, 19.5), 0.25) for x in (9.5, 14.5)]
    wave = path(smooth([(5.0, 15.5), (9.0, 8.0), (13.5, 14.0), (19.0, 7.0)]), 1.0)
    return [frame(4.5, 4.5, 19.5, 19.5, T)] + grid + [wave]


def tl_strip():
    # a strip of frames: an outline split down its middle, two keys on the middle line
    return [frame(5.5, 4.5, 18.5, 19.5, T), cap((9.0, 4.5), (9.0, 19.5), T), cap((15.0, 4.5), (15.0, 19.5), T),
            poly([(12, 7.4), (13.6, 9.0), (12, 10.6), (10.4, 9.0)]), poly([(12, 13.4), (13.6, 15.0), (12, 16.6), (10.4, 15.0)])]


def tl_new_timeline():
    return moved(scaled(tl_strip(), 0.85, (12, 12)), -1.5, -1.5) + tl_plus()


def tl_magnifier(plus):
    lens = [ring((10.5, 10.5), 5.3, T), cap((14.4, 14.4), (19.0, 19.0), 0.8), cap((7.8, 10.5), (13.2, 10.5), T)]
    return lens + ([cap((10.5, 7.8), (10.5, 13.2), T)] if plus else [])


def tl_triangle(left, x0, x1):
    tip, back = (x0, x1) if left else (x1, x0)
    return poly([(back, 6.0), (tip, 12.0), (back, 18.0)], 0.6)


def tl_go_start():
    return [box(5.0, 6.0, 6.6, 18.0, 0.3), tl_triangle(True, 8.2, 18.0)]


def tl_previous():
    return [tl_triangle(True, 6.0, 15.4), box(17.4, 6.0, 19.0, 18.0, 0.3)]


def tl_play():
    return [poly([(8.0, 5.0), (19.0, 12.0), (8.0, 19.0)], 0.8)]


def tl_stop():
    return [box(6.5, 6.5, 17.5, 17.5, 0.8)]


def tl_next():
    return [box(5.0, 6.0, 6.6, 18.0, 0.3), tl_triangle(False, 8.6, 18.0)]


def tl_go_end():
    return [tl_triangle(False, 6.0, 15.8), box(17.4, 6.0, 19.0, 18.0, 0.3)]


def tl_loop():
    # two arrows chasing each other round a rounded box
    top = path([(5.5, 13.0), (5.5, 9.5), (7.5, 7.5), (17.0, 7.5)], 1.0)
    bottom = path([(18.5, 11.0), (18.5, 14.5), (16.5, 16.5), (7.0, 16.5)], 1.0)
    return [top, bottom, arrowhead((19.0, 7.5), (1, 0), 2.6), arrowhead((5.0, 16.5), (-1, 0), 2.6)]


def tl_new_folder():
    stack = [cap((7.0, 3.5), (19.5, 3.5), T), cap((19.5, 3.5), (19.5, 14.0), T),
             cap((5.5, 5.5), (17.5, 5.5), T), cap((17.5, 5.5), (17.5, 15.5), T)]
    return stack + tl_sheet(3.5, 7.5, 15.5, 19.5) + tl_plus()


def tl_new_cel():
    return tl_sheet(4.0, 5.0, 17.0, 17.5) + tl_plus()


def tl_link(broken):
    left = [arc((13.6, 17.6), 2.0, 90, 270, T), cap((13.6, 15.6), (16.0, 15.6), T), cap((13.6, 19.6), (16.0, 19.6), T)]
    right = [arc((19.0, 17.6), 2.0, -90, 90, T), cap((16.6, 15.6), (19.0, 15.6), T), cap((16.6, 19.6), (19.0, 19.6), T)]
    if broken:
        right = moved(right, 1.0, 0.0) + [cap((15.4, 14.2), (17.6, 21.0), T)]
    return [cut([box(10.8, 13.2, 22.6, 22.0)])] + left + right


def tl_assign_cel():
    return tl_sheet(4.0, 5.0, 17.0, 17.5) + tl_link(False)


def tl_remove_cel():
    return tl_sheet(4.0, 5.0, 17.0, 17.5) + tl_link(True)


def tl_onion():
    # a solid sheet in front of a dashed one
    dashes = [cap((x, 5.0), (x + 1.6, 5.0), T) for x in (9.0, 12.5, 16.0)] + \
             [cap((19.0, y), (19.0, y + 1.6), T) for y in (6.0, 9.5, 13.0)]
    return [frame(5.0, 8.5, 15.5, 19.0, T), tint([(5.5, 9.0), (15.0, 9.0), (15.0, 18.5), (5.5, 18.5)], 0.6)] + dashes


def tl_key(c=(12, 12), r=5.0):
    x, y = c
    return [line([(x, y - r), (x + r, y), (x, y + r), (x - r, y)], T, True)]


def tl_add_key():
    return tl_key((10.5, 10.5)) + tl_plus()


def tl_key_interp():
    return tl_key((7.5, 12), 4.0) + tl_key((16.5, 12), 4.0) + [cap((11.5, 12), (12.5, 12), T)]


def tl_delete_key():
    lid = [cap((14.0, 14.5), (21.0, 14.5), T), cap((16.2, 13.2), (18.8, 13.2), T)]
    bin_ = [line([(14.8, 15.5), (15.5, 21.0), (19.5, 21.0), (20.2, 15.5)], T)]
    return tl_key((10.0, 10.0)) + [cut([box(12.5, 11.5, 22.5, 22.5)])] + lid + bin_


def tl_enable_keys():
    # a layer's sheet with a key mark at its corner
    return [frame(5.0, 5.0, 16.5, 16.5, T), cut([dot((17.0, 17.0), 5.0)]), poly([(17.0, 12.5), (21.0, 17.0), (17.0, 21.0), (13.0, 17.0)])]


def tl_edit_keys():
    # a pencil over a line
    return [path([(6.0, 18.0), (17.0, 7.0)], 2.2), poly([(4.8, 19.2), (5.2, 16.6), (7.4, 18.8)]), cap((11.0, 20.0), (20.0, 20.0), T)]


def key_whole():
    # a keyframe on a track: a solid diamond (drawn in its interpolation's colour; measured 11 px across)
    return [poly([(12, 2), (22, 12), (12, 22), (2, 12)])]


def key_part():
    # a keyframe setting only some of its values: a small hollow diamond (measured 7 px beside 11)
    return [line([(12, 6.9), (17.1, 12), (12, 17.1), (6.9, 12)], 0.9, True)]


def key_locked():
    # a layer its keyframes are on, so it can't be drawn on: a pencil over a line, a padlock before it
    body = box(12.4, 13.4, 20.6, 20.4, 0.8)
    shackle = [cap((14.3, 11.6), (14.3, 13.6), T), arc((16.5, 11.6), 2.2, 180, 360, T), cap((18.7, 11.6), (18.7, 13.6), T)]
    pencil = [path([(6.6, 13.9), (14.6, 5.9)], 2.6), poly([(4.4, 17.6), (5.0, 14.6), (7.5, 17.0)]), cap((4.4, 18.4), (11.0, 18.4), T)]
    return pencil + [cut([box(11.2, 12.2, 21.8, 21.6, 1.0), dot((16.5, 11.6), 3.6)])] + shackle + [body]


def tl_anim_folder():
    """An animation folder's track: a window-like sheet (a band along its top) over another behind it."""
    return [frame(7.5, 7.5, 20.0, 19.0, T), cap((7.5, 10.6), (20.0, 10.6), T),
            path([(4.5, 16.0), (4.5, 4.5), (17.0, 4.5)], 1.0)]


def kind_animation():
    """New's animation kind: a film frame (holes along its top and foot) with a play triangle in it."""
    holes = [dot((x, y), 0.7) for x in (6.5, 10.2, 13.9, 17.6) for y in (6.6, 17.4)]
    return [frame(3.5, 4.2, 20.5, 19.8, T), holes, poly([(10.0, 9.4), (15.0, 12.0), (10.0, 14.6)], 0.3)]


# ---- File > Export animation's lines on the command bar ----

def export_sequence():
    """Three sheets one after another down to the right (a picture a frame)."""
    return pic([frame(3.5, 3.5, 13.5, 13.5, T), cut([box(6.2, 6.2, 18.8, 18.8)]), frame(7.0, 7.0, 17.0, 17.0, T),
                cut([box(9.7, 9.7, 22.3, 22.3)]), frame(10.5, 10.5, 20.5, 20.5, T)])


def export_gif():
    return pic([pages(7.5, 15.6), word([('g', 8.4), ('i', 13.5), ('f', 15.9)])])


def export_apng():
    return pic([pages(6.9, 15.0, 3.0, (7.9, 14.0)), word([('a', 5.0), ('p', 9.0), ('n', 13.7), ('g', 17.9)])])


def export_webp_anim():
    """A strip of film (holes along its top and foot) round the word."""
    holes = [dot((x, y), 0.75) for x in (6.0, 10.0, 14.0, 18.0) for y in (5.4, 18.9)]
    return pic([frame(3.0, 3.6, 21.6, 20.7, T), holes, word([('w', 4.7), ('e', 10.1), ('b', 14.25), ('p', 18.4)])])


def export_movie():
    """A film camera: its body and its lens's cone."""
    return pic([frame(3.5, 7.0, 15.5, 17.5, T), poly([(16.6, 10.6), (21.0, 7.6), (21.0, 16.9), (16.6, 13.9)])])


# ---- File > Timelapse's lines on the command bar ----

def clock_face():
    """A clock, its lower right left to the mark that says what it is for."""
    c = (10.9, 10.9)
    return [ring(c, 7.4, T), cap((10.9, 6.6), (10.9, 11.1), 0.55), cap((10.9, 11.1), (14.0, 12.7), 0.55)]


def record_timelapse():
    """The clock with a recorder's round dot."""
    return pic([clock_face(), cut([dot((17.6, 17.6), 5.0)]), dot((17.6, 17.6), 3.6)])


def export_timelapse():
    """The clock with an arrow out of it."""
    return pic([clock_face(), cut([box(10.4, 13.2, 23.0, 22.6)]), rod((11.6, 17.7), (18.0, 17.7), 1.4), tri((17.4, 14.4), (21.5, 17.7), (17.4, 21.0))])


# ---- Align/Distribute: its commands, what to go by, its two ticks, its tab ----

def swapped(prims):
    """Across and down changed over (a picture of things side by side made one of things on top of
    one another)."""
    out = []
    for p in flat(prims):
        v = p['p']
        out.append(dict(p, p=[v[i ^ 1] for i in range(len(v))]))
    return out


def align_at(x, long_, short):
    """Two bars, one longer, set against an upright line at `x`."""
    return [cap((x, 3.6), (x, 20.4), 0.65), box(long_[0], 5.8, long_[1], 10.4, 0.6), box(short[0], 13.6, short[1], 18.2, 0.6)]


def align_low():
    return align_at(4.2, (6.6, 20.4), (6.6, 14.6))


def align_middle():
    return align_at(12.0, (4.0, 20.0), (7.2, 16.8))


def align_high():
    return mirrored(align_low())


def distribute_at(where):
    """Three bars side by side, each with its own line at its low side, middle or high side."""
    out = []
    for k, (x, half) in enumerate(((5.0, 5.4), (12.0, 3.4), (19.0, 5.4))):
        lx = x + (0.0 if where == 0.5 else (where - 0.5) * 3.6)
        out += [box(x - 1.8, 12 - half, x + 1.8, 12 + half, 0.4), cap((lx, 3.4), (lx, 20.6), 0.5)]
    return out


def space_evenly():
    """Bars of two sizes, the gaps between them marked the same."""
    gaps = [cap((8.0, 12.0), (9.4, 12.0), 0.55), cap((14.6, 12.0), (16.0, 12.0), 0.55)]
    return [box(2.8, 5.0, 6.4, 19.0, 0.5), box(10.9, 8.0, 13.1, 16.0, 0.4), box(17.6, 5.0, 21.2, 19.0, 0.5)] + gaps


def base_objects():
    """Two boxes in a dashed frame."""
    return dashes(3.6, 3.6, 20.4, 20.4, w=0.6) + [box(6.4, 6.4, 12.4, 12.0, 0.5), box(12.6, 13.4, 17.6, 17.6, 0.5)]


def base_canvas():
    """A sheet with its corner turned down, a box in its middle."""
    return line([(5.0, 3.6), (14.6, 3.6), (19.0, 8.0), (19.0, 20.4), (5.0, 20.4)], 0.65, True) + \
        line([(14.4, 3.8), (14.4, 8.2), (18.8, 8.2)], 0.55) + [box(8.8, 11.4, 15.2, 16.6, 0.5)]


def base_selection():
    return dashes(3.8, 5.0, 20.2, 19.0, w=0.85)


def base_guide():
    """A line across and one down, a box in the corner they make."""
    return [cap((3.4, 7.0), (20.6, 7.0), 0.6), cap((7.0, 3.4), (7.0, 20.6), 0.6), box(9.6, 9.6, 17.6, 16.6, 0.6)]


def base_auto():
    """A box between a wand's sparks."""
    def spark(x, y, r):
        return poly([(x, y - r), (x + r * 0.28, y - r * 0.28), (x + r, y), (x + r * 0.28, y + r * 0.28),
                     (x, y + r), (x - r * 0.28, y + r * 0.28), (x - r, y), (x - r * 0.28, y - r * 0.28)], 0.2)
    return [spark(9.2, 13.4, 6.2), spark(17.6, 7.0, 3.8), spark(18.2, 17.8, 2.6)]


def text_pixels():
    """A letter in a tight dashed frame."""
    return dashes(4.0, 4.0, 20.0, 20.0, w=0.55) + [cap((8.0, 8.0), (16.0, 8.0), 0.95), cap((12.0, 8.0), (12.0, 16.8), 0.95)]


def vector_paths():
    """A bent stroke, its middle line cut out of it, a point at each end."""
    way = [(5.0, 17.6), (7.6, 11.4), (12.0, 9.8), (16.4, 11.2), (19.0, 6.6)]
    return [line(way, 2.0), cut([line(way, 0.7)]), box(3.2, 16.0, 6.6, 19.4), box(17.4, 5.0, 20.8, 8.4)]


def tab_align():
    """Two boxes level on a line across them."""
    return pic([rod((2.0, 12.0), (22.0, 12.0), 1.1), box(4.4, 4.4, 10.2, 19.6, 0.8), box(13.4, 7.4, 19.2, 16.6, 0.8)], 14, TAB_S)


# ---- Auto Action: its tab, its buttons ----

def tab_auto_action():
    """A list, each line begun by a play arrow."""
    rows = [[tri((3.4, y - 2.5), (7.4, y), (3.4, y + 2.5)), rod((10.6, y), (20.8, y), 1.5)] for y in (5.4, 12.0, 18.6)]
    return pic(rows, 14, TAB_S)


def record_dot():
    return [dot((12, 12), 6.0)]


def auto_action_new():
    """A play arrow in a rounded box, a plus at its foot."""
    return rounded_frame(3.6, 4.6, 18.4, 17.4, 1.6, F) + [poly([(8.6, 7.8), (14.2, 11.0), (8.6, 14.2)], 0.5)] + \
        cut([dot((18.0, 17.6), 4.4)]) + plus_at((18.0, 17.6), 2.9, 0.7)


def auto_set_new():
    """Two cards, one behind the other, a plus at their foot."""
    return [cap((7.0, 4.2), (20.0, 4.2), F), cap((20.0, 4.2), (20.0, 12.0), F)] + rounded_frame(3.8, 7.4, 16.8, 18.6, 1.4, F) + \
        cut([dot((18.0, 17.6), 4.4)]) + plus_at((18.0, 17.6), 2.9, 0.7)


def auto_set_get():
    """A card with an arrow coming down into it."""
    return rounded_frame(3.8, 10.0, 20.2, 20.0, 1.6, F, gap=(8.4, 15.6)) + \
        [cap((12.0, 3.6), (12.0, 12.4), 0.75), poly([(8.6, 12.0), (15.4, 12.0), (12.0, 16.2)], 0.3)]


def dialog_mark():
    """A small window: its title bar and two buttons at its foot."""
    return rounded_frame(3.0, 4.0, 21.0, 20.0, 1.4, 0.95) + [box(3.4, 4.4, 20.6, 8.6), box(6.6, 14.2, 11.2, 17.0, 0.4), box(12.8, 14.2, 17.4, 17.0, 0.4)]


def coming_in(y=13.0, tip=13.2):
    """An arrow from the left to `tip`, a gap round it (something brought in)."""
    return [cut([slab(1.4, y - 2.1, tip - 3.4, y + 2.1), tri((tip - 5.6, y - 5.2), (tip + 1.9, y), (tip - 5.6, y + 5.2))]),
            rod((1.8, y), (tip - 1.6, y), 1.5), path([(tip - 3.9, y - 3.7), (tip, y), (tip - 3.9, y + 3.7)], 1.5)]


def view(x0, y0, x1, y1):
    """What a picture `x0`..`x1` by `y0`..`y1` shows: hills along its foot, a sun over them."""
    w, h = x1 - x0, y1 - y0
    hills = tint([(x0, y1), (x0, y0 + 0.72 * h), (x0 + 0.27 * w, y0 + 0.46 * h), (x0 + 0.52 * w, y0 + 0.74 * h), (x0 + 0.76 * w, y0 + 0.5 * h), (x1, y0 + 0.78 * h), (x1, y1)], 0.55)
    return [hills, dot((x0 + 0.8 * w, y0 + 0.22 * h), 1.5)]


def import_image():
    """A picture, an arrow coming into it from the left (a file's picture put on the canvas)."""
    return pic([edge(5.4, 4.6, 21.4, 20.0, 1.8, 1.3), view(6.6, 5.8, 20.2, 18.8), coming_in(12.6)])


def import_pattern():
    """A picture of tiles, every other one inked, an arrow coming into it from the left."""
    step = 4.0
    tiles = [tint_slab(7.4 + i * step, 6.3 + j * step, 7.4 + (i + 1) * step, 6.3 + (j + 1) * step, 0.6) for j in range(3) for i in range(3) if (i + j) % 2 == 0]
    return pic([edge(5.4, 4.3, 21.4, 20.3, 1.8, 1.3), tiles, coming_in(12.3)])


def import_photo():
    """A print with a broad foot over another one, an arrow coming into it from the left (a photo out of
    the library)."""
    back = path(corners([(9.0, 5.6), (9.0, 2.9), (21.6, 2.9), (21.6, 17.4), (19.6, 17.4)], [0, 1.2, 1.2, 1.2, 0], closed=False), 1.2)
    return pic([back, edge(5.0, 6.0, 19.2, 21.4, 1.2, 1.3), rod((5.0, 17.4), (19.2, 17.4), 1.0), view(6.2, 7.2, 18.0, 16.9), coming_in(12.4)])


def import_camera():
    """A camera from its front: its body, the hump over the lens, the lens and a small light."""
    body = path(corners([(2.9, 7.6), (7.4, 7.6), (9.1, 4.9), (14.9, 4.9), (16.6, 7.6), (21.1, 7.6), (21.1, 19.4), (2.9, 19.4)], [1.6, 0.5, 0.8, 0.8, 0.5, 1.6, 1.6, 1.6]), 1.3, True)
    return pic([body, ring((12.0, 13.2), 3.7, 0.65), tint_disc((12.0, 13.2), 1.9, 0.55), dot((18.3, 10.4), 0.95)])


def new_from_photo():
    """A new page with a photo's hills and sun on it, a plus at its lower right."""
    page = path(corners([(12.0, 20.6), (4.0, 20.6), (4.0, 3.4), (18.6, 3.4), (18.6, 12.2)], [0, 1.4, 1.4, 1.4, 0], closed=False), 1.3)
    plus = [cut([dot((17.8, 18.0), 5.4)]), rod((17.8, 13.9), (17.8, 22.1), 1.6), rod((13.7, 18.0), (21.9, 18.0), 1.6)]
    return pic([page, view(5.9, 5.6, 16.8, 15.6), plus])


def share_out():
    """One round joined to two others (the picture handed on to other apps)."""
    at = [(6.0, 12.0), (17.6, 5.6), (17.6, 18.4)]
    return pic([rod(at[0], at[1], 1.4), rod(at[0], at[2], 1.4), [dot(c, 3.0) for c in at]])


# ---- Layer Comps and Search Layer: their tabs, their buttons ----

def tab_layer_comps():
    """A list of eyes: a shown line, two others."""
    lines = [rod((13.6, y), (21.6, y), 1.5) for y in (6.6, 13.0, 19.4)]
    return pic([small_eye((6.8, 6.6), 0.95), lines, path([(4.4, 10.8), (9.2, 10.8), (9.2, 15.2), (4.4, 15.2)], 1.0, True),
                path([(4.4, 17.2), (9.2, 17.2), (9.2, 21.6), (4.4, 21.6)], 1.0, True)], 14, TAB_S)


def tab_layer_search():
    """Three sheets, a glass over their corner."""
    c = (16.6, 16.0)
    return pic([layers_three(), cut([dot(c, 6.2)]), ring(c, 3.7, 0.62), cap((19.4, 18.8), (22.0, 21.4), 0.95)], 14, 1.11 * TAB_S)


def comp_added_layers():
    """A sheet, an eye at its foot."""
    c = (17.2, 17.6)
    return rounded_frame(3.8, 4.4, 18.6, 17.8, 1.4, F) + cut([dot(c, 5.6)]) + flat([small_eye(c, 0.95)])


def comp_save():
    """A card with an arrow coming down through its open top."""
    return rounded_frame(4.0, 7.0, 20.0, 20.0, 1.5, F, gap=(8.2, 15.8)) + \
        [cap((12.0, 3.4), (12.0, 15.6), F), cap((9.0, 12.7), (12.0, 15.6), F), cap((15.0, 12.7), (12.0, 15.6), F)]


def comp_add():
    """A picture's card, a plus at its foot."""
    return rounded_frame(3.8, 5.0, 19.0, 17.6, 1.5, F) + [dot((8.4, 9.6), 1.9), poly([(5.6, 15.8), (11.0, 11.6), (15.6, 15.8)], 0.3)] + \
        cut([dot((18.0, 17.6), 4.4)]) + plus_at((18.0, 17.6), 2.9, 0.7)


def search_include():
    """An eye, a tick at its foot."""
    return flat([scaled(small_eye((11.0, 10.4), 1.55), 1.0), cut([dot((17.8, 17.0), 4.6)]),
                 cap((15.2, 17.2), (17.1, 19.2), 0.8), cap((17.1, 19.2), (20.6, 14.6), 0.8)])


def search_exclude():
    """An eye, a cross at its foot."""
    return flat([scaled(small_eye((11.0, 10.4), 1.55), 1.0), cut([dot((17.8, 17.0), 4.6)]),
                 cap((15.7, 14.9), (19.9, 19.1), 0.8), cap((19.9, 14.9), (15.7, 19.1), 0.8)])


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
    ('Menu', menu), ('Touch', thin(touch)), ('New', new_doc), ('Open', open_folder), ('Save', save),
    ('Undo', thin(undo)), ('Redo', thin(redo)), ('Clear', clear), ('FlipHorizontal', thin(flip_h)),
    ('FlipVertical', flip_v),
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
    ('RotateLeft', rotate_left), ('RotateRight', rotate_right), ('ResetRotation', reset_rotation),
    # the layer palette
    # (its flag and action buttons and the rows' eye in the tool icons' 1 unit line: measured, the
    # reference's draw 1.5 px lines at 150 %, ours were 2.4)
    ('NewRaster', new_raster), ('NewVector', new_vector), ('NewFolder', new_folder),
    ('Clip', clip), ('Reference', thin(reference)), ('Draft', thin(draft)), ('Lock', lock),
    ('LockAlpha', thin(lock_alpha)), ('Mask', thin(mask)), ('LayerColour', layer_colour),
    ('Delete', delete), ('Eye', eye), ('PenEdit', pen_edit), ('Folder', refer_folder),
    ('Paper', paper), ('Duplicate', duplicate), ('TransferDown', transfer_down),
    ('MergeDown', merge_down), ('ApplyMask', apply_mask), ('FitNavigator', thin(fit_navigator)),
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
    ('TextHorizontal', text_horizontal), ('TextVertical', text_vertical), ('CornerSquare', scale_rect),
    ('CornerRound', scale_round), ('ColourMain', colour_main), ('ColourSub', colour_sub), ('ColourOwn', colour_own),
    ('Unlocked', unlocked), ('PickSquare', pick_square), ('PickWheel', pick_wheel), ('PickWheelHls', pick_wheel_hls),
    ('PickDisc', pick_disc),
    ('PickGrid', pick_grid), ('PickStrip', pick_strip),
    # the selection launcher
    ('Deselect', deselect), ('Crop', crop), ('Invert', invert), ('Expand', expand), ('Shrink', shrink),
    ('DeleteOutside', delete_outside), ('CutPaste', cut_paste), ('CopyPaste', copy_paste),
    ('ScaleRotate', scale_rotate), ('LauncherSettings', selection_launcher),
    # the command bar's other buttons
    ('AppLogo', app_logo), ('HidePalettes', thin(hide_palettes)), ('MoreChevron', more_chevron),
    ('Phone', phone), ('BarSettings', bar_settings), ('Support', support),
    # the round button that changes the mode
    ('ModeSwitch', mode_switch),
    # the right icon strip's other palettes
    ('TabSubView', tab_sub_view), ('MaterialPattern', material_pattern), ('MaterialBody', material_body),
    ('MaterialHead', material_head), ('MaterialPose', material_pose), ('Timeline', timeline),
    # the advanced settings, sub tool management, correction layers, rulers
    ('Wrench', wrench), ('DownloadTray', download_tray), ('SelectCheck', select_check), ('Correction', correction),
    # the tablet's tool group foot, heavier than the command bar's
    ('FootDownload', foot_download), ('FootDuplicate', foot_duplicate), ('FootDelete', foot_bin),
    # the colour set's foot
    ('ColourAdd', colour_add), ('ColourReplace', colour_replace),
    # frame borders
    ('FramePanels', frame_panels_group), ('FrameDivide', frame_divide),
    # balloons, focus and speed lines, flashes, image materials, justified text, figures
    ('BalloonTail', balloon_tail), ('ThoughtTail', balloon_tail), ('FocusLines', focus_lines),
    ('SpeedLines', speed_lines), ('Flash', flash), ('ImageMaterial', image_material),
    ('JustifyLeft', justify_left), ('JustifyCentre', justify_centre),
    ('JustifyRight', justify_right), ('JustifyAll', justify_all),
    ('FigureRect', figure_rect), ('FigureEllipse', figure_ellipse), ('FigurePolygon', figure_polygon),
    # the Sub View's image list
    ('ImageList', image_list),
    # the tablet's layer rows' lock mark
    ('LockMark', lock_mark),
    # the tablet's fields' down arrow
    ('FieldChevronDown', field_chevron_down),
    # commands Command Bar Settings puts on the bar
    ('Cut', cut_icon), ('Copy', copy_icon), ('Paste', paste_icon), ('SelectAll', select_all),
    ('Reselect', select_menu), ('MergeVisible', layer_menu), ('Flatten', layer_menu),
    ('SaveAs', save_as), ('CloseDoc', close_doc), ('Revert', file_menu),
    ('CanvasSize', canvas_size), ('ImageResolution', image_resolution), ('Grid', grid_icon),
    ('RulerBar', ruler_bar), ('QuickMask', quick_mask), ('ColourGamut', colour_gamut),
    ('Preferences', preferences), ('ToneCurve', tone_curve),
    ('BrightnessContrast', brightness_contrast), ('HueSaturation', hue_saturation),
    ('GaussianBlur', filter_menu), ('LevelCorrection', level_correction),
    ('FreeTransform', free_transform), ('FlipLayerHorizontal', edit_menu),
    ('FlipLayerVertical', edit_menu), ('Rotate90', rotate_90), ('Rotate180', rotate_180),
    ('Rotate270', rotate_270), ('SnapRulers', snap_rulers), ('SnapSpecial', snap_special),
    ('SnapGrid', snap_grid), ('LayerAbove', layer_above), ('LayerBelow', layer_below),
    ('Rasterize', rasterize), ('ConvertLayer', convert_layer), ('PasteShown', paste_icon),
    ('Posterize', posterize), ('ReverseGradient', reverse_gradient),
    ('ColourBalance', colour_balance), ('Binarize', binarize), ('GradientMap', gradient_map),
    ('ColourMatch', colour_match), ('Blur', filter_menu), ('BlurStrong', filter_menu),
    ('MotionBlur', filter_menu), ('RadialBlur', filter_menu), ('LineWidth', filter_menu),
    ('Panorama', filter_menu), ('CurvedSurface', filter_menu), ('FishEye', filter_menu),
    ('GeometricDistortion', filter_menu), ('Pinch', filter_menu),
    ('PolarCoordinates', filter_menu), ('Ripple', filter_menu), ('Twirl', filter_menu),
    ('Wave', filter_menu), ('ZigZag', filter_menu), ('Mosaic', mosaic), ('PerlinNoise', filter_menu),
    ('Sharpen', filter_menu), ('SharpenMore', filter_menu), ('UnsharpMask', filter_menu),
    # the menus' other lines Command Bar Settings puts on the bar
    ('Scale', scale_rotate), ('Rotate', scale_rotate), ('Distort', free_transform), ('Skew', free_transform),
    ('Perspective', free_transform), ('Mesh', mesh),
    ('NewBrightnessContrast', brightness_contrast),
    ('NewHueSaturation', hue_saturation), ('NewPosterize', posterize),
    ('NewReverseGradient', reverse_gradient),
    ('NewLevelCorrection', level_correction), ('NewToneCurve', tone_curve),
    ('NewColourBalance', colour_balance), ('NewBinarize', binarize),
    ('NewGradientMap', gradient_map),
    ('NewFromClipboard', new_doc), ('ExportCraft', export_craft),
    ('ExportClip', export_clip), ('ExportBmp', export_bmp), ('ExportJpeg', export_jpeg),
    ('ExportPng', export_png), ('ExportTiff', export_tiff), ('ExportTga', export_tga),
    ('ExportWebp', export_webp), ('ExportPsb', export_psb), ('ExportPsd', export_psd),
    ('ExportPdf', export_pdf), ('BatchExport', batch_export), ('Quit', quit_icon),
    ('About', about), ('ShareLog', share_log), ('SimpleMode', simple_mode),
    ('ResetLayout', reset_layout), ('LayoutDesktop', layout_desktop),
    ('LayoutTablet', layout_tablet), ('CommandBar', command_bar),
    # Window > Workspace's lines
    ('WorkspaceRegister', workspace_register), ('WorkspaceManage', workspace_manage),
    ('WorkspaceImportSettings', workspace_import_settings), ('WorkspaceReload', workspace_reload),
    ('WorkspaceImport', workspace_import), ('WorkspaceExport', workspace_export),
    ('WorkspaceIllustration', workspace_illustration), ('WorkspaceComic', workspace_comic),
    ('AdvancedSettings', advanced_settings), ('HideTitleBar', hide_title_bar),
    ('AlwaysTabs', always_tabs), ('ShowTools', show_tools), ('ShowToolSliders', tool_sliders),
    ('ShowBrushSize', show_brush_size),
    ('Zoom200', zoom_200), ('ResetDisplay', reset_display), ('PrintSize', print_size),
    ('ScrollBar', scroll_bar), ('SelectionBorder', selection_border),
    ('SelectionLauncher', selection_launcher), ('TextLauncher', view_menu),
    ('GridSettings', grid_icon), ('ToDrawingColour', edit_menu),
    ('BrightnessToOpacity', to_opacity), ('TransformOk', transform_ok),
    ('TransformCancel', transform_cancel), ('PickScreenColour', pick_screen),
    ('NewGradientLayer', new_gradient_layer), ('NewFillLayer', new_fill_layer),
    ('NewFoilLayer', new_foil_layer), ('NewToneLayer', new_tone_layer), ('NewTextLayer', new_text_layer),
    ('NewFrameFolder', new_frame_folder), ('PerspectiveRuler', perspective_ruler),
    ('New3dLayer', new_3d_layer), ('Cube3d', cube_3d), ('Sphere3d', sphere_3d), ('Prism3d', prism_3d),
    ('Pyramid3d', pyramid_3d), ('Plane3d', plane_3d), ('Polygon3d', polygon_3d),
    # the object tool's bars over a 3D layer, its settings and its object list
    ('Camera3d', camera_3d), ('Light3d', light_3d), ('TurnCamera3d', turn_camera_3d),
    ('MoveCamera3d', move_camera_3d), ('CameraNear3d', camera_near_3d), ('MovePlane3d', move_plane_3d),
    ('TurnView3d', turn_view_3d), ('TurnPlane3d', turn_plane_3d), ('TurnSpace3d', turn_space_3d),
    ('SnapMove3d', snap_move_3d), ('Snap3d', snap_3d), ('ObjectList3d', object_list_3d),
    ('FocusTarget', focus_target), ('Ground3d', ground_3d), ('ResetScale3d', reset_scale_3d),
    ('ResetRotation3d', reset_rotation_3d), ('ObjectLauncher', object_launcher), ('Pickable3d', pickable_3d),
    ('Unpickable3d', unpickable_3d), ('LightSide3d', light_side_3d),
    ('GroupLayer', group_layer), ('UngroupLayer', layer_menu), ('DeleteEmpty', delete_command),
    ('DeleteHidden', delete_command), ('HideDrafts', hide_drafts), ('MaskOutside', mask_command),
    ('MaskSelection', mask_command), ('EditMask', edit_mask), ('LayerName', layer_menu),
    ('SelectionFromLayer', select_menu),
    ('SelectionAddLayer', select_menu),
    ('SelectionRemoveLayer', select_menu),
    ('LinesTones', lines_tones), ('MergeVisibleNew', layer_menu),
    ('LayerTop', layer_menu), ('LayerUp', layer_menu),
    ('LayerDown', layer_menu), ('LayerBottom', layer_menu),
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
    ('OutlineSelection', edit_menu),
    ('CanvasClockwise', edit_menu), ('CanvasHalf', edit_menu),
    ('CanvasAnticlockwise', edit_menu), ('CanvasFlipHorizontal', edit_menu),
    ('CanvasFlipVertical', edit_menu), ('DivideEqually', new_frame_folder),
    ('MaskOnOff', mask_on_off), ('ShowMaskArea', show_mask_area), ('MaskLink', mask_command),
    ('ShowLayer', layer_menu), ('PaletteInFolder', layer_menu),
    ('PaletteOnCanvas', layer_menu),
    ('SelectionIntersectLayer', select_menu),
    ('MergeSelected', layer_menu),
    # File > Modifier Key Settings, Shortcut Settings, Pen Pressure Settings
    ('ModifierKeys', preferences), ('ShortcutKeys', preferences), ('PenPressure', preferences),
    # Edit > Transform > Puppet warp
    ('PuppetWarp', puppet_warp),
    # Select > Select Overlapping Vectors, Select Vectors Within Area, the selection layers
    ('SelectVectorsOverlapping', select_menu),
    ('SelectVectorsWithin', select_menu),
    ('ToSelectionLayer', to_selection_layer),
    ('SelectionLayerToSelection', selection_layer_to_selection),
    # Puppet warp's Order: a pin's area to the front / to the back
    ('ChevronsUp', lambda: chevrons_v(-1)), ('ChevronsDown', lambda: chevrons_v(1)),
    # Select > Blur border
    ('BlurBorder', select_menu),
    # View > Snap: Show guides when snapping, Snap to canvas edge/inner border
    ('SnapGuides', snap_guides), ('SnapCanvas', snap_canvas),
    # the rectangle selection's sub tools (the Selection area tool's own picture is a lasso)
    ('SelectRectangle', select_rectangle),
    # Edit > Canvas Properties
    ('CanvasProperties', edit_menu),
    # the desktop menus' submenu chevron and tick
    ('MenuArrow', menu_arrow), ('MenuTick', menu_tick),
    # the tool palette's first slot (downloads)
    ('ToolDownloads', tool_downloads),
    # the phone layout's palette bar, canvas window and popped up palettes
    ('QuickAccess', quick_access), ('WorkOnly', work_only), ('Pin', pin), ('SwitchArrows', switch_arrows),
    # the Timeline palette's tool row
    ('TlGraph', tl_graph), ('TlEditTimeline', tl_strip), ('TlNewTimeline', tl_new_timeline),
    ('TlZoomOut', lambda: tl_magnifier(False)), ('TlZoomIn', lambda: tl_magnifier(True)),
    ('TlStart', tl_go_start), ('TlPrevious', tl_previous), ('TlPlay', tl_play), ('TlStop', tl_stop),
    ('TlNext', tl_next), ('TlEnd', tl_go_end), ('TlLoop', tl_loop), ('TlNewFolder', tl_new_folder),
    ('TlNewCel', tl_new_cel), ('TlAssignCel', tl_assign_cel), ('TlRemoveCel', tl_remove_cel), ('TlOnion', tl_onion),
    ('TlAddKey', tl_add_key), ('TlKeyInterp', tl_key_interp), ('TlDeleteKey', tl_delete_key),
    ('TlEnableKeys', tl_enable_keys), ('TlEditKeys', tl_edit_keys),
    ('KindAnimation', kind_animation), ('TlAnimFolder', tl_anim_folder),
    ('KeyWhole', key_whole), ('KeyPart', key_part), ('KeyLocked', key_locked),
    # File > Export animation's lines on the command bar
    ('ExportSequence', export_sequence), ('ExportGif', export_gif), ('ExportApng', export_apng),
    ('ExportWebpAnim', export_webp_anim), ('ExportMovie', export_movie),
    ('SavePicture', save_picture), ('AppMark', app_mark), ('SplitList', split_list),
    # View > Crop marks/Inner border (no picture of its own: the View menu's)
    ('CropMarks', view_menu),
    # View > Story Information, Story > View and Webtoon reading direction, File > Export webtoon
    ('StoryInformation', story_information), ('PageByPage', page_by_page), ('WebtoonView', webtoon_view),
    ('WebtoonRightToLeft', lambda: webtoon_way(True)), ('WebtoonLeftToRight', lambda: webtoon_way(False)),
    ('ExportWebtoon', export_webtoon),
    # Window > Material's and Palette dock's lines on the command bar
    ('MaterialIllustration', material_illustration), ('MaterialCube', material_cube),
    ('DockWidth', dock_width), ('LockHeight', lock_height),
    # the material palettes' rows
    ('Magnifier', magnifier), ('SearchOptions', search_options), ('FolderPane', folder_pane), ('SortList', sort_list),
    ('TagFilter', tag_filter), ('OpenOut', open_out), ('Heart', heart),
    ('FilterRings', filter_rings), ('PageClock', page_clock), ('MoreDots', more_dots), ('AddPlain', add_plain), ('MoveWays', move_ways), ('BrushKinds', brush_kinds),
    # the Align/Distribute palette's tab, commands, bases and ticks
    ('TabAlign', tab_align),
    ('EdgesTop', lambda: swapped(align_low())), ('EdgesBottom', lambda: swapped(align_high())),
    ('EdgesLeft', align_low), ('EdgesRight', align_high),
    ('EdgesVerticalCentres', lambda: swapped(align_middle())), ('EdgesHorizontalCentres', align_middle),
    ('DistributeTop', lambda: swapped(distribute_at(0))), ('DistributeBottom', lambda: swapped(distribute_at(1))),
    ('DistributeLeft', lambda: distribute_at(0)), ('DistributeRight', lambda: distribute_at(1)),
    ('DistributeVerticalCentres', lambda: swapped(distribute_at(0.5))),
    ('DistributeHorizontalCentres', lambda: distribute_at(0.5)),
    ('SpaceDown', lambda: swapped(space_evenly())), ('SpaceAcross', space_evenly),
    ('BaseObjects', base_objects), ('BaseCanvas', base_canvas), ('BaseSelection', base_selection),
    ('BaseGuide', base_guide), ('BaseAuto', base_auto), ('TextPixels', text_pixels), ('VectorPaths', vector_paths),
    # the Auto Action palette's tab and buttons
    ('TabAutoAction', tab_auto_action), ('Record', record_dot), ('AutoActionNew', auto_action_new),
    ('AutoSetNew', auto_set_new), ('AutoSetGet', auto_set_get), ('DialogMark', dialog_mark),
    # File > Import's pictures and what the system's photo library and other apps are handed
    ('ImportImage', import_image), ('ImportPattern', import_pattern), ('ImportPhoto', import_photo),
    ('ImportCamera', import_camera), ('NewFromPhoto', new_from_photo), ('ShareOut', share_out),
    # the Layer Comps and Search Layer palettes' tabs and buttons
    ('TabLayerComps', tab_layer_comps), ('TabLayerSearch', tab_layer_search),
    ('CompAddedLayers', comp_added_layers), ('CompSave', comp_save), ('CompAdd', comp_add),
    ('SearchInclude', search_include), ('SearchExclude', search_exclude),
    # File > Timelapse
    ('RecordTimelapse', record_timelapse), ('ExportTimelapse', export_timelapse),
    # the Tool Sliders palette's tab
    ('TabToolSliders', tab_tool_sliders),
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

"""Small line-drawing kit for the cabinet drawings: shapes are described in
centimetres in 3D (x across, y from the cabinet's back towards the player,
z up), projected with one fixed camera, and painted back to front so nearer
parts hide farther ones. Corners are rounded in 3D so curves stay curves."""
import math

TH, PH = math.radians(38), math.radians(29)   # camera: round to the right, and above
RIGHT = (math.cos(TH), -math.sin(TH), 0.0)
VIEW = (math.sin(TH) * math.cos(PH), math.cos(TH) * math.cos(PH), math.sin(PH))
UP = (-math.sin(TH) * math.sin(PH), -math.cos(TH) * math.sin(PH), math.cos(PH))


def dot(a, b): return sum(x * y for x, y in zip(a, b))
def sub(a, b): return tuple(x - y for x, y in zip(a, b))
def add(a, b): return tuple(x + y for x, y in zip(a, b))
def mul(a, k): return tuple(x * k for x in a)
def norm(a):
    l = math.sqrt(dot(a, a)) or 1.0
    return tuple(x / l for x in a)
def cross(a, b):
    return (a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0])


def rounded(pts, closed=True, n=7):
    """pts: tuples with one optional extra value: a corner radius, or 's' for a
    point the outline flows through smoothly. Returns [(point, sharp)]."""
    dim = min(len([v for v in p if v != 's']) for p in pts)
    P, Rr = [], []
    for p in pts:
        P.append(tuple(float(v) for v in p[:dim]))
        e = p[dim] if len(p) > dim else 0.0
        Rr.append(-1.0 if e == 's' else float(e))
    out, N = [], len(P)
    def tan(j, a, b):
        if Rr[j] < 0 and (closed or 0 < j < N - 1):
            return mul(sub(P[(j + 1) % N], P[(j - 1) % N]), 0.5)
        return sub(b, a)
    for i in range(N):
        c, r = P[i], Rr[i]
        if r < 0:
            out.append((c, False))
        elif r == 0 or (not closed and i in (0, N - 1)):
            out.append((c, True))
        else:
            a, b = P[(i - 1) % N], P[(i + 1) % N]
            da, db = sub(a, c), sub(b, c)
            la, lb = math.sqrt(dot(da, da)), math.sqrt(dot(db, db))
            r = min(r, la * 0.5, lb * 0.5)
            p0, p2 = add(c, mul(da, r / la)), add(c, mul(db, r / lb))
            for k in range(n + 1):
                t = k / n
                out.append((add(add(mul(p0, (1-t)**2), mul(c, 2*t*(1-t))), mul(p2, t*t)), False))
        j = (i + 1) % N
        if (closed or i < N - 1) and (Rr[i] < 0 or Rr[j] < 0):
            a, b = P[i], P[j]
            m0, m1 = tan(i, a, b), tan(j, a, b)
            for k in range(1, n + 2):
                t = k / (n + 2)
                h = (2*t**3 - 3*t*t + 1, t**3 - 2*t*t + t, -2*t**3 + 3*t*t, t**3 - t*t)
                out.append((add(add(mul(a, h[0]), mul(m0, h[1])), add(mul(b, h[2]), mul(m1, h[3]))), False))
    return out


class Cab:
    """Parts are added back to front. Every filled shape is solid and carries a
    tone by the way it faces: 0 top, 1 towards the player, 2 side, 3 glass."""
    def __init__(self):
        self.items = []
        self.xf = lambda p: p
        self.obj = 0
        self.hold = False
        self.notes = []

    # -- grouping and checks ------------------------------------------------
    def one(self):
        """with c.one(): everything inside is one object (inner edges stay light)."""
        cab = self
        class _G:
            def __enter__(s): cab.obj += 1; cab.hold = True
            def __exit__(s, *a): cab.hold = False
        return _G()

    def _new(self):
        if not self.hold: self.obj += 1

    def centred(self, what, a0, a1, b0, b1, tol=0.6):
        if abs((a0 + a1) / 2 - (b0 + b1) / 2) > tol:
            self.notes.append(f'NOT CENTRED: {what}: {(a0 + a1) / 2:.1f} against {(b0 + b1) / 2:.1f}')

    def touches(self, what, a, b, tol=0.6):
        if abs(a - b) > tol: self.notes.append(f'DOES NOT TOUCH: {what}: {a:.1f} against {b:.1f}')

    def within(self, what, a0, a1, b0, b1):
        if a0 < b0 - 0.01 or a1 > b1 + 0.01: self.notes.append(f'STICKS OUT: {what}: {a0:.1f}..{a1:.1f} outside {b0:.1f}..{b1:.1f}')

    # -- camera ----------------------------------------------------------------
    def reset(self): self.xf = lambda p: p

    def rot_y(self, xc, zc, deg):
        a = math.radians(deg); ca, sa = math.cos(a), math.sin(a)
        self.xf = lambda p: (xc + (p[0]-xc)*ca + (p[2]-zc)*sa, p[1], zc - (p[0]-xc)*sa + (p[2]-zc)*ca)

    def rot_x(self, yc, zc, deg):
        a = math.radians(deg); ca, sa = math.cos(a), math.sin(a)
        self.xf = lambda p: (p[0], yc + (p[1]-yc)*ca + (p[2]-zc)*sa, zc - (p[1]-yc)*sa + (p[2]-zc)*ca)

    def P(self, p):
        p = self.xf(p)
        return (dot(p, RIGHT), -dot(p, UP))

    def depth(self, p): return dot(self.xf(p), VIEW)

    def tone_of(self, n3):
        ax, ay, az = abs(n3[0]), abs(n3[1]), abs(n3[2])
        return 0 if az >= ax and az >= ay else (1 if ay >= ax else 2)

    def _add(self, pts2, closed, fill, stroke, fine=False, tone=1):
        self.items.append(dict(p=pts2, c=closed, f=fill, s=stroke, fine=fine, tone=tone, obj=self.obj))

    # -- shapes ----------------------------------------------------------------
    def face(self, pts, fill=True, fine=False, stroke=True, tone=None):
        """A flat shape lying on the part before it (a screen, a door, a sign's face)."""
        r = rounded(pts)
        if tone is None:
            q = [self.xf(p) for p, _ in r]
            n = (0.0, 0.0, 0.0)
            for i in range(len(q)):
                n = add(n, cross(q[i], q[(i + 1) % len(q)]))
            tone = self.tone_of(n)
        self._add([self.P(p) for p, _ in r], True, fill, stroke, fine, tone)

    def line(self, pts, fine=False):
        self._add([self.P(p) for p, _ in rounded(pts, closed=False)], False, False, True, fine)

    def tube(self, pts, thick, fine=False):
        """A round bar: drawn as its outline, a filled shape like any other."""
        self._new()
        q = [self.P(p) for p, _ in rounded(pts, closed=False, n=10)]
        r, n = thick / 2, len(q)
        def frame(i):
            a, b = q[max(i - 1, 0)], q[min(i + 1, n - 1)]
            dx, dy = b[0] - a[0], b[1] - a[1]; l = math.hypot(dx, dy) or 1
            return (-dy / l, dx / l), (dx / l, dy / l)
        left, right = [], []
        for i in range(n):
            nn, _ = frame(i)
            left.append((q[i][0] + nn[0] * r, q[i][1] + nn[1] * r))
            right.append((q[i][0] - nn[0] * r, q[i][1] - nn[1] * r))
        def cap(i, sgn):
            nn, d = frame(i)
            return [(q[i][0] + sgn * r * (math.cos(k * math.pi / 8) * nn[0] + math.sin(k * math.pi / 8) * d[0]),
                     q[i][1] + sgn * r * (math.cos(k * math.pi / 8) * nn[1] + math.sin(k * math.pi / 8) * d[1])) for k in range(1, 8)]
        self._add(left + cap(n - 1, 1) + right[::-1] + cap(0, -1), True, True, True, fine, 0)

    def disc(self, c, n, r, fill=True, fine=False, squash=1.0):
        if fill: self._new()
        n = norm(n)
        a = norm(cross(n, (0, 0, 1) if abs(n[2]) < 0.9 else (1, 0, 0)))
        b = cross(n, a)
        pts = [add(c, add(mul(a, r * math.cos(t)), mul(b, r * squash * math.sin(t))))
               for t in [k * math.tau / 40 for k in range(40)]]
        self._add([self.P(p) for p in pts], True, fill, True, fine, self.tone_of(n))

    def ball(self, c, r, fine=False):
        self._new()
        u, v = self.P(c)
        self._add([(u + r * math.cos(k * math.tau / 32), v + r * math.sin(k * math.tau / 32))
                   for k in range(32)], True, True, True, fine, 0)

    def extrude(self, prof, axis, c0, c1, fine=False):
        """prof: outline in the plane across `axis`: x -> (y, z), y -> (x, z),
        z -> (x, y); swept from c0 to c1 (c1 nearer the camera)."""
        self._new()
        pr = rounded(prof)
        pts = [p for p, _ in pr]; sharp = [s for _, s in pr]; N = len(pts)
        def M(a, b, c):
            return {'x': (c, a, b), 'y': (a, c, b), 'z': (a, b, c)}[axis]
        area = sum(pts[i][0]*pts[(i+1) % N][1] - pts[(i+1) % N][0]*pts[i][1] for i in range(N))
        sg = 1 if area > 0 else -1
        org = self.xf((0, 0, 0))
        front, tone = [], []
        for i in range(N):
            a, b = pts[i], pts[(i + 1) % N]
            na, nb = sg * (b[1] - a[1]), -sg * (b[0] - a[0])
            n3 = sub(self.xf(M(na, nb, 0)), org)
            front.append(dot(n3, VIEW) > 1e-9); tone.append(self.tone_of(n3))
        runs = []
        if any(front) and not all(front):
            start = next(i for i in range(N) if front[i] and not front[i - 1])
            i = start
            while True:
                if front[i]:
                    run = [i]
                    while front[i]:
                        i = (i + 1) % N; run.append(i)
                    runs.append(run)
                else:
                    i = (i + 1) % N
                if i == start: break
        def key(run):
            return sum(self.depth(M(pts[j][0], pts[j][1], (c0 + c1) / 2)) for j in run) / len(run)
        for run in sorted(runs, key=key):
            back = [self.P(M(pts[j][0], pts[j][1], c0)) for j in run]
            near = [self.P(M(pts[j][0], pts[j][1], c1)) for j in run]
            k0 = 0                               # fill in bands of one tone each
            for k in range(1, len(run)):         # a band ends at a sharp edge; its tone is its longest stretch's
                if k == len(run) - 1 or sharp[run[k]]:
                    best = {}
                    for q in range(k0, k):
                        a, b = pts[run[q]], pts[run[q + 1]]
                        best[tone[run[q]]] = best.get(tone[run[q]], 0) + math.hypot(b[0] - a[0], b[1] - a[1])
                    self._add(back[k0:k + 1] + near[k0:k + 1][::-1], True, True, False, fine, max(best, key=best.get))
                    k0 = k
            self._add(back, False, False, True, fine)
            for k, j in enumerate(run):
                if k in (0, len(run) - 1) or sharp[j]:
                    self._add([back[k], near[k]], False, False, True, fine)
        capn = sub(self.xf(M(0, 0, 1)), org)
        self._add([self.P(M(p[0], p[1], c1)) for p in pts], True, True, True, fine, self.tone_of(capn))

    def box(self, x0, y0, z0, x1, y1, z1, r=0, fine=False):
        self.extrude([(y0, z0, r), (y1, z0, r), (y1, z1, r), (y0, z1, r)], 'x', x0, x1, fine)

    # -- output ----------------------------------------------------------------
    def fitted(self, small=False, size=240, margin=10):
        its = [i for i in self.items if not (small and i['fine'])]
        xs = [p[0] for i in its for p in i['p']]; ys = [p[1] for i in its for p in i['p']]
        w, h = max(xs) - min(xs), max(ys) - min(ys)
        s = (size - 2 * margin) / max(w, h)
        ox = (size - w * s) / 2 - min(xs) * s
        oy = size - margin - max(ys) * s
        return [dict(i, p=[(p[0] * s + ox, p[1] * s + oy) for p in i['p']]) for i in its]

    def drawing(self, small=False, size=240, gap=0.9, near=1.5):
        """Hidden lines taken out and lines sorted by weight. Returns (faces, lines):
        faces [(tone, [triangles' x,y...])] back to front; lines [(weight, [x,y...])]
        in drawing order; weight 0 outline, 1 inner edge, 2 fine."""
        its = self.fitted(small, size)
        covers = []
        for k, i in enumerate(its):
            if i['f']:
                p = i['p']; xs = [q[0] for q in p]; ys = [q[1] for q in p]
                covers.append((k, p, (min(xs), min(ys), max(xs), max(ys)), i['obj']))
        def inside(x, y, poly):
            c = False; n = len(poly)
            for j in range(n):
                x1, y1 = poly[j]; x2, y2 = poly[(j + 1) % n]
                if (y1 > y) != (y2 > y) and x < x1 + (y - y1) * (x2 - x1) / (y2 - y1): c = not c
            return c
        def edge_d2(x, y, poly):
            best = 1e9; n = len(poly)
            for j in range(n):
                x1, y1 = poly[j]; x2, y2 = poly[(j + 1) % n]
                dx, dy = x2 - x1, y2 - y1; l2 = dx * dx + dy * dy
                t = 0 if l2 == 0 else max(0, min(1, ((x - x1) * dx + (y - y1) * dy) / l2))
                d = (x - x1 - t * dx) ** 2 + (y - y1 - t * dy) ** 2
                if d < best: best = d
            return best
        def owner(x, y):
            for ck, poly, cb, ob in reversed(covers):
                if cb[0] <= x <= cb[2] and cb[1] <= y <= cb[3] and inside(x, y, poly): return ob
            return -1
        pieces = []                      # (item, a, b, weight)
        for k, i in enumerate(its):
            if not i['s']: continue
            p = i['p'] + ([i['p'][0]] if i['c'] else [])
            for a, b in zip(p, p[1:]):
                L = math.hypot(b[0] - a[0], b[1] - a[1])
                if L < 1e-9: continue
                steps = max(1, int(math.ceil(L / 0.4)))
                for q in range(steps):
                    pa = (a[0] + (b[0] - a[0]) * q / steps, a[1] + (b[1] - a[1]) * q / steps)
                    pb = (a[0] + (b[0] - a[0]) * (q + 1) / steps, a[1] + (b[1] - a[1]) * (q + 1) / steps)
                    mx, my = (pa[0] + pb[0]) / 2, (pa[1] + pb[1]) / 2
                    hid = False
                    for ck, poly, cb, ob in covers:
                        if ck <= k: continue
                        g = gap if ob != i['obj'] else 0.0
                        if mx < cb[0] - g or mx > cb[2] + g or my < cb[1] - g or my > cb[3] + g: continue
                        ins = inside(mx, my, poly)
                        if ob != i['obj']:
                            if ins or edge_d2(mx, my, poly) < g * g: hid = True; break
                        elif ins and edge_d2(mx, my, poly) > 0.12 * 0.12: hid = True; break
                    if hid: continue
                    if i['fine']: w = 2
                    else:
                        nx, ny = -(pb[1] - pa[1]), pb[0] - pa[0]; l = math.hypot(nx, ny); nx, ny = nx / l * 0.45, ny / l * 0.45
                        w = 0 if owner(mx + nx, my + ny) != owner(mx - nx, my - ny) else 1
                    pieces.append((k, pa, pb, w))
        # even out the weight along each line (a few stray pieces flip at corners)
        grid, keep = {}, [False] * len(pieces)
        order = sorted(range(len(pieces)), key=lambda n: (pieces[n][3], pieces[n][0], n))
        for n in order:
            k, pa, pb, w = pieces[n]
            mx, my = (pa[0] + pb[0]) / 2, (pa[1] + pb[1]) / 2
            ang = math.atan2(pb[1] - pa[1], pb[0] - pa[0]) % math.pi
            cx, cy = int(mx // near), int(my // near); ok = True
            for dx in (-1, 0, 1):
                for dy in (-1, 0, 1):
                    for (ox, oy, oa, ok_, oobj) in grid.get((cx + dx, cy + dy), ()):
                        if ok_ == k: continue
                        d = abs(oa - ang); d = min(d, math.pi - d)
                        if d > 0.3: continue
                        d2 = (ox - mx) ** 2 + (oy - my) ** 2
                        if d2 < 0.2 * 0.2 or (oobj != its[k]['obj'] and d2 < near * near): ok = False; break
                    if not ok: break
                if not ok: break
            if ok:
                keep[n] = True
                grid.setdefault((cx, cy), []).append((mx, my, ang, k, its[k]['obj']))
        def thin(l, tol=0.04):
            if len(l) < 3: return l
            (x1, y1), (x2, y2) = l[0], l[-1]; dx, dy = x2 - x1, y2 - y1; n2 = dx * dx + dy * dy or 1e-12
            best, bi = 0, 0
            for j in range(1, len(l) - 1):
                t = max(0, min(1, ((l[j][0] - x1) * dx + (l[j][1] - y1) * dy) / n2))
                d = math.hypot(l[j][0] - x1 - t * dx, l[j][1] - y1 - t * dy)
                if d > best: best, bi = d, j
            if best <= tol: return [l[0], l[-1]]
            return thin(l[:bi + 1], tol)[:-1] + thin(l[bi:], tol)
        lines, cur, ck, cw = [], [], None, None
        def flush():
            if len(cur) > 1:
                l = thin(cur)
                if sum(math.hypot(b[0] - a[0], b[1] - a[1]) for a, b in zip(l, l[1:])) >= 0.7: lines.append((cw, l))
        for n, (k, pa, pb, w) in enumerate(pieces):
            if not keep[n]: continue
            if cur and ck == k and cw == w and math.hypot(cur[-1][0] - pa[0], cur[-1][1] - pa[1]) < 1e-6: cur.append(pb)
            else:
                flush(); cur, ck, cw = [pa, pb], k, w
        flush()
        faces = []
        for i in its:
            if not i['f']: continue
            tri = triangles(thin(i['p'] + [i['p'][0]], 0.05)[:-1])
            if tri: faces.append((i['tone'], tri))
        return faces, lines


def triangles(p):
    """Ear clipping of a simple outline; returns a flat list x,y of triangles."""
    n = len(p)
    if n < 3: return []
    if sum(p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1] for i in range(n)) < 0: p = p[::-1]
    idx, out, guard = list(range(n)), [], 0
    def turn(a, b, c): return (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    while len(idx) > 3 and guard < 5000:
        guard += 1; done = False
        for j in range(len(idx)):
            a, b, c = p[idx[j - 1]], p[idx[j]], p[idx[(j + 1) % len(idx)]]
            if turn(a, b, c) <= 1e-9: continue
            if any(turn(a, b, q) > 1e-9 and turn(b, c, q) > 1e-9 and turn(c, a, q) > 1e-9
                   for m, q in ((m, p[m]) for m in idx) if q not in (a, b, c)): continue
            out += [a, b, c]; idx.pop(j); done = True; break
        if not done: idx.pop(0)
    if len(idx) == 3: out += [p[idx[0]], p[idx[1]], p[idx[2]]]
    return [v for q in out for v in q]

"""The cabinets, one function each, and the table of games at the end.
Each was drawn after looking at photographs and flyers of that game's own
cabinet (GAMES says which, and which are a general upright standing in). Nothing is traced: each is rebuilt from
proportions and its telling parts, in centimetres, and drawn by kit.py.
See CABINETS.md.
x across, y from the cabinet's back towards the player, z up."""
import math, os, sys, json
sys.path.insert(0, os.path.dirname(__file__))
from kit import Cab


def slope(top, bot, t):
    return (top[0] + (bot[0] - top[0]) * t, top[1] + (bot[1] - top[1]) * t)


def screen(c, x0, x1, top, bot, ix=9, t0=0.1, t1=0.92, r=6):
    a, b = slope(top, bot, t0), slope(top, bot, t1)
    c.face([(x0 + ix, a[0], a[1], r), (x1 - ix, a[0], a[1], r),
            (x1 - ix, b[0], b[1], r), (x0 + ix, b[0], b[1], r)], tone=3)


def wheel(c, xc, y, z, r=17):
    n = (0, 0.93, 0.37)
    with c.one():
        c.tube([(xc, y - 14, z - 6), (xc, y - 2, z - 1)], 7)
        c.disc((xc, y, z), n, r)
        c.disc((xc, y, z), n, r - 4.5, fill=False)
        c.disc((xc, y + 0.5, z), n, 5.5, fill=False, fine=True)


def sill(c, x0, y0, zb, long=92, high=30):
    """A low side wall beside a seat, 3 cm thick from x0."""
    c.extrude([(y0 - 8, zb), (y0 - 8, zb + high, 8), (y0 + long - 22, zb + high + 8, 8), (y0 + long, zb + 10, 6),
               (y0 + long, zb)], 'x', x0, x0 + 3)


def seat(c, xc, y0, zb, kind):
    """A cushion, a back shell with its own outline seen from behind, leaning
    back, and for the rally seat the long side wedges. One object."""
    yb = y0 + 44
    def wedge(x0):
        c.extrude([(y0 - 4, zb), (y0 - 4, zb + 24, 7), (yb - 8, zb + 30, 6), (yb + 18, zb + 104, 4),
                   (yb + 34, zb + 104, 5), (yb + 46, zb + 12, 8), (yb + 46, zb)], 'x', x0, x0 + 3)
    with c.one():
        if kind == 'rally': wedge(xc - 28)
        c.extrude([(y0, zb), (y0, zb + 19, 8), (yb + 4, zb + 23), (yb + 4, zb)], 'x', xc - 25, xc + 25)
        if kind == 'racer':
            shell, th, tilt = [(xc - 25, zb), (xc + 25, zb), (xc + 27, zb + 56, 's'), (xc + 11, zb + 106, 's'),
                               (xc - 11, zb + 106, 's'), (xc - 27, zb + 56, 's')], 22, 15
        elif kind == 'bucket':
            shell, th, tilt = [(xc - 26, zb), (xc + 26, zb), (xc + 28, zb + 58, 's'), (xc + 19, zb + 94, 's'),
                               (xc - 19, zb + 94, 's'), (xc - 28, zb + 58, 's')], 24, 14
        elif kind == 'rally':
            shell, th, tilt = [(xc - 25, zb), (xc + 25, zb), (xc + 25, zb + 104, 12), (xc - 25, zb + 104, 12)], 14, -6.6
        else:
            shell, th, tilt = [(xc - 25, zb), (xc + 25, zb), (xc + 25, zb + 90, 3), (xc + 13, zb + 112, 4),
                               (xc - 13, zb + 112, 4), (xc - 25, zb + 90, 3)], 16, 10
        if kind == 'rally':
            c.rot_x(yb + 46, zb, tilt)
            c.extrude(shell, 'y', yb + 32, yb + 46)
        else:
            c.rot_x(yb + th, zb, tilt)          # hinged at its back foot, so it stays on the plinth
            c.extrude(shell, 'y', yb, yb + th)
        if kind == 'pilot':
            c.face([(xc - 15, yb + th + .3, zb + 16, 2), (xc + 15, yb + th + .3, zb + 16, 2),
                    (xc + 15, yb + th + .3, zb + 52, 2), (xc - 15, yb + th + .3, zb + 52, 2)], fill=False, fine=True)
            for z in (26, 34, 42):
                c.line([(xc - 9, yb + th + .3, zb + z), (xc + 9, yb + th + .3, zb + z)], fine=True)
        c.reset()
        if kind == 'rally': wedge(xc + 25)


# ---- driving twins -----------------------------------------------------
HOUSE = [(0, 0), (0, 152), (46, 152, 3), (56, 96), (92, 90, 8), (95, 78, 6), (66, 62), (62, 0)]


def controls(c, xc):
    wheel(c, xc, 96, 104)
    with c.one():
        c.tube([(xc + 34, 88, 90), (xc + 34, 91, 103)], 3, fine=True)
        c.ball((xc + 34, 91, 105), 3.4, fine=True)


def daytona():
    c = Cab()
    def cheek(x0):
        c.extrude([(30, 74), (66, 70, 's'), (82, 94, 's'), (80, 134, 's'), (62, 152, 's'), (30, 152)], 'x', x0, x0 + 9)
    cheek(-9)
    for x0 in (0, 99):
        c.extrude(HOUSE, 'x', x0, x0 + 91)
        screen(c, x0, x0 + 91, (46, 152), (56, 96))
        cheek(x0 + 91)
    # the long marquee box with cut corners, right across both seats
    c.extrude([(-9, 152), (199, 152), (199, 176, 0), (186, 192, 4), (4, 192, 4), (-9, 176, 0)], 'y', 6, 50)
    c.face([(-2, 50, 158, 2), (192, 50, 158, 2), (192, 50, 174, 0), (182, 50, 186, 3), (8, 50, 186, 3), (-2, 50, 174, 0)], fill=False)
    c.centred('Daytona sign on the cabinet', -9, 199, 0, 190)
    c.box(-9, 96, 0, 199, 216, 22, r=3)                       # one plinth under both seats
    c.line([(95, 96, 22), (95, 216, 22), (95, 216, 0)])
    for x0 in (0, 99):
        xc = x0 + 45.5
        controls(c, xc)
        for i in range(4):
            c.face([(xc + 6 + i * 9, 216, 6, 1), (xc + 12 + i * 9, 216, 6, 1), (xc + 12 + i * 9, 216, 16, 1), (xc + 6 + i * 9, 216, 16, 1)], fill=False, fine=True)
    for x0 in (0, 99):
        seat(c, x0 + 45.5, 124, 22, 'bucket')
        c.centred('Daytona seat on its screen', x0 + 45.5 - 26, x0 + 45.5 + 26, x0, x0 + 91)
    return c


def srallyc():
    c = Cab()
    def pod(x0, x1):
        c.extrude([(30, 62), (60, 54, 's'), (86, 78, 's'), (90, 110, 's'), (74, 136, 's'), (46, 146, 's'), (30, 140)], 'x', x0, x1)
    pod(-16, 0)
    for x0 in (0, 95):
        c.extrude(HOUSE, 'x', x0, x0 + 95)
        screen(c, x0, x0 + 95, (46, 152), (56, 96), ix=10)
    pod(190, 206)
    # a strip over both screens, and the tall sign standing on it
    c.extrude([(0, 152), (190, 152), (184, 166), (6, 166)], 'y', 12, 52)
    c.extrude([(26, 166), (164, 166), (170, 206, 4), (20, 206, 4)], 'y', 22, 34)
    c.face([(33, 34, 171, 2), (157, 34, 171, 2), (162, 34, 201, 3), (28, 34, 201, 3)], fill=False)
    c.centred('Sega Rally sign on the cabinet', 26, 164, 0, 190)
    c.box(-4, 96, 0, 194, 222, 20, r=3)
    c.line([(95, 96, 20), (95, 222, 20), (95, 222, 0)])
    for x0 in (0, 95):
        controls(c, x0 + 47.5)
    for x0 in (0, 95):
        seat(c, x0 + 47.5, 124, 20, 'rally')
    return c


# ---- Manx TT twin ------------------------------------------------------
def bike(c, xc, tilt, name='Manx TT'):
    c.box(xc - 8, 128, 9, xc + 8, 160, 45, r=3)             # the post it rides on
    with c.one():
        c.rot_y(xc, 45, tilt)                               # it leans about the top of the post
        c.extrude([(100, 130, 's'), (84, 108, 's'), (86, 68, 's'), (110, 50, 's'), (130, 66, 's'), (126, 100, 's'), (114, 120, 's')],
                  'x', xc - 17, xc + 17)
        c.face([(xc - 13, 101, 126), (xc - 10, 99, 140, 's'), (xc, 98, 146, 's'), (xc + 10, 99, 140, 's'), (xc + 13, 101, 126)], tone=3)
        # tank, dip of the saddle, tail kicked up, belly
        c.extrude([(116, 96, 's'), (138, 108, 's'), (160, 92, 's'), (182, 88, 's'), (206, 98, 's'), (226, 108, 3), (224, 96, 3),
                   (198, 76, 's'), (172, 62, 's'), (160, 44, 's'), (128, 42, 's'), (114, 70, 's')], 'x', xc - 11, xc + 11)
        c.line([(xc + 11, 160, 91), (xc + 11, 182, 87, 8), (xc + 11, 206, 97)], fine=True)
        c.tube([(xc + 13, 150, 54), (xc + 13, 190, 60), (xc + 13, 218, 78)], 6)          # exhaust
        c.tube([(xc + 11, 156, 62), (xc + 19, 156, 62)], 2.5, fine=True)                 # foot peg
    c.tube([(xc - 31, 114, 112), (xc + 31, 114, 112)], 4.5)  # bars
    c.reset()
    c.touches(name + ' bike on its post', 45, 45, 1)


def manxtt():
    c = Cab()
    c.extrude([(40, 0), (224, 0), (236, 4), (236, 9, 0), (40, 9)], 'x', -8, 198)   # the floor plate
    c.extrude([(0, 0), (0, 158), (44, 158, 3), (54, 98), (64, 92, 3), (64, 9)], 'x', 0, 190)
    c.centred('Manx TT cabinet on its floor plate', 0, 190, -8, 198)
    for x0, x1 in ((0, 82), (108, 190)):
        screen(c, x0, x1, (44, 158), (54, 98), ix=8)
    c.face([(86, 45.6, 150, 2), (104, 45.6, 150, 2), (104, 53, 104, 2), (86, 53, 104, 2)], fill=False, fine=True)   # the panel between
    # the long sign leaning back on top
    c.extrude([(30, 158), (44, 158), (26, 204, 2), (14, 202, 2)], 'x', 4, 186)
    c.face([(10, 42.5, 162, 2), (180, 42.5, 162, 2), (180, 27.5, 200, 2), (10, 27.5, 200, 2)], fill=False)
    c.centred('Manx TT sign on the cabinet', 4, 186, 0, 190)
    bike(c, 45, -14)
    bike(c, 145, 10)
    c.centred('Manx TT bikes on their screens', 45, 45, 0, 82, 5); c.centred('Manx TT bikes on their screens', 145, 145, 108, 190, 5)
    return c


# ---- gun cabinet with its stand ---------------------------------------
def pistol(c, xc, y, z, pitch):
    """A hand gun about 50 cm long (over life size, so that it reads small),
    its grip's heel at (y, z); pitch 0 lies level, pointing at the screen."""
    with c.one():
        c.rot_x(y, z, pitch)
        c.extrude([(y - 56, z + 27, 1), (y - 56, z + 37, 2), (y - 2, z + 37, 3), (y + 4, z + 28, 3), (y + 6, z + 2, 3),
                   (y - 6, z, 3), (y - 11, z + 24, 2), (y - 30, z + 24, 1), (y - 30, z + 27, 1)], 'x', xc - 2.5, xc + 2.5)
        c.line([(xc + 2.5, y - 54, z + 33), (xc + 2.5, y - 8, z + 33)], fine=True)
        c.line([(xc + 2.5, y - 11, z + 24), (xc + 2.5, y - 16, z + 14, 3), (xc + 2.5, y - 28, z + 16, 3), (xc + 2.5, y - 29, z + 24)], fine=True)
        c.reset()


def hotd():
    c = Cab()
    def wing(x0):
        c.extrude([(40, 58), (88, 52, 4), (84, 150, 0), (40, 150)], 'x', x0, x0 + 5)
    wing(-5)
    c.extrude([(0, 0), (0, 150), (70, 150), (74, 62), (92, 56, 3), (94, 44, 3), (86, 38), (86, 0)], 'x', 0, 100)
    screen(c, 0, 100, (70, 150), (74, 62), ix=9, t0=0.05, t1=0.95, r=8)
    wing(100)
    # the big sign on top, leaning back
    c.extrude([(8, 150), (92, 150), (80, 196, 3), (8, 196, 3)], 'x', -5, 105)
    c.face([(2, 90.4, 155, 2), (98, 90.4, 155, 2), (98, 81, 191, 2), (2, 81, 191, 2)], fill=False)
    c.centred('House of the Dead sign on the cabinet', -5, 105, 0, 100)
    # the stand out in front, where the two guns rest; the far cord goes on before it
    c.line([(14, 158, 84), (0, 184, 54, 24), (10, 170, 24, 12), (30, 146, 20)])
    c.extrude([(30, 126, 6), (70, 126, 6), (70, 158, 6), (30, 158, 6)], 'z', 0, 86)
    c.face([(40, 158.2, 30, 1), (60, 158.2, 30, 1), (60, 158.2, 66, 1), (40, 158.2, 66, 1)], fill=False)
    for x in (46, 54):
        c.face([(x - 2, 158.2, 44, 1), (x + 2, 158.2, 44, 1), (x + 2, 158.2, 54, 1), (x - 2, 158.2, 54, 1)], fill=False, fine=True)
    c.extrude([(116, 84), (160, 84, 3), (162, 92, 3), (120, 104, 3), (116, 100, 2)], 'x', 10, 90)
    c.centred('House of the Dead stand on the cabinet', 30, 70, 0, 100); c.centred('gun shelf on its stand', 10, 90, 30, 70)
    c.touches('gun shelf on its stand', 84, 86, 2.1)
    pistol(c, 14, 158, 82, 0); pistol(c, 86, 158, 82, 0)
    c.within('guns on the shelf', 12, 88, 10, 90)
    c.line([(86, 158, 84), (102, 182, 54, 24), (96, 158, 24, 14), (70, 148, 20)])
    return c


# ---- Top Skater --------------------------------------------------------
def topskatr():
    c = Cab()
    W, CX = 117, 58.5                      # the maker's width; everything sits on this centre line
    FRONT = 78
    hoop = lambda x: [(x, 256, 10), (x, 256, 100, 40), (x, 170, 112, 50), (x, FRONT, 156)]
    c.extrude([(FRONT, 0), (264, 0), (278, 3), (278, 10, 0), (FRONT, 10)], 'x', -8, W + 8)    # the stage
    c.centred('Top Skater stage on the cabinet', -8, W + 8, 0, W)
    c.extrude([(0, 0), (0, 190), (FRONT, 190), (FRONT, 0)], 'x', 0, W)
    screen(c, 0, W, (FRONT, 190), (FRONT, 96), ix=13, t0=0.05, t1=0.97, r=5)
    c.line([(0, FRONT, 92), (W, FRONT, 92)])
    # the roof sign, pushed out over the screen, flush with the sides
    c.extrude([(0, 190), (FRONT + 12, 190), (FRONT + 26, 198, 3), (FRONT + 8, 228, 5), (0, 228, 3)], 'x', 0, W)
    c.face([(7, FRONT + 24.5, 201, 2), (W - 7, FRONT + 24.5, 201, 2), (W - 7, FRONT + 10.5, 224, 2), (7, FRONT + 10.5, 224, 2)], fill=False)
    c.tube(hoop(6), 4.5)                                                                     # far hoop
    # the lit post in front of the screen
    c.extrude([(FRONT, 10), (FRONT, 128), (FRONT + 14, 130, 4), (FRONT + 32, 114, 4), (FRONT + 26, 10)], 'x', CX - 13.5, CX + 13.5)
    c.centred('Top Skater post on the screen', CX - 13.5, CX + 13.5, 13, W - 13)
    for z in (30, 46, 62, 78, 94):
        for x in (CX - 7.5, CX + 7.5):
            c.disc((x, FRONT + 26.2 + (z - 10) * 0.058, z), (0, 1, 0.06), 2.2, fill=False, fine=True)
    # the board, and the short stem it rocks on, under its middle
    BY0, BY1 = 150, 244
    c.extrude([(CX - 7, (BY0 + BY1) / 2 - 12, 5), (CX + 7, (BY0 + BY1) / 2 - 12, 5), (CX + 7, (BY0 + BY1) / 2 + 12, 5), (CX - 7, (BY0 + BY1) / 2 + 12, 5)], 'z', 10, 24)
    with c.one():
        c.extrude([(CX - 14.5, BY0, 13), (CX + 14.5, BY0, 13), (CX + 14.5, BY1, 13), (CX - 14.5, BY1, 13)], 'z', 24, 28)
        c.face([(CX - 9.5, BY0 + 9, 28, 9), (CX + 9.5, BY0 + 9, 28, 9), (CX + 9.5, BY1 - 9, 28, 9), (CX - 9.5, BY1 - 9, 28, 9)], fill=False, fine=True)
    c.centred('Top Skater board on the screen', CX - 14.5, CX + 14.5, 0, W)
    c.touches('Top Skater board on its stem', 24, 24)
    c.tube(hoop(W - 6), 4.5)                                                                 # near hoop
    c.centred('Top Skater rails about the centre', 6, W - 6, 0, W)
    c.within('Top Skater rail feet on the stage', 256 - 2.25, 256 + 2.25, FRONT, 264)
    return c


# ---- Virtual-On twin ---------------------------------------------------
def von():
    c = Cab()
    for x0 in (0, 90):
        c.extrude([(0, 0), (0, 150), (40, 150), (48, 94), (78, 88, 4), (80, 76, 3), (58, 60), (58, 0)], 'x', x0, x0 + 90)
        screen(c, x0, x0 + 90, (40, 150), (48, 94), ix=10)
    for x0 in (0, 90):
        # the hood that carries the sign, reaching out over the screen
        c.extrude([(4, 150), (44, 150), (70, 160, 3), (72, 170, 4), (40, 190, 6), (4, 182, 4)], 'x', x0, x0 + 90)
        c.face([(x0 + 7, 71.6, 172, 2), (x0 + 83, 71.6, 172, 2), (x0 + 83, 44, 188.6, 2), (x0 + 7, 44, 188.6, 2)], fill=False)
    c.box(0, 84, 0, 180, 198, 20, r=2)                        # one plinth under both seats
    c.line([(90, 84, 20), (90, 198, 20), (90, 198, 0)])
    for x0 in (0, 90):
        xc = x0 + 45
        for sx in (-14, 14):                                   # the two sticks
            with c.one():
                c.tube([(xc + sx, 66, 91), (xc + sx * 1.12, 68, 112)], 5.5)
                c.tube([(xc + sx * 1.12, 68, 112), (xc + sx * 1.16, 69, 119)], 8)
    for x0 in (0, 90):
        seat(c, x0 + 45, 102, 20, 'pilot')
        c.within('Virtual-On seat on its plinth', x0 + 45 - 25, x0 + 45 + 25, x0, x0 + 90)
    return c


# ---- the American upright, and the guns that hang on one --------------
def sticks(c, xs=(20, 56), buttons=3):
    for x in xs:
        with c.one():
            c.tube([(x - 6, 70, 101.2), (x - 6, 71, 109)], 2.2)
            c.ball((x - 6, 71, 111), 3.2)
        for i in range(buttons):
            c.disc((x + 3 + i * 6, 72 + (i % 2), 100.8), (0, 0.2, 1), 2.1, fill=False, fine=True)


def upright_body(c):
    """The American upright: 76 wide, 86 deep, 186 high."""
    c.extrude([(0, 0), (0, 186), (54, 186), (60, 160), (48, 156), (56, 104), (84, 98, 3),
               (86, 88, 3), (64, 76), (64, 0)], 'x', 0, 76)
    c.face([(5, 55, 182, 1), (71, 55, 182, 1), (71, 59.2, 163.5, 1), (5, 59.2, 163.5, 1)], fill=False)   # sign
    screen(c, 0, 76, (48, 156), (56, 104), ix=8, t0=0.06, t1=0.94, r=6)


def coin_door(c, z0=22):
    c.face([(23, 64.2, z0, 2), (53, 64.2, z0, 2), (53, 64.2, z0 + 38, 2), (23, 64.2, z0 + 38, 2)], fill=False)
    c.centred('coin door on the cabinet', 23, 53, 0, 76)
    for x in (32, 44):
        c.face([(x - 2.5, 64.2, z0 + 12, 1), (x + 2.5, 64.2, z0 + 12, 1), (x + 2.5, 64.2, z0 + 26, 1),
                (x - 2.5, 64.2, z0 + 26, 1)], fill=False, fine=True)


def upright(buttons=3):
    c = Cab()
    upright_body(c)
    sticks(c, buttons=buttons)
    coin_door(c)
    return c


def general():
    """A general upright, two buttons a player: for games with no cabinet of their own."""
    return upright(buttons=2)





def vcop():
    c = Cab()
    upright_body(c)
    # the two holsters on the front, a gun standing in each, and the cords
    for x in (17, 59):
        pistol(c, x, 105, 90, -90)                      # barrel down, grip out towards the player
        c.box(x - 5, 64, 40, x + 5, 83, 64, r=2)
        c.line([(x, 104, 88), (x + 3, 108, 56, 12), (x + 2, 84, 20, 10), (x, 64.4, 26)])
        c.centred('gun in its holster', x - 2.5, x + 2.5, x - 5, x + 5)
    return c


# ---- more driving twins -----------------------------------------------
TALL = [(0, 0), (0, 162), (50, 162, 3), (58, 102), (92, 96, 8), (95, 84, 6), (66, 64), (62, 0)]


def indy500():
    c = Cab()
    for x0 in (0, 95):
        c.extrude(HOUSE, 'x', x0, x0 + 95)
        screen(c, x0, x0 + 95, (46, 152), (56, 96), ix=10)
    # one sign over both, upright, with its ends cut
    c.extrude([(6, 152), (184, 152), (190, 176, 0), (178, 190, 4), (12, 190, 4), (0, 176, 0)], 'y', 16, 46)
    c.face([(13, 46, 157, 2), (177, 46, 157, 2), (182, 46, 175, 0), (174, 46, 185, 3), (16, 46, 185, 3), (8, 46, 175, 0)], fill=False)
    c.centred('Indy 500 sign on the cabinet', 0, 190, 0, 190)
    for x0 in (0, 95):
        xc = x0 + 47.5
        sill(c, xc - 31, 112, 0, 118, 34)
        c.box(xc - 28, 96, 0, xc + 28, 226, 18, r=3)
        controls(c, xc)
        seat(c, xc, 124, 18, 'racer')
        sill(c, xc + 28, 112, 0, 118, 34)
        c.centred('Indy 500 seat on its screen', xc - 28, xc + 28, x0, x0 + 95)
    return c


def stcc():
    c = Cab()
    for x0 in (0, 96):
        c.extrude(TALL, 'x', x0, x0 + 92)
        screen(c, x0, x0 + 92, (50, 162), (58, 102), ix=9)
        # each seat has its own sign box, set back from the front
        c.extrude([(8, 162), (8, 192, 3), (46, 192, 3), (50, 162)], 'x', x0 + 2, x0 + 90)
        c.face([(x0 + 8, 46.6, 167, 2), (x0 + 84, 46.6, 167, 2), (x0 + 84, 46.2, 187, 2), (x0 + 8, 46.2, 187, 2)], fill=False)
        c.centred('Touring Car sign on its cabinet', x0 + 2, x0 + 90, x0, x0 + 92)
    for x0 in (0, 96):
        xc = x0 + 46
        c.extrude([(96, 0), (96, 24), (150, 24, 4), (236, 12, 4), (236, 0)], 'x', xc - 30, xc + 30)   # the wedge the seat rides on
        controls(c, xc)
        seat(c, xc, 128, 20, 'bucket')
        c.centred('Touring Car seat on its screen', xc - 30, xc + 30, x0, x0 + 92)
    return c


def jaleco(sign):
    """The twin both Jaleco racers came in: one wide body with two screens
    and rounded white ends, and two low seats, each on its own runner."""
    c = Cab()
    body = [(0, 0), (0, 142), (44, 142, 3), (54, 92), (90, 86, 8), (93, 74, 6), (64, 58), (60, 0)]
    def end(x0):
        c.extrude([(24, 40), (70, 36, 's'), (98, 74, 's'), (86, 128, 's'), (58, 150, 's'), (24, 146)], 'x', x0, x0 + 8)
    end(-8)
    c.extrude(body, 'x', 0, 190)
    for x0 in (0, 95):
        screen(c, x0, x0 + 95, (44, 142), (54, 92), ix=11)
    end(190)
    if sign == 'lean':
        c.extrude([(22, 142), (44, 142), (30, 184, 3), (12, 182, 3)], 'x', -4, 194)
        c.face([(3, 42.4, 147, 2), (187, 42.4, 147, 2), (187, 30.4, 180, 2), (3, 30.4, 180, 2)], fill=False)
        c.centred('Over Rev sign on the cabinet', -4, 194, 0, 190)
    else:
        c.extrude([(4, 142), (44, 142), (48, 158), (40, 188, 3), (4, 188, 3)], 'x', -2, 192)
        c.face([(5, 46.6, 162, 2), (185, 46.6, 162, 2), (185, 40.6, 184, 2), (5, 40.6, 184, 2)], fill=False)
        c.line([(95, 47.5, 159), (95, 44.5, 146)], fine=True)
        c.centred('Super GT sign on the cabinet', -2, 192, 0, 190)
    for x0 in (0, 95):
        xc = x0 + 47.5
        c.box(xc - 27, 92, 0, xc + 27, 216, 16, r=3)
        controls(c, xc)
        seat(c, xc, 120, 16, 'racer')
        c.centred('seat on its screen', xc - 27, xc + 27, x0, x0 + 95)
    return c


# ---- more handlebar cabinets ------------------------------------------
def motoraid():
    c = Cab()
    c.extrude([(40, 0), (232, 0), (244, 4), (244, 9, 0), (40, 9)], 'x', -10, 200)
    body = [(0, 0), (0, 150), (44, 150, 3), (54, 96), (64, 90, 3), (64, 9)]
    c.extrude(body, 'x', 0, 82)
    screen(c, 0, 82, (44, 150), (54, 96), ix=8)
    c.extrude([(4, 150), (44, 150), (50, 160, 3), (30, 178, 8), (4, 176, 3)], 'x', 0, 82)            # hood
    c.extrude([(0, 0), (0, 176), (40, 176), (50, 150), (58, 96), (68, 90, 3), (68, 9)], 'x', 82, 108)  # the tower between
    c.extrude([(6, 176), (38, 176), (30, 214, 3), (10, 212, 3)], 'x', 70, 120)                        # its sign
    c.face([(74, 36.4, 180, 2), (116, 36.4, 180, 2), (116, 30.4, 210, 2), (74, 30.4, 210, 2)], fill=False)
    c.centred('Motor Raid sign on its tower', 70, 120, 82, 108)
    c.extrude(body, 'x', 108, 190)
    screen(c, 108, 190, (44, 150), (54, 96), ix=8)
    c.extrude([(4, 150), (44, 150), (50, 160, 3), (30, 178, 8), (4, 176, 3)], 'x', 108, 190)
    c.centred('Motor Raid cabinet on its floor plate', 0, 190, -10, 200)
    bike(c, 41, -12, 'Motor Raid')
    bike(c, 149, 8, 'Motor Raid')
    c.centred('Motor Raid bikes on their screens', 41, 41, 0, 82, 5); c.centred('Motor Raid bikes on their screens', 149, 149, 108, 190, 5)
    return c


def waverunr():
    c = Cab()
    W, CX = 90, 45
    def skirt(x0):
        c.extrude([(60, 0), (60, 64), (84, 60, 6), (170, 20, 10), (236, 14, 4), (236, 0)], 'x', x0, x0 + 4)
    skirt(-4)
    c.extrude([(0, 0), (0, 176), (48, 176), (54, 104), (62, 98, 3), (62, 0)], 'x', 0, W)
    screen(c, 0, W, (48, 176), (54, 104), ix=8, t0=0.05, t1=0.95)
    c.extrude([(20, 176), (48, 176), (36, 206, 3), (12, 204, 3)], 'x', 2, W - 2)
    c.face([(8, 46.2, 181, 2), (W - 8, 46.2, 181, 2), (W - 8, 37, 202, 2), (8, 37, 202, 2)], fill=False)
    c.centred('Wave Runner sign on the cabinet', 2, W - 2, 0, W)
    c.box(0, 62, 0, W, 236, 12, r=2)
    c.extrude([(CX - 9, 120, 4), (CX + 9, 120, 4), (CX + 9, 170, 4), (CX - 9, 170, 4)], 'z', 12, 30)   # what it rocks on
    with c.one():
        # the hull: high cowl at the bars, long saddle, turned-up tail
        c.extrude([(88, 30), (82, 62, 's'), (96, 84, 's'), (122, 86, 's'), (138, 66, 's'), (196, 64, 's'),
                   (228, 52, 's'), (226, 34, 's'), (190, 26, 's'), (120, 24, 's')], 'x', CX - 22, CX + 22)
        c.extrude([(136, 66), (146, 76, 's'), (196, 72, 's'), (212, 60, 's')], 'x', CX - 12, CX + 12)
        c.line([(CX + 22, 100, 46), (CX + 22, 150, 44, 10), (CX + 22, 214, 46)], fine=True)
    c.tube([(CX - 30, 112, 92), (CX + 30, 112, 92)], 4.5)
    c.centred('Wave Runner hull on the cabinet', CX - 22, CX + 22, 0, W)
    skirt(W)
    return c


# ---- stand-on cabinets -------------------------------------------------
def ski_cabinet(c, W, H, FRONT, name):
    c.extrude([(FRONT, 0), (250, 0), (262, 3), (262, 10, 0), (FRONT, 10)], 'x', -8, W + 8)
    c.centred(name + ' stage on the cabinet', -8, W + 8, 0, W)
    c.extrude([(0, 0), (0, H), (FRONT, H), (FRONT, 0)], 'x', 0, W)
    screen(c, 0, W, (FRONT, H), (FRONT, 100), ix=11, t0=0.06, t1=0.96, r=5)
    c.line([(0, FRONT, 96), (W, FRONT, 96)])
    c.extrude([(0, H), (FRONT + 8, H), (FRONT + 18, H + 6, 3), (FRONT + 4, H + 30, 5), (0, H + 30, 3)], 'x', 0, W)
    c.face([(7, FRONT + 16.5, H + 9, 2), (W - 7, FRONT + 16.5, H + 9, 2), (W - 7, FRONT + 6.5, H + 26, 2), (7, FRONT + 6.5, H + 26, 2)], fill=False)


def ski_console(c, CX, FRONT):
    c.extrude([(FRONT, 10), (FRONT, 96), (FRONT + 30, 104, 4), (FRONT + 52, 88, 6), (FRONT + 46, 10)], 'x', CX - 24, CX + 24)
    c.face([(CX - 16, FRONT + 33, 101.8, 2), (CX + 16, FRONT + 33, 101.8, 2), (CX + 16, FRONT + 48, 90.9, 2), (CX - 16, FRONT + 48, 90.9, 2)], fill=False, fine=True)


def skis(c, CX, y0, y1, name):
    for x in (CX - 13, CX + 13):
        with c.one():
            c.extrude([(x - 7, y0, 6), (x + 7, y0, 6), (x + 7, y1, 6), (x - 7, y1, 6)], 'z', 14, 18)
            c.face([(x - 4, y0 + 22, 18, 3), (x + 4, y0 + 22, 18, 3), (x + 4, y0 + 46, 18, 3), (x - 4, y0 + 46, 18, 3)], fill=False, fine=True)
    c.centred(name + ' skis about the centre', CX - 20, CX + 20, CX - 30, CX + 30)


def skisuprg():
    c = Cab()
    W, CX, FRONT = 110, 55, 76
    pole = lambda x: [(x, 244, 10), (x, 196, 92, 26), (x, 146, 116)]
    ski_cabinet(c, W, 186, FRONT, 'Ski Super G')
    c.tube(pole(7), 4)
    c.ball((7, 144, 117), 4)
    ski_console(c, CX, FRONT)
    c.centred('Ski Super G console on the screen', CX - 24, CX + 24, 0, W)
    c.box(CX - 24, 150, 10, CX + 24, 236, 14, r=3)
    skis(c, CX, 154, 232, 'Ski Super G')
    c.tube(pole(W - 7), 4)
    c.ball((W - 7, 144, 117), 4)
    c.centred('Ski Super G poles about the centre', 7, W - 7, 0, W)
    return c


def segawski():
    c = Cab()
    W, CX, FRONT = 132, 66, 84                      # the flyer's sizes: 132 wide, 264 deep, 224 high
    rail = lambda x: [(x, 112, 10), (x, 116, 100, 22), (x, 236, 58, 30), (x, 250, 10)]
    ski_cabinet(c, W, 190, FRONT, 'Water Ski')
    c.tube(rail(5), 4)
    ski_console(c, CX, FRONT)
    c.centred('Water Ski console on the screen', CX - 24, CX + 24, 0, W)
    c.box(CX - 26, 160, 10, CX + 26, 240, 14, r=3)
    skis(c, CX, 164, 236, 'Water Ski')
    # the tow bar: out from the console and across
    c.tube([(CX - 20, FRONT + 40, 100), (CX - 20, 168, 112, 8), (CX + 20, 168, 112, 8), (CX + 20, FRONT + 40, 100)], 3.5)
    c.tube(rail(W - 5), 4)
    c.centred('Water Ski rails about the centre', 5, W - 5, 0, W)
    return c


# ---- mounted guns ------------------------------------------------------
def mounted(c, xc, y, z, yaw_out):
    """A big gun on a post, two grips at the back, pointing at the screen."""
    c.tube([(xc, y, z), (xc, y, z + 16)], 9)
    with c.one():
        c.rot_x(y, z + 22, 8)
        c.extrude([(y - 46, z + 16, 2), (y - 46, z + 28, 2), (y - 14, z + 30, 2), (y - 12, z + 36, 3), (y + 18, z + 36, 3),
                   (y + 24, z + 22, 4), (y + 18, z + 12, 3), (y - 14, z + 12, 2)], 'x', xc - 7, xc + 7)
        c.line([(xc + 7, y - 44, z + 22), (xc + 7, y - 16, z + 22)], fine=True)
        for sx in (-11, 11):
            c.tube([(xc + sx, y + 20, z + 30), (xc + sx, y + 28, z + 14)], 4)
        c.reset()


def gunblade():
    c = Cab()
    W, CX = 116, 58
    c.extrude([(0, 0), (0, 172), (58, 172), (62, 74), (70, 68, 3), (70, 0)], 'x', 0, W)
    screen(c, 0, W, (58, 172), (62, 74), ix=9, t0=0.05, t1=0.95, r=6)
    c.extrude([(14, 172), (58, 172), (46, 206, 3), (10, 204, 3)], 'x', 6, W - 6)
    c.face([(12, 56.3, 177, 2), (W - 12, 56.3, 177, 2), (W - 12, 47.3, 202, 2), (12, 47.3, 202, 2)], fill=False)
    c.centred('Gunblade sign on the cabinet', 6, W - 6, 0, W)
    # the console out in front: narrow at the screen, wide at the player
    c.extrude([(CX - 22, 70), (CX + 22, 70), (CX + 40, 112, 3), (CX + 40, 142, 5), (CX - 40, 142, 5), (CX - 40, 112, 3)], 'z', 0, 84)
    c.face([(CX - 10, 142.2, 22, 1), (CX + 10, 142.2, 22, 1), (CX + 10, 142.2, 62, 1), (CX - 10, 142.2, 62, 1)], fill=False)
    c.centred('Gunblade console on the cabinet', CX - 40, CX + 40, 0, W)
    mounted(c, CX - 26, 118, 84, -1); mounted(c, CX + 26, 118, 84, 1)
    c.centred('Gunblade guns about the centre', CX - 26, CX + 26, 0, W)
    return c


def bel():
    c = Cab()
    W, CX = 92, 46
    def wing(x0):
        c.extrude([(36, 70), (86, 62, 4), (90, 150, 4), (70, 196, 4), (36, 196)], 'x', x0, x0 + 5)
    wing(-5)
    c.extrude([(0, 0), (0, 196), (52, 196), (60, 150), (64, 78), (72, 72, 3), (72, 0)], 'x', 0, W)
    c.face([(6, 53.2, 191, 1), (W - 6, 53.2, 191, 1), (W - 6, 59.4, 155, 1), (6, 59.4, 155, 1)], fill=False)    # sign
    screen(c, 0, W, (60, 150), (64, 78), ix=9, t0=0.06, t1=0.95, r=6)
    wing(W)
    for x in (2, W - 20):                                    # the two feet it stands on
        c.box(x, 72, 0, x + 18, 176, 7, r=2)
    c.extrude([(CX - 26, 72, 4), (CX + 26, 72, 4), (CX + 30, 150, 12), (CX - 30, 150, 12)], 'z', 0, 80)
    c.face([(CX - 9, 150.2, 24, 1), (CX + 9, 150.2, 24, 1), (CX + 9, 150.2, 60, 1), (CX - 9, 150.2, 60, 1)], fill=False)
    c.centred('Behind Enemy Lines console on the cabinet', CX - 30, CX + 30, 0, W)
    mounted(c, CX - 17, 124, 80, -1); mounted(c, CX + 17, 124, 80, 1)
    c.centred('Behind Enemy Lines guns about the centre', CX - 17, CX + 17, 0, W)
    return c


# ---- sit-in specials ---------------------------------------------------
def rchase2():
    c = Cab()
    W, CX = 108, 54
    c.extrude([(0, 0), (0, 178), (50, 178), (56, 84), (62, 80, 2), (62, 0)], 'x', 0, W)
    screen(c, 0, W, (50, 178), (56, 84), ix=10, t0=0.06, t1=0.94, r=6)
    c.extrude([(0, 178), (50, 178), (54, 190), (44, 214, 4), (0, 214, 4)], 'x', 0, W)                 # the hood and its sign
    c.face([(7, 53, 193, 2), (W - 7, 53, 193, 2), (W - 7, 45, 211, 2), (7, 45, 211, 2)], fill=False)
    c.box(6, 62, 0, W - 6, 286, 12, r=3)                                                              # the cart's floor
    c.centred('Rail Chase floor on the cabinet', 6, W - 6, 0, W)
    c.extrude([(62, 12), (62, 92), (96, 98, 4), (122, 86, 6), (116, 12)], 'x', 10, W - 10)            # the control desk
    for x in (CX - 20, CX + 20):
        with c.one():
            c.tube([(x, 100, 96), (x, 104, 112)], 3)
            c.ball((x, 104.5, 115), 4)
    c.centred('Rail Chase sticks about the centre', CX - 20, CX + 20, 10, W - 10)
    with c.one():                                                                                     # the bench for two
        c.extrude([(196, 12), (196, 44, 5), (250, 48, 3), (250, 12)], 'x', 10, W - 10)
        c.extrude([(246, 12), (240, 100, 3), (256, 106, 5), (272, 12)], 'x', 10, W - 10)
    c.centred('Rail Chase bench on its floor', 10, W - 10, 6, W - 6)
    return c


def desert():
    c = Cab()
    W = 114                                         # the flyer's sizes: 114 wide, 280 deep, 187 high
    c.extrude([(0, 0), (0, 187), (58, 187), (64, 172, 3), (64, 0)], 'x', 0, W)
    c.face([(8, 59.6, 183, 1), (W - 8, 59.6, 183, 1), (W - 8, 64.2, 171, 1), (8, 64.2, 171, 1)], fill=False, fine=True)
    c.face([(10, 64.2, 96, 5), (W - 10, 64.2, 96, 5), (W - 10, 64.2, 166, 5), (10, 64.2, 166, 5)], tone=3)
    c.box(10, 66, 0, W - 10, 270, 22, r=3)                                                            # what the hull stands on
    with c.one():
        # the tank's hull, its sloped back end towards the player
        c.extrude([(64, 22), (64, 92), (92, 106, 4), (150, 110, 6), (226, 102, 8), (274, 64, 10), (280, 22)], 'x', 2, W - 2)
        c.face([(W - 1.7, 112, 34, 4), (W - 1.7, 112, 101, 4), (W - 1.7, 184, 100, 12), (W - 1.7, 196, 34, 4)], tone=3)   # the way in
        c.face([(30, 160, 109.6, 4), (84, 160, 109.6, 4), (84, 214, 103.6, 4), (30, 214, 103.6, 4)], fill=False, fine=True)   # hatch
        c.line([(W - 2, 206, 60), (W - 2, 262, 60)], fine=True)
    c.centred('Desert Tank hull on the cabinet', 2, W - 2, 0, W)
    return c


def skytargt():
    c = Cab()
    W, xc = 96, 48
    c.extrude(TALL, 'x', 0, W)
    screen(c, 0, W, (50, 162), (58, 102), ix=10)
    c.extrude([(6, 162), (50, 162), (50, 172), (38, 196, 3), (6, 194, 3)], 'x', 4, W - 4)
    c.face([(10, 48.6, 175, 2), (W - 10, 48.6, 175, 2), (W - 10, 40.6, 191, 2), (10, 40.6, 191, 2)], fill=False)
    c.centred('Sky Target sign on the cabinet', 4, W - 4, 0, W)
    sill(c, xc - 34, 110, 0, 124, 56)
    c.box(xc - 31, 96, 0, xc + 31, 232, 20, r=3)
    with c.one():                                                                                     # the flight stick
        c.tube([(xc, 92, 94), (xc, 96, 114)], 5)
        c.tube([(xc, 96, 114), (xc, 97, 124)], 7.5)
    with c.one():                                                                                     # the throttle
        c.tube([(xc - 26, 90, 94), (xc - 26, 92, 104)], 3, fine=True)
        c.ball((xc - 26, 92, 106), 3.4, fine=True)
    seat(c, xc, 126, 20, 'pilot')
    sill(c, xc + 31, 110, 0, 124, 56)
    c.centred('Sky Target seat on its screen', xc - 34, xc + 34, 0, W)
    return c



MUSEUM = "the International Arcade Museum's page for the game (arcade-museum.com)"
COMMONS = 'Wikimedia Commons'
STAND_IN = 'a stand-in, not a record of the cabinet'

# game id: (title, drawing, what is drawn, where it was looked up, how sure)
GAMES = {
    'daytona': ('Daytona USA', daytona, 'twin',
                'photographs "Daytona Twin.jpg" and "Sega Daytona USA Arcade.jpg", ' + COMMONS, 'sure'),
    'srallyc': ('Sega Rally Championship', srallyc, 'twin',
                'photograph "Sega Rally Twin - Japanese Cabinet.jpg", ' + COMMONS, 'sure'),
    'manxtt': ('Manx TT Superbike', manxtt, 'twin',
               'two cabinet photographs and the "Twin" flyer, ' + MUSEUM, 'sure of the cabinet; the bikes are simplified'),
    'hotd': ('The House of the Dead', hotd, 'upright with gun stand',
             'the American flyer with the cabinet in it, ' + MUSEUM, 'fairly sure: one picture; the lower front is simplified'),
    'topskatr': ('Top Skater', topskatr, 'stage with rails',
                 'cabinet photograph and both flyers, ' + MUSEUM + "; the Japanese flyer's back gives the maker's outline and sizes "
                 '(1,172 mm wide, 2,700 deep, 2,250 high)', 'sure'),
    'von': ('Cyber Troopers Virtual-On', von, 'twin',
            'the back of the Japanese flyer, ' + MUSEUM, 'sure'),
    'vf2': ('Virtua Fighter 2', upright, 'American upright',
            'the American flyers (which give the sizes) and one cabinet photograph, ' + MUSEUM,
            'sure of the American upright; in Japan the game ran in general sit-down cabinets'),
    'vcop': ('Virtua Cop', vcop, 'American upright with two holstered guns',
             'three cabinet photographs and the flyers, ' + MUSEUM, 'sure; the guns are over life size'),
    'vcop2': ('Virtua Cop 2', vcop, 'American upright with two holstered guns',
              'two cabinet photographs, ' + MUSEUM, 'sure; same cabinet as Virtua Cop'),
    'indy500': ('Indianapolis 500', indy500, 'twin',
                'the twin on the Japanese flyer and one cabinet photograph, ' + MUSEUM, 'fairly sure; the seat shell is simplified'),
    'sgt24h': ('Super GT 24h', lambda: jaleco('box'), 'twin',
               'one small photograph of the twin, ' + MUSEUM + ' (listed there as "Super GT 24")', 'fairly sure: one small picture'),
    'stcc': ('Sega Touring Car Championship', stcc, 'twin',
             'two cabinet photographs and the flyers, ' + MUSEUM, 'sure'),
    'overrev': ('Over Rev', lambda: jaleco('lean'), 'twin',
                'the twin on the Japanese flyer, ' + MUSEUM, 'fairly sure: one picture'),
    'motoraid': ('Motor Raid', motoraid, 'twin',
                 'photographs of the twin and of one unit from the side, ' + MUSEUM, 'sure of the cabinet; the bikes are simplified'),
    'waverunr': ('Wave Runner', waverunr, 'sit-on watercraft',
                 'cabinet photograph and the flyers, ' + MUSEUM, 'sure of the layout; the hull is simplified'),
    'skisuprg': ('Sega Ski Super G', skisuprg, 'stage with poles',
                 'one cabinet photograph, ' + MUSEUM, 'fairly sure: one small picture'),
    'segawski': ('Sega Water Ski', segawski, 'stage with tow bar',
                 "the American flyer's back, which shows the cabinet and gives its sizes (52 in wide, 104 deep, 88 high), " + MUSEUM,
                 'fairly sure: one picture'),
    'gunblade': ('Gunblade NY', gunblade, 'upright with two mounted guns',
                 'three cabinet photographs and the flyer, ' + MUSEUM, 'sure; the guns are simplified'),
    'bel': ('Behind Enemy Lines', bel, 'upright with two mounted guns',
            'one cabinet photograph, ' + MUSEUM, 'fairly sure: one small picture'),
    'rchase2': ('Rail Chase 2', rchase2, 'tower, control desk and bench',
                'cabinet photographs and the Japanese flyer, ' + MUSEUM, 'sure of the layout; details simplified'),
    'desert': ('Desert Tank', desert, 'tower and tank hull',
               "cabinet photograph and the Japanese flyer's back, which gives the sizes (114 cm wide, 280 deep, 187 high), " + MUSEUM,
               'sure of the layout; the hull is simplified'),
    'skytargt': ('Sky Target', skytargt, 'sit-down with flight stick',
                 'one small cabinet photograph, ' + MUSEUM, 'not very sure: one small, soft picture'),
    'fvipers': ('Fighting Vipers', upright, 'American upright', 'cabinet photographs, ' + MUSEUM, 'sure it shipped in this upright in the USA'),
    'lastbrnx': ('Last Bronx', upright, 'American upright', 'one cabinet photograph and the American flyer, ' + MUSEUM,
                 'fairly sure: the upright in the picture has a wider control panel'),
    'schamp': ('Sonic Championship', upright, 'American upright', 'cabinet photographs, ' + MUSEUM, 'sure'),
    'dynamcop': ('Dynamite Cop', upright, 'American upright', 'cabinet photographs, ' + MUSEUM,
                 'fairly sure: the pictures show uprights, one of them a converted cabinet'),
    'vstriker': ('Virtua Striker', upright, 'American upright', 'one cabinet photograph, ' + MUSEUM, 'fairly sure: one small picture'),
    # no cabinet of their own that we know of: a general upright with the game's stick and buttons
    'doa': ('Dead or Alive', upright, 'general upright', 'no picture of a cabinet found; sold as a kit for general cabinets', STAND_IN),
    'dynabb97': ("Dynamite Baseball '97", general, 'general upright', 'no picture of a cabinet found', STAND_IN + '; its bat levers are left out'),
    'pltkids': ('Pilot Kids', general, 'general upright', 'no picture of a cabinet found', STAND_IN),
    'zerogun': ('Zero Gunner', general, 'general upright', 'the one picture found shows a general cabinet, not one made for the game', STAND_IN),
}

WIDTHS = {'full': [1.5, 0.85, 0.55], 'small': [2.6, 1.5, 0]}


def export(c):
    data = {'box': 240}
    for key, small in (('full', False), ('small', True)):
        faces, lines = c.drawing(small)
        data[key] = {'widths': WIDTHS[key],
                     'length': round(sum(math.hypot(b[0] - a[0], b[1] - a[1]) for _, l in lines for a, b in zip(l, l[1:])), 1),
                     'faces': [[t] + [round(v, 2) for v in tri] for t, tri in faces],
                     'lines': [[w] + [round(v, 2) for p in l for v in p] for w, l in lines]}
    return json.dumps(data, separators=(',', ':'))


if __name__ == '__main__':
    # python3 cabs.py OUTDIR [GAME ...]
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    bad, done = 0, {}
    for name, (title, fn, *_rest) in GAMES.items():
        if len(sys.argv) > 2 and name not in sys.argv[2:]: continue
        if fn not in done:
            c = fn()
            for n in c.notes: print('  CHECK', n); bad += 1
            done[fn] = export(c)
        open(os.path.join(out, name + '.cab.json'), 'w').write(done[fn])
        print(name, len(done[fn]) // 1024, 'KB')
    print('placement checks:', 'all pass' if not bad else f'{bad} FAILED')
    sys.exit(1 if bad else 0)

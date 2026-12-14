"""Static design mocks for cook/design/weather-calendar.md. Mock only (Pillow); the spec governs.
Never controls the desktop. Renders at 6 px per DIP and downsamples to 2 px per DIP for anti-aliasing."""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
SS, OUT = 6, 2  # supersample px per DIP, output px per DIP
FONT = 'C:/Windows/Fonts/SegUIVar.ttf'
THEMES = {
    'Classic': dict(body=(0, 0, 0), ink=(255, 255, 255), accent=(255, 180, 84), desk=(40, 42, 48)),
    'Light': dict(body=(236, 238, 242), ink=(20, 22, 26), accent=(154, 82, 0), desk=(150, 156, 168)),
}
BOARD, LABEL = (32, 33, 38), (176, 178, 186)
_fonts = {}


def font(size, weight=400):
    key = (size, weight)
    if key not in _fonts:
        f = ImageFont.truetype(FONT, round(size * SS))
        try:
            f.set_variation_by_axes([weight])
        except OSError:
            pass
        _fonts[key] = f
    return _fonts[key]


def ink(col, a):
    return (*col, int(255 * max(0.0, min(1.0, a))))


def lerp(a, b, t):
    return tuple(int(x + (y - x) * t) for x, y in zip(a, b))


class Pen:
    def __init__(self, img):
        self.d = ImageDraw.Draw(img, 'RGBA')
        self.bg = BOARD  # Pillow ignores text alpha: blend text ink over the surface it sits on

    def flat(self, fill):
        if len(fill) == 4:
            a = fill[3] / 255
            return tuple(int(b + (f - b) * a) for f, b in zip(fill[:3], self.bg))
        return fill

    def text(self, x, y, s, size, fill, weight=400, anchor='lm'):
        self.d.text((x * SS, y * SS), s, font=font(size, weight), fill=self.flat(fill), anchor=anchor)

    def width(self, s, size, weight=400):
        return self.d.textlength(s, font=font(size, weight)) / SS

    def rr(self, x, y, w, h, r, fill):
        self.d.rounded_rectangle([x * SS, y * SS, (x + w) * SS, (y + h) * SS], radius=r * SS, fill=fill)

    def box(self, x, y, w, h, col):
        self.d.rectangle([x * SS, y * SS, (x + w) * SS, (y + h) * SS], outline=col, width=SS // 2)

    def glyph(self, name, x, y, size, col):
        """A 24-unit outline glyph drawn into a size x size DIP square (stroke 1.75 on the 20 grid)."""
        k = size / 24.0
        w = 1.75 * 24 / 20 * k * SS
        P = lambda px, py: ((x + px * k) * SS, (y + py * k) * SS)
        dot = lambda p: self.d.ellipse([p[0] - w / 2, p[1] - w / 2, p[0] + w / 2, p[1] + w / 2], fill=col)
        for op in GLYPHS[name]:
            if op[0] == 'l':
                pts = [P(*p) for p in op[1]]
                self.d.line(pts, fill=col, width=round(w))
                for p in pts:
                    dot(p)
            elif op[0] == 'c':
                _, cx, cy, r = op
                (a, b), (c, e) = P(cx - r, cy - r), P(cx + r, cy + r)
                self.d.ellipse([a, b, c, e], outline=col, width=round(w))
            elif op[0] == 'a':
                _, cx, cy, r, a0, a1 = op
                (a, b), (c, e) = P(cx - r, cy - r), P(cx + r, cy + r)
                self.d.arc([a, b, c, e], a0, a1, fill=col, width=round(w))
            elif op[0] == 'rr':
                _, x0, y0, x1, y1, r = op
                (a, b), (c, e) = P(x0, y0), P(x1, y1)
                self.d.rounded_rectangle([a, b, c, e], radius=r * k * SS, outline=col, width=round(w))


# The new glyph is exact (its 24-unit path is in the spec). Calendar and Clock are exact; weather glyphs are stand-ins.
GLYPHS = {
    'ahead': [('c', 8.5, 12, 3.5), ('l', [(8.5, 3.5), (8.5, 5)]), ('l', [(8.5, 19), (8.5, 20.5)]),
              ('l', [(1.5, 12), (3, 12)]), ('l', [(4.26, 7.76), (3.2, 6.7)]), ('l', [(4.26, 16.24), (3.2, 17.3)]),
              ('l', [(16, 7), (21, 12), (16, 17)])],
    'calendar': [('rr', 3, 4, 21, 22, 2), ('l', [(3, 10), (21, 10)]), ('l', [(8, 2), (8, 6)]), ('l', [(16, 2), (16, 6)])],
    'clock': [('c', 12, 12, 10), ('l', [(12, 6), (12, 12), (16, 14)])],
    'clear': [('c', 12, 12, 4), ('l', [(12, 2), (12, 4)]), ('l', [(12, 20), (12, 22)]), ('l', [(2, 12), (4, 12)]),
              ('l', [(20, 12), (22, 12)]), ('l', [(4.93, 4.93), (6.34, 6.34)]), ('l', [(17.66, 17.66), (19.07, 19.07)]),
              ('l', [(6.34, 17.66), (4.93, 19.07)]), ('l', [(19.07, 4.93), (17.66, 6.34)])],
    'cloud': [('a', 9, 12, 7, 90, 343), ('a', 17.5, 14.5, 4.5, 270, 90), ('l', [(17.5, 19), (9, 19)]),
              ('l', [(15.7, 10), (17.5, 10)])],
    'part': [('a', 8, 8, 3.2, 120, 360), ('l', [(8, 2), (8, 3)]), ('l', [(2, 8), (3, 8)]),
             ('a', 10, 14, 5.5, 90, 343), ('a', 17, 16, 3.5, 270, 90), ('l', [(17, 19.5), (10, 19.5)])],
    'rain': [('a', 9, 9, 6, 90, 343), ('a', 17, 11, 4, 270, 90), ('l', [(17, 15), (9, 15)]),
             ('l', [(8, 18), (7, 21)]), ('l', [(12, 18), (11, 21)]), ('l', [(16, 18), (15, 21)])],
}

W, H = 360, 128  # the plain open panel
HOURS = [('5 PM', 'part', '25°'), ('6 PM', 'cloud', '24°'), ('7 PM', 'rain', '22°'), ('8 PM', 'rain', '21°')]


def board(cols, rows, cw, ch, top=34):
    img = Image.new('RGB', (cols * cw * SS, (rows * ch + top) * SS), BOARD)
    return img, Pen(img)


def save(img, name):
    img.resize((img.width * OUT // SS, img.height * OUT // SS), Image.LANCZOS).save(HERE / name)


def weather_page(p, t, ox, oy, state='fresh', disc='rest'):
    """The Weather page. state: fresh | stale | offline. disc: rest | hover | active (header days switch)."""
    th = THEMES[t]
    I, A = th['ink'], th['accent']
    p.rr(ox - 8, oy - 8, W + 16, H + 16, 44, th['desk'])
    p.rr(ox, oy, W, H, 40, (*th['body'], 255))
    p.bg = th['body']
    X, Y = lambda v: ox + v, lambda v: oy + v
    p.text(X(16), Y(19), 'Cairo', 15, ink(I, 1), 600)
    for ex in (171, 184.5):
        p.rr(X(ex), Y(12), 4.75, 9, 2.4, ink(A, 1))
    # the days switch: 24 disc at 320,7, glyph 16 at 324,11
    if disc in ('hover', 'active'):
        p.rr(X(320), Y(7), 24, 24, 12, ink(I, 0.12 if disc == 'hover' else 0.08))
    p.glyph('ahead', X(324), Y(11), 16, ink(A, 1) if disc == 'active' else ink(I, 0.85))
    stale = state != 'fresh'
    hero = 0.62 if stale else 1.0
    p.glyph('part', X(16), Y(40), 36, ink(I, hero))
    p.text(X(60), Y(57), '24°', 34, ink(I, hero), 700)
    p.text(X(16), Y(92), 'From 9 h ago' if stale else 'Partly cloudy', 12, ink(I, 0.85))
    if not stale:
        p.text(X(164), Y(92), 'H 29°  L 18°', 10.5, ink(I, 0.62), anchor='rm')
    tx = 176
    p.rr(X(tx), Y(40), 168, 72, 14, ink(I, 0.08))
    p.bg = lerp(th['body'], I, 0.08)  # the raised tile
    if stale:
        p.text(X(tx + 84), Y(76), 'Hours return on next update', 10.5, ink(I, 0.62), anchor='mm')
    else:
        for i, (lab, ic, tmp) in enumerate(HOURS):
            cx = tx + 42 * i + 21
            p.text(X(cx), Y(58), lab, 10.5, ink(I, 0.62), anchor='mm')
            p.glyph(ic, X(cx - 7), Y(66), 14, ink(I, 0.85))
            p.text(X(cx), Y(90), tmp, 12, ink(I, 1), 600, anchor='mm')
    p.bg = th['body']
    foot = {'fresh': 'Open-Meteo', 'stale': 'Open-Meteo · updated 9 h ago',
            'offline': 'Open-Meteo · offline, updated 9 h ago'}[state]
    p.text(X(180), Y(120), foot, 10.5, ink(I, 0.42), anchor='mm')


def dock_tile(p, t, ox, oy, stale):
    th = THEMES[t]
    I = th['ink']
    p.rr(ox, oy, 112, 64, 32, (*th['body'], 255))
    a = 0.62 if stale else 1.0
    p.glyph('cloud' if stale else 'part', ox + 16, oy + 22, 20, ink(I, a))
    p.bg = th['body']
    p.text(ox + 44, oy + 32, '--' if stale else '24°', 13, ink(I, a), 600)


def stale_board():
    cw, ch = W + 40, H + 52
    img, p = board(3, 3, cw, ch, top=10)
    for r, t in enumerate(THEMES):
        for c, (state, cap) in enumerate((('fresh', 'Fresh (under 6 h)'), ('stale', 'Past 6 h: 9 h old'),
                                          ('offline', 'Past 6 h, last read offline'))):
            x, y = c * cw + 20, r * ch + 30
            p.bg = BOARD
            p.text(x, y - 12, f'{t}: {cap}', 12, LABEL, 500)
            weather_page(p, t, x, y + 8, state)
    # dock tiles, both themes
    y = 2 * ch + 30
    p.bg = BOARD
    p.text(20, y - 12, 'Dock tile: fresh, then past 6 h (glyph and text at 0.62 ink)', 12, LABEL, 500)
    for i, t in enumerate(THEMES):
        p.rr(20 + i * 280 - 4, y + 4, 256, 72, 36, THEMES[t]['desk'])
        dock_tile(p, t, 20 + i * 280, y + 8, False)
        dock_tile(p, t, 20 + i * 280 + 136, y + 8, True)
    save(img, 'stale.png')


def glyph_board():
    cw = 560
    img, p = board(2, 1, cw, 400, top=0)
    for c, t in enumerate(THEMES):
        th = THEMES[t]
        I, A = th['ink'], th['accent']
        ox = c * cw + 20
        p.rr(ox, 20, cw - 40, 380, 24, (*th['body'], 255))
        p.bg = th['body']
        p.text(ox + 20, 44, f'{t}: new days switch glyph beside Calendar and Clock', 12, ink(I, 0.62), 500)
        for r, size in enumerate((16, 20)):
            y = 76 + r * 52
            p.text(ox + 20, y + size / 2, f'{size} px', 10.5, ink(I, 0.42))
            for i, (g, name) in enumerate((('ahead', 'Days switch'), ('calendar', 'Calendar'), ('clock', 'Clock'),
                                           ('clear', 'Clear (hero)'))):
                gx = ox + 80 + i * 110
                p.glyph(g, gx, y, size, ink(I, 0.85))
                p.text(gx + size + 8, y + size / 2, name, 10.5, ink(I, 0.62))
        p.text(ox + 20, 196, 'Header, 4x: rest, hover, active', 10.5, ink(I, 0.42))
        for i, disc in enumerate(('rest', 'hover', 'active')):
            gx, gy, k = ox + 28 + i * 130, 212, 4
            if disc != 'rest':
                p.rr(gx, gy, 24 * k, 24 * k, 12 * k, ink(I, 0.12 if disc == 'hover' else 0.08))
            p.glyph('ahead', gx + 4 * k, gy + 4 * k, 16 * k, ink(A, 1) if disc == 'active' else ink(I, 0.85))
            p.text(gx + 48, gy + 106, disc.capitalize(), 10.5, ink(I, 0.62), anchor='mm')
        p.text(ox + 20, 352, 'Right: the glyph at 6x. Sun leads, chevron points to later days', 10.5, ink(I, 0.42))
        p.glyph('ahead', ox + 404, 212, 96, ink(I, 0.85))
    save(img, 'glyph.png')


CW = 304  # the dock widget card


def calendar_card(p, t, ox, oy, picked, rows):
    """The lower part of the Calendar card: day head, the forecast row, reminders, the action row."""
    th = THEMES[t]
    I, A = th['ink'], th['accent']
    h = 24 + 36 * len(rows) + 8 + 36 + 24
    p.rr(ox - 8, oy - 8, CW + 16, h + 16, 44, th['desk'])
    p.rr(ox, oy, CW, h, 40, (*th['body'], 255))
    p.bg = th['body']
    p.text(ox + 24, oy + 10, '… month grid above', 10.5, ink(I, 0.3))
    y = oy + 24
    for kind, left, right in rows:
        mid = y + 18
        if kind == 'head':
            p.text(ox + 24, mid, left, 13, ink(I, 1), 600)
            p.text(ox + CW - 24, mid, right, 10.5, ink(I, 0.62), anchor='rm')
        elif kind == 'pair':
            p.text(ox + 24, mid, left, 12, ink(I, 0.85))
            p.text(ox + CW - 24, mid, right, 12, ink(I, 0.62), anchor='rm')
        else:
            p.text(ox + 24, mid, left, 12, ink(I, 0.62))
        y += 36
    y += 8
    p.bg = lerp(th['body'], I, 0.12)
    p.rr(ox + 26, y, 122, 36, 18, ink(I, 0.12))
    p.rr(ox + 156, y, 122, 36, 18, ink(I, 0.12))
    p.text(ox + 87, y + 18, 'Remind me', 13, ink(I, 1), 600, anchor='mm')
    p.text(ox + 217, y + 18, 'Both dates', 13, ink(I, 1), 600, anchor='mm')
    return h


def calendar_board():
    cw = CW + 48
    cases = [
        ('Tomorrow, with reminders', [('head', 'Wed, 16 Dec', 'Tomorrow'), ('pair', 'Light rain', 'H 24°  L 15°'),
                                      ('pair', 'Call the bank', '10:00 AM'), ('pair', 'Gym', '6:30 PM')]),
        ('Tomorrow, no reminders', [('head', 'Wed, 16 Dec', 'Tomorrow'), ('pair', 'Partly cloudy', 'H 26°  L 16°'),
                                    ('note', 'No reminders yet', '')]),
        ('In 6 days: no forecast', [('head', 'Mon, 21 Dec', 'In 6 days'), ('note', 'No reminders yet', '')]),
    ]
    img, p = board(3, 2, cw, 300, top=0)
    for r, t in enumerate(THEMES):
        for c, (cap, rows) in enumerate(cases):
            x, y = c * cw + 24, r * 300 + 34
            p.bg = BOARD
            p.text(x, y - 16, f'{t}: {cap}', 12, LABEL, 500)
            calendar_card(p, t, x, y, cap, rows)
    save(img, 'calendar-day.png')


if __name__ == '__main__':
    stale_board()
    glyph_board()
    calendar_board()

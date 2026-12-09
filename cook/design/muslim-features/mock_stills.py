"""Static design mocks for the Muslim-user features. Never controls the desktop. Needs Pillow (mock only).
Rough stand-ins for the real D2D drawing; sizes follow layout.rs (panel 360 x 128, chips at y 92) and the dock card (304 wide)."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
S = 2
FONT = 'C:/Windows/Fonts/SegUIVar.ttf'
W, H = 360, 128
LAMP = (255, 180, 84)
THEMES = {
    'Classic': dict(body=(0, 0, 0, 255), ink=(255, 255, 255), accent=LAMP),
    'Midnight': dict(body=(11, 16, 32, 255), ink=(232, 238, 255), accent=LAMP),
    'Ember': dict(body=(23, 17, 13, 255), ink=(246, 235, 221), accent=LAMP),
    'Moss': dict(body=(14, 23, 18, 255), ink=(228, 241, 232), accent=LAMP),
    'Light': dict(body=(236, 238, 242, 255), ink=(20, 22, 26), accent=(154, 82, 0)),
    'Frosted tint': dict(body=(16, 20, 32, 189), ink=(255, 255, 255), accent=LAMP),
    'Liquid glass': dict(body=(16, 24, 42, 194), ink=(255, 255, 255), accent=LAMP),
}
BOARD, LABEL = (32, 33, 38), (170, 172, 180)


def font(size, weight=400):
    f = ImageFont.truetype(FONT, int(size * S))
    try:
        f.set_variation_by_axes([weight])
    except OSError:
        pass
    return f


def mix(ink, a):
    return (*ink, int(255 * max(0.0, min(1.0, a))))


class Pen:
    """ImageDraw that composites each shape (RGBA ink lays over the body; plain ImageDraw would replace it)."""

    def __init__(self, im):
        self.im = im

    def draw(self, fn):
        layer = Image.new('RGBA', self.im.size, (0, 0, 0, 0))
        fn(ImageDraw.Draw(layer))
        if self.im.mode == 'RGBA':
            self.im.alpha_composite(layer)
        else:
            self.im.paste(layer, (0, 0), layer)

    def text(self, xy, s, font=None, fill=None, anchor=None):
        self.draw(lambda g: g.text(xy, s, font=font, fill=fill, anchor=anchor))

    def rounded_rectangle(self, box, radius=0, fill=None):
        self.draw(lambda g: g.rounded_rectangle(box, radius=radius, fill=fill))

    def rectangle(self, box, fill=None):
        self.draw(lambda g: g.rectangle(box, fill=fill))

    def line(self, pts, fill=None, width=1, joint=None):
        self.draw(lambda g: g.line(pts, fill=fill, width=width, joint=joint))

    def ellipse(self, box, fill=None, outline=None, width=1):
        self.draw(lambda g: g.ellipse(box, fill=fill, outline=outline, width=width))


def text(d, x, y, s, size, fill, weight=400, anchor='lm'):
    d.text((x * S, y * S), s, font=font(size, weight), fill=fill, anchor=anchor)


def rr(d, box, r, fill):
    d.rounded_rectangle([v * S for v in box], radius=r * S, fill=fill)


def line(d, pts, col, w=1.75):
    d.line([(x * S, y * S) for x, y in pts], fill=col, width=int(w * S), joint='curve')


def check(d, cx, cy, col, k=1.0, w=1.75):
    line(d, [(cx - 4 * k, cy), (cx - 1 * k, cy + 3 * k), (cx + 4.5 * k, cy - 3.5 * k)], col, w)


def ring(d, cx, cy, r, col, w=1.5):
    d.ellipse([(cx - r) * S, (cy - r) * S, (cx + r) * S, (cy + r) * S], outline=col, width=int(w * S))


def disc(d, cx, cy, r, col):
    d.ellipse([(cx - r) * S, (cy - r) * S, (cx + r) * S, (cy + r) * S], fill=col)


def eyes(d, cx, cy, acc):
    for dx in (-12.5, 12.5):
        rr(d, (cx + dx - 4.75, cy - 9, cx + dx + 4.75, cy + 9), 4.75, acc + (255,))


def sheet(cells, cols, cw, ch, title):
    pad, lab = 24, 26
    rows = (len(cells) + cols - 1) // cols
    img = Image.new('RGB', ((cw + pad) * cols * S + pad * S, ((ch + lab + pad) * rows + 40) * S), BOARD)
    d = Pen(img)
    text(d, pad, 20, title, 13, LABEL, 600)
    for i, (label, im) in enumerate(cells):
        x = pad + (i % cols) * (cw + pad)
        y = 40 + (i // cols) * (ch + lab + pad)
        text(d, x, y + 8, label, 11, LABEL)
        img.paste(im, (x * S, (y + lab) * S), im)
    return img


def notice(theme, line1, w=360):
    t = THEMES[theme]
    im = Image.new('RGBA', (w * S, 46 * S), (0, 0, 0, 0))
    d = Pen(im)
    rr(d, (0, 0, w, 46), 23, t['body'])
    eyes(d, 38, 23, t['accent'])
    text(d, 78, 23, line1, 13, mix(t['ink'], 1), 600)
    return im


# ---------------------------------------------------------------- A. Hijri calendar
# Rajab 1448 began on Thu 10 Dec 2026 (stand-in data); Jumada II 1448 began Thu 11 Nov 2026 (29 days).
import datetime as dt
MONTH_START = [(dt.date(2026, 11, 11), 'Jumada II', 'Jum2'), (dt.date(2026, 12, 10), 'Rajab', 'Raj'), (dt.date(2027, 1, 9), "Sha'ban", 'Sha')]


def hijri(day):
    for start, name, short in reversed(MONTH_START):
        if day >= start:
            return (day - start).days + 1, name, short
    return 20, 'Jumada II', 'Jum2'


TODAY = dt.date(2026, 12, 10)


def cal_card(theme, mode, rows_note=True):
    """mode: 'h' Hijri first, 'g' Gregorian first, 'o' Gregorian only (today's look)."""
    t = THEMES[theme]
    ink, acc = t['ink'], t['accent']
    cw = 304
    rowh = 32 if mode == 'o' else 36
    ch = 22 + 22 + 6 + rowh * 6 + 12 + (62 if rows_note else 0) + 8
    im = Image.new('RGBA', (cw * S, ch * S), (0, 0, 0, 0))
    d = Pen(im)
    rr(d, (0, 0, cw, ch), 26, t['body'])
    mid = hijri(dt.date(2026, 12, 15))
    if mode == 'h':
        title, sub = f'{mid[1]} 1448', 'Dec 2026'
    else:
        title, sub = 'December 2026', ('Rajab 1448' if mode == 'g' else '')
    text(d, 20, 24, title, 13, mix(ink, 1), 700)
    text(d, cw - 64, 24, sub, 10.5, mix(ink, 0.62), 400, 'rm')
    line(d, [(cw - 50, 20), (cw - 54, 24), (cw - 50, 28)], mix(ink, 0.62), 1.5)
    line(d, [(cw - 30, 20), (cw - 26, 24), (cw - 30, 28)], mix(ink, 0.62), 1.5)
    x0, x1 = 20 + 24, cw - 20
    cwid = (x1 - x0) / 7
    for i, n in enumerate(['Mo', 'Tu', 'We', 'Th', 'Fr', 'Sa', 'Su']):
        text(d, x0 + cwid * (i + .5), 46, n, 10.5, mix(ink, 0.62), 500, 'mm')
    first = dt.date(2026, 11, 30)
    y = 58
    for r in range(6):
        mon = first + dt.timedelta(days=7 * r)
        wk = (mon + dt.timedelta(days=3)).isocalendar()[1]
        text(d, 32, y + rowh / 2, str(wk), 10.5, mix(ink, 0.62), 400, 'mm')
        for c in range(7):
            day = mon + dt.timedelta(days=7 * 0 + c)
            cx = x0 + cwid * (c + .5)
            cy = y + rowh / 2
            inside = day.month == 12
            band = dt.date(2026, 12, 14) <= day <= dt.date(2026, 12, 17)
            if band:
                rr(d, (cx - cwid / 2, cy - 15 if mode != 'o' else cy - 13, cx + cwid / 2, cy + 15 if mode != 'o' else cy + 13), 15, mix(ink, 0.12))
            is_today = day == TODAY
            hd, hname, hshort = hijri(day)
            greg = str(day.day)
            if mode == 'o':
                if inside:
                    col = acc + (255,) if is_today else mix(ink, 0.9)
                    text(d, cx, cy, greg, 12, col, 500, 'mm')
            else:
                prim, sec = (str(hd), greg) if mode == 'h' else (greg, str(hd))
                if mode == 'h' and hd == 1:
                    sec = hshort  # first of a Hijri month: its name replaces the small Gregorian day
                if mode == 'g' and hd == 1:
                    sec = hshort
                dim = 1.0 if inside else 0.3
                col = acc + (255,) if is_today else mix(ink, 0.9 * dim)
                text(d, cx, cy - 5, prim, 12, col, 500, 'mm')
                text(d, cx, cy + 9, sec, 10.5, mix(ink, 0.42 * dim if sec != hshort else 0.62 * dim), 400, 'mm')
            if day == dt.date(2026, 12, 21):  # a day with a reminder: the existing small dot under the number
                disc(d, cx, cy + 13, 1.6, mix(ink, 0.62)) if mode == 'o' else disc(d, cx + 12, cy - 12, 1.8, mix(ink, 0.62))
        y += rowh
    if rows_note:
        y += 6
        rr(d, (12, y, cw - 12, y + 26), 13, mix(ink, 0.08))
        text(d, 24, y + 13, 'Mon 14 Dec to Thu 17 Dec', 11, mix(ink, 1), 600)
        text(d, cw - 24, y + 13, '5 to 8 Rajab' if mode != 'o' else '', 10.5, mix(ink, 0.62), 400, 'rm')
        rr(d, (12, y + 30, cw - 12, y + 56), 13, mix(ink, 0.08))
        text(d, 24, y + 43, 'No reminders', 11, mix(ink, 0.62))
    return im


def today_tile(theme, mode):
    t = THEMES[theme]
    ink = t['ink']
    im = Image.new('RGBA', (110 * S, 80 * S), (0, 0, 0, 0))
    d = Pen(im)
    rr(d, (0, 0, 110, 80), 14, mix(ink, 0.08))
    if mode == 'h':
        text(d, 12, 24, '1', 30, mix(ink, 1), 600)
        text(d, 12, 56, 'Thu, Rajab', 10.5, mix(ink, 1), 400)
        text(d, 12, 70, '10 Dec 2026', 10.5, mix(ink, 0.62), 400)
    else:
        text(d, 12, 24, '10', 30, mix(ink, 1), 600)
        text(d, 12, 56, 'Thu, Dec', 10.5, mix(ink, 1), 400)
        text(d, 12, 70, '1 Rajab 1448 AH', 10.5, mix(ink, 0.62), 400)
    return im


def still_calendar():
    cells = [('Hijri first (new default), Classic', cal_card('Classic', 'h')),
             ('Gregorian first, Classic', cal_card('Classic', 'g')),
             ('Gregorian only (today\'s look, Light)', cal_card('Light', 'o'))]
    img = sheet(cells, 3, 304, 330, 'A. Calendar card: week numbers on, today Thu 10 Dec, range 14 to 17 Dec, reminder dot on 21 Dec')
    d = Pen(img)
    base_y = img.height
    ext = Image.new('RGB', (img.width, 150 * S), BOARD)
    img2 = Image.new('RGB', (img.width, img.height + 150 * S), BOARD)
    img2.paste(img, (0, 0))
    d2 = Pen(img2)
    text(d2, 24, base_y / S + 12, 'Notch Today tile (same setting): Hijri first, then Gregorian first', 11, LABEL)
    for i, m in enumerate(('h', 'g')):
        tile = today_tile('Classic', m)
        img2.paste(tile.convert('RGB'), ((24 + i * 130) * S, int(base_y + 30 * S)), tile)
    return img2


# ---------------------------------------------------------------- B/D. notch Prayer tab, Friday and extra notices
CHIPS = [('Fajr', '05:10'), ('Jumu\'ah', '12:10'), ('Asr', '15:20'), ('Maghrib', '17:50'), ('Isha', '19:10')]


def chips(d, ink, acc, cur, nxt, marks=None, y=92):
    cw = (W - 2 * 26 - 4 * 6) / 5
    for i, (n, tm) in enumerate(CHIPS):
        x = 26 + (cw + 6) * i
        f = 0.18 if i == nxt else 0.12 if i == cur else 0.08
        rr(d, (x, y, x + cw, y + 28), 14, mix(ink, f))
        a = 1.0 if i in (cur, nxt) else 0.62
        text(d, x + cw / 2, y + 7, n, 10.5, mix(ink, a), 400, 'mm')
        text(d, x + cw / 2, y + 20, tm, 10.5, mix(ink, 1 if i == cur else 0.85), 600 if i == cur else 400, 'mm')
        if i == nxt:
            rr(d, (x + cw / 2 - 7, y + 29, x + cw / 2 + 7, y + 32), 1.5, acc + (255,))
        if marks and marks[i]:
            mark(d, x + 10, y + 20, marks[i], ink)


def mark(d, cx, cy, kind, ink):
    if kind == 'done':
        check(d, cx, cy, mix(ink, 1), 0.7, 1.5)
    elif kind == 'late':
        check(d, cx - 1, cy, mix(ink, 1), 0.7, 1.5)
        disc(d, cx + 5, cy + 3, 1.3, mix(ink, 1))
    elif kind == 'missed':
        line(d, [(cx - 3, cy), (cx + 3, cy)], mix(ink, 0.42), 1.5)
    elif kind == 'open':
        ring(d, cx, cy, 3.2, mix(ink, 0.62), 1.25)


def sun_arc(d, ink, acc):
    x0, x1 = 206, 336
    pts = [(x0 + (x1 - x0) * i / 40, 66 - 30 * (1 - ((i / 20) - 1) ** 2)) for i in range(41)]
    line(d, pts, mix(ink, 0.18), 1.75)
    line(d, pts[:26], mix(ink, 0.42), 1.75)
    disc(d, *pts[26], 5, acc + (255,))


def prayer_panel(theme, name, left, cur, nxt, marks=None, hijri='29 Jumada II 1448 AH', arc=True):
    t = THEMES[theme]
    ink, acc = t['ink'], t['accent']
    im = Image.new('RGBA', (W * S, H * S), (0, 0, 0, 0))
    d = Pen(im)
    rr(d, (0, 0, W, H), 40, t['body'])
    text(d, 26, 41, name, 22, mix(ink, 1), 700)
    text(d, 26, 63, left, 13, mix(ink, 0.85), 600)
    text(d, W - 26, 14, hijri, 10.5, mix(ink, 0.62), 400, 'rm')
    if arc:
        sun_arc(d, ink, acc)
    chips(d, ink, acc, cur, nxt, marks)
    return im


def still_friday():
    cells = [("Friday: hero and chip say Jumu'ah", prayer_panel('Classic', "Jumu'ah", 'in 42 min', 0, 1, hijri='1 Rajab 1448 AH')),
             ('Thursday, same time: Dhuhr as today', prayer_panel('Classic', 'Dhuhr', 'in 42 min', 0, 1, hijri='30 Jumada II 1448 AH'))]
    cells[1][1].paste(Image.new('RGBA', (1, 1)), (0, 0))
    img = sheet(cells, 2, W, H, "B. Jumu'ah on the Prayer tab")
    # notices
    d = Pen(img)
    lines = [("Friday. Surah al-Kahf today.", "Kahf nudge, 30 min after sunrise, silent"),
             ("Jumu'ah in 45 min.", "Jumu'ah reminder (Friday only)"),
             ("Jumu'ah now.", "Existing prayer notice, name changed on Friday"),
             ("Last third of the night.", "Tahajjud (D)"),
             ("Duha time has begun.", "Duha (D)"),
             ("Tomorrow is a sunnah fast.", "Monday or Thursday (D), at Isha"),
             ("White day fast tomorrow.", "13th to 15th (D), at Isha"),
             ("Arafah is tomorrow. Fast if able.", "Arafah (D), at Isha"),
             ("Eid mubarak. Prayer after sunrise.", "Eid (D), at sunrise"),
             ("Eid tomorrow, insha'Allah.", "Eid eve (D), at Isha"),
             ("Time for a little dhikr.", "Dhikr nudge (E), 5 min after each prayer"),
             ]
    base = img.height
    out = Image.new('RGB', (img.width, base + (len(lines) // 2 + 1) * 62 * S + 40 * S), BOARD)
    out.paste(img, (0, 0))
    d = Pen(out)
    text(d, 24, base / S + 6, 'Notices (the existing notice row; each is one prayer_tab event kind)', 11, LABEL)
    for i, (l, cap) in enumerate(lines):
        x = 24 + (i % 2) * 384
        y = base / S + 26 + (i // 2) * 62
        n = notice('Classic', l)
        out.paste(n.convert('RGB'), (x * S, int(y * S)), n)
        text(d, x, y + 54, cap, 10, LABEL)
    return out


# ---------------------------------------------------------------- E. tasbih
PHRASES = [('SubhanAllah', 33), ('Alhamdulillah', 33), ('Allahu akbar', 34), ('Free', 0)]


def tasbih(theme, sel, count, pressed=False):
    t = THEMES[theme]
    ink, acc = t['ink'], t['accent']
    im = Image.new('RGBA', (W * S, H * S), (0, 0, 0, 0))
    d = Pen(im)
    rr(d, (0, 0, W, H), 40, t['body'])
    name, target = PHRASES[sel]
    text(d, 26, 16, 'Dhikr', 10.5, mix(ink, 0.62), 500)
    text(d, 26, 52, str(count), 34, mix(ink, 1), 600)
    text(d, 26, 78, f'of {target}' if target else 'no limit', 10.5, mix(ink, 0.62))
    # the bead: one big capsule, the whole thing is the tap target
    bx0, bx1, by0, by1 = 126, 334, 28, 80
    rr(d, (bx0, by0, bx1, by1), 26, mix(ink, 0.18 if pressed else 0.08))
    text(d, (bx0 + bx1) / 2, 44, name, 13, mix(ink, 1), 600, 'mm')
    text(d, (bx0 + bx1) / 2, 58, 'Tap to count' if count == 0 else ('Done. Tap to go on.' if target and count >= target else ' '), 10.5, mix(ink, 0.62), 400, 'mm')
    # progress track inside the bead's foot (progress fill, allowed accent)
    tx0, tx1 = bx0 + 40, bx1 - 40
    if target:
        rr(d, (tx0, 70, tx1, 73), 1.5, mix(ink, 0.18))
        w = (tx1 - tx0) * min(1, count / target)
        if w > 0:
            rr(d, (tx0, 70, tx0 + max(w, 3), 73), 1.5, acc + (255,))
    # phrase chips
    cw = (W - 2 * 26 - 3 * 6) / 4
    for i, (n, tg) in enumerate(PHRASES):
        x = 26 + (cw + 6) * i
        rr(d, (x, 92, x + cw, 120), 14, mix(ink, 0.18 if i == sel else 0.08))
        text(d, x + cw / 2, 99, n if n != 'Alhamdulillah' else 'Alhamdulillah', 10.5, mix(ink, 1 if i == sel else 0.62), 400, 'mm')
        text(d, x + cw / 2, 112, str(tg) if tg else 'any', 10.5, mix(ink, 0.85 if i == sel else 0.62), 400, 'mm')
        if i == sel:
            rr(d, (x + cw / 2 - 7, 121, x + cw / 2 + 7, 124), 1.5, acc + (255,))
    # reset: small round chip, top right, only after the first count
    if count:
        rr(d, (W - 26 - 54, 8, W - 26, 26), 9, mix(ink, 0.08))
        text(d, W - 26 - 27, 17, 'Reset', 10.5, mix(ink, 0.85), 400, 'mm')
    return im


def still_tasbih():
    cells = [('Empty: first phrase', tasbih('Classic', 0, 0)),
             ('Counting (the bead lightens on press)', tasbih('Classic', 1, 17, True)),
             ('Target reached: track full, text changes', tasbih('Classic', 0, 33)),
             ('Free count', tasbih('Classic', 3, 112)),
             ('Light', tasbih('Light', 2, 20)),
             ('Liquid glass', tasbih('Liquid glass', 2, 20))]
    return sheet(cells, 2, W, H, 'E. Dhikr tab (optional notch tab, off by default)')


# ---------------------------------------------------------------- G. tracking
def still_tracking():
    marks = ['done', 'late', 'missed', 'open', None]
    p = prayer_panel('Classic', 'Maghrib', 'in 1 h 10 min', 3, 3, marks=marks, arc=True, hijri='1 Rajab 1448 AH')
    p2 = prayer_panel('Light', 'Maghrib', 'in 1 h 10 min', 3, 3, marks=marks, arc=True, hijri='1 Rajab 1448 AH')
    cells = [('Prayer tab, tracking on: done, late, missed, open now, not yet', p), ('Light', p2)]
    img = sheet(cells, 2, W, H, 'G. Prayer tracking marks (ink only)')
    base = img.height
    out = Image.new('RGB', (img.width, base + 250 * S), BOARD)
    out.paste(img, (0, 0))
    d = Pen(out)
    ink = (255, 255, 255)
    # legend
    text(d, 24, base / S + 14, 'Marks, 8 px, ink only', 11, LABEL)
    for i, (k, cap) in enumerate([('done', 'Done: tapped inside its window'), ('late', 'Late: tapped after the window'),
                                  ('missed', 'Missed: window ended, no tap'), ('open', 'Open: its window is now, tap to mark')]):
        y = base / S + 36 + i * 22
        rr(d, (24, y - 9, 24 + 36, y + 9), 9, (255, 255, 255, 20))
        mark(d, 42, y, k, ink)
        text(d, 72, y, cap, 11, (220, 222, 228))
    # dock card note
    cx, cy, cw = 420, base / S + 14, 304
    text(d, cx, cy, 'Dock Prayer card, note under the slots', 11, LABEL)
    rr(d, (cx, cy + 12, cx + cw, cy + 190), 26, (0, 0, 0, 255))
    text(d, cx + 18, cy + 36, 'Maghrib in 1 h 10 min', 13, mix(ink, 1), 700)
    text(d, cx + cw - 18, cy + 36, '1 Rajab', 10.5, mix(ink, 0.62), 400, 'rm')
    for i, (n, tm, a) in enumerate([('Fajr', '05:10', .42), ('Jumu\'ah', '12:10', .42), ('Asr', '15:20', .42), ('Maghrib', '17:50', 1)]):
        y = cy + 62 + i * 20
        if n == 'Maghrib':
            rr(d, (cx + 8, y - 10, cx + cw - 8, y + 10), 10, mix(ink, 0.18))
        text(d, cx + 18, y, n, 11, mix(ink, a), 600 if n == 'Maghrib' else 400)
        text(d, cx + cw - 18, y, tm, 11, mix(ink, a), 600 if n == 'Maghrib' else 400, 'rm')
    text(d, cx + 18, cy + 160, 'This week 28 of 35', 10.5, mix(ink, 0.62))
    return out


# ---------------------------------------------------------------- C and settings
def settings_still():
    ink = (255, 255, 255)
    w, h = 1000, 780
    im = Image.new('RGB', (w * S, h * S), BOARD)
    d = Pen(im)
    text(d, 24, 20, 'Settings > Prayer (existing page). New or changed rows are marked with a Lamp dot in this sheet only.', 12, LABEL, 600)

    def card(x, y, label, rows, cw=460):
        text(d, x, y, label, 10.5, mix(ink, 0.62), 500)
        hh = len(rows) * 44 + 12
        rr(d, (x, y + 10, x + cw, y + 10 + hh), 16, (255, 255, 255, 20))
        for i, (a, b, c, k, new) in enumerate(rows):
            yy = y + 16 + i * 44
            text(d, x + 16, yy + 14, a, 12, mix(ink, 1), 600)
            if new:
                disc(d, x - 8, yy + 14, 3, LAMP + (255,))
            text(d, x + 16, yy + 31, b, 10.5, mix(ink, 0.62))
            if k == 'combo':
                rr(d, (x + cw - 16 - 170, yy + 8, x + cw - 16, yy + 36), 14, mix(ink, 0.12))
                text(d, x + cw - 16 - 158, yy + 22, c, 11, mix(ink, 1))
            elif k == 'combo2':
                rr(d, (x + cw - 16 - 230, yy + 8, x + cw - 16, yy + 36), 14, mix(ink, 0.12))
                text(d, x + cw - 16 - 218, yy + 22, c, 11, mix(ink, 1))
            elif k in ('on', 'off'):
                on = k == 'on'
                rr(d, (x + cw - 16 - 40, yy + 10, x + cw - 16, yy + 34), 12, LAMP + (255,) if on else mix(ink, 0.18))
                kx = x + cw - 16 - 22 if on else x + cw - 16 - 38
                d.ellipse([kx * S, (yy + 13) * S, (kx + 20) * S, (yy + 31) * S], fill=(20, 22, 26) if on else (230, 230, 235))
        return hh + 40

    L = 40
    y = card(L, 50, 'Reminders', [('Prayer reminders', 'Worked out here from your Weather location.', '', 'on', False),
                                  ('Prayer method', 'Pick the one your mosque follows.', 'Egyptian General Authority', 'combo2', True),
                                  ('Hijri date', 'Moon sighting differs by country.', 'As calculated', 'combo', True),
                                  ('Heads-up before the prayer', '', 'Off', 'combo', False)])
    y2 = card(L, 50 + y, 'Friday', [("Jumu'ah reminder", 'Before the prayer, on Fridays.', '45 min', 'combo', True),
                                   ('Surah al-Kahf nudge', 'A quiet line on Friday morning.', '', 'on', True)])
    y3 = card(L, 50 + y + y2, 'Sunnah', [('Tahajjud reminder', 'At the start of the last third of the night.', '', 'off', True),
                                       ('Duha reminder', 'Shortly after sunrise.', '', 'off', True),
                                       ('Sunnah fasting', 'The evening before.', 'Off', 'combo', True),
                                       ('Eid and Arafah notices', 'Follows the Hijri date above.', '', 'on', True)])
    card(L, 50 + y + y2 + y3, 'Daily practice', [('Dhikr after prayer', 'A short nudge, 5 min after each prayer.', '', 'off', True),
                                                 ('Prayer tracking', 'Tap a prayer to mark it. Kept on this PC.', '', 'off', True)])
    X = 540
    y = card(X, 50, 'Sound', [('Sound for', 'Pick a prayer, then its sound.', 'Fajr', 'combo', True),
                              ('Prayer sound', 'Fajr only.', 'Takbeer (short)', 'combo2', False),
                              ('Browse...', 'Choose a sound file.', '', 'none', False)])
    # method list open
    text(d, X, 50 + y + 8, 'Prayer method list, 9 rows (first four keep their place)', 10.5, mix(ink, 0.62), 500)
    ly = 50 + y + 24
    rr(d, (X, ly, X + 300, ly + 9 * 26 + 12), 16, (255, 255, 255, 28))
    names = ['Egyptian General Authority', 'Muslim World League', 'Umm al-Qura', 'ISNA (North America)', 'University of Karachi',
             'Diyanet (Turkey)', 'Kuwait', 'Qatar', 'Tehran (Geophysics)']
    for i, n in enumerate(names):
        yy = ly + 12 + i * 26
        if i == 0:
            rr(d, (X + 6, yy - 2, X + 294, yy + 22), 12, mix(ink, 0.18))
        text(d, X + 18, yy + 10, n, 11, mix(ink, 1 if i == 0 else 0.85))
        if i >= 4:
            disc(d, X + 284, yy + 10, 3, LAMP + (255,))
    text(d, X, ly + 9 * 26 + 38, 'Hijri date list: -2 days, -1 day, As calculated, +1 day, +2 days', 10.5, mix(ink, 0.62))
    text(d, X, ly + 9 * 26 + 56, 'Sound for list: All prayers, Fajr, Dhuhr or Jumu\'ah, Asr, Maghrib, Isha', 10.5, mix(ink, 0.62))
    text(d, X, ly + 9 * 26 + 74, 'Sunnah fasting list: Off, Mondays and Thursdays, White days, Both', 10.5, mix(ink, 0.62))
    text(d, X, ly + 9 * 26 + 92, "Jumu'ah list: Off, 30, 45, 60, 90 min", 10.5, mix(ink, 0.62))
    return im


# ---------------------------------------------------------------- themes
def themes_calendar():
    cells = [(n, cal_card(n, 'h', rows_note=False)) for n in THEMES]
    return sheet(cells, 4, 304, 290, 'A. Hijri-first calendar card in all seven themes (today is the only Lamp number)')


def themes_notch():
    cells = []
    for n in THEMES:
        cells.append((n + ': tracking marks', prayer_panel(n, 'Maghrib', 'in 1 h 10 min', 3, 3, marks=['done', 'late', 'missed', 'open', None], hijri='1 Rajab 1448 AH')))
        cells.append((n + ': tasbih', tasbih(n, 0, 17)))
    return sheet(cells, 2, W, H, 'G and E: tracking marks and the tasbih in all seven themes')


def main():
    still_calendar().save(HERE / '01-calendar.png')
    still_friday().save(HERE / '02-friday-and-notices.png')
    still_tasbih().save(HERE / '03-tasbih.png')
    still_tracking().save(HERE / '04-tracking.png')
    settings_still().save(HERE / '05-settings.png')
    themes_calendar().save(HERE / '06-themes-calendar.png')
    themes_notch().save(HERE / '07-themes-notch.png')


if __name__ == '__main__':
    main()

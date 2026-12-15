"""Static mocks for rain-chance.md, media-output.md and notch-keys.md. Drawn from the code's numbers (layout.rs,
tab_art.rs, media.rs); never controls the desktop. Needs Pillow (mock only). Run: python cook/design/notch-extras-mocks.py"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
S = 2  # 1 DIP = 2 px
FONT = 'C:/Windows/Fonts/SegUIVar.ttf'
THEMES = {
    'Classic': dict(body=(0, 0, 0, 255), ink=(255, 255, 255), accent=(255, 180, 84), on_acc=(20, 22, 26)),
    'Light': dict(body=(236, 238, 242, 255), ink=(20, 22, 26), accent=(154, 82, 0), on_acc=(255, 255, 255)),
}
BOARD, LABEL, DESK = (32, 33, 38), (170, 172, 180), (108, 108, 108)
RED = (255, 90, 90, 255)


def font(size, weight=400):
    f = ImageFont.truetype(FONT, int(size * S))
    try:
        f.set_variation_by_axes([weight])
    except OSError:
        pass
    return f


def width(s, size, weight=400):
    return font(size, weight).getlength(s) / S


def mix(ink, a):
    return (*ink[:3], int(255 * max(0.0, min(1.0, a))))


def text(d, x, y, s, size, fill, weight=400, anchor='lm'):
    d.text((x * S, y * S), s, font=font(size, weight), fill=fill, anchor=anchor)


def fit(s, size, room, weight=400):
    """Trailing ellipsis, as DirectWrite's character trimming does."""
    if width(s, size, weight) <= room:
        return s
    while s and width(s + '…', size, weight) > room:
        s = s[:-1]
    return s.rstrip() + '…'


def rr(d, box, r, fill=None, outline=None, w=0):
    d.rounded_rectangle([v * S for v in box], radius=r * S, fill=fill, outline=outline, width=int(w * S))


def line(d, pts, col, w=1.75):
    d.line([(x * S, y * S) for x, y in pts], fill=col, width=max(1, int(w * S)), joint='curve')


def arc(d, cx, cy, r, a0, a1, col, w=1.75):
    d.arc([(cx - r) * S, (cy - r) * S, (cx + r) * S, (cy + r) * S], a0, a1, fill=col, width=int(w * S))


def glyph(d, kind, x, y, size, col):
    k = size / 20.0
    w = 1.75 * max(0.7, k)
    P = lambda px, py: (x + px * k, y + py * k)
    if kind in ('clear', 'part'):
        cx, cy = P(10, 10) if kind == 'clear' else P(7.5, 7.5)
        arc(d, cx, cy, 4 * k, 0, 360, col, w)
        if kind == 'clear':
            for a, b in (((10, 1.5), (10, 3)), ((10, 17), (10, 18.5)), ((1.5, 10), (3, 10)), ((17, 10), (18.5, 10))):
                line(d, [P(*a), P(*b)], col, w)
    if kind in ('part', 'cloud', 'rain', 'storm'):
        arc(d, *P(8, 11), 3.5 * k, 150, 300, col, w)
        arc(d, *P(12.5, 10), 4 * k, 200, 30, col, w)
        line(d, [P(5, 14.5), P(16, 14.5)], col, w)
    if kind == 'rain':
        for px in (7, 10, 13):
            line(d, [P(px, 16.5), P(px - 1, 18.5)], col, w)
    if kind == 'speaker':
        line(d, [P(3, 8), P(6, 8), P(10, 4.5), P(10, 15.5), P(6, 12), P(3, 12), P(3, 8)], col, w)
        arc(d, *P(10, 10), 4 * k, -45, 45, col, w)
        arc(d, *P(10, 10), 7 * k, -45, 45, col, w)
    if kind == 'prev':
        line(d, [P(6, 5), P(6, 15)], col, w)
        line(d, [P(15, 5), P(8, 10), P(15, 15), P(15, 5)], col, w)
    if kind == 'next':
        line(d, [P(14, 5), P(14, 15)], col, w)
        line(d, [P(5, 5), P(12, 10), P(5, 15), P(5, 5)], col, w)
    if kind == 'pause':
        line(d, [P(7, 5), P(7, 15)], col, w)
        line(d, [P(13, 5), P(13, 15)], col, w)
    if kind == 'clock':
        arc(d, *P(10, 10), 7 * k, 0, 360, col, w)
        line(d, [P(10, 6), P(10, 10), P(13, 12)], col, w)
    if kind == 'bars':
        for i, h in enumerate((6, 10, 8, 13)):
            line(d, [P(4 + i * 4, 17), P(4 + i * 4, 17 - h)], col, w)
    if kind == 'timer':
        arc(d, *P(10, 11), 6.5 * k, 0, 360, col, w)
        line(d, [P(8, 2.5), P(12, 2.5)], col, w)
        line(d, [P(10, 11), P(10, 7.5)], col, w)
    if kind == 'shelf':
        rr(d, (*P(3, 5), *P(17, 16)), 3 * k, outline=col, w=w)
        line(d, [P(3, 11), P(7, 11), P(8, 13), P(12, 13), P(13, 11), P(17, 11)], col, w)
    if kind == 'tiles':
        rr(d, (*P(3, 3), *P(9, 17)), 2 * k, outline=col, w=w)
        rr(d, (*P(11, 3), *P(17, 9)), 2 * k, outline=col, w=w)
        rr(d, (*P(11, 11), *P(17, 17)), 2 * k, outline=col, w=w)
    if kind == 'beads':
        for px, py in ((10, 3.5), (15.5, 7), (15.5, 13), (10, 16.5), (4.5, 13), (4.5, 7)):
            arc(d, *P(px, py), 1.4 * k, 0, 360, col, w * 0.8)
    if kind == 'days':
        for i, h in enumerate((5, 8, 11, 14)):
            line(d, [P(4 + i * 4, 17), P(4 + i * 4, 17 - h)], col, w)
    if kind == 'chev':
        line(d, [P(7, 5), P(13, 10), P(7, 15)], col, w)


def body(d, th, ox, oy, w, h):
    # the open silhouette: top flares 14 and bottom radius 40
    rr(d, (ox, oy - 40, ox + w, oy + h), 40, fill=th['body'])
    d.rectangle([ox * S, (oy - 40) * S, (ox + w) * S, oy * S], fill=DESK)


def board(cols, rows, cw, ch):
    img = Image.new('RGB', (cols * cw * S, rows * ch * S), BOARD)
    return img, ImageDraw.Draw(img, 'RGBA')


def desk(d, x, y, w, h):
    d.rectangle([x * S, y * S, (x + w) * S, (y + h) * S], fill=DESK)


def label(d, x, y, s, col=LABEL):
    text(d, x, y, s, 11, col, 500)


RAIL = ['clock', 'part', 'bars', 'timer', 'shelf', 'tiles', 'beads']
NAMES = ['Media', 'Weather', 'Prayer', 'Timer', 'Shelf', 'Widgets', 'Dhikr']


def rail(d, th, ox, top, sel, focus=None, ring=True):
    """The hanging rail (layout::rail_*): pad 8 x 4, cells 24 high (86 when expanded), gap 10."""
    ink, acc = th['ink'], th['accent']
    widths = [86 if i == focus else 16 for i in range(7)]
    h = 32 if focus is not None else 15
    total = 16 + sum(widths) + 60
    x0 = ox + 180 - total / 2
    rr(d, (x0, top - 6, x0 + total, top + h), 10, fill=th['body'])
    x = x0 + 8
    for i, g in enumerate(RAIL):
        wcell = widths[i]
        col = mix(acc, 1) if i == sel else mix(ink, 0.62)
        if i == focus:
            rr(d, (x, top + 4, x + 86, top + 28), 12, fill=mix(ink, 0.18))
            if ring:  # focus ring: 2 outside the capsule, 1.75 stroke, Lamp
                rr(d, (x - 2, top + 2, x + 88, top + 30), 14, outline=mix(acc, 1), w=1.75)
            glyph(d, g, x + 8, top + 8, 16, col)
            text(d, x + 54, top + 16, NAMES[i], 11, mix(ink, 1), 600, anchor='mm')
        else:
            glyph(d, g, x + (wcell - 12) / 2, top + (h - 12) / 2 - (0 if focus is None else 0), 12, col)
        x += wcell + 10


# ---------------------------------------------------------------- rain chance


def weather(img, t, ox, oy, cond='Clear', rng='H 31°  L 19°', hours=None, stale=False, cond_strong=0.85):
    th = THEMES[t]
    ink, acc = th['ink'], th['accent']
    d = ImageDraw.Draw(img, 'RGBA')
    body(d, th, ox, oy, 360, 128)
    X, Y = (lambda v: ox + v), (lambda v: oy + v)
    text(d, X(16), Y(19), 'Cairo', 13, mix(ink, 1), 600)
    glyph(d, 'days', X(292), Y(11), 16, mix(ink, 0.8))
    glyph(d, 'clear', X(326), Y(12), 14, mix(ink, 0.8))
    hero = 0.62 if stale else 1.0
    glyph(d, 'clear', X(16), Y(40), 36, mix(ink, hero))
    text(d, X(60), Y(57), '29°', 34, mix(ink, hero), 700)
    text(d, X(16), Y(92), cond, 12, mix(ink, cond_strong))
    if rng:
        text(d, X(164), Y(92), rng, 10.5, mix(ink, 0.62), anchor='rm')
    tx = 176
    rr(d, (X(tx), Y(40), X(tx + 168), Y(112)), 14, fill=mix(ink, 0.08))
    hours = hours if hours is not None else [('4 pm', 'clear', '29°'), ('5 pm', 'part', '29°'), ('6 pm', 'cloud', '28°'), ('7 pm', 'cloud', '27°')]
    if hours:
        pitch = 168 / len(hours)
        for i, (lab, ic, tmp) in enumerate(hours):
            cx = tx + pitch * i + pitch / 2
            text(d, X(cx), Y(58), lab, 10.5, mix(ink, 0.62), anchor='mm')
            glyph(d, ic, X(cx - 7), Y(66), 14, mix(ink, 0.85))
            text(d, X(cx), Y(90), tmp, 12, mix(ink, 1), 600, anchor='mm')
    else:
        text(d, X(tx + 84), Y(76), 'Hours return on next update', 10.5, mix(ink, 0.62), anchor='mm')
    text(d, X(16), Y(106), 'Open-Meteo' + (' · updated 9 h ago' if stale else ''), 10.5, mix(ink, 0.42))
    rail(d, th, ox, oy + 128, 1)
    return d


def rain_sheets():
    out = HERE / 'rain-chance'
    out.mkdir(exist_ok=True)
    wet = [('3 pm', 'part', '26°'), ('4 pm', 'rain', '23°'), ('5 pm', 'rain', '21°'), ('6 pm', 'cloud', '21°')]
    states = [
        ('1  Dry for the 4 hours shown: as today', dict()),
        ('2  Dry now, rain at 4 pm: the line names it', dict(cond='Rain from 4 pm', hours=wet, cond_strong=1.0)),
        ('3  Raining now: the condition word, as today', dict(cond='Rain', hours=[('3 pm', 'rain', '22°'), ('4 pm', 'rain', '21°'), ('5 pm', 'cloud', '21°'), ('6 pm', 'cloud', '20°')])),
        ('4  Report 9 h old: no rain line, no hours', dict(cond='From 9 h ago', rng='', hours=[], stale=True)),
        ('5  Two hours left, the 2nd wet', dict(cond='Rain from 6 pm', hours=[('5 pm', 'part', '24°'), ('6 pm', 'rain', '22°')], cond_strong=1.0)),
        ('6  24-hour clock, longest range', dict(cond='Rain from 16:00', rng='H 104°  L 88°', hours=[('15:00', 'part', '84°'), ('16:00', 'rain', '79°'), ('17:00', 'rain', '77°'), ('18:00', 'cloud', '77°')], cond_strong=1.0)),
    ]
    for t in THEMES:
        cw, ch = 400, 230
        img, d = board(3, 2, cw, ch)
        for n, (cap, kw) in enumerate(states):
            cx, cy = (n % 3) * cw + 20, (n // 3) * ch + 64
            desk(d, cx, cy - 40, 360, 186)
            label(d, cx, cy - 50, cap)
            weather(img, t, cx, cy, **kw)
        img.save(out / f'page-{t.lower()}.png')
    # redline: the shared line, measured
    img, d = board(1, 1, 440, 260)
    desk(d, 40, 40, 360, 186)
    weather(img, 'Classic', 40, 80, cond='Rain from 12 pm', hours=wet, cond_strong=1.0)
    d = ImageDraw.Draw(img, 'RGBA')
    rr(d, (56, 164, 56 + width('Rain from 12 pm', 12), 180), 0, outline=RED, w=1)
    rr(d, (204 - width('H 31°  L 19°', 10.5), 164, 204, 180), 0, outline=(120, 170, 255, 255), w=1)
    label(d, 40, 20, 'Line 84 to 100: condition from x 16 (red, 86 wide at most), range right-aligned to 164 (blue, 51).')
    label(d, 40, 34, 'Both need 145 of the 148 room; past that the range hides (it is in the days tile too).')
    img.save(out / 'redline.png')
    # the dock card's line (card.rs: 304 wide, inset 24, Note row 12/400)
    img, d = board(3, 1, 344, 230)
    lines = [('Rain in the next hour', 'Rain in 40 min. Pack a coat.'), ('Dry now, rain at 4 pm', 'Rain from 4 pm. Take an umbrella.'), ('No rain in the 4 hours', None)]
    for n, (cap, ln) in enumerate(lines):
        th = THEMES['Classic']
        ink = th['ink']
        x, y = n * 344 + 20, 40
        label(d, x, y - 16, cap)
        rr(d, (x, y, x + 304, y + 176), 40, fill=th['body'])
        glyph(d, 'clear' if n else 'part', x + 24, y + 24, 32, mix(ink, 1))
        text(d, x + 64, y + 40, '29°', 24, mix(ink, 1), 700)
        text(d, x + 280, y + 34, 'Cairo', 12, mix(ink, 1), 600, anchor='rm')
        text(d, x + 280, y + 50, 'Clear', 10.5, mix(ink, 0.62), anchor='rm')
        yy = y + 80
        if ln:
            text(d, x + 24, yy, ln, 12, mix(ink, 0.85))
            yy += 24
        rr(d, (x + 24, yy - 4, x + 280, yy + 64), 14, fill=mix(ink, 0.08))
        for i, (lab, ic, tmp) in enumerate([('4 pm', 'rain' if n == 1 else 'clear', '29°'), ('5 pm', 'rain' if n == 1 else 'part', '27°'), ('6 pm', 'cloud', '26°'), ('7 pm', 'cloud', '25°')]):
            cx = x + 24 + 32 + i * 64
            text(d, cx, yy + 10, lab, 10.5, mix(ink, 0.62), anchor='mm')
            glyph(d, ic, cx - 7, yy + 20, 14, mix(ink, 0.85))
            text(d, cx, yy + 46, tmp, 12, mix(ink, 1), 600, anchor='mm')
    img.save(out / 'card.png')


# ---------------------------------------------------------------- media output


def media(img, t, ox, oy, output='Laptop speakers', hover=False, players=1, pressed=False, focus=None):
    th = THEMES[t]
    ink, acc = th['ink'], th['accent']
    d = ImageDraw.Draw(img, 'RGBA')
    h = 152 if output else 128
    body(d, th, ox, oy, 360, h)
    X, Y = (lambda v: ox + v), (lambda v: oy + v)
    rr(d, (X(16), Y(24), X(96), Y(104)), 14, fill=(214, 120, 70, 255))
    text(d, X(344), Y(19), '4:20 pm', 12, mix(ink, 0.62), anchor='rm')
    text(d, X(108), Y(36), 'Golden hour', 15, mix(ink, 1), 600)
    text(d, X(108), Y(54), 'JVKE', 12, mix(ink, 0.62))
    text(d, X(108), Y(71), '1:02', 10.5, mix(ink, 0.62))
    text(d, X(344), Y(71), '3:29', 10.5, mix(ink, 0.62), anchor='rm')
    rr(d, (X(148), Y(69), X(300), Y(73)), 2, fill=mix(ink, 0.18))
    rr(d, (X(148), Y(69), X(196), Y(73)), 2, fill=mix(acc, 1))
    rr(d, (X(108), Y(84), X(140), Y(112)), 14, fill=mix(ink, 0.12))
    glyph(d, 'prev', X(116), Y(90), 16, mix(ink, 0.9))
    rr(d, (X(146), Y(84), X(194), Y(112)), 14, fill=mix(acc, 1))
    glyph(d, 'pause', X(162), Y(90), 16, mix(th['on_acc'], 1))
    rr(d, (X(200), Y(84), X(232), Y(112)), 14, fill=mix(ink, 0.12))
    glyph(d, 'next', X(208), Y(90), 16, mix(ink, 0.9))
    glyph(d, 'speaker', X(247), Y(91), 14, mix(ink, 0.85))
    rr(d, (X(272), Y(96), X(344), Y(100)), 2, fill=mix(ink, 0.18))
    rr(d, (X(272), Y(96), X(316), Y(100)), 2, fill=mix(ink, 0.85))
    if focus:
        fx = dict(play=(146, 84, 194, 112), output=None)[focus]
        if fx:
            rr(d, (X(fx[0] - 2), Y(fx[1] - 2), X(fx[2] + 2), Y(fx[3] + 2)), 16, outline=mix(acc, 1), w=1.75)
    if players > 1:
        for i, nm in enumerate(('Spotify', 'Edge')):
            rr(d, (X(16 + i * 44), Y(108), X(56 + i * 44), Y(124)), 8, fill=mix(ink, 0.18 if i == 0 else 0.08))
            text(d, X(36 + i * 44), Y(116), nm, 9, mix(ink, 1 if i == 0 else 0.62), 500, anchor='mm')
    if output:
        room = (264 if players > 1 else 344) - 108 - 14
        name = fit(output, 10.5, room)
        tw = width(name, 10.5)
        if hover or focus == 'output':
            rr(d, (X(100), Y(116), X(108 + tw + 4 + 10 + 8), Y(140)), 12, fill=mix(ink, 0.24 if pressed else 0.12))
        if focus == 'output':
            rr(d, (X(98), Y(114), X(108 + tw + 4 + 10 + 10), Y(142)), 14, outline=mix(acc, 1), w=1.75)
        strong = 1.0 if (hover or focus == 'output') else 0.62
        text(d, X(108), Y(128), name, 10.5, mix(ink, strong))
        glyph(d, 'chev', X(108 + tw + 4), Y(123), 10, mix(ink, strong))
        if players > 1:
            for i, nm in enumerate(('Shuffle', 'Repeat')):
                rr(d, (X(272 + i * 38), Y(121), X(306 + i * 38), Y(135)), 7, fill=mix(ink, 0.08))
                text(d, X(289 + i * 38), Y(128), nm, 8, mix(ink, 0.62), 500, anchor='mm')
    elif players > 1:
        for i, nm in enumerate(('Shuffle', 'Repeat')):
            rr(d, (X(244 + i * 38), Y(110), X(278 + i * 38), Y(124)), 7, fill=mix(ink, 0.08))
            text(d, X(261 + i * 38), Y(117), nm, 8, mix(ink, 0.62), 500, anchor='mm')
    rail(d, th, ox, oy + h, 0)
    return d, h


def media_sheets():
    out = HERE / 'media-output'
    out.mkdir(exist_ok=True)
    states = [
        ('1  One output: no line, panel 128 as today', dict(output=None)),
        ('2  Two or more outputs: rest', dict()),
        ('3  Hover: ink 1.0 on a raised capsule', dict(hover=True)),
        ('4  Long name, cut with an ellipsis', dict(output='Speakers (Realtek(R) Audio) and more')),
        ('5  Two players: shuffle and repeat share the row', dict(players=2, output='Headphones (WH-1000XM5)')),
        ('6  Two players, one output: as today', dict(players=2, output=None)),
    ]
    for t in THEMES:
        cw, ch = 400, 260
        img, d = board(3, 2, cw, ch)
        for n, (cap, kw) in enumerate(states):
            cx, cy = (n % 3) * cw + 20, (n // 3) * ch + 64
            desk(d, cx, cy - 40, 360, 210)
            label(d, cx, cy - 50, cap)
            media(img, t, cx, cy, **kw)
        img.save(out / f'states-{t.lower()}.png')
    # the popup opened from the line, anchored under the notch body
    img, d = board(1, 1, 440, 470)
    desk(d, 40, 40, 360, 410)
    dd, h = media(img, 'Classic', 40, 80, hover=True, pressed=True)
    th = THEMES['Classic']
    ink, acc = th['ink'], th['accent']
    rows = ['Laptop speakers', 'Headphones (WH-1000XM5)', 'LG HDR 4K']
    px, py = 40 + 100, 80 + h + 24 + 8  # left on the capsule's left, 8 under the rail
    pw, ph = 256, len(rows) * 36 + 16
    rr(dd, (px, py, px + pw, py + ph), 26, fill=th['body'])
    for i, r in enumerate(rows):
        y = py + 8 + i * 36
        if i == 0:
            rr(dd, (px + 8, y, px + pw - 8, y + 36), 18, fill=mix(ink, 0.12))
        glyph(dd, 'speaker', px + 16, y + 8, 20, mix(ink, 0.85))
        text(dd, px + 44, y + 18, fit(r, 12, 160), 12, mix(ink, 1 if i == 0 else 0.85))
        if i == 0:
            arc(dd, px + pw - 24, y + 18, 2.5, 0, 360, mix(acc, 1), 3)
    label(dd, 40, 14, 'Click: the Volume popup\'s output rows only,')
    label(dd, 40, 28, '8 under the rail, left on the capsule. Lamp dot = current.')
    img.save(out / 'popup.png')
    # redline
    img, d = board(1, 1, 440, 300)
    desk(d, 40, 40, 360, 210)
    dd, h = media(img, 'Classic', 40, 80, hover=True)
    rr(dd, (40 + 100, 80 + 116, 40 + 108 + width('Laptop speakers', 10.5) + 22, 80 + 140), 0, outline=RED, w=1)
    line(dd, [(40, 80 + 112), (400, 80 + 112)], (120, 170, 255, 160), 1)
    line(dd, [(40, 80 + 136), (400, 80 + 136)], (120, 170, 255, 160), 1)
    label(dd, 40, 14, 'Blue: band end 112 and the line\'s end 136 (8 + 16 + 16 bottom = panel 152).')
    label(dd, 40, 28, 'Red: hit and hover capsule 100..text+22 x 116..140, r12. Text 10.5/400 at x 108, mid 128.')
    img.save(out / 'redline.png')


# ---------------------------------------------------------------- notch keys


def keys_sheets():
    out = HERE / 'notch-keys'
    out.mkdir(exist_ok=True)
    for t in THEMES:
        th = THEMES[t]
        cw, ch = 400, 270
        img, d = board(3, 2, cw, ch)
        frames = [
            ('1  Ctrl+Alt+N: open, focus on the page\'s rail cell', 'rail1'),
            ('2  Right arrow: next page, name shown', 'rail2'),
            ('3  Tab: into the page, first control', 'days'),
            ('4  Media page, Tab to play/pause', 'play'),
            ('5  Tab to the output line', 'output'),
            ('6  Pointer moves: the ring goes, focus stays', 'pointer'),
        ]
        for n, (cap, f) in enumerate(frames):
            cx, cy = (n % 3) * cw + 20, (n // 3) * ch + 64
            desk(d, cx, cy - 40, 360, 220)
            label(d, cx, cy - 50, cap)
            if f in ('rail1', 'rail2', 'days'):
                sel = 1 if f != 'rail1' else 0
                if f == 'rail1':
                    dd, h = media(img, t, cx, cy, output=None)
                    # redraw the rail with focus
                    rr(dd, (cx + 60, cy + h - 1, cx + 300, cy + h + 40), 0, fill=DESK)
                    rail(dd, th, cx, cy + h, 0, focus=0)
                else:
                    dd = weather(img, t, cx, cy)
                    rr(dd, (cx + 40, cy + 127, cx + 320, cy + 170), 0, fill=DESK)
                    if f == 'rail2':
                        rail(dd, th, cx, cy + 128, 1, focus=1)
                    else:
                        rail(dd, th, cx, cy + 128, 1)
                        rr(dd, (cx + 286, cy + 5, cx + 314, cy + 33), 14, outline=mix(th['accent'], 1), w=1.75)
                        rr(dd, (cx + 288, cy + 7, cx + 312, cy + 31), 12, fill=mix(th['ink'], 0.12))
            elif f == 'pointer':
                media(img, t, cx, cy, hover=True)
            else:
                media(img, t, cx, cy, focus=f)
        img.save(out / f'keys-{t.lower()}.png')


if __name__ == '__main__':
    rain_sheets()
    media_sheets()
    keys_sheets()

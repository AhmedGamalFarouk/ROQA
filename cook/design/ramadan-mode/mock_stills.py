"""Static design mocks for Ramadan mode. Never controls the desktop. Needs Pillow (mock only).
Rough stand-ins for the real D2D drawing; sizes and positions follow layout.rs (panel 360 x 128, chips at y 92)."""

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
CHIPS = [('Fajr', '05:10'), ('Dhuhr', '12:10'), ('Asr', '15:20'), ('Maghrib', '17:50'), ('Isha', '19:10')]

# name, left line, fill 0..1, tick (None hidden, False open, True done), caption, current chip, next chip
STATES = {
    'Before Imsak': ('Imsak', 'in 1 h 20 min', 0.0, None, 'Suhoor until 05:00', 4, 0),
    'Fasting': ('Iftar', 'in 4 h 40 min', 0.64, False, '', 1, 3),
    'Iftar now': ('Iftar', 'now', 1.0, False, '', 2, 3),
    'After Iftar, day ticked': ('Imsak', 'in 9 h 30 min', 0.0, True, '', 3, 0),
    'Fasting, day ticked': ('Iftar', 'in 4 h 40 min', 0.64, True, '', 1, 3),
}


def font(size, weight=400):
    f = ImageFont.truetype(FONT, int(size * S))
    try:
        f.set_variation_by_axes([weight])
    except OSError:
        pass
    return f


def mix(ink, a):
    return (*ink, int(255 * max(0.0, min(1.0, a))))


def text(d, x, y, s, size, fill, weight=400, anchor='lm'):
    d.text((x * S, y * S), s, font=font(size, weight), fill=fill, anchor=anchor)


def rr(d, box, r, fill):
    d.rounded_rectangle([v * S for v in box], radius=r * S, fill=fill)


def check(d, cx, cy, col, w=1.75):
    pts = [(cx - 4, cy), (cx - 1, cy + 3), (cx + 4.5, cy - 3.5)]
    d.line([(x * S, y * S) for x, y in pts], fill=col, width=int(w * S), joint='curve')


def ring(d, cx, cy, r, col, w=1.5):
    d.ellipse([(cx - r) * S, (cy - r) * S, (cx + r) * S, (cy + r) * S], outline=col, width=int(w * S))


def panel(theme, state, w=W, h=H):
    t = THEMES[theme]
    ink, acc = t['ink'], t['accent']
    name, left, fill, tick, caption, cur, nxt = STATES[state]
    im = Image.new('RGBA', (w * S, h * S), (0, 0, 0, 0))
    d = ImageDraw.Draw(im, 'RGBA')
    rr(d, (0, 0, w, h), 40, t['body'])
    # hero (existing positions)
    text(d, 26, 41, name, 22, mix(ink, 1), 700)
    text(d, 26, 63, left, 13, mix(ink, 0.85), 600)
    text(d, w - 26, 14, '9 Ramadan 1448 AH', 10.5, mix(ink, 0.62), 400, 'rm')
    # fasting strip replaces the sun arc: Imsak and Iftar times, the track, then the tick chip or a caption
    x0, x1 = 206, 336
    text(d, x0, 33, 'Imsak 05:00', 10.5, mix(ink, 0.62))
    text(d, x1, 33, 'Iftar 17:50', 10.5, mix(ink, 0.62), 400, 'rm')
    rr(d, (x0, 44, x1, 50), 3, mix(ink, 0.18))
    if fill > 0:
        rr(d, (x0, 44, x0 + (x1 - x0) * fill, 50), 3, acc + (255,))
    if tick is None:
        text(d, x0, 70, caption, 10.5, mix(ink, 0.62))
    else:
        rr(d, (x0, 58, x1, 80), 11, mix(ink, 0.18 if tick else 0.08))
        if tick:
            check(d, x0 + 14, 69, mix(ink, 1))
            text(d, x0 + 26, 69, 'Fasted today', 10.5, mix(ink, 1), 600)
        else:
            ring(d, x0 + 14, 69, 4.5, mix(ink, 0.62))
            text(d, x0 + 26, 69, 'Mark as fasted', 10.5, mix(ink, 0.85))
    # five chips (existing)
    cw = (W - 2 * 26 - 4 * 6) / 5
    for i, (n, tm) in enumerate(CHIPS):
        x = 26 + (cw + 6) * i
        f = 0.18 if i == nxt else 0.12 if i == cur else 0.08
        rr(d, (x, 92, x + cw, 120), 14, mix(ink, f))
        a = 1.0 if i in (cur, nxt) else 0.62
        text(d, x + cw / 2, 99, n, 10.5, mix(ink, a), 400, 'mm')
        text(d, x + cw / 2, 112, tm, 10.5, mix(ink, 1 if i == cur else 0.85), 600 if i == cur else 400, 'mm')
        if i == nxt:
            rr(d, (x + cw / 2 - 7, 121, x + cw / 2 + 7, 124), 1.5, acc + (255,))
    return im


def sheet(cells, cols, cw, ch, title):
    pad, lab = 24, 26
    rows = (len(cells) + cols - 1) // cols
    img = Image.new('RGB', ((cw + pad) * cols * S + pad * S, ((ch + lab + pad) * rows + 40) * S), BOARD)
    d = ImageDraw.Draw(img)
    text(d, pad, 20, title, 13, LABEL, 600)
    for i, (label, im) in enumerate(cells):
        x = pad + (i % cols) * (cw + pad)
        y = 40 + (i // cols) * (ch + lab + pad)
        text(d, x, y + 8, label, 11, LABEL)
        img.paste(im, (x * S, (y + lab) * S), im)
    return img


def eyes(d, cx, cy, acc):
    for dx in (-12.5, 12.5):
        rr(d, (cx + dx - 4.75, cy - 9, cx + dx + 4.75, cy + 9), 4.75, acc + (255,))


def notice(theme, line1):
    t = THEMES[theme]
    im = Image.new('RGBA', (360 * S, 46 * S), (0, 0, 0, 0))
    d = ImageDraw.Draw(im, 'RGBA')
    rr(d, (0, 0, 360, 46), 23, t['body'])
    eyes(d, 38, 23, t['accent'])
    text(d, 78, 23, line1, 13, mix(t['ink'], 1), 600)
    return im


def surfaces():
    """Dock tile, dock card, notices and the Settings card, Classic."""
    t = THEMES['Classic']
    ink, acc = t['ink'], t['accent']
    w, h = 760, 360
    im = Image.new('RGB', (w * S, h * S), BOARD)
    d = ImageDraw.Draw(im, 'RGBA')
    text(d, 24, 20, 'Dock tile text', 11, LABEL)
    for i, s in enumerate(['Iftar 17:50', 'Iftar 42m', 'Imsak 05:00']):
        x = 24 + i * 84
        rr(d, (x, 34, x + 78, 66), 16, (0, 0, 0))
        ring(d, x + 14, 50, 5, mix(ink, 0.85), 1.5)
        text(d, x + 26, 50, s.replace('Imsak 05:00','Imsak 5:00'), 10, mix(ink, 1), 600)
    # dock card
    cx, cy, cw = 24, 96, 220
    text(d, cx, cy - 12, 'Dock card, new rows', 11, LABEL)
    rr(d, (cx, cy, cx + cw, cy + 250), 22, (0, 0, 0))
    text(d, cx + 16, cy + 22, 'Iftar in 4 h 40 min', 13, mix(ink, 1), 700)
    text(d, cx + cw - 16, cy + 22, '9 Ramadan', 10.5, mix(ink, 0.62), 400, 'rm')
    d.line([(cx + 16) * S, (cy + 40) * S, (cx + cw - 16) * S, (cy + 40) * S], fill=mix(ink, 0.18), width=2 * S)
    rows = [('Imsak', '05:00', .85), ('Fajr', '05:10', .42), ('Dhuhr', '12:10', .42), ('Asr', '15:20', .85), ('Maghrib', '17:50', 1)]
    for i, (n, tm, a) in enumerate(rows):
        y = cy + 62 + i * 24
        if n == 'Maghrib':
            rr(d, (cx + 8, y - 11, cx + cw - 8, y + 11), 11, mix(ink, 0.18))
        text(d, cx + 18, y, n, 11, mix(ink, a), 600 if n == 'Maghrib' else 400)
        text(d, cx + cw - 18, y, tm, 11, mix(ink, a), 600 if n == 'Maghrib' else 400, 'rm')
    text(d, cx + 18, cy + 190, '8 of 30 days fasted', 10.5, mix(ink, 0.62))
    rr(d, (cx + 12, cy + 204, cx + cw - 12, cy + 234), 15, mix(ink, 0.08))
    ring(d, cx + 32, cy + 219, 5, mix(ink, 0.62), 1.5)
    text(d, cx + 46, cy + 219, 'Mark as fasted', 11, mix(ink, 0.85))
    # notices
    nx = 290
    text(d, nx, 20, 'Notices (the existing notch notice row)', 11, LABEL)
    for i, line in enumerate(['Suhoor in 30 min.', 'Imsak now. Fast begins.', 'Iftar in 10 min.', 'Iftar now. Enjoy your meal.']):
        n = notice('Classic', line)
        im.paste(n.convert('RGB'), (nx * S, (34 + i * 56) * S), n)
    # settings card
    sx, sy, sw = 290, 270, 450
    text(d, sx, sy - 12, 'Settings > Prayer > new card "Ramadan"', 11, LABEL)
    d.rectangle([sx * S, sy * S, (sx + sw) * S, (sy + 84) * S], fill=(0, 0, 0, 0))
    return im, d, (sx, sy, sw)


def settings_card(im, d, sx, sy, sw):
    ink = THEMES['Classic']['ink']
    # taller canvas is made by the caller; draw 4 rows
    rr(d, (sx, sy, sx + sw, sy + 4 * 44 + 12), 16, (255, 255, 255, 20))
    rows = [
        ('Ramadan mode', 'Imsak is 10 min before Fajr.', 'Only in Ramadan', 'combo'),
        ('Suhoor reminder', 'Before Imsak.', '30 min', 'combo'),
        ('Iftar sound', 'Plays at Iftar.', 'Prayer sound', 'combo'),
        ('Fasting tick', 'Mark each day on the Prayer tab.', '', 'on'),
    ]
    for i, (a, b, c, k) in enumerate(rows):
        y = sy + 6 + i * 44
        text(d, sx + 16, y + 14, a, 12, mix(ink, 1), 600)
        text(d, sx + 16, y + 31, b, 10.5, mix(ink, 0.62))
        if k == 'combo':
            rr(d, (sx + sw - 16 - 150, y + 8, sx + sw - 16, y + 36), 14, mix(ink, 0.12))
            text(d, sx + sw - 16 - 138, y + 22, c, 11, mix(ink, 1))
        else:
            rr(d, (sx + sw - 16 - 40, y + 10, sx + sw - 16, y + 34), 12, LAMP + (255,))
            d.ellipse([(sx + sw - 16 - 22) * S, (y + 13) * S, (sx + sw - 16 - 2) * S, (y + 31) * S], fill=(20, 22, 26))


def main():
    cells = [(n, panel('Classic', n)) for n in STATES]
    sheet(cells, 3, W, H, 'Ramadan mode: Prayer tab states (Classic, 360 x 128)').save(HERE / '01-notch-states.png')
    cells = [(n, panel(n, 'Fasting, day ticked')) for n in THEMES]
    sheet(cells, 2, W, H, 'Ramadan mode: fasting, day ticked, in all seven themes').save(HERE / '02-themes.png')
    im, d, (sx, sy, sw) = surfaces()
    big = Image.new('RGB', (im.width, (sy + 4 * 44 + 40) * S), BOARD)
    big.paste(im, (0, 0))
    d2 = ImageDraw.Draw(big, 'RGBA')
    text(d2, sx, sy - 12, 'Settings > Prayer > new card "Ramadan"', 11, LABEL)
    settings_card(big, d2, sx, sy, sw)
    big.save(HERE / '03-surfaces.png')


if __name__ == '__main__':
    main()

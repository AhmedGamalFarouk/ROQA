"""Static mocks for four Dec-05 specs (fullscreen-strip, themes, dock-magnify, hover-open-delay).
Never controls the desktop. Needs Pillow (mock only). Run: python cook/design/batch-dec05-stills.py"""

import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
S = 2  # 1 DIP = 2 px
FONT = 'C:/Windows/Fonts/SegUIVar.ttf'
LAMP, LAMP_LIGHT = (255, 180, 84), (154, 82, 0)
BOARD, LABEL = (32, 33, 38), (170, 172, 180)

THEMES = {  # body, dock_hover, ink, accent, on_ink, glyph, tile
    'Classic': ((0, 0, 0), (20, 20, 22), (255, 255, 255), LAMP, (0, 0, 0), (220, 225, 232), (58, 58, 64)),
    'Ember': ((23, 17, 13), (36, 26, 20), (246, 235, 221), LAMP, (23, 17, 13), (230, 214, 194), (59, 44, 34)),
    'Moss': ((14, 23, 18), (24, 38, 30), (228, 241, 232), LAMP, (14, 23, 18), (194, 220, 203), (42, 61, 50)),
    'Paper': ((244, 239, 230), (234, 227, 215), (30, 26, 20), LAMP_LIGHT, (255, 255, 255), (74, 66, 54),
              (216, 207, 191)),
}


def font(size, weight=400):
    f = ImageFont.truetype(FONT, int(size * S))
    try:
        f.set_variation_by_axes([weight])
    except OSError:
        pass
    return f


def mix(top, a, bottom):
    return tuple(round(top[i] * a + bottom[i] * (1 - a)) for i in range(3))


def cap(d, x, y, w, h, fill):
    d.rounded_rectangle([x * S, y * S, (x + w) * S, (y + h) * S], radius=min(w, h) * S / 2, fill=fill)


def rr(d, x, y, w, h, r, fill):
    d.rounded_rectangle([x * S, y * S, (x + w) * S, (y + h) * S], radius=r * S, fill=fill)


def text(d, x, y, s, size, fill, weight=400, anchor='la'):
    d.text((x * S, y * S), s, font=font(size, weight), fill=fill, anchor=anchor)


def pill(d, cx, top, body, ink, accent, w=150, h=30, clock=True):
    x = cx - w / 2
    d.rounded_rectangle([x * S, (top - h) * S, (x + w) * S, (top + h) * S], radius=h * S / 2, fill=body)
    if clock:
        text(d, x + 18, top + h / 2, '9:41', 13, ink, 600, 'lm')
        cap(d, x + w - 52, top + 6, 9.5, 18, accent)
        cap(d, x + w - 27, top + 6, 9.5, 18, accent)


def canvas(w, h, bg=BOARD):
    im = Image.new('RGB', (w * S, h * S), bg)
    return im, ImageDraw.Draw(im)


def fullscreen_strip():
    out = HERE / 'fullscreen-strip'
    out.mkdir(exist_ok=True)
    im, d = canvas(980, 330)
    states = [
        ('At rest', 'slim'), ('Timer running', 'timer'), ('Pointer at the top', 'pill'), ('Rests on it', 'open')]
    body, _, ink, accent, *_ = THEMES['Classic']
    for i, (label, kind) in enumerate(states):
        x0 = 20 + i * 240
        # a full-screen video frame
        for row in range(200):
            shade = 40 + row // 4
            d.line([(x0 * S, (20 + row) * S), ((x0 + 220) * S, (20 + row) * S)], fill=(shade, shade + 8, shade + 22),
                   width=S)
        cx = x0 + 110
        if kind == 'slim':
            cap(d, cx - 36, 20, 72, 6, body)
            cap(d, cx - 10, 22, 20, 2, mix(ink, 0.30, body))
        elif kind == 'timer':
            cap(d, cx - 36, 20, 72, 6, body)
            cap(d, cx - 34, 22, 68 * 0.6, 2, accent)
        elif kind == 'pill':
            pill(d, cx, 20, body, ink, accent)
        else:
            rr(d, cx - 100, 20, 200, 86, 22, body)
            text(d, cx - 84, 40, '9:41', 22, ink, 600)
            text(d, cx - 84, 72, 'Focus  18:20 left', 12, mix(ink, 0.62, body))
            cap(d, cx - 84, 92, 168, 4, mix(ink, 0.12, body))
            cap(d, cx - 84, 92, 100, 4, accent)
        text(d, x0, 236, label, 12, (230, 232, 238), 600)
    text(d, 20, 262, '72 x 6 DIP capsule at top centre. Rest on it to grow; rest again to open.', 11, LABEL)
    # the settings combo
    rr(d, 20, 282, 460, 40, 14, (44, 45, 50))
    text(d, 36, 302, 'In full screen', 12, (240, 240, 244), 400, 'lm')
    rr(d, 330, 290, 140, 24, 12, (62, 63, 70))
    text(d, 344, 302, 'Slim strip', 12, (240, 240, 244), 400, 'lm')
    text(d, 500, 296, 'Rows: Show  /  Slim strip  /  Hide (default)', 11, LABEL)
    im.save(out / 'states.png')


def themes():
    out = HERE / 'themes'
    out.mkdir(exist_ok=True)
    im, d = canvas(1000, 360, (128, 132, 140))
    for i, (name, (body, hover, ink, accent, on_ink, glyph, tile)) in enumerate(THEMES.items()):
        x0 = 20 + i * 245
        light = name == 'Paper'
        alpha = (lambda a: a ** 0.6) if light else (lambda a: a)
        text(d, x0, 14, name, 13, (20, 22, 26), 600)
        pill(d, x0 + 150, 40, body, ink, accent)
        # open panel
        rr(d, x0, 90, 225, 128, 28, body)
        text(d, x0 + 18, 104, 'Focus', 15, ink, 600)
        text(d, x0 + 18, 124, '18:20 left', 12, mix(ink, alpha(0.62), body))
        text(d, x0 + 18, 142, 'Round 2 of 4', 10.5, mix(ink, alpha(0.42), body), 500)
        cap(d, x0 + 18, 166, 189, 6, mix(ink, alpha(0.12), body))
        cap(d, x0 + 18, 166, 120, 6, accent)
        cap(d, x0 + 18, 184, 64, 24, accent)
        text(d, x0 + 50, 196, 'Start', 12, on_ink if light else (20, 22, 26), 600, 'mm')
        cap(d, x0 + 90, 184, 64, 24, mix(ink, alpha(0.18), body))
        text(d, x0 + 122, 196, 'Reset', 12, ink, 400, 'mm')
        # dock slice
        rr(d, x0, 236, 225, 64, 32, hover)
        for k in range(4):
            rr(d, x0 + 22 + k * 48, 248, 36, 36, 10, tile)
            d.ellipse([(x0 + 36 + k * 48) * S, 266 * S, (x0 + 44 + k * 48) * S, 274 * S], outline=glyph, width=3)
        cap(d, x0 + 36, 292, 8, 3, mix(ink, alpha(0.62), hover))
        text(d, x0, 312, 'body #%02X%02X%02X  ink #%02X%02X%02X' % (*body, *ink), 10.5, (20, 22, 26), 500)
        text(d, x0, 328, 'tile #%02X%02X%02X  accent #%02X%02X%02X' % (*tile, *accent), 10.5, (20, 22, 26), 500)
    im.save(out / 'themes.png')


def scale(dist):
    t = min(abs(dist) / 2.5, 1.0)
    return 1 + 0.25 * (math.cos(math.pi * t) + 1) / 2


def dock_magnify():
    out = HERE / 'dock-magnify'
    out.mkdir(exist_ok=True)
    im, d = canvas(760, 330)
    body, hover, ink, accent, _, glyph, tile = THEMES['Classic']
    n, pitch, x0, top = 9, 56, 128, 40
    rr(d, x0 - 8, top, n * pitch + 16, 64, 32, hover)
    pointer = 3.4  # in slots, from the first slot's left edge
    for k in range(n):
        s = scale(k + 0.5 - pointer)
        size = 40 * s
        lift = 5 * (s - 1) / 0.25
        cx = x0 + k * pitch + pitch / 2
        cy = top + 32 - lift
        rr(d, cx - size / 2, cy - size / 2, size, size, 10 * s, tile)
        d.ellipse([(cx - 6 * s) * S, (cy - 6 * s) * S, (cx + 6 * s) * S, (cy + 6 * s) * S], outline=glyph, width=3)
        # the hit cell (unchanged)
        d.line([((x0 + k * pitch) * S, (top + 70) * S), ((x0 + (k + 1) * pitch - 2) * S, (top + 70) * S)],
               fill=(90, 92, 100), width=2)
    px = x0 + pointer * pitch
    d.polygon([(px * S, (top + 44) * S), ((px + 8) * S, (top + 56) * S), ((px + 2) * S, (top + 55) * S)],
              fill=(255, 255, 255))
    text(d, x0 - 8, top + 76, 'Hit cells stay 56 DIP (grey lines). Icons grow inside their own cell.', 11, LABEL)
    # the curve
    gx, gy, gw, gh = 128, 160, 500, 130
    rr(d, gx - 16, gy - 12, gw + 32, gh + 40, 14, (40, 41, 46))
    pts = []
    for i in range(201):
        dist = -3 + 6 * i / 200
        pts.append(((gx + gw * i / 200) * S, (gy + gh - (scale(dist) - 1) / 0.25 * gh) * S))
    d.line(pts, fill=accent, width=4)
    for k in (-2, -1, 0, 1, 2):
        x = gx + gw * (k + 3) / 6
        d.line([(x * S, (gy + gh) * S), (x * S, (gy + gh + 4) * S)], fill=LABEL, width=2)
        text(d, x, gy + gh + 14, '%+d' % k if k else '0', 10.5, LABEL, 500, 'mm')
        text(d, x, gy + gh - (scale(k) - 1) / 0.25 * gh - 10, '%.2f' % scale(k), 10.5, (240, 240, 244), 500, 'mm')
    text(d, gx, gy - 4, 'scale = 1 + 0.25 x (1 + cos(pi x min(|d| / 2.5, 1))) / 2', 11, LABEL)
    im.save(out / 'magnify.png')


def hover_open_delay():
    out = HERE / 'hover-open-delay'
    out.mkdir(exist_ok=True)
    im, d = canvas(560, 300)
    card, ink, sec = (44, 45, 50), (240, 240, 244), (160, 162, 170)
    text(d, 20, 16, 'Opening', 12, sec, 600)
    rr(d, 20, 36, 520, 156, 14, card)
    rows = [('Notch size', 'Auto is the designed size', 'Auto'),
            ('Open the notch', 'By hovering or by a click', 'Hover'),
            ('Hover wait', 'How long before it opens', 'Short')]
    for i, (a, b, v) in enumerate(rows):
        y = 44 + i * 48
        text(d, 36, y + 10, a, 12, ink)
        text(d, 36, y + 28, b, 10.5, sec, 500)
        rr(d, 400, y + 8, 120, 24, 12, (62, 63, 70))
        text(d, 414, y + 20, v, 12, ink, 400, 'lm')
    # open dropdown for Hover wait
    rr(d, 400, 166, 120, 112, 14, (58, 59, 66))
    for i, v in enumerate(['None', 'Short', 'Medium', 'Long']):
        y = 172 + i * 26
        if v == 'Short':
            cap(d, 404, y, 112, 24, mix((255, 255, 255), 0.18, (58, 59, 66)))
            cap(d, 410, y + 9, 4, 6, LAMP)
        text(d, 422, y + 12, v, 12, ink, 400, 'lm')
    text(d, 20, 214, 'None: opens at once.  Short: today (320 ms).', 11, LABEL)
    text(d, 20, 232, 'Medium: 600 ms.  Long: 1 s.', 11, LABEL)
    text(d, 20, 250, 'With Open the notch on Click,', 11, LABEL)
    text(d, 20, 268, 'Hover wait shows dimmed (0.30).', 11, LABEL)
    im.save(out / 'control.png')


if __name__ == '__main__':
    fullscreen_strip()
    themes()
    dock_magnify()
    hover_open_delay()

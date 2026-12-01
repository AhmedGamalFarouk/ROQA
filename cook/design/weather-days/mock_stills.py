"""Static design mocks for Weather days. Never controls the desktop. Needs Pillow (mock only)."""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
S = 2  # render scale: 1 DIP = 2 px
FONT = 'C:/Windows/Fonts/SegUIVar.ttf'
W, H = 360, 128  # the plain expanded panel (layout::NOTCH_EXPANDED)

THEMES = {
    'Classic': dict(body=(0, 0, 0, 255), ink=(255, 255, 255), accent=(255, 180, 84)),
    'Light': dict(body=(236, 238, 242, 255), ink=(20, 22, 26), accent=(154, 82, 0)),
    'Midnight': dict(body=(11, 16, 32, 255), ink=(232, 238, 255), accent=(255, 180, 84)),
    'Frosted tint': dict(body=(16, 20, 32, 189), ink=(255, 255, 255), accent=(255, 180, 84)),
    'Liquid glass': dict(body=(16, 24, 42, 194), ink=(255, 255, 255), accent=(255, 180, 84)),
}
BOARD, LABEL = (32, 33, 38), (170, 172, 180)

HOURS = [('3 PM', 'part', '25°'), ('4 PM', 'cloud', '26°'), ('5 PM', 'rain', '23°'), ('6 PM', 'rain', '21°')]
DAYS = [('Wed', 'clear', '30°', '19°'), ('Thu', 'part', '28°', '18°'),
        ('Fri', 'rain', '22°', '16°'), ('Sat', 'storm', '-12°', '-20°')]


def font(size, weight=400):
    f = ImageFont.truetype(FONT, int(size * S))
    try:
        f.set_variation_by_axes([weight])
    except OSError:
        pass
    return f


def mix(ink, a):
    return (*ink, int(255 * max(0.0, min(1.0, a))))


def lerp(a, b, t):
    return tuple(int(x + (y - x) * t) for x, y in zip(a, b))


def text(d, x, y, s, size, fill, weight=400, anchor='lm'):
    d.text((x * S, y * S), s, font=font(size, weight), fill=fill, anchor=anchor)


def rr(d, box, r, fill):
    d.rounded_rectangle([v * S for v in box], radius=r * S, fill=fill)


def stroke(d, pts, col, w=1.75):
    d.line([(x * S, y * S) for x, y in pts], fill=col, width=max(1, int(w * S)), joint='curve')


def arc(d, cx, cy, r, a0, a1, col, w=1.75):
    d.arc([(cx - r) * S, (cy - r) * S, (cx + r) * S, (cy + r) * S], a0, a1, fill=col, width=int(w * S))


def glyph(d, kind, x, y, size, col):
    """Rough stand-ins for the existing weather glyphs and the new Calendar glyph (20 grid)."""
    k = size / 20.0
    w = 1.75 * max(0.7, k)
    P = lambda px, py: (x + px * k, y + py * k)
    if kind == 'calendar':
        d.rounded_rectangle([P(2.5, 4)[0] * S, P(2.5, 4)[1] * S, P(17.5, 17.5)[0] * S, P(17.5, 17.5)[1] * S],
                            radius=3 * k * S, outline=col, width=int(w * S))
        stroke(d, [P(2.5, 8.5), P(17.5, 8.5)], col, w)
        stroke(d, [P(6.5, 2), P(6.5, 5.5)], col, w)
        stroke(d, [P(13.5, 2), P(13.5, 5.5)], col, w)
        return
    if kind in ('clear', 'part'):
        cx, cy = P(10, 10) if kind == 'clear' else P(7.5, 7.5)
        arc(d, cx, cy, 4 * k, 0, 360, col, w)
    if kind in ('part', 'cloud', 'rain', 'storm'):
        arc(d, *P(8, 11), 3.5 * k, 150, 300, col, w)
        arc(d, *P(12.5, 10), 4 * k, 200, 30, col, w)
        stroke(d, [P(5, 14.5), P(16, 14.5)], col, w)
    if kind == 'rain':
        for px in (7, 10, 13):
            stroke(d, [P(px, 16.5), P(px - 1, 18.5)], col, w)
    if kind == 'storm':
        stroke(d, [P(10.5, 15.5), P(9, 18), P(11, 18), P(9.5, 20)], col, w)


def panel(t, img, ox, oy, mode=0.0, hover=False, empty=False):
    """The Weather page at `mode` 0 (hours) .. 1 (days); a mid value shows the crossfade frame."""
    th = THEMES[t]
    ink, acc = th['ink'], th['accent']
    d = ImageDraw.Draw(img, 'RGBA')
    d.rounded_rectangle([ox * S, oy * S, (ox + W) * S, (oy + H) * S], radius=40 * S, fill=th['body'])
    if t == 'Liquid glass':
        d.rounded_rectangle([ox * S, oy * S, (ox + W) * S, (oy + 30) * S], radius=40 * S, fill=(255, 255, 255, 14))
    X = lambda v: ox + v
    Y = lambda v: oy + v
    # header: title, eyes, days button, tune disc
    text(d, X(16), Y(19), 'Cairo', 13, mix(ink, 1), 600)
    for ex in (174, 183):
        rr(d, (X(ex), Y(14), X(ex + 4), Y(24)), 2, mix(acc, 1))
    btn = (X(288), Y(7), X(312), Y(31))
    disc = 0.10 * mode + (0.08 if hover and mode < 0.5 else 0.0)
    if disc:
        rr(d, btn, 12, mix(ink, disc))
    gcol = mix(lerp(ink, acc, mode), 0.8 + 0.2 * mode)
    glyph(d, 'calendar', X(292), Y(11), 16, gcol)
    arc(d, X(332), Y(19), 6, 0, 360, mix(ink, 0.8), 1.5)  # the tune disc stand-in
    # hero
    glyph(d, 'part', X(16), Y(40), 36, mix(ink, 1))
    text(d, X(60), Y(57), '24°', 34, mix(ink, 1), 700)
    text(d, X(16), Y(88), 'Partly cloudy', 12, mix(ink, 0.8))
    text(d, X(110), Y(88), 'H 29°  L 18°', 11, mix(ink, 0.6))
    # the strip tile, constant
    tx, pitch = 16 + 328 - 4 * 42, 42
    rr(d, (X(tx), Y(36), X(tx + 168), Y(96)), 14, mix(ink, 0.06))
    hours_a, days_a = max(0.0, 1 - 2 * mode), max(0.0, 2 * mode - 1)  # out, then in
    off_h, off_d = -8 * mode, 8 * (1 - mode)
    if hours_a > 0.01:
        for i, (lab, ic, tmp) in enumerate(HOURS):
            cx = tx + pitch * i + pitch / 2 + off_h
            text(d, X(cx), Y(48), lab, 10, mix(ink, 0.6 * hours_a), anchor='mm')
            glyph(d, ic, X(cx - 7), Y(56), 14, mix(ink, 0.85 * hours_a))
            text(d, X(cx), Y(80), tmp, 12, mix(ink, hours_a), 600, anchor='mm')
    if days_a > 0.01:
        if empty:
            text(d, X(tx + 84 + off_d), Y(66), 'Days arrive on next update', 11, mix(ink, 0.6 * days_a), anchor='mm')
        else:
            for i, (lab, ic, hi, lo) in enumerate(DAYS):
                cx = tx + pitch * i + pitch / 2 + off_d
                text(d, X(cx), Y(46.5), lab, 10, mix(ink, 0.6 * days_a), anchor='mm')
                glyph(d, ic, X(cx - 7), Y(53), 14, mix(ink, 0.85 * days_a))
                text(d, X(cx), Y(74), hi, 12, mix(ink, days_a), 600, anchor='mm')
                text(d, X(cx), Y(86.5), lo, 10.5, mix(ink, 0.6 * days_a), anchor='mm')
    text(d, X(30), Y(109.5), 'Weather by Open-Meteo.com', 11, mix(ink, 0.45))


def board(cols, rows, cw=W + 40, ch=H + 60):
    img = Image.new('RGB', (cols * cw * S, rows * ch * S), BOARD)
    return img, ImageDraw.Draw(img, 'RGBA'), cw, ch


def label(d, x, y, s):
    text(d, x, y, s, 12, LABEL, 500)


def flow():
    img, d, cw, ch = board(3, 2)
    frames = [('Hours (rest)', 0.0, False), ('Hover the days button', 0.0, True), ('Switching, 170 ms in (slide)', 0.75, False),
              ('Days (button active)', 1.0, False), ('Days, cached report has none', 1.0, False), ('Back to hours', 0.0, False)]
    for n, (cap, m, hv) in enumerate(frames):
        cx, cy = (n % 3) * cw + 20, (n // 3) * ch + 30
        label(d, cx, cy - 14, cap)
        panel('Classic', img, cx, cy, m, hv, empty=(n == 4))
    img.save(HERE / 'flow.png')


def themes():
    img, d, cw, ch = board(5, 2)
    for n, t in enumerate(THEMES):
        for r, m in enumerate((0.0, 1.0)):
            cx, cy = n * cw + 20, r * ch + 30
            # a mid-grey desktop under the glass themes
            d.rectangle([cx * S, cy * S, (cx + W) * S, (cy + H) * S], fill=(128, 136, 152))
            label(d, cx, cy - 14, f'{t}: {"hours" if m == 0 else "days"}')
            panel(t, img, cx, cy, m)
    img.save(HERE / 'themes.png')


def sizes():
    """Redlines: the header button and one day cell, at 4x."""
    img, d, cw, ch = board(1, 1, cw=W + 40, ch=H + 120)
    panel('Classic', img, 20, 40, 1.0)
    red = (255, 90, 90, 255)
    o = lambda v: v * S
    d.rectangle([o(20 + 288), o(40 + 7), o(20 + 312), o(40 + 31)], outline=red, width=2)
    d.rectangle([o(20 + 176), o(40 + 36), o(20 + 218), o(40 + 96)], outline=red, width=2)
    d.rectangle([o(20 + 320), o(40 + 7), o(20 + 344), o(40 + 31)], outline=(120, 170, 255, 255), width=2)
    label(d, 20, 16, 'Red: days button 288,7 24x24 (glyph 16 at 292,11). Blue: tune disc. Cell: 42 x 60.')
    label(d, 20, 40 + H + 18, 'Cell rows: weekday y41 h11 (10/400 .6), icon y53 14, high y68 h12 (12/600 1.0), low y81 h11 (10.5/400 .6)')
    img.save(HERE / 'sizes.png')


if __name__ == '__main__':
    flow()
    themes()
    sizes()

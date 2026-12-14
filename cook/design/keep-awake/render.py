"""Static mocks for Keep awake (cook/design/keep-awake.md). Never controls the desktop. Needs Pillow (mock only).
Stand-ins for the D2D drawing; sizes follow command-center.md with spacing-system.md (panel 304, pad 8, gutter 8),
layout.rs NOTCH (150 x 30) and tab_art.rs today_page meters."""
import math
import sys
from pathlib import Path
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'muslim-features'))
from mock_stills import S, LAMP, Pen, text, rr, mix, line  # noqa: E402

THEMES = {
    'classic': dict(body=(18, 18, 20), pill=(0, 0, 0), ink=(255, 255, 255), accent=LAMP, back=(92, 94, 100)),
    'light': dict(body=(236, 238, 242), pill=(236, 238, 242), ink=(20, 22, 26), accent=(154, 82, 0), back=(150, 152, 158)),
}


def sun(d, cx, cy, size, col, w=1.75):
    """Glyph::Sun (20 grid path in glyphs.rs) at `size` DIP."""
    k = size / 24
    r = 4 * k
    d.ellipse([(cx - r) * S, (cy - r) * S, (cx + r) * S, (cy + r) * S], outline=col, width=max(1, round(w * S)))
    for i in range(8):
        a = i * math.pi / 4
        line(d, [(cx + 8 * k * math.cos(a), cy + 8 * k * math.sin(a)),
                 (cx + 10 * k * math.cos(a), cy + 10 * k * math.sin(a))], col, w)


def moon(d, cx, cy, size, col):
    k = size / 24
    box = [(cx - 8 * k) * S, (cy - 8 * k) * S, (cx + 8 * k) * S, (cy + 8 * k) * S]
    d.draw(lambda g: g.arc(box, 60, 330, fill=col, width=int(1.75 * S)))


def plane(d, cx, cy, size, col):
    k = size / 24
    line(d, [(cx - 8 * k, cy + 8 * k), (cx + 8 * k, cy - 8 * k)], col)
    line(d, [(cx - 7 * k, cy - 3 * k), (cx + 3 * k, cy + 7 * k)], col)


def tile(d, t, x, y, name, state, on, glyph, hover=False):
    ink = t['ink']
    rr(d, (x, y, x + 140, y + 48), 24, mix(ink, 0.18 if on else 0.08))
    if hover:
        rr(d, (x, y, x + 140, y + 48), 24, mix(t['accent'], 0.22))
    d.ellipse([(x + 8) * S, (y + 8) * S, (x + 40) * S, (y + 40) * S], fill=mix(ink, 0.20 if on else 0.10))
    glyph(d, x + 24, y + 24, 18, mix(ink, 1.0 if on else 0.72))
    text(d, x + 48, y + 17, name, 13, mix(ink, 1), 500)
    sx = x + 48
    if on:
        d.ellipse([(sx) * S, (y + 30) * S, (sx + 6) * S, (y + 36) * S], fill=t['accent'] + (255,))
        sx += 10
    text(d, sx, y + 33, state, 10.5, mix(ink, 0.62))


def center(t, state, on, hover=False, label=''):
    im = Image.new('RGBA', (344 * S, 176 * S), t['back'] + (255,))
    d = Pen(im)
    x0, y0 = 20, 28
    rr(d, (x0, y0, x0 + 304, y0 + 128), 32, t['body'] + (255,))
    tile(d, t, x0 + 8, y0 + 8, 'Airplane', 'Off', False, plane)
    tile(d, t, x0 + 156, y0 + 8, 'Hotspot', 'Open settings', False, lambda *a: None)
    tile(d, t, x0 + 8, y0 + 64, 'Keep awake', state, on, sun, hover)
    tile(d, t, x0 + 156, y0 + 64, 'Theme', 'Classic' if t['pill'] == (0, 0, 0) else 'Light', False, moon)
    text(d, 20, 14, label, 10.5, (235, 235, 240, 255))
    return im


def eyes(d, t, cx, cy):
    for s in (-1, 1):
        ex = cx + s * 9
        rr(d, (ex - 3.5, cy - 6, ex + 3.5, cy + 6), 3.5, t['accent'] + (255,))


def pill(t, mark, mic=False, readings=False, label=''):
    im = Image.new('RGBA', (440 * S, 90 * S), t['back'] + (255,))
    d = Pen(im)
    w = 150 + (20 if readings else 0) + (150 if readings else 0)
    x0 = (440 - w) / 2
    y0 = 0
    rr(d, (x0, -20, x0 + w, y0 + 30), 15, t['pill'] + (255,))  # top flush with the screen edge
    if readings:
        lx = x0 + (34 if mark else 16)
        for i, s in enumerate(['CPU 12%', 'RAM 41%', '1.2 MB/s']):
            text(d, lx + i * 88, y0 + 15, s, 10.5, mix(t['ink'], 0.85))
    else:
        eyes(d, t, x0 + w / 2, y0 + 15)
    if mark:
        sun(d, x0 + 18, y0 + 15, 16, mix(t['ink'], 0.62))
    if mic:
        d.ellipse([(x0 + w - 26) * S, (y0 + 12) * S, (x0 + w - 20) * S, (y0 + 18) * S], fill=(245, 158, 11, 255))
    text(d, 12, 70, label, 10.5, (235, 235, 240, 255))
    return im


def today(t, unknown):
    im = Image.new('RGBA', (232 * S, 120 * S), t['back'] + (255,))
    d = Pen(im)
    sx, sy, sw = 16, 24, 200
    rr(d, (sx, sy, sx + sw, sy + 72), 24, t['body'] + (255,))
    rr(d, (sx, sy, sx + sw, sy + 72), 24, mix(t['ink'], 0.06))
    for row, (label, pct) in enumerate([('CPU', None if unknown else 23), ('Memory', 41), ('Disk', 67)]):
        top = sy + 8 + 21 * row
        text(d, sx + 12, top + 7, label, 10, mix(t['ink'], 0.62))
        if pct is None:
            text(d, sx + 54, top + 7, 'Measuring', 10.5, mix(t['ink'], 0.42))
            continue
        bl, br = sx + 54, sx + sw - 12
        rr(d, (bl, top + 5, br, top + 9), 2, mix(t['ink'], 0.18))
        rr(d, (bl, top + 5, bl + (br - bl) * pct / 100, top + 9), 2, t['accent'] + (255,))
    text(d, 16, 10, 'First second after open' if unknown else 'After the first sample', 10.5, (235, 235, 240, 255))
    return im


def save(im, name):
    im.convert('RGB').save(HERE / name)


for key, t in THEMES.items():
    save(center(t, 'Off', False, label='Off'), f'01-tile-off-{key}.png')
    save(center(t, 'Until 3:40 pm', True, label='Tap once: 1 hour'), f'02-tile-hour-{key}.png')
    save(center(t, 'Until I stop', True, label='Tap again: until I stop'), f'03-tile-until-stop-{key}.png')
    save(pill(t, True, label='Closed pill, Keep awake on'), f'04-pill-mark-{key}.png')
    save(pill(t, True, mic=True, label='With the mic dot'), f'05-pill-mark-mic-{key}.png')
    save(pill(t, True, readings=True, label='With System readings'), f'06-pill-mark-readings-{key}.png')
    save(today(t, True), f'07-meter-measuring-{key}.png')

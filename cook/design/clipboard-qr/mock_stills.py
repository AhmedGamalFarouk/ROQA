"""Static design mocks for Clipboard QR. Never controls the desktop. Needs Pillow and qrcode (mock only)."""

from pathlib import Path

import qrcode
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
S = 2  # render scale: 1 DIP = 2 px
FONT = 'C:/Windows/Fonts/SegUIVar.ttf'

THEMES = {
    'Classic': dict(body=(0, 0, 0, 255), ink=(255, 255, 255), tile=(58, 58, 64, 255), accent=(255, 180, 84)),
    'Light': dict(body=(236, 238, 242, 255), ink=(20, 22, 26), tile=(198, 202, 209, 255), accent=(154, 82, 0)),
    'Midnight': dict(body=(11, 16, 32, 255), ink=(232, 238, 255), tile=(40, 50, 84, 255), accent=(255, 180, 84)),
    'Frosted tint': dict(body=(16, 20, 32, 189), ink=(255, 255, 255), tile=(255, 255, 255, 41),
                         accent=(255, 180, 84)),
    'Liquid glass': dict(body=(16, 24, 42, 194), ink=(255, 255, 255), tile=(255, 255, 255, 41),
                         accent=(255, 180, 84)),
}
BOARD, SECTION, LABEL = (32, 33, 38), (40, 41, 47), (170, 172, 180)
PAPER, MODULE = (255, 255, 255), (20, 22, 26)
SAMPLE = 'https://example.com/meet/7f3k-quiet-river'


def font(size, weight=400):
    f = ImageFont.truetype(FONT, int(size * S))
    try:
        f.set_variation_by_axes([weight])
    except OSError:
        pass
    return f


def mix(ink, alpha):
    return (*ink, int(255 * alpha))


def backdrop(w, h):
    img = Image.new('RGB', (w, h))
    d = ImageDraw.Draw(img)
    for y in range(h):
        t = y / max(h - 1, 1)
        d.line([(0, y), (w, y)], fill=(int(132 + 50 * t), int(140 + 34 * t), int(156 + 0 * t), 255))
    return img


def rr(d, box, r, fill):
    d.rounded_rectangle([v * S for v in box], radius=r * S, fill=fill)


def text(d, x, y, s, size, fill, weight=400, anchor='lm'):
    d.text((x * S, y * S), s, font=font(size, weight), fill=fill, anchor=anchor)


def layer(base, draw_fn):
    draw_fn(ImageDraw.Draw(base, 'RGBA'))  # 'RGBA' mode blends each fill over what is below


def qr_matrix(data):
    q = qrcode.QRCode(error_correction=qrcode.constants.ERROR_CORRECT_M, border=0, box_size=1)
    q.add_data(data.encode('utf-8'))
    q.make(fit=True)
    return q.get_matrix()


def ellipsize(s, size, width):
    f = font(size)
    if f.getlength(s) <= width * S:
        return s
    while s and f.getlength(s + '\u2026') > width * S:
        s = s[:-1]
    return s + '\u2026'


def pill(img, cx, top=0):
    """The collapsed notch pill, 150 x 30."""
    layer(img, lambda d: rr(d, (cx - 75, top - 15, cx + 75, top + 30), 15, (0, 0, 0, 255)))


def qr_card(img, x, y, theme, data=SAMPLE):
    """Card: panel 250 x 290, radius 23. Paper tile 238 x 238 r17 at inset 6, caption row 34."""
    t = THEMES[theme]
    w, h = 250, 290

    def draw(d):
        rr(d, (x, y, x + w, y + h), 23, t['body'])
        rr(d, (x + 6, y + 6, x + 244, y + 244), 17, (*PAPER, 255))
        m = qr_matrix(data)
        n = len(m)
        tile_px = 238 * S
        mod = max(1, tile_px // (n + 8))  # whole device pixels, at least a 4-module quiet zone
        side = mod * n
        ox, oy = (x + 6) * S + (tile_px - side) // 2, (y + 6) * S + (tile_px - side) // 2
        for r, row in enumerate(m):
            for c, on in enumerate(row):
                if on:
                    d.rectangle([ox + c * mod, oy + r * mod, ox + (c + 1) * mod - 1, oy + (r + 1) * mod - 1],
                                fill=(*MODULE, 255))
        preview = ' '.join(data.split())
        text(d, x + 18, y + 244 + 4 + 13, ellipsize(preview, 12, 214), 12, mix(t['ink'], 0.6))

    layer(img, draw)
    return w, h


def shelf_panel(img, cx, theme, clips, hover=None, notice=None):
    """Open notch on Shelf > Copied, 420 x 140 (approximate current drawing)."""
    t = THEMES[theme]
    x0, x1 = cx - 210, cx + 210

    def draw(d):
        rr(d, (x0, -40, x1, 140), 40, t['body'])
        text(d, x0 + 24, 22, 'Shelf', 15, mix(t['ink'], 1), 600)
        rr(d, (x0 + 210 - 56, 12, x0 + 210 + 56, 32), 10, mix(t['ink'], 0.08))
        rr(d, (x0 + 210, 12, x0 + 210 + 56, 32), 10, mix(t['ink'], 0.10))
        text(d, x0 + 210 - 28, 22, 'Files', 10.5, mix(t['ink'], 0.8), anchor='mm')
        text(d, x0 + 210 + 28, 22, 'Copied', 10.5, mix(t['ink'], 0.95), anchor='mm')
        if notice:
            rr(d, (x0 + 24, 46, x1 - 24, 82), 18, t['tile'])
            text(d, x0 + 42, 64, notice, 12, mix(t['ink'], 0.95))
            top = 90
        else:
            top = 52
        for i, clip in enumerate(clips):
            bx = x0 + 24 + i * 190
            fill = mix(t['ink'], 0.16) if hover == i else mix(t['ink'], 0.10)
            rr(d, (bx, top, bx + 182, top + 36), 18, fill)
            text(d, bx + 16, top + 18, ellipsize(clip, 12, 150), 12, mix(t['ink'], 0.9))

    layer(img, draw)


def menu(img, x, y, theme, rows, hover=0):
    t = THEMES[theme]
    w, h = 250, 12 + 34 * len(rows)

    def draw(d):
        rr(d, (x, y, x + w, y + h), min(h / 2, 23), t['body'])
        for i, label in enumerate(rows):
            ry = y + 6 + 34 * i
            if i == hover:
                rr(d, (x + 6, ry, x + w - 6, ry + 34), 17, mix(t['ink'], 0.10))
            text(d, x + 22, ry + 17, label, 13, mix(t['ink'], 0.95))

    layer(img, draw)


def frame(w, h, caption):
    img = backdrop(w * S, h * S)
    layer(img, lambda d: text(d, 10, h - 14, caption, 11, (255, 255, 255, 235), 600))
    return img


def board(title, sections, out):
    pad, gap = 24, 20
    width = max(sum(f.width for f in row) // S + gap * (len(row) - 1) for _, row in sections) + 2 * pad + 32
    height = 60 + sum(max(f.height for f in row) // S + 60 for _, row in sections) + pad
    img = Image.new('RGB', (width * S, height * S), BOARD)
    d = ImageDraw.Draw(img)
    text(d, pad, 30, title, 15, (255, 255, 255), 600)
    y = 60
    for name, row in sections:
        rh = max(f.height for f in row) // S
        rr(d, (pad - 8, y, width - pad + 8, y + rh + 48), 24, (*SECTION, 255))
        text(d, pad + 8, y + 18, name, 12, LABEL)
        x = pad + 8
        for f in row:
            img.paste(f, (x * S, (y + 36) * S))
            x += f.width // S + gap
        y += rh + 60
    img.save(out)


def flow(theme):
    clips = [SAMPLE, 'Gate code 4471, second door on the left']
    a = frame(470, 230, 'Rest: Copied list, two clips')
    shelf_panel(a, 235, theme, clips)
    b = frame(470, 230, 'Right-click a clip: one row menu')
    shelf_panel(b, 235, theme, clips, hover=0)
    menu(b, 40, 140, theme, ['Show QR code'])
    c = frame(470, 380, 'Shown: card under the pill, centred')
    pill(c, 235)
    qr_card(c, 110, 38, theme)
    d = frame(470, 230, 'Too long: notice, no card')
    shelf_panel(d, 235, theme, clips, notice='Too long for a QR code.')
    return [a, b], [c, d]


def main():
    for theme in ('Classic', 'Light'):
        top, bottom = flow(theme)
        board(f'Clipboard QR \u00b7 {theme}', [('Open', top), ('Shown and too long', bottom)],
              HERE / f'{theme.lower()}.png')
    cards = []
    for theme in THEMES:
        f = frame(290, 350, theme)
        qr_card(f, 20, 20, theme)
        cards.append(f)
    board('Clipboard QR \u00b7 five themes (paper tile is constant)', [('Card', cards)], HERE / 'themes.png')
    sizes = []
    for label, data in (('Short: version 2', 'Gate code 4471'), ('Link: version 4', SAMPLE),
                        ('Near max: version 15', 'x' * 399)):
        f = frame(290, 350, label)
        qr_card(f, 20, 20, 'Classic', data)
        sizes.append(f)
    board('Clipboard QR \u00b7 module size scales to fit 238', [('Sizes', sizes)], HERE / 'sizes.png')


if __name__ == '__main__':
    main()

"""Static mocks for cook/design/shelf-batch-drag.md. Never touches the desktop. Needs Pillow.
Run: python cook/design/shelf-batch-drag/render.py
Geometry is the approved spacing (notch-spacing.md): panel 360 x 128, side inset 16, band 40 to 112,
action row 88 to 112, capsules 160 x 32 at 40 with an 8 gutter (layout::shelf_slot)."""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

OUT = Path(__file__).resolve().parent
FONT = 'C:/Windows/Fonts/SegUIVar.ttf'
BG = (106, 106, 106)  # the capture backdrop gray
NOTE = (238, 238, 240)
GUIDE = (255, 120, 120)
LAMP, LAMP_LIGHT = (255, 180, 84), (154, 82, 0)

RAISED, HOVER, SELECTED = 0.08, 0.12, 0.18
STRONG, SECONDARY, TERTIARY, DISABLED = 0.85, 0.62, 0.42, 0.30


def mix(top, a, bottom):
    return tuple(round(top[i] * a + bottom[i] * (1 - a)) for i in range(3))


# body, ink, accent
THEMES = {
    'Classic': ((0, 0, 0), (255, 255, 255), LAMP),
    'Light': ((236, 238, 242), (20, 22, 26), LAMP_LIGHT),
    'Liquid glass': (mix((16, 24, 42), 0.76, BG), (255, 255, 255), LAMP),
}


class Ink:
    def __init__(self, w, h, s=2.0, theme='Classic'):
        self.s = s
        self.im = Image.new('RGB', (round(w * s), round(h * s)), BG)
        self.d = ImageDraw.Draw(self.im)
        self.theme = theme
        self.body, self.ink_c, self.acc = THEMES[theme]

    def tone(self, a, over=None):
        return mix(self.ink_c, a, over or self.body)

    def px(self, *v):
        return [round(x * self.s) for x in v]

    def font(self, size, weight=400):
        f = ImageFont.truetype(FONT, max(1, round(size * self.s)))
        f.set_variation_by_axes([weight])
        return f

    def width(self, s, size, weight=400):
        return self.font(size, weight).getlength(s) / self.s

    def rr(self, x, y, w, h, r, fill):
        self.d.rounded_rectangle(self.px(x, y, x + w, y + h), radius=r * self.s, fill=fill)

    def cap(self, x, y, w, h, fill):
        self.rr(x, y, w, h, min(w, h) / 2, fill)

    def text(self, x, y, s, size, fill, weight=400, anchor='lm'):
        self.d.text(self.px(x, y), s, font=self.font(size, weight), fill=fill, anchor=anchor)

    def note(self, x, y, s, size=11, anchor='la'):
        self.text(x, y, s, size, NOTE, 400, anchor)

    def line(self, a, b, fill, w=1.0):
        self.d.line(self.px(*a, *b), fill=fill, width=max(1, round(w * self.s)))

    def dashed(self, x0, y0, x1, y1, color=GUIDE, step=3):
        n = int(max(abs(x1 - x0), abs(y1 - y0)) // (step * 2)) + 1
        for i in range(n):
            t0, t1 = i * 2 * step, i * 2 * step + step
            L = max(abs(x1 - x0), abs(y1 - y0)) or 1
            t1 = min(t1, L)
            if t0 > L:
                break
            p = lambda t: (x0 + (x1 - x0) * t / L, y0 + (y1 - y0) * t / L)
            self.line(p(t0), p(t1), color, 0.5)

    def silhouette(self, cx, w, h, flare, radius, top=0):
        x = cx - w / 2
        self.rr(x, top - radius, w, h + radius, radius, self.body)
        self.d.rectangle(self.px(x - flare, top, x + w + flare, top + flare), fill=self.body)
        for ex in (x - flare, x + w + flare):
            self.d.ellipse(self.px(ex - flare, top, ex + flare, top + 2 * flare), fill=BG)
        if self.theme == 'Liquid glass':
            self.d.rectangle(self.px(x, top, x + w, top + 3), fill=mix((255, 255, 255), 0.16, self.body))
        return x

    def file_glyph(self, x, y, color, under):
        # 16 DIP outline page, stroke 1.75, round joins
        self.rr(x + 2.5, y + 0.5, 11, 15, 3, color)
        self.rr(x + 4.25, y + 2.25, 7.5, 11.5, 1.5, under)

    def thumb(self, x, y, alpha=1.0, under=None):
        under = under or self.body
        sky, land = mix((120, 160, 220), alpha, under), mix((70, 110, 90), alpha, under)
        self.rr(x, y, 16, 16, 4, sky)
        self.d.rectangle(self.px(x + 1, y + 10, x + 15, y + 13), fill=land)
        self.rr(x, y + 10, 16, 6, 3, land)

    def pointer(self, x, y):
        pts = [(0, 0), (0, 16), (4, 12.5), (7, 19), (9.5, 18), (6.5, 11.5), (11.5, 11.5)]
        self.d.polygon([(round((x + a) * self.s), round((y + b) * self.s)) for a, b in pts], fill=(255, 255, 255),
                       outline=(0, 0, 0), width=max(1, round(self.s)))

    def save(self, name):
        self.im.save(OUT / name)
        print(name)


def rail(c, cx, top):
    c.rr(cx - 80, top - 11, 160, 33, 11, c.body)
    for i in range(6):
        c.cap(cx - 65 + i * 26 - 5, top + 3, 10, 10, c.acc if i == 4 else c.tone(0.55))


def header(c, x):
    c.cap(x + 16, 8, 108, 22, c.tone(RAISED))
    c.cap(x + 16, 8, 54, 22, c.tone(SELECTED))
    c.text(x + 43, 19, 'Files', 10.5, c.ink_c, 400, 'mm')
    c.text(x + 97, 19, 'Copied', 10.5, c.tone(STRONG), 400, 'mm')
    c.cap(x + 320, 7, 24, 24, c.tone(HOVER))
    c.text(x + 332, 18.5, '+', 15, c.ink_c, 400, 'mm')


def capsule(c, x, y, item, tone=RAISED, alpha=1.0, hover=False):
    """A shelf capsule. item = (kind, name); kind file | shot | next."""
    kind, name = item
    fill = mix(c.tone(tone), alpha, c.body)
    w = 80 if kind == 'next' else 160
    h = 24 if kind == 'next' else 32
    c.cap(x, y, w, h, fill)
    ink = lambda a: mix(c.ink_c, a * alpha, fill)
    gy = y + (h - 16) / 2
    if kind == 'file':
        c.file_glyph(x + 10, gy, ink(SECONDARY), fill)
        c.text(x + 32, y + h / 2, name, 10.5, ink(STRONG))
    elif kind == 'shot':
        c.thumb(x + 10, gy, alpha, fill)
        time, rest = name
        c.text(x + 32, y + h / 2, time, 10.5, ink(STRONG))
        c.text(x + 32 + c.width(time, 10.5) + 4, y + h / 2, rest, 10.5, ink(SECONDARY))
    else:
        c.text(x + 14, y + h / 2, '›', 13, ink(STRONG), 600, 'mm')
        c.text(x + 26, y + h / 2, name, 10.5, ink(STRONG))
    if hover and kind != 'next':
        cx = x + 160 - 13
        c.line((cx - 3.5, y + 12.5), (cx + 3.5, y + 19.5), ink(SECONDARY), 1.75)
        c.line((cx - 3.5, y + 19.5), (cx + 3.5, y + 12.5), ink(SECONDARY), 1.75)


def take_all(c, x, n, state='rest'):
    """The 'Drag all N' chip, right-aligned on the action row: (x + 344 - w, 88, w, 24)."""
    label = f'Drag all {n}'
    w = 88
    cx0 = x + 344 - w
    tone = {'rest': SELECTED, 'hover': 0.24, 'drag': 0.24}[state]
    grow = 2 if state == 'hover' else 0  # pop: 1.04 scale on hover, drawn as +2 DIP
    c.cap(cx0 - grow, 88 - grow / 2, w + 2 * grow, 24 + grow, c.tone(tone))
    # grip: two short capsule bars, the one drag cue, ink secondary
    gx = cx0 + 12
    for dy in (-2.5, 2.5):
        c.cap(gx, 100 + dy - 0.875, 8, 1.75, c.tone(SECONDARY if state == 'rest' else STRONG, c.tone(tone)))
    c.text(gx + 14, 100, label, 10.5, mix(c.ink_c, 1.0 if state != 'rest' else STRONG, c.tone(tone)), 600)
    return cx0, w


def guides(c, x):
    for gx in (x + 16, x + 344):
        c.dashed(gx, 36, gx, 116)
    for gy in (40, 88, 112):
        c.dashed(x + 8, gy, x + 352, gy)


def panel(c, cx, items, chip=None, chip_state='rest', undo=False, hover_idx=None, alphas=None, tones=None,
          show_guides=True):
    x = c.silhouette(cx, 360, 128, 14, 40)
    header(c, x)
    alphas = alphas or {}
    tones = tones or {}
    for i, it in enumerate(items[:2]):
        capsule(c, x + 16 + i * 168, 40, it, tones.get(i, RAISED), alphas.get(i, 1.0), hover=hover_idx == i)
    if len(items) > 2:
        capsule(c, x + 16, 88, ('next', 'Next'))
    if undo:
        c.cap(x + 112, 88, 48, 24, c.tone(SELECTED))
        c.text(x + 136, 100, 'Undo', 10.5, c.tone(STRONG), 600, 'mm')
    if chip:
        take_all(c, x, chip, chip_state)
    rail(c, cx, 128)
    if show_guides:
        guides(c, x)
    return x


W = 440
SHOT = ('shot', ('10:24', 'until quit'))
FILES = [('file', n) for n in ('report.pdf', 'brief.docx', 'logo.png', 'notes.txt', 'budget.xlsx',
                               'invoice.pdf', 'deck.pptx', 'map.png', 'scan.pdf', 'draft.md', 'song.mp3',
                               'photo.jpg')]
SPEC = 'Guides: 16 margins, band 40 to 112, action row 88 to 112.'


def still(name, caption, lines=(), h=220, **kw):
    c = Ink(W, h)
    x = panel(c, W / 2, **kw)
    c.note(12, 162, caption)
    for i, l in enumerate(lines):
        c.note(12, 178 + i * 15, l, 10)
    return c, x


def main():
    six = [SHOT] + FILES[:5]  # newest first: the screenshot, then 5 files

    c, _ = still('01-rest.png', 'Rest: 5 files and 1 screenshot. "Drag all 5" sits on the action row.',
                 ('Count = files that will travel. Neutral chip, never Lamp.', SPEC),
                 items=six, chip=5)
    c.save('01-rest.png')

    c, x = still('02-hover.png', 'Hover on the chip: what travels lifts, what stays fades.',
                 ('Files go to hover tone 0.12; the screenshot to disabled 0.30. Chip pops 1.04.',),
                 items=six, chip=5, chip_state='hover', alphas={0: 0.45}, tones={1: HOVER})
    c.pointer(x + 300, 98)
    c.save('02-hover.png')

    # mid-drag: notch held open, travelling items dimmed, ghost under the pointer outside the notch
    c = Ink(W, 290)
    x = panel(c, W / 2, items=six, chip=5, chip_state='drag', alphas={1: 0.42})
    gx, gy = x + 150, 196
    ghost(c, gx, gy, '5 files', stack=2)
    c.pointer(gx + 14, gy + 22)
    c.text(gx + 4, gy + 54, '+ Copy to Documents', 10.5, (255, 255, 255), 400, 'lm')
    c.note(12, 150, 'Mid-drag: the notch holds open; the 5 travelling files dim to 0.42.')
    c.note(12, 166, 'Ghost: stacked capsule "5 files", 90% alpha. The copy line is Windows\', not ROQA\'s.', 10)
    c.save('03-mid-drag.png')

    drop_notices()
    one_item()
    full()
    until_quit()
    ghost_sheet()


def ghost(c, x, y, label, stack=0, theme_body=None):
    body = theme_body or (28, 28, 32)
    ink = (255, 255, 255) if sum(body) < 380 else (20, 22, 26)
    w = max(96, c.width(label, 10.5, 600) + 44)
    for i in range(stack, 0, -1):
        c.cap(x + 6 * i, y + 4 * i, w - 12 * i, 32, mix(ink, 0.10 + 0.06 * (stack - i), mix(body, 0.9, BG)))
    face = mix(body, 0.9, BG)
    c.cap(x, y, w, 32, face)
    c.file_glyph(x + 10, y + 8, mix(ink, SECONDARY, face), face)
    c.text(x + 32, y + 16, label, 10.5, ink, 600)
    return w


def compact(c, cx, copy, w=296):
    x = c.silhouette(cx, w, 64, 10, 32)
    for dx in (-12.5 * 0.62, 12.5 * 0.62):
        c.cap(cx + dx - 2.9, 14 - 5.6, 5.9, 11.2, c.acc)
    row = (20, 20, 22) if c.theme == 'Classic' else c.tone(RAISED)
    c.cap(x + 10, 28, w - 20, 30, row)
    c.text(x + 24, 43, copy, 13, c.ink_c)
    return c.width(copy, 13), w - 20 - 14 - 8


def drop_notices():
    copies = [
        ('Screenshot stayed. Drag it alone.', 'one screenshot left out (the state)'),
        ('2 screenshots stayed. Drag them alone.', 'several screenshots'),
        ('Left out 1 missing file.', 'a file already marked missing'),
        ('Left out screenshots and missing files.', 'both kinds'),
    ]
    c = Ink(W * 2, 112 * 2 + 20)
    for i, (copy, what) in enumerate(copies):
        cx = W / 2 + (i % 2) * W
        top = (i // 2) * 112
        c2 = c
        x = cx - 148
        # draw compact at offset top by translating via a sub-canvas
        sub = Ink(W, 112)
        tw, room = compact(sub, W / 2, copy)
        sub.note(12, 70, f'{what}: {len(copy.split())} words, {tw:.0f} of {room:.0f} DIP')
        c.im.paste(sub.im, c.px(cx - W / 2, top))
    c.note(12, 228, 'After a drop that lands (DRAGDROP_S_DROP) only; a cancelled drag says nothing.', 10)
    c.save('04-drop-omitted.png')


def one_item():
    c = Ink(W * 2, 220)
    for i, (items, cap) in enumerate((([FILES[0]], 'One file: no chip. The capsule is the drag.'),
                                     ([SHOT, FILES[0]], 'One file + one screenshot: still no chip.'))):
        sub = Ink(W, 220)
        panel(sub, W / 2, items=items)
        sub.note(12, 162, cap)
        sub.note(12, 178, 'The chip shows only from 2 files that can travel.', 10)
        c.im.paste(sub.im, c.px(i * W, 0))
    c.save('05-one-item.png')


def full():
    c = Ink(W * 2, 220)
    sub = Ink(W, 220)
    panel(sub, W / 2, items=FILES, chip=12)
    sub.note(12, 162, 'Full Shelf: 12 files, page 1 of 6. "Drag all 12".')
    sub.note(12, 178, 'Takes all 12, not the 2 on screen.', 10)
    c.im.paste(sub.im, c.px(0, 0))
    sub = Ink(W, 220)
    panel(sub, W / 2, items=FILES[1:], chip=11, undo=True)
    sub.note(12, 162, 'Just removed one: Next | Undo | Drag all 11.')
    sub.note(12, 178, 'Next 16 to 96, Undo 112 to 160, chip 256 to 344: no overlap.', 10)
    c.im.paste(sub.im, c.px(W, 0))
    c.save('06-full.png')


def until_quit():
    c = Ink(W * 2, 150)
    for i, theme in enumerate(('Classic', 'Light', 'Liquid glass')):
        sub = Ink(W * 2 / 3, 70, theme=theme)
        x = 20
        sub.rr(0, 0, W * 2 / 3, 70, 0, sub.body)
        capsule(sub, x, 10, SHOT)
        capsule(sub, x, 46 - 4, SHOT, hover=True)
        sub.note(196, 26, theme, 10) if theme != 'Light' else sub.text(196, 26, theme, 10, (20, 22, 26))
        c.im.paste(sub.im, c.px(i * W * 2 / 3, 0))
    tw = c.width('10:24', 10.5) + 4 + c.width('until quit', 10.5)
    c.note(12, 86, f'"10:24" strong + "until quit" secondary 0.62, never Lamp. {tw:.0f} DIP of the 100 the name gets')
    c.note(12, 101, '(32 to 132 with the hover cross). The thumbnail says "screenshot", so the word goes.', 11)
    c.note(12, 120, 'Files say nothing: their paths survive a restart.', 11)
    c.save('07-until-quit.png')


def ghost_sheet():
    c = Ink(W * 2, 170)
    w1 = ghost(c, 24, 24, 'report.pdf')
    c.note(24, 70, f'One file: {w1:.0f} x 32, its name', 10)
    w2 = ghost(c, 240, 24, '5 files', stack=2)
    c.note(240, 70, f'Batch: {w2:.0f} x 32 + 2 backs (inset 6, down 4)', 10)
    c.rr(470, 14, 180, 56, 12, (236, 238, 242))
    ghost(c, 486, 24, '5 files', stack=2, theme_body=(236, 238, 242))
    c.note(470, 74, 'Light theme: its own surface', 10)
    c.note(24, 100, 'Drawn once per drag in the notch theme into a 32-bit bitmap, 90% alpha like the screenshot ghost.')
    c.note(24, 116, 'Hot spot = where the press began inside the pressed capsule or chip.', 11)
    c.note(24, 132, 'No count badge, no accent: the stack says many, the label says how many.', 11)
    c.save('08-ghost.png')


if __name__ == '__main__':
    main()

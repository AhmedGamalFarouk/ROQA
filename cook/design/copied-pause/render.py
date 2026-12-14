"""Static mocks for cook/design/copied-pause.md. Never touches the desktop. Needs Pillow.
Run: python cook/design/copied-pause/render.py
Reuses the Shelf mock kit in ../shelf-batch-drag/render.py (same panel, tones and type)."""

import sys
from pathlib import Path

OUT = Path(__file__).resolve().parent
sys.path.insert(0, str(OUT.parent / 'shelf-batch-drag'))
import render as kit  # noqa: E402
from render import Ink, RAISED, HOVER, SELECTED, STRONG, SECONDARY  # noqa: E402

W, H = 440, 214
CLIPS = ['Meeting moved to 3, room 4', 'https://roqa.app/notes/12', 'Order 48213']
PAUSED_LINE = 'Paused. New copies stay out.'


def header(c, x, paused, populated):
    # Files | Copied switch, Copied selected (unchanged, 16 to 124)
    c.cap(x + 16, 8, 108, 22, c.tone(RAISED))
    c.cap(x + 70, 8, 54, 22, c.tone(SELECTED))
    c.text(x + 43, 19, 'Files', 10.5, c.tone(STRONG), 400, 'mm')
    c.text(x + 97, 19, 'Copied', 10.5, c.ink_c, 400, 'mm')
    # Pause owns the corner (280 to 344) in every Copied state; Clear sits 8 to its left only when populated
    fill = c.tone(SELECTED if paused else HOVER)
    c.cap(x + 280, 8, 64, 22, fill)
    c.text(x + 312, 19, 'Resume' if paused else 'Pause', 10.5,
           kit.mix(c.ink_c, 1.0 if paused else STRONG, fill), 400, 'mm')
    if populated:
        c.cap(x + 208, 8, 64, 22, c.tone(HOVER))
        c.text(x + 240, 19, 'Clear', 10.5, c.tone(STRONG, c.tone(HOVER)), 400, 'mm')


def clip(c, x, y, text):
    fill = c.tone(RAISED)
    c.cap(x, y, 160, 32, fill)
    c.file_glyph(x + 10, y + 8, kit.mix(c.ink_c, SECONDARY, fill), fill)
    while c.width(text, 10.5) > 112:
        text = text[:-2] + '…'
    c.text(x + 32, y + 16, text, 10.5, kit.mix(c.ink_c, STRONG, fill))


def empty_tile(c, x, paused):
    fill = c.tone(RAISED)
    c.rr(x + 16, 40, 328, 72, 14, fill)
    c.file_glyph(x + 34, 60, kit.mix(c.ink_c, STRONG, fill), fill)
    title, line = (('Copying paused.', 'New copies stay out.') if paused
                   else ('Nothing copied yet.', 'Copy some text. It waits here.'))
    c.text(x + 64, 58, title, 13, kit.mix(c.ink_c, STRONG, fill), 600)
    c.text(x + 64, 76, line, 10.5, kit.mix(c.ink_c, SECONDARY, fill))


def panel(c, paused, populated):
    x = c.silhouette(W / 2, 360, 128, 14, 40)
    header(c, x, paused, populated)
    if populated:
        clip(c, x + 16, 40, CLIPS[0])
        clip(c, x + 184, 40, CLIPS[1])
        c.cap(x + 16, 88, 80, 24, c.tone(RAISED))
        c.text(x + 30, 100, '›', 13, c.tone(STRONG, c.tone(RAISED)), 600, 'mm')
        c.text(x + 42, 100, 'Next', 10.5, c.tone(STRONG, c.tone(RAISED)))
        if paused:
            c.text(x + 344, 100, PAUSED_LINE, 10.5, c.tone(SECONDARY), 400, 'rm')
    else:
        empty_tile(c, x, paused)
    kit.rail(c, W / 2, 128)
    return x


STATES = [
    ('01-empty', False, False, 'Empty: Pause alone in the corner. No Clear (nothing to clear).'),
    ('02-populated', False, True, 'Populated: Clear 208 to 272, Pause 280 to 344, 8 apart.'),
    ('03-paused-empty', True, False, 'Paused, empty: "Resume" on selected 0.18; tile says why.'),
    ('04-paused-populated', True, True, 'Paused, list: clips stay usable; one line on the action row.'),
]


def main():
    for name, paused, populated, caption in STATES:
        for theme in ('Classic', 'Light'):
            c = Ink(W, H, theme=theme)
            x = panel(c, paused, populated)
            c.note(12, 160, caption)
            gap = 208 if populated else 280
            c.note(12, 176, f'{theme}. Switch ends at 124; next header item starts at {gap}: {gap - 124} DIP clear.', 10)
            if paused and populated:
                c.note(12, 191, f'"{PAUSED_LINE}" {c.width(PAUSED_LINE, 10.5):.0f} DIP, secondary 0.62, right on 344.', 10)
            file = f'{name}-{theme.lower()}.png'
            c.im.save(OUT / file)
            print(file)


if __name__ == '__main__':
    main()

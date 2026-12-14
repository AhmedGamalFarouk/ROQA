"""Static mocks for the Asr time row (cook/design/asr-choice.md). Never controls the desktop. Needs Pillow (mock only).
Stand-ins for the Settings window's GDI drawing; reuses the Muslim-features mock helpers. Rows 44 / 56, controls 32."""
import sys
from pathlib import Path
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'muslim-features'))
from mock_stills import S, LAMP, Pen, text, rr, mix, disc  # noqa: E402

THEMES = {
    'Classic': dict(body=(18, 18, 20), ink=(255, 255, 255), accent=LAMP, knob=(20, 22, 26)),
    'Light': dict(body=(236, 238, 242), ink=(20, 22, 26), accent=(154, 82, 0), knob=(255, 255, 255)),
}
CW = 520  # card width in the 24 margin


def toggle(d, t, x, y, on):
    ink = t['ink']
    rr(d, (x - 40, y - 12, x, y + 12), 12, t['accent'] + (255,) if on else mix(ink, 0.18))
    kx = x - 22 if on else x - 38
    d.ellipse([kx * S, (y - 9) * S, (kx + 20) * S, (y + 9) * S], fill=t['knob'] if on else (230, 230, 235))


def combo(d, t, x, y, w, value, open_=False):
    ink = t['ink']
    rr(d, (x - w, y - 16, x, y + 16), 16, mix(ink, 0.18 if open_ else 0.10))
    text(d, x - w + 16, y, value, 11, mix(ink, 1))
    # chevron, outline style
    cx = x - 18
    d.line([((cx - 4) * S, (y - 2) * S), (cx * S, (y + 2) * S), ((cx + 4) * S, (y - 2) * S)],
           fill=mix(ink, 0.62), width=int(1.75 * S), joint='curve')


def card(d, t, x, y, rows, mark=None):
    """rows: (title, caption, kind, value, width). Two-line rows are 56, one-line 44 (spacing-system.md)."""
    ink = t['ink']
    text(d, x, y + 10, 'Reminders', 10.5, mix(ink, 0.62), 500)
    top = y + 28
    hh = sum(56 if c else 44 for _, c, *_ in rows) + 8
    rr(d, (x, top, x + CW, top + hh), 20, mix(ink, 0.06))
    yy = top + 4
    for i, (a, c, kind, v, w) in enumerate(rows):
        rh = 56 if c else 44
        mid = yy + rh / 2
        if i == mark:
            rr(d, (x + 4, yy, x + CW - 4, yy + rh), 16, mix(t['accent'], 0.10))
        if c:
            text(d, x + 16, mid - 9, a, 12, mix(ink, 1), 600)
            text(d, x + 16, mid + 10, c, 10.5, mix(ink, 0.62))
        else:
            text(d, x + 16, mid, a, 12, mix(ink, 1), 600)
        if kind == 'combo':
            combo(d, t, x + CW - 16, mid, w, v)
        elif kind in ('on', 'off'):
            toggle(d, t, x + CW - 16, mid, kind == 'on')
        yy += rh
    return top + hh


ROWS = [
    ('Prayer reminders', 'Worked out here from your Weather location.', 'on', '', 0),
    ('Prayer method', 'Pick the one your mosque follows.', 'combo', 'Egyptian General Authority', 240),
    ('Asr time', 'Hanafi starts Asr later.', 'combo', 'Standard', 170),
    ('Hijri date', 'Moon sighting differs by country.', 'combo', 'As calculated', 170),
    ('Heads-up before the prayer', '', 'combo', 'Off', 170),
    ('Pause media at prayer time', 'Media stays paused until you resume.', 'on', '', 0),
]


def page(theme, value='Standard'):
    t = THEMES[theme]
    w, h = 600, 520
    im = Image.new('RGB', (w * S, h * S), t['body'])
    d = Pen(im)
    ink = t['ink']
    text(d, 40, 40, 'Prayer', 20, mix(ink, 1), 600)
    text(d, 40, 68, 'Tune prayer times and reminders.', 11, mix(ink, 0.62))
    rows = [r if r[0] != 'Asr time' else (r[0], r[1], r[2], value, r[4]) for r in ROWS]
    end = card(d, t, 40, 88, rows, mark=2)
    disc(d, 30, 88 + 28 + 4 + 56 + 56 + 28, 3, t['accent'] + (255,))
    text(d, 40, end + 28, 'Lamp dot and tint mark the new row in this sheet only.', 10.5, mix(ink, 0.5))
    return im


def list_and_search():
    t = THEMES['Classic']
    ink = t['ink']
    w, h = 600, 400
    im = Image.new('RGB', (w * S, h * S), t['body'])
    d = Pen(im)
    text(d, 40, 28, 'Asr time list open (same drop-down as Hijri date)', 10.5, mix(ink, 0.62), 500)
    x, y = 40, 44
    rr(d, (x, y, x + CW, y + 56), 20, mix(ink, 0.06))
    text(d, x + 16, y + 19, 'Asr time', 12, mix(ink, 1), 600)
    text(d, x + 16, y + 38, 'Hanafi starts Asr later.', 10.5, mix(ink, 0.62))
    combo(d, t, x + CW - 16, y + 28, 170, 'Standard', open_=True)
    lx, ly = x + CW - 16 - 170, y + 48
    rr(d, (lx, ly, lx + 170, ly + 8 + 2 * 36 + 8), 18, (44, 45, 50))
    for i, n in enumerate(['Standard', 'Hanafi']):
        yy = ly + 8 + i * 36
        if i == 0:
            rr(d, (lx + 6, yy + 2, lx + 164, yy + 34), 16, mix(ink, 0.14))
        text(d, lx + 18, yy + 18, n, 11, mix(ink, 1 if i == 0 else 0.85))

    text(d, 40, 214, 'Search "hanafi" (alias) or "asr"', 10.5, mix(ink, 0.62), 500)
    rr(d, (40, 230, 40 + CW, 262), 16, mix(ink, 0.10))
    text(d, 56, 246, 'hanafi', 11, mix(ink, 1))
    ry = 270
    rr(d, (40, ry, 40 + CW, ry + 8 + 2 * 44 + 8), 16, mix(ink, 0.08))
    hits = [('Asr time', 'Prayer > Reminders'), ('Asr shift', 'Prayer > Time adjustments')]
    for i, (a, loc) in enumerate(hits):
        yy = ry + 8 + i * 44
        if i == 0:
            rr(d, (44, yy + 3, 36 + CW, yy + 41), 12, mix(ink, 0.14))
            disc(d, 56, yy + 22, 3, t['accent'] + (255,))
        text(d, 68, yy + 22, a, 11.5, mix(ink, 1), 600 if i == 0 else 400)
        text(d, 24 + CW, yy + 22, loc, 10.5, mix(ink, 0.62), anchor='rm')
    text(d, 40, ry + 116, 'Second hit shows only for "asr", not "hanafi".', 10.5, mix(ink, 0.5))
    return im


def main():
    for name, im in [('01-classic.png', page('Classic')), ('02-light.png', page('Light', 'Hanafi')),
                     ('03-list-and-search.png', list_and_search())]:
        im.save(HERE / name)


if __name__ == '__main__':
    main()

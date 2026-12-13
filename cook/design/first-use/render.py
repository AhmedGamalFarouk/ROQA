"""Static mocks for cook/design/first-use.md. Never touches the desktop. Needs Pillow.
Run: python cook/design/first-use/render.py"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

OUT = Path(__file__).resolve().parent
FONT = 'C:/Windows/Fonts/SegUIVar.ttf'
BG = (106, 106, 106)  # the capture backdrop gray
NOTE = (238, 238, 240)
LAMP, LAMP_LIGHT = (255, 180, 84), (154, 82, 0)


def mix(top, a, bottom):
    return tuple(round(top[i] * a + bottom[i] * (1 - a)) for i in range(3))


# body, row, ink, secondary ink, accent, ink on accent
THEMES = {
    'Classic': ((0, 0, 0), (20, 20, 22), (255, 255, 255), (183, 183, 190), LAMP, (20, 22, 26)),
    'Light': ((236, 238, 242), (221, 224, 230), (20, 22, 26), (73, 77, 85), LAMP_LIGHT, (255, 255, 255)),
}
_glass = mix((16, 24, 42), 0.76, BG)
THEMES['Liquid glass'] = (_glass, mix((255, 255, 255), 0.08, _glass), (255, 255, 255), (196, 202, 214), LAMP,
                          (20, 22, 26))


class Ink:
    """One canvas at `s` pixels per DIP with one theme."""

    def __init__(self, w, h, s=2.0, theme='Classic'):
        self.s = s
        self.im = Image.new('RGB', (round(w * s), round(h * s)), BG)
        self.d = ImageDraw.Draw(self.im)
        self.body, self.row, self.ink, self.sec, self.acc, self.on_acc = THEMES[theme]
        self.theme = theme

    def px(self, *v):
        return [round(x * self.s) for x in v]

    def font(self, size, weight=400):
        f = ImageFont.truetype(FONT, max(1, round(size * self.s)))
        f.set_variation_by_axes([weight])
        return f

    def rr(self, x, y, w, h, r, fill):
        self.d.rounded_rectangle(self.px(x, y, x + w, y + h), radius=r * self.s, fill=fill)

    def cap(self, x, y, w, h, fill):
        self.rr(x, y, w, h, min(w, h) / 2, fill)

    def text(self, x, y, s, size, fill, weight=400, anchor='lm'):
        self.d.text(self.px(x, y), s, font=self.font(size, weight), fill=fill, anchor=anchor)

    def width(self, s, size, weight=400):
        return self.font(size, weight).getlength(s) / self.s

    def dashed(self, x, y, w, h, color=NOTE, step=4):
        pts = []
        for i in range(0, int(w), step * 2):
            pts += [((x + i, y), (x + min(i + step, w), y)), ((x + i, y + h), (x + min(i + step, w), y + h))]
        for i in range(0, int(h), step * 2):
            pts += [((x, y + i), (x, y + min(i + step, h))), ((x + w, y + i), (x + w, y + min(i + step, h)))]
        for a, b in pts:
            self.d.line(self.px(*a, *b), fill=color, width=max(1, round(self.s)))

    def note(self, x, y, s, size=11, anchor='la'):
        self.text(x, y, s, size, NOTE, 400, anchor)

    def silhouette(self, cx, w, h, flare, radius, top=0):
        x = cx - w / 2
        self.rr(x, top - radius, w, h + radius, radius, self.body)
        self.d.rectangle(self.px(x - flare, top, x + w + flare, top + flare), fill=self.body)
        for ex in (x - flare, x + w + flare):
            self.d.ellipse(self.px(ex - flare, top + flare - flare, ex + flare, top + flare + flare), fill=BG)
        if self.theme == 'Liquid glass':  # baked sheen on the top band, never live blur
            self.d.rectangle(self.px(x, top, x + w, top + 3), fill=mix((255, 255, 255), 0.16, self.body))
        return x

    def eyes(self, cx, cy, scale=1.0):
        w, h = 9.5 * scale, 18 * scale
        for dx in (-12.5 * scale, 12.5 * scale):
            self.cap(cx + dx - w / 2, cy - h / 2, w, h, self.acc)

    def chip(self, x, y, w, label, h=24, primary=False, size=12):
        fill = self.acc if primary else mix(self.ink, 0.18, self.row)
        self.cap(x, y, w, h, fill)
        self.text(x + w / 2, y + h / 2, label, size, self.on_acc if primary else self.ink, 600, 'mm')

    def pointer(self, x, y):
        pts = [(0, 0), (0, 16), (4, 12.5), (7, 19), (9.5, 18), (6.5, 11.5), (11.5, 11.5)]
        self.d.polygon([(round((x + a) * self.s), round((y + b) * self.s)) for a, b in pts], fill=(255, 255, 255),
                       outline=(0, 0, 0), width=max(1, round(self.s)))

    def save(self, name):
        self.im.save(OUT / name)
        print(name)


SKIP_W = 44


def compact(c, cx, copy, w=296, glance='eyes', skip=True, extra=None, icon=None, row_hover=False):
    """The closed notch grown by one hello row (notice-redesign compact geometry)."""
    x = c.silhouette(cx, w, 64, 10, 32)
    if glance == 'eyes':
        c.eyes(cx, 14, 0.62)
    elif glance:
        c.text(cx, 14, glance, 13, c.ink, 600, 'mm')
    rx, rw = x + 10, w - 20
    c.cap(rx, 28, rw, 30, mix(c.ink, 0.12, c.body) if row_hover else c.row)
    right = rx + rw - 3
    if skip:
        right -= SKIP_W
        c.chip(right, 31, SKIP_W, 'Skip')
        right -= 6
    if extra:
        ew = c.width(extra, 12, 600) + 20
        right -= ew
        c.chip(right, 31, ew, extra)
        right -= 6
    tx = rx + 14
    if icon == 'moon':
        c.d.arc(c.px(rx + 12, 35, rx + 28, 51), 40, 320, fill=c.sec, width=max(1, round(1.75 * c.s)))
        tx = rx + 34
    fits = c.width(copy, 13) <= right - 8 - tx
    c.text(tx, 43, copy, 13, c.ink)
    return x, rx, rw, fits


def rail(c, cx, top, selected):
    c.rr(cx - 80, top - 11, 160, 22 + 11, 11, c.body)
    for i in range(6):
        gx = cx - 65 + i * 26
        c.cap(gx - 5, top + 3, 10, 10, c.acc if i == selected else mix(c.ink, 0.55, c.body))


def panel(c, cx, page, footer=None, footer_skip=True, h=128, items=('notes.txt',), footer_icon=None):
    full = h + (40 if footer else 0)
    x = c.silhouette(cx, 360, full, 14, 40)
    if page == 'shelf':
        c.cap(x + 16, 10, 108, 24, mix(c.ink, 0.08, c.body))
        c.cap(x + 16, 10, 54, 24, mix(c.ink, 0.22, c.body))
        c.text(x + 43, 22, 'Files', 12, c.ink, 500, 'mm')
        c.text(x + 97, 22, 'Copied', 12, c.ink, 500, 'mm')
        c.cap(x + 320, 10, 24, 24, mix(c.ink, 0.18, c.body))
        c.text(x + 332, 21.5, '+', 16, c.ink, 400, 'mm')
        for i, name in enumerate(items):
            ix = x + 16 + i * 168
            c.cap(ix, 44, 160, 32, mix(c.ink, 0.08, c.body))
            c.rr(ix + 12, 52, 12, 16, 3, c.sec)
            c.rr(ix + 13.75, 53.75, 8.5, 12.5, 2, mix(c.ink, 0.08, c.body))
            c.text(ix + 32, 60, name, 10.5, c.ink)
    elif page == 'timer':
        c.text(x + 16, 20, 'Timer', 13, c.ink, 600)
        c.text(x + 16, 48, 'How long?', 15, c.ink, 600)
        for i, t in enumerate(('5 min', '10 min', '15 min', '25 min')):
            c.chip(x + 16 + i * 84, 62, 76, t)
        bx = x + 16
        for t, w in (('Focus', 56), ('Remind', 64), ('Stopwatch', 86)):
            c.chip(bx, 94, w, t)
            bx += w + 6
    elif page == 'running':
        c.text(x + 16, 20, 'Timer', 13, c.ink, 600)
        c.text(x + 16, 52, '4:59', 30, c.ink, 600)
        c.text(x + 86, 61, 'left', 10.5, c.sec)
        c.chip(x + 224, 40, 56, 'Pause', primary=True)
        c.chip(x + 288, 40, 56, 'Cancel')
        c.cap(x + 16, 80, 328, 6, mix(c.ink, 0.18, c.body))
        c.cap(x + 16, 80, 8, 6, c.acc)
    if footer:
        fx, fy = x + 16, h - 6
        c.cap(fx, fy, 328, 32, c.row)
        right = fx + 328 - 4
        if footer_skip:
            right -= SKIP_W
            c.chip(right, fy + 4, SKIP_W, 'Skip')
        c.text(fx + 14, fy + 16, footer, 13, c.ink)
    rail(c, cx, full, {'shelf': 4, 'timer': 3, 'running': 3}.get(page, 0))
    return x


def menu(c, x, y, items=('Settings', 'Quit ROQA')):
    h = 12 + 36 * len(items)
    c.rr(x, y, 200, h, 22, c.body)
    for i, t in enumerate(items):
        c.text(x + 18, y + 6 + 18 + 36 * i, t, 12, c.ink)
    return h


W = 440


def one(name, copy, caption, **kw):
    c = Ink(W, 104)
    _, _, _, fits = compact(c, W / 2, copy, **kw)
    c.note(12, 80, caption)
    c.save(name)
    return fits


def open_still(name, caption, page, footer=None, h=210, footer_skip=True, items=('notes.txt',), mark=None):
    c = Ink(W, h)
    x = panel(c, W / 2, page, footer, footer_skip, items=items)
    if mark:
        mark(c, x)
    c.note(12, h - 22, caption)
    c.save(name)


def main():
    # 2. Shelf handoff
    one('01-open-hover.png', 'Hover to open me.', 'Line 1, open by hover. Eyes play HELLO, then rest.')
    one('02-open-click.png', 'Click me to open.', 'Line 1, open by click.')
    one('03-invite-closed.png', 'Drop a file on the notch.', 'Invitation, closed notch. Skip ends the hello.')
    open_still('04-invite-open.png', 'Invitation as footer: the notch was just opened.', 'shelf',
               'Drop a file on the notch.', items=())
    open_still('05-accepted-retrieval.png', 'New entry accepted: the capsule is the feedback.', 'shelf',
               'Drag it from Shelf into another app.')
    open_still('06-duplicate.png', 'Same file again: Shelf unchanged, line stays.', 'shelf',
               'Drop a file on the notch.')

    c = Ink(W, 330)  # early drop: line 1 showing, file dragged over, opens to Shelf, then retrieval
    compact(c, W / 2, 'Hover to open me.')
    c.rr(W / 2 - 128, 64, 30, 22, 6, (250, 250, 250))
    c.pointer(W / 2 - 104, 76)
    c.note(W / 2 - 92, 92, 'a file, dragged onto the notch')
    c.note(12, 112, 'Early drop: a file arrives during line 1. The notch opens to Shelf.')
    c2 = Ink(W, 200)
    panel(c2, W / 2, 'shelf', 'Drag it from Shelf into another app.')
    c.im.paste(c2.im.crop((0, 0, c2.im.width, round(192 * 2))), (0, round(132 * 2)))
    c.note(12, 310, 'Straight to retrieval. The invitation never shows.')
    c.save('07-early-drop.png')

    c = Ink(W, 214)  # Shelf off: no file lines, never enabled silently
    compact(c, W / 2, 'Hover to open me.')
    c.note(12, 72, 'Shelf tab off: line 1, then the next line skips files.')
    c.im.paste(Ink(W, 0).im, (0, 0))
    c2 = Ink(W, 104)
    compact(c2, W / 2, 'Try a timer. Click me.')
    c.im.paste(c2.im.crop((0, 0, c2.im.width, round(70 * 2))), (0, round(94 * 2)))
    c.note(12, 170, 'Timer hint if Timer is on and idle, else the escape line.')
    c.note(12, 186, 'The Shelf is never switched on for the hello.')
    c.save('08-shelf-off.png')

    c = Ink(W, 400)  # full Shelf
    panel(c, W / 2, 'shelf', 'Shelf full. Removed 1 older.', footer_skip=False, items=('notes.txt', 'plan.pdf'))
    c.note(12, 190, 'Drop on a full Shelf: the existing warning goes first, untouched.')
    c2 = Ink(W, 210)
    panel(c2, W / 2, 'shelf', 'Drag it from Shelf into another app.', items=('report.docx', 'notes.txt'))
    c.im.paste(c2.im.crop((0, 0, c2.im.width, round(186 * 2))), (0, round(184 * 2) + 20))
    c.note(12, 382, 'Retrieval queues behind it. Full before the invite: skip files.')
    c.save('09-shelf-full.png')

    c = Ink(W, 104)
    compact(c, W / 2, 'Maghrib in 12 min.', glance='9:41', skip=False, icon='moon')
    c.note(12, 72, 'Interrupted: a prayer, timer or device notice takes the row.')
    c.note(12, 86, 'The hello line waits behind it, then returns. Hidden in full screen.')
    c.save('10-interrupted.png')

    open_still('11-replay.png', 'Replay: older entries never count. Only a new one does.', 'shelf',
               'Drop a file on the notch.', items=('notes.txt', 'plan.pdf'))

    # 3. Escape route
    one('12-escape-cue.png', 'Right-click for Settings or Quit.', 'Last line. No Skip: any click ends it.',
        skip=False)
    c = Ink(W, 170)
    c.silhouette(W / 2, 150, 30, 10, 15)
    c.eyes(W / 2, 15, 0.62)
    c.pointer(W / 2 + 30, 14)
    menu(c, W / 2 + 32, 36)
    c.note(12, 128, 'Right-click on the closed notch: the existing menu, at the')
    c.note(12, 144, 'pointer, on this notch\'s monitor. The cue is gone by now.')
    c.save('13-escape-menu.png')

    # 4. Timer: hint vs secondary action
    one('14-timer-hint.png', 'Try a timer. Click me.', 'A. Quiet hint (recommended). Row click opens Timer.')
    fits_default = one('15-timer-action.png', 'Drop a file on the notch.',
                       'B. Secondary action. Two capsules fight; tight at 296.', extra='Timer')
    c = Ink(W, 104)
    _, _, _, fits_narrow = compact(c, W / 2, 'Drop a file on the notch.', w=240, extra='Timer')
    c.note(12, 80, f'B at a narrow 240 body: copy {"fits" if fits_narrow else "does not fit"}.')
    c.save('16-timer-action-narrow.png')
    print('B fits default', fits_default, 'narrow', fits_narrow)
    open_still('17-timer-presets.png', 'Hint clicked: the existing Timer page. Nothing starts.', 'timer')
    open_still('18-timer-running.png', 'A started timer counts. No footer while it runs.', 'running')
    c = Ink(W, 104)
    compact(c, W / 2, 'Right-click for Settings or Quit.', glance='4:59', skip=False)
    c.note(12, 72, 'Busy: a timer was already running. No hint,')
    c.note(12, 86, 'never paused or replaced. Straight to the escape line.')
    c.save('19-timer-busy.png')
    one('20-timer-unavailable.png', 'Drop a file on the notch.',
        'Timer off: no hint, no button. Skip and the menu stay.')

    # Hit areas
    c = Ink(W, 140)
    x, rx, rw, _ = compact(c, W / 2, 'Drop a file on the notch.')
    c.dashed(W / 2 - 75, 0, 150, 28)
    c.dashed(rx, 28, rw - SKIP_W - 9, 30)
    c.dashed(rx + rw - SKIP_W - 7, 28, SKIP_W + 7, 30)
    c.note(12, 76, 'Top dashes: glance, the only open target.')
    c.note(12, 92, 'Left: row, finishes this line. Right: Skip, 51 x 30, ends all.')
    c.note(12, 108, 'Skip draws 44 x 24 but hits the full row height.')
    c.save('21-hit-areas.png')

    # Themes and DPI
    sheet = Image.new('RGB', (3 * 340 * 2, 2 * 120 * 2 + 40), BG)
    for col, theme in enumerate(('Classic', 'Light', 'Liquid glass')):
        for row, (w, s, tag) in enumerate(((296, 2.0, 'default 296'), (240, 3.0, 'narrow 240 at 150%'))):
            c = Ink(340, 110, s, theme)
            compact(c, 170, 'Drop a file on the notch.', w=w)
            c.note(10, 84, f'{theme}, {tag}')
            tile = c.im.resize((340 * 2, 110 * 2), Image.LANCZOS) if s != 2.0 else c.im
            sheet.paste(tile, (col * 340 * 2, row * 120 * 2 + 20))
    sheet.save(OUT / '22-themes-dpi.png')
    print('22-themes-dpi.png')


if __name__ == '__main__':
    main()

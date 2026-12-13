"""Static mocks for cook/design/desktop-safety.md on the approved spacing system
(rows 44/56, margin 24, text edge 16, label 20 + 8, footer 56). Never touches the desktop.
Run: python cook/design/desktop-safety/render.py   (needs Pillow and Segoe UI Variable)"""

from pathlib import Path
import sys

from PIL import Image

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent / 'settings-redesign'))
from mock_stills import CLASSIC, LIGHT, Still  # noqa: E402  shared drawing primitives only

NOTE = '#5AA9FF'  # annotation ink for spec marks, never product colour
ROUTES = (('General', 1), ('Appearance', 1), ('Dock', 2), ('Notch', 3), ('Timers', 4),
          ('Water', 4), ('Weather', 5), ('Prayer', 6), ('Limits', 7), ('Agents', 8),
          ('Hotkeys', 8), ('About', 9))


class Win(Still):
    """Settings window on the spacing-system grid. `ts` is the Windows text-size factor."""

    def __init__(self, width, height, page, subtitle, palette, dpi=1, tabs=(), ts=1.0, foot=56):
        self.width, self.height, self.dpi, self.ts = width, height, dpi, ts
        self.scale, self.ink = dpi * 2, dict(palette, note=NOTE)
        self.canvas = Image.new('RGB', (self.px(width), self.px(height + 32)), palette['body'])
        from PIL import ImageDraw
        self.draw = ImageDraw.Draw(self.canvas)
        self.compact = width < 720 or height < 584
        self.left = 16 if self.compact else 208
        self.right = width - (16 if self.compact else 24)
        self.bottom = height - foot
        self.rect((0, -32, width, 0), 'chrome')
        self.eyes(12, -22, small=True)
        self.text(33, -16, 'ROQA settings', 12, mid=True)
        self.line(width - 27, -16, [(0, -4), (8, 4)], 1)
        self.line(width - 27, -16, [(8, -4), (0, 4)], 1)
        if self.compact:
            self.rect((self.left, 16, self.right, 52), 'control', 18)
            self.eyes(self.left + 12, 29, small=True)
            self.text(self.left + 36, 34, page, 15, 600, mid=True)
            self.chevron(self.right - 20, 34)
            self.text(self.left, 68, subtitle, 13, color='caption', mid=True)
            band = 84
        else:
            self.rect((0, 0, 184, height), 'rail')
            self.eyes(24, 22)
            self.text(56, 29, 'roqa', 18, 600, mid=True)
            for index, (route, glyph) in enumerate(ROUTES):
                top = 52 + 44 * index
                if route == page:
                    self.rect((12, top + 2, 172, top + 42), 'selected', 20)
                self.glyph(glyph, 24, top + 12)
                self.text(56, top + 22, route, 13, 600 if route == page else 400,
                          color='ink' if route == page else 'icon', mid=True)
            self.text(self.left, 40, page, 30, 600, mid=True, optical=32)
            self.text(self.left, 68, subtitle, 13, color='caption', mid=True)
            self.rect((self.right - 232, 24, self.right, 56), 'control', 16)
            self.circle(self.right - 214, 40, 6)
            self.text(self.right - 196, 40, 'Search settings', 13, color='icon', mid=True)
            band = 88
        self.top = band
        if tabs:
            x = self.left
            for label, active in tabs:
                w = self.measure(label, 13, 600) + 28
                self.rect((x, band, x + w, band + 32), 'selected' if active else 'control', 16)
                self.text(x + 14, band + 16, label, 13, 600, mid=True)
                x += w + 8
            self.top = band + 44
        self.rect((0 if self.compact else 184, self.bottom, width, height), 'rail')

    # text size follows the Windows text-size factor
    def text(self, x, y, text, size, weight=400, color='ink', mid=False, align='l', optical=14,
             max_width=None):
        super().text(x, y, text, size * self.ts, weight, color, mid, align, optical, max_width)

    def measure(self, text, size, weight=400):
        return super().measure(text, size * self.ts, weight)

    def circle(self, x, y, r, color='icon'):
        pts = [(r * __import__('math').cos(a / 16 * 6.2832), r * __import__('math').sin(a / 16 * 6.2832))
               for a in range(17)]
        self.line(x, y, pts, 1.5, color)
        self.line(x + r * 0.7, y + r * 0.7, [(0, 0), (4, 4)], 1.5, color)

    def warn(self, x, y, color='ink'):
        self.line(x, y, [(8, 1), (15, 14), (1, 14), (8, 1)], 1.5, color)
        self.line(x, y, [(8, 5.5), (8, 9)], 1.5, color)
        self.line(x, y, [(8, 11.6), (8, 11.7)], 1.5, color)

    def button(self, right, mid, label, kind='control', focus=False, width=None):
        w = width or max(84, self.measure(label, 13, 600) + 40)
        self.rect((right - w, mid - 16, right, mid + 16), 'focused' if focus and kind == 'control' else kind, 16)
        ink = 'on_knob' if kind == 'lamp' else 'ink'
        if focus:
            self.rect((right - w + 8, mid - 8, right - w + 11, mid + 8), ink, 1.5)
        self.text(right - w / 2, mid, label, 13, 600, color=ink, mid=True, align='m')
        return right - w

    def cards(self, groups, focus=None):
        """groups: (label, rows). Row: (label, caption, kind, value). Returns {label: (top, bottom)}."""
        y, spots = self.top, {}
        for label, rows in groups:
            self.text(self.left, y + 10, label, 15, 600, mid=True)
            y += 28
            height = 8 + sum(self.row_h(r) for r in rows)
            self.rect((self.left, y, self.right, y + height), 'panel', 12)
            y += 4
            for row in rows:
                y = self.row(y, row, focus)
                spots[row[0]] = (y - self.row_h(row), y)
            y += 4 + 16
        return spots

    def row_h(self, row):
        return 56 * self.ts if row[1] else 44 * self.ts

    def row(self, y, row, focus):
        label, caption, kind, value = row
        h = self.row_h(row)
        mid = y + h / 2
        if label == focus:
            self.rect((self.left + 4, y + 2, self.right - 4, y + h - 2), 'focused', 10)
            self.rect((self.left + 8, mid - 8, self.left + 11, mid + 8), 'ink', 1.5)
        lift = 9 * self.ts if caption else 0
        self.text(self.left + 16, mid - lift, label, 13, mid=True)
        if caption:
            x, color = self.left + 16, 'caption'
            if caption.startswith('!'):
                self.warn(x, mid + lift - 8)
                x, caption, color = x + 22, caption[1:], 'ink'
            self.text(x, mid + lift, caption, 12, color=color, mid=True)
        if kind == 'switch':
            self.switch(self.right - 16, mid, value)
        elif kind == 'pick':
            self.rect((self.right - 16 - 200, mid - 16, self.right - 16, mid + 16), 'control', 16)
            self.text(self.right - 202, mid, value, 13, mid=True)
            self.chevron(self.right - 34, mid)
        return y + h

    # footers -------------------------------------------------------------------------------
    def foot_plain(self, text='Changes apply as you go.', strong=False, close_focus=False):
        mid = self.bottom + 28
        self.text(self.left, mid, text, 12 if not strong else 13, 600 if strong else 400,
                  color='ink' if strong else 'caption', mid=True)
        self.button(self.right, mid, 'Close', focus=close_focus)

    def foot_two(self, title, line, buttons, stack=False):
        """Two-line status on the left, buttons right (rightmost first in `buttons`)."""
        if stack:
            self.text(self.left, self.bottom + 16, title, 13, 600)
            self.text(self.left, self.bottom + 16 + 20 * self.ts, line, 12, color='caption')
            mid = self.height - 28
        else:
            mid = self.bottom + 28
            self.text(self.left, mid - 9 * self.ts, title, 13, 600, mid=True)
            self.text(self.left, mid + 9 * self.ts, line, 12, color='caption', mid=True)
        right = self.right
        for label, kind, focus in buttons:
            right = self.button(right, mid, label, kind, focus) - 8
        return mid

    def save(self, name):
        size = round(self.dpi * self.width), round(self.dpi * (self.height + 32))
        self.canvas.resize(size, Image.Resampling.LANCZOS).save(HERE / name, optimize=True)

    def badge(self, x, y, n):
        self.rect((x - 9, y - 9, x + 9, y + 9), 'note', 9)
        self.text(x, y, str(n), 11, 600, color='body', mid=True, align='m')


def T(label, caption, on):
    return label, caption, 'switch', on


TABS = (('Layout', True), ('Buttons', False), ('Widgets', False), ('Apps', False))
SCOPE = 'On every display while ROQA shows.'


def dock(palette=CLASSIC, taskbar=True, caption=SCOPE, focus=None, **kw):
    w = Win(880, 680, 'Dock', 'Choose what stays close.', palette, tabs=TABS, **kw)
    w.cards((
        ('Dock layout', (
            ('Dock style', '', 'pick', 'Floating'),
            T('Icons at the start', 'For a full-width dock.', False),
            T('Magnify icons under the pointer', '', True),
            T('Hide behind windows', 'The bottom edge brings it back.', False),
        )),
        ('Windows', (
            T('Show only windows on this desktop', '', False),
            T('Hide Windows taskbar', caption, taskbar),
        )),
    ), focus=focus)
    return w


def trial_states():
    w = dock()
    w.foot_plain()
    w.save('01-row-scope.png')

    w = dock()
    w.foot_two('Checking the way back.', 'Your taskbar stays until it’s safe.', [('Restore', 'control', True)])
    w.save('02-preflight.png')

    w = dock(taskbar=False, caption='!Couldn’t hide it safely. Taskbar stays.', focus='Hide Windows taskbar')
    w.foot_plain()
    w.save('03-watcher-failure.png')

    w = dock()
    w.foot_two('Keep this desktop?', 'Windows returns in 15 seconds.',
               [('Keep', 'lamp', False), ('Restore', 'control', True)])
    w.save('04-trial-15.png')

    w = dock()
    w.foot_two('Keep this desktop?', 'Windows returns in 1 second.',
               [('Keep', 'lamp', False), ('Restore', 'control', True)])
    w.save('05-trial-1.png')

    w = dock(focus='Hide Windows taskbar')
    w.foot_plain('Desktop kept.', strong=True)
    w.save('06-kept.png')

    w = dock(taskbar=False, focus='Hide Windows taskbar')
    w.foot_plain('Taskbar is back.', strong=True)
    w.save('07-restored.png')

    w = dock(taskbar=False, focus='Hide Windows taskbar')
    w.foot_plain('Time ran out. Taskbar is back.', strong=True)
    w.save('08-timed-out.png')

    w = dock(taskbar=False)
    w.foot_plain('Display changed. Taskbar is back.', strong=True)
    w.save('09-interrupted.png')

    w = dock(LIGHT)
    w.foot_two('Keep this desktop?', 'Windows returns in 12 seconds.',
               [('Keep', 'lamp', False), ('Restore', 'control', True)])
    w.save('10-trial-light.png')

    # narrow window, Windows text size 150 %: the footer stacks and grows to 104
    w = Win(360, 600, 'Dock', 'Choose what stays close.', LIGHT, ts=1.5, foot=120)
    w.cards((('Windows', (T('Hide Windows taskbar', 'On every display', True),)),))
    w.foot_two('Keep this desktop?', 'Windows returns in 9 seconds.',
               [('Keep', 'lamp', False), ('Restore', 'control', True)], stack=True)
    w.save('11-trial-narrow-large.png')

    w = dock()
    mid = w.foot_two('Keep this desktop?', 'Windows returns in 14 seconds.',
                     [('Keep', 'lamp', False), ('Restore', 'control', True)])
    keep_l = w.right - 84
    rest_l = keep_l - 8 - max(84, w.measure('Restore', 13, 600) + 40)
    w.badge(rest_l + 6, mid - 22, 1)
    w.badge(keep_l + 6, mid - 22, 2)
    w.badge(w.right - 228, 18, 3)
    w.badge(w.left + 4, 502, 4)
    w.save('12-trial-keyboard.png')


def recovery_states():
    w = dock(caption='Back until ROQA shows again.')
    w.foot_two('ROQA is hidden.', 'Your taskbar is back for now.',
               [('Close', 'control', False), ('Show ROQA', 'control', True)])
    w.save('13-reopen-hidden.png')

    w = dock()
    w.foot_two('Taskbar is hidden.', 'Bring it back any time.',
               [('Close', 'control', False), ('Show taskbar', 'control', True)])
    w.save('14-reopen-active.png')

    w = dock(taskbar=False, focus='Hide Windows taskbar')
    w.foot_plain('Taskbar is back.', strong=True)
    w.save('16-reopen-restored.png')

    w = dock(taskbar=False)
    w.foot_two('Back for now.', 'Couldn’t save the change.',
               [('Close', 'control', False), ('Try again', 'control', True)])
    w.save('17-reopen-save-failed.png')

    w = dock()
    w.foot_two('Taskbar still hidden.', 'Quitting ROQA brings it back.',
               [('Close', 'control', False), ('Quit ROQA', 'control', True)])
    w.save('18-reopen-not-shown.png')

    w = dock(LIGHT)
    w.foot_two('Taskbar is hidden.', 'Bring it back any time.',
               [('Close', 'control', False), ('Show taskbar', 'control', True)])
    w.save('19-reopen-light.png')


def offscreen():
    # spec diagram, not product: where an off-screen Settings window lands on relaunch
    w = Win(880, 420, 'Dock', '', CLASSIC, foot=0)
    w.rect((0, -32, 880, 420), 'body')
    w.text(32, 8, 'Relaunch while Settings sits on a disconnected display', 15, 600)
    w.rect((40, 60, 420, 274), 'panel', 12)
    w.text(56, 80, 'Display 1  ·  connected', 12, color='icon', mid=True)
    w.rect((460, 60, 840, 274), 'rail', 12)
    w.text(476, 80, 'Display 2  ·  disconnected', 12, color='caption', mid=True)
    w.rect((520, 120, 780, 250), 'control', 10)
    w.text(536, 140, 'Settings, last seen here', 12, color='caption', mid=True)
    w.rect((100, 104, 360, 234), 'selected', 10)
    w.text(116, 124, 'Settings, moved here', 12, mid=True)
    w.text(116, 146, 'Centred in the work area', 12, color='caption', mid=True)
    w.text(116, 166, 'Same size, clamped to fit', 12, color='caption', mid=True)
    w.line(0, 0, [(512, 185), (372, 185)], 2, 'note')
    w.line(0, 0, [(380, 177), (372, 185), (380, 193)], 2, 'note')
    w.text(40, 300, 'Target: the display under the pointer, else the one ROQA last used,', 12, color='caption')
    w.text(40, 320, 'else the primary. Focus lands on the footer action, never stolen on an', 12, color='caption')
    w.text(40, 340, 'automatic start or update launch.', 12, color='caption')
    w.save('15-reopen-offscreen.png')


# display scope -------------------------------------------------------------------------------
def scope(name, displays, palette=CLASSIC, size=(880, 680), dpi=1, hidden=True, note=None):
    """displays: (number, (x, y, w, h) physical px, scale %, primary, on)."""
    w = Win(*size, 'General', 'Where ROQA shows up.', palette, dpi=dpi)
    spots = w.cards((('Show ROQA', (T('Show the dock', '', True), T('Show the notch', '', True))),))
    y = spots['Show the notch'][1] + 4 + 16
    w.text(w.left, y + 10, 'Displays', 15, 600, mid=True)
    w.text(w.left, y + 30, 'Choose where ROQA appears.', 12, color='caption', mid=True)
    y += 48
    x0 = min(d[1][0] for d in displays)
    y0 = min(d[1][1] for d in displays)
    bw = max(d[1][0] + d[1][2] for d in displays) - x0
    bh = max(d[1][1] + d[1][3] for d in displays) - y0
    avail = w.right - w.left - 32
    s = min(avail / bw, 260 / bh, 0.16)  # map at most 260 tall, never above 0.16 DIP per px
    small = min(min(d[1][2], d[1][3] * 136 / 104) for d in displays) * s
    if small < 136:  # smallest tile under 136 x 104 DIP: words instead of a map
        h = 8 + 56 * len(displays)
        w.rect((w.left, y, w.right, y + h), 'panel', 12)
        for i, (n, r, dpi_, primary, on) in enumerate(displays):
            mid = y + 4 + 28 + 56 * i
            w.text(w.left + 16, mid - 9, f'Display {n}' + (' · Primary' if primary else ''), 13, mid=True)
            where = 'Dock and notch' if on else ('No ROQA. Taskbar hidden.' if hidden else 'No ROQA')
            w.text(w.left + 16, mid + 9, where, 12, color='caption', mid=True)
            w.switch(w.right - 16, mid, on)
        y += h
    else:
        h = 12 + bh * s + 12 + 20 + 12
        w.rect((w.left, y, w.right, y + h), 'panel', 12)
        left = (w.left + w.right - bw * s) / 2
        for n, (rx, ry, rw, rh), pct, primary, on in displays:
            tx, ty = left + (rx - x0) * s, y + 12 + (ry - y0) * s
            tw, th = rw * s, rh * s
            box = (tx + 4, ty + 4, tx + tw - 4, ty + th - 4)
            w.rect(box, 'selected' if on else 'control', 8)
            cx = tx + tw / 2
            if on:  # ROQA's own shapes: notch at the top, dock at the bottom
                w.rect((cx - 14, box[1] + 6, cx + 14, box[1] + 12), 'icon', 3)
                dw = min(tw * 0.42, 84)
                bottom = box[3] - (16 if not hidden else 8)
                w.rect((cx - dw / 2, bottom - 8, cx + dw / 2, bottom), 'icon', 4)
            if not hidden:  # Windows taskbar strip, full width at the bottom
                w.rect((box[0] + 4, box[3] - 10, box[2] - 4, box[3] - 4), 'caption', 3)
            cy = ty + th / 2 - 2
            label = str(n)
            lw = w.measure(label, 22, 600) + (8 + w.measure('Primary', 12) if primary else 0)
            w.text(cx - lw / 2, cy - 20, label, 22, 600, mid=True)
            if primary:
                w.text(cx - lw / 2 + w.measure(label, 22, 600) + 8, cy - 17, 'Primary', 12,
                       color='caption', mid=True)
            w.text(cx, cy, f'{rw:,} × {rh:,} · {pct}%', 12, color='icon' if on else 'caption',
                   mid=True, align='m')
            sw = w.measure('On' if on else 'Off', 12, 600) + 50
            w.text(cx + sw / 2 - 50, cy + 22, 'On' if on else 'Off', 12, 600, align='r', mid=True)
            w.switch(cx + sw / 2, cy + 22, on)
        ly = y + h - 22
        x = w.left + 16
        w.rect((x, ly - 4, x + 24, ly + 4), 'icon', 4)
        w.text(x + 32, ly, 'ROQA', 12, mid=True)
        x += 32 + w.measure('ROQA', 12) + 24
        w.rect((x, ly - 3, x + 24, ly + 3), 'caption', 3)
        w.text(x + 32, ly, 'Windows taskbar' + ('' if not hidden else ' (hidden)'), 12, mid=True)
        y += h
    if note:
        w.text(w.left, y + 18, note, 12, color='ink', mid=True)
    w.rect((0 if w.compact else 184, w.bottom, w.width, w.height), 'rail')  # page scrolls under the footer
    w.foot_plain()
    w.save(name)


def scope_states():
    scope('20-scope-one.png', [(1, (0, 0, 1920, 1080), 100, True, True)])
    scope('21-scope-projector.png', [(1, (0, 0, 1920, 1200), 150, True, True),
                                     (2, (1920, 240, 1280, 720), 100, False, False)],
          note='Off displays lose their taskbar too.')
    scope('22-scope-stacked.png', [(1, (0, 1440, 1920, 1080), 100, True, True),
                                   (2, (-320, 0, 2560, 1440), 125, False, True)])
    scope('23-scope-cramped.png', [(1, (0, 0, 1920, 1200), 150, True, True),
                                   (2, (1920, 240, 1280, 720), 100, False, False)],
          palette=LIGHT, size=(320, 560), dpi=1.25, note='Off displays lose it too.')
    scope('24-scope-paused.png', [(2, (0, 0, 1280, 720), 100, False, False)], hidden=False,
          note='Taskbar back until ROQA has a screen.')
    scope('25-scope-light.png', [(1, (0, 0, 1920, 1200), 150, True, True),
                                 (2, (1920, 240, 1280, 720), 100, False, False)],
          palette=LIGHT, note='Off displays lose their taskbar too.')


def motion():
    w = Win(880, 300, 'Dock', '', CLASSIC, foot=0)
    w.rect((0, -32, 880, 300), 'body')
    w.text(32, 8, 'Motion: normal and fast (x0.6, no overshoot)', 15, 600)
    rows = (('Footer swap (settle)', 260, 156), ('Countdown digits', 0, 0), ('Switch knob (settle)', 260, 156))
    for i, (label, normal, fast) in enumerate(rows):
        y = 64 + 64 * i
        w.text(32, y + 10, label, 13, mid=True)
        if normal:
            w.rect((260, y, 260 + normal * 2, y + 8), 'lamp', 4)
            w.text(260 + normal * 2 + 12, y + 4, f'{normal} ms', 12, color='caption', mid=True)
            w.rect((260, y + 16, 260 + fast * 2, y + 24), 'icon', 4)
            w.text(260 + fast * 2 + 12, y + 20, f'{fast} ms fast', 12, color='caption', mid=True)
        else:
            w.text(260, y + 10, 'Swap once a second, no tween, no ring. Same in fast motion.', 12,
                   color='caption', mid=True)
    w.save('26-motion.png')


if __name__ == '__main__':
    trial_states()
    recovery_states()
    offscreen()
    scope_states()
    motion()

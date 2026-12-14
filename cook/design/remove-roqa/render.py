"""Static mocks for cook/design/remove-roqa.md, on the desktop-safety mock window (spacing system:
rows 44/56, margin 24, text edge 16, card label 20 + 8, footer 56). Never touches the desktop.
Run: python cook/design/remove-roqa/render.py   (needs Pillow and Segoe UI Variable)"""

from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent / 'desktop-safety'))
import render as base  # noqa: E402  the desktop-safety Win (shared primitives only)
from render import CLASSIC, LIGHT  # noqa: E402

LINE = 20  # one review line


class About(base.Win):
    def save(self, name):
        size = round(self.dpi * self.width), round(self.dpi * (self.height + 32))
        self.canvas.resize(size, base.Image.Resampling.LANCZOS).save(HERE / name, optimize=True)

    def card(self, y, label):
        self.text(self.left, y + 10, label, 15, 600, mid=True)
        return y + 28

    def btn_row(self, y, caption, buttons, strong=False):
        """A Kind::Btn row: words on the left, buttons right (rightmost first)."""
        h = 56 * self.ts
        mid = y + h / 2
        self.text(self.left + 16, mid, caption, 13, 600 if strong else 400, mid=True)
        right = self.right - 16
        for label, focus, width in buttons:
            right = self.button(right, mid, label, 'control', focus, width) - 8
        return y + h

    def switch_row(self, y, label, caption, on):
        h = 56 * self.ts
        mid = y + h / 2
        self.text(self.left + 16, mid - 9 * self.ts, label, 13, mid=True)
        self.text(self.left + 16, mid + 9 * self.ts, caption, 12, color='caption', mid=True)
        self.switch(self.right - 16, mid, on)
        return y + h

    def lines(self, y, items):
        """A Kind::Note row: one line per step. Item: (text, mark) mark in '', 'warn', 'cap'."""
        y += 8
        for text, mark in items:
            x, color = self.left + 16, 'ink'
            if mark == 'warn':
                self.warn(x, y + LINE * self.ts / 2 - 8)
                x += 22
            if mark == 'cap':
                color = 'caption'
            self.text(x, y + LINE * self.ts / 2, text, 13 if mark != 'cap' else 12, color=color, mid=True)
            y += LINE * self.ts
        return y + 8


def page(palette=CLASSIC, ts=1.0, width=880, height=680):
    # Scrolled to the bottom of About (the review is revealed the way Import's preview is).
    w = About(width, height, 'About', 'Version, backups and defaults.', palette, ts=ts)
    w.top = 88
    y = w.card(w.top, 'Reset')
    w.rect((w.left, y, w.right, y + 64 * ts), 'panel', 12)
    w.btn_row(y + 4, 'Your pins stay.', [('Reset settings', False, None)])
    return w, y + 64 * ts + 16


def panel(w, y, height):
    w.rect((w.left, y, w.right, y + height), 'panel', 12)
    return y + 4


STEPS = [('Undo Claude Code hooks.', ''), ('Undo Codex hooks.', ''),
         ('Stop starting with Windows.', ''), ('Remove the Start menu shortcut.', ''),
         ('Show the Windows taskbar.', '')]


def review(w, y, delete=False, focus_keep=True, buttons=True):
    rows = STEPS + [('Delete your settings and pins.' if delete else 'Keep your settings and pins.', ''),
                    ('Quit ROQA.', ''), ('Then delete roqa.exe yourself.', 'cap')]
    t = w.ts
    note_h = 16 + LINE * t * len(rows)
    height = 8 + note_h + 56 * t + (56 * t if buttons else 0)
    y = panel(w, w.card(y, 'Remove ROQA'), height)
    y = w.lines(y, rows)
    y = w.switch_row(y, 'Also delete my settings and pins', 'Off keeps them for next time.', delete)
    if buttons:
        keep_w = 84 if w.ts == 1 else None  # grows with text, never clips
        w.btn_row(y, 'Remove ROQA from this PC?',
                  [('Remove', False, keep_w), ('Keep', focus_keep, keep_w)], strong=True)


def states(palette, tag):
    w, y = page(palette)
    y = panel(w, w.card(y, 'Remove ROQA'), 8 + 56)
    w.btn_row(y, 'Puts Windows back as it was.', [('Remove ROQA', False, None)])
    w.foot_plain()
    w.save(f'01-idle-{tag}.png')

    w, y = page(palette)
    review(w, y)
    w.foot_plain()
    w.save(f'02-review-{tag}.png')

    w, y = page(palette)
    review(w, y, delete=True)
    w.foot_plain()
    w.save(f'03-review-delete-{tag}.png')

    w, y = page(palette)
    review(w, y, buttons=False)
    w.foot_plain('Removing ROQA.', strong=True)
    w.save(f'04-working-{tag}.png')

    w, y = page(palette)
    rows = [('Claude Code hooks undone.', ''), ('Couldn’t undo Codex hooks.', 'warn'),
            ('Startup off.', ''), ('Start menu shortcut removed.', ''), ('Taskbar is back.', ''),
            ('Settings and pins kept.', ''), ('ROQA is still running.', 'cap')]
    t = w.ts
    y = panel(w, w.card(y, 'Remove ROQA'), 8 + 16 + LINE * t * len(rows) + 56 * t)
    y = w.lines(y, rows)
    w.btn_row(y, 'Some steps didn’t finish.', [('Quit anyway', False, None), ('Try again', True, None)],
              strong=True)
    w.foot_plain()
    w.save(f'05-failed-{tag}.png')


def large():
    w, y = page(CLASSIC, ts=1.5, height=900)
    review(w, y)
    w.foot_plain()
    w.save('06-review-150.png')

    w, y = page(LIGHT, ts=1.5, height=900)
    review(w, y)
    w.foot_plain()
    w.save('07-review-150-light.png')


def keyboard():
    w, y = page(CLASSIC)
    review(w, y)
    w.foot_plain()
    t = w.ts
    rows = len(STEPS) + 3
    switch_mid = y + 28 + 4 + 16 + LINE * t * rows + 28 * t
    keep_mid = switch_mid + 56 * t
    w.badge(w.right - 16 - 84 - 8 - 42, keep_mid - 26, 1)
    w.badge(w.right - 16 - 42, keep_mid - 26, 2)
    w.badge(w.right - 16 - 22, switch_mid - 26, 3)
    w.save('08-keyboard.png')


if __name__ == '__main__':
    states(CLASSIC, 'classic')
    states(LIGHT, 'light')
    large()
    keyboard()

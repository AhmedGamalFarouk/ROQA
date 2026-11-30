"""Static design mocks only. Run from any directory; never controls the desktop."""

import importlib.util
import sys
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
HELPER = HERE.parent / 'settings-redesign' / 'mock_stills.py'
loader = importlib.util.spec_from_file_location('roqa_settings_mock', HELPER)
base = importlib.util.module_from_spec(loader)
loader.loader.exec_module(base)

# Current settings_window::palette roles, rather than the older helper's Light faces.
CLASSIC = dict(base.CLASSIC, panel='#141414', rail='#141416', control='#3A3A40',
               caption='#DCE1E8', focused='#494950')
LIGHT = dict(base.LIGHT, rail='#E2E5EA', panel='#DBDDE1', control='#C6CAD1',
             caption='#343840', focused='#B8BDC6')


class Mock(base.Still):
    def __init__(self, route, theme, tabs=(), compact=False, footer='Changes apply as you go.'):
        width, height = (360, 600) if compact else (880, 680)
        captions = dict(General='Where ROQA shows up.', Notch='Choose what your notch shows.',
                        About='Version, backups and defaults.')
        super().__init__(width, height, route, captions[route], theme, tabs=tabs)
        self.ink['disabled'] = '#92959D' if theme is LIGHT else '#8B8B94'
        self.ink['on_primary'] = '#FFFFFF' if theme is LIGHT else '#14161A'
        self.ink['field_placeholder'] = theme['caption']
        if compact:
            # Current frame stacks search beneath the category caption.
            self.search(self.left, 86, self.right - self.left)
            if tabs:
                self.rect((self.left, 120, self.right, 166), 'body')
                self.local_tabs(tabs, 126)
                self.top = 164
            else:
                self.top = 126
            self.bottom = height - 82
        else:
            self.search(610, 24, 232)
        self.footer(footer)

    def search(self, x, y, width):
        self.rect((x, y, x + width, y + 32), 'control', 16)
        self.text(x + 14, y + 16, 'Search settings', 12, color='field_placeholder', mid=True)

    def local_tabs(self, tabs, y):
        x = self.left
        for label, active in tabs:
            width = self.measure(label, 13, 600) + 28 + 12 * active
            self.rect((x, y, x + width, y + 32), 'selected' if active else 'rail', 16)
            self.text(x + 14, y + 16, label, 13, 600, mid=True)
            if active:
                self.rect((x + width - 16, y + 13, x + width - 10, y + 19), 'lamp', 3)
            x += width + 6

    def footer(self, text):
        self.rect((0 if self.compact else 184, self.bottom, self.width, self.height), 'rail')
        self.text(self.left, self.bottom + (18 if self.compact else 26), text, 12,
                  color='caption', mid=True)
        self.button(self.right - 84, self.height - 42, 'Close', 84)

    def button(self, x, y, label, width=112, primary=False, focus=False, enabled=True):
        if focus:
            self.rect((x - 2, y - 2, x + width + 2, y + 34), 'ink', 18)
        self.rect((x, y, x + width, y + 32), 'lamp' if primary else 'control', 16)
        self.text(x + width / 2, y + 16, label, 13, 600, mid=True, align='m',
                  color=('disabled' if not enabled else 'on_primary' if primary else 'ink'),
                  max_width=width - 20)

    def panel(self, title, y, height):
        self.text(self.left, y, title, 15, 600)
        self.rect((self.left, y + 28, self.right, y + 28 + height), 'panel', 16)
        return y + 28

    def switch_row(self, y, label, on=True):
        self.text(self.left + 16, y + 21, label, 13, 600, mid=True)
        self.switch(self.right - 16, y + 21, on)

    def picker(self, y, label, value, width=216, focus=False, stacked=False):
        self.text(self.left + 16, y + 21, label, 13, 600, mid=True)
        cy = y + 42 if stacked else y + 5
        x = self.left + 16 if stacked else self.right - 16 - width
        if focus:
            self.rect((x - 2, cy - 2, x + width + 2, cy + 34), 'ink', 18)
        self.rect((x, cy, x + width, cy + 32), 'control', 16)
        self.text(x + 14, cy + 16, value, 13, mid=True, max_width=width - 42)
        self.chevron(x + width - 18, cy + 16)

    def scrollbar(self, thumb_top, thumb_height):
        self.rect((self.right + 4, self.top + 4, self.right + 10, self.bottom - 4), 'track', 3)
        self.rect((self.right + 4, thumb_top, self.right + 10, thumb_top + thumb_height), 'thumb', 3)

    def finish(self, filename):
        size = (self.width, self.height + 32)
        self.canvas.resize(size, Image.Resampling.LANCZOS).save(HERE / filename, optimize=True)


def pages(theme, name):
    tabs = (('Behaviour', False), ('Tabs and tiles', True))
    w = Mock('Notch', theme, tabs=tabs, footer='Shelf moved to 3 of 5.')
    y = w.panel('Tabs', 134, 218)
    for i, label in enumerate(('Media tab', 'Weather tab', 'Prayer tab', 'Timer tab', 'Shelf tab')):
        w.switch_row(y + 4 + i * 42, label)
    y = w.panel('Page order', 400, 190)
    w.text(w.left + 16, y + 14, 'Media · Weather · Shelf · Prayer · Timer', 12, color='caption')
    w.picker(y + 36, 'Page to move', 'Shelf (3 of 5)')
    w.text(w.left + 16, y + 100, 'Toward the first page', 13, 600, mid=True)
    w.button(w.right - 128, y + 84, 'Move earlier', focus=True)
    w.text(w.left + 16, y + 142, 'Toward the last page', 13, 600, mid=True)
    w.button(w.right - 128, y + 126, 'Move later')
    w.scrollbar(134, 258)
    w.finish(f'pages-{name}.png')


def compact():
    w = Mock('Notch', LIGHT, tabs=(('Behaviour', False), ('Tabs and tiles', True)), compact=True,
             footer='Shelf moved to 3 of 5.')
    # Scrolled deliberately to the Page order group; visibility group remains above.
    y = w.panel('Page order', 174, 286)
    w.text(w.left + 16, y + 14, 'Media · Weather · Shelf', 12, color='caption')
    w.text(w.left + 16, y + 32, 'Prayer · Timer', 12, color='caption')
    w.picker(y + 50, 'Page to move', 'Shelf (3 of 5)', width=w.right - w.left - 32,
             focus=True, stacked=True)
    w.text(w.left + 16, y + 140, 'Toward the first page', 13, 600)
    w.button(w.left + 16, y + 164, 'Move earlier', width=w.right - w.left - 32)
    w.text(w.left + 16, y + 212, 'Toward the last page', 13, 600)
    w.button(w.left + 16, y + 236, 'Move later', width=w.right - w.left - 32)
    w.scrollbar(238, 174)
    w.finish('pages-compact-light.png')


def preview(theme, name):
    w = Mock('About', theme, footer='Preview only. Nothing changed.')
    frame = w.canvas.copy()
    y = w.panel('Settings and pins', 90, 760)
    x, r = w.left + 16, w.right - 16
    w.text(x, y + 14, 'Review backup', 15, 600)
    w.text(r, y + 16, '3 settings · 3 pins · 1 folder', 12, color='caption', align='r')
    w.text(x, y + 42, 'ROQA-2026-11-30-093015.roqa-backup', 12, 600)
    w.text(x, y + 60, r'C:\Users\Ahmed\Documents\ROQA-2026-11-30-093015.roqa-backup', 12,
           color='caption', max_width=r - x)
    changes = (
        ('Theme', 'Now: Classic', 'Backup: Light'),
        ('Open the notch', 'Now: By hovering', 'Backup: By a click'),
        ('Page order', 'Now: Media · Weather · Prayer · Timer · Shelf',
         'Backup: Media · Weather · Shelf · Prayer · Timer'),
    )
    for i, (label, before, after) in enumerate(changes):
        top = y + 92 + i * 56
        w.text(x, top, label, 13, 600)
        w.text(x + 178, top, before, 12, color='caption', max_width=r - x - 178)
        w.text(x + 178, top + 19, after, 12, max_width=r - x - 178)
    w.text(x, y + 267, 'Pins: replace 2 with 3.', 13, 600)
    w.text(x + 178, y + 267, 'File Explorer · Work (folder)', 12)
    w.text(x + 178, y + 285, 'Work: Windows Terminal · Visual Studio Code', 12,
           max_width=r - x - 178)
    w.text(x + 178, y + 303, 'Removed: Notepad · Calculator', 12, color='caption')
    w.text(x, y + 329, 'Hidden apps: none.', 12)
    w.text(x, y + 359, 'Pin details', 13, 600)
    w.text(x, y + 386, 'File Explorer', 13, 600)
    w.text(x + 178, y + 386, r'C:\Windows\explorer.exe', 12)
    w.text(x, y + 422, 'Work (folder)', 13, 600)
    w.text(x + 178, y + 422, 'Windows Terminal', 12, 600)
    w.text(x + 178, y + 441, 'Microsoft.WindowsTerminal_8wekyb3d8bbwe!App', 12,
           color='caption', max_width=r - x - 178)
    w.text(x + 178, y + 477, 'Visual Studio Code', 12, 600)
    clip = w.pt(0, w.bottom)[1]
    w.canvas.paste(frame.crop((0, clip, w.canvas.width, w.canvas.height)), (0, clip))
    w.scrollbar(139, 226)
    w.finish(f'preview-{name}.png')


def preview_details(theme, name):
    w = Mock('About', theme, footer='Preview only. Nothing changed.')
    # Same expanded preview, scrolled past the setting diffs into pin details.
    y = w.panel('Settings and pins', 90, 498)
    x, r = w.left + 16, w.right - 16
    w.text(x, y + 14, 'Pins: replace 2 with 3.', 15, 600)
    w.text(x, y + 44, 'File Explorer', 13, 600)
    w.text(x + 178, y + 44, r'C:\Windows\explorer.exe', 12)
    w.text(x, y + 80, 'Work (folder)', 13, 600)
    w.text(x + 178, y + 80, 'Windows Terminal', 12, 600)
    w.text(x + 178, y + 99, 'Microsoft.WindowsTerminal_8wekyb3d8bbwe!App', 12,
           color='caption', max_width=r - x - 178)
    w.text(x + 178, y + 125, 'Visual Studio Code', 12, 600)
    w.text(x + 178, y + 144, r'C:\Users\Ahmed\AppData\Local\Programs' + '\\', 12,
           color='caption', max_width=r - x - 178)
    w.text(x + 178, y + 162, r'Microsoft VS Code\Code.exe', 12, color='caption')
    w.text(x, y + 194, 'Removed', 13, 600)
    w.text(x + 178, y + 194, r'Notepad: C:\Windows\notepad.exe', 12)
    w.text(x + 178, y + 213, 'Calculator:', 12)
    w.text(x + 178, y + 231, 'Microsoft.WindowsCalculator_8wekyb3d8bbwe!App', 12,
           color='caption', max_width=r - x - 178)
    w.text(x, y + 265, 'Hidden apps: none.', 12)
    w.text(x, y + 301, 'Your display choices stay.', 12, color='caption')
    w.text(x, y + 319, 'Startup and diagnostics stay.', 12, color='caption')
    w.text(x, y + 337, 'Tool permissions stay.', 12, color='caption')
    w.text(x, y + 373, 'Undo lasts until ROQA quits.', 12, color='caption')
    w.button(r - 258, y + 450, 'Cancel', 112, focus=True)
    w.button(r - 138, y + 450, 'Import backup', 138, primary=True)
    w.scrollbar(378, 226)
    w.finish(f'preview-details-{name}.png')


def undo(theme, name):
    w = Mock('About', theme, footer='Settings and pins imported.')
    y = w.panel('ROQA', 90, 50)
    w.text(w.left + 16, y + 25, 'ROQA · Version and commit', 13, 600, mid=True)
    y = w.panel('Settings and pins', 192, 252)
    x, r = w.left + 16, w.right - 16
    w.text(x, y + 14, 'Backup imported', 15, 600)
    w.text(x, y + 44, '3 settings · 3 pins · 1 folder', 12, color='caption')
    w.text(x, y + 72, 'Undo lasts until ROQA quits.', 12)
    w.text(x, y + 92, 'Later edits stay.', 12, color='caption')
    w.button(x, y + 122, 'Undo import', 122, focus=True)
    w.button(x + 130, y + 122, 'Keep changes', 132)
    w.text(x, y + 176, 'Undo or keep this import first.', 12, color='caption')
    w.text(x, y + 218, 'Save a backup', 13, 600, mid=True)
    w.button(r - 112, y + 202, 'Export file')
    y = w.panel('Diagnostics', 516, 70)
    w.text(w.left + 16, y + 28, 'Report file', 13, 600, mid=True)
    w.rect((w.right - 276, y + 12, w.right - 16, y + 44), 'control', 16)
    w.text(w.right - 260, y + 28, 'Leave empty to turn off', 12, color='caption', mid=True)
    w.scrollbar(90, 326)
    w.finish(f'undo-{name}.png')


def display_map(w, y):
    x = w.left + 16
    # Simple offset geometry, matching the existing Displays map contract.
    for left, top, width, height, num, primary, meta in (
        (x + 8, y + 42, 246, 138, '1', True, '1,920 × 1,080 · 100%'),
        (x + 262, y + 23, 288, 157, '2', False, '2,560 × 1,440 · 125%'),
    ):
        w.rect((left, top, left + width, top + height), 'control', 8)
        w.text(left + width / 2, top + 20, num, 26, 600, align='m')
        if primary:
            w.text(left + width / 2 + 25, top + 25, 'Primary', 12, color='caption')
        w.text(left + width / 2, top + 63, meta, 12, color='caption', align='m')
        w.text(left + width / 2 - 29, top + 105, 'On', 12, 600, mid=True, align='r')
        w.switch(left + width / 2 + 25, top + 105, True)


def guide(theme, name, step):
    w = Mock('General', theme)
    h = 132 if step == 1 else 174
    y = w.panel('Get started', 90, h)
    x, r = w.left + 16, w.right - 16
    title = ('Choose your displays', 'Open your notch', 'Try your Shelf')[step - 1]
    lines = (
        ('Choose where ROQA appears.', 'Use Displays below.'),
        ('Rest your pointer on the top capsule.', "Use the top edge when it's hidden."),
        ('Drag a file onto the notch.', 'Its reference waits on your Shelf.'),
    )[step - 1]
    w.text(x, y + 14, title, 15, 600)
    w.text(r, y + 16, f'Step {step} of 3', 12, color='caption', align='r')
    for i, line in enumerate(lines):
        w.text(x, y + 44 + 18 * i, line, 12, color='caption')
    if step > 1:
        w.button(x, y + 88, 'Show notch' if step == 2 else 'Open Shelf', 112)
    nav = y + h - 44
    w.button(x, nav, 'Skip', 84, focus=step == 1)
    if step > 1:
        w.button(r - 174, nav, 'Back', 84)
    w.button(r - 84, nav, 'Done' if step == 3 else 'Next', 84, primary=True)
    y = w.panel('Show ROQA', y + h + 22, 92)
    w.switch_row(y + 4, 'Show the dock')
    w.switch_row(y + 46, 'Show the notch')
    group_y = y + 92 + 22
    # Map is part of the existing page; preserve the footer clipping when only its top fits.
    previous = w.canvas.copy()
    w.text(w.left, group_y, 'Displays', 15, 600)
    w.text(w.left, group_y + 26, 'Choose where ROQA appears.', 12, color='caption')
    w.rect((w.left, group_y + 50, w.right, group_y + 254), 'panel', 16)
    display_map(w, group_y + 50)
    clip = w.pt(0, w.bottom)[1]
    w.canvas.paste(previous.crop((0, clip, w.canvas.width, w.canvas.height)), (0, clip))
    w.scrollbar(90, 272)
    w.finish(f'guide-{("displays", "notch", "shelf")[step - 1]}-{name}.png')


def review_sheet():
    prefix = str(HERE).replace('\\', '/')
    views = [('pages', 'Page order'), ('preview', 'Import preview'),
             ('preview-details', 'Import: pin details'), ('undo', 'Undo import'),
             ('guide-displays', 'Guide: displays'), ('guide-notch', 'Guide: notch'),
             ('guide-shelf', 'Guide: Shelf')]
    options = ''.join(f'<option value="{key}">{label}</option>' for key, label in views)
    html = f'''<!doctype html>
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>ROQA first batch design mocks</title>
<style>
* {{ box-sizing:border-box }}
html,body {{ margin:0 }}
body {{ color:var(--foreground,CanvasText); font:14px/1.45 var(--font-sans,'Segoe UI',sans-serif) }}
.controls {{ display:flex; flex-wrap:wrap; gap:8px; margin:0 0 12px }}
label {{ display:flex; gap:6px; align-items:center }}
select {{ font:inherit; color:var(--secondary-foreground,CanvasText); background:var(--secondary,ButtonFace);
 border:0; border-radius:16px; padding:8px 12px; max-width:100% }}
p {{ margin:0 0 12px; color:inherit }}
img {{ display:block; width:100%; height:auto; border-radius:var(--radius,12px) }}
:focus-visible {{ outline:2px solid var(--ring,CanvasText); outline-offset:3px }}
</style>
<div class="controls"><label>View <select id="view">{options}</select></label>
<label>Theme <select id="theme"><option value="classic">Classic</option><option value="light">Light</option></select></label>
<label><input type="checkbox" id="compact"> Compact page order</label></div>
<p>Static design mocks. Illustrative backup data. Existing Settings controls and palette.</p>
<img id="still" alt="ROQA Settings page order, Classic" src="{prefix}/pages-classic.png">
<script>
const files = {{}};
'''
    # Every image appears as a real absolute src for the preview tool's local-image inliner.
    for key, label in views:
        for theme in ('classic', 'light'):
            html += f'files["{key}-{theme}"] = "{prefix}/{key}-{theme}.png";\n'
    html += f'files["pages-compact-light"] = "{prefix}/pages-compact-light.png";\n'
    html += '''
const view=document.getElementById('view'), theme=document.getElementById('theme'),
compact=document.getElementById('compact'), still=document.getElementById('still');
function update() {
 const key=compact.checked?'pages-compact-light':view.value+'-'+theme.value;
 still.src=document.querySelector('[data-key="'+key+'"]').src;
 still.alt='ROQA Settings '+(compact.checked?'compact page order, Light':view.selectedOptions[0].text+', '+theme.selectedOptions[0].text);
}
[view,theme,compact].forEach(control=>control.addEventListener('change',update));
</script>
<div hidden>
'''
    for key, _ in views:
        for theme in ('classic', 'light'):
            html += f'<img data-key="{key}-{theme}" src="{prefix}/{key}-{theme}.png" alt="">\n'
    html += f'<img data-key="pages-compact-light" src="{prefix}/pages-compact-light.png" alt="">\n'
    html += '</div></html>\n'
    (HERE / 'index.html').write_text(html, encoding='utf-8')


def main():
    for theme, name in ((CLASSIC, 'classic'), (LIGHT, 'light')):
        pages(theme, name)
        preview(theme, name)
        preview_details(theme, name)
        undo(theme, name)
        for step in (1, 2, 3):
            guide(theme, name, step)
    compact()
    review_sheet()
    print(f'Wrote 15 PNG mock stills and index.html to {HERE}')


if __name__ == '__main__':
    main()

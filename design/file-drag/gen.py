"""Draws the picture for dragging files: python -I gen.py. The tools are design/ease's and the kit is design/one-place's,
with kit.js here added to it."""
import importlib.util, os, shutil, sys
sys.dont_write_bytecode = True
here = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location('place', os.path.join(here, '..', 'one-place', 'gen.py'))
place = importlib.util.module_from_spec(spec); spec.loader.exec_module(place)
ease, page, cell = place.ease, place.page, place.cell
work = os.path.join(here, '..', '..', 'artifacts', 'file-drag', 'pictures')
os.makedirs(work, exist_ok=True)
read = lambda *path: open(os.path.join(here, *path), encoding='utf-8').read()
for name, text in (('kit.js', read('..', 'one-place', 'kit.js') + read('kit.js')), ('base.css', read('..', 'one-place', 'base.css'))):
    open(os.path.join(work, name), 'w', encoding='utf-8').write(text)
art = ease.icons()  # read before `here` moves
ease.icons = lambda: art
ease.here = ease.work = work
dock = [cell('An app', 'overApp()', 'Works now. New: the words'), cell('A program or a folder, between apps', 'between()', 'Works now. New: the words'),
    cell('A pinned folder', 'overFolder()', 'New. Hold Ctrl to copy instead'), cell('A group of apps', 'overGroup()', 'New: rest on it and it opens'),
    cell('Drives and Recycle Bin', 'overPlaces()', 'New: rest on it and it opens'), cell('Anywhere else', 'nowhere()', 'Works now: the pointer says no')]
notch = [cell('A file over the notch', "open(184,'Shelf',takes(0))", 'Drop it anywhere to keep it, as now'), cell('Share', "open(184,'Shelf',takes(1))", 'New: opens Windows\u2019 share list at once'),
    cell('A picture or a link from a browser', "open(228,'Shelf',kept)", 'New: today only files are taken')]
grid = lambda cells: f"<div class=g style='grid-template-columns:repeat(3,1fr)'>{''.join(cells)}</div>"
ease.SHEETS['file-drag'] = ("<h1>Dragging a file</h1><h2>What each place does with it. Windows writes the words beside the file.</h2><h3>On the dock</h3>"
    + grid(dock) + "<h3>On the notch</h3>" + grid(notch), 1360)
print(ease.shot('file-drag'))
shutil.move(os.path.join(work, 'file-drag.png'), os.path.join(here, 'file-drag.png'))

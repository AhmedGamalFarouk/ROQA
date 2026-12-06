"""Synthetic design stills only. No desktop capture or production changes."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

OUT = Path(__file__).parent / 'sohrus-supplement'
OUT.mkdir(exist_ok=True)
S = 2
BG = '#24262B'
MUTED = '#CBD0D8'
FONT = 'C:/Windows/Fonts/SegUIVar.ttf'
THEMES = {
    'Classic': ('#000000', '#141416', '#FFFFFF', '#B7B7BE', '#FFB454'),
    'Light': ('#ECEEF2', '#DDE0E6', '#14161A', '#494D55', '#9A5200'),
}

def font(size, bold=False):
    f = ImageFont.truetype(FONT, round(size*S))
    try:
        f.set_variation_by_axes([600 if bold else 400])
    except OSError:
        pass
    return f

def board(w, h, title, caption):
    im = Image.new('RGB', (w*S, h*S), BG)
    d = ImageDraw.Draw(im)
    text(d, 24, 18, title, 22, '#FFFFFF', True)
    text(d, 24, 52, caption, 12, MUTED)
    return im, d

def text(d, x, y, value, size=12, fill='#FFFFFF', bold=False):
    d.text((x*S, y*S), value, font=font(size, bold), fill=fill)

def rect(d, x, y, w, h, fill, r=None):
    d.rounded_rectangle((x*S, y*S, (x+w)*S, (y+h)*S), radius=(min(w,h)/2 if r is None else r)*S, fill=fill)

def line(d, points, fill, width=1.75):
    xy = [(int(x*S), int(y*S)) for x,y in points]
    d.line(xy, fill=fill, width=round(width*S), joint='curve')
    for x,y in [xy[0],xy[-1]]:
        d.ellipse((x-width*S/2,y-width*S/2,x+width*S/2,y+width*S/2),fill=fill)

def eyes(d, x, y, accent):
    rect(d,x,y,9.5,18,accent)
    rect(d,x+25,y,9.5,18,accent)

def shell(d,x,y,w,h,body):
    # Top attachment and concave flares, never a floating card.
    rect(d,x,y,w,h,body,40 if h>80 else h/2)
    d.rectangle((x*S,y*S,(x+w)*S,(y+min(h/2,32))*S),fill=body)
    r=10
    for fx,side in [(x-r,-1),(x+w,1)]:
        d.rectangle((fx*S,y*S,(fx+r)*S,(y+r)*S),fill=body)
        box=((fx-r if side<0 else fx)*S,y*S,(fx+r if side<0 else fx+2*r)*S,(y+2*r)*S)
        d.ellipse(box,fill=BG)

def button(d,x,y,w,label,pal,primary=False):
    body,tile,ink,dim,accent=pal
    rect(d,x,y,w,28,accent if primary else tile)
    color=('#14161A' if accent=='#FFB454' else '#FFFFFF') if primary else ink
    tw=d.textlength(label,font=font(12,True))/S
    text(d,x+(w-tw)/2,y+5,label,12,color,True)

def switch(d,x,y,on,pal):
    _,tile,ink,_,accent=pal
    rect(d,x,y,36,20,accent if on else '#3A3A40' if pal==THEMES['Classic'] else '#C6CAD1')
    rect(d,x+(19 if on else 3),y+3,14,14,'#14161A' if on and accent=='#FFB454' else '#FFFFFF' if on else ink)

def save(im,name):
    im.save(OUT/name)

def media():
    im,d=board(832,550,'Lyrics stay inside Media','Synthetic content. Proposed layout, data source deferred.')
    for i,(name,pal) in enumerate(THEMES.items()):
        x=34+i*398;y=110;body,tile,ink,dim,accent=pal
        text(d,x,y-26,name,13,MUTED,True)
        shell(d,x,y,360,166,body)
        rect(d,x+24,y+18,52,52,tile,14)
        # Neutral cover placeholder, with outline note.
        line(d,[(x+45,y+53),(x+45,y+33),(x+58,y+29),(x+58,y+49)],dim)
        text(d,x+90,y+20,'Quiet room',15,ink,True)
        text(d,x+90,y+43,'Synthetic artist',12,dim)
        eyes(d,x+294,y+22,accent)
        rect(d,x+24,y+75,312,3,tile)
        rect(d,x+24,y+75,124,3,accent)
        button(d,x+146,y+84,48,'',pal,True)
        line(d,[(x+165,y+92),(x+165,y+104)],body)
        line(d,[(x+175,y+92),(x+175,y+104)],body)
        line(d,[(x+123,y+92),(x+115,y+98),(x+123,y+104)],ink)
        line(d,[(x+209,y+92),(x+217,y+98),(x+209,y+104)],ink)
        text(d,x+24,y+126,'Stay a little longer with me',12,ink)
        text(d,x,y+188,'One line, 312 DIP wide',12,MUTED)
        text(d,x,y+212,'260 ms slide, 8 DIP upward',12,MUTED)
        text(d,x,y+236,'Paused: line stays still',12,MUTED)
        rect(d,x,y+280,360,76,tile,16)
        text(d,x+16,y+292,'Synced lyrics',13,ink,True)
        text(d,x+16,y+317,'Off until a source is ready.',12,dim)
        switch(d,x+308,y+297,False,pal)
    save(im,'lyrics.png')

def grace():
    im,d=board(840,430,'Time to dismiss a notice','Grace begins on arrival, not pointer entry.')
    pal=THEMES['Classic'];body,tile,ink,dim,accent=pal
    for i,(label,detail) in enumerate([('Notice arrives','Hover stays compact for 1.8 s'),('After grace','Your chosen hover wait applies')]):
        x=62+i*400;y=130
        text(d,x-12,y-33,label,15,'#FFFFFF',True)
        shell(d,x,y,296,64,body)
        text(d,x+92,y+6,'9:41',13,ink,True)
        eyes(d,x+166,y+6,accent)
        rect(d,x+16,y+34,264,24,tile)
        # Bell, 12 DIP authored outline.
        line(d,[(x+27,y+49),(x+29,y+46),(x+29,y+41),(x+33,y+39),(x+37,y+41),(x+37,y+46),(x+39,y+49),(x+27,y+49)],ink)
        text(d,x+47,y+38,'Your file is ready.',12,ink)
        text(d,x-12,y+84,detail,12,MUTED)
        text(d,x-12,y+108,'Click notice to dismiss',12,MUTED)
    text(d,50,306,'No notice: no added wait',15,'#FFFFFF',True)
    text(d,50,337,'Hover wait None remains instant.',12,MUTED)
    text(d,450,306,'Explicit opening still works',15,'#FFFFFF',True)
    text(d,450,337,'Notice row never becomes an opener.',12,MUTED)
    save(im,'notice-grace.png')

def stats():
    im,d=board(840,414,'System readings without background work','Snapshot alternative. Always-on live capsule: skip.')
    for i,(name,pal) in enumerate(THEMES.items()):
        x=34+i*398;y=122;body,tile,ink,dim,accent=pal
        text(d,x,y-28,name,13,MUTED,True)
        shell(d,x,y,360,166,body)
        eyes(d,x+24,y+18,accent)
        text(d,x+80,y+18,'System snapshot',15,ink,True)
        rect(d,x+24,y+54,312,32,tile)
        text(d,x+36,y+61,'Processor 18%   Memory 42%',12,ink)
        text(d,x+24,y+99,'Down 2.4 MB/s',12,dim)
        text(d,x+24,y+119,'Up 0.3 MB/s',12,dim)
        button(d,x+252,y+94,84,'Refresh',pal)
        text(d,x,y+184,'Values are illustrative snapshots.',12,MUTED)
        text(d,x,y+207,'No automatic refresh or graph.',12,MUTED)
        text(d,x,y+230,'No work while hidden or off.',12,MUTED)
    save(im,'system-snapshot.png')

def updates():
    im,d=board(840,490,'An update is your choice','Conditional future flow. No installer exists today.')
    for i,(name,pal) in enumerate(THEMES.items()):
        x=34+i*398;y=112;body,tile,ink,dim,accent=pal
        text(d,x,y-27,name,13,MUTED,True)
        rect(d,x,y,360,244,body,16)
        text(d,x+16,y+15,'About',15,ink,True)
        text(d,x+16,y+49,'An update is ready.',15,ink,True)
        text(d,x+16,y+76,'Version shown after a verified check.',12,dim)
        button(d,x+16,y+105,84,'Later',pal)
        button(d,x+112,y+105,120,'Download',pal,True)
        text(d,x+16,y+153,'Check for updates',13,ink,True)
        text(d,x+16,y+179,'Checks GitHub once when ROQA starts.',12,dim)
        switch(d,x+308,y+151,True,pal)
        text(d,x+16,y+207,'Off stops checks and cancels downloads.',12,dim)
        text(d,x,y+270,'Default off; enabled state shown.',12,MUTED)
        text(d,x,y+294,'Verified download: Install update',12,MUTED)
        text(d,x,y+318,"Couldn't verify. Nothing was installed.",12,MUTED)
    save(im,'updates.png')

def contrast():
    im,d=board(840,422,'Readable text in every theme','Contrast correction changes ink, never accent hue.')
    for i,(name,pal) in enumerate(THEMES.items()):
        x=34+i*398;y=112;body,tile,ink,dim,accent=pal
        text(d,x,y-26,name,13,MUTED,True)
        rect(d,x,y,360,178,body,16)
        text(d,x+16,y+15,'Appearance',15,ink,True)
        rect(d,x+16,y+50,328,42,tile,16)
        text(d,x+30,y+63,'Your next reminder',12,dim)
        text(d,x+16,y+112,'Improve text contrast',13,ink,True)
        text(d,x+16,y+139,'Keeps small text easy to read.',12,dim)
        switch(d,x+308,y+110,True,pal)
        text(d,x,y+201,'Enabled text: at least 4.5:1',12,MUTED)
        text(d,x,y+224,'Native high contrast keeps its colors.',12,MUTED)
    save(im,'contrast.png')

if __name__ == '__main__':
    for make in [media,grace,stats,updates,contrast]:
        make()
    imgs=['lyrics.png','notice-grace.png','system-snapshot.png','updates.png','contrast.png']
    html='<!doctype html><html><head><meta charset="utf-8"><style>html,body{margin:0;background:transparent;color:var(--foreground);font-family:var(--font-sans)}img{display:block;width:100%;height:auto;margin:0 0 16px;border-radius:var(--radius)}</style></head><body>'
    html+=''.join('<img alt="'+f.removesuffix('.png').replace('-',' ')+' design still" src="'+(OUT/f).resolve().as_posix()+'">' for f in imgs)
    (OUT/'index.html').write_text(html+'</body></html>',encoding='utf-8')
    print('Wrote five PNG stills and index.html')

"""Design references only. Synthetic values; no application or capture code."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, PngImagePlugin
import calendar

OUT = Path(__file__).parent
S = 2
THEMES = {
    'Classic': ('#000000', '#26262A', '#3A3A40', '#FFFFFF', '#9A9AA3', '#FFB454', '#14161A'),
    'Light': ('#ECEEF2', '#C6CAD1', '#A9AFB8', '#14161A', '#454B54', '#9A5200', '#FFFFFF'),
    'Midnight': ('#0B1020', '#283254', '#3D4768', '#E8EEFF', '#BCC5D9', '#FFB454', '#14161A'),
}

class Canvas:
    def __init__(self, w, h, title, subtitle):
        self.im = Image.new('RGB', (w*S, h*S), '#686A70')
        self.d = ImageDraw.Draw(self.im)
        self.text(30, 22, title, 24, '#FFFFFF', True)
        self.text(30, 58, subtitle, 12, '#ECEEF2')
    def rect(self, x,y,w,h,r,c):
        self.d.rounded_rectangle((x*S,y*S,(x+w)*S,(y+h)*S), radius=r*S, fill=c)
    def text(self,x,y,s,size=12,c='#FFFFFF',bold=False,anchor=None):
        font = ImageFont.truetype('C:/Windows/Fonts/segoeuib.ttf' if bold else 'C:/Windows/Fonts/segoeui.ttf', round(size*S))
        self.d.text((x*S,y*S),s,font=font,fill=c,anchor=anchor)
    def line(self,pts,c,w=1.75):
        pts=[(round(x*S),round(y*S)) for x,y in pts]
        self.d.line(pts,fill=c,width=round(w*S),joint='curve')
        r=w*S/2
        for x,y in (pts[0],pts[-1]): self.d.ellipse((x-r,y-r,x+r,y+r),fill=c)
    def circle(self,x,y,r,c):
        self.d.ellipse(((x-r)*S,(y-r)*S,(x+r)*S,(y+r)*S),fill=c)
    def save(self,name):
        info=PngImagePlugin.PngInfo()
        info.add_text('Description','ROQA widget design mock. Synthetic values. Geometry drawn by draw_mocks.py; installed Segoe UI font. Not a live capture.')
        self.im.save(OUT/name,pnginfo=info)

def icon(c,x,y,kind,ink):
    # All icons use a 20-DIP box, neutral single strokes and round ends.
    if kind=='weather':
        c.line([(x+3,y+13),(x+3,y+10),(x+6,y+8),(x+9,y+9),(x+12,y+6),(x+16,y+8),(x+17,y+13),(x+3,y+13)],ink)
        c.line([(x+5,y+4),(x+5,y+2)],ink)
    elif kind=='prayer':
        c.line([(x+2,y+15),(x+18,y+15)],ink)
        c.line([(x+4,y+12),(x+5,y+8),(x+10,y+5),(x+15,y+8),(x+16,y+12)],ink)
        c.line([(x+10,y+3),(x+10,y+1)],ink)
    elif kind=='calendar':
        c.line([(x+3,y+5),(x+17,y+5),(x+17,y+17),(x+3,y+17),(x+3,y+5)],ink)
        c.line([(x+3,y+9),(x+17,y+9)],ink)
        c.line([(x+6,y+2),(x+6,y+6)],ink); c.line([(x+14,y+2),(x+14,y+6)],ink)
    elif kind=='water':
        c.line([(x+10,y+2),(x+4,y+10),(x+4,y+14),(x+7,y+17),(x+13,y+17),(x+16,y+14),(x+16,y+10),(x+10,y+2)],ink)
    elif kind=='timer':
        c.d.ellipse(((x+3)*S,(y+5)*S,(x+17)*S,(y+19)*S),outline=ink,width=round(1.75*S))
        c.line([(x+7,y+2),(x+13,y+2)],ink); c.line([(x+10,y+8),(x+10,y+12),(x+13,y+14)],ink)
    else:
        c.line([(x+3,y+4),(x+17,y+4),(x+17,y+16),(x+3,y+16),(x+3,y+4)],ink)
        c.line([(x+5,y+12),(x+8,y+12),(x+10,y+8),(x+12,y+14),(x+15,y+10)],ink)

def panel(c,x,y,w,h,title,theme='Classic',eyes=False):
    p=THEMES[theme]; b,t,tr,ink,mut,a,ai=p
    c.rect(x+2,y+5,w,h,40,'#55575D')
    c.rect(x,y,w,h,40,b)
    if eyes:
        # Top attachment and concave flare represented by geometric cutouts.
        c.rect(x,y,w,40,0,b)
        c.rect(x-14,y,14,14,0,b); c.rect(x+w,y,14,14,0,b)
        c.circle(x-14,y+14,14,'#686A70'); c.circle(x+w+14,y+14,14,'#686A70')
        c.rect(x+w/2-10,y+12,5,10,2.5,a); c.rect(x+w/2+5,y+12,5,10,2.5,a)
    c.text(x+26,y+(10 if eyes else 16),title,13 if eyes else 15,ink,True)
    return p

def button(c,x,y,w,label,p,primary=False,disabled=False):
    b,t,tr,ink,mut,a,ai=p
    c.rect(x,y,w,32,16,a if primary else t)
    c.text(x+w/2,y+16,label,12,mut if disabled else ai if primary else ink,True,anchor='mm')

def bar(c,x,y,w,h,p,value):
    c.rect(x,y,w,h,h/2,p[2])
    if value is not None and value>0: c.rect(x,y,max(h,w*min(value,1)),h,h/2,p[5])

def chip(c,x,y,kind,value,w):
    c.rect(x,y-5,w,46,23,'#000000')
    icon(c,x+9,y+8,kind,'#DCE1E8')
    if value: c.text(x+34,y+10,value,13)

def popup(c,x,y,kind,theme='Classic',paused=False,missing=False,goal=False):
    h={'weather':176,'prayer':240,'calendar':288,'water':188,'system':248,'timer':188}[kind]
    p=panel(c,x,y,304,h,kind.capitalize(),theme)
    b,t,tr,ink,mut,a,ai=p
    if kind=='weather':
        c.text(x+26,y+43,'29°',28,ink,True)
        c.text(x+108,y+54,'Partly cloudy',12,ink)
        c.text(x+108,y+74,'31° / 24°',10.5,mut)
        c.rect(x+26,y+98,252,52,14,t)
        for i,(time,temp) in enumerate([('15:00','29°'),('16:00','28°'),('17:00','27°')]):
            cx=x+68+i*84
            c.text(cx,y+103,time,10.5,mut,anchor='mt')
            icon(c,cx-8,y+119,'weather',ink)
            c.text(cx+21,y+125,temp,12,ink,anchor='mm')
    elif kind=='prayer':
        c.text(x+26,y+48,'Maghrib',24,ink,True)
        c.text(x+278,y+58,'12 min',12,mut,anchor='rt')
        for i,(n,v) in enumerate([('Fajr','05:03'),('Dhuhr','11:45'),('Asr','14:35'),('Maghrib','16:57'),('Isha','18:19')]):
            yy=y+88+i*26
            if i==3:
                c.rect(x+26,yy,252,24,12,t); c.rect(x+30,yy+6,3,12,1.5,a)
            c.text(x+40,yy+4,n,12,ink if i==3 else mut)
            c.text(x+266,yy+4,v,12,ink,anchor='rt')
    elif kind=='calendar':
        # Header is the month, not an additional widget title.
        c.rect(x+24,y+12,258,29,0,b); c.text(x+26,y+16,'December 2026',15,ink,True)
        for i,n in enumerate(['Mo','Tu','We','Th','Fr','Sa','Su']): c.text(x+44+36*i,y+56,n,10.5,mut,anchor='mt')
        weeks=calendar.Calendar().monthdayscalendar(2026,12)
        for r,week in enumerate(weeks):
            for i,d in enumerate(week):
                if not d: continue
                cx=x+44+36*i; cy=y+92+24*r
                if d==1: c.circle(cx,cy,11,a)
                c.text(cx,cy,str(d),12,ai if d==1 else ink,True if d==1 else False,anchor='mm')
        c.rect(x+26,y+242,122,28,14,t); c.rect(x+156,y+242,122,28,14,t)
        c.text(x+87,y+256,'Previous month',12,ink,anchor='mm'); c.text(x+217,y+256,'Next month',12,ink,anchor='mm')
    elif kind=='water':
        c.text(x+26,y+48,'8 of 8 glasses' if goal else '3 of 8 glasses',24,ink,True)
        bar(c,x+26,y+92,252,6,p,1 if goal else 3/8)
        button(c,x+26,y+120,164,'Add a glass',p,True)
        button(c,x+198,y+120,80,'Undo glass',p)
        c.text(x+26,y+160,'Your daily goal is met.' if goal else 'A little at a time.',10.5,mut)
    elif kind=='system':
        for i,(label,value,detail) in enumerate([('Processor','12%',''),('Memory','48%','7.7 / 16 GB'),('Disk C:','64%','205 / 320 GB')]):
            yy=y+50+44*i
            c.text(x+26,yy,label,12,ink)
            c.text(x+278,yy,'Unavailable' if missing else value,12,mut if missing else ink,True,anchor='rt')
            if detail and not missing: c.text(x+110,yy+5,detail,10.5,mut)
            bar(c,x+26,yy+24,252,4,p,None if missing else [.12,.48,.64][i])
        c.text(x+26,y+186,'Network',12,ink)
        c.text(x+26,y+207,'Unavailable' if missing else 'Down 2.4 MB/s',10.5,mut)
        if not missing:c.text(x+152,y+207,'Up 180 KB/s',10.5,mut)
    else:
        c.text(x+152,y+65,'18:42',30,ink,True,anchor='mm')
        c.text(x+152,y+86,'Paused' if paused else 'Time left',10.5,mut,anchor='mt')
        bar(c,x+26,y+108,252,6,p,.25)
        button(c,x+26,y+132,122,'Resume' if paused else 'Pause',p,paused)
        button(c,x+156,y+132,122,'Cancel' if paused else 'Add 5 min',p)

def dock_sheet():
    c=Canvas(1080,900,'Widgets, close at hand','Dock popup references · actual DIP layouts at 2× · synthetic readings · Classic')
    cells=[('weather','29°',86),('prayer','M… 12 min',108),('calendar','Tue 1',86),('water','3 of 8',86),('system','',44),('timer','18:42',86)]
    for i,(kind,value,w) in enumerate(cells):
        col=i%3; row=i//3; x=30+col*350; y=126+row*386
        c.text(x,y-26,kind.capitalize(),13,'#FFFFFF',True)
        popup(c,x,y,kind)
        chip(c,x+110,y+310,kind,value,w)
    c.save('01-dock-popups.png')

def notch_sheet():
    c=Canvas(1020,670,'A quiet companion above your work','Notch references · body coordinates preserved · synthetic readings · Classic')
    p=THEMES['Classic']; b,t,tr,ink,mut,a,ai=p
    def label(x,y,s):c.text(x,y-30,s,13,'#FFFFFF',True)
    x,y=36,142; label(x,y,'Weather · existing page')
    panel(c,x,y,360,128,'Cairo',eyes=True)
    c.text(x+26,y+38,'29°',28,ink,True); c.text(x+26,y+78,'Partly cloudy',12,mut)
    c.rect(x+174,y+38,160,60,14,t)
    for i,(tm,v) in enumerate([('15:00','29°'),('16:00','28°'),('17:00','27°')]):
        cx=x+200+i*53
        c.text(cx,y+43,tm,10.5,mut,anchor='mt'); icon(c,cx-10,y+57,'weather',ink); c.text(cx,y+79,v,12,ink,anchor='mt')
    x,y=554,142; label(x,y,'Prayer · existing page')
    panel(c,x,y,360,128,'Prayer',eyes=True)
    c.text(x+26,y+34,'Maghrib',24,ink,True); c.text(x+26,y+64,'In 12 min',12,mut)
    c.line([(x+206,y+70),(x+226,y+51),(x+250,y+42),(x+278,y+43),(x+306,y+54),(x+328,y+70)],tr,2)
    c.circle(x+308,y+56,4,a)
    for i,(n,v) in enumerate([('Fajr','05:03'),('Dhuhr','11:45'),('Asr','14:35'),('Maghrib','16:57'),('Isha','18:19')]):
        xx=x+26+63*i;c.rect(xx,y+90,56,26,13,t)
        c.text(xx+28,y+92,n,10.5,ink,anchor='mt'); c.text(xx+28,y+104,v,11,mut,anchor='mt')
        if i==3:c.rect(xx+21,y+118,14,3,1.5,a)
    x,y=36,392; label(x,y,'Timer · existing page')
    panel(c,x,y,360,128,'Timer',eyes=True)
    c.text(x+26,y+39,'18:42',30,ink,True)
    button(c,x+174,y+42,74,'Pause',p); button(c,x+256,y+42,78,'Add 5 min',p)
    bar(c,x+26,y+89,308,6,p,.25);c.text(x+26,y+104,'Time left',10.5,mut)
    x,y=554,392; label(x,y,'Widgets · conditional restoration, see spec §6')
    panel(c,x,y,420,164,'Widgets',eyes=True)
    c.rect(x+26,y+38,226,92,14,t); c.text(x+38,y+46,'December 2026',12,ink,True)
    for i,(n,v) in enumerate(zip(['Mo','Tu','We','Th','Fr','Sa','Su'],['30','1','2','3','4','5','6'])):
        cx=x+50+28*i
        c.text(cx,y+72,n,10.5,mut,anchor='mt')
        if i==1:c.circle(cx,y+104,11,a)
        c.text(cx,y+104,v,12,ai if i==1 else ink,anchor='mm')
    c.rect(x+260,y+38,134,44,14,t); c.text(x+272,y+44,'Water',12,ink)
    c.rect(x+352,y+44,30,24,12,a);c.text(x+367,y+56,'Add',10.5,ai,True,anchor='mm')
    c.text(x+272,y+62,'3 of 8',10.5,mut);bar(c,x+272,y+76,110,5,p,3/8)
    c.rect(x+260,y+90,134,40,14,t);c.text(x+272,y+96,'Battery',12,ink)
    c.text(x+382,y+96,'76%',12,ink,True,anchor='rt');c.text(x+272,y+112,'Charging',10.5,mut)
    c.text(x+26,y+138,'Tue, 1 December',10.5,mut);c.text(x+394,y+138,'16:45',10.5,mut,anchor='rt')
    c.text(36,604,'The conditional page does not re-enable the currently unavailable Widgets tab.',12,'#FFFFFF')
    c.text(36,628,'Rails and notice growth keep existing placement. Materials are verified in native rendering.',12,'#ECEEF2')
    c.save('02-notch.png')

def states_sheet():
    c=Canvas(740,720,'The same companion in every state','Theme and state references · synthetic readings · no extra colour vocabulary')
    for x,y,title,kind,theme,kw in [
        (30,130,'Light · Water goal met','water','Light',{'goal':True}),
        (400,130,'Midnight · Water','water','Midnight',{}),
        (30,428,'Classic · Paused timer','timer','Classic',{'paused':True}),
        (400,428,'Classic · Missing measurements','system','Classic',{'missing':True}),
    ]:
        c.text(x,y-28,title,13,'#FFFFFF',True);popup(c,x,y,kind,theme,**kw)
    c.save('03-states-themes.png')

if __name__=='__main__':
    dock_sheet();notch_sheet();states_sheet()
    print('Wrote 3 design reference PNGs.')

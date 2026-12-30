// One DIP = one CSS px. Positions are the live ones from src/layout.rs and src/dock.rs; what this layout changes is said beside it.
// ICON comes from src/graphics/glyphs/icons.rs and ICON.figures from src/graphics/numerals.rs.
const THEMES={dark:{body:'#000',ink:'255,255,255',row:'rgb(23,23,25)',sel:'rgb(51,51,51)',lamp:'#FFB454',water:'rgb(109,185,255)',on:'#111'},
light:{body:'rgb(236,238,242)',ink:'16,19,24',row:'rgb(221,225,231)',sel:'rgb(196,202,211)',lamp:'#A85400',water:'rgb(31,104,188)',on:'#fff'}};
const SMALL=[11,2,1.6],MEDIUM=[16,2.5,2.4],LARGE=[25,3.6,3.4];
const figDot=([,p])=>Math.max(p*1.28,2),figStep=(c,s)=>c==':'||c=='.'?figDot(s):c==' '?s[0]*.25:ICON.figures[c][0]*(s[0]-s[1])/20+s[1];
const figWidth=(t,s)=>[...t].reduce((a,c)=>a+figStep(c,s)+s[2],-s[2]);
function textWidth(s,z=13,b=400){const c=textWidth.c||(textWidth.c=document.createElement('canvas').getContext('2d'));c.font=`${b} ${z}px "Segoe UI Variable Text"`;return c.measureText(s).width}
class P{constructor(t='dark'){this.t=THEMES[t];this.h=''}
 ink(a=1){return `rgba(${this.t.ink},${a})`}
 box(x,y,w,h,c,r,more=''){this.h+=`<i style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;background:${c};border-radius:${r??Math.min(w,h)/2}px;${more}"></i>`;return this}
 tx(s,x,y,w,h,{z=13,b=400,a=1,al='left',c}={}){this.h+=`<b style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;line-height:${h}px;font-size:${z}px;font-weight:${b};color:${c||this.ink(a)};text-align:${al}">${s}</b>`;return this}
 ic(n,x,y,z=18,a=1,{dot,c}={}){const g=ICON[n];c=c||this.ink(a);
  this.h+=`<svg viewBox="0 0 24 24" style="left:${x}px;top:${y}px;width:${z}px;height:${z}px" fill="none" stroke="${c}" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round">${g.d?`<path d="${g.d}"/>`:''}${g.dot?`<circle cx="${g.dot[0]}" cy="${g.dot[1]}" r="${g.dot[2]/2}" fill="${dot||c}" stroke="none"/>`:''}${g.marks.map(m=>`<circle cx="${m[0]}" cy="${m[1]}" r="${m[2]/2}" fill="${c}" stroke="none"/>`).join('')}</svg>`;return this}
 // ROQA's own figures, their top left at (x, y).
 num(t,x,y,s=SMALL,{a=1,c}={}){c=c||this.ink(a);const [H,pen,gap]=s,u=(H-pen)/20,W=figWidth(t,s);let at=0,g='';
  for(const ch of t){if(ch==':')g+=[.31,.73].map(k=>`<circle cx="${at+figDot(s)/2}" cy="${H*k}" r="${figDot(s)/2}" fill="${c}"/>`).join('');
   else if(ch!=' '){g+=`<path transform="translate(${at+pen/2} ${pen/2}) scale(${u})" d="${ICON.figures[ch][1]}" stroke="${c}" stroke-width="${pen/u}" fill="none" stroke-linecap="round" stroke-linejoin="round"/>`;
    if(ch=='%'){const r=figDot(s)*.6,w=figStep(ch,s);g+=`<circle cx="${at+r}" cy="${H*.27}" r="${r}" fill="${c}"/><circle cx="${at+w-r}" cy="${H*.73}" r="${r}" fill="${c}"/>`}}
   at+=figStep(ch,s)+gap}
  this.h+=`<svg style="left:${x}px;top:${y}px;width:${W}px;height:${H}px;overflow:visible" viewBox="0 0 ${W} ${H}">${g}</svg>`;return this}
 // An amount: full up to its head, faint after it.
 line(x,y,w,part,[thick,head]=[3,10],lit){const at=x+w*part,clear=head/2+2;
  if(at-clear>x)this.box(x,y-thick/2,at-clear-x,thick,this.ink());if(x+w>at+clear)this.box(at+clear,y-thick/2,x+w-at-clear,thick,this.ink(.22));
  return this.box(at-head/2,y-head/2,head,head,lit?this.t.lamp:this.ink())}
 dots(x,y,n,pitch,across,done,{now,head=across,c}={}){for(let i=0;i<n;i++){const s=i==now?head:across;this.box(x+pitch*i-s/2,y-s/2,s,s,i==now?this.t.lamp:i<done?(c||this.ink()):this.ink(.22))}return this}
 // An icon and its words, centred together, as on the Timer page's buttons.
 chip(x,y,w,h,{ic,s='',n,after,pri,bg,z=13,dot,a=.7}={}){this.box(x,y,w,h,pri?this.ink():bg||this.t.row);const c=pri?this.t.on:this.ink();
  const sw=s?textWidth(s,z,600):0,nw=n?figWidth(n,SMALL):0,all=(ic?18+(s||n?8:0):0)+sw+(s&&n?6:0)+nw;let at=x+(w-(after||0)-all)/2;
  if(ic){this.ic(ic,at,y+(h-18)/2,18,a,{dot,c:pri?c:null});at+=26}if(s){this.tx(s,at,y,sw+2,h,{z,b:600,c});at+=sw+6}if(n)this.num(n,at,y+(h-11)/2,SMALL,{c});return this}
 clock(t,half,x,mid){this.num(t,x,mid-5.5);const w=figWidth(t,SMALL);return this.tx(half,x+w+5,mid-10,30,20,{z:10.5,a:.7})}
 art(x,y,z,r){this.h+=`<i style="left:${x}px;top:${y}px;width:${z}px;height:${z}px;border-radius:${r}px;background:linear-gradient(150deg,#d9a273,#8a5560 55%,#2f3350)"></i>`;return this}
 bars(x,mid){[5,9,7,11,6].forEach((h,i)=>this.box(x+4*i,mid-h/2,2,h,this.ink(.7),1));return this}
}
const clockWidth=(t,half)=>figWidth(t,SMALL)+5+textWidth(half,10.5);
// The notch's outline, with Nuqta hanging at `at` when given.
function shape(w,h,r,e,t,at){const p=`M${-e} 0 A${e} ${e} 0 0 1 0 ${e} V${h-r} A${r} ${r} 0 0 0 ${r} ${h} H${w-r} A${r} ${r} 0 0 0 ${w} ${h-r} V${e} A${e} ${e} 0 0 1 ${w+e} 0 Z`;
 const drop=at==null?'':`<path d="M${at-19.5} ${h-1} C${at-10.5} ${h} ${at-15.5} ${h+9} ${at-15.5} ${h+16} A15.5 15.5 0 0 0 ${at+15.5} ${h+16} C${at+15.5} ${h+9} ${at+10.5} ${h} ${at+19.5} ${h-1} Z" fill="${t.body}"/><circle cx="${at-6}" cy="${h+15}" r="3" fill="${t.lamp}"/><circle cx="${at+6}" cy="${h+15}" r="3" fill="${t.lamp}"/>`;
 return `<svg class="shape" style="left:${-e}px;top:0;width:${w+2*e}px;height:${h+44}px" viewBox="${-e} 0 ${w+2*e} ${h+44}"><path d="${p}" fill="${t.body}"/>${drop}</svg>`}
const holder=(w,h,p,inner,more='')=>`<div class="n" style="width:${w}px;height:${h}px;${more}">${inner}${p.h}</div>`;

// ---- the closed notch, 30 high
const TIME=['3:27','am'];
function pill(w,draw,at){const p=new P();draw(p,w);return holder(w,76,p,shape(w,30,15,10,p.t,at??w/2))}
const wordsRight=(p,w,s)=>p.tx(s,0,0,w-16,30,{z:12.5,a:.75,al:'right'});
const NOW_PILLS={
 quiet:()=>pill(150,p=>p.clock(...TIME,(150-clockWidth(...TIME))/2,15)),
 prayer:()=>pill(176,(p,w)=>wordsRight(p.clock(...TIME,16,15),w,'Fajr 5:15')),
 music:()=>pill(262,(p,w)=>p.art(10,5,20,5).bars(38,15).tx('0:52',62,0,40,30,{z:12}).clock(...TIME,w-14-clockWidth(...TIME),15)),
 timer:()=>pill(236,(p,w)=>{const f=figWidth('18:42',SMALL);p.clock(...TIME,16,15).num('18:42',w-16-f,9.5).line(w-16-f-67,15,50,.38,[3,8],1)}),
};
// The clock keeps the middle; `left` is what is on now, `right` what comes next. Each says how wide it is and draws itself.
function steady(left,right){const c=clockWidth(...TIME),side=Math.max(left[0],right[0]),w=Math.ceil(c+2*(side+32));
 return pill(w,p=>{left[1](p,16);p.clock(...TIME,(w-c)/2,15);right[1](p,w-16-right[0])})}
const word=s=>[textWidth(s,12.5),(p,x)=>p.tx(s,x,0,textWidth(s,12.5)+2,30,{z:12.5,a:.75})];
const left=figWidth('18:42',SMALL),music=[46,(p,x)=>p.art(x-5,5,20,5).bars(x+23,15)],timer=[left+44,(p,x)=>p.num('18:42',x,9.5).line(x+left+10,15,34,.38,[3,8],1)];
const both=[left+30,(p,x)=>p.num('18:42',x,9.5).art(x+left+10,5,20,5)];
const loads=[118,(p,x)=>p.tx('<span style="opacity:.7">CPU</span> 12%&ensp;<span style="opacity:.7">RAM</span> 41%',x-2,0,122,30,{z:12})],net=[104,(p,x)=>p.tx('<span style="opacity:.7">↓</span> 1.2&ensp;<span style="opacity:.7">↑</span> 0.3&ensp;<span style="opacity:.7">MB/s</span>',x,0,106,30,{z:12,al:'right'})];
const LYRIC='Slow light over the quiet water';
NOW_PILLS.loads=()=>steady(loads,net);NOW_PILLS.both=NOW_PILLS.music;NOW_PILLS.timerPrayer=NOW_PILLS.timer;
NOW_PILLS.lyrics=()=>pill(340,(p,w)=>p.art(10,5,20,5).tx(LYRIC,38,0,220,30,{z:12}).clock(...TIME,w-14-clockWidth(...TIME),15));
// Changed: the line of the song sits under the clock, 18 lower, as wide as today's lane for it.
const lyrics=()=>{const p=new P(),w=262,c=clockWidth(...TIME),[dw,date]=word('Wed 23');music[1](p,16);p.clock(...TIME,(w-c)/2,15);date(p,w-16-dw);p.tx(LYRIC,16,26,w-32,18,{z:12,al:'center'});return holder(w,94,p,shape(w,48,20,10,p.t,w/2))};
const NEW_PILLS={quiet:NOW_PILLS.quiet,loads:NOW_PILLS.loads,prayer:()=>steady(word('Wed 23'),word('Fajr 5:15')),music:()=>steady(music,word('Wed 23')),lyrics,
 timer:()=>steady(timer,word('Wed 23')),both:()=>steady(both,word('Wed 23')),timerPrayer:()=>steady(timer,word('Fajr 5:15'))};

// ---- the open notch, 400 wide
const OLD_TABS=[['Music','Media'],['PartlyCloudy','Weather'],['Prayer','Prayer'],['Timer','Timer'],['Shelf','Shelf'],['Calendar','Today'],['Dhikr','Dhikr']];
const TABS=[['Clock','Now'],['Music','Media'],['PartlyCloudy','Weather'],['Prayer','Prayer'],['Timer','Timer'],['Shelf','Shelf'],['Dhikr','Dhikr']];
function oldOpen(h,active,label,draw,{point,clock}={}){const p=new P();OLD_TABS.forEach(([g],i)=>{const x=17+30*i;if(!i&&clock)g='Clock';if(i==point)p.box(x,8,30,30,p.t.sel);p.ic(g,x+6,14,18,i==active||i==point?1:.62,{dot:i==active?p.t.lamp:null})});
 if(label)p.tx(label,236,12,140,22,{b:600,al:'right'});draw(p);return holder(400,h+44,p,shape(400,h,40,14,p.t,200))}
// Changed: each tab is wider and says its name under its icon; the time is at the right on every page but Now, which has it large.
// What the top right corner says today moves: the city to Weather, the Hijri date to Now, "Copying paused" to the Copied page's
// own words, and what a focus round is to the Focus button while it is pointed at.
function open(h,name,draw,{theme,tabs=TABS,time=TIME[0]}={}){const p=new P(theme),step=tabs.length>6?45:50;
 tabs.forEach(([g,n],i)=>{const c=44+step*i,on=n==name;if(on)p.box(c-20,4,40,24,p.t.sel);
  p.ic(g,c-9,7,18,on?1:.7,{dot:on?p.t.lamp:null}).tx(n,c-30,28,60,14,{z:10.5,b:on?600:400,a:on?1:.75,al:'center'})});
 if(name!='Now')p.num(time,376-figWidth(time,SMALL),10.5);
 draw(p);return holder(400,h+44,p,shape(400,h,40,14,p.t,200))}
const PAGES={
 oldNow:p=>{p.num('3:27',24,60,LARGE).tx('am',24+figWidth('3:27',LARGE)+7,69,30,16,{z:12,a:.7}).tx('Wednesday',200,53,176,20,{b:600}).dots(202,83,24,7.5,2.6,0,{now:3,head:8});
  p.box(24,104,352,36,p.t.row).ic('Prayer',38,113,18,.7).tx('Fajr in 1 h 48 min',68,104,260,36,{b:600})},
 // Changed: the date in full, three readings that are always there, then a row for each thing that is on.
 now:(p,rows=[])=>{p.num('3:27',24,60,LARGE).tx('am',24+figWidth('3:27',LARGE)+7,69,30,16,{z:12,a:.7}).tx('Wednesday 23 December',200,53,176,20,{b:600}).tx('14 Rajab',200,72,176,18,{z:12,a:.7});
  p.chip(24,104,88,36,{ic:'PartlyCloudy',n:'24°'}).chip(120,104,136,36,{ic:'Prayer',s:'Fajr',n:'5:15'}).chip(264,104,112,36,{ic:'Glass',n:'5/8',after:30,dot:p.t.water});
  p.box(344,108,28,28,p.t.sel).ic('Add',351,115,14,1);
  rows.forEach((draw,i)=>{const y=148+44*i;p.box(24,y,352,36,p.t.row);draw(p,y)})},
 media:p=>{p.art(24,52,88,16).tx('Morning light',128,50,190,20,{z:15,b:600}).tx('Sample artist',128,69,190,16,{z:12,a:.7}).ic('Shuffle',332,55,16,.7).ic('Repeat',356,55,16,.7);
  p.tx('0:52',128,87,32,14,{z:11,a:.7}).line(162,94,172,.32,[3,10],1).tx('-2:38',340,87,36,14,{z:11,a:.7,al:'right'});
  p.box(128,104,36,36,p.t.row).ic('Previous',138,114,16,1).box(172,104,52,36,p.ink());p.box(192,115,3.5,14,p.t.on,1.5).box(200.5,115,3.5,14,p.t.on,1.5);
  p.box(232,104,36,36,p.t.row).ic('Next',242,114,16,1).ic('Speaker',282,113,18,.85).line(308,122,38,.62,[4,9]).ic('Headphones',357,113,18,.7)},
 weather:p=>{p.ic('PartlyCloudy',24,58,26,1).num('24°',60,60,LARGE).tx('Partly cloudy',118,53,140,20,{b:600}).tx('Cairo',118,72,140,18,{z:12,a:.7});
  p.box(272,56,104,32,p.t.row).box(272,56,52,32,p.t.sel).tx('Hours',272,56,52,32,{z:12,b:600,al:'center'}).tx('Days',324,56,52,32,{z:12,a:.75,al:'center'});
  [['4 am','PartlyCloudy','24°'],['5 am','PartlyCloudy','23°'],['6 am','Sun','24°'],['7 am','Sun','26°'],['8 am','Sun','27°'],['9 am','Cloud','27°']].forEach(([a,g,d],i)=>{const x=24+59*i;p.tx(a,x,103,50,16,{z:11.5,a:.75}).ic(g,x,121,16,1).tx(d,x+22,120,32,18,{b:600})})},
 prayer:p=>{p.num('5:15',24,60,LARGE).tx('am',24+figWidth('5:15',LARGE)+7,69,30,16,{z:12,a:.7}).tx('Fajr in 1 h 48 min',200,53,176,20,{b:600}).line(200,83,176,.8,[3,10],1);
  [['Fajr','5:15'],['Dhuhr','11:55'],['Asr','2:42'],['Maghrib','5:01'],['Isha','6:24']].forEach(([a,b],i)=>{const x=24+72*i;if(!i)p.box(x,104,64,36,p.t.sel);p.tx(a,x,107,64,15,{z:11.5,al:'center',a:i?.75:1,b:i?400:600}).num(b,x+32-figWidth(b,SMALL)/2,123)})},
 timer:p=>{['5','10','15'].forEach((n,i)=>{const x=24+90*i,w=figWidth(n,MEDIUM)+5+textWidth('min',12),at=x+(82-w)/2;p.box(x,52,82,40,p.t.row).num(n,at,64,MEDIUM).tx('min',at+figWidth(n,MEDIUM)+5,62,30,22,{z:12,a:.7})});
  p.chip(294,52,82,40,{s:'Other'}).chip(24,104,112,36,{ic:'Focus',s:'Focus'}).chip(144,104,112,36,{ic:'Bell',s:'Remind'}).chip(264,104,112,36,{ic:'Timer',s:'Stopwatch'})},
 shelf:p=>{p.box(24,54,160,32,p.t.row).box(24,54,80,32,p.t.sel).tx('Files 3',24,54,80,32,{z:12,b:600,al:'center'}).tx('Copied 9',104,54,80,32,{z:12,a:.75,al:'center'}).chip(240,54,96,32,{s:'Drag all 3',z:12}).box(344,54,32,32,p.t.row).ic('Add',351,61,18,1);
  ['Invoice March.pdf','Garden plan.docx','Holiday photo.jpg'].forEach((s,i)=>{const y=96+36*i;if(i==0)p.box(24,y,352,36,p.t.sel).ic('Share',302,y+10,16,1).ic('Close',336,y+10,16,1);p.ic('File',36,y+10,16,.75).tx(s,64,y,220,36)})}
};
// The rows on Now for what is on. Pause, then the row's second button, always in the same places.
const press=(p,y,second,main)=>{const c=main?p.t.on:p.ink();p.box(292,y+4,44,28,main?p.ink():p.t.sel).box(309,y+12.5,3,11,c,1.5).box(316,y+12.5,3,11,c,1.5).box(344,y+4,28,28,p.t.sel).ic(second,351,y+11,14,1)};
const song=(p,y)=>{p.art(30,y+6,24,7).tx(`Morning light <span style="font-weight:400;opacity:.7">Sample artist</span>`,64,y,214,36,{b:600});press(p,y,'Next',1)};
const focus=(p,y)=>{p.ic('Focus',34,y+9,18,.85).tx('Focus',64,y,60,36,{b:600}).num('18:42',112,y+12.5).line(168,y+18,108,.38,[3,8],1);press(p,y,'Close')};

PAGES.empty=p=>{p.box(24,52,88,88,p.t.row,16).ic('Music',56,84,24,.7).tx('Nothing playing',128,58,200,20,{z:15,b:600}).tx('Play a song in any app.',128,79,200,16,{z:12,a:.7});
 p.ic('Speaker',128,113,18,.85).line(156,122,170,.62,[4,9]).ic('Headphones',357,113,18,.7)};
PAGES.oldToday=p=>{p.num('5/8',24,58,LARGE).dots(30,96,4,20,12,4,{c:p.t.water}).dots(30,116,4,20,12,1,{c:p.t.water}).tx('glasses of water',24,126,110,16,{z:11.5,a:.7});
 p.num('23',152,58,LARGE).dots(155,92,7,14,4,3,{now:3,head:8}).tx('Wednesday',152,106,110,18,{b:600}).tx('14 Rajab',152,124,110,16,{z:12,a:.7});
 [['CPU',.12],['Memory',.41],['Disk',.72]].forEach(([n,v],i)=>{const y=57+30*i;p.tx(n,288,y,60,16,{z:12,a:.75}).num(Math.round(v*100)+'%',376-figWidth(Math.round(v*100)+'%',SMALL),y+2).line(288,y+22,88,v,[3,7])})};

// ---- the dock, 64 high; cells of 52, apps of 56 (src/dock.rs)
const APPS=[['Folder','#c99a3c'],['Prompt','#4a525e'],['Text','#5b86b0'],['Pencil','#7a6aa8'],['Music','#b0607a'],['Display','#4f8f7c'],['Focus','#b57548'],['File','#6b7a8c']];
function battery(p,x,y,z,pct){const u=z/24;p.h+=`<svg viewBox="0 0 24 24" style="left:${x}px;top:${y}px;width:${z}px;height:${z}px" fill="none"><rect x="2.6" y="7" width="16.8" height="10" rx="3.6" stroke="${p.ink()}" stroke-width="1.75"/><rect x="21" y="9.8" width="2" height="4.4" rx="1" fill="${p.ink()}"/><rect x="4.8" y="9.2" width="${12.4*pct/100}" height="5.6" rx="2.8" fill="${p.t.lamp}"/></svg>`;return p}
// Changed: Wi-Fi, sound and battery are one button, which opens the Command center.
const STATUS=149;
function status(p,x,y,lit){p.box(x,y+12,STATUS,40,lit?p.t.sel:'rgb(30,30,32)');p.ic('WiFi',x+16,y+22,20,1,{dot:p.t.lamp}).ic('Speaker',x+48,y+22,20,1);battery(p,x+80,y+22,20,82);return p.num('82%',x+107,y+26.5)}
const wide=c=>c=='status'?STATUS+16:52;
function cellAt(p,c,x,y){const m=x+26,mid=y+32;
 if(c=='start')for(const [a,b] of [[-14,-14],[1,-14],[-14,1],[1,1]])p.box(m+a,mid+b,13,13,'#0f7fd8',1);
 else if(c=='readings')p.h+=`<svg viewBox="0 0 24 24" style="left:${m-10}px;top:${mid-10}px;width:20px;height:20px" fill="none" stroke="#fff" stroke-width="2.1">${[[6.6,6.6],[17.4,6.6],[6.6,17.4],[17.4,17.4]].map(([a,b])=>`<circle cx="${a}" cy="${b}" r="3"/>`).join('')}</svg>`;
 else if(c=='moon')p.box(m-9,mid-9,18,18,'#e6e8eb');
 else if(c=='power'){battery(p,m-10,y+16,20,82);p.num('82%',m-figWidth('82%',SMALL)/2,y+34)}
 else if(c=='status')status(p,x+8,y);
 else p.ic(c,m-10,mid-10,20,1)}
const OLD_TAIL=[['readings','moon'],['Limits','Sliders','Speaker','Sun','power'],['Chevron','Bell','Cog','Hide']],TAIL=[['readings','moon','Limits','status','Chevron','Bell']],LEAD=['start','Search','TaskView','Drive'];
// Draws a dock and gives back where each cell of its right end starts. `middle`: the apps keep the screen's middle while they fit.
function dock(p,y,w,tail,{x0=0,lead=LEAD,apps=8,middle,float}={}){const all=tail.flat(),tw=all.reduce((a,c)=>a+wide(c),0)+60,lw=8+52*lead.length,at={};
 if(float)w=lw+4+56*apps+4+tw;p.box(x0,y,w,64,'#000',0,float?'border-radius:32px':'border-radius:24px 24px 0 0');
 lead.forEach((c,i)=>cellAt(p,c,x0+8+52*i,y));const rule=x=>p.box(x-1.5,y+20,3,24,p.ink(.22));rule(x0+lw);
 let x=x0+w-tw;tail.forEach(set=>{rule(x);set.forEach(c=>{at[c]=x;cellAt(p,c,x,y);x+=wide(c)})});p.box(x0+w-17,y+18,6,28,p.ink(.38));
 const room=[x0+lw+4,x0+w-tw-4],n=56*apps;let a=(room[0]+room[1]-n)/2;if(middle)a=Math.min(room[1]-n,Math.max(room[0],x0+w/2-n/2));at.apps=a;at.end=a+n;at.width=w;
 for(let i=0;i<apps;i++){const [g,c]=APPS[i];p.box(a+56*i+8,y+12,40,40,c,11).ic(g,a+56*i+18,y+22,20,1,{c:'#fff'});if(i==1)p.box(a+56*i+25.5,y+56.5,5,5,p.t.lamp);else if(i<5)p.box(a+56*i+26,y+57,4,4,p.ink(.6))}
 return at}

// A whole screen's width: the open notch over the dock, and the middle of the screen between them.
const num=n=>`<span class="k">${n}</span>`;
const mark=(x,y,w,s)=>`<i class="mark" style="left:${x}px;top:${y}px;width:${w}px"></i><span class="note" style="left:${x+w/2}px;top:${y-28}px;transform:translateX(-50%)">${s}</span>`;
const say=(x,y,w,s,al='left')=>`<span class="note wrap" style="left:${x}px;top:${y}px;width:${w}px;text-align:${al}">${s}</span>`;
function scene(old){const W=1440,H=440,p=new P(),y=H-64,at=dock(p,y,W,old?OLD_TAIL:TAIL,{apps:8,middle:!old});
 const notch=old?oldOpen(164,0,'',p=>{PAGES.media(p);p.clock(...TIME,376-clockWidth(...TIME),23)}):open(208,'Now',p=>PAGES.now(p,[song]));
 const notes=old?say(196,18,290,'Seven icons without names','right')+say(954,18,330,'Opens on the song, or on the tab you used last.<br>The date and next prayer are on other tabs.')+mark(at.apps,y-14,at.end-at.apps,'Apps sit off the middle')+mark(at.readings,y-14,at.Hide+52-at.readings,'Eleven small icons. Four repeat what the Command center has')
  :say(196,18,290,num(2)+'Every tab says its name','right')+say(954,18,330,num(3)+'Always opens on Now: the time, the date, weather, prayer, water, and what is on')+mark(at.apps,y-14,at.end-at.apps,num(4)+'In the middle, under the notch')+mark(at.status+8,y-14,STATUS,num(5)+'One button for Wi-Fi, sound and battery');
 return `<div class="screen" style="width:${W}px;height:${H}px"><i class="guide" style="bottom:${old?64:112}px"></i><div class="n" style="left:520px;margin:0;width:400px;height:300px">${notch.replace('class="n"','class="n" data-in')}</div><div class="n" style="left:0;margin:0;width:${W}px;height:${H}px">${p.h}</div>${notes}</div>`}

// ---- what opens over the dock
const tile=(p,x,y,ic,name,state,on)=>p.box(x,y,140,48,on?p.t.sel:p.t.row).ic(ic,x+17,y+15,18,.95,{dot:on?p.t.lamp:null}).tx(name,x+46,y+7,92,18,{b:600}).tx(state,x+46,y+24,92,16,{z:12,a:.7});
const panel=(w,h,p,r,x,b)=>`<div class="n" style="left:${x}px;bottom:${b}px;margin:0;width:${w}px;height:${h}px"><i style="inset:0;background:#000;border-radius:${r}px;box-shadow:0 10px 28px rgba(0,0,0,.3)"></i>${p.h}</div>`;
// Changed: the sound, the brightness and the battery each end in an arrow to what their own dock buttons show today.
function center(x,b){const p=new P();[['WiFi','Wi-Fi','Home',1],['Bluetooth','Bluetooth','Headphones',1],['Airplane','Airplane','Off'],['Hotspot','Hotspot','Off'],['Awake','Keep awake','Off'],['Theme','Theme','Lampblack']].forEach(([i,n,s,on],k)=>tile(p,8+148*(k%2),8+56*(k>>1),i,n,s,on));
 const arrow=y=>p.box(256,y-12,24,24,p.t.sel).ic('Forward',262,y-6,12,1);
 [['Speaker',.62,202],['Sun',.8,242]].forEach(([i,v,y])=>{const t=Math.round(v*100)+'%';p.ic(i,25,y-8,16,1).line(54,y,146,v,[4,14]).num(t,246-figWidth(t,SMALL),y-5.5);arrow(y)});
 battery(p,24,277,18,82);p.tx('82%, about 4 hours',54,277,190,18,{b:600});arrow(286);
 p.box(24,306,256,32,p.t.row).box(109,306,86,32,p.t.sel).tx('Save',24,306,85,32,{z:12,a:.75,al:'center'}).tx('Balanced',109,306,86,32,{z:12,b:600,al:'center'}).tx('Fast',195,306,85,32,{z:12,a:.75,al:'center'});
 p.box(24,354,36,36,p.t.row).ic('Lock',34,364,16,1).box(68,354,36,36,p.t.row).ic('MoonTheme',78,364,16,1).box(244,354,36,36,p.t.row).ic('Cog',254,364,16,1);
 return panel(304,414,p,32,x,b)}
function menu(x,b){const p=new P();[['Download','Pin Downloads',35],['Add','New routine',71],['Hide','Hide dock',115,'Ctrl+Alt+D'],['Cog','Settings',151],['Power','Quit ROQA',187]].forEach(([i,n,y,k])=>{if(k)p.box(16,y-18,240,36,'rgb(36,36,36)').tx(k,150,y-10,92,20,{z:12,a:.7,al:'right'});p.ic(i,30,y-7,14,1).tx(n,58,y-10,120,20)});
 return panel(272,220,p,26,x,b)}
const COMMON=[['readings','Readings'],['moon','Moon'],['Limits','AI limits'],['Chevron','Hidden<br>icons'],['Bell','Notices']];
function dockSheet(){const W=1296,strip=(h,draw,more='')=>{const p=new P();const n=draw(p);return `<div class="screen" style="width:${W}px;height:${h}px"><div class="n" style="left:0;margin:0;width:${W}px;height:${h}px">${p.h}</div>${n||''}${more}</div>`},sub=(t,n)=>`<h3>${t}<em>${n}</em></h3>`;
 const names=(at,y,list)=>list.map(([c,n])=>`<span class="note s" style="left:${at[c]+wide(c)/2}px;top:${y}px;transform:translate(-50%,-100%)">${n}</span>`).join('');
 return sub('Today','Eleven small icons at the right. The marked ones are in the Command center too.')
 +strip(150,p=>{const at=dock(p,86,W,OLD_TAIL,{apps:6});return names(at,74,[...COMMON,['Sliders','Command<br>center'],['Hide','Hide<br>dock'],['Speaker','<u>Volume</u>'],['Sun','<u>Brightness</u><br>&nbsp;'],['power','<u>Battery</u>'],['Cog','<u>Settings</u>']])})
 +sub('Suggested','Six things, and room for two or three more apps. The apps stay put when a timer comes or goes.')
 +strip(150,p=>{const at=dock(p,86,W,TAIL,{apps:6,middle:1});return names(at,74,[...COMMON,['status','Opens the<br>Command center']])})
 +sub('What moves where','Nothing is lost: each arrow opens what its own dock button shows today.')
 +strip(520,p=>{const at=dock(p,456,W,TAIL,{apps:6,middle:1}),x=at.status+8+STATUS/2-152,t=y=>520-76-414+y-10;return center(x,76)+menu(60,76)+say(x-250,t(202),236,'Each app, and where it plays','right')+say(x-250,t(242),236,'Each screen','right')+say(x-250,t(286),236,'Headphones and mouse','right')+say(x-250,t(372),236,'Settings is already here','right')+say(60,170,272,'Right-click an empty place')})
 +sub('A new person\u2019s dock','Today above, suggested below: the same size, and it shows Wi-Fi and the battery.')
 +strip(196,p=>{const lead=['start','Search'],o={apps:6,float:1,lead},A=[['moon'],['Sliders'],['Chevron','Bell','Cog','Hide']],B=[['moon','status','Chevron','Bell']],w=t=>112+8+336+t.flat().reduce((a,c)=>a+wide(c),0)+60;dock(p,22,0,A,{...o,x0:(W-w(A))/2});dock(p,110,0,B,{...o,x0:(W-w(B))/2})})}

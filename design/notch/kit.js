// One DIP = one CSS px. Panel 400, margin 24, gap 8, rows 40 (read) and 36 (press).
const G={music:"M9 18V5l12 -2v13M3 18a3 3 0 1 0 6 0a3 3 0 1 0 -6 0zM15 16a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z",clock:"M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0zM12 6L12 12L16 14",
pc:"M12 2v2M4.93 4.93l1.41 1.41M20 12h2M19.07 4.93l-1.41 1.41M15.947 12.65a4 4 0 0 0 -5.925 -4.128M13 22H7a5 5 0 1 1 4.9 -6H13a3 3 0 0 1 0 6Z",
sun:"M8 12a4 4 0 1 0 8 0a4 4 0 1 0 -8 0zM12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41",
cloud:"M17.5 19H9a7 7 0 1 1 6.71 -9h1.79a4.5 4.5 0 1 1 0 9Z",
prayer:"M2 21V11l1.5 -3L5 11v10M19 21V11l1.5 -3L22 11v10M8 14a4 4 0 0 1 8 0M8 14v7M16 14v7M12 10V7M10.5 21v-3a1.5 1.5 0 0 1 3 0v3M2 21h20",
timer:"M10 2L14 2M12 14L15 11M4 14a8 8 0 1 0 16 0a8 8 0 1 0 -16 0z",
shelf:"M22 12L16 12L14 15L10 15L8 12L2 12M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2 -2v-6l-3.45 -6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0 -1.79 1.11z",
today:"M4 3h5a1 1 0 0 1 1 1v16a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-16a1 1 0 0 1 1 -1zM15 3h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1zM15 14h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1z",
dhikr:"M17.9 12a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0zM14.15 18.5a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0zM6.65 18.5a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0zM2.9 12a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0zM6.65 5.5a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0zM14.15 5.5a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0z",
focus:"M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0zM8 12a4 4 0 1 0 8 0a4 4 0 1 0 -8 0z",
bell:"M10.268 21a2 2 0 0 0 3.464 0M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74 -1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499 -1.411 5.956 -2.738 7.326",
x:"M18 6L6 18M6 6l12 12",add:"M5 12h14M12 5v14",share:"M4 12v8a2 2 0 0 0 2 2h12a2 2 0 0 0 2 -2v-8M16 6L12 2L8 6M12 2L12 15",
file:"M15 2H6a2 2 0 0 0 -2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2 -2V7ZM14 2v4a2 2 0 0 0 2 2h4",text:"M4 6h16M4 12h16M4 18h10",
undo:"M3 7v6h6M3 13a9 9 0 1 1 3 6",hp:"M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1 -2 2h-1a2 2 0 0 1 -2 -2v-7a9 9 0 0 1 18 0v7a2 2 0 0 1 -2 2h-1a2 2 0 0 1 -2 -2v-3a2 2 0 0 1 2 -2h3",
vol:"M11 4.7a.7 .7 0 0 0 -1.2 -.5L6.4 7.6A1.4 1.4 0 0 1 5.4 8H3a1 1 0 0 0 -1 1v6a1 1 0 0 0 1 1h2.4a1.4 1.4 0 0 1 1 .4l3.4 3.4A.7 .7 0 0 0 11 19.3zM16 9a5 5 0 0 1 0 6M19.4 18.4a9 9 0 0 0 0 -12.7",
shuffle:"M18 14l4 4 -4 4M18 2l4 4 -4 4M2 18h1.973a4 4 0 0 0 3.3 -1.7l5.454 -8.6a4 4 0 0 1 3.3 -1.7H22M2 6h1.972a4 4 0 0 1 3.6 2.2M22 18h-6.041a4 4 0 0 1 -3.3 -1.8l-.359 -.45",
repeat:"M17 2l4 4 -4 4M3 11v-1a4 4 0 0 1 4 -4h14M7 22l-4 -4 4 -4M21 13v1a4 4 0 0 1 -4 4H3",check:"M20 6 9 17l-5 -5",down:"M12 5v14M7 14l5 5 5-5",up:"M12 19V5M7 10l5-5 5 5",
prev:"M19 5v14L8 12zM5 5v14",next:"M5 5v14l11-7zM19 5v14"};
const T={dark:{body:'#000',ink:'255,255,255',r:'rgb(23,23,25)',s:'rgb(41,41,45)',a:'#FFB454',on:'#1b1204'},
light:{body:'rgb(236,238,242)',ink:'16,19,24',r:'rgb(221,225,231)',s:'rgb(207,212,220)',a:'#9A5200',on:'#fff'}};
const TABS=[['music','Media'],['pc','Weather'],['prayer','Prayer'],['timer','Timer'],['shelf','Shelf'],['today','Today'],['dhikr','Dhikr']];
const M=24,W=400;
class P{constructor(t){this.t=T[t];this.h=''}
 ink(a){return `rgba(${this.t.ink},${a})`}
 box(x,y,w,h,c,r){this.h+=`<i style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;background:${c};border-radius:${r??h/2}px"></i>`;return this}
 // text box: size, weight, ink alpha, align; vertically centred in h
 tx(s,x,y,w,h,{z=12,b=400,a=1,al='left',c,disp}={}){this.h+=`<b class="${disp||z>=20?'d':''}" style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;line-height:${h}px;font-size:${z}px;font-weight:${b};color:${c||this.ink(a)};text-align:${al}">${s}</b>`;return this}
 ic(n,x,y,z,a=.85,c,fill){this.h+=`<svg viewBox="0 0 24 24" style="left:${x}px;top:${y}px;width:${z}px;height:${z}px" fill="${fill?(c||this.ink(a)):'none'}" stroke="${c||this.ink(a)}" stroke-width="${z<16?2.1:1.75}" stroke-linecap="round" stroke-linejoin="round"><path d="${G[n]}"/></svg>`;return this}
 chip(s,x,y,w,h,{on,pri,ic,z=13,b=600}={}){this.box(x,y,w,h,pri?this.t.a:on?this.t.s:this.t.r);
  const c=pri?this.t.on:this.ink(1); this.h+=`<u style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;color:${c};font-size:${z}px;font-weight:${b}">${ic?`<svg viewBox="0 0 24 24" fill="none" stroke="${this.ink(.62)}" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" style="position:static;width:18px;height:18px"><path d="${G[ic]}"/></svg>`:''}<span>${s}</span></u>`;return this}
 seg(o,x,y,w,h){const each=w/o.length;this.box(x,y,w,h,this.t.r);o.forEach(([s,on],i)=>{if(on)this.box(x+i*each,y,each,h,this.t.s);this.tx(s,x+i*each,y,each,h,{z:12,b:on?600:400,a:on?1:.75,al:'center'})});return this}
 tabs(act,label,hover){TABS.forEach(([g,n],i)=>{const x=M-1+30*i,on=i==act,hv=i==hover; if(act==0&&i==0&&this.idle)g='clock';
   if(hv)this.box(x-6,8,30,30,this.t.s,15);
   this.ic(g,x,14,18,hv?1:.62,on?this.t.a:null); if(on)this.box(x+3,36,12,2,this.t.a)});
   this.tx(hover!=null?TABS[hover][1]:label,240,12,136,22,{z:13,b:600,a:hover!=null?1:.85,al:'right'});return this}
}
function shape(w,h,r,e,fill,mascot,a){const c=w/2;let p=`M${-e} 0 A${e} ${e} 0 0 1 0 ${e} V${h-r} A${r} ${r} 0 0 0 ${r} ${h}`;
 if(mascot)p+=` H${c-21} q7 0 7 7 V${h+13} a14 14 0 0 0 28 0 V${h+7} q0 -7 7 -7`;
 p+=` H${w-r} A${r} ${r} 0 0 0 ${w} ${h-r} V${e} A${e} ${e} 0 0 1 ${w+e} 0 Z`;
 return `<svg class="shape" style="left:${-e}px;top:0;width:${w+2*e}px;height:${h+32}px" viewBox="${-e} 0 ${w+2*e} ${h+32}"><path d="${p}" fill="${fill}"/>${mascot?`<rect x="${c-9}" y="${h+6}" width="5" height="11" rx="2.5" fill="${a}"/><rect x="${c+4}" y="${h+6}" width="5" height="11" rx="2.5" fill="${a}"/>`:''}</svg>`}
const t=(s,d='am')=>`${s}<small> ${d}</small>`;
// pages: name -> [height, draw]
const PAGES={
 now:[164,p=>{p.idle=1;p.tabs(0,'Now');p.tx(t('3:27'),M,52,180,40,{z:34,b:700});p.tx('Wednesday, 23 December',200,53,176,20,{z:13,b:600,al:'right'}).tx('14 Rajab 1448 AH',200,73,176,18,{a:.62,al:'right'});
  p.box(M,104,352,36,p.t.r).ic('prayer',36,113,18,.62).tx('Fajr in 1 h 48 min',64,104,200,36,{z:13,b:600}).tx('5:15',300,104,62,36,{z:13,a:.62,al:'right'})}],
 media:[164,p=>{p.tabs(0,t('3:27'));p.h+=`<i style="left:24px;top:52px;width:88px;height:88px;border-radius:16px;background:linear-gradient(150deg,#e6a067,#8c4b57 55%,#2b2c52)"></i>`;
  p.tx('Morning light',128,50,190,20,{z:15,b:600}).tx('Sample artist',128,69,190,16,{a:.62}).ic('shuffle',336,55,16,.62).ic('repeat',360,55,16,1,p.t.a);
  p.tx('0:52',128,87,30,14,{z:11,a:.62}).box(162,92,176,4,p.t.s).box(162,92,52,4,p.t.a).tx('-2:38',342,87,34,14,{z:11,a:.62,al:'right'});
  p.box(128,104,36,36,p.t.r).ic('prev',138,114,16,1).box(172,104,52,36,p.t.a);p.h+=`<i style="left:192px;top:115px;width:4px;height:14px;background:${p.t.on};border-radius:1px"></i><i style="left:200px;top:115px;width:4px;height:14px;background:${p.t.on};border-radius:1px"></i>`;
  p.box(232,104,36,36,p.t.r).ic('next',242,114,16,1).ic('vol',282,113,18,.85).box(306,120,38,4,p.t.s).box(306,120,26,4,p.t.a).box(327,117,10,10,p.ink(1)).ic('hp',358,113,18,.62)}],
 weather:[164,p=>{p.tabs(1,'Cairo');p.ic('pc',M,53,38,1).tx('24°',70,52,64,40,{z:34,b:700}).tx('Partly cloudy',138,53,130,20,{z:13,b:600}).tx('H 29°&ensp;L 18°',138,73,72,18,{a:.62}).tx('Open-Meteo',208,73,66,18,{z:10.5,a:.45});
  p.seg([['Hours',1],['Days',0]],280,56,96,32);
  p.box(M,104,352,36,p.t.r);[['3 am','pc','24°'],['4 am','pc','25°'],['5 am','sun','26°'],['6 am','sun','27°'],['7 am','sun','27°'],['8 am','cloud','26°']].forEach(([l,g,d],i)=>{const x=M+4+i*57.33;p.tx(l,x,105,57,15,{z:11,a:.62,al:'center'}).ic(g,x+9,120,15,.85).tx(d,x+27,119,28,17,{z:13,b:600})});}],
 prayer:[164,p=>{p.tabs(2,'14 Rajab 1448 AH');p.tx('Fajr',M,46,150,32,{z:24,b:700}).tx('in 1 h 48 min',M,75,170,17,{z:13,a:.85});arc(p,0.02);chips(p,104)}],
 ramadan:[208,p=>{p.tabs(2,'14 Ramadan 1448 AH');p.tx('Maghrib',M,46,150,32,{z:24,b:700}).tx('in 2 h 5 min',M,75,170,17,{z:13,a:.85});
  p.tx('Imsak 4:48',216,53,80,16,{a:.62}).tx('Iftar 5:58',296,53,80,16,{a:.62,al:'right'}).box(216,78,160,6,p.t.s).box(216,78,128,6,p.t.a);chips(p,104,3);p.chip('Mark today as fasted',M,148,352,36)}],
 timer:[164,p=>{p.tabs(3,'Timer');['5','10','15','25'].forEach((n,i)=>p.chip(n+' min',M+90*i,52,82,40,{on:1,z:14}));three(p)}],
 remind:[244,p=>{PAGES.timer[1](p);[['4:27','Stretch'],['5:27','Call the garage']].forEach(([a,b],i)=>{const y=148+36*i;p.ic('bell',M+12,y+10,16,.62).tx(b,M+40,y,220,36,{z:13}).tx(a,276,y,60,36,{z:13,a:.62,al:'right'}).ic('x',350,y+11,14,.62)})}],
 run:[164,p=>{p.tabs(3,'Timer');p.tx('18:42',M,52,130,40,{z:34,b:700}).tx('Focus, round 1 of 4',200,53,176,18,{z:13,b:600,al:'right'});
  let x=164;const u=(212-4*7)/(4*4+3*2+3);[4,2,4,2,4,2,4,3].forEach((w,i)=>{p.box(x,80,u*w,6,p.t.s);if(i==0)p.box(x,80,u*w*.4,6,p.t.a);x+=u*w+4});
  p.chip('Pause',M,104,112,36,{pri:1}).chip('Skip',144,104,112,36).chip('Cancel',264,104,112,36)}],
 today:[164,p=>{p.tabs(5,'Today');for(const i of [0,1,2])p.box(M+120*i,52,112,88,p.t.r,16);
  p.tx('Water',36,60,60,16,{a:.62}).tx('5<small>/8</small>',36,78,60,28,{z:24,b:700}).box(36,122,40,5,p.t.s).box(36,122,25,5,p.t.a).chip('+1',84,108,44,24,{pri:1});
  p.tx('23',156,58,80,34,{z:30,b:700}).tx('Wed, December',156,94,92,16,{a:.85}).tx('14 Rajab 1448',156,112,92,16,{a:.62});
  [['CPU',.12],['Memory',.86],['Disk',.72]].forEach(([n,v],i)=>{const y=60+25*i;p.tx(n,276,y,60,16,{a:.62}).tx(Math.round(v*100)+'%',320,y,44,16,{b:600,al:'right'}).box(276,y+17,88,4,p.t.s).box(276,y+17,Math.max(88*v,4),4,p.t.a)})}],
 dhikr:[208,p=>{p.tabs(6,'Dhikr');p.tx('12',M,52,50,40,{z:34,b:700}).tx('of 33',68,63,50,20,{z:13,a:.62});
  p.box(120,52,192,40,p.t.s).tx('SubhanAllah',120,54,192,26,{z:14,b:600,al:'center'}).box(156,81,120,3,p.ink(.16)).box(156,81,44,3,p.t.a);p.chip('Reset',320,52,56,40,{z:12});
  [['SubhanAllah','33'],['Alhamdulillah','33'],['Allahu akbar','34'],['Free','Any']].forEach(([a,b],i)=>two(p,a,b,M+90*i,104,82,i==0));
  p.chip('Morning adhkar&ensp;0/12',M,148,172,36,{z:13}).chip('Evening adhkar&ensp;0/13',204,148,172,36,{z:13})}],
 shelfEmpty:[196,p=>{p.tabs(4,'Shelf');bar(p,0,[0,0]);p.box(M,104,352,68,p.t.r,16);p.h+=`<i style="left:24px;top:104px;width:350px;height:66px;border:1.5px dotted ${p.ink(.3)};border-radius:16px"></i>`;p.ic('shelf',44,127,22,.62).tx('Drop a file here.',80,118,260,20,{z:13,b:600}).tx('It will wait.',80,138,260,17,{a:.62})}],
 files:[332,p=>{p.tabs(4,'Shelf');bar(p,0,[12,9]);rows(p,'file',['Invoice March.pdf','Garden plan.docx','Holiday photo.jpg','Budget 2027.xlsx','Meeting notes from the kitchen renovation call.txt','Floor plan v3.png'],1,12)}],
 copied:[332,p=>{p.tabs(4,'Shelf');bar(p,1,[12,9]);rows(p,'text',['Meet at the north entrance at 6:30, bring the printed tickets','https://example.com/recipes/lentil-soup','Order 4471-B','Paint: warm white, 2 litres, matt finish for the hallway','Thanks, that works for me. See you Thursday.','flour, eggs, butter, dark chocolate'],0,9)}],
 filesFew:[224,p=>{p.tabs(4,'Shelf');bar(p,0,[3,0]);rows(p,'file',['Invoice March.pdf','Garden plan.docx','Holiday photo.jpg'],-1,3)}],
 notice:[220,p=>{PAGES.prayer[1](p);p.box(M,152,352,44,p.t.r,22).ic('bell',38,165,18,.85).tx('Call the garage',68,155,150,20,{z:13,b:600}).tx('Reminder, 5:27',68,173,150,16,{a:.62}).chip('Snooze',222,160,68,28,{on:1,z:12}).chip('Done',298,160,70,28,{pri:1,z:12})}],
};
function two(p,a,b,x,y,w,on){p.box(x,y,w,36,on?p.t.s:p.t.r).tx(a,x,y+3,w,15,{z:11,b:on?600:400,a:on?1:.75,al:'center'}).tx(b,x,y+17,w,16,{z:13,b:on?700:600,a:on?1:.85,al:'center'})}
function chips(p,y,n=0){[['Fajr','5:15'],['Dhuhr','11:55'],['Asr','2:42'],['Maghrib','5:01'],['Isha','6:24']].forEach(([a,b],i)=>two(p,a,b,M+72*i,y,64,i==n))}
function arc(p,s){const q=u=>[222+u*148,86-30*(1-(2*u-1)**2)];let d='M'+q(0);for(let i=1;i<=24;i++)d+=' L'+q(i/24);const[a,b]=q(s);p.h+=`<svg style="left:0;top:0;width:400px;height:100px" viewBox="0 0 400 100"><path d="${d}" fill="none" stroke="${p.t.s}" stroke-width="2" stroke-linecap="round"/><circle cx="${a}" cy="${b}" r="6" fill="${p.t.a}"/></svg>`}
function three(p){p.chip('Focus',M,104,112,36,{ic:'focus'}).chip('Remind',144,104,112,36,{ic:'bell'}).chip('Stopwatch',264,104,112,36,{ic:'timer'})}
function bar(p,on,[f,c]){const l=(s,n)=>s+(n?` ${n}`:'');p.seg([[l('Files',f),!on],[l('Copied',c),on]],M,54,160,32);
 if(on)p.chip('Clear',224,54,72,32,{z:12}).chip('Pause',304,54,72,32,{z:12});else{if(f>1)p.chip(`Drag all ${f}`,240,54,96,32,{z:12});p.box(344,54,32,32,p.t.r).ic('add',351,61,18,.85)}}
function rows(p,g,list,hover,total){list.forEach((s,i)=>{const y=96+36*i,hv=i==hover;if(hv)p.box(M,y,352-(total>6?12:0),36,p.t.s);p.ic(g,M+12,y+10,16,.62).tx(s,M+40,y,hv?(g=='file'?228:262):total>6?286:300,36,{z:13});
  if(hv){if(g=='file')p.ic('share',300,y+10,16,.85);p.ic('x',334,y+10,16,.85)}}); if(total>6){p.box(372,100,4,208,p.t.r).box(372,100,4,208*6/total,p.ink(.42))}}
function panel(name,theme,hover){const p=new P(theme),[h,f]=PAGES[name];f(p);if(hover!=null){const q=new P(theme);q.tabs(3,'',hover);p.h=q.h+p.h.slice(p.h.length);p.h=(()=>{const z=new P(theme);const o=z.tabs;const s=PAGES[name][1];z.tabs=function(a,l){return o.call(this,a,l,hover)};s(z);return z.h})()}
 return `<div class="n" style="width:${W}px;height:${h+30}px">${shape(W,h,40,14,p.t.body,1,p.t.a)}${p.h}</div>`}
function pill(kind,theme){const p=new P(theme),k=p.t;let w=150;const ck=(x,cw,al)=>p.tx(kind=='plain'||kind=='far'?t('3:27'):t('2:18','pm'),x,0,cw,30,{z:15,b:700,al});
 const wing=()=>p.tx(`<span style="opacity:.62">CPU</span> 12%&ensp;<span style="opacity:.62">RAM</span> 41%`,14,0,130,30,{});
 if(kind=='plain')ck(0,150,'center');
 if(kind=='far'){w=176;ck(14,64);p.tx('Fajr 5:15',84,0,78,30,{z:12.5,a:.75,al:'right'})}
 if(kind=='near'){w=196;ck(14,64);p.tx('Asr in 24 min',84,0,98,30,{z:12.5,a:.75,al:'right'})}
 if(kind=='sys'){w=330;wing();ck(0,330,'center');p.tx(`<span style="opacity:.62">↓</span>1.2 <span style="opacity:.62">↑</span>0.3 <span style="opacity:.62">MB/s</span>`,196,0,120,30,{al:'right'})}
 if(kind=='sysp'){w=330;wing();ck(0,330,'center');p.tx('Asr in 24 min',196,0,120,30,{z:12.5,a:.85,al:'right'})}
 if(kind=='med'||kind=='medp'){w=262;p.h+=`<i style="left:10px;top:5px;width:20px;height:20px;border-radius:5px;background:linear-gradient(150deg,#e6a067,#8c4b57 55%,#2b2c52)"></i>`;[5,9,7,11,6].forEach((h,i)=>p.box(38+4*i,15-h/2,2,h,p.ink(.62)));p.tx('0:52',62,0,40,30,{});ck(178,70,'right');if(kind=='medp')p.tx('Asr in 24 min',96,0,88,30,{z:12.5,a:.75,al:'right'})}
 return `<div class="n" style="width:${w}px;height:62px">${shape(w,30,15,10,k.body,1,k.a)}${p.h}</div>`}

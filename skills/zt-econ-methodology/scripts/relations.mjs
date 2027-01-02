// Owner: Xingtong Chen
// Explanatory figures for ZT. The layout encodes which inferences are licensed.
// All paths are local, theme-aware vectors. No foreignObject, scripts or external resources.
import {check} from './archive.mjs'
import {register} from './figures/index.mjs'
import {modelKinds,modelFigure} from './models.mjs'
const N='model',J='topic',O='accent',F='ink-soft',I='ink',P='paper',G='line'
const color=c=>'var(--zt-'+c+')'
const esc=s=>s.replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;')
const units=s=>Array.from(s,x=>/[ .'i1l！。，、]/u.test(x)?0.54:/[A-ZMW%]/.test(x)?0.87:x.codePointAt(0)<128?.68:1.015).reduce((a,b)=>a+b,0)
function words(s,n=2){
  const a=s.split('~')
  check(a.length===n&&a.every(x=>x.trim()===x&&x.length),'Expected '+n+' labels in '+s)
  return a
}
function t(x,y,s,w,sz=14,c=I,b=500,align='middle'){
  check(typeof s==='string'&&s.trim()&&!/[\n$<>\\{}\[\]~；]/u.test(s),'Plain label required '+s)
  const px=Math.min(sz,Math.floor(w*10/units(s))/10)
  check(px>=12.4,'Shorten “'+s+'” to fit '+w+'px')
  return '<text x="'+x+'" y="'+y+'" text-anchor="'+align+'" style="font-size:'+px+'px;font-weight:'+b+';fill:'+color(c)+'" data-w="'+w+'">'+esc(s)+'</text>'
}
const path=(d,c=F,w=1.45,o=1,dots='',fill='none')=>'<path d="'+d+'" fill="'+(fill==='none'?'none':color(fill))+'" stroke="'+color(c)+'" stroke-width="'+w+'" stroke-linecap="round" stroke-linejoin="round" opacity="'+o+'"'+(dots?' stroke-dasharray="'+dots+'"':'')+'/>'
const patch=(d,c,o=1)=>path(d,c,0,o,'',c)
const circle=(x,y,r,c,o=1,stroke=c,w=0)=>'<circle cx="'+x+'" cy="'+y+'" r="'+r+'" fill="'+color(c)+'" stroke="'+color(stroke)+'" stroke-width="'+w+'" opacity="'+o+'"/>'
const ring=(x,y,r,c)=>circle(x,y,r,P,1,c,1.65)
const box=(x,y,w,h,c,r=10,o=1)=>'<rect x="'+x+'" y="'+y+'" width="'+w+'" height="'+h+'" rx="'+r+'" fill="'+color(c)+'" opacity="'+o+'"/>'
const tip=(x,y,d,c=N)=>'<g transform="translate('+x+' '+y+') rotate('+d+')">'+patch('M0 0L-8 -4L-6 0L-8 4Z',c)+'</g>'
const dot=(x,y,c)=>circle(x,y,6.3,c,.12)+circle(x,y,3.1,c)
const conn=(d,x,y,deg,c=N,dash='')=>path(d,c,1.75,.93,dash)+tip(x,y,deg,c)
const down=(x,y,z,c=N,dash='')=>conn('M'+x+' '+y+'V'+z,x,z,90,c,dash)
const rule=(y,c=G)=>path('M12 '+y+'H412',c,.9)
function pair(x,y,s,w,c=N,align='middle',large=false){
  const [a,b]=words(s)
  return t(x,y,a,w,large?18:16,c,710,align)+t(x,y+22,b,w,large?14.3:13.6,F,470,align)
}
function pill(x,y,s,c,max=160){
  const w=Math.min(units(s)*13.3+21,max)
  return box(x-w/2,y-16,w,24,P,12)+box(x-w/2,y-16,w,24,c,12,.09)+t(x,y,s,w-13,13.25,c,640)
}
function legend(x,y,s,c,w){
  return dot(x,y-5,c)+t(x+13,y,s,w,13.6,c,620,'start')
}
const half=(y,p,q,c=N,d=J)=>pair(106,y,p,187,c)+pair(318,y,q,187,d)
const fork=(y,z,c=N,d=J)=> {
  const m=(z+y)/2
  return conn('M212 '+y+'C212 '+m+' 106 '+m+' 106 '+z,106,z,90,c)+
    conn('M212 '+y+'C212 '+m+' 318 '+m+' 318 '+z,318,z,90,d)+ring(212,y,3.4,N)
}
const merge=(y,z,c=N,d=J)=>{
  const m=(z+y)/2
  return path('M106 '+y+'C106 '+m+' 212 '+m+' 212 '+z,c,1.65)+
    path('M318 '+y+'C318 '+m+' 212 '+m+' 212 '+z,d,1.65)+ring(212,z,4,J)
}
function banner(y,s,c=N){
  return box(13,y-20,398,54,c,10,.073)+pair(212,y,s,383,c)
}
function emblem(kind){
  const d=kind==='orbit'?'M11 24A10 10 0 0 1 28 17M29 27A10 10 0 0 1 12 33':
    kind==='weave'||kind==='resolve'?'M10 35Q10 21 20 21T30 10M10 10Q10 21 20 21T30 35':
    'M9 32C17 32 15 14 31 14M9 22C20 22 16 33 31 33'
  return path(d,N,1.65)+circle(10,kind==='orbit'?23:32,3.6,J)+circle(30,kind==='orbit'?25:14,3.6,O)
}
// Optional reasoning above an empirical comparison. The upper register
// carries no numeric scale. The original plot (including axes) is unchanged.
function premise(raw,plotKind){
  const [kind,...a]=raw.split('~')
  const need=n=>check(a.length===n&&a.every(w=>w.trim()&&w.trim()===w),'Check inputs for '+kind)
  let s=''
  if(kind==='对读'){
    need(8)
    // Aligned rows represent different operations on the same records.
    s+=t(212,71,a[0],388,14.5,I,670)
    for(const i of [0,1]){
      const y=103+45*i,k=1+3*i,c=i?J:N
      s+=box(13,y-18,398,37,c,6,.054)
      s+=t(76,y+5,a[k],118,14,c,720)
      s+=conn('M142 '+y+'H284',284,y,0,c)+pill(210,y+4,a[k+1],c,116)
      s+=t(348,y+5,a[k+2],119,14,c,710)
    }
    s+=t(212,192,a[7],393,13.4,F,570)+rule(208)
    return [s,164]
  }
  if(kind==='分算'){
    need(7)
    // Two inputs with different transformations meet at one calculation.
    for(const i of [0,1]){
      const x=106+i*212,c=i?J:N
      s+=t(x,74,a[i],180,14.8,c,690)+down(x,84,132,c)+pill(x,111,a[i+2],c,184)
      s+=t(x,153,a[i+4],183,14.1,c,680)
    }
    s+=merge(164,181)+t(212,206,a[6],390,14.1,I,630)+rule(222)
    return [s,178]
  }
  if(kind==='共源'){
    need(6)
    // An arbitrary common starting point, two possible states and a comparison.
    const right=['intervals','placebo','sepaired'].includes(plotKind)?O:J
    s+=t(212,69,a[0],390,14.8,I,690)+fork(80,115,N,right)
    for(const i of [0,1]){
      const x=106+i*212,c=i?right:N
      s+=t(x,136,a[i+1],187,14.7,c,660)+t(x,156,a[i+3],188,13.5,F,500)
    }
    s+=path('M106 167v7H318v-7',F,1.3)+down(212,174,186,F)
    s+=t(212,206,a[5],391,13.8,I,625)+rule(222)
    return [s,178]
  }
  if(kind==='时序'){
    need(9)
    // Four events arranged by date. The end bars identify the two windows.
    s+=t(212,69,a[0],394,14.55,I,670)
    s+=conn('M23 116H404',404,116,0,F)
    for(const [i,c]of [N,F,F,O].entries()){
      const x=61+i*101
      s+=t(x,102,a[1+i],97,13.6,c,650)+ring(x,116,4.5,c)+t(x,140,a[i+5],98,13.2,c,575)
    }
    s+=rule(159)
    return [s,115]
  }
  throw Error('Unsupported comparison '+kind)
}
function fullPlot(kind,parts,spec){
  const end=parts.at(-1)
  if(!/^(?:对读|分算|共源|时序)~/.test(end))return compose(kind,parts,spec)
  const [head,dy]=premise(end,kind),[plot,y]=compose(kind,parts.slice(0,-1),spec)
  return [head+'<g transform="translate(0 '+dy+')">'+plot+'</g>',y+dy]
}
function compose(kind,p,custom){
  const count=n=>check(p.length===n,'Expected '+n+' components for '+kind+', found '+p.length)
  if(studies.has(kind))return studies.get(kind)(p,count)
  let s=''
  if(kind==='weave'){
    count(7)
    const verbs=words(p[3])
    s+=pair(212,70,p[0],390,N,'middle',true)+fork(107,151)
    for(const [i,c]of [[0,N],[1,J]]){
      const x=106+i*212
      s+=patch('M'+(x-97)+' 229 Q'+x+' 163 '+(x+97)+' 229V273Q'+x+' 336 '+(x-97)+' 273Z',c,.046)
      s+=down(x,212,289,c)+pill(x,254,verbs[i],c,183)
    }
    s+=half(176,p[1],p[2])+half(312,p[4],p[5])+merge(348,386)+pair(212,413,p[6],396,I)
    return [s,458]
  }
  if(kind==='orbit'){
    count(6)
    const [a,b,c,d]=words(p[4],4)
    const [base,under]=words(p[5])
    s+=circle(212,240,131,N,.034)+circle(212,240,106,J,.04)+circle(212,240,77,P)
    s+=conn('M269 109 Q342 121 347 201',347,201,83,N)
    s+=conn('M347 272 Q338 349 269 369',269,369,164,J)
    s+=conn('M154 369 Q79 350 77 272',77,272,-93,J)
    s+=conn('M77 201 Q82 125 154 109',154,109,-12,O)
    s+=pair(212,71,p[0],365,N,'middle',true)+pair(348,226,p[1],139,N)+pair(212,400,p[2],378,J,'middle',true)+pair(76,226,p[3],139,O)
    s+=pill(328,151,a,N,163)+pill(328,331,b,J,163)+pill(96,331,c,J,163)+pill(96,151,d,O,163)
    s+=t(212,230,base,125,15,I,700)+t(212,253,under,125,13,J,630)
    return [s,446]
  }
  if(kind==='bypass'){
    // Main route on the left. The dashed path is a rival explanation.
    count(6)
    const [a,b]=words(p[3])
    s+=pair(212,71,p[0],388,N,'middle',true)
    s+=conn('M196 108 Q111 131 111 200',111,200,90,N)+pill(120,152,a,N,194)
    s+=conn('M111 265 Q111 332 196 357',196,357,18,J)+pill(120,315,b,J,194)
    s+=conn('M228 108 C328 125 330 151 330 202 M330 265 Q330 332 228 357',228,357,166,O,'5 5')
    s+=box(223,205,193,55,O,9,.065)
    s+=pair(111,226,p[1],203,N)+pair(320,226,p[4],179,O)
    s+=pair(212,382,p[2],390,J,'middle',true)+rule(421)+pair(212,448,p[5],390,O)
    return [s,490]
  }
  if(kind==='resolve'){
    // Complementary determinants, followed by one operation and its output.
    count(7)
    const [a,b]=words(p[2])
    s+=half(75,p[0],p[1])
    s+=path('M106 113V139Q106 176 205 195',N,1.65)+path('M318 113V139Q318 176 219 195',J,1.65)
    s+=pill(106,141,a,N,190)+pill(318,141,b,J,190)+dot(212,196,N)
    s+=banner(224,p[3],N)+down(212,261,326,J)+pill(212,296,p[4],J,341)
    s+=pair(212,350,p[5],391,J,'middle',true)+rule(394)+pair(212,421,p[6],391,O)
    return [s,466]
  }
  if(kind==='split'){
    count(6)
    const [a,b]=words(p[3])
    s+=pair(212,73,p[0],396,N,'middle',true)+fork(110,158)
    s+=half(184,p[1],p[2],N,O)
    s+=down(106,221,290,N)+down(318,221,290,O)
    s+=pill(106,258,a,N,191)+pill(318,258,b,O,191)
    s+=half(315,p[4],p[5],N,O)
    return [s,368]
  }
  if(kind==='roots'){
    // An exact schematic of z(p) = -(p-1)(p-2)(p-3) on [0.55,3.45].
    count(4)
    const x=p=>Number((212+(p-2)*124).toFixed(2))
    const y=p=>Number((163+61*(p-1)*(p-2)*(p-3)).toFixed(2))
    const curve=Array.from({length:291},(_,i)=>{const p=.55+i/100;return (i?'L':'M')+x(p)+' '+y(p)}).join('')
    s+=t(212,67,p[0],396,13.8,F,520)+path('M17 163H405',F,1.1)+tip(406,163,0,F)
    s+=path(curve,N,2.4)+t(396,183,'价格',44,12.8,F,520)
    for(const [i,root]of [1,2,3].entries()){
      const k=x(root),c=i===1?O:J
      s+=path('M'+k+' 170V244',c,1,.6,'3 4')+ring(k,163,4.5,c)+dot(k,246,c)
      s+=t(k,269,''+root,30,14,c,690)
      for(const j of [-1,1]){
        const sign=j*(i===1?1:-1),at=k+j*32
        s+=conn('M'+(at-sign*17)+' 246H'+(at+sign*17),at+sign*17,246,sign===1?0:180,c)
      }
    }
    s+=t(212,293,'下排箭头表示随超额需求调价的方向',384,13.5,F,500)+rule(307)
    for(let i=0;i<3;i++){
      const [a,b]=words(p[i+1]),c=[N,N,O][i],v=338+i*48
      s+=legend(22,v,a,c,89)+t(131,v,b,282,13.5,I,500,'start')
    }
    return [s,457]
  }
  if(kind==='trace'){
    count(7)
    for(let i=0;i<4;i++){
      const c=[N,N,J,J][i],y=76+120*i
      if(i!==3){
        const x=i%2===0?303:121,sign=i%2===0?-1:1
        const next=x+sign*182
        s+=conn('M'+x+' '+(y+34)+'C'+x+' '+(y+73)+' '+next+' '+(y+62)+' '+next+' '+(y+99),next,y+99,90,c)
        s+=pill(212,y+70,p[2*i+1],i===1?O:c,316)
      }
      s+=pair(212,y,p[2*i],385,c,'middle',true)
    }
    return [s,481]
  }
  if(kind==='gate'){
    count(7)
    s+=pair(212,72,p[0],388,N,'middle',true)
    s+=patch('M13 115H411Q397 155 363 181H61Q27 155 13 115Z',N,.075)
    s+=down(212,108,182,N)+pill(212,148,p[1],N,290)
    s+=pair(212,207,p[2],390,N)+fork(246,304,J,O)
    const [a,b]=words(p[3])
    s+=pill(99,269,a,J,178)+pill(325,269,b,O,178)+half(329,p[4],p[5],J,O)
    s+=rule(375)+pair(212,406,p[6],390,I)
    return [s,451]
  }
  if(kind==='balance'){
    count(7)
    const [a,b]=words(p[3])
    s+=pair(212,73,p[0],389,N,'middle',true)+fork(108,154)
    s+=half(180,p[1],p[2],J,O)
    s+=patch('M20 240H187L205 276H20Z',J,.09)+patch('M404 240H218L236 276H404Z',O,.09)
    s+=t(102,263,a,156,14,J,660)+t(322,263,b,156,14,O,660)+t(212,264,p[4],32,20,I,640)
    s+=path('M106 224V237M318 224V237',F,1.5)+merge(283,320,J,O)
    s+=pair(212,348,p[5],392,N,'middle',true)+rule(392)+pair(212,420,p[6],391,F)
    return [s,466]
  }
  if(kind==='cross'){
    // Two groups or regimes observed in two states. Text explicitly supplies the contrast.
    count(7)
    const [l,r]=words(p[0]), [u,v]=words(p[1])
    s+=t(163,76,l,141,14,N,690)+t(333,76,r,143,14,N,690)+rule(92)
    for(const [j,c]of [[0,N],[1,J]]){
      const y=137+j*117
      s+=t(43,y+9,j===0?u:v,73,13.5,c,670)
      s+=pair(163,y,p[2+j*2],135,c)+pair(333,y,p[3+j*2],144,c)
      s+=conn('M160 '+(y+40)+'C160 '+(y+78)+' 333 '+(y+78)+' 333 '+(y+40),333,y+40,-90,c)
      if(j===0)s+=path('M14 218H410',G,1,.9,'4 6')
    }
    s+=merge(338,378)+pair(212,403,p[6],392,I)
    return [s,449]
  }
  if(kind==='trend'){
    // Diagram of the two differences. Slopes represent a maintained assumption.
    count(6)
    const [before,after]=words(p[0]),[treated,control]=words(p[1]),[actual,missing]=words(p[2])
    s+=t(80,72,before,138,14,F,650)+t(283,72,after,170,14,F,650)
    s+=path('M82 83V311M281 83V311',G,1.1,1,'4 4')
    s+=patch('M82 149L281 103V199Z',J,.09)
    s+=t(75,132,treated,140,14,N,680)+t(75,230,control,140,14,J,680)
    s+=path('M82 149L281 103',N,2.5)+path('M82 149L281 199',N,1.9,.87,'6 5')+path('M82 248L281 298',J,2.5)
    s+=circle(82,149,4,N)+circle(281,103,4,N)+ring(281,199,4,N)+circle(82,248,4,J)+circle(281,298,4,J)
    s+=path('M292 103H299V199H292',O,1.5)+t(310,157,p[3],104,14,O,680,'start')
    s+=t(310,109,actual,105,13.4,N,540,'start')+t(310,204,missing,105,13.4,N,540,'start')
    s+=path('M179 268V180',F,1.3,.72,'3 5')+tip(179,180,-90,F)+pill(179,225,'借用变化量',J,146)
    s+=rule(329)+pair(212,357,p[4],390,N)+rule(401)+pair(212,431,p[5],390,O)
    return [s,475]
  }
  if(kind==='discontinuity'){
    count(6)
    const [l,r]=words(p[0]),[a,b]=words(p[1])
    s+=box(14,57,198,201,N,3,.052)+box(212,57,198,201,J,3,.052)
    s+=t(113,84,l,175,15,N,690)+t(311,84,r,175,15,J,690)
    s+=path('M212 55V266',F,1.2,.8,'3 4')+path('M32 152Q114 117 212 124',N,2.4)+path('M212 204Q310 211 391 163',J,2.4)
    s+=ring(212,124,4,N)+ring(212,204,4,J)
    s+=path('M200 124H188V204H200',O,1.6)+t(175,169,p[2],146,13,O,650,'end')
    s+=conn('M35 238H204',204,238,0,N)+conn('M391 238H220',220,238,180,J)
    s+=t(116,226,a,164,12.7,N,620)+t(311,226,b,164,12.7,J,620)
    s+=t(212,285,p[3],376,13.2,F,540)
    s+=rule(304)+pair(212,334,p[4],390,N)+rule(377)+pair(212,408,p[5],390,O)
    return [s,454]
  }
  if(kind==='synthesis'){
    count(7)
    const [a,b,c]=words(p[0],3)
    for(const [i,txt]of [a,b,c].entries()){
      const x=[77,212,347][i]
      s+=t(x,76,txt,129,13.7,N,650)
      s+=path('M'+x+' 91Q'+x+' 124 212 129',N,i===1?1.5:1.4,.86)
    }
    s+=dot(212,128,N)+pill(212,161,p[1],N,311)+pair(212,197,p[2],390,N)
    s+=conn('M212 233V298',212,298,90,J)+pill(212,269,p[3],J,320)
    s+=pair(212,325,p[4],394,J)+rule(367)+half(400,p[5],p[6],N,J)+merge(433,464)
    return [s,484]
  }
  if(kind==='compliance'){
    count(6)
    const [a,b]=words(p[0])
    s+=t(91,72,a,156,15,N,670)+t(335,72,b,157,15,J,670)
    for(let i=0;i<3;i++){
      const [l,m,r]=words(p[i+1],3),y=117+69*i,c=i===1?J:F
      if(i===1)s+=box(9,y-23,406,49,J,8,.08)
      s+=t(70,y+5,l,111,14.3,c,660)+t(354,y+5,r,111,14.3,c,660)
      s+=path('M132 '+y+'H290',c,1.6,.8,i===1?'':'3 4')+tip(290,y,0,c)+pill(210,y+4,m,c,137)
    }
    s+=rule(290)+half(322,p[4],p[5])+merge(357,397)
    s+=t(212,425,'分子与分母消去同一个人群占比',392,15.6,I,670)
    return [s,448]
  }
  if(kind==='sieve'){
    count(7)
    s+=pair(212,73,p[0],393,N,'middle',true)+fork(110,159)
    s+=half(186,p[1],p[2])
    for(const [i,c]of [[0,N],[1,J]]){
      const x=106+i*212
      s+=patch('M'+(x-91)+' 235h182l-58 65h-66Z',c,.075)
      s+=down(x,222,311,c)
    }
    const [l,r]=words(p[3])
    s+=pill(106,266,l,N,190)+pill(318,266,r,J,190)+half(337,p[4],p[5])+merge(373,411)
    s+=pair(212,436,p[6],390,N)
    return [s,480]
  }
  if(kind==='truncate'){
    count(6)
    // Standard normal, cut at zero. The conditional mean is sqrt(2/pi).
    const x=v=>+(212+55*v).toFixed(2), y=v=>+(220-127*Math.exp(-v*v/2)).toFixed(2)
    const curve=(a,b)=>Array.from({length:b-a+1},(_,i)=>(i?'L':'M')+x((i+a)/20)+' '+y((i+a)/20)).join('')
    const mean=x(Math.sqrt(2/Math.PI))
    s+=patch(curve(-68,0)+'V220H25Z',N,.075)+patch(curve(0,68)+'V220H212Z',J,.19)
    s+=path(curve(-68,68),N,2.25)+path('M16 220H408',F,1.2)+path('M212 77V231',N,1.4,'1','4 4')
    s+=path('M'+mean+' 220V115Q'+mean+' 99 276 99H401',J,1.6)+dot(mean,220,J)
    s+=t(337,89,p[0],144,13,J,670)+t(205,248,p[1],200,13.3,N,640)+t(351,248,p[2],110,13.2,F,530)
    const [l,r]=words(p[3])
    s+=t(163,204,l,73,13.5,N,625)+t(284,204,r,54,13.5,J,625)
    s+=rule(272)+pair(212,300,p[4],392,N)+down(212,337,373,O)+pair(212,398,p[5],392,J)
    return [s,442]
  }
  if(kind==='rollout'){
    count(6)
    const [l,r]=words(p[0]),cols=words(p[1],3),[off,on]=words(p[2])
    for(let j=0;j<3;j++){
      const x=82+j*109
      s+=t(x+52,76,cols[j],97,14.2,N,670)
      for(let i=0;i<2;i++){
        const y=93+61*i,active=j>i,c=active?O:J
        s+=box(x,y,104,53,c,5,active?.1:.12)+t(x+52,y+32,active?on:off,99,13.4,c,650)
      }
    }
    s+=t(41,125,l,70,13.5,N,650)+t(41,186,r,70,13.5,N,650)
    s+=path('M348 219V236H178',O,1.65)+tip(178,236,180,O)+t(93,240,p[3],146,13.4,O,670)
    s+=rule(261)+pair(212,291,p[4],390,J)+rule(337)+pair(212,367,p[5],390,O)
    return [s,411]
  }
  if(kind==='folds'){
    count(6)
    const heads=words(p[0],3),[fit,test]=words(p[1])
    for(let j=0;j<3;j++){
      const x=75+j*113
      s+=t(x+51,72,heads[j],99,14,N,665)
      for(let i=0;i<3;i++){
        const y=88+i*51,c=i===j?J:N
        if(j===0)s+=t(38,y+28,'第'+(i+1)+'轮',60,13.1,F,550)
        s+=box(x,y,106,44,c,6,i===j?.16:.055)+t(x+53,y+28,i===j?test:fit,98,13.4,c,i===j?675:500)
      }
    }
    s+=t(212,264,p[2],391,13.5,J,590)+rule(282)+half(310,p[3],p[4])+merge(348,385)
    s+=pair(212,413,p[5],390,I)
    return [s,458]
  }
  if(kind==='cap'){
    count(5)
    const [a,b]=words(p[0])
    // x = V/F from 0 to 1.75. y = payment/F, same scale for both claims.
    s+=t(20,72,p[1],394,13.6,F,550,'start')+path('M46 92V269H402',F,1.2)+tip(403,269,0,F)
    s+=patch('M46 269L238 125H382V269Z',N,.065)+patch('M238 269H382V161Z',J,.13)
    s+=path('M46 125H238V269',F,1,.7,'4 4')+t(30,130,'F',27,13.6,F)
    s+=path('M46 269L238 125H382',N,2.6)+path('M46 269H238L382 161',J,2.65)
    s+=dot(238,125,N)+dot(238,269,J)+t(305,111,a,193,13.5,N,650)
    s+=t(359,238,b,89,13.2,J,650)+t(39,289,'0',26,13.3,F)
    s+=t(235,291,'面额 F',89,13.3,F,650)+t(356,291,p[2],110,13.4,F,535)
    s+=rule(313)+pair(212,341,p[3],394,N)+rule(382)+pair(212,410,p[4],394,J)
    return [s,453]
  }
  if(kind==='turn'){
    // Two earlier choices lead to different feasible actions later.
    count(7)
    const [l,r]=words(p[1]), [a,b]=words(p[4])
    s+=pair(212,71,p[0],391,N,'middle',true)
    s+=fork(111,171,N,O)+pill(103,134,l,N,179)+pill(321,134,r,O,179)
    s+=half(196,p[2],p[3],N,O)
    s+=down(106,232,308,N)+down(318,232,308,O)
    s+=pill(106,271,a,N,190)+pill(318,271,b,O,190)+half(330,p[5],p[6],N,O)
    return [s,376]
  }
  if(kind==='ladder'){
    count(6)
    const [a,b,c]=words(p[0],3)
    const [l,r]=words(p[1])
    // Ordered cutoffs with partitions. Distances have no cardinal interpretation.
    s+=t(212,74,p[2],390,13.7,F,580)
    const x=[9,143,279,414]
    for(let i=0;i<3;i++){
      const col=[N,J,O][i]
      s+=box(x[i]+2,99,x[i+1]-x[i]-4,51,col,5,.094)+t((x[i]+x[i+1])/2,130,[a,b,c][i],124,14.1,col,690)
    }
    s+=path('M12 161H410',F,1.5)+tip(412,161,0,F)+ring(143,161,4.3,N)+ring(279,161,4.3,J)
    s+=t(143,188,l,131,13.2,N,650)+t(279,188,r,133,13.2,J,650)
    s+=rule(212)
    for(let i=0;i<3;i++){
      const [a,b]=words(p[i+3]),col=[N,J,O][i],y=245+57*i
      s+=legend(22,y,a,col,105)+t(143,y,b,268,13.5,I,510,'start')
    }
    return [s,392]
  }
  if(kind==='slope'){
    // For a positive affine conditional relation, not an empirical scatter plot.
    count(6)
    const [l,r]=words(p[0])
    s+=t(16,73,p[1],393,13.8,N,630,'start')
    s+=path('M38 88V266H406',F,1.15)+tip(405,266,0,F)+tip(38,87,-90,F)
    s+=patch('M110 210H310V130Z',J,.085)+path('M53 232.8L381 101.6',N,2.1)
    s+=path('M110 266V210H310V266M38 130H310M38 210H110',F,1.1,.75,'3 4')
    s+=path('M310 210V130',J,2.4)+dot(110,210,N)+dot(310,130,N)
    s+=t(92,284,l,142,13.3,N,650)+t(309,284,r,168,13.3,N,650)
    s+=t(321,174,p[2],92,13,J,650,'start')+t(209,237,p[3],170,13.3,N,670)
    s+=rule(308)+pair(212,339,p[4],385,N)+rule(382)+pair(212,412,p[5],385,J)
    return [s,458]
  }
  if(kind==='forked'){
    // An observed relation can arise from two different causal routes.
    count(7)
    s+=half(79,p[0],p[1],N,O)
    const[a,b]=words(p[2])
    s+=down(106,116,188,N)+down(318,116,188,O,'5 5')
    s+=pill(106,157,a,N,188)+pill(318,157,b,O,188)
    s+=half(215,p[3],p[4],N,O)+merge(251,297,N,O)
    s+=pair(212,328,p[5],395,I,'middle',true)+rule(368)+pair(212,398,p[6],389,J)
    return [s,445]
  }
  if(kind==='bequest'){
    count(5)
    // The vertical coordinate is x'-x. Piecewise-linear example specified in the text.
    const f=x=>x<=4?1.2-.4*x:x<=7?.2*x-1.2:3-.4*x
    const px=x=>40+x*39,py=x=>+(211-101*f(x)).toFixed(2)
    s+=t(18,72,p[0],386,13.5,F,610,'start')
    s+=box(px(4),91,px(6)-px(4),198,O,0,.08)
    s+=path('M40 91V290M25 211H405',F,1.3)+tip(405,211,0,F)
    s+=path('M196 92V290M313 105V288',F,1,.75,'3 4')
    s+=path('M40 89.8L196 251.4L313 190.8L391 271.6',N,2.2)
    for(const x of [3,6,7.5])s+=ring(px(x),py(x),4.3,x===6?O:J)
    s+=t(148,121,'入学门槛',82,13.3,N,670)+t(274,124,'家族分界',93,13.3,O,670)
    s+=path('M196 128V150M274 134V197',O,1.4,.93,'3 4')+tip(274,198,90,O)
    s+=t(97,236,'遗赠减少',96,13.4,O,625)+t(100,100,'遗赠增加',86,13.4,J,625)
    s+=t(196,310,'f = 4',68,13.3,N,650)+t(274,310,'g = 6',66,13.3,O,650)+t(353,310,'继承额',71,13.3,F,580)
    s+=rule(331)
    for(let i=0;i<3;i++){
      const [a,b]=words(p[i+1]),y=361+41*i
      s+=legend(19,y,a,[N,O,J][i],118)+t(162,y,b,248,13.45,I,530,'start')
    }
    s+=t(212,482,p[4],388,13,F,485)
    return [s,503]
  }
  if(kind==='momentum'){
    // Hong & Stein, Appendix B, rounded phi. Draw the cumulative responses, not an interpolated icon.
    count(5)
    const a=[],b=[],u=i=>42+7.42*i,v=x=>+(291-x*135).toFixed(2)
    for(let i=0;i<=48;i++){
      b[i]=Math.min(1,(i+1)/12)
      a[i]=b[i]+.2605*((a[i-1]||0)-(a[i-13]||0))
    }
    check(Math.abs(a[12]-1.342)<.0002 && Math.max(...a)===a[12],'Impulse response peak')
    const line=r=>r.map((x,i)=>(i?'L':'M')+u(i).toFixed(2)+' '+v(x)).join('')
    s+=legend(32,71,p[0],N,162)+legend(222,71,p[1],J,177)
    s+=path('M42 93V291H402',F,1.2)+path('M42 156H402',F,1,.75,'3 4')
    s+=t(30,161,'1',16,13,F,600,'end')+t(30,295,'0',16,13,F,600,'end')
    for(const k of [0,12,24,36,48])s+=path('M'+u(k)+' 291v4',F,1.05)+t(u(k),313,String(k),31,13,F)
    s+=patch(line(a.slice(0,23))+'L'+u(22)+' 156L'+u(11)+' 156Z',N,.062)
    s+=path(line(b),J,1.9,.94,'6 4')+path(line(a),N,2.2)+ring(u(12),v(a[12]),4,O)
    s+=path('M138 110H162',O,1.2)+t(170,115,'峰值 1.342',110,14,O,700,'start')
    s+=path('M131 117V291',O,1,.59,'3 5')
    s+=t(307,143,'长期变动为一单位',177,13,J,650)
    s+=t(212,337,p[2],378,13.2,F,520)+rule(351)
    s+=pair(212,381,p[3],390,N)+rule(425)+pair(212,456,p[4],386,J)
    return [s,501]
  }
  if(kind==='combine'){
    // Two quantities define a baseline. A third is interpreted relative to it.
    count(7)
    s+=half(83,p[0],p[1])+pill(212,95,p[2],N,52)+merge(117,163)
    s+=banner(189,p[3],N)
    const [a,b]=words(p[4])
    s+=conn('M161 229Q106 242 106 292',106,292,90,N)
    s+=pair(318,260,p[5],182,O)+pill(106,321,a,N,184)+pill(318,321,b,O,184)
    s+=down(318,291,300,O)+merge(343,382)
    s+=pair(212,412,p[6],392,J,'middle',true)
    return [s,459]
  }
  if(kind==='signed'){
    // Draw two signed estimates against the same zero. Preserve the decimal precision supplied.
    count(7)
    const values=words(p[1])
    check(values.every(v=>/^-?[0-9]+(\.[0-9]+)?$/.test(v))&&Math.max(...values.map(Math.abs))>0,'Numeric pair required')
    s+=pair(212,75,p[0],390,N,'middle',true)+path('M212 119V298',F,1.25)
    const labels=words(p[2]),max=Math.max(...values.map(Math.abs))
    for(let i=0;i<2;i++){
      const v=+values[i],c=i?O:N,width=Math.abs(v)/max*116,y=167+i*83,x=212+v/max*116
      s+=path('M212 '+y+'H'+(v<0?396:28),F,.9,.55,'2 5')
      s+=box(Math.min(x,212),y-6,width,12,c,2,.23)+ring(x,y,4.5,c)
      s+=t(x+(v>=0?9:-9),y+5,values[i].replace('-','−'),69,14,c,690,v>=0?'start':'end')
      s+=t(v<0?232:192,y-17,labels[i],166,14,c,680,v<0?'start':'end')
    }
    const [a,b]=words(p[3])
    s+=t(108,301,a,176,13.5,F,580)+t(316,301,b,176,13.5,F,580)+t(212,318,'0',29,14,F)
    s+=rule(336)+half(366,p[4],p[5],N,O)+rule(410)+pair(212,440,p[6],386,J)
    return [s,487]
  }
  if(kind==='frontiers'){
    // Two limits restrict the same interval. Whichever comes first binds.
    count(7)
    const [l,r]=words(p[0]),[u,v]=words(p[1]),[f,g]=words(p[2])
    s+=t(21,69,l,172,13.3,F,600,'start')+t(402,69,r,183,13.3,F,600,'end')
    s+=conn('M34 83H396',396,83,0,F)
    for(let i=0;i<2;i++){
      const y=i*150+130
      s+=t(150,y,i?g:f,151,14.5,i?O:N,690)+t(290,y,i?f:g,122,14.5,i?N:O,690)
      s+=box(25,y+18,374,24,J,4,.13)+box(25,y+18,125,24,N,4,.85)
      s+=t(86,y+35,u,110,13.6,P,650)+t(217,y+35,v,119,13.6,J,650)
      for(const x of [150,290]){
        const c=(x===150)!==!!i?N:O
        s+=path('M'+x+' '+(y+6)+'v43',c,1.4,.9,x===150?'':'3 4')+ring(x,y+18,3.5,c)
      }
      s+=pair(212,y+74,p[3+i],393,i?O:N)
    }
    s+=rule(248)+rule(397)+pair(212,428,p[5],386,J)+t(212,482,p[6],389,13,F,510)
    return [s,502]
  }
  if(kind==='exposure'){
    // Age at transition changes time in a second environment, holding the observation end fixed.
    count(7)
    const [a,b]=words(p[0]),[l,r]=words(p[1]),[early,late]=words(p[2])
    s+=legend(33,74,a,N,152)+legend(219,74,b,J,170)
    s+=t(22,117,l,125,13.5,F,580,'start')+t(402,117,r,147,13.5,F,580,'end')
    s+=box(145,137,130,163,O,1,.075)
    for(let i=0;i<2;i++){
      const x=145+130*i,y=161+106*i
      s+=path('M24 '+y+'H'+x,N,5.5,.83)+path('M'+x+' '+y+'H400',J,5.5,.86)
      s+=ring(x,y,6,O)+t(x,y-15,i?late:early,118,14,O,680)
    }
    s+=path('M145 174V264 M275 171V234',O,1,.87,'3 4')
    s+=conn('M147 200H273',273,200,0,O)+tip(147,200,180,O)
    s+=t(210,223,p[3],121,13.2,O,630)
    s+=t(212,318,p[4],389,13.2,F,510)+rule(338)
    s+=pair(212,369,p[5],382,N)+rule(411)+pair(212,443,p[6],386,J)
    return [s,493]
  }
  if(kind==='cancel'){
    // The middle transaction enters once as a debit and once as a credit.
    count(7)
    const titles=words(p[0]),q=words(p[1]),r=words(p[2])
    for(let i=0;i<2;i++){
      const y=87+137*i
      s+=t(20,y,titles[i],373,14.4,I,640,'start')
      for(let j=0;j<2;j++){
        const x=107+210*j,c=i+j===1?J:N
        s+=box(x-90,y+15,180,46,c,7,.091)+t(x,y+44,(j?'− ':'+ ')+(i?r:q)[j],173,15.2,c,680)
      }
    }
    s+=conn('M107 152C107 207 396 171 320 235',320,235,137,N)
    s+=pill(218,184,p[3],N,181)
    s+=path('M19 307H405',G,1.2)+banner(350,p[4],J)
    s+=fork(391,431,J,O)+half(456,p[5],p[6],J,O)
    return [s,505]
  }
  if(kind==='netting'){
    count(7)
    const [a,b]=words(p[0])
    s+=t(212,73,p[1],384,13.6,F,530)
    s+=circle(64,205,48,N,.066)+circle(360,205,48,J,.079)
    s+=t(64,211,a,87,17,N,710)+t(360,211,b,87,17,J,710)
    s+=conn('M65 150C81 99 331 99 359 150',359,150,59,N)
    s+=pill(212,116,p[2],N,230)
    s+=conn('M360 260C344 313 93 313 65 260',65,260,-117,J)
    s+=pill(212,301,p[3],J,231)
    s+=t(212,194,p[4],194,14,O,675)
    s+=conn('M120 219H304',304,219,0,O)
    s+=rule(339)+pair(212,371,p[5],389,N)+rule(413)+pair(212,445,p[6],389,J)
    return [s,492]
  }
  if(kind==='reservoir'){
    // A stock changes by inflow minus outflow during the same interval.
    count(7)
    const [x,y]=words(p[0]),[u,v]=words(p[3])
    s+=half(85,p[1],p[2],N,O)+down(106,123,205,N)
    s+=conn('M318 205V121',318,121,-90,O)
    s+=pill(106,164,x,N,179)+pill(318,164,y,O,178)
    s+=path('M31 192V300Q31 315 46 315H378Q393 315 393 300V192',J,1.8)
    s+=patch('M33 219Q71 206 106 221T180 223T263 221T340 221L391 215V303Q391 314 378 314H44Q33 314 33 303Z',J,.085)
    s+=pair(212,260,p[4],342,J,'middle',true)
    s+=fork(315,368,N,O)+pill(99,342,u,N,168)+pill(325,342,v,O,164)
    s+=half(394,p[5],p[6],N,O)
    return [s,445]
  }
  if(kind==='intervals'){
    // Point estimates with 1.96 SE half-widths. Label units and whether SE were reconstructed.
    count(7)
    const z=p.slice(0,3).map(d=>{
      const [label,b,se]=words(d,3)
      check(Number.isFinite(+b)&&+se>0&&Number.isFinite(+se),'Provide coefficient and SE')
      return {label,b:+b,v:b,se:+se,lo:+b-1.96*se,hi:+b+1.96*se}
    })
    const min=Math.min(0,...z.map(d=>d.lo)),max=Math.max(0,...z.map(d=>d.hi))
    const x=v=>+(117+(v-min)*230/(max-min)).toFixed(2)
    s+=t(16,75,p[3],391,13.7,F,580,'start')+path('M'+x(0)+' 94V286',F,1,.89,'3 4')
    for(const [i,d]of z.entries()){
      const y=123+i*63,c=[N,O,J][i],a=x(d.lo),b=x(d.hi)
      s+=t(16,y+5,d.label,92,13.5,c,665,'start')
      s+=path('M'+a+' '+y+'H'+b,c,2.4)+path('M'+a+' '+(y-6)+'v12M'+b+' '+(y-6)+'v12',c,1.4)
      s+=circle(x(d.b),y,5.4,P,1,c,2.2)+circle(x(d.b),y,2,c)
      s+=t(405,y+5,d.v.replace('-','−'),51,13.55,c,670,'end')
    }
    s+=t(x(0),304,'0',56,13,F,630)+t(212,331,p[4],395,13.2,F,500)+rule(347)
    s+=pair(212,378,p[5],388,N)+rule(422)+pair(212,452,p[6],396,J)
    return [s,498]
  }
  if(kind==='float'){
    // Amount and duration are two independent determinants of funding cost.
    count(7)
    const [early,late]=words(p[1]),[a,b]=words(p[2])
    s+=t(20,74,p[0],385,13.7,F,560,'start')
    s+=box(89,138,236,147,N,0,.092)
    s+=path('M41 100V285H403',F,1.25)+tip(41,100,-90,F)+tip(403,285,0,F)
    s+=path('M42 285H89V138H325V285H393',N,2.1)
    s+=ring(89,138,4.4,N)+ring(325,138,4.4,N)
    s+=conn('M94 112H320',320,112,0,O)+tip(94,112,180,O)
    s+=pill(207,116,a,O,163)
    s+=t(64,192,b,40,13.3,N,690)
    s+=pair(207,201,p[3],220,N)
    s+=path('M43 285H395',J,2.5,.95,'6 5')
    s+=t(90,310,early,131,13.7,N,620)+t(323,310,late,148,13.7,N,620)
    s+=legend(28,342,p[4],J,365)
    s+=rule(360)+pair(212,390,p[5],388,N)+rule(432)+pair(212,462,p[6],391,O)
    return [s,511]
  }
  if(kind==='entry'){
    // Ebrill et al., Eq. 11.1 against a turnover tax under stated costs.
    count(6)
    s+=legend(20,73,p[0],N,183)+legend(224,73,p[1],J,176)
    const X=q=>+(44+3.43*q).toFixed(1),Y=z=>+(217-.18*z).toFixed(2)
    s+=t(43,104,p[2],362,13.2,F,560,'start')
    s+=path('M44 122V342M31 217H398',F,1.2)+tip(398,217,0,F)
    s+=box(X(620/12),123,X(77.5)-X(620/12),216,O,0,.06)
    for(const [i,[m,c]]of [[12,620],[6,465]].entries()){
      const col=i?J:N,x=X(c/m)
      s+=path('M44 '+Y(-c)+'L387 '+Y(m*100-c),col,2.1)
      s+=path('M'+x+' 218V345',col,1.2,.82,'4 4')+ring(x,217,4.3,col)
      s+=t(x,364,i?'7.75':'5.17',66,13,col,670)
    }
    s+=t(22,221,'0',22,13,F,590)+t(47,364,'0',28,13,F,590)+t(386,364,'10',36,13,F,610)
    s+=t(120,148,'登记净收益为正',149,13,N,650)+t(123,242,'登记净收益为负',142,13,O,650)
    s+=t(212,393,p[3],393,13,F,510)+rule(409)+pair(212,439,p[4],391,N)+rule(478)+pair(212,508,p[5],390,J)
    return [s,552]
  }
  if(kind==='survey'){
    // Two questions with overlapping but not necessarily identical respondent groups.
    count(7)
    const [a,b,c]=words(p[0],3),legendY=79
    s+=legend(18,legendY,a,N,95)+legend(141,legendY,b,O,110)+legend(287,legendY,c,F,108)
    let n
    for(let i=0;i<2;i++){
      const [row,...counts]=words(p[i+1],4),total=counts.reduce((q,v)=>q+Number(v),0)
      check(total>0&&(!i||total===n)&&counts.every(v=>/^[1-9]\d*$/.test(v)),'Same population required')
      n=total
      const y=i*104+116
      s+=t(21,y,row,378,14.5,I,690,'start')
      let xx=23
      for(const [j,v]of counts.entries()){
        const w=378*Number(v)/n,col=[N,O,F][j]
        check(w>=24,'Segment too short for '+v)
        s+=box(xx,y+13,w-2,39,col,3,j===2?.065:.125)+t(xx+(w-2)/2,y+39,v,w-3,15,col,670)
        xx+=w
        if(j===1)s+=path('M23 '+(y+58)+'v5H'+(xx-2)+'v-5',N,1.2)
      }
    }
    s+=t(212,317,p[3],390,13.4,F,550)+rule(336)
    s+=half(369,p[4],p[5])+rule(412)+pair(212,443,p[6],391,N)
    return [s,488]
  }
  if(kind==='means'){
    // Reference values for six dimensions on a common [0,1] scale.
    count(7)
    const labels=words(p[1],6),vals=words(p[2],6)
    s+=t(21,73,p[0],387,13.6,F,540,'start')
    for(let i=0;i<6;i++){
      const y=109+i*32,v=+vals[i],c=i===5?O:N
      check(v>=0&&v<=1,'Common zero to one scale')
      s+=t(102,y+5,labels[i],90,13.7,c,610,'end')+path('M119 '+y+'H358',G,1)
      s+=path('M119 '+y+'H'+(119+239*v),c,4,.54)+ring(119+239*v,y,4,c)
      s+=t(399,y+5,vals[i],37,13.4,c,630,'end')
    }
    s+=rule(293)+pair(212,325,p[3],382,N)+down(212,359,418,J)+pill(212,391,p[4],J,304)
    s+=pair(212,445,p[5],389,J)+t(212,502,p[6],390,13,F,530)
    return [s,523]
  }
  if(kind==='overlap'){
    // Schematic distributions, not estimated densities. Cutoffs have numerical positions.
    count(7)
    const [l,r]=words(p[1]),[aa,bb]=words(p[2])
    const a=+aa,b=+bb
    check(a>0&&a<b&&b<1,'Interior overlap interval')
    const X=q=>+(26+372*q).toFixed(2)
    s+=t(18,72,p[0],391,13.5,F,540,'start')+legend(31,108,l,N,165)+legend(229,108,r,J,162)
    for(let i=0;i<2;i++){
      const c=i?J:N
      const d='M26 263'+Array.from({length:101},(_,k)=>{
        const q=k/100,x=i?1-q:q
        return 'L'+X(q)+' '+(263-1230*x*(1-x)**3).toFixed(1)
      }).join('')
      s+=patch(d+'Z',c,.085)+path(d,c,1.95)
    }
    s+=path('M26 263H398',F,1.2)
    for(const [v,w] of [[a,aa],[b,bb]]){
      s+=path('M'+X(v)+' 125V267',O,1.45,.88,'4 4')+ring(X(v),263,3.4,O)+t(X(v),290,w,72,13,O,645)
    }
    s+=box(26,128,X(a)-26,134,O,0,.06)+box(X(b),128,398-X(b),134,O,0,.06)
    s+=t(212,289,p[3],Math.min(201,372*(b-a)-80),13.4,N,660)
    s+=t(212,323,p[4],390,13,F,560)+rule(338)+pair(212,370,p[5],389,N)+rule(413)+pair(212,444,p[6],386,J)
    return [s,488]
  }
  if(kind==='paired'){
    // Two readings for the same population, under two definitions.
    count(7)
    const [a,b]=words(p[0])
    if(custom.parts.at(-1).startsWith('分算~'))s+=pill(84,76,a,F,144)+pill(338,76,b,F,144)
    else s+=legend(30,76,a,N,163)+legend(220,76,b,J,175)
    s+=path('M83 121H338M83 263H338',F,.9,.7,'4 5')
    const [l,h]=words(p[1]).map(Number)
    check(l<h,'Scale range')
    const y=q=>+(263-(q-l)/(h-l)*142).toFixed(2)
    for(const q of [h,l])s+=t(57,y(q)+5,''+q,48,13.1,F,530,'end')
    for(let i=0;i<2;i++){
      const [label,v,w]=words(p[2+i],3),j=i?J:N
      check(+v>=l&&+v<=h&&+w>=l&&+w<=h,'Observations outside range')
      s+=path('M84 '+y(+v)+'L338 '+y(+w),j,2.1)+ring(84,y(+v),4.7,j)+ring(338,y(+w),4.7,j)
      s+=t(68,y(+v)+4,v,54,13.2,j,660,'end')+t(352,y(+w)+4,w,58,13.2,j,660,'start')
      s+=pill(208,5+(y(+v)+y(+w))/2,label,j,146)
    }
    s+=t(212,300,p[4],385,13.35,F,550)+rule(320)+pair(212,349,p[5],386,N)+rule(392)+pair(212,424,p[6],386,J)
    return [s,467]
  }
  if(kind==='expand'){
    count(7)
    // One unit can be resolved into finer observational units.
    for(let i=0;i<3;i++){
      const y=81+i*131,m=[N,J,O][i]
      if(i>0)s+=down(76,y-61,y-32,m)
      for(let r=0;r<(i===2?4:1);r++)for(let k=0;k<(i?5:1);k++){
        const w=i?18:102,h=i===2?9:48
        s+=box(25+k*21,y-15+r*13,w,h,m,3,(r===0&&k===1)?.82:i?(.15+.035*(k+r)):.26)
      }
      s+=pair(154,y,p[i],250,m,'start')
      if(i<2)s+=t(158,y+75,p[i+3],242,13.4,F,595,'start')
    }
    s+=rule(404)+pair(212,432,p[5],388,N)+t(212,491,p[6],383,13,F,500)
    return [s,514]
  }
  if(kind==='marginal'){
    count(7)
    const [a,b]=words(p[1]),[l,r]=words(p[2])
    s+=t(22,73,p[0],385,14.7,I,680,'start')
    s+=path('M40 96V292H399',F,1.15)+tip(40,96,-90,F)+tip(399,292,0,F)
    const y=x=>292-8.85*Math.sqrt(x-40)
    const points=Array.from({length:178},(_,k)=>[40+2*k,y(40+2*k).toFixed(1)])
    s+=patch('M'+points.join('L')+'V292H40Z',N,.043)
    s+=path('M'+points.join('L'),N,2.3)
    for(const [x,c,v,k] of [[40,N,a,l],[242,O,b,r]]){
      const j=x+130,i=y(x),h=y(j),m=(h+i)/2
      s+=patch('M'+x+' '+i+'L'+j+' '+h+'V'+i+'Z',c,.122)
      s+=path('M'+x+' '+i+'H'+j+'V'+h,c,1.65,.98,'4 4')
      s+=path('M'+x+' '+i+'V292M'+j+' '+h+'V292',c,1,.65,'3 4')+dot(j,h,c)+dot(x,i,c)
      s+=path('M'+x+' 301v6h130v-6',c,1.6)
      s+=t(x+65,328,k,158,13.6,c,630)
      if(x===40)s+=pill(102,m+8,v,c,124)
      else s+=path('M372 '+m+'h16v73H361',c,1.35)+pill(312,m+78,v,c,135)
    }
    s+=t(212,359,p[3],395,13.2,F,570)+rule(378)+half(406,p[4],p[5],N,O)+banner(472,p[6],J)
    return [s,522]
  }
  if(kind==='loci'){
    count(7)
    const [l,r]=words(p[0]),[downward,upward]=words(p[1])
    s+=legend(28,79,l,O,155)+legend(239,79,r,J,157)
    s+=path('M58 105V309M48 209H392',F,1.1)+tip(58,105,-90,F)+tip(392,209,0,F)
    s+=t(72,118,p[2],273,13.6,F,590,'start')+t(31,214,'0',18,14,F,640)
    for(const [i,c]of [[0,O],[1,N],[2,J]]){
      const x=127+i*93, y=209
      s+=path('M'+(x-57)+' 141L'+(x+57)+' 277',c,i===1?1.5:2,.95,i===1?'5 4':'')
      s+=path('M'+x+' 209V302',c,1,.64,'3 4')+ring(x,209,5,c)+dot(x,209,c)
      if(i!==1)s+=conn('M220 292H'+x,x,292,i===0?180:0,c)
      s+=t(x,323,i===1?p[3]:i===0?downward:upward,93,13.1,c,620)
    }
    s+=t(212,351,p[4],398,13.7,F,540)+rule(368)+half(397,p[5],p[6],O,J)
    return [s,443]
  }
  if(kind==='pareto'){
    count(7)
    const [x,y]=words(p[0]),[a,b,c]=words(p[1],3)
    s+=path('M41 91V319H398',F,1)+tip(41,91,-90,F)+tip(398,319,0,F)+t(35,76,y,315,14,F,600,'start')+t(388,346,x,370,14,F,600,'end')
    s+=patch('M42 136Q106 105 164 123Q278 157 324 230Q350 273 300 317H42Z',J,.052)
    s+=path('M42 192Q88 156 129 174Q284 236 221 317',N,2.2)+path('M42 136Q106 105 164 123Q278 157 324 230Q350 273 300 317',J,2.4)
    for(const [xx,yy,k,z,col]of [[164,123,a,100,J],[324,230,b,205,O],[129,174,c,198,N]]){
      s+=path('M41 '+yy+'H'+xx+'V319',col,1,.55,'4 5')+ring(xx,yy,5.8,col)+dot(xx,yy,col)
      s+=t(col===O?365:col===N?91:xx,z,k,88,14,col,690)
    }
    s+=conn('M135 166L158 132',158,132,-56,N)+conn('M179 116Q264 132 317 217',317,217,58,O,'4 4')
    s+=pill(285,128,p[2],O,151)+pill(147,262,p[3],N,173)+rule(366)+half(395,p[4],p[5],N,O)+banner(461,p[6],J)
    return [s,511]
  }
  if(kind==='adjust'){
    count(7)
    const [a,b]=words(p[0]),q=p.slice(1,3).map(x=>words(x,3))
    const max=Number(p[3])
    s+=legend(22,78,a,N,160)+legend(217,78,b,J,173)
    for(const [i,[k,x,z]]of q.entries()){
      const n=+x,g=+z,y=118+117*i
      check(n>0&&n<g&&g<=max,'Expected increasing, bounded percentages')
      s+=t(18,y,k,270,14.6,I,650,'start')+t(400,y,'相差 '+Number((g-n).toFixed(2))+' 个百分点',166,13.4,O,640,'end')
      for(const j of [0,1]){
        const l=319*(j?g:n)/max,h=y+26+j*32,c=j?J:N
        s+=box(24,h-7,319,14,c,3,.065)+box(24,h-7,l,14,c,2,.72)+dot(24+l,h,c)+t(40+l,h+5,(j?z:x)+'%',44,14,c,670,'start')
      }
      s+=rule(y+85)
    }
    s+=t(212,350,p[4],393,13.4,F,550)+banner(396,p[5],J)+pair(212,468,p[6],390,O)
    return [s,513]
  }
  if(kind==='clocks'){
    count(7)
    const [a,b,c]=words(p[0],3)
    s+=path('M40 93H391',F,1.25)+tip(391,93,0,F)
    for(const [x,k]of [[69,a],[211,b],[354,c]]){
      s+=dot(x,93,N)+t(x,76,k,124,14.2,N,650)
      s+=path('M'+x+' 103V378',G,.92,.95,'2 4')
    }
    s+=t(31,128,p[1],360,14.3,I,680,'start')
    s+=box(50,154,326,23,N,11,.08)+path('M69 166H354',N,2)+dot(69,166,N)+dot(354,166,N)+pill(212,170,p[2],N,256)
    s+=box(50,203,326,23,J,11,.08)+path('M69 215H354',J,2)+dot(69,215,J)+dot(354,215,J)+pill(212,219,p[3],J,256)
    s+=conn('M356 169q40 22 2 44',358,213,149,O,'3 4')+rule(251)
    s+=t(31,282,p[4],360,14.3,I,680,'start')
    s+=dot(69,316,N)+t(84,321,p[5],275,13.5,N,635,'start')+conn('M68 323C44 323 43 354 64 357',64,357,4,N)
    s+=box(50,347,326,23,J,11,.08)+path('M69 359H354',J,2)+dot(69,359,J)+dot(354,359,J)+pill(212,363,p[3],J,240)
    s+=banner(421,p[6],O)
    return [s,470]
  }
  if(kind==='slopes'){
    count(7)
    const [a,b]=words(p[0]),[l,r]=words(p[1]),[s1,s2]=words(p[2])
    const x=Number(s1),z=Number(s2)
    check(x>0&&z>x*1.35&&z<x*5,'Slopes must be ordered and distinct')
    s+=legend(20,78,a,N,171)+legend(222,78,b,J,173)
    s+=t(20,116,p[3],380,13.4,F,610,'start')
    s+=path('M58 138V288H396',F,1)+tip(58,138,-90,F)+tip(396,288,0,F)
    const h=288-128*x/z
    s+=patch('M70 288L309 '+h+'V160Z',J,.069)
    for(const [i,c]of [[0,N],[1,J]]){
      const y=i===0?h:160
      s+=path('M70 288L309 '+y,c,2.2)+dot(309,y,c)+t(327,y+5,i?s2:s1,70,14,c,660,'start')
    }
    s+=path('M309 288V160',F,1,.55,'3 4')+ring(70,288,4,N)+path('M318 163v'+(h-166),O,1.55)
    s+=t(69,312,l,128,13.4,F,610)+t(311,312,r,178,13.4,F,610)
    s+=t(212,344,p[4],395,13.5,F,530)+rule(360)+pair(212,390,p[5],388,J)+banner(454,p[6],O)
    return [s,502]
  }
  if(kind==='persist'){
    count(7)
    const [a,b]=words(p[0]),[l,r]=words(p[1])
    s+=t(22,78,p[2],384,14.3,I,680,'start')+t(105,115,a,170,13.6,F,590)+t(295,115,b,187,13.6,N,640)
    s+=box(181,126,217,155,N,7,.055)+path('M181 123V180M181 209V288',F,1,.67,'4 4')
    const time=[45,98,151,204,257,310,363]
    s+=path('M45 166H181V139H363',N,2.2)
    for(const [i,x] of time.entries()){
      s+=path('M'+x+' 176v5m0 26v67',F,.87,.27,'3 4')+dot(x,i<3?166:139,N)
    }
    s+=t(212,200,l,340,13.5,N,620)
    const v=[267,258,264,230,219,231,224]
    s+=path('M'+time.map((x,i)=>x+' '+v[i]).join('L'),O,2.15)
    for(const [i,x]of time.entries())s+=dot(x,v[i],O)
    s+=t(211,306,r,380,13.5,O,630)+rule(324)
    s+=half(354,p[3],p[4],N,O)+merge(389,422,N,O)+pair(212,449,p[5],392,J)+banner(513,p[6],N)
    return [s,565]
  }
  if(kind==='discount'){
    count(7)
    const [a,b]=words(p[0]),[e,f]=words(p[1])
    s+=legend(24,80,a,N,170)+legend(220,80,b,J,177)
    s+=t(28,116,p[2],375,14.1,I,650,'start')+path('M40 137V305H395',F,1.2)+tip(40,137,-90,F)+tip(395,305,0,F)
    s+=t(26,157,'1',19,13,F)+t(26,309,'0',19,13,F)
    const func=(x,k)=>305-153*(k?1/(1+x):Math.exp(-x)),pts=k=>Array.from({length:161},(_,i)=>[40+2.1*i,func(i*.025,k).toFixed(1)])
    s+=patch('M'+pts(1).join('L')+'L'+pts(0).reverse().join('L')+'Z',J,.09)
    for(let i=1;i<=4;i++)s+=path('M'+(40+i*84)+' 138V305',G,1,.93,'4 5')
    for(const [k,c]of [[0,N],[1,J]]){
      s+=path('M'+pts(k).join('L'),c,2.15)
      for(let i=0;i<=4;i++)s+=dot(40+i*84,func(i,k),c)
    }
    s+=t(45,330,e,151,13.4,F,610,'start')+t(375,330,f,200,13.4,F,610,'end')
    s+=t(212,360,p[3],395,13.3,F,520)+rule(379)+half(407,p[4],p[5])+banner(475,p[6],J)
    return [s,525]
  }
  if(kind==='tails'){
    count(7)
    const [a,b]=words(p[0]),[c,d]=words(p[1])
    s+=legend(28,77,a,N,161)+legend(233,77,b,O,167)+t(20,116,p[2],387,13.8,F,570,'start')
    const std=(x,m,v)=>299-6250/v*Math.exp(-((x-m)**2)/(2*v**2))
    for(const [m,v,col,i] of [[140,40,N,0],[208,57,O,1]]){
      const q=Math.round(m+1.645*v)
      const pts=Array.from({length:359},(_,j)=>[31+j,std(31+j,m,v).toFixed(2)])
      s+=patch('M31 299L'+pts.join('L')+'L389 299Z',col,.064)+patch('M'+q+' 299L'+pts.slice(q-31).join('L')+'L389 299Z',col,.24)
      s+=path('M'+pts.join('L'),col,2.15)
      s+=path('M'+q+' 172V299',col,1.35,.96,'4 4')+dot(q,std(q,m,v),col)
      s+=pill(q,160,i?d:c,col,92)
    }
    s+=path('M26 299H398',F,1.2)+tip(398,299,0,F)+conn('M206 318H302',302,318,0,O)
    s+=t(212,353,p[3],398,13.4,F,570)+rule(371)+half(401,p[4],p[5],N,O)+merge(438,466,N,O)+pair(212,492,p[6],395,J)
    return [s,537]
  }
  if(kind==='matrix'){
    count(7)
    const col=words(p[0],3)
    for(const [i,x]of [[0,91],[1,221],[2,352]])s+=t(x,79,col[i],115,14.6,F,660)
    s+=rule(95)
    for(let i=0;i<3;i++){
      const r=words(p[i+1],3),y=136+81*i,c=[N,J,O][i]
      s+=box(10,y-29,404,53,c,8,.05)+t(91,y+3,r[0],130,16,c,690)
      s+=path('M158 '+(y-15)+'v25M286 '+(y-15)+'v25',c,1.1,.29)
      s+=t(221,y+3,r[1],116,14.6,I,590)+t(352,y+3,r[2],113,14.6,I,590)
    }
    s+=rule(341)+half(367,p[4],p[5])+merge(402,437)+pair(212,465,p[6],392,I)
    return [s,512]
  }
  if(kind==='envelope'){
    count(7)
    const [a,b]=words(p[0]),[l,r]=words(p[1]),[u,v,w]=words(p[2],3)
    s+=legend(22,76,a,N,170)+legend(224,76,b,J,169)+t(20,109,p[3],292,13.5,F,590,'start')
    // Fixed and variable costs imply a flatter export line with a smaller loss at z = 0.
    s+=path('M37 125V333M25 224H400',F,1.15)+tip(37,125,-90,F)+tip(400,224,0,F)+t(21,214,'0',18,13,F)
    s+=path('M37 260.05L376 141.4',N,1.6,.79,'4 5')+path('M37 333.33L376 106.2',J,1.6,.79,'4 5')
    s+=path('M37 224H140',F,3)+path('M140 224L266 179.9',N,3)+path('M266 179.9L376 106.2',J,3)
    s+=path('M140 231V333M266 187V333',F,1.15,.77,'4 4')+ring(140,224,4.8,N)+ring(266,179.9,5,J)
    s+=pill(123,170,l,N,132)+pill(266,143,r,J,116)+path('M123 184L138 215',N,1.2)+path('M266 155V170',J,1.2)
    for(const [x,k,c]of [[89,u,F],[203,v,N],[333,w,J]])s+=t(x,358,k,107,14,c,680)
    s+=t(212,391,p[4],398,13.6,F,560)+rule(406)+half(433,p[5],p[6])
    return [s,480]
  }
  if(kind==='upper'){
    count(7)
    const [a,b]=words(p[0]),[u,v]=words(p[1])
    s+=t(23,80,p[2],389,13.7,F,580,'start')+path('M40 102V277H396',F,1.15)+tip(40,102,-90,F)+tip(396,277,0,F)
    // Continuous Pareto tail, shown only to indicate the ordering of the mean and the threshold.
    const yy=x=>277-160*Math.pow((x+65)/108,-2.25)
    const pts=Array.from({length:171},(_,j)=>[43+j*2,yy(43+j*2).toFixed(2)])
    s+=patch('M43 277L'+pts.join('L')+'V277Z',N,.04)+patch('M125 277L'+pts.slice(41).join('L')+'V277Z',J,.165)
    s+=path('M'+pts.join('L'),N,2)
    for(const [x,k,h,c]of [[125,a,u,N],[293,b,v,J]]){
      s+=path('M'+x+' 158V277',c,1.3,.94,'4 4')+dot(x,yy(x),c)+pill(x,122,k,c,125)+t(x,149,h,134,14.3,c,665)
    }
    s+=pill(214,203,p[3],J,150)+down(213,216,247,J)+t(212,304,p[4],393,13.1,F,560)
    s+=rule(321)+pair(212,352,p[5],386,N)+banner(419,p[6],J)
    return [s,469]
  }
  if(kind==='penalty'){
    // Stylized version of Rogoff's (18)–(22). Normalize chi = alpha = gap = 1 and sigma²/eta² = 3.
    count(7)
    const [a,b]=words(p[0]),[l,r]=words(p[1])
    s+=legend(25,78,a,N,166)+legend(233,78,b,O,158)+legend(25,105,p[2],J,368)
    const x=k=>47+k*67,y=z=>317-163*z,A=k=>1/(1+k)**2,B=k=>1.5*(k/(2+k))**2
    let f=0
    for(let k=0;k<=5;k+=.001)if(A(k)+B(k)<A(f)+B(f))f=k
    s+=path('M47 132V317H397',F,1)+tip(47,132,-90,F)+tip(397,317,0,F)
    for(const [j,g,c]of [[0,A,N],[1,B,O],[2,k=>A(k)+B(k),J]]){
      const pts=Array.from({length:111},(_,i)=>[x(i/22).toFixed(1),y(g(i/22)).toFixed(1)])
      s+=path('M'+pts.join('L'),c,j===2?2.7:1.65,.99,j===2?'':'5 3')
    }
    const u=x(f),h=y(A(f)+B(f))
    s+=path('M'+u+' 168V317',J,1.2,.73,'3 4')+ring(u,h,5.5,J)+dot(u,h,J)+pill(u,151,p[3],J,148)
    s+=t(29,341,l,182,13.4,F,570,'start')+t(392,341,r,184,13.4,F,570,'end')+t(212,372,p[4],398,13.2,F,560)
    s+=rule(390)+half(419,p[5],p[6],N,O)
    return [s,463]
  }
  if(kind==='blend'){
    count(7)
    const [a,b]=words(p[0]),[u,v]=words(p[1]).map(Number)
    check(u>0&&v>0&&Math.abs(u+v-100)<1e-7,'Weights must be positive and total 100')
    s+=pair(212,77,p[2],390,I,'middle',true)+fork(113,162)+half(187,a+'~'+u+'%',b+'~'+v+'%')
    const cut=30+364*u/100
    for(const [x1,x2,c,j]of [[30,cut,N,0],[cut,394,J,1]]){
      // Keep the two widths proportional at every height, including at the
      // sources. Both Bézier edges use the same vertical control points.
      const k=j?318:106,d=(x2-x1)/4
      s+=patch('M'+(k-d)+' 222C'+(k-d)+' 272 '+x1+' 259 '+x1+' 304H'+x2+'C'+x2+' 259 '+(k+d)+' 272 '+(k+d)+' 222Z',c,.12)
      s+=box(x1,301,x2-x1,14,c,0,.84)
    }
    s+=path('M'+cut+' 299V317',P,2)+pair(212,346,p[3],390,N)+rule(390)+half(419,p[4],p[5],N,J)+banner(487,p[6],O)
    return [s,537]
  }
  if(kind==='generation'){
    count(7)
    s+=t(20,76,p[0],383,14.3,I,645,'start')
    const u=words(p[1],4),[l,r]=words(p[2])
    const xx=[37,139,278,330,391]
    s+=path('M37 100V298H403',F,1.2)+tip(37,100,-90,F)+tip(403,298,0,F)
    for(let i=0;i<4;i++){
      const x=xx[i],end=xx[i+1],y=262-43*i,c=i===1?J:N
      s+=patch('M'+x+' 298V'+y+'H'+end+'V298Z',c,i===1?.127:.044)
      s+=path('M'+x+' '+y+'H'+end,c,2.35)
      if(i<3)s+=conn('M'+end+' '+y+'v-41',end,y-41,-90,c)+path('M'+end+' '+(y+4)+'V298',c,.9,.72,'3 4')
      s+=t((x+end)/2,y-12,u[i],end-x-8,14,c,670)
    }
    s+=t(137,321,l,214,13.1,J,660)+t(388,321,r,125,13.1,F,560,'end')
    s+=t(212,353,p[3],395,13.35,F,560)+rule(371)+half(403,p[4],p[5])+merge(441,479)+pair(212,507,p[6],390,O)
    return [s,552]
  }
  if(kind==='conjunction'){
    count(7)
    const [a,b,c]=words(p[0],3)
    for(const [x,y,col]of [[157,162,N],[267,162,J],[212,249,O]])s+=circle(x,y,94,col,.073)+path('M'+(x-94)+' '+y+'a94 94 0 1 1 188 0a94 94 0 1 1 -188 0',col,1.5,.88)
    s+=t(132,145,a,111,15.5,N,660)+t(292,145,b,111,15.5,J,660)+t(212,306,c,135,15.2,O,660)
    s+=pill(212,199,p[1],I,92)+conn('M209 218Q128 298 123 346',123,346,90,I,'4 4')
    s+=pair(212,368,p[2],385,I)+fork(403,457)+half(483,p[3],p[4])+merge(520,550)+pair(212,578,p[5],390,J)+t(212,634,p[6],390,13,F,560)
    return [s,655]
  }
  if(kind==='inertia'){
    count(7)
    const [u,l]=words(p[0]),[inflow,outflow]=words(p[1]),[a,b]=words(p[2])
    s+=t(24,76,p[3],380,14.2,I,650,'start')
    s+=box(35,121,350,161,N,4,.042)+path('M35 121H385',N,1.6)+path('M35 282H385',O,1.6)
    s+=t(385,111,u,310,13.3,N,650,'end')+t(385,305,l,200,13.3,O,650,'end')
    s+=path('M41 188Q70 121 98 121H176C210 121 252 245 311 245Q341 245 380 217',J,2.6)
    s+=dot(98,121,J)+dot(176,121,J)+dot(311,245,J)
    s+=path('M98 102V93H176V102',J,1.15)+path('M311 245V282',O,1.5,.88,'4 4')
    s+=pill(132,169,inflow,J,157)+pill(306,197,outflow,J,141)
    s+=t(38,326,a,172,13.2,F,610,'start')+t(385,326,b,212,13.2,F,610,'end')+rule(345)
    s+=half(374,p[4],p[5],N,O)+merge(408,448,N,O)+pair(212,475,p[6],391,J)
    return [s,520]
  }
  if(kind==='ceiling'){
    count(7)
    const [u,l]=words(p[0]),[a,b]=words(p[1])
    s+=t(18,72,p[2],390,13.8,F,590,'start')
    s+=path('M32 89V290H400',F,1.2)+tip(403,290,0,F)
    s+=patch('M32 153H236L32 290Z',O,.09)+patch('M32 290L236 153H390V290Z',N,.058)
    s+=path('M32 153H235V290',O,1.5,.76,'4 4')+path('M236 153L333 88',J,1.65,.88,'4 4')
    s+=path('M32 290L236 153H392',N,3.2)+dot(236,153,N)
    s+=t(44,140,u,173,13.5,O,610,'start')+t(315,182,l,154,13.4,N,610)
    s+=path('M94 157V243',O,1.3)+tip(94,154,-90,O)+tip(94,246,90,O)
    s+=t(110,188,p[3],66,13,O,630,'start')+t(323,114,p[4],85,13.2,J,630,'start')
    s+=t(133,313,a,201,13,N,610)+t(317,313,b,166,13,F,590)+rule(332)
    s+=pair(212,362,p[5],392,N)+rule(405)+pair(212,435,p[6],392,O)
    return [s,480]
  }
  if(kind==='twojumps'){
    count(7)
    const [l,r]=words(p[0]),[a,b]=words(p[1]),[x,y]=words(p[2])
    s+=box(17,90,192,226,N,2,.04)+box(209,90,198,226,J,2,.043)
    s+=t(113,75,l,183,14,N,650)+t(308,75,r,190,14,J,650)
    s+=path('M209 85V324',F,1.2,.7,'4 4')+path('M18 218H407',G,1)
    for(const [j,lo,hi,c] of [[0,191,126,N],[1,286,265,J]]){
      s+=t(36,120+j*125,j?b:a,142,15,c,720,'start')
      s+=path('M36 '+(lo-14)+'L209 '+lo+'M209 '+hi+'L389 '+(hi+10),c,2.5)
      s+=ring(209,lo,3.7,c)+dot(209,hi,c)
      s+=path('M219 '+(hi+2)+'H230V'+lo+'H219',O,1.6)+t(243,j?lo+12:(hi+lo)/2+6,j?y:x,158,13.7,O,630,'start')
    }
    s+=t(212,344,p[3],394,13,F,535)+rule(362)+half(394,p[4],p[5],N,J)
    s+=path('M204 397H220',O,2.2)+merge(431,465)+banner(496,p[6],N)
    return [s,545]
  }
  if(kind==='marker'){
    count(7)
    const [u,v]=words(p[0]),[lo,hi,cut]=words(p[1],3).map(Number)
    check(lo<cut&&cut<hi,'Interior cutoff required')
    const xs=n=>32+241*(n-lo)/(hi-lo)
    s+=t(134,75,u,247,13.7,I,610)+t(349,75,v,134,13.7,I,610)
    s+=box(xs(cut),100,281-xs(cut),220,J,3,.07)+path('M'+xs(cut)+' 100V320',O,1.25,.96,'4 4')
    for(let j=0;j<4;j++){
      const [m,n,h]=words(p[j+2],3),x=xs(+m),y=xs(+n),w=+h,Y=128+j*55,c=j===0?J:j===1?O:N
      check(+m<=hi&&+n>=lo&&x-y>20&&w>=0&&w<=100,'Bad marker scale')
      s+=path('M25 '+Y+'H281',G,1)+conn('M'+x+' '+Y+'H'+y,y,Y,180,c)+ring(x,Y,3.4,c)
      if(x===xs(cut))s+=box(x-20,Y-25,40,18,P,3)
      if(y===xs(cut))s+=box(y-20,Y+6,40,19,P,3)
      s+=t(x,Y-10,m,42,13.3,I,620)+t(y,Y+20,n,42,13.3,c,620)
      s+=box(295,Y-7,74,12,F,4,.08)+box(295,Y-7,.74*w,12,c,4,.72)+t(408,Y+4,h+'%',38,13.4,c,690,'end')
    }
    s+=t(xs(cut),342,cut.toFixed(2),100,13.6,O,710)+rule(360)+pair(212,391,p[6],395,N)
    return [s,438]
  }
  if(kind==='transpose'){
    count(7)
    const [l,r]=words(p[0]),[a,b,c]=words(p[1],3),[x,y,z]=words(p[2],3)
    s+=t(106,76,l,193,14.7,N,670)+t(318,76,r,194,14.7,J,670)
    for(let k=0;k<2;k++){
      const xp=66+212*k,col=k?J:N
      for(let i=0;i<3;i++){
        s+=t(xp+20+i*45,112,[a,b,c][i],43,12.8,!k&&i===1?N:F,620)+t(xp-9,144+i*40,[x,y,z][i],44,12.7,k&&i===1?J:F,620,'end')
        for(let j=0;j<3;j++){
          const on=k?i===1:j===1,xc=xp+j*45,yc=121+i*40
          s+=box(xc,yc,40,35,col,4,on?.16:.035)+circle(xc+20,yc+17,3.4,col,on?.97:.26)
        }
      }
    }
    s+=conn('M131 118V253',131,253,90,N)+conn('M269 178H417',417,178,0,J)
    s+=half(281,p[3],p[4])+t(212,343,p[5],390,13.2,F,580)+rule(365)+banner(401,p[6],N)
    return [s,453]
  }
  if(kind==='latent'){
    count(7)
    const [a,b]=words(p[2])
    s+=pair(212,71,p[0],390,N,'middle',true)
    s+=down(212,109,176,J)+pill(212,146,p[1],J,167)
    s+=box(122,182,180,63,J,13,.072)+pair(212,206,p[3],171,J)
    s+=conn('M129 111C34 114 22 244 67 309',67,309,58,N)+conn('M295 111C390 114 402 244 357 309',357,309,122,N)
    s+=pill(61,192,a,N,107)+pill(363,192,b,N,107)
    s+=conn('M184 247Q170 281 123 309',123,309,151,J)+conn('M240 247Q254 281 301 309',301,309,29,J)
    s+=half(338,p[4],p[5],I,I)+rule(386)+banner(426,p[6],N)
    return [s,478]
  }
  if(kind==='minimum'){
    count(7)
    const [a,b]=words(p[0]),[l,r]=words(p[1])
    s+=t(22,73,p[2],391,13.6,F,560,'start')
    s+=path('M29 92V293H400',F,1.2)+tip(402,293,0,F)
    s+=patch('M29 185H212L29 293Z',N,.065)+patch('M212 185L374 89V185Z',J,.071)
    s+=path('M29 185H212L374 89',N,2.6)+path('M29 293L212 185H374',J,2.6)
    s+=path('M212 185V253M212 283V293',O,1.3,.8,'4 4')+dot(212,185,O)
    s+=t(34,169,a,156,13.7,N,660,'start')+t(299,209,b,176,13.7,J,660)
    s+=t(212,275,p[3],112,13.2,O,650)+t(100,316,l,174,13.5,F,590)+t(314,316,r,178,13.5,F,590)
    s+=rule(338)+half(373,p[4],p[5])+merge(414,449)+pair(212,475,p[6],392,I)
    return [s,517]
  }
  if(kind==='forecast'){
    count(7)
    const [v,w]=words(p[0]),[a,b]=words(p[1])
    s+=legend(28,76,v,N,150)+legend(216,76,w,J,187)
    s+=box(159,97,198,194,J,1,.07)
    for(const [i,label] of [a,b].entries()){
      const start=141+i*18,stop=start+216,y=156+i*106
      s+=t(24,y-27,label,115,14.1,N,630,'start')
      s+=path('M25 '+y+'H'+start,N,5.1)+ring(start,y,4,N)
      s+=conn('M'+(start+6)+' '+y+'H'+stop,stop,y,0,J)+dot(stop,y,J)
      s+=t((start+stop)/2,y-13,p[2],182,13.4,J,650)
      s+=t(349,y+25,i?p[4]:p[3],106,13.2,F,575,'end')
    }
    s+=path('M159 102H357M159 94V109M357 94V109',O,1.3)
    s+=path('M159 104V253M159 269V291M357 104V149M357 163V291',O,1.05,.73,'3 5')
    s+=rule(315)+pair(212,346,p[5],389,O)+rule(387)+pair(212,417,p[6],389,N)
    return [s,460]
  }
  if(kind==='reserve'){
    count(6)
    const [a,b]=words(p[0]),[l,r]=words(p[1]),[lo,mid,hi]=words(p[2],3)
    s+=t(21,74,p[3],393,13.6,F,610,'start')
    s+=path('M41 98V300M41 199H396',F,1.15)+tip(398,199,0,F)
    s+=patch('M41 199V296L212 199Z',O,.105)+patch('M212 199L383 102V199Z',J,.105)
    s+=path('M41 296L212 199',O,2.7)+path('M212 199L383 102',J,2.7)+dot(212,199,N)
    s+=path('M212 207V296M383 108V296M41 296H383',F,1,.7,'3 4')
    s+=t(120,136,a,145,14.2,O,670)+t(120,163,l,146,13.4,F,580)
    s+=t(302,236,b,146,14.2,J,670)+t(302,263,r,146,13.4,F,580)
    s+=t(29,204,'0',19,13.5,F,600)+t(41,318,lo,54,13.5,F,600)+t(212,318,mid,172,13.5,N,700)+t(383,318,hi,52,13.5,F,600)
    s+=rule(336)+pair(212,367,p[4],393,N)+rule(408)+pair(212,439,p[5],390,J)
    return [s,482]
  }
  if(kind==='factorial'){
    count(7)
    const [l,r]=words(p[0]),[a,b]=words(p[1]),[x,y]=words(p[2]),[s1,s2]=words(p[3])
    s+=t(110,75,l,176,14.5,N,680)+t(310,75,r,176,14.5,J,680)
    for(const [k,c]of [[0,N],[1,J]]){
      const x0=110+200*k
      s+=box(x0-91,96,182,141,c,12,.055)
      s+=t(x0,131,a,163,15.5,c,660)+t(x0,205,b,163,15.5,c,660)+path('M'+(x0-8)+' 162h16',F,2)
      s+=down(x0,219,264,c)+t(x0,290,k?y:x,179,14.1,c,660)
    }
    s+=path('M200 285H220',O,2)+merge(311,341)+pill(212,366,p[4],O,345)
    s+=half(419,p[5],p[6])+rule(460)+t(212,488,s1,392,14.2,N,660)+t(212,511,s2,391,13.3,F,540)
    return [s,536]
  }
  if(kind==='reweight'){
    count(7)
    const [a,b]=words(p[0]),[l,r]=words(p[1]),[x,y]=words(p[2])
    s+=legend(23,76,a,N,161)+legend(214,76,b,J,175)
    for(const [j,d]of [[0,180],[1,90]]){
      const yy=141+124*j
      s+=t(32,yy-16,j?r:l,359,14.3,I,637,'start')
      s+=box(32,yy,d,31,N,4,.12)+box(32+d,yy,360-d,31,J,4,.12)
      for(const k of [0,1,2,3]){
        const x0=k?32+d+(k-1)*(360-d)/3:32,w=k?(360-d)/3:d,c=k?J:N
        s+=box(x0+2,yy+2,w-4,27,c,3,.11)+t(x0+w/2,yy+21,k?y:x,w-7,13.8,c,680)
      }
      s+=t(212,yy+56,p[3+j],376,13.5,F,600)
    }
    s+=rule(347)+pair(212,377,p[5],391,N)+rule(419)+pair(212,451,p[6],390,J)
    return [s,493]
  }
  if(kind==='turnover'){
    count(7)
    const [l,r]=words(p[0]),[a,b]=words(p[1])
    s+=legend(23,75,l,N,175)+legend(224,75,r,O,163)
    s+=t(17,115,a,88,14.5,I,630,'start')+t(17,222,b,88,14.5,I,630,'start')
    for(let j=0;j<4;j++){
      const col=j<3?N:O,x=134+j*74
      s+=ring(x,110,15,N)+t(x,115,'ABCD'[j],22,13.6,N,640)
      if(j===3)s+=path('M356 127V150M356 177V201',O,1.55,.73,'4 3')+t(356,168,'≠',36,17,O,660)
      else s+=path('M'+x+' 125V202',N,1.45,.64)+circle(x,162,5,N)
      s+=ring(x,217,15,col)+t(x,222,'ABCE'[j],22,13.6,col,640)
    }
    s+=path('M118 245V252H299V245',N,1.3)+path('M335 245V252H377V245',O,1.3)
    s+=t(193,278,p[2],202,13.6,N,660)+t(352,278,p[3],110,13.3,O,660)
    s+=rule(306)+half(337,p[4],p[5],N,O)+merge(380,410,N,O)+banner(448,p[6],N)
    return [s,499]
  }
  if(kind==='joint'){
    count(7)
    const [l,r]=words(p[0]),[a,b]=words(p[1]),[x,y]=words(p[2])
    s+=legend(28,75,a,N,158)+legend(218,75,b,J,184)
    for(let j=0;j<2;j++){
      const x0=25+j*210,w=j?82:131,h=j?131:98
      s+=t(x0+82,111,j?r:l,186,14,I,675)
      s+=box(x0,135,164,164,F,2,.05)+box(x0,135,w,164,N,1,.095)+box(x0,299-h,164,h,J,1,.095)
      s+=box(x0,299-h,w,h,J,2,.19)
      s+=path('M'+x0+' 135h164v164h-164Z',G,1)+path('M'+(x0+w)+' 135V299',N,1.5,.84,'4 3')+path('M'+x0+' '+(299-h)+'h164',J,1.45,.85,'4 3')
      s+=conn('M'+x0+' 127h'+w,x0+w,127,0,N)+conn('M'+(x0-8)+' 299v-'+h,x0-8,299-h,-90,J)
      s+=t(x0+w/2,305-h/2,j?y:x,w-3,14,J,690)
    }
    s+=t(212,328,p[3],390,13.1,F,560)+rule(348)+half(383,p[4],p[5])+merge(423,460)+pair(212,490,p[6],393,I)
    return [s,533]
  }
  if(kind==='frame'){
    count(7)
    const [l,r]=words(p[0]),[a,b]=words(p[1]),[c,d]=words(p[2]),[e,f]=words(p[3]),[g,h]=words(p[4]).map(Number)
    check([g,h].every(x=>x>=0&&x<=100),'Need two percentages')
    s+=t(106,81,l,180,15.8,N,680)+t(318,81,r,180,15.8,J,680)
    for(const [i,k,j] of [[0,a,b],[1,c,d],[2,e,f]]){
      const y=127+i*64
      s+=box(15,y-24,180,41,N,7,.064)+box(229,y-24,180,41,J,7,.064)
      s+=t(105,y+1,k,163,14.2,N,627)+t(319,y+1,j,163,14.2,J,627)
      s+=path('M204 '+(y-7)+'h16m-16 7h16',F,1.4)
    }
    s+=rule(300)+t(212,329,p[5],383,13.5,F,550)
    for(const [i,n,col] of [[0,g,N],[1,h,J]]){
      const x0=i?229:15
      s+=box(x0,351,180,13,F,5,.08)+box(x0,351,1.8*n,13,col,5,.79)+t(x0+90,397,n+'%',161,20,col,700)
    }
    s+=banner(445,p[6],N)
    return [s,494]
  }
  if(kind==='transition'){
    count(7)
    const [l,r]=words(p[0]),[a,b]=words(p[1])
    s+=t(21,73,p[2],390,13.6,F,605,'start')
    s+=path('M30 111H396M212 110V135M212 166V203M212 232V281',F,1.13,.62,'3 5')+path('M30 104V281H395',F,1.15)+tip(400,281,0,F)
    s+=t(17,117,'1',24,13,F)+t(17,285,'0',24,13,F)
    const line=Array.from({length:181},(_,i)=>[32+i*2,+(111+170*Math.exp(-(((i-90)/36)**2))).toFixed(2)]).map(v=>v.join(' ')).join('L')
    s+=patch('M'+line+'V281H32Z',J,.061)+path('M'+line,J,2.6)
    s+=dot(140,173.54,O)+dot(284,173.54,O)+path('M140 174H284',O,1.25,.77,'4 4')+dot(212,281,N)
    s+=t(212,157,p[3],139,13.3,O,640)+t(212,222,p[4],89,13.3,N,660)
    s+=t(68,264,l,83,13.6,J,650)+t(355,264,r,83,13.6,J,650)
    s+=t(32,308,a,165,13.4,F,620,'start')+t(391,308,b,185,13.4,F,620,'end')
    s+=rule(332)+pair(212,364,p[5],399,N)+rule(407)+pair(212,438,p[6],398,J)
    return [s,482]
  }
  if(kind==='contribute'){
    count(8)
    const names=words(p[0],4)
    names.forEach((z,j)=>{s+=t(143+75*j,78,z,73,13.7,I,650)})
    for(let k=0;k<4;k++){
      const [name,...data]=words(p[k+1],5),y=119+k*56
      s+=t(15,y+4,name,87,13.3,F,590,'start')
      data.forEach((v,j)=>{
        const x=143+75*j,c=+v<0?O:+v>50?J:N
        check(Number.isFinite(+v)&&Math.abs(+v)<150,'Range for contribution')
        s+=box(x-35,y-22,70,45,c,5,.038+.18*Math.abs(+v)/120)+t(x,y+1,v.replace('-','−'),65,14,c,685)
        s+=path('M'+(x-26)+' '+(y+11)+'h52',F,1,.24)
        s+=path('M'+(x-10)+' '+(y+6)+'v10',F,1,.6)
        s+=path('M'+(x-10)+' '+(y+11)+'h'+((+v)*.31),c,3.1,.9)
        check(+v>=-50&&+v<=116,'Out of contribution bar range')
      })
    }
    s+=t(212,346,p[5],390,13.3,F,550)+rule(364)+pair(212,395,p[6],395,N)+rule(437)+pair(212,467,p[7],390,J)
    return [s,510]
  }
  if(kind==='direction'){
    count(7)
    const [a,b]=words(p[0]),[l,r]=words(p[1]),[c,d]=words(p[2])
    s+=t(19,74,p[3],390,13.5,F,620,'start')
    s+=path('M36 95V298H400',F,1.25)+tip(401,298,0,F)+tip(36,91,-90,F)
    s+=patch('M36 298L368 99V298Z',N,.052)+path('M36 298L368 99',N,2.5)
    s+=path('M163 222H285V144',F,1.1,.74,'4 4')+conn('M285 222L220 187.71',220,187.71,-152,J)
    s+=path('M220 188V222H285',O,1.25,.82,'3 4')
    s+=dot(285,222,N)+dot(220,187.71,J)
    s+=t(208,177,l,153,13.4,J,640,'end')+t(298,227,r,110,13.4,N,680,'start')
    s+=t(253,246,c,138,13,O,650)+t(155,211,d,121,13,O,620,'end')
    s+=t(50,107,b,159,13.5,F,600,'start')+t(389,320,a,155,13.5,F,650,'end')+t(282,120,p[4],141,13,N,640,'end')
    s+=rule(339)+pair(212,370,p[5],394,J)+rule(413)+pair(212,444,p[6],394,N)
    return [s,488]
  }
  if(kind==='ces'){
    count(7)
    const [x,y]=words(p[0]),names=words(p[1],3)
    s+=t(18,72,p[2],393,14,F,590,'start')
    s+=path('M31 135V313H394',F,1.2)+tip(394,313,0,F)+tip(31,132,-90,F)
    s+=t(19,112,y,92,13.2,I,580,'start')+t(389,333,x,133,13.2,I,620,'end')
    // Constant index one, weight 1/2. Values shown are x,y <= 2.5.
    const curve=Array.from({length:106},(_,i)=>.4+.02*i).map(v=>(31+144*v).toFixed(2)+' '+(313-72/v).toFixed(2)).join('L')
    s+=path('M31 169L319 313',N,2.1)+path('M'+curve,J,2.2)+path('M175 133V241H391',O,2.35)+dot(175,241,O)
    for(let i=0;i<3;i++)s+=legend(229,105+28*i,names[i],[N,J,O][i],165)
    s+=t(212,364,p[3],392,13.2,F,580)+rule(380)
    s+=half(416,p[4],p[5],N,O)+merge(451,489,N,O)+pair(212,518,p[6],394,J)
    return [s,563]
  }
  if(kind==='waterfall'){
    count(7)
    const names=words(p[0],4),z=words(p[1],4).map(Number),bases=[0,z[0],z[0]+z[1],0]
    check(z.every(x=>Number.isFinite(x))&&Math.abs(z[0]+z[1]+z[2]-z[3])<=1,'Check total and rounding')
    const ends=z.map((x,j)=>x+bases[j]),lo=Math.min(...ends,0),hi=Math.max(...ends,0)
    check(lo<hi,'No variation')
    const pos=v=>Math.round(99+162*(hi-v)/(hi-lo))
    s+=t(21,69,p[2],384,13.1,F,585,'start')
    s+=path('M21 '+pos(0)+'H404',F,1.15,.77,'3 4')
    for(let j=0;j<4;j++){
      const x=65+98*j,y1=pos(bases[j]),y2=pos(ends[j]),c=j===3?N:z[j]>0?J:O
      s+=box(x-29,Math.min(y1,y2),58,Math.max(2,Math.abs(y1-y2)),c,3,.18)+path('M'+(x-29)+' '+y2+'h58',c,2.1)
      if(j<2)s+=path('M'+(x+30)+' '+y2+'h38',F,1,.61,'3 3')
      s+=t(x,y2+(y1<y2?20:-8),(z[j]>0?'+':'')+(''+z[j]).replace('-','−'),83,14.5,c,685)
      s+=t(x,313,names[j],91,13.6,c,645)
    }
    s+=rule(336)+t(212,365,p[3],388,13.4,I,610)+half(415,p[4],p[5])+rule(457)+pair(212,488,p[6],393,J)
    return [s,531]
  }
  if(kind==='scales'){
    count(7)
    const [a,b,c]=words(p[0],3)
    s+=legend(23,74,a,N,114)+legend(155,74,b,J,119)+legend(295,74,c,O,112)
    for(let j=0;j<4;j++){
      const [name,...data]=words(p[j+1],4),y=123+82*j
      s+=t(19,y+6,name,111,14,I,660,'start')
      data.forEach((d,i)=>{
        const cap=[6,4,10][i],yy=y-22+i*22,cl=[N,J,O][i]
        check(+d>=0&&+d<=cap,'Invalid score')
        s+=box(135,yy,187,10,cl,4,.052)+box(135,yy,+d*187/cap,10,cl,4,.73)+t(405,yy+10,d+' / '+cap,80,12.7,cl,650,'end')
      })
      if(j<3)s+=path('M14 '+(y+46)+'H411',G,.9)
    }
    s+=rule(418)+t(212,447,p[5],391,13.2,F,555)+banner(491,p[6],N)
    return [s,541]
  }
  if(kind==='pyramid'){
    count(7)
    const [a,b]=words(p[0]),[l,r]=words(p[4]),[x,y]=words(p[5])
    s+=t(96,76,a,153,14.3,N,690)+t(328,76,b,153,14.3,J,690)
    for(let i=0;i<3;i++){
      const w=162+i*44,yy=127+112*i
      s+=box(212-w/2,yy-26,w,62,N,10,.058)+pair(212,yy,p[i+1],w-12,I)
    }
    s+=conn('M124 128Q51 128 51 199V234H101',101,234,0,N)+pill(59,179,l,N,111)
    s+=conn('M101 249H51V334Q51 353 79 353',79,353,0,N)+pill(62,293,r,N,112)
    s+=conn('M345 353Q373 353 373 330V251H323',323,251,180,J)+pill(359,293,y,J,111)
    s+=conn('M323 234H373V158Q373 128 300 128',300,128,180,J)+pill(363,179,x,J,111)
    s+=rule(407)+pair(212,435,p[6],391,O)
    return [s,479]
  }
  if(kind==='spline'){
    count(7)
    const [a,b,c]=words(p[0],3)
    // Incremental Q at ownership 0, 5, 25 and 50%, Table 2 specification with industry controls.
    const xy=[[0,0],[.05,.3085],[.25,-.0115],[.5,.187]].map(([x,y])=>[36+700*x,264-470*y])
    s+=t(21,75,p[1],390,13.7,F,645,'start')+path('M36 99V290H400',F,1.15)+tip(401,290,0,F)
    s+=path('M36 264H389',F,1.1,.76,'4 4')+t(20,268,'0',24,13.4,F,600)
    for(let j=0;j<4;j++){
      const [x,y]=xy[j]
      if(j<3)s+=path('M'+x+' '+y+'L'+xy[j+1].join(' '),[N,O,J][j],2.65)
      if(j>0)s+=path('M'+x+' '+y+'V290',F,1,.67,'3 4')
      s+=dot(x,y,[N,N,O,J][j])+t(x,311,[0,5,25,50][j]+'%',33,13.2,I,625)
    }
    s+=t(83,109,a,123,13,N,650,'start')+t(189,174,b,126,13,O,640)+t(317,158,c,143,13,J,640)
    s+=t(212,348,p[2],392,13.2,F,580)+rule(370)
    for(let j=0;j<3;j++){
      const yy=401+62*j
      s+=t(22,yy,p[3+j],386,14.6,[N,O,J][j],620,'start')
      if(j<2)s+=rule(yy+24)
    }
    s+=t(212,564,p[6],389,13.1,F,570)
    return [s,587]
  }
  if(kind==='responses'){
    count(7)
    s+=t(20,75,p[0],392,14,F,600,'start')
    for(let i=0;i<3;i++){
      const [name,n,Ntot]=words(p[1+i],3),g=+n/(+Ntot),c=[J,N,O][i],yy=119+68*i
      check(0<=g&&g<=1&&+Ntot>0,'Bad count')
      s+=t(19,yy,name,130,13.8,c,635,'start')+t(19,yy+20,n+' / '+Ntot,97,13.2,F,615,'start')
      s+=box(157,yy-6,185,16,c,6,.075)+box(157,yy-6,185*g,16,c,6,.7)
      s+=t(405,yy+7,(g*100).toFixed(1)+'%',58,14,c,675,'end')
    }
    s+=rule(297)+t(212,325,p[4],390,13.2,F,540)+banner(367,p[5],N)+rule(426)+pair(212,456,p[6],387,I)
    return [s,498]
  }
  if(kind==='binomial'){
    count(7)
    const [a,b]=words(p[0]),[l,r]=words(p[1]),[lo,hi]=words(p[2]).map(Number)
    check(lo>=2&&hi>=lo&&hi<=50,'Sample size for two binomials')
    const frac=+p[3]
    check(frac>=.5&&frac<.75,'Threshold')
    s+=t(20,74,p[4],390,13.4,F,600,'start')
    for(let j=0;j<2;j++){
      const n=j?hi:lo,y=203+150*j,c=j?J:N,w=358/(n+1),v=[Math.pow(.5,n)]
      for(let k=1;k<=n;k++)v.push(v[k-1]*(n+1-k)/k)
      const prob=v.reduce((s,z,i)=>s+(i/n>frac?z:0),0)
      s+=t(19,y-94,j?b:a,139,14.4,c,685,'start')+t(405,y-95,(j?r:l)+'  '+(100*prob).toFixed(1)+'%',178,13.5,O,635,'end')
      const cut=33+w/2+w*n*frac
      s+=box(cut,y-79,391-cut,79,O,1,.045)+path('M'+cut+' '+(y-82)+'V'+(y+2),O,1.2,.74,'3 4')
      for(const [i,z]of v.entries()){
        let h=Math.max(.55,z*360)
        s+=box(33+i*w+.6,y-h,w-1.2,h,i/n>frac?O:c,1,.84)
      }
      s+=path('M33 '+y+'H391',F,1)
      for(const q of [0,.5,1])s+=t(33+w/2+w*n*q,y+20,Math.round(q*100)+'%',45,12.7,F,570)
    }
    s+=rule(397)+t(212,426,p[5],392,13.1,F,575)+banner(472,p[6],N)
    return [s,520]
  }
  if(kind==='dominance'){
    count(8)
    const [a,b,c]=words(p[0],3)
    s+=t(25,76,a,128,13.8,F,620,'start')+t(228,76,b,102,13.8,N,650)+t(349,76,c,111,13.8,J,650)
    for(let i=0;i<5;i++){
      const [name,l,r]=words(p[1+i],3),yy=119+i*49
      if(l!==r)s+=box(16,yy-26,391,41,J,8,.079)
      s+=t(29,yy,name,143,13.8,I,580,'start')+t(228,yy,l,87,14,N,650)+t(349,yy,r,87,14,J,650)
      s+=l===r?path('M280 '+(yy-9)+'h16m-16 8h16',F,1.4):conn('M273 '+(yy-5)+'h31',304,yy-5,0,J)
    }
    s+=rule(344)+pair(212,377,p[6],394,J)+rule(422)+pair(212,454,p[7],393,N)
    return [s,502]
  }
  if(kind==='cumulative'){
    count(7)
    const [a,b]=words(p[0]),[p1,p2,g]=words(p[1],3).map(Number)
    check(p1>.04&&p1<.37&&p2-p1>.24&&p2<.65&&g>.39&&g<1,'Cumulative probability bounds')
    const X=u=>58+322*u,Y=u=>304-188*u,W=u=>(u**g)/((u**g+(1-u)**g)**(1/g))
    const curve=Array.from({length:251},(_,i)=>[X(i/250),Y(W(i/250))].map(v=>v.toFixed(2)).join(' ')).join('L')
    s+=t(19,75,p[2],392,13.6,F,610,'start')+path('M58 108V304H395',F,1.1)+tip(396,304,0,F)
    s+=path('M58 304L380 116',F,1,.58,'4 5')+path('M'+curve,N,2.45)
    const u=Y(W(p1)),v=Y(W(p2)),x=X(p1),y=X(p2)
    s+=box(58,v,y-58,u-v,J,1,.12)
    for(const pr of [p1,p2]){
      const xx=X(pr),yy=Y(W(pr))
      s+=path('M58 '+yy+'H'+xx+'V304',J,1.1,.93,'3 4')+dot(xx,yy,N)
      s+=t(48,yy+4,W(pr).toFixed(3),47,12.7,J,640,'end')+t(xx,325,Math.round(100*pr)+'%',60,13,F,640)
    }
    s+=path('M'+(y+9)+' '+v+'h9V'+u+'h-9',O,1.6)+t(y+27,(u+v)/2+5,'差值 '+(W(p2)-W(p1)).toFixed(3),119,13.6,O,640,'start')
    s+=t(75,134,a,155,13.6,N,635,'start')+t(393,325,b,149,13.3,F,610,'end')
    s+=t(212,358,p[3],390,13.1,F,570)+rule(377)+half(410,p[4],p[5])+merge(448,482)+pair(212,510,p[6],393,I)
    return [s,550]
  }
  if(kind==='modulate'){
    count(7)
    const [a,b,d]=words(p[0],3).map(Number),[u,v]=words(p[1]),[l,r]=words(p[2])
    check(a>0&&b>0&&d<0&&d < -b && a+d<0 && a+b+d>0,'Expected conditional slopes of opposite signs')
    const X=x=>56+322*x,Y=y=>298-174*y/Math.max(a,b)
    s+=t(19,76,p[3],393,13.5,F,600,'start')+path('M56 102V298H395',F,1.15)+tip(396,298,0,F)
    for(let i=0;i<=3;i++)s+=path('M56 '+Y(i)+'H379',F,.8,.43,'3 5')+t(41,Y(i)+5,String(i),24,12.8,F,520)
    for(const [m,c,z] of [[0,N,u],[1,J,v]]){
      const q=x=>a*x+b*m+d*x*m
      s+=path('M56 '+Y(q(0))+'L378 '+Y(q(1)),c,2.45)+dot(56,Y(q(0)),c)+dot(378,Y(q(1)),c)
      s+=pill(m?133:294,m?Y(q(.25))-11:Y(q(.75))+43,z,c,136)
    }
    s+=t(56,325,l,100,13.3,F,610)+t(378,325,r,81,13.3,F,610)
    s+=t(212,355,p[4],388,13.1,F,530)+rule(376)+half(411,p[5],p[6])
    return [s,459]
  }

  if(kind==='compensate'){
    // Leisures and consumption: U = (1-h) C, nonwage income 0.2, wages 1 and 0.5.
    count(7)
    const [old,net,aux]=words(p[0],3),[yAxis,xAxis]=words(p[1]),[sub,inc]=words(p[2])
    const X=h=>52+490*h,Y=c=>352-234*c,k=Math.sqrt(.72)-.5,hb=.5-k
    for(const [i,c,str] of [[0,N,old],[1,J,net],[2,O,aux]])s+=legend(23+133*i,76,str,c,107)
    s+=path('M52 112V352H395',F,1.15)+tip(396,352,0,F)+t(48,104,yAxis,88,13.6,F,625)+t(399,376,xAxis,120,13.5,F,600,'end')
    const utility=Array.from({length:131},(_,i)=>{const h=i/200;return X(h).toFixed(2)+' '+Y(.36/(1-h)).toFixed(2)}).join('L')
    s+=path('M'+utility,F,1.75,.91,'3 4')+t(98,146,p[3],214,13.3,F,580,'start')+conn('M140 155Q99 173 78 250',78,250,106,F)
    for(const [b,m,c,h,name,xoff,yoff] of [[.2,1,N,.4,'A',12,23],[.2,.5,J,.3,'C',13,21],[k,.5,O,hb,'B',-7,-16]]){
      const x=X(h),y=Y(b+m*h)
      s+=path('M52 '+Y(b)+'L'+X(.65)+' '+Y(b+.65*m),c,2.15)
      s+=path('M'+x+' '+y+'V352',c,1,.65,'3 4')+ring(x,y,4.7,c)+t(x+xoff,y+yoff,name,21,14.6,c,745)+t(x,375,name,24,14.1,c,715)
    }
    s+=conn('M248 397H'+X(hb),X(hb),397,180,O)+t(265,402,sub,137,13.2,O,650,'start')
    s+=conn('M'+X(hb)+' 428H199',199,428,0,J)+t(215,433,inc,180,13.2,J,650,'start')
    s+=rule(454)+half(488,p[4],p[5],O,J)+merge(527,555,O,J)+pair(212,586,p[6],390,I)
    return [s,631]
  }
  if(kind==='allowance'){
    // Present value of equal deductions over time, compared with exponential economic depreciation.
    count(7)
    const [r,tax,g,T]=words(p[0],4).map(Number),rate=r*(1-tax),e=g/(g+rate)
    const A=u=>u===0?1:-Math.expm1(-u*rate)/(u*rate)
    let lo=0,hi=T
    for(let i=0;i<58;i++){const q=(lo+hi)/2;if(A(q)>e)lo=q;else hi=q}
    check(r>0&&tax>=0&&tax<1&&g>0&&T>0&&e>.40&&e<.78&&hi/T>.27&&hi/T<.74,'Allowance geometry')
    const [l,m]=words(p[1]),X=u=>56+318*u/T,Y=v=>346-220*v,x=X(hi),y=Y(e)
    s+=t(18,75,p[2],389,13.4,F,600,'start')+legend(35,103,l,N,155)+legend(221,103,m,J,162)
    const curve=(a,b)=>Array.from({length:121},(_,i)=>{const u=a+(b-a)*i/120;return X(u).toFixed(2)+' '+Y(A(u)).toFixed(2)}).join('L')
    s+=path('M56 122V346H395',F,1.15)+tip(396,346,0,F)+path('M56 '+y+'H374',J,2.1)
    s+=patch('M'+curve(0,hi)+'L56 '+y+'Z',N,.12)+patch('M'+curve(hi,T)+'L374 '+y+'Z',O,.14)+path('M'+curve(0,T),N,2.4)
    s+=path('M'+x+' '+y+'V346',F,1.1,.74,'3 5')+ring(x,y,4,J)
    for(const v of [0,e,1])s+=t(46,Y(v)+4,v===e?e.toFixed(3):String(v),42,12.8,F,570,'end')
    s+=t(56,368,'0',30,13,F,560)+t(x,368,hi.toFixed(2),78,13.4,J,710)+t(375,368,String(T),65,13.4,F,560)
    s+=t(212,400,p[3],381,13.4,F,625)+rule(418)+half(454,p[4],p[5],N,O)+merge(491,525,N,O)+pair(212,554,p[6],390,I)
    return [s,597]
  }

  if(kind==='profile'){
    // Equally spaced ranks, not distances in dollars. Labels give endpoints only.
    count(7)
    const [l,r]=words(p[0]),[a,b,c]=words(p[1],3),names=[a,b,c]
    const x=i=>60+i*33,y=v=>337-v*6
    s+=t(19,74,p[5],393,13.45,F,610,'start')+legend(19,104,a,N,128)+legend(174,104,b,J,107)+legend(298,104,c,O,99)
    for(let h=0;h<=30;h+=10)s+=t(45,y(h)+4,h+'%',47,12.7,F,565,'end')+path('M59 '+y(h)+'H357',F,.9,.48,'4 5')
    for(let i=0;i<3;i++){
      const q=words(p[i+2],10).map(Number),col=[N,J,O][i]
      check(q.every(v=>v>=0&&v<=32),'Ten ranked percentage values within [0,32] for '+names[i])
      s+=path('M'+q.map((v,j)=>x(j)+' '+y(v)).join('L'),col,2.25)
      for(let j=0;j<=9;j++)s+=ring(x(j),y(q[j]),3.25,col)
      s+=t(369,y(q[9])+5,q[9].toFixed(1),40,13.2,col,680,'start')
    }
    s+=t(59,368,l,151,13.4,F,590,'start')+t(361,368,r,194,13.4,F,590,'end')+rule(391)+pair(212,425,p[6],391,I)
    return [s,468]
  }
  if(kind==='bracket'){
    // A marginal rate perturbation only over [a,b]. With fixed gross income z, delta liability is its integral.
    count(7)
    const [a,b,d]=words(p[0],3).map(Number),[t1,t2]=words(p[1]),[s1,s2]=words(p[2])
    const R=(b-a)*d,L=130,c=286
    check(a>=b-a&&b>a&&d>0,'Need positive tax band')
    s+=t(18,74,t1,391,13.4,F,645,'start')+t(18,247,t2,391,13.4,F,645,'start')
    s+=box(L,98,c-L,95,N,0,.11)+box(L,268,c-L,99,J,0,.09)
    for(const [x,v] of [[L,a],[c,b]])s+=path('M'+x+' 92V205M'+x+' 266V380',F,1,.7,'3 5')+t(x,217,String(v),109,13.3,F,635)+t(x,392,String(v),109,13.3,F,635)
    s+=path('M51 94V193H396 M51 268V367H396',F,1)+tip(396,193,0,F)+tip(396,367,0,F)
    s+=path('M51 193H130V111H286V193H390',N,2.5)+path('M51 367H130L286 280H390',J,2.6)
    s+=t(44,198,'0',32,13.4,F,585,'end')+t(44,372,'0',32,13.4,F,585,'end')+t(44,116,s1,40,13.3,N,690,'end')+t(44,285,s2,40,13.3,J,690,'end')+path('M52 111H130M52 280H286',F,1,.65,'4 5')
    s+=pill(209,155,p[3],N,146)+dot(208,323.5,J)+t(220,342,String(+((R/2).toFixed(2))),75,13.4,J,665,'start')
    s+=t(212,422,p[4],385,13.4,F,570)+rule(442)+half(476,p[5],p[6])
    return [s,520]
  }
  if(kind==='coalitions'){
    count(8)
    const [a,b,c]=words(p[0],3),names=[a,b,c],cols=[N,J,O]
    const sets=[[[0,1,2]],[[0,1],[2]],[[1],[0,2]],[[0],[1,2]],[[0],[1],[2]]]
    const labels=words(p[1],3)
    for(let q=0;q<3;q++)s+=t([95,242,351][q],78,labels[q],[162,115,108][q],13.4,F,625)
    for(const [i,row] of sets.entries()){
      const [g,h]=words(p[i+2]),v=119+i*65
      s+=rule(v-28)
      let x=95-(row.length*19+3*35-7)/2
      for(const group of row){
        const w=35*group.length+12
        s+=box(x,v-18,w,36,F,18,.08)
        for(const [j,n]of group.entries()){
          const z=x+23.5+35*j
          s+=circle(z,v,12.5,cols[n],.095)+t(z,v+5,names[n],22,13.8,cols[n],685)
        }
        x+=w+7
      }
      s+=t(242,v+5,g,112,13.6,I,590)+conn('M299 '+v+'h15',314,v,0,F)+t(362,v+5,h,86,13.7,O,665)
    }
    s+=rule(414)+pair(212,450,p[7],390,N)
    return [s,496]
  }

  if(kind==='vertical'){
    // Two linear marginal valuations for a pure public good. The same quantity enters both.
    count(7)
    const [a,b,d]=words(p[0],3),[yAxis,xAxis]=words(p[1]),[u,v,k]=words(p[2],3)
    const X=q=>54+52*q,Y=g=>344-23*g
    s+=legend(21,77,a,N,81)+legend(122,77,b,J,118)+legend(251,77,d,O,151)+t(17,104,yAxis,391,13.3,F,610,'start')
    s+=path('M54 117V344H389',F,1.1)+tip(390,344,0,F)
    for(const y of [0,2,4,5,7,9])s+=t(42,Y(y)+4,String(y),29,12.7,F,580,'end')
    for(const q of [0,2,4,6])s+=t(X(q),365,String(q),44,13.1,F,590)
    const q=X(2)
    s+=path('M54 '+Y(5)+'H366',F,1.65,.82,'5 5')+t(372,Y(5)-11,k,99,13.4,F,580,'end')
    s+=path('M54 '+Y(9)+'L366 '+Y(3),O,2.5)+path('M54 '+Y(5)+'L366 '+Y(2),N,2.1)+path('M54 '+Y(4)+'L366 '+Y(1),J,2.1)
    s+=box(q-7,Y(4),14,92,N,2,.18)+box(q-7,Y(7),14,69,J,2,.22)
    s+=t(q+14,Y(2)+15,u,72,13.1,N,650,'start')+t(q-14,Y(5.5)-3,v,70,13.1,J,650,'end')
    s+=ring(q,Y(7),4.2,O)+ring(q,Y(4),3.7,N)+ring(q,Y(3),3.7,J)+path('M262 229V345',O,1.2,.9,'3 5')+ring(262,229,4.5,O)
    s+=t(212,390,xAxis,378,13.2,F,600)+t(212,418,p[3],392,13.2,F,565)+rule(437)+half(473,p[4],p[5])+merge(504,537)+pair(212,565,p[6],393,O)
    return [s,613]
  }
  if(kind==='indexation'){
    count(7)
    const [a,b,c]=words(p[0],3),[l,m,r]=words(p[1],3)
    s+=legend(18,76,a,O,121)+legend(173,76,b,N,87)+legend(287,76,c,J,111)+t(19,106,p[2],391,13.3,F,560,'start')
    const X=h=>79+298*h,Y=v=>244-196*v
    for(const v of [-.50,-.25,0,.25,.50])s+=path('M79 '+Y(v)+'H377',F,1,v? .48:.75,'4 5')+t(64,Y(v)+5,(v>0?'+':'')+(v*1).toFixed(2)+'%',58,13.1,F,565,'end')
    for(const [v,c,sign] of [[.5,O,0],[0,N,1],[0,J,-1]]){
      s+=path('M79 '+Y(v)+'L377 '+Y(v+.5*sign),c,2.2)
      for(const h of [0,.5,1])s+=ring(X(h),Y(v+sign*.5*h),4,c)
    }
    for(const [i,k]of [l,m,r].entries())s+=t(X(i/2),370,k,94,13.25,F,610)
    s+=t(212,403,p[3],389,13.4,F,575)+rule(420)+half(456,p[4],p[5])+merge(497,521)+pair(212,550,p[6],390,O)
    return [s,594]
  }
  if(kind==='sharing'){
    count(7)
    const [a,b]=words(p[0]),[risk,tax]=words(p[1]).map(Number)
    check(risk>0&&tax>.13&&tax<.42&&risk<=1-tax,'Risk shares')
    const k=risk/(1-tax),X=x=>42+x*326
    s+=legend(21,76,a,N,155)+legend(219,76,b,J,163)
    for(let i=0;i<3;i++){
      const [label,detail]=words(p[2+i]),y=135+86*i,W=i===2?k:risk
      s+=t(20,y-18,label,195,14.6,I,655,'start')+t(404,y-18,detail,198,13.2,F,560,'end')
      s+=box(42,y,326,25,F,4,.058)+box(42,y,326*W*(i?1-tax:1),25,N,3,.92)
      const xx=X(W*(i?1-tax:1))
      if(i)s+=box(xx,y,326*W*tax,25,J,3,.84)
      s+=t(xx-7,y+18,(W*(i?1-tax:1)*100).toFixed(0),51,13.5,P,675,'end')
      if(i)s+=t((xx+X(W))/2,y+18,(W*tax*100).toFixed(0),326*W*tax-2,13.5,P,690)
    }
    s+=path('M'+X(risk)+' 135V333',N,1.05,.6,'3 4')+rule(352)+pair(212,387,p[5],390,N)+rule(432)+pair(212,468,p[6],391,J)
    return [s,517]
  }

  if(kind==='recovery'){
    count(7)
    const [base,end,q,fixed]=words(p[0],4).map(Number),W=end-base,H=W*q/4,z=Math.sqrt(1-fixed/H)
    check(W>0&&base>=0&&q>0&&z>.25&&z<.62,'Linear demand and two interior roots required')
    const a=W*(1-z)/2,b=W-a,X=x=>56+318*x/W,Y=n=>332-193*n/H,g=x=>q*x*(1-x/W)
    const [l,r]=words(p[1])
    s+=t(17,74,p[2],393,13.3,F,600,'start')+legend(24,103,l,N,173)+legend(230,103,r,J,152)
    const curve=(a,b)=>Array.from({length:121},(_,i)=>{const x=a+(b-a)*i/120;return X(x).toFixed(2)+' '+Y(g(x)).toFixed(2)}).join('L')
    s+=path('M56 124V332H393',F,1.1)+tip(393,332,0,F)+patch('M'+curve(a,b)+'Z',J,.16)
    s+=path('M56 '+Y(fixed)+'H374',J,1.8)+path('M'+curve(0,W),N,2.5)
    for(const n of [0,H,fixed])s+=t(45,Y(n)+5,String(+n.toFixed(1)),41,13,F,620,'end')
    s+=path('M56 '+Y(H)+'H212',F,1,.6,'4 5')+dot(215,Y(H),N)
    for(const w of [0,a,b,W]){
      if(w>0&&w<W)s+=path('M'+X(w)+' '+Y(fixed)+'V332',O,1.3,.9,'4 5')+ring(X(w),Y(fixed),4.6,O)
      s+=t(X(w),356,String(+(base+w).toFixed(2)),68,13.2,w>0&&w<W?O:F,650)
    }
    s+=t(212,386,p[3],385,13.3,F,575)+rule(405)+half(438,p[4],p[5])+merge(477,509)+pair(212,542,p[6],392,O)
    return [s,586]
  }
  if(kind==='median'){
    count(7)
    const people=words(p[0],5),[l,r]=words(p[1]),[a,b]=words(p[2])
    s+=t(212,77,p[3],385,13.4,F,600)
    const X=i=>52+80*i
    s+=conn('M26 129H401',401,129,0,F)
    for(let i=0;i<5;i++){
      const x=X(i),col=i===2?O:F
      s+=t(x,113,people[i],70,14.6,col,640)+ring(x,129,i===2?6:4,col)+path('M'+x+' 143V347',col,1,.48,'3 5')
    }
    for(const [j,name,cap,c] of [[0,l,a,N],[1,r,b,J]]){
      const y=179+j*113,x=j===0?X(2):X(0)
      s+=box(x-27,y+16,214,36,c,18,.1)+pill(j===0?96:329,y+39,name,O,129)
      for(let i=0;i<=2;i++)s+=circle(x+i*80,y+34,7,c)
      s+=t(x+80,y,cap,210,13.4,c,665)
    }
    s+=t(212,378,p[4],392,13.4,F,560)+rule(399)+pair(212,433,p[5],390,N)+rule(478)+pair(212,514,p[6],390,O)
    return [s,561]
  }
  if(kind==='attainable'){
    // The restricted set includes the unregulated allocation N. A and B share an objective.
    count(7)
    const [a,b]=words(p[0]),[u,v]=words(p[1]),[alpha,beta]=words(p[2]).map(Number)
    const X=x=>64+282*x,Y=y=>365-238*y,slope=alpha/beta,base=.16
    check(slope>1.15&&slope<1.445,'Interior tangency required')
    s+=legend(25,76,a,N,162)+legend(225,76,b,J,165)+t(16,108,v,125,13.3,F,610,'start')
    for(const [cost,c,n] of [[0,N,'A'],[1,J,'B']]){
      const f=x=>1-.35*x-.65*x*x-cost*(x-base)**2
      const end=cost?(-.03+Math.sqrt(.03**2+4*1.65*(1-base**2)))/(2*1.65):1
      const d='M'+Array.from({length:151},(_,i)=>{const u=end*i/150;return X(u).toFixed(2)+' '+Y(f(u)).toFixed(2)}).join('L')
      s+=patch(d+'H64Z',c,.075)+path(d,c,2.2)
      const x=(slope-.35+2*cost*base)/(1.3+2*cost),y=f(x)
      const l=Math.min(x,cost ? .16:.38,(.99-y)/slope),r=Math.min(1-x,cost ? .36:.18,(y-.024)/slope)
      s+=path('M'+X(x-l)+' '+Y(y+l*slope)+'L'+X(x+r)+' '+Y(y-r*slope),O,1.85,1,'5 4')+ring(X(x),Y(y),4.5,c)
      s+=t(X(x)+(cost?-15:16),Y(y)+(cost?21:-12),n,23,14.1,c,700)
    }
    s+=ring(X(base),Y(1-.35*base-.65*base*base),4.5,O)+t(X(base)+10,127,'N',23,14.1,O,700)
    s+=path('M64 119V365H382',F,1.1)+tip(384,365,0,F)+t(388,389,u,161,13.4,F,590,'end')
    s+=t(212,419,p[3],390,13.3,F,610)+rule(436)+half(471,p[4],p[5])+merge(511,541)+pair(212,572,p[6],390,O)
    return [s,618]
  }

  if(kind==='converge'){
    count(7)
    const [a,b]=words(p[0]),[up,dn,beta,T]=words(p[1],4).map(Number)
    check(up>=1.2&&up<=1.8&&dn>.2&&dn<.8&&beta*T>=1.2&&beta*T<2.6,'Need two sides of stationary dispersion')
    const X=q=>50+323*q/T,Y=z=>342-z*135
    s+=t(18,73,p[2],391,13.45,F,565,'start')+legend(23,104,a,N,172)+legend(231,104,b,J,165)
    s+=path('M50 113V342H390',F,1.1)+tip(390,342,0,F)+path('M50 207H373',O,1.3,1,'4 4')
    for(const h of [up,1,dn,0])s+=t(39,Y(h)+4,''+h,36,12.8,F,560,'end')
    for(let j=0;j<=4;j++){const x=X(T*j/4);s+=t(x,364,String(T*j/4),61,13.25,F,560)+path('M'+x+' 342v4',F,1)}
    for(const [initial,c]of [[up,N],[dn,J]]){
      const f=q=>Math.sqrt(1+(initial*initial-1)*Math.exp(-2*beta*q))
      const pts=Array.from({length:161},(_,j)=>X(T*j/160).toFixed(2)+' '+Y(f(T*j/160)).toFixed(2))
      s+=path('M'+pts.join('L'),c,2.3)+ring(X(0),Y(initial),4,c)+dot(X(T/4),Y(f(T/4)),c)
    }
    s+=t(212,393,p[3],389,13.3,F,590)+rule(415)+half(450,p[4],p[5])+merge(488,522)+pair(212,554,p[6],389,I)
    return [s,602]
  }
  if(kind==='placebo'||kind==='sepaired'){
    count(7)
    const max=kind==='placebo'?1:1.35
    const [a,b]=words(p[0]),X=v=>93+255*(v+.2)/(max+.2)
    s+=legend(24,76,a,N,163)+legend(226,76,b,O,164)+t(19,104,p[1],392,13.3,F,560,'start')
    for(const n of [-.2,0,.5,1])s+=path('M'+X(n)+' 123V360',F,n? .9:1.5,n? .49:.88,n?'3 5':'')+t(X(n),383,String(n),56,12.6,F,570)
    for(let i=0;i<3;i++){
      const [name,...vals]=words(p[2+i],5),y=160+i*81
      s+=t(17,y+4,name,69,13.65,I,625,'start')
      for(const [j,c]of [[0,N],[1,O]]){
        const u=y-15+30*j,b=+vals[j*2],se=+vals[j*2+1],v=b-1.96*se,w=b+1.96*se
        check(se>0&&v>=-.2&&w<=max,'Pair of interval bounds outside axis')
        s+=path('M'+X(v)+' '+u+'H'+X(w)+'m0 -5v10M'+X(v)+' '+(u-5)+'v10',c,1.7)+dot(X(b),u,c)+t(400,u+4,b.toFixed(2),48,13.7,c,640,'end')
      }
    }
    s+=t(212,415,p[5],385,13.1,F,570)+rule(434)+pair(212,468,p[6],390,N)
    return [s,514]
  }
  if(kind==='sumresponse'){
    // Show signed growth impulses and their running sums on the same dates.
    count(7)
    const [a,b]=words(p[0]),[l,r]=words(p[1]),[neg,pos]=words(p[2])
    const A=words(p[3],8).map(Number),B=words(p[4],8).map(Number)
    const add=(v,w)=>v+w
    check(Math.abs(A.reduce(add,0))<1e-6&&B.reduce(add,0)>.12,'First growth sequence must cancel')
    const H=64/Math.max(...[...A,...B].map(Math.abs)),X=i=>58+i*44
    s+=legend(18,73,a,N,172)+legend(219,73,b,J,185)+t(15,106,l,390,13.45,F,570,'start')
    s+=path('M35 188H389M35 420H389',F,1.1)+t(25,193,'0',25,13.1,F,545)+t(25,425,'0',25,13.1,F,545)
    s+=t(15,290,r,390,13.45,F,570,'start')
    for(let i=0;i<8;i++)s+=path('M'+X(i)+' 121V260 M'+X(i)+' 310V420',F,.86,.32,'3 4')+t(X(i),442,String(i+1),39,13.1,F,550)
    for(const [arr,c,off] of [[A,N,-14],[B,J,1]]){
      let z=0;const pts=arr.map((n,i)=>{
        const x=X(i)
        if(n)s+=box(x+off,188-Math.max(0,n*H),13,Math.abs(n*H),c,2,.81)
        z+=n;check(z>=-1e-6&&z<=1.1,'Nonnegative cumulative levels on a unit scale')
        const y=420-96*z
        s+=ring(x,y,3.9,c)
        return x+' '+y.toFixed(2)
      })
      s+=path('M35 420L'+pts.join('L'),c,1.95)
    }
    s+=t(212,470,p[5],390,13.1,F,565)+rule(487)+half(521,neg+'~'+words(p[6])[0],pos+'~'+words(p[6])[1])
    return [s,577]
  }

  if(kind==='cubic'){
    count(7)
    const [b,c,d,M]=words(p[0],4).map(Number),[l,r]=words(p[1]),[a,v]=words(p[2])
    const f=x=>x*(b+x*(c+d*x)),g=x=>b+x*(2*c+3*d*x),D=Math.sqrt(c*c-3*d*b),roots=[(-c-D)/(3*d),(-c+D)/(3*d)]
    check(d>0&&roots[0]>M*.15&&roots[0]<M*.5&&roots[1]<M*.92&&roots[1]>M*.67,'Cubic turning points outside plotting range')
    const X=x=>43+338*x/M,axis=(fn,y0,y1,c)=>{
      const h=Array.from({length:241},(_,i)=>fn(i*M/240)),mi=Math.min(...h),ma=Math.max(...h),Y=q=>y1-(q-mi)*(y1-y0)/(ma-mi)
      const pts=h.map((u,j)=>X(j*M/240).toFixed(2)+' '+Y(u).toFixed(2))
      s+=path('M43 '+(y0-10)+'V'+(y1+6)+'M43 '+Y(0)+'H387',F,1.15,.7)+t(31,Y(0)+4,'0',25,13.2,F,560,'end')
      s+=patch('M'+pts.join('L')+'L381 '+Y(0)+'H43Z',c,.075)+path('M'+pts.join('L'),c,2.3)
      for(const x of roots)s+=ring(X(x),Y(fn(x)),4.5,c)
    }
    for(const [j,x]of roots.entries())s+=path('M'+X(x)+' 106V'+(j?155:251)+(j?'M'+X(x)+' 186V251':'')+' M'+X(x)+' 302V426',O,1.1,.83,'3 5')
    s+=t(18,72,l,390,13.3,F,605,'start')+t(18,282,r,390,13.3,F,605,'start')
    axis(f,116,232,N);axis(g,305,417,J)
    s+=t(X(roots[0]),101,a,111,13.1,N,675)+t(X(roots[1]),176,v,130,13.1,N,675)
    for(const x of [0,...roots,M])s+=t(X(x),445,String(+x.toFixed(2)),65,13.25,F,590)
    s+=t(212,477,p[3],391,13.15,F,555)+rule(495)+half(530,p[4],p[5])+merge(568,599)+pair(212,629,p[6],394,O)
    return [s,678]
  }

  if(kind==='fuzzy'){
    count(7)
    const [a,b]=words(p[0]),[l,r]=words(p[1]),[p1,p2,y1,y2]=words(p[2],4).map(Number)
    check(p2>p1&&y2>y1&&[p1,p2,y1,y2].every(x=>x>10&&x<85),'Interior jumps required')
    s+=box(24,94,186,339,N,0,.044)+box(210,94,190,339,J,0,.045)+path('M210 84V436',F,1.2,.8,'4 4')
    s+=t(115,75,l,166,14.1,N,635)+t(309,75,r,170,14.1,J,635)
    for(const [i,m,n,c,k]of [[0,p1,p2,N,a],[1,y1,y2,J,b]]){
      const top=119+173*i,Y=v=>top+120-v*1.18,xx=210
      s+=t(34,top,k,148,14.7,c,680,'start')+path('M24 '+(top+139)+'H399',G,1.1)
      s+=path('M42 '+Y(m-9)+'L210 '+Y(m)+'M210 '+Y(n)+'L386 '+Y(n+5),c,2.15)
      s+=ring(xx,Y(m),3.6,c)+dot(xx,Y(n),c)+path('M224 '+Y(n)+'H235V'+Y(m)+'H224',O,1.5)
      s+=t(190,Y(m)+23,String(m)+'%',66,13.65,c,645,'end')+t(228,Y(n)-14,String(n)+'%',66,13.65,c,645,'start')
      s+=t(325,Y(m)+24,'增加 '+(n-m)+' 个百分点',138,13.25,O,655)
    }
    s+=t(212,462,p[3],382,13.15,F,590)+rule(482)+half(517,p[4],p[5])+merge(555,586)+pair(212,618,p[6],390,O)
    return [s,665]
  }

  if(kind==='absorb'){
    count(7)
    const [l,m,stop]=words(p[0],3).map(Number),[u,d]=words(p[1]),[all,live]=words(p[2])
    check(m>l&&l>0&&stop>0&&m*stop<2.5&&l*stop>.65,'Need distinct interior birth and death rates')
    s+=t(212,74,p[3],384,14,F,580)
    for(let i=0;i<=3;i++){
      const x=44+i*96,c=i?N:O
      s+=circle(x,155,23,c,.08)+ring(x,155,17,c)+t(x,161,String(i),30,16,c,655)
      if(i){
        const h=i>1?i:''
        s+=conn('M'+(x-11)+' 170q-37 53 -74 0',x-85,170,-125,O)+t(x-48,216,h+'μ',47,15,O,600)
        s+=conn('M'+(x+11)+' 140q37 -53 74 0',x+85,140,54,J)+t(x+48,93,h+'λ',49,15,J,620)
      }
    }
    s+=t(408,159,'…',24,19,F,650)+t(45,117,'退出',50,14,O,600)+legend(60,250,u,J,149)+legend(238,250,d,O,148)+rule(269)
    s+=t(212,297,p[4],383,13.6,I,600)
    const v=x=>Math.exp(-(m-l)*x),r=x=>(m-l*v(x))/(m-l),Y=y=>507-98*y,X=x=>49+257*x/stop
    const values=(f,rev=false)=>Array.from({length:81},(_,k)=>{const x=stop*(rev?80-k:k)/80;return X(x).toFixed(1)+' '+Y(f(x)).toFixed(2)})
    const a=values(v),b=values(r)
    s+=patch('M'+a.join('L')+'L'+values(r,true).join('L')+'Z',N,.064)
    for(let i of [0,1,2])s+=path('M49 '+Y(i)+'H306',F,1,i===1?.8:.38,'3 3')+t(32,Y(i)+5,String(i),24,13,F)
    s+=path('M49 311V507H306',F,1,.82)+path('M'+a.join('L'),N,2.4)+path('M'+b.join('L'),J,2.4)+dot(49,Y(1),N)
    for(const [f,k,c]of [[v,all,N],[r,live,J]]){
      const y=Y(f(stop))
      s+=dot(306,y,c)+t(362,y-1,k,84,13.5,c,620)+t(362,y+19,f(stop).toFixed(3),80,14,c,610)
    }
    for(let i of [0,.5,1])s+=t(X(i*stop),528,''+stop*i,51,13,F)
    s+=t(212,553,p[5],380,13.1,F,565)+rule(572)+pair(212,604,p[6],392,N)
    return [s,651]
  }
  if(kind==='logit'){
    count(7)
    const [z,b,a,d]=words(p[0],4).map(Number),[l,r]=words(p[1]),[mean,marg]=words(p[2])
    const g=x=>1/(1+Math.exp(-z-b*x)),u=x=>a+d*x,h=x=>b*g(x)*(1-g(x))
    check(g(0)>.65&&g(1)<1&&u(0)>.65&&u(1)<1&&b>0&&0<d&&h(0)<.35&&h(1)>0,'Need fitted levels in [.65,1], slopes in (0,.35)')
    s+=legend(31,73,l,N,152)+legend(233,73,r,J,155)
    const X=x=>58+x*308,Y=(y,i)=>i?479-420*y:258-420*(y-.65)
    for(let k=0;k<2;k++){
      s+=t(20,k?322:99,k?marg:mean,382,13.4,I,620,'start')
      for(let x of [0,.5,1]){
        s+=path('M'+X(x)+' '+Y(k?.35:1,k)+'V'+Y(k?0:.65,k),F,1,.5,'3 4')
        if(k)s+=t(X(x),504,x.toFixed(2),50,13,F)
      }
      for(let y of k?[0,.1,.2,.3]:[.7,.8,.9,1]){
        s+=path('M58 '+Y(y,k)+'H366',F,.95,.3,'3 4')+t(46,Y(y,k)+4,k?y.toFixed(1):Math.round(y*100)+'%',45,12.9,F,500,'end')
      }
      for(let [f,c]of [[k?h:g,N],[k?()=>d:u,J]]){
        const pts=Array.from({length:91},(_,i)=>X(i/90).toFixed(1)+' '+Y(f(i/90),k).toFixed(2))
        s+=path('M'+pts.join('L'),c,2.25,1,c===J?'7 4':'')
        for(let x of [0,.5,1])s+=ring(X(x),Y(f(x),k),3.4,c)
      }
      if(!k)for(let x of [0,.5,1])s+=t(X(x),282,x.toFixed(2),50,13,F)
    }
    for(let x of [0,.5,1])s+=t(X(x)+[25,0,0][x*2],Y(h(x),1)+(x===1?23:-14),h(x).toFixed(3),55,13.1,N,660)
    s+=t(212,535,p[3],379,13.5,F,590)+t(212,557,p[4],385,13,F,500)+rule(575)+half(606,p[5],p[6])
    return [s,652]
  }
  if(kind==='ages'){
    count(7)
    const [b,d,f]=words(p[0],3).map(Number),[z,r]=words(p[1])
    const X=x=>44+x*55,Y=y=>289-y*500,F1=x=>b+d*x+f*x*x,q=-d/(2*f)
    check(f>0&&q>0&&q<6&&F1(q)>.08&&Math.max(b,F1(6))<.45,'Need interior quadratic minimum')
    s+=t(16,73,p[2],395,13.8,I,625,'start')
    s+=path('M44 80V289H374',F,1.15,.7)
    const pts=Array.from({length:111},(_,i)=>X(6*i/110).toFixed(2)+' '+Y(F1(6*i/110)).toFixed(2))
    s+=patch('M'+pts.join('L')+'V289H44Z',N,.08)
    for(let i=0;i<=4;i++){
      s+=path('M44 '+Y(i*.1)+'H374',F,.95,.37,'3 4')+t(34,Y(i*.1)+4,(i*.1).toFixed(1),34,12.95,F,500,'end')
    }
    s+=path('M'+pts.slice(0,10).join('L'),N,2,1,'3 3')+path('M'+pts.slice(9).join('L'),N,2.4)
    for(let x of [.5,1,2,3,4,5,6])s+=t(X(x),311,String(x),25,12.7,F,520)
    s+=ring(44,Y(b),4,N)+path('M'+X(q)+' '+Y(F1(q))+'V289',O,1.35,.94,'4 3')+dot(X(q),Y(F1(q)),O)
    s+=t(135,107,z,135,13.4,N,635)+t(X(q),Y(F1(q))-23,r,146,13.4,O,650)
    s+=t(212,340,p[3],383,13.4,F,550)+rule(358)+half(391,p[4],p[5])+merge(429,464)+pair(212,497,p[6],391,O)
    return [s,543]
  }
  if(kind==='risks'){
    count(7)
    const [a,b,c]=words(p[1],3),[w,e,z]=words(p[0],3)
    s+=legend(28,78,w,N,112)+legend(170,78,e,O,108)+legend(292,78,z,F,96)
    for(const [i,n] of [a,b,c].entries())s+=t(176+96*i,125,n,86,13.65,i===1?O:F,605)
    s+=box(232,134,80,233,O,9,.046)+path('M132 142H400M132 365H400',G,.92)
    for(let i=0;i<3;i++){
      const [m,n,wa,wb,wc]=words(p[2+i],5),y=176+77*i
      s+=t(17,y-5,m,108,13.8,I,665,'start')+t(17,y+16,n,108,13.2,F,485,'start')
      s+=path('M145 '+y+'H392',G,1.25)
      for(let [j,wk]of [wa,wb,wc].entries()){
        const x=176+96*j,col=wk==='1'?O:wk==='0'?F:N
        s+=circle(x,y,22,P)+circle(x,y,22,col,wk==='0'?.04:.097)+t(x,y+5,wk,39,14.5,col,640)
      }
    }
    s+=pair(212,407,p[5],383,O)+rule(454)+pair(212,491,p[6],390,N)
    return [s,539]
  }
  if(kind==='shiftdemand'){
    count(7)
    const [d,u]=words(p[0]),[a,b]=words(p[1]),[v,m,k]=words(p[2],3)
    s+=legend(46,78,d,N,155)+legend(244,78,u,J,142)
    s+=t(19,111,p[3],381,13.6,I,620,'start')+path('M45 124V361H398',F,1)+tip(45,121,-90,F)+tip(401,361,0,F)
    s+=path('M82 216L370 338',N,2.15)+path('M119 127.67L370 234',J,2.15)
    const A=119,B=288,Y=x=>216+122*(x-82)/288
    s+=path('M119 '+Y(A)+'V361M288 '+(Y(B)-104)+'V361',F,1,.64,'4 4')+path('M119 '+Y(A)+'H288',O,1.24,.68,'4 4')
    s+=conn('M133 '+(Y(A)+7)+'L277 '+(Y(B)-5),277,Y(B)-5,23,N)+conn('M288 '+(Y(B)-9)+'V'+(Y(B)-94),288,Y(B)-94,-90,J)
    s+=dot(119,Y(A),N)+dot(288,Y(B),N)+dot(288,Y(B)-104,J)
    s+=t(118,Y(A)-17,v,101,13.3,N,665)+t(231,Y(B)+25,m,94,13.35,N,665)+t(300,Y(B)-22-104,k,156,13.4,J,665)
    s+=t(A,387,a,141,13.6,F,550)+t(B,387,b,151,13.6,F,550)+t(212,418,p[4],382,13.6,F,570)
    s+=rule(436)+pair(212,469,p[5],387,N)+rule(511)+pair(212,542,p[6],383,J)
    return [s,585]
  }
  if(kind==='neck'){
    count(7)
    const [b,d,x0,x1]=words(p[0],4).map(Number),[u,v]=words(p[1]),k=-b/(2*d)
    check(d<0&&x0<k&&k<x1,'Need internal maximum')
    const X=x=>42+338*(x-x0)/(x1-x0),Y=x=>289-174*Math.exp(d*(x-k)**2)
    const pts=Array.from({length:131},(_,i)=>{let x=x0+(x1-x0)*i/130;return X(x).toFixed(1)+' '+Y(x).toFixed(1)})
    s+=t(212,70,p[2],378,13.3,I,620)
    s+=patch('M'+pts.join('L')+'V289H42Z',J,.076)+path('M42 109V289H382',F,1.13)
    for(let y of [0,.5,1]){
      s+=t(31,294-174*y,''+y,29,13.2,F,530,'end')+path('M42 '+(289-174*y)+'H380',F,1,.48,'4 4')
    }
    s+=path('M'+pts.join('L'),N,2.6)+path('M'+X(k)+' 115V289',O,1.3,.88,'4 4')+dot(X(k),115,O)
    s+=t(X(k),98,'峰值位置 '+k.toFixed(3),172,13.5,O,660)
    for(let i=0;i<=3;i++)s+=t(42+338*i/3,311,(x0+(x1-x0)*i/3).toFixed(2),55,13.3,F)
    s+=t(212,341,p[3],392,13.7,F,555)+rule(360)
    s+=conn('M103 449C130 374 295 374 321 449',321,449,67,N)+pill(212,397,u,N,220)
    s+=half(474,p[4],p[5])
    s+=conn('M321 513C296 580 130 580 103 513',103,513,-110,J)+pill(212,568,v,J,252)
    s+=rule(602)+pair(212,634,p[6],392,O)
    return [s,678]
  }
  if(kind==='posterior'){
    count(7)
    const [w,l,r,f,g]=words(p[0],5).map(Number),[a,b]=words(p[1]),[t1,t2]=words(p[2])
    const pre=(1-f)*w+g*(1-w),u=x=>x?l:1-l,v=x=>x?r:1-r
    check(l>0&&l<.5&&r>.5&&r<1&&pre>0&&pre<1,'Need opposing hypotheses')
    s+=legend(24,78,a,N,152)+legend(250,78,b,J,146)
    for(const [i,name,x]of [[0,t1,w],[1,t2,pre]]){
      let y=117+i*68
      s+=t(18,y,name,130,13.8,I,615,'start')
      s+=box(152,y-21,245*x,31,N,0,.12)+box(152+245*x,y-21,245*(1-x),31,J,0,.13)
      s+=t(152+122.5*x,y,(x*100).toFixed(0)+'%',60,14,N,645)+t(397-122.5*(1-x),y,((1-x)*100).toFixed(0)+'%',60,14,J,645)
      if(!i)s+=path('M'+(152+245*x)+' 128L'+(152+245*pre)+' 163',O,1.6)
    }
    s+=t(212,238,p[3],390,13.6,F,555)+rule(259)
    for(let i=0;i<2;i++){
      const x=106+212*i,y=342,a=pre*u(!i),b=(1-pre)*v(!i),q=a/(a+b)
      const [name,reason]=words(p[4+i])
      s+=t(x,297,name,178,15.4,I,650)+t(x,319,reason,187,13.35,F,560)
      s+=box(x-72,y,144,18,G,4,.55)+box(x-72,y,144*a,18,N,0,.9)+box(x-72+144*a,y,144*b,18,J,0,.9)
      s+=t(x,386,Math.round(a*100)+'% ＋ '+Math.round(b*100)+'% ＝ '+Math.round((a+b)*100)+'%',183,13.4,F,605)
      s+=down(x,400,431,F)+box(x-72,446,144*q,20,N,0,.88)+box(x-72+144*q,446,144*(1-q),20,J,0,.88)
      s+=t(x,494,'反转型占 '+(q*100).toFixed(0)+'%',165,14.7,N,690)
    }
    s+=rule(523)+pair(212,557,p[6],396,O)
    return [s,600]
  }
  if(kind==='variety'){
    count(7)
    const [l,r]=words(p[0]),[a,b]=words(p[1]),rho=+p[2]
    check(rho>.4&&rho<.6,'Need utility elasticity near half')
    s+=t(212,72,p[3],379,13.35,I,650)
    const X=x=>212+82*Math.log2(x),Y=x=>285-625*((1-rho)*Math.pow(x,-rho)+rho*Math.pow(x,1-rho)-1)
    const pts=Array.from({length:181},(_,i)=>{const x=2**(i/45-2);return X(x).toFixed(1)+' '+Y(x).toFixed(2)})
    s+=patch('M'+pts.join('L')+'V285H48Z',N,.062)+path('M48 98V285H380',F,1.1)
    for(let y of [1,1.1,1.2,1.3]){
      const h=285-625*(y-1)
      s+=t(38,h+5,y.toFixed(1),35,13,F,565,'end')+path('M48 '+h+'H376',F,1,.45,'4 4')
    }
    s+=path('M'+pts.join('L'),N,2.4)
    for(let x of [.25,.5,1,2,4])s+=t(X(x),312,String(x),60,13.3,F)+dot(X(x),Y(x),x===1?O:N)
    s+=t(212,191,'每种销量与总成本的取舍',205,13.2,F,540)
    s+=down(212,234,276,O)+pill(212,224,'总成本最低',O)
    s+=t(212,340,p[4],393,13.15,F,530)+rule(359)+t(106,394,l,181,15.5,N,670)+t(318,394,r,181,15.5,J,670)
    s+=t(106,419,a,181,13.1,F)+t(318,419,b,181,13.1,F)+merge(438,473)
    s+=pair(212,505,p[5],388,O)+rule(549)+pair(212,580,p[6],386,J)
    return [s,627]
  }
  if(kind==='startcost'){
    count(7)
    const [a,b]=words(p[0]),max=Number(p[3])
    s+=legend(34,79,a,N,160)+legend(230,79,b,J,162)+t(20,111,p[4],381,13.4,I,605,'start')
    for(let i=0;i<2;i++){
      const [name,k,m,n]=words(p[i+1],4),x=36+350*(+m)/max,y=166+146*i
      check(+m>0&&+n>+m&&+n<=max,'Cost shares out of bounds')
      s+=t(36,y-13,name,142,15.3,I,670,'start')+t(385,y-13,k,190,13.35,F,600,'end')
      s+=box(36,y,350,22,G,0,.42)+box(36,y,x-36,22,N,0,.87)+box(x,y,(+n-m)*350/max,22,J,0,.89)
      s+=t(36,y+51,m+'% ＋ '+(+n-m).toFixed(2)+'% ＝ '+n+'%',350,14.4,I,615,'start')
      for(let j=0;j<=4;j++)s+=path('M'+(36+87.5*j)+' '+(y+68)+'v5',F,1.2)+t(36+87.5*j,y+90,(max*j/4)+'%',58,13,F)
    }
    s+=rule(430)+pair(212,464,p[5],390,N)+rule(510)+pair(212,545,p[6],388,J)
    return [s,593]
  }
  if(kind==='rebase'){
    count(7)
    const labs=words(p[0],3),[w,z]=words(p[1])
    for(let i=0;i<3;i++){
      const x=83+129*i
      s+=box(x-59,77,118,36,N,6,i===2?.14:.062)+t(x,100,labs[i],109,14.2,N,660)
    }
    s+=t(212,66,w,391,13.8,I,600)
    s+=path('M25 121v7H271V121M283 121v7H400V121',F,1.33)
    s+=t(146,152,'合并为参照组',213,13.35,F,600)+t(341,152,'单独比较',112,13.35,F,600)
    s+=conn('M149 167Q149 210 248 210Q341 210 341 168',341,168,-90,N)+pill(248,213,p[2],N,234)+rule(247)
    s+=t(212,279,z,392,13.8,I,625)
    for(let i=0;i<3;i++){
      const x=83+129*i
      s+=box(x-59,302,118,36,i===2?O:J,6,i?.12:.065)+t(x,325,labs[i],109,14.2,i===2?O:J,660)
    }
    s+=conn('M83 348Q83 386 147 386Q212 386 212 348',212,348,-90,J)+conn('M217 348Q217 386 280 386Q341 386 341 348',341,348,-90,O)
    const [a,b]=words(p[3])
    s+=t(107,414,a,182,13.8,J,655)+t(317,414,b,180,13.8,O,655)
    s+=rule(442)+pair(212,478,p[4],386,N)+rule(526)+pair(212,561,p[5],386,J)+t(212,617,p[6],388,13,F,555)
    return [s,646]
  }
  if(kind==='holders'){
    count(7)
    const [k,l,m]=words(p[0],3),[a,b,c]=words(p[1],3).map(Number),[u,v]=words(p[2])
    check(a>0&&a<b&&b<c&&c<9.25,'Three rising medians, within 0–9.25')
    const X=x=>38+348*x/9.25
    s+=t(212,73,p[3],384,13.5,I,600)
    for(let [i,w,n,col]of [[0,k,a,N],[1,l,b,J],[2,m,c,O]]){
      let y=138+i*81
      s+=path('M38 '+y+'H386',F,1,.47)+path('M38 '+y+'H'+X(n),col,5,.53)+ring(X(n),y,5,col)
      s+=t(37,y-20,w,214,14.35,col,660,'start')+t(386,y-20,n.toFixed(2),72,15,col,690,'end')
      if(i<2)s+=path('M'+X(n)+' '+(y+10)+'V'+(y+243-i*81),col,1,.55,'4 4')
    }
    s+=path('M'+X(c)+' 310V381',O,1,.65,'4 4')+path('M38 344H386',F,1)
    for(let x of [0,2,4,6,8,9.25])s+=path('M'+X(x)+' 340v9',F,1)+t(X(x),367,String(x),42,13,F)
    s+=path('M'+X(a)+' 379v17H'+X(b)+'V379',N,1.8)+path('M'+X(b)+' 400v13H'+X(c)+'V379',O,1.7)
    s+=t(96,428,u,173,13.7,N,645)+t(286,446,v,221,13.7,O,645)
    s+=rule(469)+half(500,p[4],p[5])+merge(540,579)+pair(212,613,p[6],391,J)
    return [s,657]
  }
  if(kind==='budget'){
    count(7)
    const [gg,ww]=words(p[0])
    const data=p.slice(1,4).map(r=>words(r,3))
    s+=pair(212,75,p[4],393,N)
    for(let i=0;i<2;i++){
      let yy=143+221*i,org=i?286:191,sc=i?80:1790
      s+=t(18,yy,i?ww:gg,386,14,I,640,'start')
      s+=path('M'+org+' '+(yy+14)+'v154',F,1.14,.87)+t(org,yy+188,'0',24,13.4,F)
      for(let [j,row]of data.entries()){
        let val=+row[i+1],col=val>0?J:O,y=yy+40+j*48,x=org+sc*val
        check(x>126&&x<344,'Budget plot out of range')
        s+=t(18,y+4,row[0],88,13.3,I,570,'start')+path('M108 '+y+'H399',F,1,.38,'3 4')
        s+=box(Math.min(x,org),y-5,Math.abs(x-org),10,col,1,.37)+dot(x,y,col)+t(x+(val>0?9:-9),y+5,(val>0?'+':'−')+Math.abs(val).toFixed(2),50,13.6,col,665,val>0?'start':'end')
      }
    }
    s+=rule(571)+pair(212,605,p[5],384,N)+rule(651)+pair(212,685,p[6],384,J)
    return [s,731]
  }
  if(kind==='safeasset'){
    count(7)
    const [a,b]=words(p[0]),[c,d]=words(p[1]),[e,f]=words(p[2])
    s+=pair(212,76,p[3],394,N,'middle',true)+fork(114,174)
    s+=pill(102,135,a,N,177)+pill(322,135,b,J,181)
    s+=half(199,p[4],p[5])
    for(let i=0;i<4;i++){
      let cx=106+212*(i>>1),x=54+106*i,col=[N,O,J,J][i]
      s+=conn('M'+cx+' 238Q'+x+' 262 '+x+' 306',x,306,90,col)
      s+=pill(x,280,[c,d,e,f][i],col,101)
    }
    s+=t(212,339,'冲击当期非贸易品产出变化，单位为百分比',392,13.6,I,650)
    const out=[-.3,-3.1,0,0],peak=[5.9,7.9,.4,.1]
    for(let j=0;j<2;j++){
      const y=j?661:367
      s+=path('M23 '+y+'H401',F,1.15)
      if(j)s+=t(212,541,'货币累计升值的峰值，单位为百分比',392,13.6,I,650)
      for(let i=0;i<4;i++){
        const c=[N,O,J,J][i],x=54+106*i,v=(j?peak:out)[i],h=v*(j?11:36)
        s+=path('M'+x+' '+(j?576:360)+'V'+(j?676:491),F,.87,.4,'3 4')
        if(v)s+=box(x-12,Math.min(y-h,y),24,Math.abs(h),c,0,.38)
        s+=ring(x,y-h,3.6,c)+t(x,y-h+(j?-13:25),String(v).replace('-','−'),68,14.7,c,660)
      }
    }
    s+=rule(697)+pair(212,731,p[6],390,O)
    return [s,777]
  }
  if(kind==='backcast'){
    count(7)
    const [start,base,last,end]=words(p[0],4).map(Number),[a,b]=words(p[1])
    check(last>base&&base>start&&end===last+1&&last-start<=16,'Need consecutive backcast and short sample windows')
    const X=z=>31+362*(z-start)/(end-start+1),c=X(last)
    s+=box(c,82,X(last+1)-c,212,O,1,.08)
    for(let x=start;x<=end;x++){
      s+=box(X(x)+1.5,128,X(x+1)-X(x)-3,21,x<last?G:N,3,x<last?.45:.83)
      s+=box(X(x)+1.5,257,X(x+1)-X(x)-3,21,x===end?G:J,3,x===end?.43:.84)
    }
    s+=t(30,109,a,305,14.4,N,664,'start')+t(30,244,b,291,14.4,J,665,'start')
    s+=t(379,108,last+'–'+String(end).slice(-2),76,13.15,N,655)+t(34,308,''+start,46,13,F)+t(X(base)+11,308,''+base,44,13,F)+t(c+10,308,''+last,48,13,F)
    s+=conn('M366 154C366 206 183 194 144 218',144,218,153,N)+pill(205,179,p[2],N,250)
    s+=path('M'+(X(base)+9)+' 318V329H'+(c+9)+'V318',O,1.35)+t(267,354,p[3],277,13.5,O,650)
    s+=rule(377)+half(413,p[4],p[5])+merge(453,493)+pair(212,523,p[6],387,N)
    return [s,570]
  }
  if(kind==='spirals'){
    count(7)
    const [a,b]=words(p[1]),[m,n]=words(p[4])
    s+=pair(212,78,p[0],383,N,'middle',true)
    s+=conn('M159 119Q116 134 116 209',116,209,90,N)+conn('M265 119Q308 134 308 209',308,209,90,O)
    s+=pill(108,160,a,N,168)+pill(316,160,b,O,172)
    s+=pair(114,237,p[2],157,N)+pair(310,237,p[3],154,O)
    s+=conn('M116 280Q116 360 165 389',165,389,31,N)+conn('M308 280Q308 360 259 389',259,389,150,O)
    s+=pill(109,328,m,N,168)+pill(315,328,n,O,167)+pair(212,421,p[5],340,J)
    s+=conn('M125 451C32 436 13 359 13 269V176C13 108 42 81 89 81',89,81,0,N)
    s+=conn('M299 451C392 436 411 359 411 269V176C411 108 382 81 335 81',335,81,180,O,'5 4')
    s+=rule(486)+pair(212,520,p[6],391,I)
    return [s,563]
  }
  if(kind==='fiscal'){
    count(7)
    const [tx,g]=words(p[0]),[v,a]=words(p[1]).map(Number),[y,z]=words(p[2])
    check(v>a&&a>0&&a/v>.40&&a/v<.74,'Tax adjustment needs positive and visible pieces')
    s+=t(212,75,tx,380,14.35,I,655)
    const x=30+364*a/v
    s+=path('M30 118v-9H394v9',F,1.25)+pill(212,112,g,N,233)
    s+=box(30,137,x-30,41,O,0,.115)+box(x,137,394-x,41,N,0,.09)
    s+=t((30+x)/2,163,a.toFixed(2)+'%',124,16,O,665)+t((x+394)/2,163,(v-a).toFixed(2)+'%',88,16,N,665)
    s+=t((30+x)/2,201,y,203,13.4,O,665)+t((x+394)/2,201,z,112,13.5,N,660)
    s+=pair(107,261,p[3],184,J)+path('M'+(x+394)/2+' 216V285',N,1.8)
    s+=path('M107 300C107 337 212 310 212 370',J,1.8)+path('M'+(x+394)/2+' 285C'+(x+394)/2+' 337 212 310 212 370',N,1.8)
    s+=ring(212,369,3.6,N)+pair(212,400,p[4],382,I)
    s+=rule(450)+half(487,p[5],p[6])
    return [s,538]
  }
  if(kind==='idea'){
    count(7)
    const labels=words(p[0],3),[a,b]=words(p[1]),[l,r]=words(p[3])
    s+=t(212,73,p[2],391,13.8,I,620)
    for(let i=0;i<3;i++){
      const c=[F,N,J][i],x=15+132*i
      s+=box(x,107,130,46,c,4,.09)+t(x+65,135,labels[i],120,13.8,c,665)
    }
    s+=path('M15 163H410',F,1.18)+tip(412,163,0,F)+dot(146,163,N)+dot(278,163,J)
    s+=t(146,98,a,128,13.2,N,645)+t(278,98,b,130,13.2,J,645)
    s+=path('M80 172V205M71 205H89',F,1.7)+t(80,227,'未试做',92,13.3,F,605)
    s+=conn('M212 173C212 252 106 234 106 298',106,298,90,N)+conn('M344 173C344 251 318 234 318 298',318,298,90,J)
    s+=pill(216,249,'试做一期',N,141)+half(327,p[4],p[5])
    for(let j=0;j<2;j++){
      let x=106+212*j,c=j?J:N
      s+=path('M'+x+' 360v22',c,1.6)+ring(x,386,3.5,c)+t(x,415,j?r:l,186,14.2,c,675)
    }
    s+=rule(442)+pair(212,477,p[6],387,O)
    return [s,520]
  }
  if(kind==='wedge'){
    count(7)
    const [a,b]=words(p[0]),[e1,e2,L,k,z]=words(p[1],5).map(Number)
    check(e2>e1&&0<e1&&L>0&&L<1&&k>0&&z>0,'Require two increasing elasticities, partial organization and positive weights')
    const val=(x,i)=>(i-L)*z/(k+L)/x
    const X=x=>57+305*(x-e1)/(e2-e1),Y=y=>141+166*val(e1,1)-166*y
    check(val(e1,1)<.7&&val(e1,0)>-.5&&val(e1,1)-val(e1,0)<1.08,'Keep tax wedges in bounds')
    const y=i=>Y(val(e1,i)),Y0=Y(0)
    s+=legend(55,76,a,N,132)+legend(226,76,b,O,149)+t(212,108,p[2],388,13.25,I,605)
    s+=path('M57 128V345M57 '+Y0+'H383',F,1.12)+t(39,Y0+5,'0',18,13,F)
    for(let [i,c]of [[1,N],[0,O]]){
      const pts=Array.from({length:131},(_,j)=>{const x=e1+(e2-e1)*j/130;return X(x).toFixed(1)+' '+Y(val(x,i)).toFixed(1)})
      s+=patch('M'+pts.join('L')+'V'+Y0+'H57Z',c,.061)+path('M'+pts.join('L'),c,2.2)
      for(let x of [e1,e2]){
        s+=dot(X(x),Y(val(x,i)),c)+t(X(x)+(x===e1?33:0),Y(val(x,i))+(i?-13:24),(100*val(x,i)).toFixed(1).replace('-','−')+'%',70,13.4,c,660)
      }
    }
    for(let i=0;i<=3;i++)s+=t(57+305*i/3,370,(e1+(e2-e1)*i/3).toFixed(1),51,13,F)
    s+=t(212,401,p[3],386,13.25,F,535)+t(212,424,p[4],386,13.2,F,540)+rule(446)+pair(212,477,p[5],390,N)+rule(520)+pair(212,552,p[6],390,O)
    return [s,600]
  }
  if(kind==='standardize'){
    count(7)
    const [a,b]=words(p[0]),[small,large]=words(p[1]),[young,old]=words(p[2])
    s+=t(212,77,p[3],392,13.6,I,620)+t(108,113,young,82,13.25,N,640,'start')+t(390,113,old,95,13.25,N,645,'end')
    for(let i=0;i<9;i++){
      let x=110+32*i
      s+=box(x,136,27,23,N,4,.114)+t(x+14,153,'w'+(i+1),26,12.7,N,600)
      for(let j=0;j<8;j++){
        let y=190+29*j
        s+=box(x,y,27,24,j===0?J:j===7?O:F,4,(j===0||j===7)?.126:.052)
        s+=circle(x+14,y+12,(j===0||j===7)?3.1:1.7,j===0?J:j===7?O:F,.82)
      }
      s+=down(x+14,162,185,N)+path('M'+(x+14)+' 208V394',N,1,.37,'3 4')+tip(x+14,391,90,N)
    }
    s+=t(93,153,a,77,13.5,N,640,'end')+t(93,208,small,79,13.4,J,660,'end')+t(93,410,large,79,13.4,O,660,'end')
    s+=t(54,309,b,76,13.2,F,555)+path('M93 224Q47 233 47 283M47 322Q47 377 93 389',F,1,.55)
    s+=t(212,455,p[4],391,13.3,F,545)+rule(474)+pair(212,505,p[5],388,J)+rule(555)+pair(212,587,p[6],385,O)
    return [s,631]
  }
  if(kind==='payline'){
    count(7)
    const [lo,hi]=words(p[0]),[pos,flat,neg]=words(p[1],3)
    s+=t(212,77,p[2],394,14,I,620)
    s+=path('M51 108V321H381',F,1.15)+path('M51 202H348',N,2.6)
    s+=path('M51 202L348 116',O,2.2)+path('M51 202L348 288',J,2.2)
    s+=conn('M146 175L240 147',240,147,-16,O)+conn('M228 253L128 224',128,224,196,J)
    s+=dot(348,116,O)+dot(51,202,J)+pill(317,103,pos,O,145)+pill(317,275,neg,J,139)
    s+=pill(220,205,flat,N,151)+ring(348,202,3.2,N)
    s+=t(51,345,lo,151,13.7,F,610,'start')+t(369,345,hi,151,13.7,F,610,'end')+t(212,375,p[3],386,13.4,F)
    s+=rule(394)+half(423,p[4],p[5],J,O)+merge(461,490,J,O)+banner(519,p[6],N)
    return [s,562]
  }
  if(kind==='equalize'){
    count(7)
    const [a,b]=words(p[0]),[ratio,elasticity]=words(p[1]).map(Number)
    check(ratio>=1&&ratio<=1.55&&elasticity>=1.9&&elasticity<=3.2,'Use moderate technology ratios and elasticities')
    const rho=1-1/elasticity,k=ratio**(elasticity-1),star=k/(1+k)
    const va=x=>ratio**rho*x**(rho-1),vb=x=>(1-x)**(rho-1),Y=x=>((ratio*x)**rho+(1-x)**rho)**(1/rho)
    const X=x=>42+344*(x-.1)/.8,top=Math.max(va(.1),vb(.9)),low=Math.min(va(.9),vb(.1)),base=Y(.1),y0=v=>254-126*(v-low)/(top-low),y1=v=>473-107*(v-base)/(Y(star)-base)
    const graph=(fn,ys,c)=>{
      const pts=Array.from({length:161},(_,i)=>{let x=.1+i*.005;return X(x).toFixed(1)+' '+ys(fn(x)).toFixed(1)})
      return path('M'+pts.join('L'),c,2.2)
    }
    s+=legend(48,79,a,N,142)+legend(231,79,b,O,152)+t(212,108,p[2],388,13.45,I,580)
    s+=path('M42 118V268H391M42 349V486H391',F,1.05)+graph(va,y0,N)+graph(vb,y0,O)+graph(Y,y1,J)
    const q=X(star)
    s+=path('M'+q+' 128V486',J,1.15,.75,'4 5')+ring(q,y0(va(star)),4.2,J)+dot(q,366,J)
    s+=t(42,291,'10%',58,13,F,560)+t(386,291,'90%',58,13,F,560)
    s+=pill(q,290,(100*star).toFixed(1)+'%',J,83)+box(11,306,402,30,P)+t(212,326,p[3],391,13.55,J,660)
    s+=pill(q,353,p[4],J,141)
    s+=t(212,514,p[5],394,13.1,F,535)+rule(532)+pair(212,567,p[6],390,N)
    return [s,614]
  }
  if(kind==='learncut'){
    count(7)
    const [a,b]=words(p[0]),[l,r]=words(p[1])
    const X=x=>210+52*x,Y=x=>258-113*Math.exp(-x*x/2),c=.65,m=X(c)
    for(let [lo,hi,col]of [[-3.45,c,N],[c,3.45,O]]){
      const pts=Array.from({length:111},(_,i)=>{let x=lo+i/110*(hi-lo);return X(x).toFixed(1)+' '+Y(x).toFixed(1)})
      s+=patch('M'+pts.join('L')+'V258H'+X(lo)+'Z',col,.115)+path('M'+pts.join('L'),col,2.3)
    }
    s+=t(212,78,p[2],388,13.5,I,600)+path('M30 258H397',F,1.13)+path('M'+m+' 122V258',F,1.1,.82,'4 4')
    s+=ring(m,Y(c),4,J)+pill(m,115,p[3],J,189)+t(114,168,a,111,15.3,N,660)+t(343,168,b,111,15.3,O,660)
    s+=conn('M116 179Q116 194 151 217',151,217,33,N)+conn('M340 179Q336 202 289 223',289,223,156,O)
    s+=t(31,283,l,155,13.5,F,570,'start')+t(391,283,r,146,13.5,F,570,'end')+t(212,310,p[4],388,13.45,F,560)
    s+=rule(330)+pair(212,362,p[5],386,N)+rule(409)+pair(212,442,p[6],386,O)
    return [s,497]
  }
  if(kind==='twoway'){
    count(7)
    const [a,b]=words(p[0]),[ab,ba,ay,by]=words(p[1],4)
    s+=t(212,78,p[2],389,13.4,I,605)+box(13,169,113,53,N,22,.10)+box(298,169,113,53,J,22,.10)
    s+=t(69,201,a,105,16.2,N,680)+t(354,201,b,106,16.2,J,680)
    s+=conn('M83 162C100 88 323 88 341 162',341,162,77,N)+pill(212,114,ab,N,146)
    s+=conn('M295 203Q212 263 129 203',129,203,214,J,'5 4')+pill(212,237,ba,J,131)
    s+=conn('M68 229Q70 359 178 359',178,359,0,N)+conn('M356 229Q354 359 246 359',246,359,180,O,'5 4')
    s+=pill(91,302,ay,N,145)+pill(331,302,by,O,143)
    s+=circle(212,359,30,N,.068)+t(212,365,p[3],59,14.9,N,660)
    s+=t(212,415,p[4],390,13.5,F,570)+rule(435)+pair(212,468,p[5],389,N)+rule(512)+pair(212,544,p[6],390,O)
    return [s,596]
  }
  if(kind==='horizons'){
    count(7)
    const [before,now,later]=words(p[0],3),[early,late]=words(p[1])
    s+=pair(212,73,p[2],386,N)+down(212,109,147,N)+pill(212,167,p[3],J,335)
    let X=i=>36+19.6*i
    s+=path('M36 316H391',F,1.12)
    for(let [i,y,c]of [[0,205,N],[5,229,N],[12,251,F],[18,282,O]]){
      let x=X(i)
      s+=conn('M212 184C212 '+y+' '+x+' '+(y-7)+' '+x+' 305',x,305,90,c,i===12?'4 4':'')
    }
    for(let i=0;i<=18;i++){
      const c=i<=5?N:i>15?O:F
      s+=i===0||i===5||i===12||i===18?ring(X(i),316,4,c):circle(X(i),316,2.25,c)
      if([0,5,12,15,18].includes(i))s+=t(X(i),344,String(i),32,13.7,c,600)
    }
    s+=box(26,360,118,25,N,6,.08)+box(339,360,60,25,O,6,.08)
    s+=t(85,378,early,112,13.2,N,605)+t(369,378,late,56,13.2,O,625)
    s+=t(212,413,p[4],390,13.25,F,550)+rule(429)
    for(let [x,n,c]of [[77,before,N],[212,now,J],[347,later,O]])s+=t(x,461,n,111,13.7,c,680)
    s+=conn('M136 456H151',151,456,0,F)+conn('M272 456H287',287,456,0,F)
    s+=pair(212,496,p[5],390,J)+rule(539)+pair(212,570,p[6],390,O)
    return [s,619]
  }
  if(kind==='discipline'){
    count(7)
    const [a,b]=words(p[0]),[l,h]=words(p[1])
    const X=x=>48+332*x,Y=y=>354-280*y,d=x=>.84-.54*x,w=x=>.09+.12/(1-x)
    let l0=0,h0=.86
    for(let i=0;i<45;i++){let x=(l0+h0)/2;if(w(x)>d(x))h0=x;else l0=x}
    const m=X(l0),j=Y(w(l0))
    s+=legend(38,79,a,N,158)+legend(231,79,b,O,157)
    s+=path('M48 117V354H380V115',F,1.04,.85)+t(48,105,l,107,13.6,F,600)
    const pts=Array.from({length:151},(_,i)=>{let x=.854*i/150;return X(x).toFixed(1)+' '+Y(w(x)).toFixed(1)})
    s+=path('M48 '+Y(.84)+'L380 '+Y(.3),N,2.3)+path('M'+pts.join('L'),O,2.3)
    s+=path('M48 '+j+'H'+m+'V354',J,1.05,.82,'4 5')+ring(m,j,4.5,J)
    s+=t(44,j+5,'w*',28,13.4,J,630,'end')+pill(m-22,j-29,p[2],J,90)
    s+=t(m,378,'L*',40,13.8,J,650)+t(380,378,'N',33,13.6,F,600)+t(48,379,h,138,13.5,F,580,'start')
    s+=path('M'+m+' 390V399H380V390',J,1.5)+t((m+380)/2,421,p[3],112,13.5,J,620)
    s+=t(212,454,p[4],390,13.25,F,545)+rule(472)+pair(212,505,p[5],390,N)+rule(550)+pair(212,584,p[6],390,O)
    return [s,638]
  }
  if(kind==='permits'){
    count(7)
    const [a,b]=words(p[0]),[i,j]=words(p[1])
    for(let [y,str,c]of [[86,a,N],[290,b,J]]){
      s+=t(212,y,str,361,16,c,690)
      const x=y+74
      s+=dot(34,x,F)+dot(390,x,c)
      if(y===86){
        s+=conn('M41 '+x+'H94',94,x,0,c)+conn('M163 '+x+'H260',260,x,0,c)+conn('M330 '+x+'H382',382,x,0,c)
        for(let [d,v] of [[128,i],[295,j]])s+=box(d-28,x-19,56,38,c,10,.08)+t(d,x+5,v,54,13.8,c,670)
      }else{
        for(let [d,v,dg]of [[x-30,i,51],[x+30,j,-51]]){
          s+=path('M40 '+x+'C85 '+x+' 85 '+d+' 139 '+d+'H177',c,1.65)+conn('M247 '+d+'H281C326 '+d+' 344 '+x+' 382 '+x,382,x,0,c)
          s+=box(183,d-19,58,38,c,10,.08)+t(212,d+5,v,55,13.8,c,670)
        }
      }
    }
    s+=pair(212,216,p[2],392,N)+rule(257)+pair(212,449,p[3],390,J)+rule(492)
    s+=t(212,525,p[4],390,13.4,F,540)+half(566,p[5],p[6],N,J)
    return [s,615]
  }
  if(kind==='biascost'){
    count(7)
    const [a,b]=words(p[0]),[a2,b2]=words(p[1])
    const X=z=>44+55*z,f=z=>z-z*z/8,g=z=>1-z/4,Y=z=>246-63*f(z),Z=z=>411-96*g(z)
    s+=t(212,81,p[2],388,13.5,N,660)
    const curve=Array.from({length:101},(_,i)=>{let z=.06*i;return X(z).toFixed(1)+' '+Y(z).toFixed(1)})
    s+=path('M44 105V246H386M44 304V465M44 411H385',F,1.12)+path('M'+curve.join('L'),N,2.3)
    s+=patch('M44 315L264 411H44Z',J,.085)+patch('M264 411L374 459V411Z',O,.085)
    s+=path('M44 315L264 411',J,2.35)+path('M264 411L374 459',O,2.35)
    for(let [i,c,u,v] of [[1,J,a,a2],[5,O,b,b2]]){
      s+=path('M'+X(i)+' '+Y(i)+'V252M'+X(i)+' 274V'+Z(i),c,1.1,.64,'3 5')+dot(X(i),Y(i),N)+dot(X(i),Z(i),c)
      s+=pill(X(i),Y(i)-19,u,N,92)+pill(X(i)+(i===1?28:4),Z(i)+(i===1?-20:26),v,c,95)
    }
    s+=ring(264,411,3.7,N)+t(264,231,'4',23,13,F,600)+path('M264 126V213',N,1,.55,'5 5')
    for(let i of [0,1,5,6])s+=t(X(i),268,String(i),28,13,F,540)
    s+=box(11,278,402,28,P,0)+t(212,298,p[3],390,13.6,J,650)+t(25,416,'0',22,13,F)
    s+=t(212,503,p[4],390,13.2,F,535)+rule(523)+pair(212,557,p[5],389,N)+rule(603)+pair(212,636,p[6],390,O)
    return [s,686]
  }
  if(kind==='cleanshare'){
    count(7)
    const [a,b]=words(p[0]),[a2,b2]=words(p[1])
    s+=pair(212,78,p[2],386,N)+down(212,116,149,N)+t(212,175,p[3],390,13.7,I,625)
    s+=patch('M48 211L212 305H48Z',O,.08)+patch('M212 305H376V399Z',J,.08)+path('M48 201V410M48 305H389',F,1.1)
    s+=path('M48 211L212 305',O,2.4)+path('M212 305L376 399',J,2.4)+ring(48,211,3.4,O)+ring(212,305,4,N)
    s+=t(34,216,'⅓',24,13,F)+t(34,310,'0',24,13,F)+t(30,403,'−⅓',31,13,F)
    s+=pill(136,218,a,O,149)+pill(296,389,b,J,150)
    s+=path('M212 317V419',N,1,.64,'4 5')
    for(let [x,v] of [[48,'1'],[212,'1.5'],[376,'2']])s+=t(x,443,v,56,13.5,N,635)
    s+=t(212,472,p[4],390,13.25,F,545)+rule(492)+half(522,a2+'~'+p[5],b2+'~'+p[6],O,J)
    return [s,573]
  }
  if(kind==='rdwork'){
    count(7)
    const [a,b]=words(p[0]),[ra,rb]=words(p[1]),[u,v]=words(p[2]).map(Number)
    check(u>v&&v>0&&u/v<4&&u/v>1.2,'Set R&D value at zero research between 1.2 and 4 wages')
    // u = (1-a) gamma / a, v = rho / (lambda L)
    const x=(u-v)/(1+u),X=q=>43+338*q,Y=q=>324-189*q*v/u,y=Y(1)
    const pts=Array.from({length:141},(_,i)=>{let q=i/140;return X(q).toFixed(1)+' '+Y(u*(1-q)/(v+q)).toFixed(1)})
    s+=t(212,78,p[3],387,13.55,I,650)+legend(47,110,a,N,153)+legend(237,110,b,O,136)
    s+=path('M43 126V324H382',F,1.1)+path('M43 '+y+'H382',O,2)+t(27,y+4,'1',22,13,O)+path('M'+pts.join('L'),N,2.4)
    s+=path('M'+X(x)+' '+y+'V324',J,1.1,.83,'4 5')+ring(X(x),y,4.2,J)
    s+=t(44,347,'0',21,13,F)+t(380,347,'1',22,13,F)+pill(X(x),349,'z* / L',J,88)
    s+=conn('M63 367H'+(X(x)-6),X(x)-6,367,0,N)+conn('M366 367H'+(X(x)+6),X(x)+6,367,180,O)
    s+=t((X(x)+43)/2,392,ra,X(x)-42,13.4,N,640)+t((X(x)+381)/2,392,rb,380-X(x),13.4,O,640)
    s+=t(212,425,p[4],393,13.2,F,555)+rule(445)+pair(212,476,p[5],390,N)+rule(518)+pair(212,550,p[6],390,J)
    return [s,601]
  }
  if(kind==='votegrowth'){
    count(7)
    const [a,b]=words(p[0]),[c,d]=words(p[1])
    // alpha=1/3, tau*=3 rho. Utility of wage-earning household uses endowment sigma=1.
    const g=x=>1.5*Math.cbrt(x*x)-x,v=x=>3*g(x)+Math.log1p(9*Math.cbrt(x*x))
    let f=.1,h=4
    for(let i=0;i<70;i++){let x=(h+f)/2; if(v(x+.00001)>v(x))f=x;else h=x}
    const X=x=>43+339*x/4
    s+=legend(34,77,a,N,144)+legend(217,77,b,J,174)
    for(let [baseline,fn,mp,col,name]of [[251,g,1,N,c],[464,v,f,J,d]]){
      const Y=x=>baseline-125*(fn(x)-Math.min(0,fn(4)))/(fn(mp)-Math.min(0,fn(4)))
      const pts=Array.from({length:241},(_,i)=>{let x=i/60;return X(x).toFixed(1)+' '+Y(x).toFixed(1)})
      s+=path('M43 '+(baseline-136)+'V'+baseline+'H383',F,1.06)+patch('M'+pts.join('L')+'V'+baseline+'H43Z',col,.045)+path('M'+pts.join('L'),col,2.3)
      s+=pill(X(mp),Y(mp)-16,name,col,133)+dot(X(mp),Y(mp),col)
    }
    s+=path('M'+X(1)+' 133V464',N,1,.78,'4 5')+path('M'+X(f)+' 126V309M'+X(f)+' 348V464',J,1,.78,'4 5')
    s+=conn('M'+(X(1)+3)+' 280H'+(X(f)-3),X(f)-3,280,0,O)+pill(290,285,p[2],O,155)
    for(let [x,label] of [[0,'0'],[1,'1'],[f,f.toFixed(2)],[4,'4']])s+=t(X(x),489,label,49,13.3,F,550)
    s+=t(212,518,p[3],390,13.2,F,565)+t(212,543,p[4],392,13.2,F)+rule(565)+pair(212,597,p[5],390,N)+rule(639)+pair(212,671,p[6],390,J)
    return [s,719]
  }
  if(kind==='weightswitch'){
    count(7)
    const [a,b]=words(p[0]),A=words(p[1],3).map(Number),B=words(p[2],3).map(Number),sm=a=>a.reduce((s,v)=>s+v,0)
    check([A,B].every(g=>g[0]>0&&g[0]<g[1]&&g[1]<g[2])&&sm(A)===sm(B)&&A[0]<B[0]&&A[2]<B[2],'Use equally sized positive sorted groups with equal totals crossing from below')
    const T=sm(A),X=i=>59+103*i,Y=v=>370-257*v/T
    const x0=(B[0]-A[0])/(A[1]-B[1]),x=X(1+x0),y=Y(A[0]+A[1]*x0)
    s+=legend(47,77,a,N,149)+legend(226,77,b,O,158)+t(212,103,p[3],390,13.6,I,585)
    s+=path('M59 370L368 113',F,1,.55,'3 6')+path('M59 113V370H368',F,1.07)
    s+=t(44,119,'1',20,13,F)+t(44,375,'0',20,13,F)
    for(let [x1,y1,y2,c] of [[X(1),Y(A[0]),Y(B[0]),O],[X(2),Y(T-A[2]),Y(T-B[2]),N]]){
      let u=c===O?59:368,v=c===O?370:113
      s+=patch('M'+u+' '+v+'L'+x1+' '+y1+'L'+x+' '+y+'L'+x1+' '+y2+'Z',c,.16)+path('M'+x1+' '+(Math.max(y1,y2)+5)+'V370',F,1,.6,'4 4')
    }
    for(let [g,c,off]of [[A,N,1],[B,O,-1]]){
      const y1=Y(g[0]),y2=Y(T-g[2])
      s+=path('M59 370L162 '+y1+'L265 '+y2+'L368 113',c,2.05)+dot(162,y1,c)+dot(265,y2,c)
      s+=t(off===1?190:153,y1+(off===1?14:-18),g[0]+'/'+T,57,13.5,c,640)+t(off===1?245:295,y2+(off===1?-13:22),(T-g[2])+'/'+T,56,13.5,c,635)
    }
    s+=ring(x,y,3.8,J)+path('M'+(x-5)+' '+(y-6)+'L139 230',J,1.35)+pill(112,223,p[4],J,117)
    for(let [w,v]of [[59,'0'],[162,'1/3'],[265,'2/3'],[368,'1']])s+=t(w,391,v,43,13.25,F)
    s+=t(212,423,p[5],390,13.5,F,555)+rule(441)+pair(212,474,p[6],389,N)
    return [s,525]
  }
  if(kind==='circuits'){
    count(7)
    const [a,b,c,d]=words(p[1],4).map(Number)
    check([a,b,c,d].every(x=>x>0&&x<=100),'Invalid percentages')
    const [l,r]=words(p[2]),[s1,s2]=words(p[4])
    const x=a*b/100,y=c*d/100,m=Math.min(a,b),n=Math.min(c,d)
    const val=k=>Number(k.toFixed(4))+'%'
    s+=pair(212,77,p[0],390,I)
    s+=conn('M203 112C203 160 106 138 106 194',106,194,90,N)+conn('M221 112C221 160 318 138 318 194',318,194,90,J)
    s+=pill(153,157,val(a),N,101)+pill(271,157,val(c),J,101)
    s+=box(26,202,160,35,N,13,.08)+box(238,202,160,35,J,13,.08)+t(106,225,l,148,15,N,660)+t(318,225,r,148,15,J,660)
    s+=conn('M106 245C106 297 203 272 203 327',203,327,90,N)+conn('M318 245C318 297 221 272 221 327',221,327,90,J)
    s+=pill(153,289,val(b),N,101)+pill(271,289,val(d),J,101)+pair(212,357,p[3],388,I)
    s+=rule(399)
    for(let [k,u,v,h,col] of [[s1,x,y,440,N],[s2,m,n,503,J]]){
      s+=t(83,h,k,125,14.2,col,645)+t(268,h,val(u)+'  +  '+val(v)+'  =  '+val(u+v),229,15.4,col,640)
      if(h===440)s+=path('M24 469H400',G,.8)
    }
    s+=rule(530)+t(212,560,p[5],388,13.4,F,550)+banner(608,p[6],O)
    return [s,652]
  }
  if(kind==='crosslag'){
    count(7)
    const [a,b]=words(p[0]),[c,d]=words(p[1]),[e,f]=words(p[2]),[u,v]=words(p[3])
    s+=t(86,83,a,154,14,I,650)+t(338,83,b,149,14,I,650)
    for(let [x,y,z,k]of [[86,157,c,N],[86,394,d,O],[338,157,e,N],[338,394,f,O]]){
      s+=box(x-74,y-23,148,46,k,15,.09)+t(x,y+5,z,139,15.2,k,650)
    }
    s+=conn('M166 157H258',258,157,0,F)+pill(212,160,u,F,73)+conn('M166 394H258',258,394,0,F)+pill(212,397,u,F,73)
    s+=conn('M112 365C143 300 279 251 312 185',312,185,-61,O,'6 5')
    s+=path('M112 185C143 251 279 300 312 365',P,9.5)+conn('M112 185C143 251 279 300 312 365',312,365,65,N)
    s+=t(91,279,v,130,13,F,570)+pill(147,228,p[4],N,150)+pill(147,334,p[5],O,154)
    s+=rule(445)+pair(212,479,p[6],391,J)
    return [s,529]
  }
  if(kind==='breakeven'){
    count(7)
    const [a,b]=words(p[0]),[a1,b1]=words(p[1])
    s+=legend(40,77,a,N,155)+legend(228,77,b,O,155)+t(212,108,p[2],389,13.5,I,590)
    s+=box(190,128,103,233,J,1,.063)+path('M44 127V368M44 264H392',F,1.16)
    // The two lines are scaled to their respective positive slopes.
    s+=path('M44 325.32L375 186.3',N,2.35)+path('M44 368.58L375 229.56',O,2.35)
    for(let [x,v,col]of [[190,a1,N],[293,b1,O]])s+=path('M'+x+' 123V360',col,.96,.65,'4 6')+ring(x,264,3.9,col)+pill(x,140,v,col,96)
    s+=t(30,269,'0',20,13.2,F)+t(44,391,p[3],340,13.6,F,600,'start')
    s+=pair(212,437,p[4],391,J)+rule(480)+pair(212,513,p[5],391,N)+rule(557)+pair(212,590,p[6],391,O)
    return [s,641]
  }
  if(kind==='origins'){
    count(7)
    const [a,b]=words(p[0]),[c,d]=words(p[1]),[l,r]=words(p[2]),[u,v]=words(p[3])
    s+=t(127,83,a,216,15.8,N,680)+t(338,83,b,140,15.8,O,680)
    s+=path('M257 69V411',G,1.2,.8,'4 5')
    s+=conn('M118 96Q118 136 68 145T18 188V254',18,254,90,N)
    s+=conn('M132 96C132 133 164 129 164 175',164,175,90,N)+pill(156,142,c,N,151)
    s+=down(338,96,175,O,'5 5')+pill(338,142,d,O,126)
    s+=box(79,185,161,44,N,12,.092)+box(270,185,137,44,O,12,.092)
    s+=t(159,212,l,148,14.3,N,655)+t(338,212,r,125,14.2,O,650)
    s+=conn('M18 254Q45 260 45 281',45,281,90,N)+t(45,248,u,47,13.6,N,640)
    s+=t(45,306,v,55,13.8,N,660)
    for(let [x,off,col] of [[159,40,N],[338,38,O]]){
      s+=conn('M'+x+' 236Q'+x+' 263 '+(x-off)+' 280',x-off,280,155,col)
      s+=conn('M'+x+' 236Q'+x+' 263 '+(x+off)+' 280',x+off,280,25,col)
    }
    const [f1,f2,f3,f4,f5]=words(p[4],5)
    for(let [x,q,c,k,y,tone] of [[45,f1,N,68,379,N],[119,f2,N,70,306,N],[199,f3,N,70,306,N],[300,f4,O,70,306,O],[376,f5,O,70,306,O]]){
      if(y===379)s+=down(x,316,353,N)
      s+=t(x,y,q,k,14.1,tone,667)
      if(y===306)s+=down(x,y+10,y+47,tone)
    }
    const [p1,p2,p3,p4]=words(p[5],4)
    for(let [x,q,c]of [[119,p1,N],[199,p2,N],[300,p3,O],[376,p4,O]])s+=t(x,379,q,68,13.4,c,625)
    s+=path('M21 400V408H235V400',N,1.3)+path('M273 400V408H406V400',O,1.3)
    s+=pair(212,452,p[6],390,J)
    return [s,502]
  }
  if(kind==='payroll'){
    count(7)
    const [a,b]=words(p[0]),[l,h]=words(p[1]),[aa,bb]=words(p[2])
    const X=v=>53+150*v,Y=v=>377-132*v
    s+=legend(35,80,a,N,160)+legend(232,80,b,O,151)+t(212,108,p[3],391,13.5,I,580)
    s+=path('M53 138V377H388',F,1.1)+path('M'+X(.36)+' '+Y(1.84)+'L'+X(2.2)+' '+Y(0),J,2,.95,'6 5')+pill(175,137,p[4],J,145)
    for(let [z,c,q,dir]of [[.2,N,aa,-1],[.8,O,bb,1]]){
      const x=X((2.2+z)/2),y=Y((2.2-z)/2),end=Math.min(z+1.8,2.2)
      s+=path('M'+X(z)+' 377L'+X(end)+' '+Y(end-z),c,2.25)+path('M53 '+y+'H'+x+'V377',c,1,.63,'4 5')+ring(x,y,4.6,c)
      s+=t(x,y-24,q,32,13.5,c,680)
    }
    s+=t(47,128,l,65,13.6,F,620)+t(381,405,h,135,13.7,F,620,'end')+conn('M233 399H278',278,399,0,O)
    s+=pair(212,448,p[5],390,N)+rule(490)+pair(212,524,p[6],390,J)
    return [s,576]
  }
  if(kind==='polity'){
    count(7)
    const [a,b]=words(p[0]),[l,r]=words(p[1]),[m,n]=words(p[3]),[u,v]=words(p[4])
    s+=t(212,76,p[5],382,13.4,F,580)
    for(let [x,c,d,f] of [[116,N,a,l],[308,J,b,r]]){
      s+=box(x-79,103,158,39,c,13,.093)+t(x,128,d,148,15.7,c,690)
      s+=down(x,150,183,c)+t(x,207,f,169,14.2,c,635)
    }
    s+=path('M116 220C116 257 212 231 212 267',N,1.75)+path('M308 220C308 257 212 231 212 267',J,1.75)+ring(212,267,3,J)
    s+=pair(212,294,p[2],335,I)+fork(332,378,N,J)
    for(let [x,c,d,f]of [[106,N,m,u],[318,J,n,v]]){
      s+=t(x,403,d,173,14.5,c,654)+down(x,417,454,c)+box(x-79,464,158,44,c,13,.10)+t(x,491,f,148,14.5,c,700)
    }
    s+=conn('M36 486Q10 486 10 440V155Q10 121 31 121',31,121,0,N,'5 4')
    s+=conn('M388 486Q414 486 414 440V155Q414 121 393 121',393,121,180,J,'5 4')
    s+=rule(536)+pair(212,566,p[6],393,O)
    return [s,616]
  }
  if(kind==='trades'){
    count(7)
    const [a,b,c]=words(p[0],3),n=words(p[1],11).map(Number),target=Number(p[2])
    check(n.every(t=>t>=0&&t<=13&&Number.isInteger(t))&&target>=8&&target<=12,'Need 11 counts and reference within range')
    const Y=v=>354-v*15.5,X=i=>42+30*i+(i>=3?14:0)+(i>=7?14:0)
    s+=t(212,78,p[3],390,13.4,I,600)
    for(let [f,g,str,col]of [[0,2,a,N],[3,6,b,O],[7,10,c,J]]){
      let mid=(X(f)+X(g))/2
      s+=t(mid,116,str,X(g)-X(f)+28,14.4,col,648)+path('M'+(X(f)-10)+' 135V127H'+(X(g)+10)+'V135',col,1.3)
      for(let i=f;i<=g;i++){
        const x=X(i),y=Y(n[i])
        s+=box(x-9,y,18,354-y,col,3,.78)
        s+=t(x,y-7,String(n[i]),25,13.4,col,635)+t(x,378,String(i+1),27,12.9,F)
      }
    }
    s+=path('M22 354H400',F,1.05)+path('M133 '+Y(target)+'H405',F,1.2,.82,'5 4')+pill(272,Y(target)+5,p[4],F,204)
    s+=rule(402)+pair(212,431,p[5],390,N)+rule(476)+pair(212,507,p[6],390,O)
    return [s,552]
  }
  if(kind==='firsthit'){
    count(7)
    const [lo,hi]=words(p[0]),[old,now]=words(p[1]),[origin,time]=words(p[2])
    s+=legend(23,76,old,N,167)+legend(228,76,now,J,155)
    s+=patch('M42 197L258 137V182L402 160V314L258 292V337L42 277Z',N,.063)
    s+=patch('M258 137L402 97V160L258 182Z',J,.12)+patch('M258 337L402 377V314L258 292Z',J,.12)
    s+=path('M42 97V377M42 237H402',F,1,.82,'4 5')
    s+=path('M42 197L258 137M42 277L258 337',N,2.4)
    s+=path('M258 137L402 97M258 337L402 377',N,1.65,.8,'5 5')
    s+=path('M258 137V182L402 160M258 337V292L402 314',J,2.5)
    s+=path('M258 120V383',J,1.1,.64,'3 4')
    s+=path('M42 237L51 222L59 226L72 238L85 232L94 243L110 258L122 248L139 254L150 238L158 214L165 218L179 189L190 204L202 198L214 203L222 188L230 192L239 166L251 170L258 160',O,2.5)
    s+=dot(42,237,O)+circle(258,160,9,O,.17)+circle(258,160,4,O,1,P,1.2)
    s+=t(20,242,'0',18,13,F)+t(45,126,hi,163,13.4,N,655,'start')+t(45,355,lo,163,13.4,N,655,'start')
    s+=pill(329,208,p[3],O,139)+path('M262 165L291 190',O,1.2)
    s+=t(44,402,origin,145,13.4,F,600,'start')+t(258,402,time,148,13.4,J,685)+t(402,402,p[4],71,13,F,540,'end')
    s+=rule(424)+pair(212,453,p[5],389,N)+rule(499)+pair(212,529,p[6],390,J)
    return [s,581]
  }
  if(kind==='corners'){
    count(7)
    const [v,h]=words(p[0]),labs=words(p[1],3),a=p.slice(2,5).map(row=>words(row,3).map(Number)),d=a.flat(),min=Math.min(...d),max=Math.max(...d)
    check(min===a[0][2]&&max===a[2][0]&&max>min,'Highest return at bottom left and lowest top right')
    s+=t(245,78,h,282,15,N,675)+path('M99 92H393',N,1.25)+tip(393,92,0,N)
    s+=t(48,124,v,86,13.3,J,675)+down(16,143,346,J)
    for(let j=0;j<3;j++){
      const x=142+101*j,y=173+72*j
      s+=t(x,124,labs[j],93,14,N,618)+t(54,y+5,labs[j],62,14,J,618)
      for(let i=0;i<3;i++){
        const by=173+72*i,val=a[i][j],frac=(val-min)/(max-min),c=frac>=.5?N:J
        s+=box(x-47,by-32,94,64,c,9,.048+.235*Math.abs(2*frac-1))
        if((j===0&&i===2)||(j===2&&i===0)){
          s+=path('M'+(x-30)+' '+(by-28)+'H'+(x+30),c,3.3)
        }
        s+=t(x,by+6,val.toFixed(1)+'%',81,17.2,Math.abs(2*frac-1)>.98?c:I,652)
        s+=path('M'+(x-32)+' '+(by+19)+'h64',c,1.3,.24)+path('M'+(x-32)+' '+(by+19)+'h'+(64*frac),c,2.7,.84)
      }
    }
    s+=t(212,380,p[5],392,13.1,F,524)+rule(402)+pair(212,433,p[6],390,O)
    return [s,484]
  }
  if(kind==='shortfall'){
    count(7)
    const [a,b]=words(p[0]),[plus,minus]=words(p[1])
    s+=legend(30,76,a,N,163)+legend(225,76,b,J,161)
    const xs=[64,146,228,310,392]
    for(let x of xs)s+=path('M'+x+' 135V426',F,1,.4,'3 4')
    s+=t(212,109,p[2],390,13.6,F,585)
    for(let [y,str] of [[140,'1'],[205,'½'],[270,'0']])s+=t(44,y+4,str,25,13.5,F,570,'end')+path('M59 '+y+'H395',F,1,.43,'4 5')
    s+=box(146,205,82,65,N,1,.108)+box(228,140,82,65,J,1,.127)
    s+=path('M64 270H228V140H392',N,2.8)+path('M64 270H146V205H310V140H392',J,2.6,1,'6 4')
    for(let [x,y,c]of[[146,205,J],[228,140,N],[310,140,J]])s+=circle(x,y,3.9,c)
    s+=t(187,243,plus,71,13.6,N,660)+t(269,178,minus,71,13.6,J,660)
    s+=t(212,312,p[3],386,13.6,F,605)
    s+=patch('M146 426L228 351V426Z',N,.105)+patch('M228 426V351L310 426Z',J,.13)
    s+=path('M54 426H400',F,1)+path('M64 426H146L228 351L310 426H392',O,2.65)
    s+=dot(228,351,O)+t(228,340,'1/8',50,13.5,O,625)
    for(let i=0;i<5;i++)s+=t(xs[i],451,['0','¼','½','¾','1'][i],38,14,I,560)
    s+=t(212,479,p[4],389,13.3,F,562)+rule(503)+pair(212,532,p[5],390,N)+rule(578)+pair(212,607,p[6],390,J)
    return [s,657]
  }
  if(kind==='unfreeze'){
    count(7)
    const [a,b]=words(p[0]),[lo,mi,hi]=words(p[1],3).map(Number)
    check(hi>mi&&mi>lo&&lo>0,'Need three positive, increasing growth rates')
    const w=292*(mi-lo)/(hi-lo)
    s+=banner(86,p[2])+fork(131,167,N,J)+half(192,p[3],p[4])
    s+=rule(242)+t(212,272,p[5],390,13.6,F,590)
    s+=path('M50 296V449M'+(50+w)+' 321V449M342 370V449',F,.96,.61,'3 4')
    for(let [yy,name,x,col,value]of[[325,a,50+w,N,mi],[414,b,342,J,hi]]){
      s+=box(50,yy,w,20,N,4,.82)
      if(yy===414)s+=box(50+w,yy,292-w,20,J,4,.85)
      s+=t(60,yy-11,name,222,13.6,col,665,'start')+t(x+9,yy+15,value.toFixed(3)+'%',63,14.4,col,674,'start')
    }
    s+=t(50+w/2,367,'+'+(mi-lo).toFixed(3),84,14.1,N,633)
    s+=path('M50 448V455H342V448',F,1.2)
    s+=t(196,482,'+'+(hi-lo).toFixed(3)+'  =  +'+(mi-lo).toFixed(3)+'  +  '+(hi-mi).toFixed(3),310,15,I,640)
    s+=rule(504)+pair(212,534,p[6],395,J)
    return [s,583]
  }
  if(kind==='counterflow'){
    count(7)
    const [a,b]=words(p[0]),[m,n]=words(p[1]),[inc,dec]=words(p[2])
    s+=t(212,77,p[3],386,13.2,F,562)
    s+=legend(58,110,inc,N,132)+legend(238,110,dec,O,153)
    for(let [j,start]of [[0,171],[1,395]]){
      const c=14,k=j?3:4
      s+=t(212,start-26,j===0?a:b,375,15.6,I,669)
      for(let [xl,xr,col]of [[43,53,F],[371,381,F]]){
        let t0=xl===43?4:6
        s+=box(xl,start,xr-xl,t0*c,J,2,.92)+box(xl,start+t0*c,xr-xl,(10-t0)*c,F,2,.46)
      }
      function band(i,f,w,color,alpha){
        const y=start+i*c,z=start+f*c,h=w*c
        return patch('M53 '+y+'C215 '+y+' 209 '+z+' 371 '+z+'v'+h+'C209 '+(z+h)+' 215 '+(y+h)+' 53 '+(y+h)+'Z',color,alpha)
      }
      s+=band(0,0,k,J,.14)+band(10-k,10-k,k,F,.12)
      s+=band(4,k,6-k,N,.28)
      if(j)s+=band(k,6,1,O,.53)
      s+=t(212,start+24,m+' '+10*k+'%',235,13.6,J,626)
      s+=t(212,start+127,n+' '+10*k+'%',235,13.4,F,621)
      s+=pill(j?292:212,start+70,'+'+(6-k)*10+'%',N,83)
      if(j)s+=pill(112,start+55,'−10%',O,83)
      s+=t(43,start+166,'40%',68,13.6,J,663)+t(381,start+166,'60%',68,13.6,J,663)+t(212,start+166,p[4],245,13.4,F,582)
    }
    s+=rule(586)+pair(212,616,p[5],393,N)+rule(659)+pair(212,688,p[6],393,O)
    return [s,739]
  }
  if(kind==='logsize'){
    count(7)
    const [lin,real]=words(p[0]),b=+p[1],X=x=>46+278*x,Y=f=>332-202*f
    check(b>0&&b<1,'Expected positive semi-elasticity')
    s+=legend(31,77,lin,N,166)+legend(232,77,real,J,164)+t(212,108,p[2],385,13.6,F,578)
    let q=''
    for(let i=0;i<=60;i++)q+=(i?'L':'M')+X(i/60).toFixed(1)+' '+Y(Math.log(1+i/60)).toFixed(2)
    s+=path('M46 124V332H335',F,1.2)+patch(q+'L324 130Z',N,.074)
    s+=path('M46 332L324 130',N,2.15,1,'5 4')+path(q,J,2.8)
    for(let x of [0,.25,.5,.75,1])s+=t(X(x),354,(x*100)+'%',55,13.4,F,585)+path('M'+X(x)+' 332V337',F,1.1)
    for(let [x,c] of [[1,N],[Math.LN2,J]]){
      const y=Y(x)
      s+=dot(324,y,c)+t(365,y+5,'+'+(b*x).toFixed(4),69,14.2,c,625)
    }
    s+=path('M324 137V186',O,1.25)+tip(324,186,90,O)
    s+=t(212,382,p[3],382,13.1,F,562)+rule(402)+half(434,p[4],p[5])+rule(479)+pair(212,509,p[6],393,O)
    return [s,561]
  }
  if(kind==='informed'){
    count(7)
    const [m,n]=words(p[0]),X=v=>40+345*v,Y=v=>347-282*v
    s+=legend(30,76,m,N,167)+legend(219,76,n,J,169)+t(212,110,p[1],388,13.6,F,567)
    s+=path('M40 133V347H390',F,1.15)
    const y=Y(Math.LN2/2)
    for(let [l,c] of [[.4,N],[.7,J]]){
      const k=l*l/2
      let d=''
      for(let i=0;i<=60;i++){
        let v=i/60
        d+=(i?'L':'M')+X(v).toFixed(2)+' '+Y(Math.log(1+3*k/(k+v*v))/2).toFixed(2)
      }
      s+=path(d,c,2.55)+path('M'+X(l)+' '+y+'V347',c,1.2,.94,'4 4')
      s+=t(X(l),369,(100*l)+'%',57,14.4,c,655)
    }
    s+=path('M40 '+y+'H390',O,1.6)+pill(92,y+4,p[2],O,95)
    s+=dot(X(.4),y,N)+dot(X(.7),y,J)+t(40,369,'0',33,13.3,F)+t(385,369,'100%',53,13.3,F)
    s+=conn('M'+(X(.4)+6)+' 329H'+(X(.7)-7),X(.7)-7,329,0,J)
    s+=t(212,398,p[3],388,13.5,F,552)+rule(420)+pair(212,448,p[4],388,N)+rule(490)+pair(212,520,p[5],392,J)+rule(561)+t(212,590,p[6],388,13.15,F,510)
    return [s,623]
  }
  if(kind==='policies'){
    count(7)
    const [l,h]=words(p[0]),[yl,xl]=words(p[1]),[a,b,d,e]=words(p[2],4)
    const X=x=>+(58+(x-30)*4.13).toFixed(2),Y=y=>+(489-(y-10)*4.13).toFixed(2)
    const P=(x,y)=>X(x)+' '+Y(y),L=(420+Math.sqrt(420**2-16*3600))/8
    s+=legend(27,77,l,N,164)+legend(224,77,h,J,175)+t(56,106,yl,271,13.3,F,580,'start')
    s+=path('M52 117V476H380',F,1.18)
    for(let i of [20,40,60,80,100])s+=t(39,Y(i)+4,String(i),32,13.3,F,550,'end')+path('M53 '+Y(i)+'H360',G,.84,.8,'3 5')
    for(let i of [40,60,80,100])s+=t(X(i),497,String(i),41,13.3,F,567)+path('M'+X(i)+' 476V481',F,1.05)
    s+=path('M'+P(30,30)+'L'+P(100,100),F,1.1,.84,'4 4')
    s+=path('M'+P(30,90)+'L'+P(100,20),J,2.3)+path('M'+P(80,100)+'L'+P(100,20),N,2.3)
    let dh='',dl=''
    for(let i=0;i<=70;i++){
      const x=36+64*i/70,xx=L*Math.pow((420-4*L)/100,.25),z=xx+(100-xx)*i/70
      dh+=(i?'L':'M')+P(x,3600/x)
      dl+=(i?'L':'M')+P(z,(420-4*L)*(L/z)**4)
    }
    s+=path(dh,J,1.8,1,'6 4')+path(dl,N,1.8,1,'6 4')
    for(let [x,y,name,ox,oy,c]of [[60,60,a,-35,3,J],[L,420-4*L,b,28,-7,N],[80,80,d,-22,-5,O],[100,20,e,20,10,F]]){
      s+=ring(X(x),Y(y),4.2,c)+t(X(x)+ox,Y(y)+oy,name,36,15.8,c,724)
    }
    s+=t(212,528,xl,385,13.3,F,582)+t(212,560,p[3],389,13.5,F,572)
    s+=rule(581)+half(611,p[4],p[5])+rule(655)+pair(212,683,p[6],392,O)
    return [s,735]
  }
  if(kind==='eventgrid'){
    count(7)
    const [u,v]=words(p[0]),[a,b,c]=words(p[1],3),[one,two,three]=words(p[2],3)
    s+=legend(52,78,u,F,135)+legend(218,78,v,N,166)
    s+=t(212,111,p[3],390,13.6,I,582)
    const X=i=>111+59*i,Y=j=>192+68*j
    s+=box(195,129,123,234,J,12,.066)+path('M198 147V138H314V147',J,1.25)
    for(let i=0;i<=4;i++)s+=t(X(i),161,'第'+(i+1)+'月',52,13.2,[2,3].includes(i)?J:F,602)
    for(let [j,tag,k]of[[0,a,1],[1,b,3],[2,c,10]]){
      let y=Y(j)
      s+=t(44,y+6,tag,70,14,I,636)
      for(let i=0;i<5;i++){
        let col=i>=k?N:F
        s+=box(X(i)-26,y-20,52,40,col,6,i>=k?.112:.065)+t(X(i),y+5,k===10?'—':i>k?'+'+(i-k):String(i-k).replace('-','−'),42,14.8,col,631)
        if(i===k)s+=path('M'+(X(i)-22)+' '+(y-17)+'h44',col,3)
      }
      s+=t(242,y+38,[one,two,three][j],304,12.95,j===0?O:j===1?N:J,605)
    }
    s+=rule(390)+pair(212,418,p[4],391,N)+rule(459)+pair(212,490,p[5],391,J)+rule(534)+pair(212,565,p[6],390,O)
    return [s,615]
  }
  if(kind==='voteplane'){
    count(7)
    const [v,h]=words(p[0]),[x,y,z]=words(p[1],3),a=.0073,b=-.0103
    s+=t(212,83,v,389,13.7,F,582)
    const X=i=>56+9.7*(i-10),Y=i=>405-9.7*(i-10),coord=(x,y)=>X(x)+' '+Y(y)
    s+=patch('M56 405V114H347Z',N,.06)
    for(let i=10;i<=40;i+=10){
      const l=i+'%'
      s+=path('M'+coord(i,10)+'V114M56 '+Y(i)+'H347',G,.92,.9,'3 4')+t(X(i),428,l,54,13.1,F,592)+t(43,Y(i)+4,l,38,13.1,F,592,'end')
    }
    s+=path('M56 114V405H350M56 405L347 114',F,1.18)
    let origin=coord(20,20),up=coord(20,30),diag=coord(30,30)
    s+=conn('M'+origin+'v-88',X(20),Y(30)+9,-90,O)+conn('M'+origin+'l89 -89',X(30)-8,Y(30)+8,-45,N)+conn('M'+up+'h88',X(30)-9,Y(30),0,J)
    for(let [l,u,c]of [[20,20,F],[20,30,O],[30,30,N]])s+=ring(X(l),Y(u),4.2,c)
    s+=pill(X(20)-37,270,(10*b).toFixed(3).replace('-','−'),O,75)+pill(X(25),187,'+'+(10*(a-b)).toFixed(3),J,79)+pill(239,303,'+'+(10*a).toFixed(3),N,77)
    s+=t(238,128,p[2],203,13.5,F,580)+t(212,460,h,391,13.2,F,580)
    s+=rule(483)+pair(212,512,x+'~'+p[3],391,N)+rule(556)+pair(212,584,y+'~'+p[4],391,O)+rule(628)+pair(212,656,z+'~'+p[5],391,J)
    s+=t(212,715,p[6],392,13,F,552)
    return [s,741]
  }
  if(kind==='turning'){
    count(7)
    const [a,b]=words(p[0]),[f,g]=words(p[1]),[x,y,z]=words(p[2],3),ages=words(p[3],5),jc=words(p[4],5).map(Number),tf=words(p[5],5).map(Number)
    check([...jc,...tf].every(d=>d>0&&d<=53)&&jc.reduce((a,b)=>a+b,0)===100&&tf.reduce((a,b)=>a+b,0)===100,'Need two shares of five groups, both totalling 100')
    s+=t(212,79,p[6],393,13.3,F,578)
    for(let [i,str,col] of [[0,a,N],[1,b,J]]){
      const base=131+i*103
      s+=t(100,base+4,str,168,14.2,col,678)
      s+=box(192,base-17,145,16,col,4,.2)+box(192,base+8,145,16,i?O:col,4,.23)
      s+=box(342,base+8,38,16,O,4,.23)+t(266,base-5,x,123,12.6,col,633)
      s+=t(266,base+21,i?z:y,123,12.6,I,638)+t(361,base+21,'+',27,14,I,712)
      s+=t(212,base+52,i?g:f,385,13.5,F,561)
    }
    s+=rule(310)+t(212,343,'企业年龄',85,13.4,F,664)+t(96,343,'新增岗位占比',151,14.2,N,686)+t(328,343,'生产率增幅占比',155,14.2,J,686)
    for(let i=0;i<5;i++){
      const yy=382+46*i,w=jc[i]*2.4,h=tf[i]*2.4
      s+=t(212,yy+5,ages[i],73,13.25,I,610)
      s+=box(172-w,yy-9,w,18,N,4,i===0||i===4?.83:.45)+t(167-w,yy+5,jc[i]+'%',40,13.2,N,641,'end')
      s+=box(252,yy-9,h,18,J,4,i===0||i===4?.83:.45)+t(257+h,yy+5,tf[i]+'%',40,13.2,J,641,'start')
    }
    s+=path('M172 365V585M252 365V585',F,1)+t(212,621,'表 VI　2003 至 2013 年，按一年期岗位流量推算',390,13.2,F,574)
    return [s,653]
  }
  if(kind==='rerank'){
    count(7)
    const [l,r]=words(p[0])
    s+=legend(31,77,l,N,165)+legend(223,77,r,J,166)+t(212,109,p[1],392,13.2,F,584)
    const X=f=>386+f*29
    for(let n of [-8,-6,-4,-2,0]){
      s+=t(X(n),150,String(n).replace('-','−'),36,13.6,F,575)+path('M'+X(n)+' 163V413',n?G:F,n?1:1.4,.9,n?'3 5':'')
    }
    for(let i=0;i<3;i++){
      let [k,f,g]=words(p[2+i],3),y=205+84*i
      check(+f>=-8.5&&+g<=0&&+g>+f,'Expect two negative effects with attenuation')
      let a=X(+f),b=X(+g)
      s+=t(71,y+4,k,114,14.7,I,636)+conn('M'+a+' '+y+'H'+(b-6),b-6,y,0,F)
      s+=dot(a,y,N)+dot(b,y,J)+t(a,y-14,f.replace('-','−'),68,13.6,N,652)+t(b,y+27,g.replace('-','−'),69,13.6,J,651)
    }
    s+=rule(436)+pair(212,467,p[5],389,N)+rule(513)+pair(212,542,p[6],388,J)
    return [s,592]
  }
  if(kind==='skillband'){
    count(7)
    const [x,y]=words(p[0]),[lower,higher]=words(p[1]).map(Number),[out1,out2]=words(p[2])
    check(lower>1&&higher>lower&&higher<=3,'Invalid wage bounds')
    const X=59,Y=415,D=307,F0=(x,y)=>+(X+x*D).toFixed(2)+' '+ +(Y-y*D).toFixed(2)
    s+=t(45,83,y,367,13.6,F,590,'start')
    for(let [v,col] of [[higher,J],[lower,N]]){
      s+=patch('M'+F0(0,0)+'L'+F0(1/v,1)+'L'+F0(1,1)+'L'+F0(1,1/v)+'Z',col,.119)
      s+=path('M'+F0(1/v,1)+'L'+F0(0,0)+'L'+F0(1,1/v),col,1.93,.96,col===J?'6 3':'')
    }
    s+=path('M59 108V415H366M59 415L366 108',F,1.16,.84)
    s+=pill(304,167,p[3],N,95)+t(104,159,out1,107,14.6,F,628)+t(306,378,out2,150,14.6,F,628)
    s+=path('M'+F0(.213,.787)+'L'+F0(.787,.213),O,1.6,.94,'3 4')
    for(let x of [1/(higher+1),1/(lower+1),.5,lower/(lower+1),higher/(higher+1)])s+=ring(59+x*D,415-(1-x)*D,3.3,O)
    s+=t(214,445,x,390,13.3,F,601)+legend(36,481,'实线  λ = '+lower,N,141)+legend(229,481,'虚线  λ = '+higher,J,155)
    s+=t(212,515,p[4],390,13.1,O,607)+rule(541)+pair(212,571,p[5],393,N)+rule(618)+pair(212,647,p[6],393,J)
    return [s,697]
  }
  if(kind==='institutions'){
    count(8)
    const [a,b]=words(p[1]),[v,w]=words(p[4]),[u,f]=words(p[6])
    s+=banner(82,p[0])+fork(136,177,N,J)
    s+=pill(106,201,a,N,163)+pill(318,201,b,J,162)+half(247,p[2],p[3])
    s+=merge(293,337,N,J)+pill(106,328,v,N,151)+pill(318,328,w,J,151)+down(212,342,370)
    s+=banner(403,p[5],J)+fork(451,492,J,O)+pill(106,515,u,J,178)+pill(318,515,f,O,176)
    s+=merge(544,586,J,O)+box(59,613,304,65,O,14,.079)+pair(211,641,p[7],283,O)+down(212,589,611,O)
    s+=conn('M363 646H398Q414 646 414 628V150Q414 134 393 134H358V123',358,123,-90,O,'5 5')
    return [s,707]
  }
  if(kind==='cycleproof'){
    count(7)
    const [x,y,z]=words(p[0],3),[a,b,c]=words(p[1],3)
    s+=t(212,80,p[2],385,13.4,F,579)
    for(let [u,v,str]of [[212,139,x],[84,304,y],[340,304,z]])s+=circle(u,v,28,J,.098)+t(u,v+6,str,42,19,J,731)
    s+=conn('M190 159Q120 197 93 270',93,270,112,N)+conn('M120 312Q212 363 304 312',304,312,-29,N)+conn('M330 270Q304 196 234 159',234,159,-150,O)
    s+=pill(93,210,a,N,127)+pill(212,317,b,N,136)+pill(332,210,c,O,123)
    s+=pair(212,248,p[3],156,I)+rule(375)+t(212,403,p[4],388,14.5,J,674)
    for(let i=0;i<3;i++){
      const cx=86+126*i
      s+=box(cx-45,426,90,42,J,10,.116)+t(cx,452,[z,y,x][i]+' 入选',78,14.5,J,652)
      if(i<2)s+=conn('M'+(cx+48)+' 447h29',cx+77,447,0,J)
    }
    s+=rule(492)+pair(212,520,p[5],390,N)+rule(562)+pair(212,593,p[6],391,O)
    return [s,644]
  }
  if(kind==='afford'){
    count(7)
    const [old,now]=words(p[0]),[x,y]=words(p[1]),[a,b,c]=words(p[2],3)
    const X=x=>69+36*x,Y=y=>472-27*y
    s+=legend(34,77,old,F,170)+legend(216,77,now,N,180)+t(37,116,y,350,13.5,F,561,'start')
    s+=path('M69 135V472H382',F,1.2)+patch('M69 148V256L213 364Z',N,.145)+patch('M213 364L285 472H357Z',O,.13)
    for(let i=0;i<=8;i+=2)s+=t(X(i),493,''+i,42,13.45,F,605)+path('M'+X(i)+' 472v4',F,1)
    for(let i=2;i<=12;i+=2)s+=t(57,Y(i)+4,''+i,34,13.45,F,615,'end')+path('M64 '+Y(i)+'h5',F,1)
    s+=path('M69 256L357 472',F,2.05)+path('M69 148L213 364',N,2.8)+path('M213 364L285 472',O,2.8)
    s+=path('M213 364V472M69 364H213',F,1.03,.75,'4 4')
    for(let [xx,yy,ox,oy,l,col]of[[4,4,36,-5,a,I],[3,6,50,-14,b,N],[5,2,-70,9,c,O]]){
      s+=ring(X(xx),Y(yy),3.9,col)+t(X(xx)+ox,Y(yy)+oy,l,87,13.4,col,647)
    }
    s+=t(212,520,x,390,13.1,F,562)+t(212,553,p[3],389,13.2,F,560)+rule(578)
    s+=half(610,p[4],p[5],N,O)+rule(658)+pair(212,686,p[6],389,J)
    return [s,740]
  }
  if(kind==='spending'){
    count(7)
    const [u,v]=words(p[0]),[a,b]=words(p[1]),X=r=>+(32+143*r).toFixed(2),Y=m=>+(444-24*m).toFixed(2)
    s+=legend(26,79,u,F,166)+legend(225,79,v,N,166)+t(212,116,p[2],392,13.4,F,561)
    let line=''
    for(let i=0;i<=70;i++){
      let r=.25+1.75*i/70
      line+=(i?'L':'M')+X(r)+' '+Y(8*Math.sqrt(r))
    }
    s+=path('M54 129V382H388',F,1.1)+patch(line+'L318 156L67.75 324Z',J,.12)
    s+=path('M67.75 324L318 156',F,1.87,.98,'5 4')+path(line,N,2.76)
    for(let n of [.25,.5,1,1.5,2])s+=t(X(n),405,String(n),48,13,F,580)+path('M'+X(n)+' 382v5',F,1.05)
    for(let m of [4,8,12])s+=t(37,Y(m)+5,String(m),30,13.3,F,569)+path('M54 '+Y(m)+'h267',F,1,.41,'3 5')
    s+=path('M175 252V382M318 156V382',F,.99,.84,'4 4')
    s+=dot(175,252,N)+dot(318,156,F)+dot(318,Y(8*Math.sqrt(2)),N)
    s+=t(362,149,'12.00',71,13.6,F,621)+t(362,190,'11.31',71,13.6,N,651)
    s+=t(130,223,a,143,13.2,J,645)+t(267,236,b,117,13.2,N,645)+t(212,434,p[3],389,13.25,F,548)
    s+=rule(462)+half(493,p[4],p[5])+rule(539)+pair(212,569,p[6],390,O)
    return [s,620]
  }
  if(kind==='transfer'){
    count(7)
    const [a,b]=words(p[0]),[f,g]=words(p[1]),[j,k]=words(p[2])
    s+=t(212,81,p[3],390,13.6,F,565)
    for(let [mid,v,str]of [[107,true,a],[317,false,b]]){
      s+=t(mid,126,str,188,15,I,677)+path('M'+(mid-76)+' 149V345H'+(mid+84),F,1.17)
      let vx=mid-76
      s+=path('M'+vx+' 329l148 '+(v?'-76':'-109'),J,2.3)
      s+=path('M'+vx+' 274l148 '+(v?'-124':'-109'),N,2.3)
      s+=t(vx+133,v?139:151,f,50,13.4,N,681)+t(vx+136,v?291:261,g,50,13.4,J,681)
      for(let [yy,h,co,forward] of [[274,v?124:109,N,true],[329,v?76:109,J,false]]){
        const l=vx+37,r=vx+111,y1=yy-h/4,y2=yy-h*.75
        s+=path('M'+l+' '+y1+'V'+y2+'H'+r,co,1.17,.77,'2 4')+dot(l,y1,co)+dot(r,y2,co)
        s+=forward?conn('M'+l+' '+(y1-7)+'V'+(y2+4),l,y2+4,-90,co):conn('M'+l+' '+(y2+6)+'V'+(y1-5),l,y1-5,90,co)
      }
      s+=t(mid,375,v?j:k,187,13.25,v?O:J,646)
    }
    s+=t(212,415,p[4],390,13.35,F,572)+rule(441)+pair(212,471,p[5],391,N)+rule(516)+pair(212,546,p[6],394,J)
    return [s,598]
  }
  if(kind==='shutdown'){
    count(7)
    const [a,b]=words(p[0]),[l,r]=words(p[1])
    s+=t(212,78,p[2],390,13.6,F,597)
    let d=''
    for(let i=0;i<=60;i++){
      const q=i/10
      d+=(i?'L':'M')+(74+47*q).toFixed(1)+' '+(132+16*(q-3)**2).toFixed(2)
    }
    s+=path('M74 104V294H378',F,1.11)+path('M74 116H375',F,1.04,.8,'4 5')+path(d,N,2.5)
    s+=path('M74 132H215V294',J,1.32,.98,'4 4')+t(46,120,'0',32,13.1,F)+t(46,139,'−1',33,13.1,J,681)+t(46,281,'−10',41,13.1,N,625)
    s+=ring(74,276,4.2,N)+dot(74,132,J)+dot(215,132,J)+t(86,163,a,93,13.5,J,681,'start')+t(286,161,b,100,13.4,N,651,'start')
    for(let k of [0,3,6])s+=t(74+47*k,318,k+'',45,13.1,F,560)
    s+=rule(338)+t(212,366,p[3],387,13.5,F,595)
    s+=path('M74 399V563H378',F,1.1)+path('M74 563H254M254 473L374 413',N,2.65)+path('M254 473V563',O,1.5,.8,'4 5')
    s+=path('M74 473H254',F,1,.78,'3 4')+dot(254,563,J)+dot(254,473,J)+pill(164,522,l,J,125)+pill(304,405,r,N,128)
    s+=t(51,477,'3',33,13.2,J,662)+t(50,417,'5',32,13.2,F,558)+t(51,566,'0',33,13.2,F,558)
    for(let k of [0,6,10])s+=t(74+30*k,588,k+'',42,13.1,F,570)
    s+=t(212,618,p[4],390,13.2,F,578)+rule(641)+half(673,p[5],p[6])
    return [s,722]
  }
  if(kind==='certain'){
    count(7)
    const [a,b]=words(p[0]),[m,n]=words(p[1])
    s+=legend(27,78,a,N,161)+legend(226,78,b,J,169)+t(212,115,p[2],390,13.5,F,582)
    const X=t=>57+3.1*t,Y=u=>411-u*27
    let q=''
    for(let i=0;i<=80;i++){
      let u=i/8
      q+=(i?'L':'M')+X(u*u).toFixed(2)+' '+Y(u).toFixed(2)
    }
    s+=path('M57 132V411H390',F,1.04)+patch(q+'Z',N,.068)+path(q,N,2.62)+path('M57 411L367 141',J,2.14)
    s+=path('M57 276H212V411M134.5 276V411M367 141V411',F,1.15,.86,'4 5')
    s+=conn('M203 276H141',141,276,180,O)+dot(134.5,276,N)+dot(212,276,J)+dot(212,Y(Math.sqrt(50)),N)
    s+=t(111,242,m,80,13.4,N,668)+t(279,288,n,111,13.4,J,667)
    for(let z of [0,5,10])s+=t(42,Y(z)+5,String(z),28,13.3,F,568)
    for(let x of [0,25,50,100])s+=t(X(x),434,String(x),50,13.3,F,568)
    s+=path('M134.5 450V458H212V450',O,1.52)+t(173,483,p[3],234,13.5,O,659)
    s+=t(212,518,p[4],385,13.2,F,575)+rule(544)+pair(212,575,p[5],390,N)+rule(619)+pair(212,649,p[6],390,J)
    return [s,699]
  }
  if(kind==='information'){
    count(7)
    const [a,b]=words(p[0]),[c,d]=words(p[1]),[pos,neg]=words(p[2]),[hi,lo]=words(p[3])
    s+=t(212,80,p[4],390,13.25,F,576)
    for(let i of [0,1]){
      const h=i*231,col=i===0?N:J
      s+='<g transform="translate(0 '+h+')">'+t(50,128,i===0?a:b,91,15.7,col,688)
      s+=box(160,103,104,39,col,15,.094)+t(212,128,c,85,14.6,col,652)
      s+=path('M184 144L108 190M240 144L316 190',F,1.6)+t(125,157,pos,71,13,F,562)+t(299,157,neg,71,13,F,562)
      if(i)s+=path('M106 185H318C355 185 355 230 318 230H106C69 230 69 185 106 185Z',J,1.42,.93,'6 4')
      for(let u of [106,318]){
        s+=i?circle(u,208,14,col,.122):ring(u,208,18,col)
        s+=t(u,213,d,32,14.2,col,623)+path('M'+(u-14)+' 230l-37 35M'+(u+14)+' 230l37 35',F,1.6)
        s+=t(u-53,283,pos,74,13.4,F,575)+t(u+53,283,neg,74,13.4,F,575)
      }
      s+=pill(212,212,i===0?hi:lo,col,144)+'</g>'
      if(!i)s+=rule(311)
    }
    s+=rule(543)+pair(212,574,p[5],390,N)+rule(618)+pair(212,646,p[6],390,J)
    return [s,697]
  }
  if(kind==='pennies'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1])
    s+=legend(27,77,a,N,172)+legend(221,77,b,J,169)+t(212,116,v,388,13.7,F,589)
    s+=path('M66 151V433H350M66 151H350V433',G,1.1)
    s+=path('M66 151H208V433H350',N,3)+path('M66 433V292H350V151',J,3)
    for(let [x,y]of[[66,151],[208,151],[208,433],[350,433]])s+=dot(x,y,N)
    for(let [x,y]of[[66,433],[66,292],[350,292],[350,151]])s+=dot(x,y,J)
    for(let [x,y,l]of[[66,433,'0'],[208,292,'½'],[350,151,'1']]){
      s+=t(x,460,l,44,14.1,F,619)+t(40,y+5,l,36,14.1,F,619)
    }
    s+=circle(208,292,12,O,.18)+ring(208,292,5.3,O)+t(287,269,p[2],128,13.7,O,670)
    s+=t(212,493,h,385,13.3,F,595)+t(212,529,p[3],390,13.35,F,576)+rule(552)+pair(212,583,p[4],390,N)+rule(628)+pair(212,658,p[5],390,J)+rule(702)+t(212,732,p[6],387,13.3,O,664)
    return [s,763]
  }
  if(kind==='induct'){
    count(7)
    const [e,i]=words(p[0]),[out,inn,war,ok]=words(p[1],4),[a,b,c]=words(p[2],3)
    s+=t(212,79,p[3],389,13.3,F,585)
    s+=box(127,103,170,43,N,13,.113)+t(212,130,e,155,15.3,N,681)
    s+=conn('M183 149L80 213',80,213,148,F,'5 4')+conn('M241 149L298 208',298,208,46,N)
    s+=t(102,168,out,80,13.65,F,602)+t(302,170,inn,72,13.65,N,651)
    s+=box(24,226,115,43,F,11,.072)+t(81,253,a,95,16.8,F,632)
    s+=box(202,222,192,43,J,13,.111)+t(298,249,i,181,15.15,J,682)
    s+=conn('M270 273L212 350',212,350,126,F,'4 5')+conn('M324 273L363 350',363,350,65,J)
    s+=t(193,309,war,90,13.6,F,581)+t(375,309,ok,68,13.6,J,653)
    s+=box(156,363,110,43,F,12,.087)+box(292,363,113,43,J,12,.134)+t(211,391,b,91,16.4,F,630)+t(348,391,c,98,16.7,J,683)
    s+=path('M228 322l11 -12M239 322l-11 -12',O,2)
    s+=path('M211 418V428H348V418',J,1.38)+conn('M279 428C279 351 279 324 296 272',296,272,-78,O)
    s+=rule(451)+pair(212,480,p[4],388,J)+rule(523)+pair(212,553,p[5],390,N)+rule(600)+pair(212,629,p[6],389,O)
    return [s,683]
  }
  if(kind==='surpluses'){
    count(7)
    const [a,b]=words(p[0]),[d,e]=words(p[1]),[h,v]=words(p[2])
    s+=legend(24,80,a,N,173)+legend(227,80,b,J,166)+t(212,115,v,390,13.4,F,579)
    s+=patch('M64 134L224 238H64Z',N,.17)+patch('M64 394L224 290H64Z',J,.17)
    s+=patch('M64 238H224V290H64Z',O,.155)+patch('M224 238L264 264L224 290Z',O,.86)
    s+=path('M64 134V394H392M64 238H224V394M64 290H224',F,1.18)+path('M64 264H264V394',F,1.04,.9,'4 4')
    s+=path('M64 134L384 342',N,2.5)+path('M64 394L384 186',J,2.5)
    for(let y of [4,5,6,10])s+=t(42,399-26*y,String(y),34,13.6,F,571)
    for(let x of [0,4,5,8])s+=t(64+40*x,419,String(x),35,13.6,F,571)
    s+=dot(224,238,N)+dot(224,290,J)+dot(264,264,O)
    s+=t(116,221,d,93,13.7,N,645)+t(116,317,e,93,13.7,J,645)+t(143,256,p[3],142,13.4,O,649)
    s+=conn('M331 157H237V257',237,257,90,O)+t(332,149,p[4],142,13.4,O,666)
    s+=t(212,452,h,391,13.6,F,589)+rule(477)+pair(212,507,p[5],390,N)+rule(551)+pair(212,582,p[6],390,J)
    return [s,635]
  }
  if(kind==='sharedlight'){
    count(7)
    const [a,b,c]=words(p[0],3),[h,v]=words(p[1]),[d,e]=words(p[2])
    s+=legend(25,78,a,N,95)+legend(142,78,b,J,95)+legend(259,78,c,O,130)+t(212,116,v,390,13.4,F,582)
    s+=path('M60 138V424H395',F,1.15)+patch('M170 224V304H280Z',O,.18)
    for(let n of [2,4,6,8,10,14]){
      const y=424-n*20
      s+=t(39,y+5,String(n),31,13.5,F,566)+path('M60 '+y+'H390',n===6?I:G,n===6?1.5:.95,1,n===6?'':'3 4')
    }
    s+=path('M170 224V424M280 304V424',F,1.24,.83,'4 5')
    s+=path('M60 264L390 384',N,2.4)+path('M60 304L390 424',J,2.4)+path('M60 144L390 384',O,2.65)
    for(let n of [0,2,4,6])s+=t(60+n*55,450,String(n),36,13.9,F,591)
    for(let [x,y,k]of[[170,224,O],[170,304,N],[170,344,J],[280,304,O],[280,344,N],[280,384,J]])s+=dot(x,y,k)
    s+=t(336,292,p[3],109,13.6,I,600)+conn('M298 207L204 267',204,267,147,O)+t(315,194,p[4],172,14.5,O,672)
    s+=t(127,274,d,75,13.1,N,667)+t(254,322,e,64,13.1,O,687)
    s+=t(212,484,h,390,13.4,F,612)+rule(509)+pair(212,541,p[5],390,N)+rule(587)+pair(212,617,p[6],390,J)
    return [s,671]
  }
  if(kind==='cournot'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1])
    s+=legend(27,79,a,N,173)+legend(225,79,b,J,169)+t(212,116,v,390,13.35,F,591)
    s+=path('M58 134V442H377',F,1.3)
    for(let n of [0,4,6,12]){
      const x=58+22*n,y=442-22*n
      s+=t(x,468,String(n),38,13.8,F,595)+t(31,y+5,String(n),37,13.8,F,595)
      if(n)s+=path('M'+x+' 442V137M58 '+y+'H368',G,1.1,.84,'4 5')
    }
    s+=path('M58 134V178L190 442',N,2.8)+path('M58 310L322 442H366',J,2.8)
    s+=conn('M59 354H135',135,354,0,N)+conn('M146 440V365',146,365,-90,J)
    s+=ring(146,354,6.1,O)+dot(146,354,O)+path('M153 348L214 287H339',O,1.42)+t(276,277,p[2],163,14.3,O,674)
    s+=t(212,503,h,390,13.4,F,598)+rule(526)+pair(212,555,p[3],390,N)+rule(600)+pair(212,629,p[4],390,J)
    s+=rule(674)+pair(212,702,p[5],390,O)+t(212,762,p[6],391,13.6,I,585)
    return [s,790]
  }
  if(kind==='unravel'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1])
    s+=legend(24,79,a,N,172)+legend(223,79,b,J,174)+t(212,117,v,389,13.5,F,580)
    s+=path('M54 135V450H390',F,1.25)+patch('M54 450L182 290H214Z',J,.117)+patch('M54 450L294 290H358L358 146Z',N,.084)
    for(let [u,x]of[['0',54],['0.8',182],['1',214],['1.5',294],['2',374]]){
      s+=t(x,476,u,32,13.3,F,590)
      if(x!==54)s+=path('M'+x+' 450V290',G,1.3,.95,'4 4')
    }
    for(let u of [.5,1,1.5])s+=t(29,455-160*u,String(u),36,13.6,F,568)+path('M54 '+(450-u*160)+'H378',G,1,.89,'4 5')
    s+=path('M54 450L358 146',F,1.75,.92,'6 5')+path('M54 450L182 290H374',J,2.65)+path('M54 450L294 290',N,2.7)+path('M294 290H374',N,2.7,1,'5 6')
    s+=dot(182,290,J)+dot(294,290,N)+ring(54,450,4.7,F)+ring(214,290,6.3,O)+dot(214,290,O)
    s+=path('M117 228H204L214 281',O,1.3)+t(149,196,p[2],175,14,O,676)+t(351,255,p[3],122,13.4,F,583)
    s+=t(212,512,h,390,13.4,F,605)+rule(534)+pair(212,564,p[4],393,N)+rule(610)+pair(212,639,p[5],393,J)+rule(683)+t(212,715,p[6],390,13.5,I,605)
    return [s,746]
  }
  if(kind==='contracts'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1])
    s+=legend(24,79,a,N,175)+legend(224,79,b,J,174)+t(212,117,v,390,13.6,F,609)
    s+=path('M61 137V416H392',F,1.32)+patch('M61 160H381V192L125 320L61 312Z',O,.125)
    for(let n of [8,10,11,13,15,16]){
      const y=416-(n-8)*32
      s+=t(36,y+5,String(n),34,13.3,F,591)+path('M61 '+y+'H380',G,1.13,.89,'4 5')
    }
    for(let n=0;n<=5;n++){
      const x=61+64*n
      s+=t(x,442,String(n),34,13.6,F,581)
      if(n)s+=path('M'+x+' 416V160',G,1.15,.9,'4 5')
    }
    s+=path('M61 312L381 352',N,2.68)+path('M61 352L381 192',J,2.68)
    s+=path('M125 416V320H61',O,1.45,.9,'4 5')+ring(125,320,6,O)+dot(125,320,O)
    s+=pill(167,215,p[2],O,178)+path('M131 326L175 376H312',O,1.45)+t(245,398,p[3],191,14.2,O,673)
    s+=t(212,476,h,391,13.45,F,604)+rule(500)+pair(212,531,p[4],391,N)+rule(576)+pair(212,606,p[5],391,J)+rule(651)+pair(212,681,p[6],391,O)
    return [s,735]
  }
  if(kind==='endow'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1]),[w,e,u,l]=words(p[2],4)
    s+=legend(24,76,a,N,176)+legend(228,76,b,J,162)+t(212,110,v,388,13.6,J,629)
    s+=path('M54 140V452H366',N,1.7)+path('M54 140H366V452',J,1.7)
    for(let n of [0,2,4,6,8]){
      s+=t(54+n*39,474,String(n),34,13,N,568)+t(35,457-n*39,String(n),31,13,N,569)
      s+=t(366-n*39,132,String(n),34,13,J,568)+t(386,145+n*39,String(n),31,13,J,569)
    }
    s+=path('M54 140L366 452',F,1.49,.91,'6 5')+path('M171 140L327 452',F,1.7)
    for(let j of [0,1]){
      let d=''
      for(let k=0;k<=140;k++){
        const r=.5+1.5*k/140,x=j?7-3/r:3+1/r,y=j?5-r:3*r+1
        d+=(k?'L':'M')+(54+39*x).toFixed(2)+' '+(452-39*y).toFixed(2)
      }
      s+=path(d,j?J:N,2.55)
    }
    for(let [x,y,c]of[[190.5,179,N],[268.5,335,J],[210,296,O],[288,374,F]])s+=ring(x,y,5.3,c)+dot(x,y,c)
    s+=pill(326,356,w,F,71)+pill(154,328,e,O,107)+pill(254,180,u,N,97)+pill(324,303,l,J,73)
    s+=t(212,507,h,389,13.6,N,619)+rule(530)+t(212,557,p[3],390,13.45,F,568)
    s+=pair(212,593,p[4],390,N)+rule(638)+pair(212,670,p[5],390,J)+rule(714)+t(212,745,p[6],391,13.35,O,643)
    return [s,778]
  }
  if(kind==='separator'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1])
    s+=t(212,82,v,390,13.4,F,583)+path('M40 105V445H392',F,1.2)
    let A='',B=''
    for(let n=-160;n<=160;n+=2){
      let x=212+n,y=278+.58*n
      A+=(n===-160?'M':'L')+x+' '+(y-0.00194*n*n).toFixed(2)
      B+=(n===-160?'M':'L')+x+' '+(y+0.00194*n*n).toFixed(2)
    }
    s+=patch(A+'V109H52Z',J,.134)+patch(B+'V441H52Z',N,.118)
    s+=path(A,J,2.34,.99,'4 5')+path(B,N,2.4)
    s+=path('M44 180.56L382 376.6',O,1.7)+ring(212,278,5.7,O)+dot(212,278,O)
    s+=t(252,163,a,222,14.8,J,666)+t(158,398,b,213,14.8,N,662)
    s+=path('M217 271L250 225H345',O,1.35)+t(294,216,p[2],133,13.7,O,615)
    s+=t(212,476,h,390,13.5,F,605)+rule(498)+pair(212,528,p[3],391,O)+rule(576)+pair(212,607,p[4],390,J)
    s+=rule(651)+pair(212,680,p[5],392,N)+t(212,743,p[6],391,13.25,F,590)
    return [s,774]
  }
  if(kind==='replicas'){
    count(7)
    const [one,two,three]=words(p[0],3),[a,b]=words(p[1]),[c,d]=words(p[2])
    s+=t(212,80,p[3],394,13.4,F,578)+legend(69,116,a,N,129)+legend(246,116,b,J,133)
    for(let j of [0,1]){
      const y=162+93*j
      s+=t(18,y+4,j?two:one,94,14,I,635,'start')
      for(let k of [0,1]){
        const m=j?(k?23:24):16,z=y+24*k
        s+=box(116,z-11,m*11,18,k?J:N,3,.83)+t(122+m*11,z+2,String(m),31,13.6,k?J:N,680,'start')
      }
    }
    s+=path('M292 142V207M369 236V308',F,1.05,.92,'3 4')+t(348,186,c,86,13.2,F,654)
    s+=t(212,330,d,389,13.5,O,656)+rule(352)+t(212,382,three,385,14.6,I,632)
    for(let [y,k,m,L]of[[425,N,[4,3,3],10],[468,J,[5.2,4.4,4.4],14]]){
      let begin=49
      s+=t(22,y+5,String(L),36,14,k,625)
      for(let [j,n]of m.entries()){
        const w=n*24.6
        s+=box(begin,y-15,w-3,30,k,4,j===0?.25:.115)+t(begin+w/2-1,y+5,String(n),w-7,14.2,k,644)
        begin+=w
      }
    }
    s+=t(212,521,p[4],392,13.6,F,599)+rule(548)+pair(212,579,p[5],390,N)+rule(626)+pair(212,656,p[6],390,J)
    return [s,709]
  }
  if(kind==='claims'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1]),[u,d]=words(p[2])
    s+=legend(25,78,a,N,175)+legend(226,78,b,J,170)+t(212,115,v,391,13.35,F,590)
    s+=path('M70 133V398H398',F,1.24)
    for(let n of [0,1,2]){
      const x=70+147*n,y=398-118*n
      s+=t(41,y+5,String(n),28,13.5,F,598)+t(x,424,String(n),31,13.5,F,596)
      if(n)s+=path('M70 '+y+'H364V398M'+x+' 398V162',G,.9,.95,'4 4')
    }
    s+=patch('M70 398L217 162L70 280Z',O,.075)
    s+=path('M70 398L364 162',F,1.47,.88,'5 6')
    s+=conn('M70 398L217 280',217,280,-39,N)+conn('M70 398L217 162',217,162,-58,J)
    s+=conn('M217 162L76 275',76,275,141,O,'5 4')+ring(70,280,5.5,O)+dot(70,280,O)
    s+=ring(364,162,4.6,F)+dot(217,162,J)+dot(217,280,N)
    s+=t(116,176,u,82,13.7,O,640)+t(318,260,d,116,13.45,F,606)
    s+=t(212,459,h,390,13.5,F,575)+rule(481)+pair(212,512,p[3],390,O)+rule(557)+pair(212,587,p[4],390,N)
    s+=rule(631)+pair(212,661,p[5],390,J)+t(212,723,p[6],390,13.3,I,593)
    return [s,753]
  }
  if(kind==='generations'){
    count(7)
    const [a,b]=words(p[0]),tt=words(p[1],4),gg=words(p[2],4)
    s+=legend(25,79,a,N,175)+legend(227,79,b,J,166)+t(212,116,p[3],391,13.3,F,589)
    for(let j=0;j<4;j++){
      const x=113+79*j,y=196+63*j
      s+=t(x,154,tt[j],71,13.5,I,603)+t(43,y+5,gg[j],58,13.7,F,612)
      if(j>0)s+=box(x-30,y-82,60,101,O,12,.075)
      s+=box(x-26,y-16,52,32,N,8,.149)+t(x,y+5,j?'½':'1',42,15.6,N,689)
      if(j<3){
        s+=conn('M'+(x+27)+' '+y+'h24',x+51,y,0,F,'3 4')
        s+=box(x+53,y-16,52,32,J,8,.155)+t(x+79,y+5,'½',42,15.6,J,691)
      }else s+=conn('M'+(x+27)+' '+y+'h27',x+54,y,0,F,'3 4')
    }
    s+=rule(425)+pair(212,456,p[4],390,N)+rule(504)+pair(212,535,p[5],390,J)+rule(582)+pair(212,613,p[6],390,O)
    return [s,666]
  }
  if(kind==='majorities'){
    count(7)
    const a=words(p[0],3),b=words(p[1],3),c=words(p[2],3),cols=[N,J,O]
    s+=t(212,81,p[3],390,13.7,F,580)
    for(let i=0;i<3;i++){
      const y=129+52*i
      s+=t(48,y,b[i],76,14.3,I,630)
      for(let j=0;j<3;j++){
        const x=132+116*j,k=(3+j-i)%3
        s+=box(x-35,y-22,70,33,cols[k],10,.127)+t(x,y,a[k],63,16,cols[k],685)
        if(j<2)s+=t(x+58,y,'≻',30,17,F,670)
      }
    }
    s+=rule(264)+t(212,294,p[4],390,13.5,F,598)
    const pts=[[212,348],[341,507],[83,507]]
    for(let i=0;i<3;i++){
      const [x,y]=pts[i], [X,Y]=pts[(i+1)%3],r=Math.atan2(Y-y,X-x)
      s+=circle(x,y,24,cols[i],.12)+t(x,y+6,a[i],42,17.5,cols[i],693)
      const x2=X-29*Math.cos(r),y2=Y-29*Math.sin(r)
      s+=conn('M'+(x+29*Math.cos(r))+' '+(y+29*Math.sin(r))+'L'+x2+' '+y2,x2,y2,r*180/Math.PI,cols[i])
    }
    s+=pill(335,407,c[0],N,123)+pill(212,540,c[1],J,141)+pill(90,407,c[2],O,123)
    s+=rule(570)+pair(212,601,p[5],390,N)+rule(646)+pair(212,677,p[6],390,J)
    return [s,729]
  }
  if(kind==='nashgain'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1]),[d,e]=words(p[2])
    s+=legend(23,78,a,N,173)+legend(223,78,b,J,175)+t(212,115,v,390,13.5,F,585)
    s+=path('M48 131V445H390',F,1.4)+patch('M112 445V149L368 445Z',N,.102)
    s+=box(112,297,128,148,O,0,.145)+path('M112 149L368 445',N,2.55)
    for(let n of [0,2,4,6,8,10]){
      const x=48+32*n
      s+=t(x,471,String(n),31,13.6,F,585)
      if(n!==10)s+=t(27,450-37*n,String(n),31,13.6,F,584)
    }
    let D=''
    for(let i=0;i<=100;i++){
      const z=2+.06*i
      D+=(i?'L':'M')+(112+32*z).toFixed(2)+' '+(445-37*16/z).toFixed(2)
    }
    s+=path(D,J,2.5)+path('M112 445V149M48 297H240V445',O,1.35,.92,'5 4')
    s+=ring(240,297,6,O)+dot(240,297,O)+dot(112,445,O)
    s+=t(305,252,d,160,14.1,O,673)+t(174,381,e,118,14.15,O,654)+t(212,505,h,390,13.6,F,587)
    s+=rule(529)+pair(212,560,p[3],390,N)+rule(607)+pair(212,637,p[4],390,J)+rule(684)+pair(212,714,p[5],390,O)+t(212,774,p[6],389,13.4,I,606)
    return [s,804]
  }
  if(kind==='bids'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1]),[u,e,w]=words(p[2],3)
    s+=legend(28,77,a,N,174)+legend(227,77,b,J,169)+t(212,116,v,390,13.5,F,588)
    s+=patch('M126 226L218 302H126Z',N,.18)+patch('M218 302H310V378Z',O,.2)
    s+=path('M53 149V454M53 302H388',F,1.4)
    s+=path('M53 166L383 438',N,2.1)+path('M53 302H383',J,2.7)
    for(let [x,y,c,l]of[[126,226,N,u],[218,302,F,e],[310,378,O,w]]){
      s+=path('M'+x+' 156V451',c,1.15,.85,'4 5')+dot(x,y,c)+t(x,477,l,82,13.1,c,632)
    }
    s+=path('M54 166L218 302H383',I,3.05,.9,'8 6')
    s+=t(31,199,'+',30,17,N,633)+t(31,307,'0',30,13.5,F,593)+t(31,405,'−',30,17,O,633)
    s+=t(212,510,h,391,13.5,F,601)+rule(534)+pair(212,565,p[3],390,N)+rule(609)+pair(212,638,p[4],392,O)+rule(684)+pair(212,715,p[5],391,J)+t(212,778,p[6],389,13.42,I,592)
    return [s,807]
  }
  if(kind==='revealed'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1]),[d,e,u]=words(p[2],3)
    s+=legend(27,77,a,N,177)+legend(229,77,b,J,168)+t(212,113,v,390,13.48,F,583)
    s+=path('M61 128V456H392',F,1.35)+patch('M61 456V144L373 456Z',N,.125)+box(217,144,156,156,J,0,.128)
    s+=path('M61 144L373 456',N,2.4)+path('M217 143V457M61 300H374',F,1.22,.83,'5 6')
    for(let n of [0,3,6]){
      s+=t(61+n*52,481,String(n),34,13.4,F,575)+t(35,305+(3-n)*52,String(n),30,13.4,F,575)
    }
    s+=t(136,374,d,133,14.5,N,656)+t(295,214,e,136,14.5,J,656)+t(166,186,u,90,13.4,O,615)+t(331,359,u,91,13.4,O,615)
    s+=ring(217,300,6.3,O)+dot(217,300,O)+t(243,288,p[3],46,14,O,670)
    s+=t(212,518,h,390,13.6,F,591)+rule(541)+pair(212,572,p[4],391,N)+rule(617)+pair(212,647,p[5],391,J)+rule(691)+t(212,723,p[6],391,13.45,F,565)
    return [s,756]
  }
  if(kind==='entrygame'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1]),[on,off]=words(p[2])
    s+=legend(29,79,a,N,171)+legend(224,79,b,J,173)+t(212,115,p[3],391,13.4,F,587)
    s+=t(247,157,h,295,14.3,J,652)+t(52,199,v,88,14.3,N,649)
    s+=path('M95 215H401V425H95ZM248 215V425M95 320H401',G,1.2)
    for(let j=0;j<2;j++){
      const x=172+j*152,y=265+105*j
      s+=t(x,195,j?off:on,117,14.1,J,596)+t(52,y+5,j?off:on,81,14.2,N,592)
    }
    for(let [x,y,i,j]of[[172,265,-1,-1],[324,265,3,0],[172,370,0,3],[324,370,0,0]]){
      if(i+j===3)s+=box(x-58,y-28,116,56,O,21,.108)
      s+=t(x-21,y+6,i<0?'−1':String(i),32,17,N,692)+t(x+21,y+6,j<0?'−1':String(j),32,17,J,694)
    }
    s+=conn('M151 290V346',151,346,90,N)+conn('M303 345V290',303,290,-90,N)
    s+=conn('M221 265H274',274,265,0,J)+conn('M275 370H222',222,370,180,J)
    s+=t(212,461,p[4],390,13.6,F,594)+rule(485)+pair(212,516,p[5],391,N)+rule(563)+pair(212,594,p[6],390,J)
    return [s,647]
  }
  if(kind==='fourtests'){
    count(8)
    s+=banner(81,p[0],N)+fork(123,169)
    s+=half(194,p[1],p[2])+rule(240)
    const [left,right]=words(p[3])
    s+=pill(106,272,left,N,191)+pill(318,272,right,J,191)
    for(let j=0;j<2;j++){
      const y=303+j*115
      for(let i=0;i<2;i++){
        const x=106+212*i,c=i?J:N
        s+=box(x-96,y,192,89,c,12,.059)
        const [a,b,d]=words(p[4+2*j+i],3)
        s+=t(x,y+23,a,179,15.9,c,698)+t(x,y+48,b,180,13.6,I,559)+t(x,y+71,d,180,13.25,F,486)
      }
    }
    return [s,531]
  }
  if(kind==='methods'){
    count(8)
    const [l,r]=words(p[1]),[u,v,w]=words(p[4],3)
    s+=banner(84,p[0])+fork(128,164)
    s+=pill(106,192,l,N,173)+pill(318,192,r,J,173)+half(238,p[2],p[3])
    s+=conn('M106 274V309Q106 321 72 346',72,346,140,N)+conn('M106 274V295Q106 310 212 346',212,346,19,N)
    s+=down(338,275,346,J)+pill(70,375,u,N,122)+pill(212,375,v,N,122)+pill(350,375,w,J,122)
    for(let x of [70,212,350])s+=path('M'+x+' 398V434',x===350?J:N,1.4)
    s+=path('M70 434H350',F,1.4)+down(212,434,463,O)
    s+=banner(491,p[5],O)+fork(538,574,N,J)+half(599,p[6],p[7])
    return [s,647]
  }
  if(kind==='incentives'){
    count(7)
    const [a,b]=words(p[0]),[l,r]=words(p[1]),[c,d,e]=words(p[2],3)
    s+=legend(27,80,a,N,176)+legend(224,80,b,J,171)+t(212,118,p[3],390,13.6,F,586)
    s+=box(145,143,134,270,O,2,.072)+path('M31 282H395',F,1.5)+tip(398,282,0,F)
    s+=path('M145 143V411M279 143V411',F,1.05,.84,'5 5')
    s+=path('M34 224.28L390 409.4',N,2.62)+path('M34 154.6L390 339.72',J,2.62)
    s+=dot(145,282,N)+dot(279,282,J)+pill(145,260,l,N,96)+pill(279,304,r,J,96)
    s+=t(83,324,c,108,13.2,N,603)+t(212,179,d,122,13.4,O,683)+t(341,246,e,107,13.15,J,606)
    s+=t(212,459,p[4],390,13.6,F,589)+rule(512)+pair(212,544,p[5],390,N)+rule(590)+pair(212,622,p[6],390,J)
    return [s,676]
  }
  if(kind==='simultaneous'){
    count(8)
    const [a,b]=words(p[1]),[c,d]=words(p[4])
    s+=banner(82,p[0])+fork(133,169)+pill(106,194,a,N,172)+pill(318,194,b,J,169)+half(245,p[2],p[3])
    s+=conn('M106 279Q106 343 212 343Q318 343 318 284',318,284,-90,O)+pill(212,347,p[5],O,232)
    s+=down(55,288,437,N)+down(369,288,437,J)+pill(88,395,c,N,154)+pill(336,395,d,J,154)
    s+=path('M55 441Q55 471 210 471Q369 471 369 441',F,1.38)+down(212,471,502)
    s+=box(35,507,354,66,N,12,.085)+pair(212,534,p[6],341,N)
    s+=conn('M35 541H22Q10 541 10 521V147Q10 133 28 133H53V120',53,120,-90,O,'6 5')+rule(610)+pair(212,643,p[7],390,J)
    return [s,694]
  }
  if(kind==='jacobi'){
    count(7)
    const [a,b]=words(p[0]),[qa,qb]=words(p[1]),[aa,ab,ba,bb]=words(p[2],4)
    s+=t(212,79,p[3],391,13.6,F,592)
    for(let [x,h,l,k]of[[92,a,qa,N],[332,b,qb,J]]){
      s+=box(x-80,108,160,45,k,16,.1)+t(x,136,h,152,15,k,646)
      s+=box(x-80,427,160,45,k,16,.1)+t(x,455,l,152,15,k,646)
    }
    s+=down(57,158,422,N)+down(367,158,422,J)
    s+=conn('M122 158L302 422',302,422,56,N)
    s+=path('M302 158L122 422',P,8)+conn('M302 158L122 422',122,422,124,J)
    s+=pill(56,282,aa,N,103)+pill(369,282,bb,J,102)+pill(165,220,ba,N,107)+pill(165,368,ab,J,107)
    s+=merge(482,529)+pair(212,560,p[4],393,O)+rule(607)+pair(212,639,p[5],390,N)+rule(683)+t(212,716,p[6],390,13.2,F,562)
    return [s,743]
  }
  if(kind==='scaledinputs'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1]),[d,e,f]=words(p[2],3)
    s+=legend(25,79,a,N,174)+legend(220,79,b,J,176)+t(212,118,v,389,13.55,F,591)
    s+=path('M56 139V455H393',F,1.24)
    for(let [u,y]of[[0,455],[9,320],[18,185]])s+=t(31,y+5,String(u),33,13.7,F,582)
    for(let [u,x]of[[0,56],[4,184],[8,312]])s+=t(x,479,String(u),33,13.7,F,582)
    for(let k of [36,72,144]){
      let d=''
      for(let i=0;i<=128;i++){
        const z=k/20+(10-k/20)*i/128
        d+=(i?'L':'M')+(56+32*z).toFixed(2)+' '+(455-15*k/z).toFixed(2)
      }
      s+=path(d,F,1.2,.73,'5 5')
    }
    s+=path('M56 320H184V455M56 185H312V455',G,1.25)+path('M56 455L184 320',N,1.65)
    s+=conn('M184 320L312 185',312,185,-46.5,N)+conn('M184 320H312',312,320,0,J)
    s+=dot(184,320,O)+dot(312,185,N)+dot(312,320,J)
    s+=pill(154,359,d,O,114)+pill(240,168,e,N,130)+pill(326,361,f,J,138)
    s+=t(212,514,h,390,13.6,F,581)+rule(537)+t(212,568,p[3],389,13.25,F,564)+pair(212,607,p[4],390,N)+rule(652)+pair(212,681,p[5],390,J)+t(212,741,p[6],390,13.45,F,585)
    return [s,770]
  }
  if(kind==='quasiconcave'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1]),[lo,eq,hi]=words(p[2],3)
    s+=legend(28,77,a,N,163)+legend(219,77,b,J,177)+t(212,114,v,391,13.6,F,579)
    s+=path('M54 138V444H390',F,1.2)
    for(let n of [0,1,4,5,9])s+=t(31,449-32*n,String(n),30,13.45,F,581)+path('M54 '+(444-32*n)+'H360',G,1.04,.98,'4 4')
    for(let n of [0,1,2,3])s+=t(54+102*n,469,String(n),30,13.45,F,581)
    s+=patch('M156 412L360 156Q258 348 156 412Z',J,.109)
    s+=path('M54 444Q207 444 360 156',N,2.7)+path('M156 412L360 156',J,2.15)
    s+=path('M258 444V284',O,1.25,.94,'5 5')+path('M156 412H360',O,1.55)
    for(let [x,y,k]of[[156,412,N],[360,156,N],[258,316,N],[258,284,J],[258,412,O]])s+=dot(x,y,k)
    s+=t(332,394,lo,123,13.4,O,634)+t(331,339,eq,129,13.65,N,642)+t(176,263,hi,158,13.5,J,640)
    s+=t(212,502,h,390,13.5,F,575)+rule(524)+pair(212,555,p[3],390,N)+rule(598)+pair(212,628,p[4],390,J)+rule(674)+pair(212,704,p[5],391,O)+t(212,764,p[6],390,13.45,F,571)
    return [s,793]
  }
  if(kind==='curvature'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1]),[u,w]=words(p[2])
    s+=legend(27,78,a,N,174)+legend(226,78,b,J,165)+t(212,116,v,391,13.65,F,597)
    const pt=(theta,r=145)=>[212+r*Math.cos(theta*Math.PI/180),300-r*Math.sin(theta*Math.PI/180)].map(x=>Number(x.toFixed(3)))
    s+=circle(212,300,145,J,.084)
    for(let th of [15,195]){
      const start=pt(th),end=pt(th+60)
      s+=patch('M212 300L'+start+'A145 145 0 0 0 '+end+'Z',P)
      s+=patch('M212 300L'+start+'A145 145 0 0 0 '+end+'Z',N,.19)
      for(let k of [start,end])s+=path('M212 300L'+k,N,1.5,.8)
    }
    s+=path('M67 300A145 145 0 1 1 357 300A145 145 0 1 1 67 300',F,1.15,.92)
    s+=path('M44 300H380M212 466V134',F,1.3)+tip(380,300,0,F)+tip(212,134,-90,F)
    s+=path('M104 192L320 408',O,1.94,.96,'5 5')+conn('M212 300L314.53 197.47',314.53,197.47,-45,N)
    s+=dot(212,300,F)+dot(357,300,J)+dot(212,155,J)+dot(109.47,197.47,O)
    s+=pill(339,172,u,N,127)+pill(96,172,w,O,131)
    s+=t(212,500,h,390,13.55,F,601)+rule(522)+pair(212,551,p[3],390,N)+rule(597)+pair(212,627,p[4],390,J)
    s+=rule(674)+pair(212,704,p[5],390,O)+t(212,764,p[6],390,13.25,F,586)
    return [s,793]
  }
  if(kind==='branchpoint'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1]),[u,w]=words(p[2])
    s+=legend(27,78,a,N,175)+legend(228,78,b,J,164)+t(212,114,v,390,13.6,F,587)
    s+=path('M37 303H390M111 479V132',F,1.3)+tip(390,303,0,F)+tip(111,132,-90,F)
    s+=path('M367 143Q111 223 111 303',N,2.6)+path('M367 463Q111 383 111 303',J,2.6)
    s+=box(148,186,68,74,N,12,.085)+path('M175 223V383',F,1.21,.89,'5 5')
    s+=path('M134 248.625L236 184.875',O,1.6)+dot(175,223,O)+dot(175,383,J)+ring(111,303,5,O)+dot(111,303,O)
    for(let [x,l]of[[47,'−1'],[96,'0'],[187,'1'],[367,'4']])s+=t(x,325,l,25,13.45,F,597)
    for(let [y,l]of[[143,'2'],[223,'1'],[383,'−1'],[463,'−2']])s+=t(88,y+5,l,33,13.5,F,583)
    s+=t(270,268,u,178,13.6,O,665)+t(272,355,w,174,13.4,J,620)
    s+=t(212,513,h,391,13.6,F,576)+rule(538)+pair(212,569,p[3],391,N)+rule(616)+pair(212,646,p[4],391,J)
    s+=rule(691)+pair(212,721,p[5],391,O)+t(212,784,p[6],391,13.35,F,597)
    return [s,812]
  }
  if(kind==='attainment'){
    count(7)
    const [a,b,c]=words(p[0],3),[open,closed]=words(p[1])
    s+=legend(42,80,closed,N,158)+ring(227,75,4.7,O)+t(241,80,open,160,13.4,O,618,'start')
    s+=t(212,116,p[2],390,13.4,F,585)
    for(let j=0;j<3;j++){
      const y=176+152*j,cx=269
      s+=t(212,y-19,[a,b,c][j],390,14.8,I,682)
      s+=path('M49 '+y+'v105h325',F,1.13)+path('M49 '+y+'H374',F,1.1,.77,'4 5')
      s+=path('M49 '+(y+105)+'L374 '+y,N,2.5)+dot(49,y+105,N)
      s+=j?ring(374,y,5.3,O):dot(374,y,N)
      if(j===2)s+=path('M374 '+(y+8)+'V'+(y+99),O,1.2,.92,'4 4')+dot(374,y+105,N)
      s+=t(cx,y+86,p[j+3],171,13.1,F,593)+t(389,y+109,'10',28,13.2,F,566)
    }
    s+=rule(615)+pair(212,646,p[6],390,J)
    return [s,696]
  }
  if(kind==='closest'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1]),[d,e]=words(p[2])
    s+=legend(25,77,a,N,175)+legend(226,77,b,J,171)+t(212,115,v,390,13.5,F,583)
    s+=path('M62 128V453H392',F,1.3)+patch('M62 213L302 453H62Z',N,.116)
    s+=path('M62 213L302 453',N,2.5)+path('M62 153L362 453',J,2.15,.94,'6 5')
    s+=path('M62 273H242V453M62 333H182V453',F,1.08,.66,'4 4')+path('M171 322l11 -11 11 11',O,1.26)
    s+=conn('M182 333L237 278',237,278,-45,O)+dot(182,333,N)+ring(242,273,5.5,O)+dot(242,273,O)
    for(let k of [0,2,3,4,5])s+=t(62+60*k,481,String(k),31,13.45,F,579)+t(38,458-60*k,String(k),31,13.45,F,579)
    s+=t(129,360,d,95,13.52,N,657)+t(298,249,e,155,13.55,O,659)
    s+=t(212,517,h,390,13.55,F,587)+rule(542)+pair(212,573,p[3],390,N)+rule(620)+pair(212,651,p[4],390,J)+rule(699)+pair(212,730,p[5],390,O)+t(212,793,p[6],390,13.35,F,571)
    return [s,824]
  }
  if(kind==='manybest'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1]),[d,e]=words(p[2])
    s+=legend(24,77,a,N,181)+legend(229,77,b,J,169)+t(212,116,v,390,13.5,F,584)
    s+=path('M57 133V416H390',F,1.2)+path('M57 166H374M57 284H374',G,1.2,.96,'4 4')
    s+=path('M57 402H216M216 166H375',N,3.25)+path('M216 166V402',J,3.55)
    for(let [l,y]of[['0',402],['½',284],['1',166]])s+=t(32,y+5,l,32,14,F,610)
    for(let [l,x]of[['1',57],['2',216],['3',375]])s+=t(x,442,l,31,13.7,F,612)
    for(let y of [166,402])s+=ring(216,y,5.35,N)+dot(216,y,N)
    s+=conn('M91 379H201',201,379,0,N)+conn('M341 189H231',231,189,180,N)
    s+=ring(216,284,6.25,O)+dot(216,284,O)+path('M204 272L182 235H105',O,1.23)
    s+=t(132,223,d,126,13.5,O,655)+t(298,316,e,146,13.35,J,639)
    s+=t(212,480,h,390,13.5,F,584)+rule(502)+pair(212,533,p[3],390,N)+rule(579)+pair(212,610,p[4],390,O)+rule(657)+pair(212,688,p[5],390,J)
    s+=t(212,749,p[6],390,13.2,F,571)
    return [s,781]
  }
  if(kind==='cobweb'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1])
    s+=legend(26,78,a,N,177)+legend(228,78,b,J,167)+t(212,114,v,391,13.5,F,595)
    s+=path('M66 139V443H370V139Z',G,1.3)+path('M66 139L370 443',N,2.65)+path('M66 443L370 139',J,2.2,.96,'6 5')
    const lo=126.8,hi=309.2,u=199.8,d=382.2
    s+=path('M126.8 443V382.2M309.2 443V382.2M66 199.8H126.8M66 382.2H126.8',F,1.13,.74,'4 4')
    s+=conn('M126.8 382.2V199.8',lo,u,-90,O)+conn('M126.8 199.8H309.2',hi,u,0,O)
    s+=conn('M309.2 199.8V382.2',hi,d,90,O)+conn('M309.2 382.2H126.8',lo,d,180,O)
    for(let [x,y]of[[lo,u],[hi,u],[hi,d],[lo,d]])s+=ring(x,y,3.6,O)
    for(let n of [0,.2,.5,.8,1])s+=t(66+n*304,470,String(n),39,13.3,F,567)+t(38,448-n*304,String(n),37,13.3,F,567)
    s+=ring(218,291,6.5,N)+dot(218,291,N)+t(218,256,p[2],93,13.4,N,661)
    s+=t(212,506,h,390,13.5,F,594)+rule(527)+pair(212,559,p[3],390,N)+rule(606)+pair(212,637,p[4],390,O)+rule(683)+pair(212,714,p[5],390,J)+t(212,776,p[6],390,13.3,F,580)
    return [s,808]
  }
  if(kind==='stationary'){
    count(7)
    s+=t(212,82,p[0],390,13.55,F,581)
    for(let k=0;k<4;k++){
      const x=110+204*(k%2),y=207+250*Math.floor(k/2),col=[N,J,O,N][k]
      const [a,b,c]=words(p[k+1],3)
      s+=box(x-94,y-100,188,235,col,12,.045)+t(x,y-71,a,171,15.5,col,689)
      s+=path('M'+(x-82)+' '+y+'H'+(x+82)+'M'+x+' '+(y-64)+'V'+(y+65),F,1.07,.8,'4 4')
      let d=''
      for(let j=-50;j<=50;j++){
        const t=j/50,v=[-t*t,t*t,t**3,-(t**4)][k]
        d+=(j===-50?'M':'L')+(x+t*77).toFixed(2)+' '+(y-57*v).toFixed(2)
      }
      s+=path(d,col,2.56)+path('M'+(x-33)+' '+y+'h66',F,1.48)+ring(x,y,4.65,col)+dot(x,y,col)
      s+=t(x,y+89,b,174,14.8,col,633)+t(x,y+114,c,177,13.34,F,540)
    }
    s+=rule(613)+pair(212,644,p[5],390,N)+rule(690)+pair(212,721,p[6],390,J)
    return [s,774]
  }
  if(kind==='shadow'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1]),[d,e]=words(p[2])
    s+=legend(29,78,a,N,170)+legend(230,78,b,J,161)+t(212,116,v,390,13.45,F,583)
    s+=box(216,144,77,226,O,0,.058)+box(216,446,77,174,O,0,.058)+path('M62 142V370H389M62 447V620H389',F,1.24)
    // Upper curve V=6K−K² until 3, then 9. Lower curve is its derivative.
    s+=path('M62 370Q177.5 172 293 172H370',N,2.65)+path('M62 464L293 620H370',J,2.65)
    s+=patch('M216 620V568L293 620Z',J,.19)+path('M139 238L332 127.71',O,1.53,.95,'6 5')
    s+=path('M62 172H293V370M293 443V620M62 194H216V370M216 443V620M62 568H216',F,1.04,.69,'4 5')
    for(let [y,txt]of[[370,'0'],[172,'9'],[194,'8'],[464,'6'],[568,'2'],[620,'0']])s+=t(40,y+5,txt,33,13.5,F,569)
    for(let j=0;j<=4;j++)s+=t(62+j*77,646,String(j),32,13.6,F,573)
    for(let [x,y,k]of[[216,194,N],[293,172,N],[216,568,J],[293,620,J]])s+=dot(x,y,k)
    s+=t(212,405,h,390,13.6,F,576)+pill(305,230,d,N,144)+pill(300,535,e,J,160)
    s+=t(212,681,p[3],390,13.55,F,595)+rule(703)+pair(212,731,p[4],390,N)+rule(775)+pair(212,803,p[5],390,J)+t(212,863,p[6],391,13.33,F,590)
    return [s,894]
  }
  if(kind==='tangents'){
    count(7)
    const [a,b]=words(p[0]),[h,v]=words(p[1]),ls=words(p[2],3)
    s+=legend(27,79,a,N,174)+legend(229,79,b,J,169)+t(212,117,v,390,13.45,F,581)
    s+=path('M53 141V470H390',F,1.25)
    const x=p=>53+32*p,y=z=>470-z*12
    for(let [p,z]of[[0,0],[2,1],[6,9],[10,25]]){
      s+=t(x(p),498,String(p),32,13.7,F,601)+t(32,y(z)+(z===0?11:4),String(z),32,13.35,F,588)
      if(p)s+=path('M53 '+y(z)+'H'+x(p)+'V470',G,1.15,1,'4 5')
    }
    for(let q of [1,3,5]){
      s+=path('M'+x(q)+' 470L373 '+y(10*q-q*q),q===3?O:J,q===3?2.2:1.7,.96,q===3?'':'5 4')
    }
    s+=path('M53 470Q213 470 373 170',N,2.9)
    for(let p of [2,6,10])s+=ring(x(p),y(p*p/4),5.4,N)+dot(x(p),y(p*p/4),N)
    s+=t(325,413,ls[0],147,13.5,J,631)+t(176,319,ls[1],186,13.6,O,654)+t(215,222,ls[2],153,13.55,J,642)
    s+=t(212,532,h,390,13.55,F,596)+rule(551)+pair(212,582,p[3],390,N)+rule(628)+pair(212,658,p[4],390,O)+rule(704)+pair(212,734,p[5],390,J)+t(212,797,p[6],390,13.4,F,577)
    return [s,829]
  }
  if(kind==='dualplans'){
    count(7)
    const [a,b]=words(p[0]),[u,d]=words(p[1]),[e,f]=words(p[2])
    s+=legend(24,78,a,N,182)+legend(230,78,b,J,165)+t(212,117,u,390,13.5,F,611)
    s+=path('M70 146V406H382',F,1.2)+patch('M70 406V266L142 286L214 406Z',N,.135)
    s+=path('M70 166L214 406',N,2.36)+path('M70 266L358 346',J,2.36)+path('M70 226L286 406',O,1.77,.95,'5 5')
    s+=path('M70 286H142V406',F,1.1,.88,'4 5')+ring(142,286,5.2,O)+dot(142,286,O)
    for(let i of [0,1,2,3,4])s+=t(70+72*i,431,String(i),36,13.6,F,568)+t(45,411-i*60,String(i),32,13.6,F,570)
    s+=path('M151 278L210 216H347',O,1.38)+t(278,202,e,168,14.5,O,660)+rule(452)
    s+=t(212,482,d,391,13.55,F,593)+path('M70 504V762H387',F,1.3)
    s+=patch('M70 522L190 714L370 762V522Z',J,.116)
    s+=path('M70 522L220 762',N,2.34)+path('M70 682L370 762',J,2.34)+path('M70 659.143L295 762',O,1.84,.97,'5 5')
    s+=path('M70 714H190V762',F,1.2,.8,'4 5')+ring(190,714,5.4,O)+dot(190,714,O)
    for(let v of [0,.4,1])s+=t(70+300*v,788,String(v),39,13.65,F,578)
    for(let v of [0,.2,1])s+=t(41,767-240*v,String(v),36,13.65,F,578)
    s+=path('M196 706L254 634H356',O,1.4)+t(283,618,f,169,14.2,O,662)
    s+=rule(812)+t(212,841,p[3],392,13.2,F,567)+pair(212,879,p[4],390,N)+rule(923)+pair(212,954,p[5],390,J)+t(212,1015,p[6],391,13.45,F,571)
    return [s,1045]
  }
  if(kind==='bellman'){
    count(7)
    const [a,b]=words(p[0]),[aa,ab,ba,bb]=words(p[1],4)
    s+=t(212,79,p[2],391,13.5,F,580)
    s+=conn('M62 183C-5 76 187 82 120 183',120,183,118,N)+pill(91,122,aa,N,151)
    s+=conn('M303 183C236 76 428 82 361 183',361,183,118,J,'5 4')+pill(332,122,bb,J,156)
    s+=box(23,191,136,69,N,22,.095)+box(264,191,136,69,J,22,.095)
    s+=t(91,231,a,125,16,N,679)+t(332,231,b,125,16,J,679)
    s+=conn('M165 212C192 147 232 147 258 212',258,212,66,O,'5 5')+pill(212,160,ab,O,127)
    s+=conn('M310 267C310 349 113 349 113 267',113,267,-90,J)+pill(212,332,ba,J,160)
    s+=t(212,390,p[3],390,13.5,F,579)+rule(411)+pair(212,441,p[4],390,N)+rule(490)+pair(212,520,p[5],390,J)
    s+=rule(566)+pair(212,597,p[6],390,O)
    return [s,651]
  }
  if(kind==='stagger'){
    count(9)
    const [c,d]=words(p[0]),[a,b]=words(p[1])
    s+=t(131,83,c,160,14.3,N,645)+t(326,83,d,153,14.35,J,645)
    for(let [y,l]of[[171,a],[354,b]]){
      const parts=l.split('／')
      check(parts.length===2,'two lines divided by ／')
      s+=t(30,y-12,parts[0],46,13.7,F,654)+t(30,y+11,parts[1],46,13.7,F,654)
    }
    for(let [x,y,j,k]of[[131,170,2,N],[326,170,3,N],[326,353,4,J],[131,353,5,F]]){
      const [l,m,n]=words(p[j],3)
      s+=box(x-80,y-55,160,110,k,17,j===5?.045:.094)+t(x,y-20,l,151,15.1,k,661)+t(x,y+6,m,151,13.5,F,565)+t(x,y+30,n,151,13.15,F,578)
      if(j===5)s+=path('M68 298H194Q211 298 211 315V391Q211 408 194 408H68Q51 408 51 391V315Q51 298 68 298',F,1,.8,'4 4')
    }
    s+=conn('M213 170H243',243,170,0,N)+down(326,232,291,J)
    s+=path('M131 232V291M213 353H243',F,1.4,.8,'3 5')
    s+=rule(436)+pair(212,466,p[6],390,N)+rule(513)+pair(212,544,p[7],390,J)+rule(591)+pair(212,622,p[8],390,O)
    return [s,674]
  }
  if(kind==='firecalls'){
    count(8)
    const [a,b]=words(p[1]),[v,w]=words(p[4])
    s+=banner(81,p[0],O)+fork(125,165,N,J)
    s+=pill(106,189,a,N,172)+pill(318,189,b,J,164)+half(235,p[2],p[3])
    s+=down(106,278,347,N)+down(318,278,347,J)+pill(106,317,v,N,176)+pill(318,317,w,J,166)
    s+=merge(348,390)+down(212,396,420,O)+box(44,429,336,67,O,12,.071)+pair(212,455,p[5],320,O)
    s+=down(212,502,552,O)+box(44,557,336,67,N,12,.07)+pair(212,584,p[6],320,N)
    s+=conn('M43 591H31Q10 591 10 567V146Q10 133 25 133H56V121',56,121,-90,O,'6 5')
    s+=rule(647)+pair(212,680,p[7],391,J)
    return [s,733]
  }
  if(kind==='tenures'){
    count(8)
    const [a,b]=words(p[0]),[initial,later]=words(p[1]),[c,d,e]=words(p[2],3)
    s+=t(212,80,p[3],390,13.6,F,591)+t(93,126,a,155,14.15,F,643)+t(332,126,b,159,14.2,F,643)
    s+=path('M92 146H331',F,1.24,.97,'4 4')+dot(92,146,F)+dot(331,146,F)
    s+=t(92,174,initial,160,13.55,I,585)+t(331,174,later,162,13.55,I,585)
    for(let [y,l,col]of[[237,c,N],[359,d,J]]){
      s+=box(18,y-25,149,49,col,12,.083)+t(92,y+5,l,140,14.5,col,678)
      s+=conn('M170 '+y+'H252',252,y,0,col)
    }
    const [u,v,w]=words(p[4],3)
    for(let [y,l,col]of[[237,u,N],[359,v,J],[481,w,O]]){
      s+=box(258,y-25,148,49,col,12,.095)+t(332,y+5,l,138,14.6,col,691)
    }
    s+=t(93,486,e,151,13.7,O,647)+conn('M257 362C212 362 91 371 91 454',91,454,90,O,'4 5')+conn('M170 481H252',252,481,0,O,'4 5')
    const [f,g]=words(p[5])
    s+=path('M332 263V332',F,1.12)+path('M332 386V455',F,1.12)+pill(332,302,f,N,156)+pill(332,424,g,O,156)
    s+=rule(534)+pair(212,566,p[6],390,N)+rule(611)+pair(212,642,p[7],390,O)
    return [s,695]
  }
  if(kind==='claimsmap'){
    count(10)
    const [a,b]=words(p[0])
    s+=t(122,81,a,184,14.1,N,655)+t(324,81,b,175,14.1,J,655)
    s+=path('M22 133V456',G,2)+path('M22 456V565',F,1,.7,'4 4')
    for(let i=0;i<4;i++){
      const y=123+107*i,[v,w]=words(p[1+i*2])
      const c=i===3?O:N,d=i===3?O:J
      s+=ring(22,y+10,5.8,c)+t(43,y,v,172,15.8,c,716,'start')+t(43,y+24,w,166,13.12,F,544,'start')
      s+=conn('M211 '+(y+9)+'h27',238,y+9,0,d)+pair(326,y,p[2+i*2],163,d)
      if(i<3)s+=path('M43 '+(y+65)+'H411',G,1)
    }
    s+=path('M65 508H365',O,1.05,.7,'4 4')+dot(22,565,O)
    s+=box(39,530,373,65,O,10,.066)+pair(225,556,p[9],360,O)
    return [s,623]
  }
  if(kind==='installments'){
    count(9)
    const [a,b]=words(p[1]),fw=words(p[2],4),[l,r]=words(p[3])
    s+=pair(212,77,p[0],392,I)+legend(64,136,a,N,144)+legend(217,136,b,J,176)
    for(let i=0;i<4;i++){
      const y=169+41*i
      s+=t(82,y+3,fw[i],72,13.5,F,604,'end')
      s+=box(101,y-16,70,28,N,6,.13)+box(173,y-16,210,28,J,6,.115)
      s+=t(136,y+3,l,62,14.2,N,694)+t(278,y+3,r,193,14.2,J,694)
    }
    s+=conn('M136 313V344Q136 352 125 352H106V377',106,377,90,N)
    s+=conn('M278 313V344Q278 352 289 352H318V377',318,377,90,J)
    s+=half(407,p[4],p[5])
    s+=down(318,449,507,J,'4 5')+pill(318,483,p[6],J,181)
    s+=down(106,449,507,N)+path('M106 510Q106 538 212 538Q318 538 318 510',F,1.45)+dot(212,538,O)
    s+=pair(212,571,p[7],395,O)+rule(622)+pair(212,655,p[8],394,N)
    return [s,708]
  }
  if(kind==='voteshares'){
    count(8)
    const [a,b]=words(p[0]), [ax,ay]=words(p[1])
    s+=legend(63,76,a,N,146)+legend(234,76,b,J,150)
    s+=t(30,111,ay,359,13.25,F,572,'start')
    const x=n=>55+21*n,y=n=>389-16*n
    for(let i of [0,4,6,8,10,15]){
      s+=path('M55 '+y(i)+'H391',G,.98)+path('M'+x(i)+' 133V389',G,.97,.88,'2 4')
      s+=t(40,y(i)+4,''+i,32,12.8,F,600,'end')+t(x(i),411,''+i,34,12.8,F,585)
    }
    s+=path('M55 133V389H394',F,1.28)
    s+=path('M'+x(1)+' '+y(1)+'L'+x(15)+' '+y(15),J,1.7)
    const q=[[1,1],[2,2],[3,3],[4,4],[6,5],[8,6],[10,7],[15,8]]
    s+=path(q.map(([m,n],i)=>(i?'L':'M')+x(m)+' '+y(n)).join(''),N,1.6,1,'4 4')
    for(const [m,n]of q)s+=circle(x(m),y(m),5.6,J)+ring(x(m),y(n),3.6,N)
    s+=path('M'+x(10)+' '+(y(7)-7)+'V'+(y(10)+7),O,1.9)
    s+=t(x(10)-10,y(10)-6,p[2],113,13.9,J,654,'end')+t(x(10)+13,y(7)+26,p[3],110,13.9,N,654,'start')
    s+=t(212,443,ax,395,13.3,F,562)+t(212,474,p[4],395,13.05,F,546)
    s+=rule(497)+pair(212,530,p[5],395,N)+rule(581)+pair(212,615,p[6],395,J)+rule(667)+pair(212,700,p[7],395,O)
    return [s,754]
  }
  if(kind==='redeem'){
    count(10)
    const [l,m,r]=words(p[0],3),[a,b]=words(p[1]),[c,d]=words(p[2]),[e,f]=words(p[3])
    for(const [i,w,k]of[[0,l,N],[1,m,J],[2,r,O]]){
      const x=42+170*i
      s+=box(x-36,62,72,38,k,9,.081)+t(x,87,w,70,14.3,k,686)+path(i===1?'M212 111V257M212 333V379':'M'+x+' 111V379',k,1.14,.58,'3 5')
    }
    for(const [i,v,w,u,j,k]of[[143,42,212,a,b,N],[219,212,42,c,d,J],[295,42,382,e,f,O]]){
      const mid=(v+w)/2
      s+=t(mid,i-13,u,w===382?307:157,14.25,k,638)+t(mid,i+24,j,w===382?307:157,13.2,F,512)
      s+=conn('M'+v+' '+i+'H'+w,w,i,v<=w?0:180,k)+dot(v,i,k)
    }
    s+=conn('M212 365H382',382,365,0,J,'5 4')+dot(212,365,J)+t(297,351,p[4],155,13.55,J,616)
    s+=rule(400)+pair(212,430,p[5],388,I)+fork(477,516)
    s+=half(546,p[6],p[7])+down(318,579,632,O,'5 4')+pill(318,612,p[8],O,181)
    s+=box(16,648,392,59,O,12,.082)+pair(212,672,p[9],378,O)
    return [s,733]
  }
  if(kind==='testimony'){
    count(11)
    s+=banner(79,p[0],N)+fork(123,167)
    s+=half(192,p[1],p[2])+down(106,237,300,N)+down(318,237,300,J)
    const [a,b]=words(p[3])
    s+=pill(106,273,a,N,178)+pill(318,273,b,J,175)+half(326,p[4],p[5])
    s+=rule(386)+pill(212,391,p[6],F,289)
    s+=half(436,p[7],p[8],N,O)+merge(480,527,N,O)
    s+=pair(212,558,p[9],391,I)+rule(607)+pair(212,643,p[10],390,J)
    return [s,696]
  }
  throw Error('Unrecognized relation '+kind)
}

const studies=register({check,N,J,O,F,I,P,G,words,units,t,path,patch,circle,ring,box,tip,dot,conn,down,rule,pair,pill,legend,half,fork,merge,banner,compose})
export const relations=['claimsmap','installments','voteshares','redeem','testimony','stagger','firecalls','tenures','dualplans','bellman','stationary','shadow','tangents','closest','manybest','cobweb','curvature','branchpoint','attainment','jacobi','scaledinputs','quasiconcave','methods','incentives','simultaneous','revealed','entrygame','fourtests','majorities','nashgain','bids','claims','generations','endow','separator','replicas','unravel','contracts','surpluses','sharedlight','cournot','information','pennies','induct','spending','transfer','shutdown','certain','institutions','cycleproof','afford','rerank','skillband','voteplane','turning','policies','eventgrid','logsize','informed','shortfall','unfreeze','counterflow','firsthit','corners','polity','trades','breakeven','origins','payroll','weightswitch','circuits','crosslag','biascost','cleanshare','rdwork','votegrowth','twoway','horizons','discipline','permits','payline','equalize','learncut','wedge','standardize','idea','spirals','fiscal','backcast','holders','budget','safeasset','variety','startcost','rebase','risks','shiftdemand','neck','posterior','logit','ages','absorb','fuzzy','cubic','sepaired','converge','placebo','sumresponse','recovery','median','attainable','vertical','indexation','sharing','profile','bracket','coalitions','compensate','allowance','modulate','binomial','dominance','cumulative','pyramid','spline','responses','waterfall','scales','ces','contribute','direction','frame','transition','joint','factorial','reweight','turnover','forecast','reserve','latent','minimum','marker','transpose','ceiling','twojumps','inertia','generation','conjunction','penalty','blend','upper','envelope','discount','tails','matrix','slopes','persist','clocks','loci','pareto','adjust','marginal','paired','expand','overlap','means','entry','survey','float','intervals','reservoir','netting','cancel','frontiers','exposure','signed','momentum','combine','bequest','slope','forked','cap','turn','ladder','truncate','rollout','folds','trend','discontinuity','synthesis','compliance','sieve','weave','orbit','bypass','resolve','split','roots','trace','gate','balance','cross',...studies.keys()]
relations.push(...modelKinds.filter(kind=>!relations.includes(kind)))
export function relation(spec,address){
  const {kind,title,parts,lesson,guide}=spec
  check(relations.includes(kind)&&Array.isArray(parts)&&parts.length&&
    parts.every(s=>typeof s==='string'&&s.trim()&&!/[\r\n$<>\\{}\[\]；]/u.test(s)),'Check parts for '+kind)
  check(typeof guide==='string'&&guide.trim().length>=30&&!/[\r\n$<>；\[\]\x60{}]/.test(guide),'Explain the relation '+kind)
  check(typeof address==='string'&&address.trim(),'Missing figure destination')
  if(kind==='sharefit'||spec.model==='d3')return modelFigure(spec,address)
  const [plot,y]=fullPlot(kind,parts,spec)
  check(Number.isFinite(y)&&y>0&&!/NaN|Infinity|undefined/.test(plot),'Check numeric inputs for '+kind)
  const h=y+46
  const description=esc([guide,...parts.map(s=>s.replaceAll('~','，')),lesson].join('。').replaceAll('。。','。'))
  const svg='<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 424 '+h+'" width="848" role="img" aria-label="'+esc(title+'。'+lesson)+'" style="display:block;margin:auto;max-width:100%;height:auto">'+
    '<title>'+esc(title)+'</title><desc>'+description+'</desc>\n'+emblem(kind)+t(43,28,title,373,16.4,N,730,'start')+rule(44)+
    '\n'+plot+'\n<g data-zt="'+esc(address)+'" role="link" tabindex="0" aria-label="打开原树中的推导或证据"><title>打开原树中的推导或证据</title>'+
    box(7,y,410,39,N,7,.088)+t(18,y+25,lesson,361,13.7,N,670,'start')+
    path('M390 '+(y+25)+'l11 -11m-10 0h10v10',N,1.7)+'</g></svg>'
  return {svg,guide,address}
}

// Owner: Xingtong Chen
// Small, theme-aware inline SVG figures for ZT's built-in chart frame.
import {check} from './archive.mjs'
import {relations,relation} from './relations.mjs'

const xml=s=>String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;')
const v=c=>'var(--zt-'+c+')'
const ink='ink', soft='ink-soft', blue='model', green='topic', red='accent', line='line'
const palette=[blue,green,red,'series-5', 'series-4']
const units=s=>Array.from(s,c=>/[il .,:1Ⅰ]/.test(c)?.44:/[A-ZMW%]/.test(c)?.86:c.charCodeAt(0)<128?.65:1.02).reduce((a,b)=>a+b,0)
function label(x,y,s,width,size=14,color=ink,weight=500,anchor='middle') {
  check(typeof s==='string' && s.trim() && !/[\n$\[\]{}<>\\；]/u.test(s),'Plain SVG label required '+s)
  const px=Math.min(size,Math.floor(10*width/units(s))/10)
  check(px>=11.6,'Shorten label '+s+' to fit '+width)
  return '<text x="'+x+'" y="'+y+'" text-anchor="'+anchor+'" style="fill:'+v(color)+';font-size:'+px+'px;font-weight:'+weight+'" data-w="'+width+'">'+xml(s)+'</text>'
}
function rect(x,y,w,h,c,r=7) {
  return '<rect x="'+x+'" y="'+y+'" width="'+w+'" height="'+h+'" rx="'+r+'" fill="'+v(c)+'"/>'
}
function path(d,c=soft,stroke=1.5,dash=''){
  return '<path d="'+d+'" fill="none" stroke="'+v(c)+'" stroke-width="'+stroke+'" stroke-linejoin="round" stroke-linecap="round"'+(dash?' stroke-dasharray="'+dash+'"':'')+'/>'
}
function arrow(x,y,c=soft,right=true){
  return path('M'+(x+(right?-5:5))+' '+(y-4)+'L'+x+' '+y+'l'+(right?-5:5)+' 4',c,1.7)
}
function node(x,y,w,item,c) {
  const [a,b,...tail]=item.split('~')
  check(a && b && !tail.length,'Use name~what changes for '+item)
  const mid=x+w/2
  return rect(x,y,w,57,c+'-soft')+label(mid,y+23,a,w-12,14.5,c,680)+label(mid,y+44,b,w-12,13,ink)
}
const cells=(s,n=3)=>{
  const a=s.split('|')
  check(a.length===n,'Check columns '+s)
  return a
}
function build(kind,parts) {
  const n=parts.length
  let out=''
  if(kind==='plot'){
    check(n>=3 && n<=5,'Supply x and y axes and 1 to 3 series')
    function axis(spec){
      const [name,l,h,m,...more]=spec.split('|')
      const lo=Number(l),hi=Number(h),steps=Number(m)
      check(name && l?.trim() && h?.trim() && !more.length && Number.isFinite(hi-lo) && hi>lo &&
        Number.isInteger(steps) && steps>=2 && steps<=6,'Use axis name|low|high|interval count')
      const ticks=Array.from({length:steps+1},(_,j)=>String(+((lo+(hi-lo)*j/steps).toFixed(2))))
      check(new Set(ticks).size===ticks.length,'Rescale the axis units for legible ticks')
      return {name,lo,hi,steps,ticks}
    }
    const x=axis(parts[0]),y=axis(parts[1])
    const X=v=>+(55+334*(v-x.lo)/(x.hi-x.lo)).toFixed(2)
    const Y=v=>+(223-158*(v-y.lo)/(y.hi-y.lo)).toFixed(2)
    out+=label(8,48,y.name,400,13,ink,600,'start')+label(399,268,x.name,375,13,ink,610,'end')
    x.ticks.forEach((t,j)=>{
      const p=55+334*j/x.steps
      out+=path('M'+p+' 65V223',line,0.9,'3 4')+label(p,242,t,Math.min(56,315/x.steps),12.5,soft,500)
    })
    y.ticks.forEach((t,j)=>{
      const p=223-158*j/y.steps
      out+=path('M55 '+p+'H389',line,0.9,'3 4')+label(46,p+4,t,43,12.5,soft,500,'end')
    })
    out+=path('M55 65V223H389',soft,1.3)
    for(const [i,series] of parts.slice(2).entries()){
      const [name,spec,mode='line',...rest]=series.split('|')
      check(!rest.length && spec?.trim() && ['line','dots','both'].includes(mode),'Use name|x,y x,y|line, dots or both')
      const pairs=spec.trim().split(/\s+/).map(point=>{
        const [a,b,...tail]=point.split(',')
        check(!tail.length && a?.trim() && b?.trim() && +a>=x.lo && +a<=x.hi && +b>=y.lo && +b<=y.hi,
          'Point outside axes or malformed '+point)
        return [X(+a),Y(+b)]
      })
      check(mode==='dots'||pairs.length>1,'A line requires at least two points')
      const c=palette[i],dash=['','7 4','3 3'][i],base=288+i*22
      const dot=(a,b)=>i===1 ? rect(a-3.8,b-3.8,7.6,7.6,c,0) : i===2 ?
        '<path d="M'+a+' '+(b-5)+'l5 9h-10Z" fill="'+v(c)+'"/>' :
        '<circle cx="'+a+'" cy="'+b+'" r="4" fill="'+v(c)+'"/>'
      if(mode!=='dots')out+=path('M'+pairs.map(p=>p.join(' ')).join('L'),c,2.4,dash)+path('M11 '+base+'H42',c,2.4,dash)
      if(mode!=='line')out+=pairs.map(p=>dot(...p)).join('')+dot(26,base)
      out+=label(53,base+4,name,357,13.2,c,600,'start')
    }
    return [out,284+22*(n-2)]
  }
  if(['flow','loop'].includes(kind)){
    check(n===(kind==='flow'?3:4),'Use three nodes, plus a return label for loop')
    for(let i=0;i<3;i++){
      const x=6+144*i
      out+=node(x,43,124,parts[i],palette[i])
      if(i<2) out+=path('M'+(x+127)+' 71h13')+arrow(x+140,71)
    }
    if(kind==='flow') return [out,114]
    out+=path('M356 103v23H68v-20',blue,1.4)+path('M64 111l4 -6 4 6',blue)
    out+=rect(92,114,240,24,'paper')+label(212,131,parts[3],231,13,blue,600)
    return [out,147]
  }
  if(['fork','join'].includes(kind)){
    check(n===3,'Supply the common element first, then the two alternatives')
    const fork=kind==='fork'
    out+=node(fork?6:242,73,176,parts[0],blue)
    for(let i=0;i<2;i++){
      const y=70+i*64,c=i?red:green
      out+=node(fork?242:6,y-28,176,parts[i+1],c)
      out+=fork?path('M185 101H205Q211 101 211 '+(i?107:95)+'V'+(i?128:76)+'Q211 '+y+' 217 '+y+'H237',c)+arrow(237,y,c)
        :path('M185 '+y+'H207Q213 '+y+' 213 '+(i?128:76)+'V'+(i?107:95)+'Q213 101 219 101H237',c)+arrow(237,101,c)
    }
    return [out,175]
  }
  if(kind==='pair'){
    check(n===4,'Supply two paths, left to right')
    for(let i=0;i<2;i++){
      const y=42+i*66,c=i?red:blue
      out+=node(6,y,183,parts[2*i],c)+path('M195 '+(y+28)+'h33',c)+arrow(228,y+28,c)+node(235,y,183,parts[2*i+1],c)
    }
    return [out,178]
  }
  if(kind==='diamond'){
    check(n===6,'Supply a start, two intermediaries, an end, and two pairs of edge labels')
    out+=node(6,77,96,parts[0],blue)+node(322,77,96,parts[3],blue)
    for(let i=0;i<2;i++){
      const [a,b]=cells(parts[4+i],2),y=70+i*72,c=i?red:green
      out+=node(150,y-28,124,parts[1+i],c)
      out+=path('M104 '+(i?116:96)+'Q125 '+(i?116:96)+' 125 '+y+'H146',c)+arrow(146,y,c)
      out+=path('M278 '+y+'H299Q299 '+(i?116:96)+' 319 '+(i?116:96),c)+arrow(319,i?116:96,c)
      out+=label(125,y+(i?18:-9),a,44,13,c,680)+label(299,y+(i?18:-9),b,44,13,c,680)
    }
    return [out,184]
  }
  if(kind==='lorenz'){
    check(n===2,'Supply two income lists, one unit per individual')
    const groups=parts.map(p=>{
      const [name,...a]=p.split('|')
      const values=a.map(Number).sort((a,b)=>a-b), total=values.reduce((a,b)=>a+b,0)
      check(values.length>=2 && values.length<=8 && a.every(x=>x.trim()&&+x>=0) && total>0 && Number.isFinite(total),'Use 2–8 nonnegative incomes, positive total')
      return {name,values,total}
    })
    out+=path('M51 53V215H394',soft,1.3)+path('M51 53H394V215',line,1,'3 4')
    out+=path('M51 215L394 53',soft,1.2,'4 4')
    out+=label(18,45,'累计收入份额',120,13,ink,600,'start')+label(46,68,'100%',40,12,soft,550,'end')
    out+=label(46,218,'0',36,13,soft,550,'end')+label(395,235,'由穷到富的累计人数占比',161,13,ink,600,'end')
    out+=label(51,235,'灰色斜线代表均分',148,13,soft,500,'start')
    for(const [i,{name,values,total}] of groups.entries()){
      let d='M51 215',sum=0,dots=''
      const c=i?red:blue
      for(const [j,a] of values.entries()){
        sum+=a
        const x=+(51+343*(j+1)/values.length).toFixed(2),y=+(215-162*sum/total).toFixed(2)
        d+='L'+x+' '+y
        if(j!==values.length-1)dots+=i?rect(x-3.6,y-3.6,7.2,7.2,c,0):'<circle cx="'+x+'" cy="'+y+'" r="4" fill="'+v(c)+'"/>'
      }
      out+=path(d,c,2.4,i?'7 3':'')+dots
      out+=label(9,258+21*i,(i?'■ ':'● ')+name+'  '+values.join('、'),402,13.5,c,620,'start')
    }
    return [out,291]
  }
  if(kind==='grid'){
    check(n>=3 && n<=6,'Supply a header and two to five rows')
    for(const [i,row] of parts.entries()){
      const y=37+32*i
      const headers=cells(row)
      if(!i || i%2===0) out+=rect(6,y,412,32,!i?'model-soft':'paper',4)
      if(i) out+=path('M9 '+y+'h406',line,0.8)
      for(let j=0;j<3;j++)out+=label([76,213,350][j],y+21,headers[j],129,13.5,!i?blue:j===2?green:ink,!i||j===2?660:480)
    }
    return [out,47+32*n]
  }
  if(kind==='bars'){
    check(n>=2 && n<=5,'Supply two to five values in the same unit')
    const records=parts.map(s=>cells(s))
    const mx=Math.max(...records.map(r=>Number(r[1])))
    check(mx>0 && records.every(r=>+r[1]>=0),'Use nonnegative levels with a meaningful zero')
    out+=path('M130 39v'+(32*n),line,1)
    for(const [i,[a,b,c]] of records.entries()){
      const y=55+32*i,col=palette[i]
      out+=label(121,y+5,a,114,13.5,ink,540,'end')+rect(131,y-6,+(199*Number(b)/mx).toFixed(2),13,col,3)+label(418,y+5,c,82,13.5,col,690,'end')
    }
    return [out,48+32*n]
  }
  if(kind==='range'){
    check(n===5,'Supply three regions, then two cutoffs')
    for(let i=0;i<3;i++){
      const [a,b]=cells(parts[i],2),x=76+136*i,c=[red,blue,green][i]
      out+=label(x,58,a,130,14,c,670)+label(x,79,b,129,13,ink)+rect(x-67,92,134,5,c,1)
    }
    for(let i=0;i<2;i++){
      const x=144+136*i
      out+=path('M'+x+' 86v18',ink)+label(x,124,parts[3+i],131,13,ink,630)
    }
    return [out,138]
  }
  if(kind==='peak'||kind==='jump'){
    check(n===5,'Supply y, x, left, right and center labels')
    const [yAxis,xAxis,left,right,center]=parts
    const dot=(x,y,c)=>'<circle cx="'+x+'" cy="'+y+'" r="4" fill="'+v(c)+'"/>'
    out+=path('M25 62V181H409',soft,1.2)+arrow(409,181)+path('M21 67L25 62l4 5')
    out+=label(16,49,yAxis,142,13.5,ink,620,'start')+label(409,201,xAxis,132,13,ink,600,'end')
    if(kind==='peak'){
      out+=path('M44 162Q128 73 212 73',blue,2.8)+path('M212 73Q296 73 380 162',green,2.8)
      out+=path('M212 79V181',soft,1.2,'3 4')+dot(212,73,red)
      out+=label(212,60,center,148,13.5,red,670)
      out+=label(118,155,left,134,13.5,blue,620)+label(306,155,right,134,13.5,green,620)
    }else{
      out+=path('M43 163L212 134',blue,2.8)+path('M212 83L389 52',green,2.8)
      out+=path('M212 134V181',soft,1.2,'3 4')+path('M212 83V134',red,2,'4 3')
      out+=dot(212,134,blue)+dot(212,83,green)
      out+=label(197,120,left,151,13.5,blue,620,'end')+label(227,101,right,174,13.5,green,620,'start')
      out+=label(212,201,center,119,13.5,red,690)
    }
    return [out,217]
  }
  if(kind==='paths'){
    check(n===4,'Supply two endpoints of the observed path and the alternative, with two time labels')
    const [a,b,c,d]=parts
    out+=path('M44 76H292',line,1,'3 4')+path('M52 76L282 56',blue,2.8)+path('M52 76L282 149',red,2.4,'6 5')
    out+=path('M292 56h6v93h-6',green,1.9)
    out+=label(9,61,a,148,13,ink,600,'start')+label(285,45,b,245,13.5,blue,640,'end')+label(285,169,c,245,13.5,red,640,'end')+label(360,108,d,112,14,green,700)
    return [out,182]
  }
  throw Error('Unknown diagram kind '+kind)
}

export function diagram(key,body,spec){
  const {kind,title,parts,lesson,target,guide}=spec
  check(typeof guide==='string' && guide.trim().length>=30 && !/[\r\n$<>；\[\]\x60{}]/.test(guide),'Add a short plain-language explanation '+key)
  const address=key+'/'+target
  check(typeof target==='string' && /^[0-9a-zA-Z]+(?:\|[0-9a-zA-Z]+)*$/u.test(target) && body.includes('[['+address+']]'),'Link the visual to a section discussed in the text '+address)
  if(relations.includes(kind)){
    const fig=relation(spec,address)
    if(fig.native)for(const [,hit]of fig.native.matchAll(/data-zt="([^"]+)"/g))
      check(hit.startsWith(key+'/')&&body.includes('[['+hit+']]'),'Discuss each Model evidence target '+hit)
    return fig
  }
  const [plot,y]=build(kind,parts)
  const h=y+39
  // The native reader first lays out an 860px print and then scales it to the Card.
  // Keep all coordinates on the 424-unit grid and occupy the print before that scaling.
  const svg='<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 424 '+h+'" width="848" role="img" aria-label="'+xml(title+'。'+lesson)+'" style="display:block;margin:auto;max-width:100%;height:auto">'+
    '<title>'+xml(title)+'</title><desc>'+xml(guide)+'</desc>\n'+rect(6,7,4,18,blue,2)+label(19,22,title,393,15,blue,680,'start')+
    '\n'+plot+'\n<g data-zt="'+xml(address)+'" role="link" aria-label="查看对应的文献卡"><title>打开文献中的对应步骤</title>'+
    rect(6,y,412,34,'model-soft')+label(18,y+22,lesson,367,13.5,blue,640,'start')+
    path('M393 '+(y+22)+'l10 -10m-9 0h9v9',blue,1.7)+'</g></svg>'
  return {svg,guide,address}
}

export function illustrate(key,body,spec){
  check(!body.includes('\x60\x60\x60chart') && !body.includes('<svg'),'There is already a figure in '+key)
  const mark='\n\n{{figure}}\n\n'
  const custom=body.includes(mark)
  const count=body.match(/\{\s*\{?\s*figure\b/gi)?.length||0
  check(!count||custom&&count===1,'Use one {{figure}} marker on a line with a blank line on either side')
  const at=custom?body.indexOf(mark):body.indexOf('\n\n## ')
  check(at>0,'Need an opening and a first subsection in '+key)
  const {svg,guide,native=svg}=diagram(key,body,spec)
  const fence='\x60\x60\x60'
  return body.slice(0,at)+'\n\n'+guide+'\n\n'+fence+'chart\n'+native+'\n'+fence+body.slice(at+(custom?mark.length-2:0))
}


// Owner: Xingtong Chen
// Only data coordinates enter the d3 scales. No geometric displacement of
// point estimates, paired endpoints or zero baselines to make labels fit.
import {scaleBand} from './model-kit.mjs'
import {kit,L,B,R,px,txt,mid,hs,ws,color,colorOf,tone,ink,muted,navy,rule,paper,mix,focus,
        join,group,edges,dot,rect,hair,bind,line,scaleLinear,setState} from './study-layout.mjs'
const fmt=(v,digits)=>String(digits==null?Math.abs(v)<1e-11?0:+v.toPrecision(6):v.toFixed(digits)).replace(/^-/,'−')
const tab=t=>Array.isArray(t)?[t[0],String(t[1])]:[t,fmt(t)]
const dashName=s=>s==='dash'?'7 5':s==='guide'?'3 4':null
const domain=a=>a.slice(1,3)
function axisCfg(a,count=5){
 return {label:a[0],ticks:a[3]?.map(tab)||count}
}
async function scale(a,dim){
 const s=scaleLinear().domain(domain(a)),cfg=axisCfg(a)
 const q=await kit.prepareAxis(dim,cfg,s)
 // Allow for the Model skin's 11.5px ticks and the two extreme labels.
 const w=Math.ceil(q.w*1.13),h=Math.ceil(q.h*1.13)
 const length=dim==='x'?Math.max(0,...q.ticks.slice(1).map(({L,v},i)=>{
  const t=q.ticks[i],gap=(L.w+t.L.w)*.56+8
  return gap*(a[2]-a[1])/(v-t.v)
 })):0
 return {q,s,cfg,w,h,length,top:h/2}
}
async function draw(q,box,dim){
 const x=dim==='x'
 q.s.range(x?[box.left,box.left+box.pw]:[box.top+box.ph,box.top])
 const lab=await txt(q.cfg.label,x?box.pw:box.ph,12.8)
 const distance=(x?q.h:q.w)+17
 const {grid,axis}=kit.drawAxis(q.q,q.s,box,lab,distance)
 return {grid,axis,depth:distance+lab.h,fn:q.s}
}

async function legend(items,y,width=B,left=L){
 const rows=[]
 let cur=[],used=0
 for(const [s,c,style]of items){
  if(!s)continue
  const t=await txt(s,width-44,13.5,color(c),true)
  const w=t.w+35
  if(cur.length&&used+w>width){rows.push(cur);cur=[];used=0}
  cur.push({x:left+used,t,c,style})
  used+=w+21
 }
 if(cur.length)rows.push(cur)
 let body=''
 for(const row of rows){
  const h=hs(row.map(d=>d.t))
  const cy=px(y+h/2)
  body+=join(row,({x,t,c,style})=>{
   const m=style==='bar'?rect(x+3,cy-4,21,8,color(c),'none',1.8):
    style==='dot'?dot(x+11,cy,4.5,color(c),color(c)):
    edges([['M'+px(x+2)+' '+cy+'h25',tone(c),style==='guide'?1.4:2.6,dashName(style),false]])
   return m+mid(t,x+34,cy,'start')
  })
  y+=h+9
 }
 return {body,y}
}
function along(s,x1,y1,x2,y2,w=1.4,dash=''){
 return edges([['M'+px(x1)+' '+px(y1)+'L'+px(x2)+' '+px(y2),tone(s),w,dash,false]])
}
function paired([u,v],a,b,x,y){
 const x0=x(u.value),x1=x(v.value)
 const small=Math.abs(x0-x1)<12
 const al=small?7:5
 return along('gray',x0,y,x1,y,2)+dot(x0,y,al,a,small?paper:a,2)+dot(x1,y,small?3.4:5,b,b)+
    mid(u.text,x0,y-18)+mid(v.text,x1,y+18)
}
export async function amounts(p,y){
 const forest=p.type==='forest',pair=p.mode==='dumbbell',n=p.series?.length||1
 const key=forest?[]:p.series.map((s,i)=>[s,colorOf(p,i),pair?'dot':'bar'])
 const startRow=y
 const grades=await scale(p.x,'x')
 const valueText=v=>fmt(v,p.digits)+(p.suffix??'')
 const rows=[]
 for(const [s,...values]of p.rows){
  const label=await txt(s,152,14,ink,true)
  const readings=[]
  if(forest){
   const [est,lo,hi,c]=values
   const note=lo==null?'':'  ['+fmt(lo,p.digits)+', '+fmt(hi,p.digits)+']'
   const text=await txt(valueText(est)+note,175,13,color(c),true)
   readings.push({text,est,lo,hi,c})
  }else for(const [i,value]of values.entries()){
   const text=await txt(valueText(value),99,13.5,color(colorOf(p,i)),true)
   readings.push({text,value})
  }
  const h=Math.max(label.h+18,pair?75:forest?56:n*23+17,hs(readings.map(r=>r.text))+19)
  rows.push({label,readings,cy:px(y+h/2),h,y})
  y+=h
 }
 const category=await txt(p.category||'比较对象',146,13,muted,true)
 const stub=Math.max(category.w,ws(rows.map(d=>d.label)),68)
 y=startRow
 const legendBox=await legend(key,y,B-stub-26,L+stub+26)
 const titleLine=category.draw(L+1,y,'start',' data-axis="y"')
 const start=Math.max(legendBox.y+6,y+category.h+14)
 const rowHeight=hs(rows)
 y=start+rowHeight*rows.length
 const band=scaleBand().domain(rows.map((_,i)=>i)).range([start,y])
 rows.forEach((r,i)=>{r.y=band(i);r.cy=px(r.y+band.bandwidth()/2)})
 const widthOf=fn=>ws(rows.flatMap(r=>r.readings.filter(fn).map(d=>d.text)))
 const any=widthOf(()=>true)
 const before=pair?any/2:forest?0:widthOf(d=>d.value<0)
 const after=pair?any/2:forest?any+6:widthOf(d=>d.value>=0)
 const left=L+stub+before+(before?32:20)
 const right=R-Math.max(after+14,grades.w/2+1)
 const box={top:start,left,pw:right-left,ph:y-start}
 const axis=await draw(grades,box,'x'),x=axis.fn
 const categoryAt=left-(before?before+12:0)
 const yAxis=await kit.prepareAxis('y',{label:p.category||'比较对象',grid:false,ticks:rows.map((r,i)=>[i,p.rows[i][0]])},band)
 for(const [i,t] of yAxis.ticks.entries()){
  const a=rows[i].label
  t.L={h:a.h,draw:(_,ty)=>group(a.draw(L+1-categoryAt,ty),focus(p,i))}
 }
 const yTitle=kit.drawAxis(yAxis,band,{...box,left:categoryAt},null,0,{arrow:false})
 let under=axis.grid+yTitle.axis
 if(!pair){
  const base=x(p.reference??0)
  under+=along('gray',base,start,base,y,1.2,forest?'4 4':'')
 }
 const marks=join(rows,({label,readings,cy,y},i)=>{
  let body=''
  if(pair)return body+paired(readings,color(colorOf(p,0)),color(colorOf(p,1)),x,cy)
  if(forest){
   const [{est,lo,hi,c,text}]=readings
   if(lo!=null)body+=along(c,x(lo),cy,x(hi),cy,2.4)+[lo,hi].map(v=>along(c,x(v),cy-5,x(v),cy+5)).join('')
   return body+dot(px(x(est)),cy,5,paper,color(c),1)+mid(text,R-1,cy,'end')
  }
  return body+join(readings,({value,text},j)=>{
   const a=px(x(0)),b=px(x(value)),ty=px(cy+23*(j-(n-1)/2))
   const bar=rect(Math.min(a,b),ty-6,px(Math.abs(b-a)),12,color(colorOf(p,j)),'none',1.7)
   return bar+mid(text,b+(value<0?-7:7),ty,value<0?'end':'start')
  })
 },(_,i)=>focus(p,i))
 return {body:titleLine+legendBox.body+under+marks+axis.axis,y:y+axis.depth}
}

// A selected abscissa is not necessarily an observed point. Only show
// numeric readouts from an actual formula or a unique supplied vertex.
function atX(data,x){
 if(typeof data==='function')return data(x)
 const values=[...new Set(data.filter(([v])=>Math.abs(v-x)<1e-9).map(d=>d[1]))]
 return values.length===1?values[0]:NaN
}

// Clip each segment in original units. A value outside the plotting window
// must not generate a flat portion against either edge or an enormous SVG.
function clipSegment([a,b],[c,d],x,y){
 let lo=0,hi=1
 for(const [p,q]of [[a-c,a-x[1]],[c-a,x[2]-a],[b-d,b-y[1]],[d-b,y[2]-b]]){
  if(!p&&q<0)return null
  if(p<0)lo=Math.max(lo,q/p)
  if(p>0)hi=Math.min(hi,q/p)
  if(lo>hi)return null
 }
 const at=t=>[a+t*(c-a),b+t*(d-b)]
 return [at(lo),at(hi)]
}
export function segments(points,x,y){
 const out=[]
 for(let k=1;k<points.length;k++){
  const u=points[k-1],v=points[k]
  if(!u.every(Number.isFinite)||!v.every(Number.isFinite))continue
  const segment=clipSegment(u,v,x,y)
  if(!segment)continue
  const [a,b]=segment,z=out.at(-1)
  if(!z)out.push(a)
  else if(Math.abs(a[0]-z[0])+Math.abs(a[1]-z[1])>1e-8)out.push(null,a)
  out.push(b)
 }
 return out
}
function lineData(p,x,y){
 const X=new Set(Array.from({length:321},(_,i)=>p.x[1]+(p.x[2]-p.x[1])*(i/320)))
 for(const [a] of [...(p.points||[]),...(p.vertical||[])])X.add(a)
 for(const [,a] of p.states||[])X.add(a)
 const domain=[...X].sort((a,b)=>a-b)
 return p.lines.map(([name,data,c,style])=>{
  const source=typeof data==='function'?domain.map(u=>[u,data(u)]):data
  const path=segments(source,p.x,p.y).map(q=>q&&[x(q[0]),y(q[1])])
  return {name,data,path,c,style}
 })
}

async function readings(p,box,x,y,series,side){
 if(!p.states)return {body:'',y:0}
 const {left,top,width:w}=side,records=[]
 const tight=w<300
 const dataWidth=tight?w-27:Math.round(w*.43)
 const numberWidth=69
 const close=v=>Math.abs(v)<1e-10?'0':fmt(+v.toPrecision(4))
 for(const [name,at,note]of p.states){
  const marks=[]
  const title=await txt(name,dataWidth,15,navy,true)
  const reads=[]
  let dy=title.h+13
  for(const r of series){
   const value=atX(r.data,at)
   if(!Number.isFinite(value))continue
   if(value<=p.y[2]+1e-8&&value>=p.y[1]-1e-8)marks.push({cy:px(y(value)),c:color(r.c)})
   const val=await txt(close(value),numberWidth,14,color(r.c),true)
   const desc=await txt(r.name,dataWidth-val.w-12,13,color(r.c))
   const ty=Math.max(desc.h,val.h)
   reads.push({desc,val,y:dy+ty/2})
   dy+=ty+10
  }
  const sep=reads.length&&tight?dy+2:0
  const offset=tight?(sep||dy)+7:0
  const summary=await txt(note,tight?dataWidth:w-dataWidth-53,14)
  const h=Math.max(dy+15,offset+summary.h+24)
  records.push({title,at,summary,offset,sep,reads,marks,h})
 }
 const height=Math.ceil(Math.max(hs(records),side.height||0))
 const body=records.map(({title,at,summary,offset,sep,reads,marks,h},i)=>{
  const leftText=left+13,cy=top+14+(height-h)/2
  const tx=px(x(at))
  let s=along('blue',tx,box.top,tx,box.top+box.ph,1.2,'4 3')
  const same=marks.filter((a,i)=>marks.findIndex(b=>Math.abs(a.cy-b.cy)<.5)===i)
  s+=join(same,o=>dot(tx,o.cy,6,o.c,paper,1.3)+dot(tx,o.cy,3.5,o.c,o.c,0))
  s+=rect(left,top,w,height,paper,rule,8,1.1)
  s+=title.draw(leftText,cy)
  s+=join(reads,row=>mid(row.desc,leftText,cy+row.y,'start')+mid(row.val,leftText+dataWidth,cy+row.y,'end'))
  if(sep)s+=hair(leftText,cy+sep,dataWidth)
  if(tight)s+=summary.draw(leftText,cy+offset)
  else s+=along('gray',leftText+dataWidth+12,top+15,leftText+dataWidth+12,top+height-15,.7)+
     mid(summary,leftText+dataWidth+26,top+height/2,'start')
  return setState(s,i)
 }).join('')
 return {body,y:top+height}
}
// Place point annotations in empty space. Reject collisions with another
// point or label and charge for erasing line segments inside each candidate.
async function pointLabels(p,x,y,box,series){
 const points=[]
 const {left,top,pw,ph}=box
 for(const [a,b,name,c]of p.points||[]){
  const label=await txt(name,Math.min(150,pw*.42),13,color(c),true)
  points.push({x:px(x(a)),y:px(y(b)),label,c:color(c)})
 }
 const blocks=[]
 const paths=series.flatMap(d=>{
  const samples=[]
  for(const [i,a]of d.path.entries()){
   if(!a)continue
   const prev=d.path[i-1]||a
   const n=Math.max(1,Math.ceil(Math.hypot(a[0]-prev[0],a[1]-prev[1])/3))
   for(let k=1;k<=n;k++)samples.push([prev[0]+k/n*(a[0]-prev[0]),prev[1]+k/n*(a[1]-prev[1])])
  }
  return samples
 })
 for(const point of points){
  const {x:cx,y:cy,label}=point
  if(!label.w)continue
  const w=label.w+8,h=label.h+4
  let best=Infinity,where
  for(const gap of [9,18,30,46,68]){
   for(const [dx,dy] of [[0,-1],[0,1],[1,0],[-1,0],[1,-1],[-1,-1],[1,1],[-1,1]]){
    const ax=Math.min(left+pw-w/2-3,Math.max(left+w/2+3,cx+dx*(w/2+gap)))
    const ay=Math.min(top+ph-h/2-3,Math.max(top+h/2+2,cy+dy*(h/2+gap)))
    const inside=(u,v,r)=>Math.abs(ax-u)<w/2+r&&Math.abs(ay-v)<h/2+r
    if(points.some(o=>inside(o.x,o.y,8)))continue
    if(blocks.some(b=>Math.abs(ax-b.ax)<(w+b.w)/2+3&&Math.abs(ay-b.ay)<(h+b.h)/2+3))continue
    const cost=Math.hypot(ax-cx,ay-cy)+paths.filter(([u,v])=>inside(u,v,1)).length*4
    if(cost<best){best=cost;where={ax,ay,w,h,cx,cy,label,gap}}
   }
  }
  if(!where)throw Error('Crowded annotation in '+p.title)
  blocks.push(where)
 }
 return join(blocks,({ax,ay,w,h,cx,cy,label,gap})=>
  (gap>15?along('gray',cx,cy,ax,ay,1):'')+rect(px(ax-w/2),px(ay-h/2),px(w),px(h),paper,'none',3)+mid(label,ax,ay)
 )+join(points,d=>dot(d.x,d.y,4.5,paper,d.c,1.6))
}

export async function plot(p,top){
 const items=p.lines.map(([s,,c,d])=>[s,c,d])
 const {vertical=[],horizontal=[],bands=[]}=p
 for(const [,s,c]of [...vertical,...horizontal])if(s)items.push([s,c,'guide'])
 const leg=await legend(items,top)
 const X=await scale(p.x,'x'),Y=await scale(p.y,'y')
 const left=Math.max(L+Y.w+36,L+X.w/2+4)
 const gap=Math.max(10,X.w/2+2)
 const full=R-gap-left
 const separate=p.states&&(X.length>full-239||p.lines.length>3||p.points?.length>4)
 const short=p.states&&!separate
 const pw=short?full-228:full
 const ph=short?241:257
 const box={top:Math.ceil(leg.y+Y.top+7),left,pw,ph}
 const hx=await draw(X,box,'x'),hy=await draw(Y,box,'y')
 const x=hx.fn,y=hy.fn
 const bottom=box.top+ph+hx.depth
 const side=short?
  {left:R-207,top:leg.y+2,width:207,height:bottom-leg.y-1}:
  {left:L,top:bottom+15,width:B}
 const series=lineData(p,x,y)
 const Lpath=line().defined(d=>d!=null).digits(2)
 const curves=bind('path',series,s=>s.attr('d',d=>Lpath(d.path)).attr('stroke',d=>color(d.c))
    .attr('fill','none').attr('stroke-width',2.4).attr('stroke-linejoin','round')
    .attr('stroke-linecap','round').attr('stroke-dasharray',d=>dashName(d.style)))
 const fills=join(bands,([a,b,c])=>rect(px(x(a)),box.top,px(x(b)-x(a)),ph,mix(color(c),12),'none',0))
 const rules=join(vertical,([a,,c])=>along(c,x(a),box.top,x(a),box.top+ph,1.35,'3 4'))+
    join(horizontal,([b,,c])=>along(c,left,y(b),left+pw,y(b),1.35,'3 4'))
 const active=await readings(p,box,x,y,series,side)
 const notes=await pointLabels(p,x,y,box,series)
 return {body:leg.body+fills+hx.grid+hy.grid+hx.axis+hy.axis+rules+curves+active.body+notes,
  y:Math.max(bottom,active.y)}
}

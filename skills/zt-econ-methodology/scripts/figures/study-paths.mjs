// Owner: Xingtong Chen
// Positions follow dependencies, measured labels and row identity.
import {L,B,R,px,txt,mid,hs,ws,color,colorOf,tone,ink,muted,rule,paper,mix,focus,
        join,group,edges,dot,rect,hair} from './study-layout.mjs'

export async function compare(p,y){
 const n=p.columns.length,gap=9
 const headings=await Promise.all(p.rows.map(r=>txt(r[0],125,14,ink,true)))
 const stub=Math.max(72,Math.min(130,ws(headings)+12))
 const col=(B-stub)/n,x=i=>L+stub+i*col
 const titles=await Promise.all(p.columns.map((s,i)=>txt(s,col-gap-18,15,color(colorOf(p,i)),true)))
 const top=y,height=hs(titles)+19
 y+=height+2
 const values=[]
 for(const [i,row] of p.rows.entries()){
  const desc=await Promise.all(row.slice(1).map(s=>txt(s,col-gap-20,14)))
  const h=Math.max(56,hs(desc)*1.04+27,headings[i].h+27)
  values.push({label:headings[i],desc,y,h})
  y+=h
 }
 const columns=join(titles,(title,i)=>{
  const c=color(colorOf(p,i)),a=x(i)+gap/2
  return rect(a,top,col-gap,y-top,mix(c,4.2),'none',6)+
    hair(a,top,col-gap,c)+mid(title,x(i)+col/2,top+height/2)+
    hair(a,top+height,col-gap,mix(c,47))
 })
 const rows=join(values,({label,desc,y,h},i)=>{
  const cy=y+h/2
  return (i?hair(L,y,B):'')+mid(label,L+1,cy,'start')+
   desc.map((d,j)=>mid(d,x(j)+gap/2+10,cy,'start')).join('')
 },(_,i)=>focus(p,i))
 return {body:columns+rows,y}
}

export async function timeline(p,y){
 const rows=[]
 const when=await Promise.all(p.events.map(d=>txt(d[0],133,14,color(d[3]),true)))
 const lane=px(L+Math.max(ws(when),65)+22),tx=lane+25,width=R-tx
 for(const [i,[,name,note,c]]of p.events.entries()){
  const title=await txt(name,width,16,ink,true),desc=await txt(note,width,14,muted)
  const top=y+8,cy=top+Math.max(when[i].h,title.h)/2
  rows.push({label:when[i],title,desc,cy,y,c:color(c)})
  y=Math.max(y+72,cy+title.h/2+desc.h+27)
 }
 const spine=edges(rows.slice(1).map(({cy},i)=>
  ['M'+lane+' '+(rows[i].cy+9)+'V'+(cy-11),'ink',1.2]))
 const events=join(rows,({label,title,desc,cy,y,c},i)=>
   (i?hair(tx,y-2,width):'')+dot(lane,cy,6,c,paper,2)+dot(lane,cy,2.3,c,c,0)+
   mid(label,lane-20,cy,'end')+mid(title,tx,cy,'start')+desc.draw(tx,cy+title.h/2+7)
 ,(_,i)=>focus(p,i))
 return {body:spine+events,y:y-9}
}

// Align the equations in a column when possible. Long identities take a
// full-width line above their justification; never compress the math alone.
export async function proof(p,y){
 const rows=[]
 const forms=[]
 for(const [s,,c] of p.steps)forms.push(await txt(s,B-67,17,color(c),false,{mathScale:1.13}))
 const stack=ws(forms)>281
 const lane=L+15,left=lane+28
 const right=stack?left:left+Math.max(ws(forms)+30,224)
 for(const [i,[,s,c]] of p.steps.entries()){
  const math=forms[i]
  const name=await txt(String(i+1),24,13,color(c),true)
  const label=await txt(s,R-right-4,14,ink)
  const h=stack?math.h+label.h+39:Math.max(76,math.h+31,label.h+29)
  const cy=stack?y+16+math.h/2:y+h/2
  rows.push({n:i+1,math,label,cy,y,name,c:color(c)})
  y+=h
 }
 const connect=edges(rows.slice(1).map(({cy},i)=>
   ['M'+lane+' '+(rows[i].cy+16)+'V'+(cy-18),'ink',1.2]))
 const body=join(rows,({math,label,cy,y,n,name,c},i)=>{
   const inline=stack?label.draw(left,cy+math.h/2+10):mid(label,right,cy,'start')
   return (i?hair(left,y,R-left):'')+dot(lane,cy,12.5,c,mix(c,7),1.2)+
    mid(name,lane,cy)+mid(math,left,cy,'start')+inline
 },(_,i)=>'data-focus="'+(i+1)+'"')
 return {body:connect+body,y}
}

// A fork, a convergence and a feedback are different geometric operations.
// Lay out the ports at each source and destination independently.
function port(node,links,end){
 const group=links.filter(e=>e[end]===node).sort((a,b)=>a[1-end].x-b[1-end].x)
 const span=node.w*.61
 group.forEach((edge,i)=>edge[end?'tx':'sx']=node.x+(group.length<2?0:span*(i/(group.length-1)-.5)))
}
async function layer(row,lo,hi,y){
 const gap=16,n=row.length,w=(hi-lo-gap*(n-1))/n
 const nodes=[]
 for(const [i,[id,t,s,name]]of row.entries()){
  const c=color(name)
  const head=await txt(t,w-23,n>2?14.5:15.5,c,true)
  const sub=await txt(s,w-21,n>2?13.5:14,ink)
  const padded=head.h+sub.h+(sub.h?6:0)
  const width=n===1?Math.min(w,Math.max(342,head.w+62,sub.w+60)):w
  const x=lo+w/2+(w+gap)*i
  nodes.push({id,head,sub,c,name,x,w:width,y,padded,flat:n===1})
 }
 const height=Math.max(...nodes.map(d=>d.padded))+20
 nodes.forEach(d=>{d.h=height;d.bottom=y+height})
 return nodes
}
function nodeMark(d){
 const {x,y,h,w,head,sub,c,padded,flat}=d
 const a=y+(h-padded)/2
 return rect(px(x-w/2),px(y),px(w),px(h),flat?mix(c,8):paper,c,7,1.05,flat?.68:.56)+
  head.draw(x,a,'middle')+sub.draw(x,a+head.h+6,'middle')
}

function connectors(p,links){
 const labels=[]
 const wires=join(links,e=>{
  const {sx,tx,t,s,c,dash}=e
  const y1=e[0].bottom+1,y2=e[1].y-2,my=(y1+y2)/2,mx=(sx+tx)/2
  const near=Math.abs(sx-tx)<5
  if(t?.h){
   const cols=Math.abs(tx-sx)/2
   const dir=mx<=L+B/2?1:-1
   let x=mx+dir*(t.w/2+11+Math.min(cols,20))
   const conflict=links.some(o=>o!==e&&Math.abs((o.sx+o.tx)/2-x)<t.w/2+18)
   if(conflict||x+t.w/2>R||x-t.w/2<L||!near&&cols>35)x=mx
   labels.push({...e,x,y:my})
  }
  const d='M'+px(sx)+' '+px(y1)+(near?'V'+px(y2):
    'C'+[sx,my+4,tx,my-4,tx,y2].map(px).join(' '))
  return edges([[d,tone(c),1.5,dash?'5 4':null]])
 },e=>focus(p,e[0].id,e[1].id))
 // Keep labels of neighbouring paths apart. Re-centre on each path if
 // the two annotations would otherwise meet in the channel between them.
 labels.sort((a,b)=>a.sx+a.tx-b.sx-b.tx)
 for(let k=1;k<labels.length;k++){
  const a=labels[k-1],b=labels[k]
  if(a.x+a.t.w/2+14>b.x-b.t.w/2){a.x=(a.sx+a.tx)/2;b.x=(b.sx+b.tx)/2}
 }
 const descriptions=join(labels,({x,y,t})=>
    rect(px(x-t.w/2-5),px(y-t.h/2-1),px(t.w+10),px(t.h+2),paper,'none',4)+mid(t,x,y)
 ,e=>focus(p,e[0].id,e[1].id))
 return wires+descriptions
}

// Two feedbacks with different stopping rules. Keep separate return lanes
// and bind the two captions to the actual source and destination nodes.
async function doubleReturn(p,nodes){
 const back=[]
 for(const [i,[a,b,s,c]]of [p.loop,p.inner].entries()){
  const from=nodes.get(a),to=nodes.get(b),side=i?1:-1
  const x=i?R-46:L+46,sy=from.y+from.h/2,ty=to.y+to.h/2
  const d='M'+px(from.x+side*(from.w/2+1))+' '+px(sy)+'H'+(x-side*14)+
   'q'+side*14+' 0 '+side*14+' -14V'+px(ty+14)+'q0 -14 '+(-side*14)+' -14H'+px(to.x+side*(to.w/2+2))
  const title=await txt(i?'内层':'外层',88,14,color(c),true)
  const note=await txt(s,88,13,ink)
  const height=title.h+note.h+19
  if(height>sy-ty-26)throw Error('Shorten feedback label '+s)
  back.push({a,b,d,c,x,y:(sy+ty-height)/2,title,note,height})
 }
 return join(back,({d,c,x,y,title,note,height})=>
  edges([[d,tone(c),1.95]])+rect(x-48,px(y),96,px(height),paper,'none',0)+
  rect(x-48,px(y),96,px(height),mix(color(c),6),color(c),8,.95,.6)+
  title.draw(x,y+6,'middle')+note.draw(x,y+title.h+11,'middle')
 ,({a,b})=>focus(p,a,b))
}

export async function map(p,y){
 const start=L+(p.inner?110:p.loop?31:0),nodes=new Map(),channels=[]
 for(const [i,row] of p.rows.entries()){
  const lower=[]
  if(i){
   for(const [a,b,s,c,style]of p.edges){
    if(!row.some(r=>r[0]===b))continue
    const source=nodes.get(a)
    const name=c||((p.rows[i-1].length<row.length?row.find(r=>r[0]===b)[3]:source.name)||'blue')
    const t=await txt(s,140,12.8,color(name),true)
    lower.push({a,b,t,c:name,dash:style==='dash'})
   }
   y+=Math.max(26,hs(lower.map(e=>e.t))+28)
  }
  const tier=await layer(row,start,p.inner?R-110:R,y)
  tier.forEach(d=>nodes.set(d.id,d))
  y=tier[0].bottom
  if(i){
   const channel=lower.map(e=>({...e,0:nodes.get(e.a),1:nodes.get(e.b)}))
   for(const side of [0,1])for(const node of new Set(channel.map(e=>e[side])))port(node,channel,side)
   channels.push(connectors(p,channel))
  }
 }
 let body=channels.join('')+join([...nodes.values()],nodeMark,d=>focus(p,d.id))
 if(p.inner)body+=await doubleReturn(p,nodes)
 else if(p.loop){
  const [a,b,s,c]=p.loop
  const from=nodes.get(a),to=nodes.get(b)
  const x=L+4,sy=from.y+from.h/2,ty=to.y+to.h/2
  const d='M'+px(from.x-from.w/2-1)+' '+px(sy)+'H'+(x+13)+'q-13 0 -13 -13V'+px(ty+13)+'q0 -13 13 -13H'+px(to.x-to.w/2-2)
  const label=await txt(s,B-49,14,color(c),true)
  const r=y+12+label.h/2
  const mark='M'+(x+18)+' '+px(r+5)+'h-11q-7 0 -7 -7v-11'
  body+=group(edges([[d,tone(c),1.95],[mark,tone(c),1.5]])+mid(label,start,r,'start'),focus(p,a,b))
  y=r+label.h/2
 }
 return {body,y}
}

// Owner: Xingtong Chen
// Methodology figure agreements. Verify economic values before allocating pixels.
import {check} from './archive.mjs'
const valid=s=>typeof s==='string'&&s.trim().length>0
const numeric=Number.isFinite
const unique=a=>new Set(a).size===a.length
const colors=new Set(['blue','green','orange','gray','red','purple'])
export const roles='abcdefghijkl'
const subset=(xs,all)=>Array.isArray(xs)&&xs.length&&xs.every(x=>all.includes(x))&&unique(xs)
const list=(xs,n,m)=>Array.isArray(xs)&&xs.length>=n&&xs.length<=m
const tint=x=>x==null||colors.has(x)
const axis=(s,a)=>check(list(a,3,4)&&valid(a[0])&&numeric(a[1])&&numeric(a[2])&&a[2]>a[1]&&
 (!a[3]||list(a[3],1,20)&&a[3].every(v=>contains(a,Array.isArray(v)?v[0]:v))),'Check '+s+' range and ticks '+JSON.stringify(a))
const contains=(a,v)=>numeric(v)&&v>=a[1]-1e-7&&v<=a[2]+1e-7
const noMeta=/(?:按|根据|按照)(?:你|您|用户)(?:刚才|之前|刚刚)?的?要求|(?:用户|你的|您的)元指令|不要老是用四字词语|写(?:入|进)\s*skill\b|SVG\s*使用\s*D3\b|用\s*D3\s*(?:接口|绘制|画图)/iu

export function validateStudy(spec,targets){
 const {title,guide,lesson,rule,pages}=spec
 check([title,guide,lesson,rule].every(s=>valid(s)&&!/[\r\n$<>；\[\]\x60{}]/.test(s))&&guide.trim().length>=30,'Check plain title, guide, lesson and rule')
 check(!noMeta.test(JSON.stringify(spec)),'Remove editing instructions')
 check(list(pages,2,12)&&unique(pages.map(p=>p.tab)),'Use at least two distinct tabs')
 check(pages.some(p=>p.type==='proof'||p.states?.length||p.focus?.length),'No interactive view')
 for(const [k,p]of pages.entries()){
  const {type,tab,title,intro,foot,focus,states,rows,events,steps,target}=p
  const at=' ('+(k+1)+' '+type+')'
  const test=(ok,msg)=>check(ok,msg+at)
  test([tab,title,intro,foot].every(valid)&&!/[\r\n$<>；\[\]\x60{}]/.test(tab),'Check tab, title, intro and foot')
  if(target!=null)test(/^[0-9a-zA-Z]+(?:\|[0-9a-zA-Z]+)*$/.test(target)&&(!targets||targets.has(target)),'Missing same-tree reference '+target)
  if(p.colors)test(p.colors.every(tint),'Unknown palette')
  let keys=[]
  if(type==='map'){
   test(list(rows,2,6)&&rows.every(r=>list(r,1,3)),'Use layers of 1–3 nodes')
   const nodes=rows.flat()
   keys=nodes.map(d=>d[0])
   test(unique(keys)&&nodes.every(([id,t,s,c])=>id!=null&&valid(t)&&typeof s==='string'&&tint(c)),'Check node ids, labels and colors')
   const level=id=>rows.findIndex(row=>row.some(d=>d[0]===id))
   const used=new Set()
   test(p.edges?.length,'Missing graph edges')
   for(const [a,b,name,c,style]of p.edges){
    test(keys.includes(a)&&keys.includes(b)&&level(b)===level(a)+1&&tint(c)&&(!style||style==='dash'),'Check adjacent edge '+a+'→'+b)
    used.add(a);used.add(b)
   }
   test(keys.every(id=>used.has(id)),'Isolated node '+keys.filter(id=>!used.has(id)))
   if(p.loop)test(p.loop[0]===rows.at(-1)[0][0]&&p.loop[1]===keys[0]&&valid(p.loop[2])&&tint(p.loop[3]),'Check return path')
   if(p.inner){
    const [from,to,label,c]=p.inner
    test(p.loop&&rows.every(r=>r.length===1)&&level(to)>0&&level(from)>level(to)&&level(from)<rows.length-1&&valid(label)&&tint(c),'Check nested feedback')
   }
  }else if(type==='plot'){
   const {x,y,lines,points=[],vertical=[],horizontal=[],bands=[]}=p
   axis('x',x);axis('y',y)
   test(Array.isArray(lines)&&lines.length+points.length,'Supply at least a line or a point')
   for(const [name,data,c,style]of lines)test(valid(name)&&tint(c)&&(!style||style==='dash')&&(typeof data==='function'||Array.isArray(data)&&data.length>1&&data.every(d=>d.length===2&&d.every(numeric))),'Check series '+name)
   for(const d of points)test(contains(x,d[0])&&contains(y,d[1])&&tint(d[3]),'Point outside domain '+d)
   for(const [a,b,c]of bands)test(contains(x,a)&&contains(x,b)&&b>a&&tint(c),'Interval outside domain '+a+','+b)
   for(const [a,marks]of [[x,vertical],[y,horizontal]])for(const [v,t,c]of marks)test(contains(a,v)&&tint(c),'Guide outside domain '+v)
   if(states)test(list(states,2,8)&&states.every(([t,x0,note])=>valid(t)&&valid(note)&&contains(x,x0)),'Check selected markers')
  }else if(type==='proof'){
   test(list(steps,2,7)&&steps.every(([math,reason,c])=>valid(math)&&valid(reason)&&tint(c)),'Check steps')
   if(p.buttons)test(p.buttons.length===steps.length&&p.buttons.every(valid),'One choice per step')
  }else if(type==='timeline'){
   test(list(events,2,8)&&events.every(([t,event,note,c])=>valid(t)&&valid(event)&&valid(note)&&tint(c)),'Check dates and event content')
   keys=events.map((_,i)=>i)
  }else if(['bars','forest','compare'].includes(type)){
   test(list(rows,1,12)&&rows.every(r=>valid(r[0])),'Check row titles')
   keys=rows.map((_,i)=>i)
   if(type==='compare'){
    test(list(p.columns,2,3)&&p.columns.every(valid)&&rows.every(r=>r.length===p.columns.length+1&&r.every(valid)),'Check comparison columns')
   }else{
    axis('x',p.x)
    if(type==='bars'){
     test(list(p.series,1,3)&&p.series.every(valid)&&(!p.mode?contains(p.x,0):p.mode==='dumbbell'&&p.series.length===2),'Check series and baseline')
     for(const [name,...values]of rows)test(values.length===p.series.length&&values.every(x=>contains(p.x,x)),'Height out of range '+name+' '+values)
    }else{
     test(contains(p.x,p.reference??0),'Reference outside axis range')
     for(const [name,est,l,h,c]of rows)test(tint(c)&&contains(p.x,est)&&(l==null&&h==null||contains(p.x,l)&&contains(p.x,h)&&l<=est&&est<=h),'Check interval and estimate '+name)
    }
   }
  }else throw Error('Unknown page type '+type)
  if(focus)test(keys.length&&list(focus,1,9)&&focus.every(([t,sel,note])=>valid(t)&&valid(note)&&subset(sel,keys)),'Check focus keys '+JSON.stringify(focus.map(d=>d[1])))
  if(states)test(type==='plot','Only plots accept states')
 }
 return spec
}

// Owner: Xingtong Chen
// Shared typography and interaction, using the same local D3 and MathJax as Model.
import {kit,bind,group,hair,pin,jump,rect,panel,ink,navy,muted,rule,paper,mix} from './model-kit.mjs'
import {roles} from '../study.mjs'
export {kit,bind,group,hair,rect,ink,muted,navy,rule,paper,mix}
export {edges,dot,line,area,scaleLinear} from './model-kit.mjs'
export const W=636,L=10,R=W-L,B=R-L
export const tone=(name='blue')=>({blue:'emp',green:'set',orange:'asm',gray:'ink',purple:'s5',red:'event'})[name]
export const color=name=>kit.tone(tone(name))[0]
export const palette=['blue','green','orange','purple','gray','red']
export const colorOf=(p,i)=>p.colors?.[i]||palette[i%palette.length]
export const clean=s=>String(s).replace(/\$([^$]*)\$/g,(_,t)=>t.replace(/\\[a-zA-Z]+|[{}_^\\]/g,' ').replace(/\s+/g,' ').trim()).replace(/[<>$\x60\[\]{}\\~；]/g,'').replace(/\s+/g,' ').trim()
export const px=n=>Math.round(n*10)/10
export const mid=(t,x,y,a='middle')=>t.draw(x,y-t.h/2,a)
export const center=(t,x,y,w,h)=>mid(t,x+w/2,y+h/2)
export const setState=(body,i,initial=0)=>group(body,'data-state="'+i+'"'+(i===initial?'':' display="none"'))
export const hs=rows=>Math.max(0,...rows.map(a=>a.h))
export const ws=rows=>Math.max(0,...rows.map(a=>a.w))
export function focus(p,...keys){
 if(!p.focus)return ''
 const active=p.focus.flatMap(([,sel],i)=>keys.every(k=>sel.includes(k))?[i+1]:[])
 return 'data-focus="'+active.join(' ')+'"'
}
// Join complete semantic groups, including math and local glyph references.
export function join(rows,draw,attrs=()=>''){
 const groups=bind('g',rows,a=>a.attr('data-index',(_,i)=>i))
 return groups.replace(/<g data-index="(\d+)"\/>/g,(_,i)=>{
  const row=rows[+i]
  return group(draw(row,+i),'data-index="'+i+'" '+attrs(row,+i))
 })
}
export async function txt(s,width,size=14,fill=ink,bold=false,opts={}){
 const opt={size,weight:bold?600:400,fill,maxWidth:width,gap:.36,...opts}
 const val=String(s??'').trim()
 if(!val)return {w:0,h:0,lines:0,size,draw:()=>''}
 let a=await kit.label(val,opt)
 if(a.w>width+.3){
  const fit=Math.floor(10*size*(width-.4)/a.w)/10
  if(fit<12)throw Error('Shorten '+val+' ('+a.w.toFixed(1)+' > '+width+')')
  opt.size=fit
  a=await kit.label(val,opt)
 }
 // Balance short second lines without separating punctuation or formulas.
 if(a.lines===2&&!val.includes('\n')&&opts.balance!==false){
  const b=await kit.label(val,{...opt,maxWidth:width*.8})
  if(b.lines===2&&b.w<=width&&b.h<=a.h+2)a=b
 }
 if(a.w>width+.3)throw Error('Overfull '+val)
 return a
}
export async function header(p,k){
 const index=['一','二','三','四','五','六','七','八','九','十','十一','十二'][k]
 const short=await txt(p.tab,157,13,navy,true)
 const left=await txt(p.title,B-short.w-42,18,ink,true)
 const sub=await txt(p.intro,B-3,14,muted)
 const h=Math.max(left.h,short.h)
 const line=px(h+sub.h+25)
 const body=left.draw(L+1,5)+mid(short,R-2,5+h/2,'end')+
    sub.draw(L+1,h+14)+hair(L,line,B)
 return {body,y:line+15,tab:index+' · '+p.tab}
}
const labels={
 map:['沿路径看','全图'],proof:['沿推导看','全部'],bars:['比较','全部'],
 forest:['比较','全部'],timeline:['看各阶段','全程'],compare:['比较','全部']
}
async function footer(p,k,y){
 let choices=[],prompt='',notes=[p.foot]
 const name=['map','proof','timeline'].includes(p.type)?'green':'blue'
 if(p.focus||p.type==='proof'){
  const [title,base]=labels[p.type]
  prompt=title
  if(p.focus){
   choices=[base,...p.focus.map(r=>r[0])]
   notes.push(...p.focus.map(r=>r[2]))
  }else choices=[base,...(p.buttons||p.steps.map((_,i)=>'第 '+(i+1)+' 步'))]
 }
 if(p.states){
  choices=p.states.map(r=>r[0]);prompt='切换取值'
 }
 const c=color(name)
 const text=await Promise.all(notes.map(s=>txt(s,B-48,14,c,true)))
 const h=Math.ceil(hs(text)+23)
 const marks=text.map((s,i)=>{
  const g=mid(s,L+14,y+h/2,'start')
  return text.length>1?setState(g,i):g
 }).join('')
 const foot=jump(roles[k],rect(L,y,B,h,mix(c,9),c,7,1,.55)+marks+pin(R-19,y+h/2-3,c),'查看依据 · '+clean(p.foot))
 return {body:foot,y:y+h+6,choices,prompt}
}
export async function page(kind,p,k,paint){
 const id='zm'+kind+'v'+(k+1)
 const headerBlock=await header(p,k)
 const main=await paint(p,headerBlock.y,id)
 const end=await footer(p,k,Math.ceil(main.y)+15)
 const cfg={w:W,h:end.y,id,tab:headerBlock.tab,heading:clean(p.title),
  desc:clean([p.intro,p.foot].join(' ')),prompt:end.prompt,choices:end.choices}
 return panel(cfg,headerBlock.body+main.body+end.body)
}

// Owner: Xingtong Chen
// Test the current D3 articles separately from the original one-page gallery.
import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import {studyKinds,verifyModel} from './models.mjs'
import {validateStudy,roles} from './study.mjs'
import {diagram} from './diagram.mjs'
import {template,legacyTemplate} from './atlas.mjs'
import {digest} from './note.mjs'
import {panelEvidence} from './reader.mjs'
const source=async kind=>(await import('./studies/'+kind+'.mjs')).default
const asset=kind=>JSON.parse(fs.readFileSync(new URL('../assets/models/'+kind+'.json',import.meta.url),'utf8'))

test('each D3 study has independent evidence slots, meaningful controls and portable, local SVG layers',async()=>{
 const ids=new Set(),content=new Set()
 assert.ok(studyKinds.length)
 for(const kind of studyKinds){
  const drawing=validateStudy(await source(kind))
  const {pages}=drawing,record=asset(kind)
  verifyModel(record)
  assert.deepEqual(pages.map(p=>p.type),record.entry.types)
  assert.equal(drawing.title,record.entry.title)
  assert.equal(drawing.guide,record.entry.guide)
  assert.equal(drawing.lesson,record.entry.lesson)
  assert.equal(drawing.rule,record.entry.rule)
  assert.equal(pages.length,record.views.length)
  JSON.stringify(drawing,(_,value)=>{
   if(typeof value==='string')assert.ok(!/scholar:|file:\/|https?:|[A-Z]:\\|\[\[/.test(value))
   return value
  })
  const geometry=digest(JSON.stringify(pages,(k,v)=>typeof v==='function'?v.toString():v))
  assert.ok(!content.has(geometry),'Duplicated page set '+kind)
  content.add(geometry)
  let sum=0
  for(const [i,p]of pages.entries()){
   const v=record.views[i]
   assert.ok(v.tab.endsWith(p.tab)&&!p.target)
   assert.ok(!ids.has(v.id))
   ids.add(v.id)
   const n=p.states?.length||(p.focus?p.focus.length+1:p.steps?p.steps.length+1:0)
   assert.equal(v.choices.length,n)
   sum+=n
   if(['bars','forest'].includes(p.type))assert.ok(p.category,kind+' needs a category title')
  }
  const refs=Object.fromEntries(pages.map((_,i)=>[roles[i],String(i+1)]))
  const spec={...template(kind),target:'1',refs}
  const links=Object.values(refs).map(s=>'[[study/'+s+']]')
  const {svg,native}=diagram('study',links.join(' '),spec)
  assert.ok(sum>0&&native.includes('data-d3="model"'))
  assert.equal((native.match(/<input type="radio"/g)||[]).length,sum)
  assert.deepEqual([...native.matchAll(/data-zt="study\/(\d+)"/g)].map(m=>m[1]),Object.values(refs))
  assert.equal((svg.match(/ data-panel="/g)||[]).length,pages.length)
  assert.equal((svg.match(/ data-zt="/g)||[]).length,1)
  const outbound=Object.values(refs).map(k=>({address:'study/'+k}))
  const captions=new Map(outbound.map((o,i)=>[o.address,pages[i].title]))
  assert.deepEqual(panelEvidence(native,'study',captions,outbound),outbound.map(({address},i)=>[[address,pages[i].title]]))
  assert.throws(()=>panelEvidence(native,'study',captions,outbound.slice(1)),/Unverified panel evidence/)
  assert.ok(!/data-zt="@|<script|<iframe|<foreignObject/.test(svg+native))
  const count=pages.filter(p=>['plot','bars','forest'].includes(p.type)).length
  for(const s of ['x','y'])assert.equal(native.split('data-axis-scale="'+s+'"').length-1,count)
  assert.throws(()=>diagram('study',links.slice(0,-1).join(' '),spec),/each Model evidence/)
  assert.throws(()=>diagram('study',links.join(' '),{...spec,parts:spec.parts.slice(1)}),/Redraw/)
  assert.ok(!legacyTemplate(kind)?.model)
 }
})
test('a valid chart identifier such as dominance is distinct from a nonfinite coordinate',()=>{
 const ok=asset('dominance')
 verifyModel(ok)
 for(const bad of ['MNaN,1','nan','Infinity','-Infinity','undefined']){
  assert.throws(()=>verifyModel({...ok,chart:ok.chart.replace('<desc>','<path d="'+bad+'"/><desc>')}),/self-contained/)
 }
})
test('inadmissible observations, states and causal paths fail before drawing',async()=>{
 const drawing=await source('candidates')
 const edit=(j,changes)=>({...drawing,pages:drawing.pages.map((p,i)=>j===i?{...p,...changes}:p)})
 assert.throws(()=>validateStudy(edit(0,{points:[[81,21,'税率']]})),/domain/)
 assert.throws(()=>validateStudy(edit(0,{states:[['低税率',0,'甲'],['高税率',110,'乙']]})),/markers/)
 assert.throws(()=>validateStudy(edit(2,{rows:[['人数',300,100]]})),/range/)
 const graph={...drawing,pages:[(await source('reweight')).pages[0],drawing.pages[0]]}
 assert.throws(()=>validateStudy({...graph,pages:[{...graph.pages[0],edges:[['g','uk','']]},drawing.pages[0]]}),/adjacent/)
 assert.throws(()=>validateStudy(edit(2,{focus:[['人数',[4],'说明']]})),/focus/)
 assert.throws(()=>validateStudy(edit(0,{target:'else/4'})),/same-tree/)
})
test('the displayed elasticities, observation weights and ownership shares agree with the inputs',async()=>{
 const near=(x,y)=>assert.ok(Math.abs(x-y)<1e-8,x+' vs '+y)
 const [rate,,contact]=(await source('candidates')).pages
 for(const [,tax]of rate.states){
  const [count,value]=rate.lines.map(([,f])=>f(tax))
  const q=1-tax/100
  near(count,100*Math.pow(q,1.26))
  near(value/count,1/q)
 }
 assert.deepEqual(contact.rows.map(([,x,y])=>y/x),[2,2,1])
 const [,weighted]=(await source('reweight')).pages
 const diff=weighted.rows.map(([,a,b])=>a-b)
 near(diff[0],.3);near(diff[1],1.6)
 const [,chains]=(await source('circuits')).pages
 near(100*(.11*.21+.25*.07),4.06)
 assert.ok(JSON.stringify(chains).includes('4.06'))
})

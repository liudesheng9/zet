// Owner: Xingtong Chen
// These tests load the local ZT Model dependencies. Run separately from the
// archive-only test file so a portable cached reader does not require the kit.
import assert from 'node:assert/strict'
import test from 'node:test'
import fs from 'node:fs'
import {freezePanel,sheets} from './export-svg.mjs'
import {selection} from './svg-album.mjs'
import {relation} from './relations.mjs'
import {examples} from './atlas.mjs'
import {palettes} from './panel-svg.mjs'
function sample(kind,panel=0){
 const asset=JSON.parse(fs.readFileSync(new URL('../assets/models/'+kind+'.json',import.meta.url),'utf8'))
 const src=asset.chart.match(/<svg\b[\s\S]*?<\/svg>/g)[panel]
 const view=asset.views[panel]
 return {src,view,freeze:(theme,choice)=>freezePanel(src,view,theme,choice)}
}
test('a selected plot keeps its own value, theme and meaning after export',()=>{
 const {view,freeze}=sample('candidates')
 for(const [i,name]of view.choices.entries()){
  for(const theme of ['light','dark']){
   const svg=freeze(theme,i)
   assert.ok(svg.includes(name))
   for(const other of view.choices.filter(s=>s!==name))assert.ok(!svg.includes('>'+other+'<'))
   assert.ok(svg.includes('fill="'+palettes[theme]['--zt-paper']+'"'))
   assert.match(svg,/<metadata>Owner: Xingtong Chen<\/metadata>/)
   assert.doesNotMatch(svg,/data-(?:pin|zt|state|focus)=|role="link"|color-mix\(|\bvar\(|<input\b|<script\b/)
  }
 }
 assert.throws(()=>freeze('other',0),/theme/)
 assert.throws(()=>freeze('dark',view.choices.length),/state/)
})
test('formula clipping survives while alternate highlights disappear',()=>{
 const {freeze}=sample('curvature',2)
 const normal=freeze('light',0),part=freeze('light',2)
 assert.ok(part.includes('opacity=".21"')&&!normal.includes('opacity=".21"'))
 assert.match(part,/clip-path="url\(#zmcurvaturev3crop[0-9]+\)"/)
 assert.match(part,/<use [^>]*xlink:href="#[a-zA-Z0-9-]+"/)
 assert.equal((part.match(/<svg\b/g)||[]).length,1)
 for(const [,ref]of part.matchAll(/(?:href="|url\()#([\w-]+)/g))assert.ok(part.includes('id="'+ref+'"'))
})
test('the same horizontal coordinate on a folded distribution needs the right tax observation',async()=>{
 const p=(await import('./studies/attainable.mjs')).default.pages[1]
 const {freeze}=sample('attainable',1)
 const results=[]
 for(const [i,[label,x]]of p.states.entries()){
  const matches=p.lines[1][1].filter(pt=>Math.abs(pt[0]-x)<1e-9)
  assert.equal(matches.length,1)
  const y=matches[0][1],upper=p.lines[0][1](x)
  assert.ok(upper>=y-1e-12)
  const svg=freeze('light',i)
  assert.ok(svg.includes(label)&&svg.includes(String(+y.toPrecision(4))))
  results.push([x,y])
 }
 assert.ok(results[1][0]>results[0][0]&&results[2][0]<results[0][0]&&results[2][1]<results[1][1])
})
test('only unambiguous matching D3 articles can become album entries',()=>{
 const r={label:'study',key:'study',body:'<figure>'+relation(examples.find(e=>e.kind==='cobweb'),'example').svg+'</figure>'}
 const [row]=selection([r])
 assert.equal(row.kind,'cobweb')
 assert.ok(!('body' in row)&&!('ref' in row))
 assert.throws(()=>selection([r],['study','study']),/labels/)
 assert.throws(()=>selection([r],['missing']),/Missing selected/)
 assert.throws(()=>selection([r,{...r,label:'second'}],['study']),/No exact D3 match/)
 assert.throws(()=>selection([{...r,body:r.body.replace('猜测','改动的文字')}]),/No exact D3 match/)
 assert.throws(()=>sheets('cobweb','.','../other'),/stem/)
})

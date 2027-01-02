// Owner: Xingtong Chen
// node build-model.mjs sharefit [--write] or any study identifiers or --all.
// Never reads a Card. Only reviewed local sources are executed.
import fs from 'node:fs'
import {check} from './archive.mjs'
import {kit} from './figures/model-kit.mjs'
import {modelKinds} from './models.mjs'
import {chartRecord,createStudy} from './figures/study-model.mjs'
const args=process.argv.slice(2)
const write=args.includes('--write')
const names=args.filter(n=>n!=='--write')
const kinds=names.length===1&&names[0]==='--all'?modelKinds:names
check(kinds.length&&new Set(kinds).size===kinds.length&&kinds.every(k=>modelKinds.includes(k)),'Enter model names or --all, optionally --write')
const registry=JSON.parse(fs.readFileSync(new URL('../assets/relations.json',import.meta.url),'utf8')).entries
async function build(kind){
 const path=new URL('../assets/models/'+kind+'.json',import.meta.url)
 const config=registry.find(e=>e.kind===kind)
 check(config,'Missing topic in the catalogue for '+kind)
 let record
 if(kind==='sharefit'){
  const {pages}=await import('./figures/sharefit.model.mjs')
  record=chartRecord(kind,config.parts,await pages())
 }else{
  const {default:drawing}=await import('./studies/'+kind+'.mjs')
  check(drawing.pages.every(p=>p.target==null),'Only symbolic evidence roles belong in a shared figure')
  record=await createStudy(kind,drawing)
 }
 const bytes=JSON.stringify(record,null,1)+'\n'
 if(write){
  fs.mkdirSync(new URL('./',path),{recursive:true})
  fs.writeFileSync(new URL(path.href+'.tmp'),bytes)
  fs.renameSync(new URL(path.href+'.tmp'),path)
 }else check(fs.readFileSync(path,'utf8').replaceAll('\r\n','\n')===bytes,'Redraw and review '+kind)
 return {kind,parts:record.views.map(v=>v.tab),chars:record.chart.length,write}
}
try{
 for(const kind of kinds)console.log(JSON.stringify(await build(kind)))
}finally{await kit.closeKit()}

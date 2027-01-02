// Owner: Xingtong Chen
// Freeze a single, already-verified Model layer. Resolve the real ZT palette,
// keep selectable labels, and eliminate other states and internal link targets.
import fs from 'node:fs'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
import {createRequire} from 'node:module'
import {modelKinds,verifyModel} from './models.mjs'
import {freezeDrawing,palettes} from './panel-svg.mjs'
import {locate} from './figures/model-kit.mjs'
import {check} from './archive.mjs'
const {DOMParser,XMLSerializer}=createRequire(locate('kit/index.mjs'))('@xmldom/xmldom')
export function freezePanel(src,view,theme='light',choice=view.initial){
 return freezeDrawing(src,view,theme,choice,palettes,DOMParser,XMLSerializer)
}
export function sheets(kind,folder,stem=kind){
 check(modelKinds.includes(kind)&&/^[a-zA-Z0-9_.-]+$/.test(stem)&&!stem.includes('..'),'Check study and output stem')
 const asset=JSON.parse(fs.readFileSync(new URL('../assets/models/'+kind+'.json',import.meta.url),'utf8'))
 verifyModel(asset)
 fs.mkdirSync(folder,{recursive:true})
 return asset.chart.match(/<svg\b[\s\S]*?<\/svg>/g).map((drawing,i)=>{
  const view=asset.views[i],prefix=stem+'-'+String(i+1).padStart(2,'0')
  const parsed=new DOMParser().parseFromString(drawing,'image/svg+xml')
  const title=parsed.getElementsByTagName('title').item(0)?.textContent
  check(title,'Missing original title for '+prefix)
  const item={page:i+1,tab:view.tab,title,state:view.choices[view.initial]||'',w:view.w,h:view.h}
  for(const theme of ['light','dark']){
   const file=prefix+'-'+theme+'.svg'
   const s=freezePanel(drawing,view,theme)
   fs.writeFileSync(path.join(folder,file),s)
   item[theme]=file
  }
  return item
 })
}
if(process.argv[1]&&fs.realpathSync(process.argv[1])===fileURLToPath(import.meta.url)){
 const [selector,dir]=process.argv.slice(2)
 check(selector&&dir,'export-svg.mjs <kind[,other]|--all> <folder>')
 const kinds=selector==='--all'?modelKinds:selector.split(',')
 check(new Set(kinds).size===kinds.length&&kinds.every(k=>modelKinds.includes(k)),'Unknown or repeated design')
 for(const kind of kinds)console.log(JSON.stringify({kind,pages:sheets(kind,dir).length}))
}

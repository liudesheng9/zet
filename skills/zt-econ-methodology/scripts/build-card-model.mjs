// Owner: Xingtong Chen
// Draw a reviewed local study just for a ZT Card. All outputs are work files.
import fs from 'node:fs'
import path from 'node:path'
import {fileURLToPath,pathToFileURL} from 'node:url'
import {check,checkScope,unit,load,save,location} from './archive.mjs'
import {compile,digest} from './note.mjs'
import {relations} from './relations.mjs'
import {registerCardModel} from './models.mjs'
import {studySpec,createStudy} from './figures/study-model.mjs'
import {kit} from './figures/model-kit.mjs'
import {validateStudy} from './study.mjs'

export async function prepareCardModel(kind,drawing,data,raw,methods=new Map()){
  check(/^[a-z][a-z0-9]+$/.test(kind)&&!relations.includes(kind),'Use a new design name '+kind)
  const refs=new Set([...raw.matchAll(/\[\[([^\]\n]+)\]\]/g)].map(m=>m[1]))
  const ordinary=new Set(data.titles.filter(r=>r[0]&&refs.has(r[0])&&r[2]!=='term').map(r=>r[0]))
  const study=validateStudy(drawing,ordinary)
  check(study.pages.every(p=>ordinary.has(p.target)),'Each panel needs an ordinary same-tree link in the draft')
  const spec=studySpec(kind,study)
  const asset=await createStudy(kind,study)
  registerCardModel(asset)
  relations.push(kind)
  const note=compile(data,raw,methods,spec)
  return {spec,asset,note}
}
if(process.argv[1]&&fs.realpathSync(process.argv[1])===fileURLToPath(import.meta.url)){
  const [dir,label,kind,source]=process.argv.slice(2)
  check(dir&&label&&kind&&source&&source.endsWith('.mjs'),'build-card-model.mjs <workdir> <label> <kind> <reviewed-local.mjs>')
  const {key}=unit(label)
  checkScope(dir,[key])
  const data=load(location(dir,key))
  check(data.key===key,'Verify source tree')
  const raw=fs.readFileSync(location(dir,label,'draft.md'),'utf8')
  try{
    const {default:drawing}=await import(pathToFileURL(path.resolve(source)))
    const {spec,asset,note}=await prepareCardModel(kind,drawing,data,raw)
    save(path.join(dir,'build',kind+'.json'),asset)
    save(location(dir,label,'figure.json'),spec)
    console.log(JSON.stringify({label,kind,parts:asset.views.length,refs:spec.refs,hash:digest(note.body)}))
  }finally{await kit.closeKit()}
}

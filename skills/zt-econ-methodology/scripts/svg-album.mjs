// Owner: Xingtong Chen
// Work from a verified reading copy. Only exact matches to local D3 drawings
// may be exported. The album carries no archive addresses, receipts or PDFs.
import fs from 'node:fs'
import path from 'node:path'
import {gzipSync} from 'node:zlib'
import {fileURLToPath} from 'node:url'
import {check,load} from './archive.mjs'
import {catalogueIndex} from './atlas.mjs'
import {modelKinds} from './models.mjs'
import {sheets} from './export-svg.mjs'

export function selection(rows,labels){
 check(Array.isArray(rows)&&rows.length&&new Set(rows.map(r=>r.label)).size===rows.length,'Check reader labels')
 const include=labels??rows.map(r=>r.label)
 check(Array.isArray(include)&&include.length&&new Set(include.map(s=>s.toLowerCase())).size===include.length&&
  include.every(k=>/^[a-z0-9][a-z0-9_.-]*$/i.test(k)&&!k.includes('..')),'Check selected labels')
 const chosen=new Set(include),list=rows.filter(r=>chosen.has(r.label)),catalogue=catalogueIndex(rows)
 check(list.length===include.length,'Missing selected reader article')
 return list.map(({label,key,main,heading,title,byline,subjects})=>{
  const kind=catalogue.get(label)?.kind
  check(modelKinds.includes(kind),'No exact D3 match in current catalogue for '+label)
  return {label,key,kind,main,heading,title,byline,subjects}
 })
}
export function exportAlbum(reader,directory,labels){
 const json=fs.readFileSync(reader,'utf8').match(/<script id="data" type="application\/json">([\s\S]*?)<\/script>/)?.[1]
 check(json,'Expected a local EconMethods reader')
 const rows=selection(JSON.parse(json).rows,labels)
 const out=path.resolve(directory),parent=path.dirname(out)
 check(!fs.existsSync(out),'Choose a new output directory')
 fs.mkdirSync(parent,{recursive:true})
 const work=fs.mkdtempSync(path.join(parent,'.zt-svg-'))
 const bundle={}
 let pages=0
 for(const r of rows){
  r.pages=sheets(r.kind,path.join(work,'svg'),r.label)
  pages+=r.pages.length
  const records={}
  for(const v of r.pages)for(const file of [v.light,v.dark])records[file]=fs.readFileSync(path.join(work,'svg',file),'utf8')
  bundle[r.label]=gzipSync(JSON.stringify(records)).toString('base64')
 }
 const total={studies:rows.length,literature:new Set(rows.map(r=>r.key)).size,pages,files:2*pages}
 const data={owner:'Owner: Xingtong Chen',...total,rows}
 const html=fs.readFileSync(new URL('../assets/svg-album.html',import.meta.url),'utf8')
 const page=html.replace('/*CATALOGUE*/',()=>JSON.stringify(data).replaceAll('<','\\u003c'))
 fs.writeFileSync(path.join(work,'manifest.json'),JSON.stringify(data,null,2)+'\n')
 fs.writeFileSync(path.join(work,'索引.html'),page.replace('/*BUNDLE*/',()=>JSON.stringify(bundle)))
 fs.renameSync(work,out)
 return total
}
if(process.argv[1]&&fs.realpathSync(process.argv[1])===fileURLToPath(import.meta.url)){
 const [reader,dir,choice,...others]=process.argv.slice(2)
 check(reader&&dir&&!others.length,'svg-album.mjs <EconMethods.html> <new-folder> [labels.json]')
 console.log(JSON.stringify(exportAlbum(reader,dir,choice?load(choice):undefined)))
}

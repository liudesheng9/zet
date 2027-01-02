// Owner: Xingtong Chen
import fs from 'node:fs'
import path from 'node:path'
import {check,checkScope,location,load,save,withArchive,styleIds,plan,snapshot,documents,cards} from './archive.mjs'
const [dir,...args] = process.argv.slice(2)
const includeExisting=args.includes('--sources')
const wanted=args.filter(x=>x!=='--sources')
check(dir, 'collect.mjs workdir [citation-key ...] [--sources]')
await withArchive(async call=>{
  const p = await plan(call,dir)
  const ids = await styleIds(call)
  const trees=p.writable.filter(t=>!wanted.length || wanted.includes(t.root))
  check(wanted.every(k=>trees.some(t=>t.root===k)), 'Unknown, read-only or locked target. Check list_trees.')
  const index = path.join(dir,'inventory.json')
  if(fs.existsSync(index)) check(load(index).archive_identity.id===p.archive_identity.id,'Wrong box')
  save(index,{...p,ids})
  const errors=[]
  for(const [i,tree] of trees.entries()) {
    const key=tree.root, file=location(dir,key)
    try {
      checkScope(dir,[key])
      const snap=await snapshot(call,key)
      const {root,anchor,list,existing}=snap
      const docs=documents(root.body)
      // An older tree can lack document links. Only use a manifest for this very key and title.
      const manifest=path.join(process.env.ZT_DIGEST_ROOT || 'D:/zt-digest',key,'manifest.json')
      if(!docs.length && fs.existsSync(manifest)) {
        const m=load(manifest)
        if(m.citation_key===key && m.book_title===root.title && typeof m.documents==='string')
          docs.push(...documents(m.documents))
      }
      const old=fs.existsSync(file)?load(file):{}
      const data={key,box:p.archive_identity.id,rootId:root.card_id,anchorId:anchor.card_id,title:root.title,about:root.body,lead:anchor.body,docs,existing,
        titles:list.map(t=>[t.address.slice(key.length+1),t.title,t.type,t.card_id,t.facet])}
      if(!existing.length || old.md || includeExisting){
        let source=docs.find(d=>/原文.*(?:Markdown|md)|original.*(?:Markdown|md)/i.test(d.label)) ??
          docs.find(d=>/Markdown|\bmd\b/i.test(d.label))
        if(source){
          const cached = location(dir,key,'source.txt')
          if(old.md===source.id && old.hash && fs.existsSync(cached)) {
            data.hash=old.hash
          }else{
            const file=await call('scholar_archive_file',{file_id:source.id,max_text_bytes:6000000})
            check(file.file_id===source.id && file.sha256,'Document id missing ' + key)
            const text=file.text || fs.readFileSync(file.path,'utf8')
            check(text.length>300 && !text.startsWith('%PDF'), 'No source text ' + key)
            fs.writeFileSync(cached,text)
            data.hash=file.sha256
          }
          data.md=source.id
        }
      }
      if(existing.length){
        data.bound=(await cards(call,existing)).map(c=>ids.every(id=>c.style_ids.includes(id)))
      }
      save(file,data)
      if((!existing.length||includeExisting)&&!data.md) console.log('Check source',key,JSON.stringify(docs).slice(0,240))
      if(i%20===0) console.log(i+1,trees.length,key,list.length,data.md||'exists')
    }catch(e){
      errors.push({key,error:e.message})
      console.error(key,e.message.slice(0,200))
    }
  }
  console.log('Scanned',trees.length,'excluded',p.skip.map(t=>t.root),'errors',errors.length)
  save(path.join(dir,'errors.json'),errors)
  if(errors.length) process.exitCode=1
})


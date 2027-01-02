// Owner: Xingtong Chen
// An explicitly requested rewrite of verified methodology Cards. Preserve the
// original source links, stable IDs, placement, references and styles.
// Plain-text location corrections require a separately reviewed old/new pair.
// An explicit flag can add reviewed same-tree links from the Model panels.
import fs from 'node:fs'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
import {check,checkScope,location,load,save,withArchive,styleIds,plan,cards,unit,prefix,partPrefix,exclusions} from './archive.mjs'
import {compile,digest,compare} from './note.mjs'
import {modelKinds} from './models.mjs'
import {authoredFingerprint} from '../../zt-original-text-subtree/scripts/lib.mjs'

const macros=body=>JSON.stringify([...new Set(body.match(/\[\[[^\[\]]+\]\]/gu)||[])].sort())
const source=body=>{
  const at=body.lastIndexOf('\n\n来源：')
  check(at>0&&at===body.indexOf('\n\n来源：'),'Expected one source attribution')
  return body.slice(at)
}
const links=(c,added=[])=>JSON.stringify(c.outbound.map(l=>[l.form,l.address]).concat(added.map(a=>['ordinary',a])).sort())
export function extraEvidence(c,note,spec,extend=false){
  const old=new Set(JSON.parse(macros(c.body))),now=new Set(JSON.parse(macros(note.body)))
  const added=[...now].filter(s=>!old.has(s)).map(s=>s.slice(2,-2))
  const roles=new Set(Object.values(spec?.refs||{}).map(s=>c.tree+'/'+s))
  check([...old].every(s=>now.has(s))&&(!added.length||extend&&modelKinds.includes(spec?.kind)&&
    added.every(a=>roles.has(a)&&note.used.get(a)&&a!==c.address&&a.startsWith(c.tree+'/')&&
      note.body.includes('data-zt="'+a+'"')&&!c.outbound.some(l=>l.address===a))),
    'Review the references on '+c.address)
  return added
}
async function verifyAdded(call,added,note,key){
  for(const r of await cards(call,added,'text'))check(r.workspace==='agent'&&r.tree===key&&r.type==='idea'&&
    r.card_id===note.used.get(r.address),'Check evidence identity '+r.address)
}
const records=(dir,label)=>['result.json','sync.json'].map(s=>location(dir,label,s)).filter(f=>fs.existsSync(f))
export function verifyLocator(card,note,change) {
  const old=source(card.body),next=source(note.body)
  if(old===next)return
  const valid=s=>typeof s==='string'&&s.length<=500&&s.trim()===s&&s.length>0&&
    !/[\[\]\r\n<>]|scholar:|:\/\/|data:|javascript:/iu.test(s)
  const prefix='\n\n来源：[['+card.tree+']] '
  check(change?.address===card.address&&valid(change.before)&&valid(change.after)&&
    valid(change.reason)&&change.after===note.locator&&change.before!==change.after&&
    old.startsWith(prefix+change.before+'。 [')&&
    prefix+change.after+old.slice(prefix.length+change.before.length)===next,
    'Do not silently change source attribution '+card.address)
}
export function validateRevision(c,row,ids,p){
  const {key,slug,prior,note}=row
  check(c&&c.card_id===prior.card_id&&c.address===prior.address&&c.tree===key&&c.workspace==='agent'&&
    c.writable&&!c.lock&&c.type==='idea'&&!c.facet&&!c.level&&!c.emphasis&&!c.form&&!c.hub_level&&
    c.title.startsWith(slug?partPrefix:prefix)&&c.parent?.address===note.parent&&ids.every(id=>c.style_ids.includes(id))&&
    c.outbound.every(x=>!x.broken)&&!c.outbound.some(l=>p.excluded.includes(l.address.split('/')[0])),'Check identity, style, lock or link '+prior.address)
  verifyLocator(c,note,row.correction)
  return extraEvidence(c,note,row.spec,row.extend)
}
export async function revise(call,dir,labels,apply=false,extend=false,reviewLocators=false){
  check(dir&&labels.length>0&&labels.length<=48&&new Set(labels).size===labels.length,'revise.mjs workdir label [label ...] [--apply]')
  const units=labels.map(unit)
  const corrections=reviewLocators?load(path.join(dir,'locator-reviews.json')):{}
  const keys=units.map(r=>r.key)
  checkScope(dir,keys)
  const p=await plan(call,dir), ids=await styleIds(call)
  const inventory=load(path.join(dir,'inventory.json')),box=p.archive_identity.id
  check(box===inventory.archive_identity.id,'Wrong archive')
  const writable=new Set(p.writable.map(t=>t.root))
  const receipt=label=>{
    const all=records(dir,label).map(load)
    const r=all.find(a=>a.title)||all[0]
    check(r&&all.every(a=>a.verified&&a.box===box&&a.address===r.address&&a.card_id===r.card_id&&a.hash===r.hash&&
      (!a.title||a.title===r.title)&&a.receipt?.result?.card_id===a.card_id&&a.receipt.result.check?.complete&&
      !a.receipt.result.warnings?.length),'Need matching verified records '+label)
    return r
  }
  const read=units.map(r=>{
    check(writable.has(r.key),'Outside scope '+r.key)
    return { ...r,prior:receipt(r.label),raw:fs.readFileSync(location(dir,r.label,'draft.md'),'utf8') }
  })
  const targets=new Set(read.flatMap(r=>[...r.raw.matchAll(/\[\[!([^\]]+)\]\]/gu)].map(m=>m[1])))
  checkScope(dir,targets)
  const methods=new Map([...targets].map(k=>{
    const prev=receipt(k)
    check(prev.address.startsWith(k+'/1|'),'Invalid cross-reference')
    return [k,{id:prev.card_id,address:prev.address}]
  }))
  const current=await cards(call,read.map(r=>r.prior.address),'full')
  const pending=[],same=[]
  for(const [i,r]of read.entries()){
    const {key,label,slug,parent,prior,raw}=r,c=current[i]
    const data=load(location(dir,key))
    check(data.key===key&&data.box===box,'Wrong data '+key)
    const spec=load(location(dir,label,'figure.json'))
    const old=digest(c.body),oldTitle=c.title
    const note=compile(data,raw,methods,spec,old)
    if(slug)note.title=partPrefix+note.title.slice(prefix.length)
    note.parent=slug?receipt(parent?key+'.part-'+parent:key).address:key+'/1'
    // Older bodies used a middle dot between the two Scholar links. Preserve it.
    if(source(c.body).includes(') · [')&&!source(note.body).includes(') · [')){
      const at=note.body.lastIndexOf('。 [')
      if(at>note.body.lastIndexOf('\n\n来源：'))note.body=note.body.slice(0,at)+' · ['+note.body.slice(at+3)
    }
    const correction=source(c.body)===source(note.body)?undefined:corrections[label]
    const added=validateRevision(c,{...r,note,spec,extend,correction},ids,p)
    await verifyAdded(call,added,note,key)
    const after=digest(note.body),tag=digest(c.card_id+old+oldTitle+after+note.title).slice(0,26)
    if(c.body===note.body&&oldTitle===note.title){
      check(old===prior.hash&&(!prior.title||prior.title===oldTitle),'Already changed without receipt '+label)
      same.push(c.address);continue
    }
    check(old===prior.hash&&(!prior.title||prior.title===oldTitle),'Concurrent edit '+label)
    const item={op_key:'econrevision/'+tag+'/1/note/explain',client_ref:'r'+tag,tool:'edit_card',
      arguments:{at:c.address,base_fingerprint:authoredFingerprint(c),...(oldTitle===note.title?{}:{title:note.title}),body:note.body}}
    pending.push({...r,c,note,tag,old,after,item,added,correction})
  }
  if(!pending.length)return {apply,pending:0,same:same.length}
  const items=pending.map(w=>w.item)
  const preview=await call('apply_batch',{items,preview:true})
  check(preview.complete&&preview.preview&&preview.applied===false&&preview.results?.length===items.length&&Array.isArray(preview.cards),
    'Inspect preview '+JSON.stringify(preview.refusals??[]).slice(0,1550))
  const warnings=[]
  for(const [i,w]of pending.entries()){
    const c=preview.cards.find(x=>x.address===w.c.address),r=preview.results[i]
    check(!r.replayed&&r.op_key===w.item.op_key&&r.result?.address===w.c.address&&r.result.check?.complete&&
      r.result.before_fingerprint===w.item.arguments.base_fingerprint&&
      r.result.after_fingerprint===authoredFingerprint({...w.c,title:w.note.title,body:w.note.body})&&
      c?.body===w.note.body&&c.title===w.note.title,'Unexpected preview '+w.label)
    if(r.result.warnings?.length)warnings.push([w.label,r.result.warnings.map(x=>x.message||x)])
  }
  check(!warnings.length,JSON.stringify(warnings).slice(0,1700))
  if(apply){
    const latest=await plan(call,dir)
    check(latest.archive_identity.id===box&&keys.every(k=>latest.writable.some(t=>t.root===k))&&
      JSON.stringify(await styleIds(call))===JSON.stringify(ids),'Archive, tree lock or styles changed after preview')
    for(const w of pending){
      await verifyAdded(call,w.added,w.note,w.key)
      const current=receipt(w.label)
      check(current.card_id===w.c.card_id&&current.address===w.c.address&&current.hash===w.old&&
        (!current.title||current.title===w.c.title),'Concurrent record edit '+w.label)
      save(location(dir,w.label,'before-revision-'+w.tag+'.json'),{card:w.c,records:records(dir,w.label).map(load)})
    }
    checkScope(dir,[...keys,...targets])
    check(JSON.stringify(p.excluded)===JSON.stringify([...exclusions(dir)]),'Exclusions changed')
    const committed=await call('apply_batch',{items})
    check(committed.results?.length===items.length,'Incomplete commit receipt')
    const batchFile=path.join(dir,'revision-'+pending[0].tag+'.json')
    save(batchFile,committed.results)
    const actual=await cards(call,pending.map(w=>w.c.address),'full')
    for(const [i,w]of pending.entries()){
      const c=actual[i],receipt=committed.results[i]
      compare(w.note,c,w.key,ids)
      check(receipt.op_key===w.item.op_key&&receipt.result.card_id===w.c.card_id&&c.card_id===w.c.card_id&&
        receipt.result.before_fingerprint===w.item.arguments.base_fingerprint&&receipt.result.after_fingerprint===authoredFingerprint(c)&&
        c.address===w.c.address&&receipt.result.check.complete&&!receipt.result.warnings?.length&&
        links(c)===links(w.c,w.added)&&c.style_ids.join()===w.c.style_ids.join(),'Recheck links and identity '+w.label)
    }
    for(const [i,w]of pending.entries()){
      const receipt=committed.results[i]
      for(const f of records(dir,w.label)){
        const r=load(f)
        check(r.hash===w.old&&r.card_id===w.c.card_id,'Concurrent record edit')
        save(f,{...r,hash:w.after,title:w.note.title,han:w.note.han,math:w.note.math,
          reviewEdits:[...(r.reviewEdits||[]),{before:w.old,reason:'method explanation and conceptual SVG',
            ...(w.added.length?{addedEvidence:w.added}:{}),...(w.correction?{locator:w.correction}:{}),receipt}]})
      }
    }
  }
  const addedEvidence=pending.flatMap(w=>w.added)
  return {apply,pending:pending.length,same:same.length,...(addedEvidence.length?{addedEvidence}:{})}
}
if(process.argv[1]&&fs.existsSync(process.argv[1])&&fs.realpathSync(process.argv[1])===fileURLToPath(import.meta.url)){
  const [dir,...args]=process.argv.slice(2)
  try{
    const labels=args.filter(x=>!['--apply','--add-figure-links','--review-locators'].includes(x))
    console.log(JSON.stringify(await withArchive(call=>revise(call,dir,labels,args.includes('--apply'),args.includes('--add-figure-links'),args.includes('--review-locators')))))
  }catch(e){console.error(e.message.slice(0,2400));process.exitCode=1}
}

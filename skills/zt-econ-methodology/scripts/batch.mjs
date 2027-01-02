// Owner: Xingtong Chen
import fs from 'node:fs'
import path from 'node:path'
import {check,checkScope,location,load,save,withArchive,styleIds,plan,snapshot,cards,unit,partPrefix,prefix} from './archive.mjs'
import {compile,operation,compare,digest} from './note.mjs'

const [dir,...args]=process.argv.slice(2)
const apply=args.includes('--apply')
const labels=args.filter(k=>k!=='--apply')
check(dir && labels.length && labels.length<=64 && new Set(labels).size===labels.length,'batch.mjs workdir key [key ...] [--apply]')
const keys=labels.map(label=>unit(label).key)
checkScope(dir,keys)
const inputs=labels.map(label=>{
  const {key,slug,parent}=unit(label)
  const file=location(dir,label,'draft.md')
  const data=load(location(dir,key))
  check(data.key===key,'Mismatched draft key')
  return {key,slug,parent,label,data,raw:fs.readFileSync(file,'utf8'),record:location(dir,label,'result.json')}
})
const targets=new Set(inputs.flatMap(({raw})=>[...raw.matchAll(/\[\[!([^\]]+)\]\]/gu)].map(m=>m[1])))
const inventory=load(path.join(dir,'inventory.json'))
await withArchive(async call=>{
  const p=await plan(call,dir)
  checkScope(dir,targets)
  check(p.archive_identity.id===inventory.archive_identity.id,'New box')
  const writable=new Set(p.writable.map(t=>t.root))
  const ids=await styleIds(call)
  const methods=new Map()
  for(const k of targets){
    const {existing}=await snapshot(call,k)
    check(existing.length===1,'Need one prior methodology card in '+k)
    const [card]=await cards(call,existing)
    check(card.type==='idea' && ids.every(id=>card.style_ids.includes(id)), 'Check linked style '+k)
    methods.set(k,{id:card.card_id,address:card.address})
  }
  const pending=[], resumed=[]
  const snaps=new Map(), seen=new Set()
  for(const row of inputs){
    const {key,data,raw,record,slug,label,parent}=row
    check(writable.has(key) && data.box===p.archive_identity.id,'Check active tree '+key)
    try{
      if(!snaps.has(key)) snaps.set(key,await snapshot(call,key))
      const live=snaps.get(key)
      check(!live.root.lock && !live.anchor.lock && live.anchor.writable && live.root.card_id===data.rootId && live.anchor.card_id===data.anchorId,'Recheck /1 and root')
      const note=compile(data,raw,methods,load(location(dir,label,'figure.json')),fs.existsSync(record)?load(record).hash:null)
      let existing=live.existing
      note.parent=key+'/1'
      if(slug){
        check(existing.length===1,'Publish the book overview first')
        let address=existing[0],prior
        if(parent){
          prior=load(location(dir,key+'.part-'+parent,'result.json'))
          check(prior.verified && prior.box===data.box,'Check parent unit receipt')
          address=prior.address
        }
        const [anchor]=await cards(call,[address],'full')
        check(anchor.tree===key && anchor.writable && !anchor.lock && anchor.type==='idea' && ids.every(id=>anchor.style_ids.includes(id)) &&
          (parent ? anchor.card_id===prior.card_id && anchor.parent?.address===existing[0] && prior.hash===digest(anchor.body)
            : anchor.parent?.address===key+'/1'),'Check branch anchor')
        note.unit=label
        note.parent=address
        note.title=partPrefix+note.title.slice(prefix.length)
        existing=live.list.filter(t=>t.title===note.title).map(t=>t.address)
      }
      check(!seen.has(key+'/'+note.title),'Duplicate titles in the same tree')
      seen.add(key+'/'+note.title)
      row.note=note
      const references=new Map(live.list.map(t=>[t.address,t.card_id]))
      for(const [addr,id] of note.used) if(addr.startsWith(key+'/')) check(references.get(addr)===id,'Address changed '+addr)
      if(existing.length){
        check(existing.length===1 && fs.existsSync(record),'Unowned existing method, skip '+existing.join(','))
        const receipt=load(record)
        const [prior]=await cards(call,existing,'full')
        check(receipt.card_id===prior.card_id && receipt.box===data.box && prior.body===note.body && prior.title===note.title,'Existing card changed')
        row.address=prior.address
        resumed.push(row)
      }else{
        check(!fs.existsSync(record) && (slug || data.existing.length===0), 'Method moved or missing, inspect history')
        row.op=operation(data,note)
        pending.push(row)
      }
    }catch(e){throw new Error(label+' '+e.message)}
  }
  if(pending.length){
    const items=pending.map(row=>row.op)
    const test=await call('apply_batch',{items,preview:true})
    check(test.complete && test.applied===false && test.preview && test.results.length===items.length,
      'Refused '+JSON.stringify(test.refusals).slice(0,2200))
    const warnings=[]
    for(const [i,row] of pending.entries()){
      const {result,replayed}=test.results[i]
      const built=test.cards.find(c=>c.address===result.address)
      check(!replayed && built?.parent_address===row.note.parent && built.edge==='side' &&
        built.title===row.note.title && built.body===row.note.body,'Review preview '+row.key)
      if(result.warnings?.length) warnings.push([row.label,result.warnings.map(w=>w.message)])
    }
    check(!warnings.length,JSON.stringify(warnings))
    if(apply){
      checkScope(dir,[...keys,...targets])
      const committed=await call('apply_batch',{items})
      check(committed.results?.length===items.length,'No complete batch receipt')
      for(const [i,row] of pending.entries()){
        const c=committed.results[i].result
        check(c.card_id && c.address && committed.results[i].op_key===row.op.op_key,'Expected a matching receipt '+row.key)
        row.address=c.address
        save(row.record,{box:row.data.box,card_id:c.card_id,address:c.address,receipt:committed.results[i],verified:false})
      }
    }
  }
  if(apply){
    const rows=[...pending,...resumed]
    const addrs=rows.map(r=>r.address)
    const fresh=await cards(call,addrs,'full')
    for(const [i,c] of fresh.entries()){
      check(c.card_id===load(rows[i].record).card_id && c.title===rows[i].note.title && c.body===rows[i].note.body &&
        c.parent?.address===rows[i].note.parent && !c.lock && c.can_style_card, 'Check card before style '+c.address)
      for(const style_id of ids) if(!c.style_ids.includes(style_id)){
        const result=await call('add_card_style',{at:c.card_id,style_id})
        check(result.card_id===c.card_id && result.style_ids.includes(style_id),'Style did not bind '+c.address)
      }
    }
    const after=await cards(call,addrs,'full')
    for(const [i,c] of after.entries()){
      const {note,key,record}=rows[i]
      compare(note,c,key,ids)
      save(record,{...load(record),verified:true,address:c.address,hash:digest(c.body),title:c.title,han:note.han,math:note.math,links:c.outbound.length})
    }
  }
  console.log(JSON.stringify({apply,pending:pending.length,prior:resumed.length,notes:inputs.map(({key,note,address})=>[address||key,note.han,note.math,note.used.size])}))
})


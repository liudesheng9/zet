// Owner: Xingtong Chen
// Only add a plain-language bridge and figure to existing methodology cards.
// Keep the actual text from the user's archive and guard the exact version.
import fs from 'node:fs'
import path from 'node:path'
import {check,checkScope,location,load,save,withArchive,styleIds,plan,snapshot,cards} from './archive.mjs'
import {digest,mathCount} from './note.mjs'
import {diagram,illustrate} from './diagram.mjs'
const [dir,...args]=process.argv.slice(2)
const apply=args.includes('--apply')
const keys=args.filter(k=>k!=='--apply')
check(dir && keys.length && keys.length<=64 && new Set(keys).size===keys.length,'retrofit.mjs workdir key [key ...] [--apply]')
checkScope(dir,keys)
const fingerprint=c=>digest(JSON.stringify({bibtex:c.bibtex??null,body:c.body,emphasis:null,facet:null,form:null,hub_level:null,level:null,title:c.title,type:'idea'}))
await withArchive(async call=>{
  const p=await plan(call,dir),ids=await styleIds(call)
  check(load(path.join(dir,'inventory.json')).archive_identity.id===p.archive_identity.id,'Check inventory')
  const work=[]
  for(const key of keys){
    check(p.writable.some(t=>t.root===key),'Outside active scope '+key)
    const {existing}=await snapshot(call,key)
    check(existing.length===1,'Need one existing methodology card '+key)
    const [c]=await cards(call,existing,'full')
    check(c.type==='idea' && !c.lock && c.writable && c.workspace==='agent' && c.parent?.address===key+'/1' &&
      ids.every(id=>c.style_ids.includes(id)) && !c.facet && !c.emphasis && !c.form && !c.level,'Check existing '+key)
    const baseFile=location(dir,key,'before-figure.json')
    const rec=location(dir,key,'result.json'), sync=location(dir,key,'sync.json')
    const base=fs.existsSync(baseFile)?load(baseFile):{box:p.archive_identity.id,card_id:c.card_id,title:c.title,body:c.body}
    check(base.card_id===c.card_id && base.box===p.archive_identity.id && base.title===c.title,'Different base '+key)
    const spec=load(location(dir,key,'figure.json'))
    // A reviewed teaching example may have been appended after the original illustration.
    // A rerun may verify an exact, recorded revision. It must never restore the older prose.
    const current=fs.existsSync(sync)?load(sync):null
    if(current?.verified && current.reviewEdits?.length){
      const fig=diagram(key,c.body,spec)
      check(current.box===p.archive_identity.id&&current.card_id===c.card_id&&current.address===c.address&&
        current.before===digest(base.body)&&current.hash===digest(c.body)&&
        current.reviewEdits.at(-1).receipt?.result?.card_id===c.card_id&&
        c.body.includes(fig.guide)&&c.body.includes('\x60\x60\x60chart\n'+fig.svg+'\n\x60\x60\x60')&&
        c.body.split('\x60\x60\x60chart').length===2&&c.outbound.every(l=>!l.broken),
        'Review recorded figure edit '+key)
      if(fs.existsSync(rec)){
        const prior=load(rec)
        check(prior.verified&&prior.card_id===c.card_id&&prior.hash===current.hash,'Check newer receipt '+key)
      }
      continue
    }
    const body=illustrate(key,base.body,spec)
    if(fs.existsSync(rec)){
      const prior=load(rec)
      check(prior.verified && prior.card_id===c.card_id && [digest(base.body),digest(body)].includes(prior.hash),'Check prior receipt '+key)
    }
    check(body===c.body || c.body===base.body,'Different content in '+key)
    if(!fs.existsSync(baseFile)) save(baseFile,base)
    if(body===c.body){
      check(fs.existsSync(sync) && load(sync).hash===digest(body),'Unverified previous write '+key)
      continue
    }
    check(!fs.existsSync(sync),'Existing sync receipt '+key)
    check(mathCount(body)===mathCount(base.body),'Math changed')
    const tag=digest(c.card_id).slice(0,24)
    work.push({key,c,body,rec,sync,item:{op_key:'econchart/'+tag+'/1/note/figure',client_ref:'f'+tag,tool:'edit_card',
      arguments:{at:c.address,base_fingerprint:fingerprint(c),body}}})
  }
  if(work.length){
    const items=work.map(w=>w.item)
    const pre=await call('apply_batch',{items,preview:true})
    check(pre.complete && pre.applied===false && pre.results.length===items.length,JSON.stringify(pre.refusals).slice(0,1700))
    for(const [i,w] of work.entries()){
      const built=pre.cards.find(c=>c.address===w.c.address)
      check(!pre.results[i].replayed && built?.title===w.c.title && built.body===w.body,'Review preview '+w.key)
      check(!pre.results[i].result.warnings?.length,'Warnings '+w.key+' '+JSON.stringify(pre.results[i].result.warnings).slice(0,1200))
    }
    if(apply){
      checkScope(dir,keys)
      const commit=await call('apply_batch',{items})
      check(commit.results?.length===work.length,'Check receipt')
      for(const [i,w] of work.entries()){
        check(commit.results[i].result.card_id===w.c.card_id,'Wrong edit '+w.key)
        save(w.sync,{box:p.archive_identity.id,card_id:w.c.card_id,address:w.c.address,receipt:commit.results[i],
          hash:digest(w.body),before:digest(w.c.body),verified:false})
      }
    }
  }
  if(apply){
    const records=keys.map(k=>load(location(dir,k,'sync.json')))
    const after=await cards(call,records.map(r=>r.address),'full')
    for(const [i,c] of after.entries()){
      const key=keys[i],record=records[i],base=load(location(dir,key,'before-figure.json'))
      check(c.card_id===record.card_id && digest(c.body)===record.hash && c.title===base.title &&
        c.parent?.address===key+'/1' && c.outbound.every(l=>!l.broken) && ids.every(id=>c.style_ids.includes(id)),
        'Check edit '+key)
      save(location(dir,key,'sync.json'),{...record,verified:true})
      const rec=location(dir,key,'result.json')
      if(fs.existsSync(rec)){
        const prior=load(rec)
        if(prior.hash===record.before) save(rec,{...prior,hash:record.hash,
          han:prior.han+(load(location(dir,key,'figure.json')).guide.match(/\p{Script=Han}/gu)||[]).length,
          beforeFigure:record.before})
      }
    }
  }
  console.log(JSON.stringify({apply,edits:work.length,prior:keys.length-work.length}))
})

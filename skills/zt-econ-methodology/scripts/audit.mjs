// Owner: Xingtong Chen
import fs from 'node:fs'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
import {check,location,load,save,withArchive,styleIds,plan,titles,cards,isMethod,prefix,partPrefix,unit,exclusions,documents} from './archive.mjs'
import {digest,mathCount} from './note.mjs'
import {diagram} from './diagram.mjs'

export async function auditArchive(call,dir,wanted=[]){
  check(dir,'audit.mjs workdir [key ...]')
  const inventory = load(path.join(dir,'inventory.json'))
  const p = await plan(call,dir)
  check(p.archive_identity.id===inventory.archive_identity.id,'Different box')
  const ids=await styleIds(call)
  const issues=[], missing=[], rows=[], found=[], parts=new Map(),sources=new Map()
  const files=fs.readdirSync(dir)
  const receipts=files.filter(f=>/\.(result|sync)\.json$/.test(f))
  const blocked=new Set(p.excluded), blockedReceipts=[]
  for(const file of receipts){
    const {key}=unit(file.replace(/\.(result|sync)\.json$/,''))
    if(blocked.has(key))blockedReceipts.push(file)
  }
  if(blockedReceipts.length)issues.push(['exclude.json','Excluded receipts',blockedReceipts])
  const units=[...new Set(files.filter(f=>f.includes('.part-') && /\.(draft\.md|result\.json)$/.test(f))
    .map(f=>f.replace(/\.(draft\.md|result\.json)$/,'')))].map(unit)
  const targets=p.writable.filter(t=>!wanted.length || wanted.includes(t.root))
  for(const k of wanted) if(!targets.some(t=>t.root===k)) issues.push([k,'Outside active scope'])
  for(const t of targets){
    const sourceFile=location(dir,t.root)
    if(fs.existsSync(sourceFile))sources.set(t.root,new Set(load(sourceFile).docs.map(d=>d.id)))
    const list=await titles(call,t.root)
    const hit=list.filter(isMethod)
    if(!hit.length) missing.push(t.root)
    else if(hit.length>1) issues.push([t.root,'duplicates',hit.map(x=>x.address)])
    else found.push(hit[0].address)
    if(hit.length===1){
      const anchor=hit[0].address
      const all=list.filter(r=>r.title.startsWith(partPrefix))
      const seen=new Set()
      for(const c of all){
        if(!c.address.startsWith(anchor+'|'))issues.push([c.address,'Branch outside the overview'])
        if(seen.has(c.title))issues.push([c.address,'Duplicate explanation title'])
        seen.add(c.title)
      }
      for(const u of units.filter(u=>u.key===t.root)){
        const record=location(dir,u.label,'result.json')
        if(!fs.existsSync(record)){issues.push([u.label,'Missing branch receipt']);continue}
        const r=load(record)
        const card=all.find(c=>c.card_id===r.card_id)
        if(!card){issues.push([u.label,'Missing book unit']);continue}
        const parentFile=u.parent&&location(dir,u.key+'.part-'+u.parent,'result.json')
        if(parentFile&&!fs.existsSync(parentFile)){issues.push([u.label,'Missing parent receipt']);continue}
        const parent=parentFile?load(parentFile).address:anchor
        if(parts.has(card.address)){issues.push([u.label,'Duplicated branch receipt']);continue}
        parts.set(card.address,{label:u.label,parent})
        found.push(card.address)
      }
      // A new work directory knows none of the previous run's branch slugs.
      // Inspect their real parent chains and contents without assuming a write receipt.
      const ancestors=new Set([anchor,...all.map(c=>c.address)])
      for(const c of all) if(!parts.has(c.address)){
        const parent=c.address.slice(0,c.address.lastIndexOf('|'))
        if(!ancestors.has(parent))issues.push([c.address,'Missing explanation parent'])
        parts.set(c.address,{parent,existing:true})
        found.push(c.address)
      }
    }
  }
  for(const c of await cards(call,found,'full')){
    const key=c.tree
    const part=parts.get(c.address)
    const label=part?.existing?c.address:part?.label??key
    const get=suffix=>{
      if(part?.existing)return null
      const file=location(dir,label,suffix)
      return fs.existsSync(file)?load(file):null
    }
    const receipt=get('result.json')
    const bad=c.outbound.filter(x=>x.broken).map(x=>x.address)
    const prohibited=c.outbound.filter(x=>blocked.has(x.address.split('/')[0])).map(x=>x.address)
    if(prohibited.length)issues.push([label,'Excluded reference',prohibited])
    const docs=documents(c.body)
    if(!docs.length||sources.has(key)&&docs.some(d=>!sources.get(key).has(d.id)))issues.push([label,'Check source documents'])
    if(c.workspace!=='agent'||c.type!=='idea'||c.parent?.address!==(part?.parent??key+'/1')||!c.title.startsWith(part?partPrefix:prefix)||
        !ids.every(id=>c.style_ids.includes(id))||bad.length||!c.body.includes('来源：[['+key+']]')||
        !c.body.includes('](scholar:')||c.body.includes('@@')) issues.push([key,'placement, source, links or style',bad])
    if(receipt && (receipt.box!==p.archive_identity.id||receipt.address!==c.address||!receipt.verified || receipt.card_id!==c.card_id || receipt.hash!==digest(c.body) ||
        receipt.title!==c.title || receipt.receipt.result.warnings?.length || !receipt.receipt.result.check.complete))
      issues.push([key,'Compare current content with the receipt'])
    const sync=get('sync.json')
    if(sync && (sync.box!==p.archive_identity.id||sync.address!==c.address||!sync.verified || sync.card_id!==c.card_id || sync.hash!==digest(c.body) ||
      sync.receipt.result.warnings?.length || !sync.receipt.result.check.complete)) issues.push([key,'Check update receipt'])
    const blocks=[...c.body.matchAll(/\x60\x60\x60chart\n([\s\S]*?)\n\x60\x60\x60/g)]
    const text=c.body.replace(/\x60\x60\x60chart\n[\s\S]*?\n\x60\x60\x60/g,'')
    const spec=get('figure.json')
    if((receipt||sync)&&!spec)issues.push([label,'Missing figure specification'])
    let kind=null
    try {
      check(blocks.length===1,'One SVG chart required')
      const svg=blocks[0][1]
      check(svg.includes('<svg ') && svg.includes('</svg>') && svg.includes('<desc>') && !/<script\b/i.test(svg),'Check SVG')
      const links=[...svg.matchAll(/data-zt="([^"]+)"/gu)].map(m=>m[1])
      check(links.length>0 && links.every(a=>a.startsWith(key+'/') && text.includes('[['+a+']]') &&
        c.outbound.some(l=>l.address===a && !l.broken)),'Check clickable targets')
      if(spec){
        const fig=diagram(key,text,spec)
        check(svg===(fig.native??fig.svg) && text.includes(fig.guide),'Mismatch with figure or explanation')
        kind=spec.kind
      }
    }catch(e){issues.push([key,'diagram',e.message])}
    let math=0
    try{math=mathCount(c.body)}catch(e){issues.push([key,'math',e.message])}
    rows.push({key,label,parent:c.parent?.address,part:!!part,address:c.address,title:c.title,created:!!receipt,card_id:c.card_id,
      han:(text.match(/\p{Script=Han}/gu)||[]).length,math,links:c.outbound.length,kind,figures:blocks.length,updated:!!sync,
      terms:c.outbound.filter(l=>l.form==='term').length,
      across:c.outbound.filter(l=>l.address.split('/')[0]!==key).map(l=>l.address),
      docs:(c.body.match(/\]\(scholar:\d+/g)||[]).length,hash:digest(c.body)})
  }
  const end=(await call('list_card_styles',{workspace:'agent'})).archive_revision
  if(p.archive_revision!==end)issues.push(['archive','Archive changed during audit',p.archive_revision,end])
  if(JSON.stringify([...exclusions(dir)])!==JSON.stringify(p.excluded))issues.push(['exclude.json','Exclusions changed during audit'])
  const result={box:p.archive_identity.id,start_revision:p.archive_revision,end_revision:end,
    expected:targets.length,parts:parts.size,skipped:p.skip.map(t=>t.root),excluded:p.excluded,
    blockedReceipts,preexistingParts:[...parts.values()].filter(x=>x.existing).length,missing,issues,rows}
  save(path.join(dir,wanted.length?'audit-subset.json':'audit.json'),result)
  return result
}
if(process.argv[1]&&fs.existsSync(process.argv[1])&&fs.realpathSync(process.argv[1])===fileURLToPath(import.meta.url)){
  const [dir,...wanted]=process.argv.slice(2)
  const result=await withArchive(call=>auditArchive(call,dir,wanted))
  const {rows,missing,issues}=result
  console.log(JSON.stringify({...result,rows:rows.length,created:rows.filter(r=>r.created).length,missing:missing.length,
    issues:issues.slice(0,10),faults:issues.length}))
  if(missing.length||issues.length) process.exitCode=1
}


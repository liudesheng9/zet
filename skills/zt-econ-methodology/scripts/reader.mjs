// Owner: Xingtong Chen
// Export methods and brief definitions linked by their authors. Original files stay in ZT.
import fs from 'node:fs'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
import {cards,load,withArchive,unit,check,location,documents,plan,styleIds,prefix,partPrefix} from './archive.mjs'
import {digest,mathCount} from './note.mjs'
import {diagram} from './diagram.mjs'
import {figureViewer} from './panel-svg.mjs'
import katex from '../../../src/gui/vendor/katex/katex.min.js'

const service='http://127.0.0.1:4717'
const zt=a=>service+'/#/card/'+encodeURIComponent(a)
const esc=s=>String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;')
export const embedded=data=>JSON.stringify(data).replaceAll('<','\\u003c')

export function inline(s,key,rows,treeTitles){
  let res='',pos=0
  const parts=/\[\[([^\[\]\n]+)\]\]|\[([^\[\]\n]+)\]\(scholar:(\d+)(#page=\d+)?\)|(\${1,2})([^$]+?)\5|\*\*([^*]+)\*\*/gu
  for(const m of s.matchAll(parts)){
    res+=esc(s.slice(pos,m.index))
    if(m[1]){
      const raw=m[1],at=raw.lastIndexOf('@')
      const term=at<0?'':raw.slice(0,at),a=raw.slice(at+1)
      const hit=rows.get(a),name=hit?.heading||treeTitles.get(a)||a
      const short=term||(hit?hit.key:a===key?a:'§ '+a.substring(a.indexOf('/')+1).replaceAll('|','·'))
      const href=hit?'#'+encodeURIComponent(hit.label):zt(a)
      res+='<a class="'+(term?'term':'ref')+'" href="'+esc(href)+'" '+(hit?'':'target="_blank" rel="noopener"')+(term?' data-term="'+esc(a)+'"':'')+' title="'+esc(name)+'">'+esc(short)+'</a>'
    }else if(m[2]){
      res+='<a class="doc" target="_blank" rel="noopener" href="'+service+'/scholar/file/'+m[3]+(m[4]||'')+'">'+esc(m[2])+' ↗</a>'
    }else if(m[5]){
      const display=m[5].length===2
      const math=katex.renderToString(m[6].trim(),{strict:'error',throwOnError:true,trust:false,displayMode:display,output:'mathml'})
      res+='<span class="'+(display?'display':'math')+'">'+math.replace(/<annotation[\s\S]+?<\/annotation>/g,'')+'</span>'
    }else res+='<strong>'+esc(m[7])+'</strong>'
    pos=m.index+m[0].length
  }
  return res+esc(s.slice(pos))
}

// Keep the definition specific to this exact term head and this edition.
export function definition(c){
  const segment=c.body.match(/^## 释义[ \t]*\r?\n([\s\S]+?)(?:\r?\n## |(?![\s\S]))/m)?.[1]
  if(!segment)return null
  const [first,second]=segment.trim().split(/\r?\n/).map(line=>line.trim().replace(/\[\[([^\]@]+)@[^\]]+\]\]/g,'$1'))
  if(!first||first.length>240||/\[\[|\]\]|[<>]/.test(first))return null
  const extra=second&&second.length+first.length<=128&&!/[\[\]#<>：；]/u.test(second.replace(/\$[^$]+\$/g,''))
  const original=c.body.split('##')[0].match(/^原文[：:][ \t]*([^\n\r]+)/m)?.[1]?.trim()
  const en=original&&original!=='—'&&original.length<=120?original:''
  let html
  try {
    const s=first+(extra?second:'')
    mathCount(s)
    html=inline(s,c.tree,new Map(),new Map())
  }catch{return null}
  return {name:c.title,en,html}
}

function body(card,r,rows,tree,fig){
  const {svg,address,guide,native=svg}=diagram(r.key,card.body,fig)
  const fenced='\x60\x60\x60chart\n'+native+'\n\x60\x60\x60'
  check(card.body.includes(fenced)&&card.body.split('\x60\x60\x60chart').length===2&&
    card.outbound.some(l=>l.address===address),'Diagram mismatch '+r.label)
  const source=documents(card.body)
  check(source.length && source.every(d=>tree.docs.some(o=>o.id===d.id)),'Check source '+r.label)
  if(svg.includes('data-panels="model"')){
    r.evidence=panelEvidence(native,r.key,tree.titles,card.outbound)
    check(r.evidence.length===(svg.match(/ data-panel="/g)||[]).length,'Check evidence by panel '+r.label)
  }
  const plain=card.body.replace(fenced,'==FIGURE==')
  const html=s=>inline(s,r.key,rows,tree.titles)
  r.body=plain.trim().split(/\n\s*\n/g).map(p=>{
    if(p==='==FIGURE==')return '<figure>'+svg+'</figure>'
    if(p.startsWith('## '))return '<h3>'+html(p.slice(3))+'</h3>'
    const cls=p.startsWith('来源：')?'source':p===guide?'guide':''
    return '<p class="'+cls+'">'+html(p).replace(/\n(?=\d+\. )/g,'<br>')+'</p>'
  }).join('')
  check(r.body.includes('<figure>')&&r.body.includes('class="guide"')&&r.body.includes('class="source"')&&
    !r.body.includes('==FIGURE==')&&!r.body.includes('[[')&&!r.body.includes('](scholar:')&&
    (r.body.match(/<math\b/g)||[]).length===mathCount(card.body),'Check rendering '+r.label)
  r.text=[r.key,r.title,r.ref,r.heading,...r.subjects,plain.replace(/\[\[([^@[\]]+)@[^\]]+\]\]/g,'$1')
    .replace(/\[\[[^\]]+\]\]/g,''),fig.title,fig.lesson,...fig.parts].join(' ').toLowerCase()
  r.url=zt(r.ref)
  // Only public reader fields go in the file. Do not serialize receipts or source documents.
  delete r.hash
  delete r.id
  delete r.expectedTitle
}

// Keep the original order of distinct sources within a panel. A single
// author-level Model (such as sharefit) can have several evidence pins.
export function panelEvidence(native,key,titles,outbound){
  const targets=new Set(outbound.map(l=>l.address))
  const parts=native.match(/<svg\b[\s\S]*?<\/svg>/g)||[]
  return parts.map(drawing=>{
    const addresses=[...new Set([...drawing.matchAll(/data-zt="([^"]+)"/g)].map(m=>m[1]))]
    check(addresses.length,'Missing panel evidence')
    return addresses.map(a=>{
      check(a.startsWith(key+'/')&&titles.has(a)&&targets.has(a),'Unverified panel evidence '+a)
      return [a,titles.get(a)]
    })
  })
}

// Reading paths may reorder a selection, but can only include verified Cards.
export function readingPaths(paths,ids) {
  check(Array.isArray(paths),'Expect an array of reading paths')
  const names=new Set()
  const phrase=s=>typeof s==='string'&&s.trim()&&!/[\r\n]/.test(s)
  return paths.map(p=>{
    check(phrase(p?.name)&&!names.has(p.name)&&phrase(p.intro)&&Array.isArray(p.steps)&&p.steps.length>=2,
      'Check reading path title, introduction and steps')
    names.add(p.name)
    const seen=new Set()
    const steps=p.steps.map(s=>{
      check(Array.isArray(s)&&s.length===2&&ids.has(s[0])&&!seen.has(s[0])&&phrase(s[1]),
        'Check missing or repeated step in '+p.name)
      seen.add(s[0])
      return [s[0],s[1]]
    })
    return {name:p.name,intro:p.intro,steps}
  })
}

export async function exportReader(call,dir,out,withAtlas=false){
  check(dir&&out&&/\.html?$/i.test(out),'reader.mjs workdir output.html [--with-atlas]')
  check(!withAtlas||path.basename(out)==='EconMethods.html','A linked export needs the reader name EconMethods.html')
  const inventory=load(path.join(dir,'inventory.json')),p=await plan(call,dir)
  check(inventory.archive_identity.id===p.archive_identity.id,'Different archive')
  const allowed=new Set(p.writable.map(t=>t.root)),skip=new Set(p.excluded),ids=await styleIds(call)
  const opts=path.join(dir,'reader-options.json')
  const {groups={},titles={},byline={},start,paths=[]}=fs.existsSync(opts)?load(opts):{}
  const maps=new Map(),rows=new Map()
  const receipts=fs.readdirSync(dir).filter(k=>/\.(result|sync)\.json$/.test(k))
  check(receipts.length,'No verified receipts in the work directory')
  for(const f of receipts){
    const {key,slug,parent,label}=unit(f.replace(/\.(result|sync)\.json$/,''))
    const rec=load(path.join(dir,f))
    check(allowed.has(key)&&rec.verified&&rec.box===p.archive_identity.id&&rec.address.startsWith(key+'/1|')&&
      rec.receipt?.result?.check?.complete&&!rec.receipt.result.warnings?.length,'Check receipt or exclusions '+f)
    if(!maps.has(key)){
      const d=load(location(dir,key))
      check(d.key===key&&d.box===p.archive_identity.id,'Check snapshot '+key)
      const subjects=Object.keys(groups).filter(g=>Array.isArray(groups[g])&&groups[g].includes(key))
      maps.set(key,{title:titles[key]||d.title,subjects:subjects.length?subjects:['经济学'],docs:d.docs,
        titles:new Map(d.titles.map(x=>[x[0]?key+'/'+x[0]:key,x[1]]))})
    }
    const old=rows.get(rec.address)
    check(!old||old.hash===rec.hash&&old.id===rec.card_id&&old.label===label,'Divergent receipts '+f)
    const {title,subjects}=maps.get(key)
    rows.set(rec.address,{label,key,main:!slug,parent:parent?key+'.part-'+parent:slug?key:null,ref:rec.address,
      byline:byline[key]||'',hash:rec.hash,id:rec.card_id,expectedTitle:rec.title||old?.expectedTitle,title,subjects})
  }
  const sorted=[...rows.values()].sort((a,b)=>a.key.localeCompare(b.key,'en')||a.ref.localeCompare(b.ref,'en',{numeric:true}))
  const byId=new Map(sorted.map(r=>[r.label,r]))
  check(byId.size===rows.size&&(!start||byId.has(start)),'Check duplicate labels and initial selection')
  const read=await cards(call,sorted.map(r=>r.ref),'full')
  for(const c of read){
    const r=rows.get(c.address),pre=r.main?prefix:partPrefix
    const parent=r.main?r.key+'/1':byId.get(r.parent)?.ref
    check(parent&&c.parent?.address===parent&&c.workspace==='agent'&&!c.lock&&c.type==='idea'&&c.tree===r.key&&
      c.title.startsWith(pre)&&(!r.expectedTitle||r.expectedTitle===c.title)&&digest(c.body)===r.hash&&c.card_id===r.id&&
      ids.every(id=>c.style_ids.includes(id))&&!c.outbound.some(l=>l.broken||skip.has(l.address.split('/')[0])),
      'Check live Card '+c.address)
    r.heading=c.title.slice(pre.length)
    r.hasBook=sorted.some(u=>u.key===r.key&&!u.main)
  }
  const termAddresses=[...new Set(read.flatMap(c=>c.outbound.filter(l=>l.form==='term'&&l.address.startsWith(c.tree+'/')).map(l=>l.address)))]
  const gloss=[]
  for(const c of await cards(call,termAddresses,'text')){
    check(c.workspace==='agent'&&allowed.has(c.tree)&&c.type==='term','Check term '+c.address)
    const word=definition(c)
    if(word)gloss.push([c.address,word])
  }
  for(const c of read){
    const r=rows.get(c.address)
    body(c,r,rows,maps.get(r.key),load(location(dir,r.label,'figure.json')))
  }
  const dictionary=new Map(gloss)
  for(const r of sorted){
    const words=[...r.body.matchAll(/ data-term="([^"]+)"/g)].map(m=>dictionary.get(m[1])).filter(Boolean)
    r.text+=' '+[r.byline,...words.flatMap(w=>[w.name,w.en])].join(' ').toLowerCase()
  }
  const end=await plan(call,dir)
  check(end.archive_revision===p.archive_revision&&end.archive_identity.id===p.archive_identity.id&&
    JSON.stringify(end.excluded)===JSON.stringify(p.excluded),'Archive or exclusions changed during export. Recheck changes.')
  const frame=fs.readFileSync(new URL('../../../src/gui/chart-frame.js',import.meta.url),'utf8')
  const css=frame.split('style.textContent = \x60')[1]?.split('\x60;')[0].split('html, body')[0]
  check(css?.includes('--zt-paper'),'Check chart palette')
  const cats=[...new Set([...Object.keys(groups),...sorted.flatMap(r=>r.subjects)])].filter(g=>sorted.some(r=>r.subjects.includes(g)))
  const skin=fs.readFileSync(new URL('../assets/reader.html',import.meta.url),'utf8')
  const routes=readingPaths(paths,byId)
  let companion
  if(withAtlas){
    const {catalogueIndex,atlasHTML}=await import('./atlas.mjs')
    const links=catalogueIndex(sorted)
    for(const r of sorted)if(links.has(r.label))r.atlas=links.get(r.label)
    const file=path.join(path.dirname(out),'EconDiagramAtlas.html')
    companion={file,links:links.size,pairs:[...links.values()].reduce((n,x)=>n+x.pairs.length,0),
      ...atlasHTML(file,true,sorted)}
  }
  const data=embedded({rows:sorted,cats,start:start||sorted[0].label,service,gloss,routes})
  const viewer=figureViewer()
  const page=skin.replace('/*ZT_PALETTE*/',()=>css).replace('/*FIGURE_VIEW*/',()=>viewer).replace('/*CONTENTS*/',()=>data)
  fs.mkdirSync(path.dirname(out),{recursive:true})
  fs.writeFileSync(out+'.tmp',page,'utf8')
  fs.renameSync(out+'.tmp',out)
  return {literature:maps.size,figures:rows.size,routes:routes.length,branches:sorted.filter(r=>!r.main).length,terms:gloss.length,out,bytes:Buffer.byteLength(page),companion}
}

if(process.argv[1]&&fs.existsSync(process.argv[1])&&fs.realpathSync(process.argv[1])===fileURLToPath(import.meta.url)){
  const [dir,out,...flags]=process.argv.slice(2)
  check(flags.every(s=>s==='--with-atlas'),'reader.mjs workdir output.html [--with-atlas]')
  console.log(JSON.stringify(await withArchive(call=>exportReader(call,dir,out,flags.includes('--with-atlas')))))
}

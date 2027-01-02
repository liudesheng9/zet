// Owner: Xingtong Chen
// The D3 modules run only when a drawing is built. This adapter binds verified,
// same-tree references and reuses the exact panel geometry in both readers.
import fs from 'node:fs'
import {check} from './archive.mjs'
const studies=new URL('./studies/',import.meta.url)
export const studyKinds=fs.existsSync(studies)?fs.readdirSync(studies).filter(n=>/^[a-z][a-z0-9]+\.mjs$/.test(n)).map(n=>n.slice(0,-4)).sort():[]
export const modelKinds=['sharefit',...studyKinds]
const cache=new Map()
// Card-only drawings stay in this process. Never shadow a shared design.
export function registerCardModel(asset){
  const kind=asset?.kind
  check(typeof kind==='string'&&/^[a-z][a-z0-9]+$/.test(kind)&&!modelKinds.includes(kind),'Conflicting or invalid Card model '+kind)
  check(asset.owner==='Owner: Xingtong Chen'&&asset.entry?.model==='d3'&&
    Array.isArray(asset.parts)&&asset.parts.length===asset.views?.length&&asset.entry.types?.length===asset.parts.length,'Review Card model '+kind)
  verifyModel(asset,[kind])
  cache.set(kind,asset)
  modelKinds.push(kind)
}
const esc=s=>String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;')
const svgs=s=>s.match(/<svg\b[\s\S]*?<\/svg>/g)||[]
const lines=s=>[...s.matchAll(/data-zt="@([a-z]+)"/g)].map(m=>m[1])
const keyPath=/^[0-9a-zA-Z]+(?:\|[0-9a-zA-Z]+)*$/
export function verifyModel({chart,kind,views},registry=modelKinds){
  check(registry.includes(kind)&&/^[a-z][a-z0-9]+$/.test(kind)&&chart.startsWith('<style>')&&chart.endsWith('</section>'),'Invalid Model chart frame')
  check(!/<(?:script|iframe|object|image|a|embed|foreignObject|link|meta)\b|[\s:]on\w+\s*=|(?:javascript|data|file):|@import|url\((?!#[\w-]+\))|\b(?:nan|infinity|undefined)\b|\[\[|\x60|\$/i.test(chart)&&!/NaN|Infinity|undefined/.test(chart),'Only self-contained SVG, CSS and radio controls are allowed')
  const drawings=svgs(chart)
  check(drawings.length===views.length&&views.length>=1&&views.length<=12,'Expected one top-level SVG per part')
  const ids=new Set()
  for(const [i,svg]of drawings.entries()){
    const v=views[i],local=new Set()
    check(svg.includes('id="'+v.id+'"')&&svg.includes('viewBox="0 0 '+v.w+' '+v.h+'"')&&
      svg.includes('<desc>')&&(!v.choices.length||v.choices[v.initial])&&v.w>0&&v.h>0,'Check part '+i)
    for(const [,id]of svg.matchAll(/\bid="([^"]+)"/g)){
      check(!ids.has(id)&&/^[a-zA-Z][a-zA-Z0-9-]+$/.test(id),'Duplicate or unexpected SVG id')
      local.add(id);ids.add(id)
    }
    for(const m of svg.matchAll(/\bhref="([^"]+)"|url\(([^)]+)\)/g)){
      const id=m[1]||m[2]
      check(id.startsWith('#')&&local.has(id.slice(1)),'Non-local or missing glyph or marker')
    }
  }
  check(lines(chart).length>0&&lines(chart).length===(chart.match(/data-zt=/g)||[]).length,'Declare each evidence role')
}
export function modelAsset(kind){
  if(!cache.has(kind)){
    check(modelKinds.includes(kind),'Unknown Model design')
    const o=JSON.parse(fs.readFileSync(new URL('../assets/models/'+kind+'.json',import.meta.url),'utf8'))
    check(o.kind===kind&&o.owner==='Owner: Xingtong Chen','Review model asset')
    verifyModel(o)
    cache.set(kind,o)
  }
  return cache.get(kind)
}
export function studyEntry(base){
  if(!studyKinds.includes(base.kind))return base
  const {parts,entry}=modelAsset(base.kind)
  check(entry?.model==='d3'&&entry.types.length===parts.length,'Check D3 catalogue entry '+base.kind)
  return {topic:base.topic,kind:base.kind,parts,...entry}
}
function stripLinks(s){
  return s.replace(/<g data-zt="@[a-z]+" role="link" aria-label="[^"]+"><title>[^<]+<\/title>/g,'<g>')
    .replace(/<path data-pin="1"[^>]*\/>/g,'')
}
function portable(src,spec,address){
  const {title,parts,guide,lesson}=spec
  const W=424
  let y=3
  const pages=svgs(src.chart).map((svg,i)=>{
    const {id,tab,w,h,choices,initial,prompt}=src.views[i]
    const scale=(W-6)/w
    const tall=Math.ceil(h*scale)+5
    const move='translate(3 '+y+') scale('+scale+')'
    const info=esc(JSON.stringify({tab,choices,initial,prompt,tall,w,h}))
    // Keep ids local; the original SVG element becomes a positioned group.
    const body=stripLinks(svg.replace(/^<svg\b[^>]*>/,'').replace(/<\/svg>$/,''))
    y+=tall+10
    return '<g id="'+id+'" data-panel="'+info+'" transform="'+move+'" font-size="12" style="font-variant-numeric:tabular-nums">'+body+'</g>'
  })
  const desc=esc([guide,...parts,lesson].join('。').replaceAll('。。','。'))
  const link='<g data-zt="'+esc(address)+'" role="link" tabindex="0" aria-label="打开原树中的推导或证据"><title>打开原树中的推导或证据</title>'+
    '<rect x="6" y="1" rx="5" width="412" height="34" fill="var(--zt-model-soft)"/>'+
    '<text x="18" y="23" data-w="362" style="font-size:13.4px;font-weight:600;fill:var(--zt-model)">'+esc(lesson)+'</text></g>'
  return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 424 '+(y+38)+'" width="848" role="img" data-panels="model" aria-label="'+esc(title)+'" style="display:block;margin:auto;max-width:100%;height:auto">'+
    '<title>'+esc(title)+'</title><desc>'+desc+'</desc>'+pages.join('\n')+
    '<g data-foot="1" transform="translate(0 '+y+')">'+link+'</g></svg>'
}
export function modelFigure(spec,address){
  const {kind,refs,guide}=spec,src=modelAsset(kind)
  check(JSON.stringify(spec.parts)===JSON.stringify(src.parts),'Redraw the calculated model before changing its assumptions or labels')
  const all=[...new Set(lines(src.chart))]
  const tree=address.split('/')[0]
  const links=refs??Object.fromEntries(all.map(k=>[k,spec.target]))
  if(refs!=null)check(typeof refs==='object'&&Object.keys(refs).length===all.length&&all.every(k=>typeof refs[k]==='string'&&keyPath.test(refs[k]))&&Object.values(refs).includes(spec.target),'Check Model evidence roles')
  const native=src.chart.replace(/data-zt="@([a-z]+)"/g,(_,k)=>'data-zt="'+(address==='example'?'example':esc(tree+'/'+links[k]))+'"')
  return {guide,address,svg:portable(src,spec,address),native}
}

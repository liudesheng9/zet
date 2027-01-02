// Owner: Xingtong Chen
// Only authored examples. This script never opens the archive or writes a Card.
import fs from 'node:fs'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
import {relation,relations} from './relations.mjs'
import {studyEntry} from './models.mjs'
import {figureViewer} from './panel-svg.mjs'
import {check} from './archive.mjs'

const asset=name=>fs.readFileSync(new URL('../assets/'+name,import.meta.url),'utf8')
const data=JSON.parse(asset('relations.json'))
const pairs=JSON.parse(asset('comparisons.json'))
export const examples=data.entries.map(studyEntry)
export const comparisons=pairs.entries
export const modeAdvice={
  '概念关系':'可改写节点与连线。逐边核对条件、方向和汇合处的判断，保留图中真正有依据的路径。',
  '方向示意':'图中位置与方向预先设定。只有符号、排序和交点关系都相符时才可沿用。不要从图上读取量级。',
  '数值输入':'部分坐标由输入计算。改数后要重算标签及正文中的差、比例与单位，复查坐标范围和比较方向。',
  '固定推导':'几何形状依赖指定假设和参数。若换函数、基准或约束，须先重新推导并修改绘图代码。'
}
export const template=kind=>fromList(examples,kind)
// Make previously published, single-sheet specifications reproducible too.
export const legacyTemplate=kind=>{
  const row=data.entries.find(e=>e.kind===kind)
  // A new D3 study is allowed to register only its key and subject.
  if(row&&row.parts==null)return null
  return fromList(data.entries,kind)
}
function fromList(list,kind){
  const ex=list.find(v=>v.kind===kind)
  check(ex,'Unknown design '+kind)
  const {model,title,guide,lesson,parts}=ex
  return {kind,...(model?{model}:{}),title,parts:parts.slice(),guide,lesson,target:''}
}
const tokens=query=>query.trim().toLowerCase().split(/\s+/).filter(Boolean)
const indexFor=e=>[e.kind,e.topic,e.mode,e.title,e.rule,e.lesson,e.guide,...e.parts].join(' ').toLowerCase()
export function findExamples(query=''){
  const words=tokens(query)
  return examples.filter(x=>words.every(q=>indexFor(x).includes(q)))
}
export function findComparisons(query=''){
  const words=tokens(query),keys=new Map(examples.map(e=>[e.kind,indexFor(e)]))
  return comparisons.filter(p=>{
    const text=[p.id,p.topic,p.question,p.intro,p.conclusion,...p.columns.flatMap(c=>[c.head,c.read,keys.get(c.kind)])].join(' ').toLowerCase()
    return words.every(q=>text.includes(q))
  })
}
export function validateComparisons(list=comparisons){
  const names=new Set(),kinds=new Set(examples.map(e=>e.kind)),questions=new Set()
  check(pairs.owner==='Owner: Xingtong Chen'&&Array.isArray(list)&&list.length,'Expected comparison drafts')
  const prose=(s,n)=>typeof s==='string'&&s.trim()===s&&s.length>=n&&!/[\n\r<>；：\[\]\x60]/.test(s)
  const shape=(v,fields)=>v&&typeof v==='object'&&Object.keys(v).sort().join(' ')===fields
  for(const item of list){
    check(shape(item,'columns conclusion id intro question topic'),'Expected a portable comparison')
    const {id,topic,question,intro,columns,conclusion}=item
    check(typeof id==='string'&&/^[a-z][a-z0-9-]*$/.test(id)&&!names.has(id),'Check comparison name '+id)
    check(prose(topic,2)&&prose(question,8)&&prose(intro,28)&&prose(conclusion,35),'Explain the comparison '+id)
    check(!questions.has(question),'Repeated comparison question '+id)
    questions.add(question);names.add(id)
    check(Array.isArray(columns)&&columns.length===2&&columns.every(c=>shape(c,'head kind read'))&&
      columns[0].kind!==columns[1].kind&&columns[0].read!==columns[1].read,'Compare two different figures '+id)
    for(const {kind,head,read}of columns)
      check(kinds.has(kind)&&prose(head,3)&&prose(read,35),'Check figure and explanation in '+id)
    check(!/scholar:|data-zt|file:\/|https?:|[A-Z]:\\|\b[0-9a-f]{32}\b/.test(JSON.stringify(item)),'Use only portable text in '+id)
  }
  return names.size
}
export function validateAtlas(){
  validateComparisons()
  check(data.owner==='Owner: Xingtong Chen'&&examples.length===relations.length,'Check the design registry')
  check(new Set(examples.map(o=>o.kind)).size===examples.length&&new Set(relations).size===relations.length,'Duplicated relation')
  for(const e of examples){
    const {kind,topic,mode,title,rule,parts,guide}=e
    check(relations.includes(kind)&&topic&&modeAdvice[mode]&&title&&guide?.length>=30&&rule?.length>12&&parts.length,'Missing data for '+kind)
    check(!/\[\[|scholar:|data-zt=|file:\/|https?:|[A-Z]:\\|\b[0-9a-f]{32}\b/.test(JSON.stringify(e)),'Use only independent illustration data for '+kind)
    const {svg}=relation(e,'example')
    check(/viewBox="0 0 424 \d+" width="848"/.test(svg)&&!/<script|foreignObject|NaN|Infinity|undefined/.test(svg),'Inspect '+kind)
  }
  return examples.length
}

// Match the entire drawing and description. If two entries match one
// catalogue item, neither is a unique return destination.
function readerFigures(rows){
  const labels=new Map()
  for(const row of rows){
    const figure=row.body.match(/<figure>([\s\S]*?)<\/figure>/)?.[1]
    if(!figure)continue
    const key=figure.replace(/data-zt="[^"]+"/,'data-zt="example"')
    labels.set(key,labels.has(key)?null:row.label)
  }
  return labels
}

// Both directions in a linked export use this same set of verified rows.
// The default standalone reader has no dependency on the neighbouring file.
export function catalogueIndex(rows){
  validateComparisons()
  const figures=readerFigures(rows),index=new Map()
  for(const e of examples){
    const label=figures.get(relation(e,'example').svg)
    if(!label)continue
    const pairs=comparisons.filter(p=>p.columns.some(c=>c.kind===e.kind))
      .map(({id,question})=>({id,question}))
    index.set(label,{kind:e.kind,pairs})
  }
  return index
}

// Optional reading links are strictly local and refer to the exact visual.
// A reusable copy of the atlas has no references to the source workspaces.
function localRefs(folder,rows){
  const refs=new Map()
  if(!folder)return refs
  const book=path.join(folder,'sylla2018alexander.html')
  const reader=path.join(folder,'EconMethods.html')
  if(!rows&&fs.existsSync(reader)){
    const data=fs.readFileSync(reader,'utf8').match(/<script id="data" type="application\/json">([\s\S]*?)<\/script>/)?.[1]
    check(data,'Expected an EconMethods reader')
    rows=JSON.parse(data).rows
  }
  for(const [figure,label]of readerFigures(rows||[]))if(label)refs.set(figure,'EconMethods.html#'+encodeURIComponent(label))
  if(fs.existsSync(book)){
    for(const m of fs.readFileSync(book,'utf8').matchAll(/<section id="([a-z0-9-]+)">[\s\S]*?<figure>([\s\S]*?)<\/figure>/g)){
      const original=m[2].replace(/class="jump" data-pdf="[^"]+"/,'data-zt="example"')
         .replace(/在本机 ZT 打开原件第 \d+ 页/g,'打开原树中的推导或证据')
      refs.set(original,'sylla2018alexander.html#'+m[1])
    }
  }
  return refs
}

export function atlasHTML(file,includeReader=false,rows){
  check(/\.html?$/i.test(file)&&!['econmethods.html','sylla2018alexander.html'].includes(path.basename(file).toLowerCase()),'Choose a separate HTML file')
  const total=validateAtlas(),refs=localRefs(includeReader?path.dirname(file):null,rows)
  const records=examples.map(e=>{
    const src=relation(e,'example').svg,href=refs.get(src)||''
    const link=href?'data-read="1" role="link" tabindex="0" aria-label="阅读原卡"><title>阅读原卡</title>':'><title>读图结论</title>'
    const group=src.replace(/data-zt="example" role="link" tabindex="0" aria-label="[^"]+"><title>.*?<\/title>/,link)
    const svg=href?group:group.replace(/<path d="M390 [^>]+\/>(?=<\/g><\/svg>$)/,'')
    check(!svg.includes('data-zt="example"')&&(href||!svg.includes('role="link"')),'Unexpected destination in '+e.kind)
    return {...e,href,svg}
  })
  const readback=records.filter(r=>r.href).length
  const css=fs.readFileSync(new URL('../../../src/gui/chart-frame.js',import.meta.url),'utf8')
    .split('style.textContent = \x60')[1]?.split('\x60;')[0].split('html, body')[0]
  check(css?.includes('--zt-paper'),'Check palette')
  const payload=JSON.stringify({records,modeAdvice,comparisons}).replaceAll('<','\\u003c')
  const page=asset('atlas.html').replace('/*ZT_PALETTE*/',()=>css)
    .replace('/*DATA*/',()=>payload).replace('/*FIGURE_VIEW*/',figureViewer)
  fs.mkdirSync(path.dirname(file),{recursive:true})
  fs.writeFileSync(file+'.tmp',page)
  fs.renameSync(file+'.tmp',file)
  return {total,readback,comparisons:comparisons.length,bytes:Buffer.byteLength(page)}
}

if(process.argv[1]&&fs.existsSync(process.argv[1])&&fs.realpathSync(process.argv[1])===fileURLToPath(import.meta.url)){
  const [command='list',...rest]=process.argv.slice(2)
  if(command==='show')console.log(JSON.stringify(template(rest[0]),null,2))
  else if(command==='list'){
    for(const o of findExamples(rest.join(' ')))console.log([o.kind,o.mode,o.topic,o.title,o.rule].join('\t'))
  }else if(command==='html'){
    console.log(JSON.stringify(atlasHTML(rest[0],rest.includes('--with-reader'))))
  }else if(command==='pairs'){
    validateComparisons()
    for(const p of findComparisons(rest.join(' ')))
      console.log([p.id,p.topic,p.question,...p.columns.map(c=>c.kind)].join('\t'))
  }else if(command==='check')console.log(JSON.stringify({designs:validateAtlas(),comparisons:comparisons.length}))
  else throw Error('atlas.mjs list [search] | pairs [search] | show kind | check | html path [--with-reader]')
}

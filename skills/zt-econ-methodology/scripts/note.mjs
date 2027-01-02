// Owner: Xingtong Chen
import { createRequire } from 'node:module'
import { createHash } from 'node:crypto'
import { check, prefix } from './archive.mjs'
import { illustrate } from './diagram.mjs'

const require = createRequire(import.meta.url)
const katex = require('../../../src/gui/vendor/katex/katex.min.js')
export const digest = str => createHash('sha256').update(str).digest('hex')
export function mathCount(body) {
  let count=0
  const rest=body.replace(/(\$\$|\$)([^$]*?)\1/g, (_,delim,s)=>{
    check(s.trim() && (delim==='$$' || !s.includes('\n')), 'Empty or split inline math')
    katex.renderToString(s.trim(),{displayMode:delim==='$$',throwOnError:true,strict:'error',trust:false})
    count++
    return ''
  })
  check(!rest.includes('$'), 'Unmatched $')
  return count
}
export function compile(data,raw,methods=new Map(),figure,previousHash) {
  const lines=raw.replace(/^\uFEFF/,'').replace(/\r\n/g,'\n').trim().split('\n')
  const claim=lines.shift().replace(/^#\s+/,'').replace(/^方法论｜/,'').trim()
  const locator=lines.pop()?.match(/^定位[：:]\s*(.+)$/u)?.[1]?.trim()
  check(claim && claim.length<=36 && locator && !/[\[\]\n]/u.test(locator),'Check title and final 定位 line')
  const title=prefix+claim
  const {key, titles, docs}=data
  const used=new Map()
  const local=new Map(titles.map(t=>[t[0],t]))
  const terms=new Map()
  for(const t of titles) if(t[2]==='term' && t[1].length<=40){
    if(terms.has(t[1])) terms.set(t[1],null)
    else terms.set(t[1],t)
  }
  const prose=lines.join('\n').trim()
  const visible=[claim,prose,figure?.title,figure?.lesson,figure?.guide,...(Array.isArray(figure?.parts)?figure.parts:[])]
  const meta=/(?:按|根据|按照)(?:你|您|用户)(?:刚才|之前|刚刚)?的?要求|(?:用户|你的|您的)元指令|不要老是用四字词语|写(?:入|进)\s*skill\b|SVG\s*使用\s*D3\b|用\s*D3\s*(?:接口|绘制|画图)/iu
  check(!visible.some(s=>typeof s==='string'&&meta.test(s)),'Keep editing instructions out of the article and its figure')
  check(!/来源[：:]|scholar:|<!--|@@|；|(^|\n)#\s/.test(prose)&&!/\]\(/.test(prose.replace(/(\$\$|\$)([^$]*?)\1/g,'')),'Use one plain Markdown body and one 定位 line')
  const main=prose.replace(/\[\[([^\[\]\n]+)\]\]/g,(_,s)=>{
    if(s.startsWith('!')){
      const target=methods.get(s.slice(1))
      check(target && s.slice(1)!==key,'No verified method for '+s)
      used.set(target.address,target.id)
      return '[['+target.address+']]'
    }
    const row=local.get(s) || terms.get(s)
    check(row && row[0], 'Unknown or ambiguous link [['+s+']]')
    const addr=key+'/'+row[0]
    used.set(addr,row[3])
    return '[['+(row[2]==='term' ? row[1]+'@' : '')+addr+']]'
  })
  const pdf=docs.find(d=>/PDF/i.test(d.label)),md=docs.find(d=>d.id===data.md)
  check(md && data.hash, 'Check original document in '+key)
  const links=[pdf && '[原文 PDF](scholar:'+pdf.id+')', '['+(/双语|对照/.test(md.label)?'对照':'原文')+' Markdown](scholar:'+md.id+')'].filter(Boolean)
  const content=illustrate(key,main,figure)+'\n\n来源：[['+key+']] '+locator.replace(/。$/u,'')+'。 '
  const old=content+links.join(' · ')
  const body=previousHash && previousHash===digest(old) ? old : content+links.join('。 ')
  const han=((main+figure.guide).replace(/\[\[([^\]]+)\]\]/g,'').match(/\p{Script=Han}/gu)||[]).length
  const math=mathCount(body)
  check(!main.includes(']]]]') && !main.replace(/\[\[[^\]]+\]\]/g,'').match(/\[\[|\]\]/),'Unbalanced link')
  check([...used.keys()].filter(a=>a.startsWith(key+'/')).length>=2, 'Link reasoning to the tree')
  return {title,body,han,math,used,locator}
}

export function operation(data, note) {
  const tag=digest(data.rootId+(note.unit?'/'+note.unit:'')).slice(0,24)
  return {op_key:'econmethod/'+tag+'/1/note/overview',client_ref:'m'+tag,tool:'create_successor',
    arguments:{at:note.parent??data.key+'/1',kind:'side',type:'idea',title:note.title,body:note.body}}
}
export function compare(note,c,key,ids) {
  check(c && c.tree===key && c.type==='idea' && c.workspace==='agent' && c.parent?.address===(note.parent??key+'/1') &&
    c.title===note.title && c.body===note.body,'Content or placement changed '+key)
  check(ids.every(id=>c.style_ids.includes(id)),'Missing style '+key)
  check(c.outbound.every(l=>!l.broken) && c.outbound.some(l=>l.address===key) &&
    [...note.used.keys()].every(address=>c.outbound.some(l=>l.address===address)), 'Link mismatch '+key)
}


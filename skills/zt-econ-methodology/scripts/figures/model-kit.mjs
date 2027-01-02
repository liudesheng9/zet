// Owner: Xingtong Chen
// Build-time D3 adapter. Use the very same palette, labels, MathJax paths,
// formal axes and chart-frame parts as ZT's Model Cards. No network at read time.
import path from 'node:path'
import os from 'node:os'
import {pathToFileURL} from 'node:url'
import {createRequire} from 'node:module'

const kitDir=process.env.ZT_MODEL_KIT||path.join(os.homedir(),'.claude','skills','zt-model-illustrate')
export const locate=f=>pathToFileURL(path.resolve(kitDir,'scripts',f))
const require=createRequire(locate('kit/index.mjs'))
export const kit=await import(locate('kit/index.mjs'))
export const {lint}=await import(locate('lint.mjs'))
const {DOMImplementation,XMLSerializer}=require('@xmldom/xmldom')
const {select}=require('d3-selection')
export const {line,area,curveLinear}=require('d3-shape')
export const {scaleLinear,scaleBand}=require('d3-scale')
const {esc,svgWrap,prepareAxis,axisTitle,drawAxis,label,arrowHead,tone}=kit
export const ink='var(--zt-ink)',muted='var(--zt-ink-soft)',paper='var(--zt-paper)',rule='var(--zt-line)'
export const navy=tone('emp')[0],teal=tone('set')[0],ochre=tone('asm')[0]
const svgNS='http://www.w3.org/2000/svg'
const ser=new XMLSerializer()

// Bind real data through d3-selection. On this empty XML layer the only
// selector needed for enter/update/exit is "the group's own child elements".
export function bind(tag,rows,paint){
  const doc=new DOMImplementation().createDocument(svgNS,'svg',null)
  const g=select(doc.documentElement)
  const a=g.selectAll(function(){return Array.from(this.childNodes)}).data(rows).join(tag)
  paint(a)
  return a.nodes().map(el=>ser.serializeToString(el).replace(' xmlns="'+svgNS+'"','')).join('')
}
export function edges(rows){
  return bind('path',rows,a=>a.attr('d',d=>d[0]).attr('fill','none')
    .attr('stroke',d=>tone(d[1])[0]).attr('stroke-width',d=>d[2]||1.5)
    .attr('stroke-linecap','round').attr('stroke-linejoin','round')
    .attr('stroke-dasharray',d=>d[3]||null).attr('marker-end',d=>d[4]===false?null:arrowHead(d[1]||'ink')))
}
export function rect(x,y,w,h,fill,stroke='none',r=6,sw=1,opacity=1){
  return `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="${fill}" stroke="${stroke}" stroke-width="${sw}" stroke-opacity="${opacity}"/>`
}
export function dot(x,y,r,color,fill=paper,weight=1.6){
  return `<circle cx="${x}" cy="${y}" r="${r}" fill="${fill}" stroke="${color}" stroke-width="${weight}"/>`
}
export const hair=(x,y,w,color=rule)=>`<path d="M${x} ${y}h${w}" stroke="${color}" stroke-width="1"/>`
export const mix=(color,f=60)=>`color-mix(in srgb,${color} ${f}%,var(--zt-paper))`
export const group=(body,attrs='')=>'<g'+(attrs?' '+attrs:'')+'>'+body+'</g>'
export const jump=(key,body,note)=>group('<title>'+esc(note)+'</title>'+body,
  `data-zt="@${key}" role="link" aria-label="${esc(note)}"`)
export function pin(x,y,c){
  return `<path data-pin="1" d="M${x} ${y+6}l6 -6m-5 0h5v5" stroke="${c}" fill="none" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"/>`
}
// Rich text centred on y, with a strict horizontal budget. All math first
// passes through kit.label rather than Unicode scripts or hand-positioned tspans.
export async function tx(x,y,txt,size=14,c=ink,bold=false,anchor='middle',w=Infinity){
  const a=await label(txt,{size,fill:c,weight:bold?600:400})
  if(a.w>w+.1)throw Error('Overfull label '+txt+' at '+x+','+y+' ('+a.w+' > '+w+')')
  return a.draw(x,y-a.h/2,anchor)
}
export async function labels(rows){return (await Promise.all(rows.map(d=>tx(...d)))).join('')}
export async function axes(x,y,box,X,Y){
  const make=async (dim,s,a,len,at)=>{
    const p=await prepareAxis(dim,a,s)
    return drawAxis(p,s,box,await axisTitle(a,len),at)
  }
  const [h,v]=await Promise.all([make('x',x,X,box.pw,26),make('y',y,Y,box.ph,37)])
  return h.grid+v.grid+h.axis+v.axis
}
export function series(rows,x,y,{curve=curveLinear}={}){
  const L=line().x(x).y(y).curve(curve).digits(2)
  return bind('path',rows,a=>a.attr('d',d=>L(d.values)).attr('fill','none')
    .attr('stroke',d=>d.color).attr('stroke-width',d=>d.weight||2.45)
    .attr('stroke-dasharray',d=>d.dash||null).attr('stroke-linecap','round').attr('stroke-linejoin','round'))
}
// A tall MathJax bracket can contain a small SVG window for its middle
// stroke. Keep the same viewport clipping and origin. Each Model panel
// then has a single SVG root at every zoom level, including in print.
export function mathWindows(markup,scope){
  let n=0
  const number='(-?[0-9]+(?:[.][0-9]+)?)'
  const window=new RegExp('<svg width="'+number+'" height="'+number+'" y="'+number+'" x="'+number+'" viewBox="'+[number,number,number,number].join(' ')+'">(<use [^>]+></use>)</svg>','g')
  return markup.replace(window,(_,w,h,y,x,vx,vy,vw,vh,inner)=>{
    if(+w!==+vw||+h!==+vh||+w<=0||+h<=0)throw Error('Check the scale of the mathematical glyph in '+scope)
    const clip=scope+'crop'+n++
    return '<g transform="translate('+x+' '+y+')"><clipPath id="'+clip+'"><rect width="'+w+'" height="'+h+'"/></clipPath>'+
      '<g clip-path="url(#'+clip+')"><g transform="translate('+(-vx)+' '+(-vy)+')">'+inner+'</g></g></g>'
  })
}
export function panel(cfg,body){
  const {w,h,id,heading,desc}=cfg
  const alt='<title>'+esc(heading)+'</title><desc>'+esc(desc)+'</desc><metadata>Owner: Xingtong Chen</metadata>'
  const svg=svgWrap(w,h,heading,body,{id,domId:true,cls:'zt-method-panel',attrs:' data-d3="model"'})
    .replace('<defs>',alt+'<defs>').replaceAll('font-size:10.5px','font-size:11.5px')
  return {prompt:'',choices:[],initial:0,...cfg,svg:mathWindows(svg,id)}
}

// Controls are HTML radio groups. CSS selects the precomputed D3 marks even in
// the opaque chart frame. A print or script-free export keeps the default view.
const skin=`
.zpart{padding:13px 14px 14px;background:color-mix(in srgb,var(--zt-line) 17%,var(--zt-paper))}
.zt-method-panel{font-family:var(--zt-sans);font-variant-numeric:tabular-nums}
.zt-method-panel [data-zt]{cursor:pointer}
.zt-method-panel [data-zt]:hover>rect{stroke-width:1.9;stroke-opacity:1}
.zt-method-panel [data-focus]{transition:opacity .18s}
.zm-pick{display:flex;gap:4px;flex-wrap:wrap;align-items:center;justify-content:center;margin:9px auto 0;font-size:13px}
.zm-pick .zm-prompt{color:var(--zt-ink-soft);margin-right:5px}
.zm-pick label{position:relative;cursor:pointer;padding:3px 11px;border-radius:6px;line-height:1.6;border:1px solid var(--zt-line);background:var(--zt-paper);color:var(--zt-ink-soft)}
.zm-pick label:has(input:checked){color:var(--zt-model);background:var(--zt-model-soft);border-color:var(--zt-model);font-weight:600}
.zm-pick label:has(input:focus-visible){outline:2px solid var(--zt-accent);outline-offset:1px}
.zm-pick input{position:absolute;width:1px;height:1px;opacity:0}
@media(prefers-reduced-motion:reduce){.zt-method-panel [data-focus]{transition:none}}
`
export function assemble(pages){
  let css=skin
  const parts=pages.map(({id,tab,svg,choices,initial,prompt})=>{
    if(!choices.length)return [tab,svg]
    const buttons=choices.map((v,i)=>{
      const root=`.zpart:has(input[name="${id}"][value="${i}"]:checked) `
      css+=root+'[data-state]{display:none}'+root+'[data-state="'+i+'"]{display:inline}'
      if(i)css+=root+'[data-focus]:not([data-focus~="'+i+'"]){opacity:.21}'
      return `<label><input type="radio" name="${id}" value="${i}"${i===initial?' checked':''}>${esc(v)}</label>`
    }).join('')
    const ctrls=`<div class="zk-ctl"><div class="zm-pick" role="group" aria-label="${esc(prompt)}"><span class="zm-prompt">${esc(prompt)}</span>${buttons}</div></div>`
    return [tab,svg+'\n'+ctrls]
  })
  const src=kit.chart({parts,css})
  const faults=lint(src,{model:pages.length>=3})
  if(faults.length)throw Error('Model chart lint '+JSON.stringify(faults.slice(0,6)))
  if(kit.measuredBy!=='browser')throw Error('Use actual browser measurements for release')
  return src
}

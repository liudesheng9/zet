// Owner: Xingtong Chen
// One serializer for a frozen panel on the command line and for the choice
// currently displayed in either offline viewer. Only SVG geometry is copied.
import fs from 'node:fs'
const css=fs.readFileSync(new URL('../../../src/gui/chart-frame.js',import.meta.url),'utf8')
const colors=rules=>Object.fromEntries([...rules.matchAll(/(--zt-[\w-]+):\s*([^;]+);/g)].map(m=>[m[1],m[2]]))
const light=colors(css.match(/:root \{([^{}]+)\}/)?.[1]||'')
const dark={...light,...colors(css.match(/:root\[data-theme="dark"\] \{([^{}]+)\}/)?.[1]||'')}
if(!light['--zt-paper']||dark['--zt-paper']===light['--zt-paper'])throw Error('Missing chart palette')

export const palettes={light,dark}
export function freezeDrawing(src,view,theme,choice,{light,dark},DOMParser,XMLSerializer){
 const check=(ok,why)=>{if(!ok)throw Error(why)}
 check(['light','dark'].includes(theme)&&Number.isInteger(choice)&&choice>=0&&
  (view.choices.length?view.choices[choice]:choice===0),'Check theme and state')
 check(Number.isFinite(view.w)&&Number.isFinite(view.h)&&view.w>0&&view.h>0,'Check drawing size')
 const ns='http://www.w3.org/2000/svg',xlink='http://www.w3.org/1999/xlink'
 const asNodes=els=>Array.from({length:els.length},(_,i)=>els.item(i))
 function mix(_,a,pct,b){
  const t=Number(pct)/100
  check(t>=0&&t<=1,'Mixing proportion')
  const channel=(hex,i)=>parseInt(hex.slice(i,i+2),16)
  return '#'+[1,3,5].map(i=>Math.round(channel(a,i)*t+channel(b,i)*(1-t)).toString(16).padStart(2,'0')).join('')
 }
 function styleValues(svg,palette){
  return svg.replace(/var\((--zt-[\w-]+)\)/g,(_,key)=>{
   check(palette[key],'Missing token '+key)
   return palette[key].replaceAll('"','&quot;')
  }).replace(/color-mix\(in srgb,\s*(#[\da-f]{6})\s+([\d.]+)%,\s*(#[\da-f]{6})\)/gi,mix)
 }
  const palette=theme==='light'?light:dark
  const markup=styleValues(src,palette)
  const doc=new DOMParser().parseFromString(markup,'image/svg+xml')
  const svg=doc.documentElement
  check(svg.nodeName==='svg'&&svg.getAttribute('id')===view.id&&svg.namespaceURI===ns,'Check SVG identity')
  const {w,h}=view
  svg.setAttribute('data-d3','model')
  svg.setAttribute('viewBox','-12 -12 '+(w+24)+' '+(h+24))
  svg.setAttribute('width',String(2*(w+24)))
  svg.setAttribute('height',String(2*(h+24)))
  svg.setAttribute('style','font-family:'+palette['--zt-sans']+';font-variant-numeric:tabular-nums;color:'+palette['--zt-ink'])
  const targets=asNodes(svg.getElementsByTagName('*'))
  for(const n of targets){
   if(n.hasAttribute('data-pin')||(n.hasAttribute('data-state')&&Number(n.getAttribute('data-state'))!==choice)){
    n.parentNode.removeChild(n)
    continue
   }
   if(n.hasAttribute('data-zt')){
    for(const key of ['role','aria-label','tabindex','data-zt'])n.removeAttribute(key)
    for(const child of asNodes(n.childNodes))if(child.nodeName==='title')n.removeChild(child)
   }
   if(n.hasAttribute('data-state')){n.removeAttribute('display');n.removeAttribute('data-state')}
   if(n.hasAttribute('data-focus')){
    if(choice&&!n.getAttribute('data-focus').split(' ').includes(String(choice)))n.setAttribute('opacity','.21')
    n.removeAttribute('data-focus')
   }
   if(n.nodeName==='use'){
    const id=n.getAttribute('href')
    check(/^#[\w-]+$/.test(id),'Missing local glyph')
    n.setAttributeNS(xlink,'xlink:href',id)
   }
  }
  if(svg.getElementsByTagName('use').length)svg.setAttributeNS('http://www.w3.org/2000/xmlns/','xmlns:xlink',xlink)
  const title=svg.getElementsByTagName('title').item(0)?.textContent
  if(title)svg.setAttribute('aria-label',title)
  const bg=doc.createElementNS(ns,'rect')
  for(const [k,v]of Object.entries({x:-12,y:-12,width:w+24,height:h+24,fill:palette['--zt-paper']}))bg.setAttribute(k,String(v))
  svg.insertBefore(bg,svg.getElementsByTagName('metadata').item(0).nextSibling)
  const result=new XMLSerializer().serializeToString(svg)
  check(!/var\(|color-mix\(|data-zt|data-state|data-pin|data-focus|<script\b|<image\b|<foreignObject\b|role="link"|NaN|undefined|Infinity|\b(?:file|javascript|data):/.test(result),'Check stand-alone SVG '+view.id)
  const ids=new Set([...result.matchAll(/ id="([^"]+)"/g)].map(m=>m[1]))
  for(const [,ref]of result.matchAll(/(?:href="|url\()#([\w-]+)/g))check(ids.has(ref),'Missing glyph or clipping path '+ref)
  return result+'\n'
}

export function figureViewer(){
 const code=fs.readFileSync(new URL('../assets/figure-view.js',import.meta.url),'utf8')
 return code.replace('/*FREEZE_PANEL*/',()=>freezeDrawing.toString()+'\n const diagramPalettes='+JSON.stringify(palettes))
}

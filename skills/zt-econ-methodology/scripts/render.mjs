// Owner: Xingtong Chen
// Render local figures under ZT's own theme. No network or account required.
import { createRequire } from 'node:module'
import fs from 'node:fs'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
import {load,check,location,checkScope,save,unit} from './archive.mjs'
import {diagram} from './diagram.mjs'
import {inspectStrokes} from './strokes.mjs'
import {inspectArrows} from './arrows.mjs'
const require=createRequire(import.meta.url)
const {chromium}=require(process.env.PLAYWRIGHT_CORE||'playwright-core')
const [dir,...args]=process.argv.slice(2)
check(dir,'render.mjs workdir [key ...] [--png] [--strokes]')
const scan=args.includes('--strokes')
const keys=args.filter(x=>!['--png','--strokes'].includes(x))
if(!keys.length) keys.push(...fs.readdirSync(dir).filter(f=>f.endsWith('.figure.json')).map(f=>f.slice(0,-12)))
checkScope(dir,keys.map(k=>unit(k).key))
const frame=fs.readFileSync(fileURLToPath(new URL('../../../src/gui/chart-frame.js',import.meta.url)),'utf8')
const css=frame.split('style.textContent = \x60')[1].split('\x60;')[0]
const figs=keys.map(k=>{
  const spec=load(location(dir,k,'figure.json'))
  const tree=unit(k).key
  const links=[spec.target,...Object.values(spec.refs||{})].map(t=>'[['+tree+'/'+t+']]').join(' ')
  return diagram(tree,links,spec)
})
const browser=await chromium.launch({headless:true})
const issues=[]
const review=[]
const arrows={count:0,matched:0}
try{
  const page=await browser.newPage({viewport:{width:912,height:860},deviceScaleFactor:1})
  await page.route('**/*',r=>r.abort())
  for(const theme of ['light','dark']){
    for(let pos=0;pos<figs.length;pos+=8){
      const set=figs.slice(pos,pos+8)
      await page.setContent('<!doctype html><html data-theme="'+theme+'"><meta charset="utf-8"><style>'+css+
        'body{display:grid;grid-template-columns:448px 448px;gap:8px;background:var(--zt-line);padding:4px}section{background:var(--zt-paper);padding:12px}</style><body>'+
        set.map(f=>'<section>'+f.svg+'</section>').join('')+'</body></html>')
      const out=await page.evaluate(async()=>{
        await document.fonts.ready
        return [...document.querySelectorAll('svg')].map(s=>{
          const bad=[]
          const seen=[]
          // All text comparisons use root viewBox coordinates, including
          // labels whose enclosing groups have their own SVG transforms.
          const toRoot=s.getScreenCTM().inverse()
          for(const t of s.querySelectorAll('text')){
            if(t.closest('g[data-state][display="none"]'))continue
            const local=t.getBBox()
            const m=toRoot.multiply(t.getScreenCTM())
            const points=[0,1,2,3].map(i=>new DOMPoint(local.x+(i%2)*local.width,
              local.y+Math.floor(i/2)*local.height).matrixTransform(m))
            const xs=points.map(p=>p.x),ys=points.map(p=>p.y)
            const x=Math.min(...xs),y=Math.min(...ys)
            const b={x,y,width:Math.max(...xs)-x,height:Math.max(...ys)-y}
            if(!b.width || b.width>Number(t.dataset.w)+2 || b.x<0 || b.y<0 || b.x+b.width>424 || b.y+b.height>s.viewBox.baseVal.height)
              bad.push([t.textContent,b.x,b.width,t.dataset.w])
            for(const prev of seen){
              const q=prev.b
              if(Math.min(b.x+b.width,q.x+q.width)>Math.max(b.x,q.x)+1 &&
                Math.min(b.y+b.height,q.y+q.height)>Math.max(b.y,q.y)+1) bad.push([t.textContent,prev.text])
            }
            seen.push({b,text:t.textContent})
          }
          const link=s.querySelector('[data-zt]')
          const hit=link.getBoundingClientRect()
          if(document.elementFromPoint(hit.x+15,hit.y+16)?.closest('[data-zt]')!==link && hit.y+16<innerHeight) bad.push('link')
          // The desktop GUI shrinks a full print to the reading column. Check the
          // result there as well as the same diagram on a narrow screen.
          const frame=document.createElement('div')
          frame.id='zt-chart'
          frame.style.cssText='position:fixed;left:0;top:0;box-sizing:border-box;transform-origin:top left;z-index:2'
          const copy=s.cloneNode(true)
          frame.append(copy)
          document.body.append(frame)
          for(const [width,scale] of [[860,0.43],[320,1]]){
            frame.style.top='0px'
            frame.style.width=width+'px'
            frame.style.transform='scale('+scale+')'
            const rect=copy.getBoundingClientRect()
            const fill=rect.width/frame.getBoundingClientRect().width
            const node=copy.querySelector('[data-zt]')
            // The host expands the frame to its content height. Emulate
            // scrolling the outer reading column before testing a long SVG.
            const before=node.getBoundingClientRect()
            if(before.bottom>innerHeight) frame.style.top=(innerHeight-before.bottom-8)+'px'
            const button=node.getBoundingClientRect()
            if(fill<0.97 || fill>1 || Math.abs(rect.height-rect.width*copy.viewBox.baseVal.height/424)>1)
              bad.push(['print',width,fill])
            if(document.elementFromPoint(button.x+button.width/2,button.y+button.height/2)?.closest('[data-zt]')!==node)
              bad.push(['target',width])
          }
          frame.remove()
          return [link.dataset.zt,bad]
        })
      })
      out.forEach(([a,bad],i)=>{if(bad.length||a!==set[i].address)issues.push({key:keys[pos+i],theme,bad})})
      if(theme==='light'){
        const paths=await page.evaluate(inspectArrows)
        check(paths.length===set.length,'Missing SVG in arrow scan')
        paths.forEach(({count,matched,issues:bad},i)=>{
          arrows.count+=count
          arrows.matched+=matched
          if(bad.length)issues.push({key:keys[pos+i],arrows:bad})
        })
      }
      if(scan&&theme==='light'){
        const hits=await page.evaluate(inspectStrokes)
        check(hits.length===set.length,'Missing SVG in stroke scan')
        hits.forEach((marks,i)=>{if(marks.length)review.push({key:keys[pos+i],marks})})
      }
      if(args.includes('--png'))await page.screenshot({path:path.join(dir,'preview-'+theme+'-'+pos+'.png'),fullPage:true})
    }
  }
} finally { await browser.close() }
const strokes=scan?keys.length:0
save(path.join(dir,keys.length>100?'layout.json':'layout-subset.json'),{keys,issues,strokes,arrows,review})
console.log(JSON.stringify({figures:keys.length,issues:issues.slice(0,12),strokes,arrows,review:review.slice(0,12)}))
if(issues.length||review.length)process.exitCode=1


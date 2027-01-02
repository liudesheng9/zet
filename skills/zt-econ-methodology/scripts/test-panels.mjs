// Owner: Xingtong Chen
// Inspect both offline surfaces with networking disabled. For each panel
// verify every selection, the enlarged copy and the article's evidence pins.
import {createRequire} from 'node:module'
import {pathToFileURL} from 'node:url'
import assert from 'node:assert/strict'
const {chromium}=createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE||'playwright-core')
const [source,...args]=process.argv.slice(2)
assert.ok(source,'test-panels.mjs EconMethods.html|EconDiagramAtlas.html [--phone] [--export]')
const browser=await chromium.launch({headless:true})
try{
 const phone=args.includes('--phone')
 const page=await browser.newPage({viewport:phone?{width:320,height:774}:{width:1420,height:970},colorScheme:phone?'dark':'light'})
 const faults=[]
 page.on('pageerror',e=>faults.push(e.message))
 await page.route(/^https?:/,r=>{faults.push(r.request().url());return r.abort()})
 await page.goto(pathToFileURL(source).href,{timeout:60000})
 const info=await page.evaluate(()=>({
   reader:typeof rows!=='undefined',n:typeof rows!=='undefined'?rows.length:records.length
 }))
 const report={...info,phone,charts:0,panels:0,choices:0,links:0,zooms:0,transitions:0,exports:0}
 for(let offset=0;offset<info.n;offset+=8){
  const out=await page.evaluate(async({offset,reader,exports})=>{
   const list=reader?rows:records
   const stats={charts:0,panels:0,choices:0,links:0,zooms:0,transitions:0,exports:0}
   const errors=[]
   let currentKey='',id=''
   const expect=(ok,msg)=>{if(!ok)errors.push([currentKey,id,msg])}
   const isActive=n=>n.getAttribute('aria-pressed')==='true'
   const shown=(s,i)=>s.getAttribute('display')===(i?'inline':'none')
   const cite=(area,group,enter)=>{
    const pin=area.querySelector('svg [data-foot] [role=link]')
    if(!reader){
     expect(!area.querySelector('[data-zt],.method-origin'),'unexpected evidence')
     return
    }
    const destinations=[...area.querySelectorAll('.method-origin a')]
    expect(group?.length&&destinations.length===group.length,'evidence count')
    for(const [j,[ref,name]]of group.entries()){
     const a=destinations[j]
     expect(a?.href===zt(ref)&&a?.textContent===name+' ↗'&&a.rel==='noopener'&&a.target==='_blank','evidence name or address')
    }
    if(enter)stats.links+=group.length
    expect(pin.dataset.zt===group[0][0]&&pin.querySelector('title')?.textContent===group[0][1],'footer address')
    let opened
    const old=window.open
    try{
     window.open=(...params)=>{opened=params}
     pin.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}))
    }finally{window.open=old}
    expect(opened?.[0]===zt(group[0][0])&&opened[1]==='_blank'&&opened[2]==='noopener','footer keyboard link')
   }
   const checkState=(area,layer,n,labels)=>{
    const opts=[...area.querySelectorAll('.method-options button')]
    expect(opts.length===labels.length&&opts.every((b,i)=>isActive(b)===(n===i)&&b.textContent===labels[i]),'buttons')
    for(const t of layer.querySelectorAll('[data-state]'))expect(shown(t,Number(t.dataset.state)===n),'state '+n)
    for(const t of layer.querySelectorAll('[data-focus]')){
     const on=!n||t.dataset.focus.split(' ').includes(String(n))
     expect(Number(t.style.opacity)===(on?1:.21),'highlight '+n)
    }
   }
   for(const r of list.slice(offset,offset+8)){
    currentKey=reader?r.label:r.kind
    if(reader){sel=r.label;article()}else view(r.kind)
    const area=document.querySelector(reader?'article.pane figure':'#exhibit figure')
    const svg=area.querySelector('svg')
    if(!svg.dataset.panels)continue
    stats.charts++
    const layers=[...svg.querySelectorAll(':scope > [data-panel]')]
    const tabs=[...area.querySelectorAll('.method-pages button')]
    expect(!reader||layers.length===r.evidence.length,'panel count')
    expect(layers.length===tabs.length||layers.length===1,'tab count')
    for(const [j,l]of layers.entries()){
     id=l.id
     stats.panels++
     tabs[j]?.click()
     expect(layers.every((s,k)=>shown(s,k===j)),'visibility')
     expect(!tabs.length||tabs.every((b,k)=>isActive(b)===(k===j)),'tab')
     const d=JSON.parse(l.dataset.panel)
     expect(svg.viewBox.baseVal.height===d.tall+42,'panel height')
     expect(!tabs.length||tabs[j].textContent===d.tab,'tab label')
     const choices=[...area.querySelectorAll('.method-options button')]
     const group=r.evidence?.[j]
     cite(area,group,true)
     for(const [n,b]of choices.entries()){
      b.click();stats.choices++
      checkState(area,l,n,d.choices)
     }
     expect(choices.length===d.choices.length,'choice count')
     const box=area.getBoundingClientRect()
     if(area.scrollWidth>area.clientWidth+2||box.left < -1||box.right>innerWidth+1||document.documentElement.scrollWidth>innerWidth+2)expect(false,'horizontal overflow')
    }
    // Open on the last panel, then move to the first *inside* the copy.
    // Its source and highlighting must be independent from the original.
    const last=layers.length-1
    area.querySelector('.enlarge').click()
    const dlg=document.getElementById('detail')
    stats.zooms++
    expect(dlg.open,'enlarged')
    const copy=dlg.querySelector('svg')
    const copyLayers=[...copy.querySelectorAll(':scope > [data-panel]')]
    expect(copyLayers.length===layers.length&&shown(copyLayers[last],true),'enlarged copy')
    const ids=new Set([...copy.querySelectorAll('[id]')].map(e=>e.id))
    expect([...ids].every(k=>k.startsWith('detail-')),'copy IDs')
    for(const t of copy.querySelectorAll('[href],[clip-path],[marker-end],[marker-start]')){
     for(const k of ['href','clip-path','marker-end','marker-start']){
      const ref=t.getAttribute(k)?.match(/#([\w-]+)/)?.[1]
      if(ref)expect(ids.has(ref),'clone reference '+ref)
     }
    }
    cite(dlg,r.evidence?.[last])
    const firstButton=dlg.querySelector('.method-pages button')
    if(firstButton){
     firstButton.click();stats.transitions++
     expect(shown(copyLayers[0],true)&&shown(layers[last],true),'independent page')
     cite(dlg,r.evidence?.[0])
     const data=JSON.parse(copyLayers[0].dataset.panel)
     if(data.choices.length){
      dlg.querySelector('.method-options button').click()
      checkState(dlg,copyLayers[0],0,data.choices)
     }
    }
    const save=dlg.querySelector('.save-svg')
    const tools=dlg.querySelector('.tools')
    expect(!save.hidden&&tools.scrollWidth<=tools.clientWidth+1&&save.getBoundingClientRect().right<=innerWidth+1,'save control')
    if(exports){
     // Exercise the actual button and generated Blob, without starting thousands
     // of redundant file-system downloads.
     const proto=HTMLAnchorElement.prototype,click=proto.click,create=URL.createObjectURL
     const seen=new Set()
     try {
      let blob,filename
      proto.click=function(){filename=this.download}
      URL.createObjectURL=file=>{blob=file;return 'blob:null/test'}
      for(const [j,layer]of copyLayers.entries()){
       dlg.querySelectorAll('.method-pages button')[j]?.click()
       const d=JSON.parse(layer.dataset.panel)
       for(let k=0;k<Math.max(1,d.choices.length);k++){
        dlg.querySelectorAll('.method-options button')[k]?.click()
        blob=null;filename=''
        save.click()
        expect(blob&&filename.endsWith('.svg')&&!seen.has(filename),'export name '+j+' '+k)
        if(!blob)continue
        seen.add(filename)
        const xml=await blob.text()
        const doc=new DOMParser().parseFromString(xml,'image/svg+xml')
        const art=doc.documentElement
        expect(art.localName==='svg'&&!doc.querySelector('parsererror')&&art.id===layer.id,'saved XML')
        expect(art.getAttribute('viewBox')===[-12,-12,d.w+24,d.h+24].join(' '),'saved dimensions')
        expect(!doc.querySelector('[data-state],[data-focus],[data-panel],[data-zt],[data-pin],script,image,foreignObject,style')&&!/var\(|color-mix\(|scholar:/.test(xml),'self-contained')
        expect(art.querySelector('metadata')?.textContent==='Owner: Xingtong Chen','SVG attribution')
        const terms=l=>[...l.querySelectorAll('text')].filter(n=>!n.closest('[display="none"]')).map(e=>e.textContent)
        expect(JSON.stringify(terms(layer))===JSON.stringify(terms(art)),'saved values '+j+' '+k)
        const all=new Set([...art.querySelectorAll('[id]')].map(e=>e.id))
        expect(all.size===art.querySelectorAll('[id]').length,'duplicate SVG IDs')
        for(const ref of xml.matchAll(/(?:href="|url\()#([\w-]+)/g))expect(all.has(ref[1]),'missing glyph '+ref[1])
        expect(art.querySelector('rect')?.getAttribute('fill').toLowerCase()===getComputedStyle(document.documentElement).getPropertyValue('--zt-paper').trim().toLowerCase(),'saved palette')
        stats.exports++
       }
      }
     }finally{proto.click=click;URL.createObjectURL=create}
    }
    const closed=new Promise(resolve=>dlg.addEventListener('close',resolve,{once:true}))
    dlg.close()
    await closed
    expect(!dlg.querySelector('svg,.method-options,.method-pages'),'closed')
   }
   return {stats,errors}
  },{offset,reader:info.reader,exports:args.includes('--export')})
  for(const [k,n]of Object.entries(out.stats))report[k]+=n
  faults.push(...out.errors)
 }
 console.log(JSON.stringify({report,faults:faults.length,examples:faults.slice(0,12)}))
 assert.equal(faults.length,0)
}finally{await browser.close()}

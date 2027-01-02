// Owner: Xingtong Chen
// Inspect an export without using live URLs or changing the user's browser.
import {createRequire} from 'node:module'
import fs from 'node:fs'
import path from 'node:path'
import {pathToFileURL} from 'node:url'
import assert from 'node:assert/strict'
const {chromium}=createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE||'playwright-core')
const [filename,shots]=process.argv.slice(2)
assert.ok(filename,'reader-test.mjs file.html [screenshot-directory]')
if(shots)fs.mkdirSync(shots,{recursive:true})
const b=await chromium.launch({headless:true})
try{
 const page=await b.newPage({viewport:{width:1350,height:960},colorScheme:'light'})
 const errors=[]
 page.setDefaultTimeout(4500)
 page.on('pageerror',e=>errors.push(e.message))
 page.on('console',m=>{if(m.type()==='error')errors.push(m.text())})
 await page.route(/^https?:/,r=>r.abort())
 const capture=async name=>{if(shots)await page.screenshot({path:path.join(shots,'reader-'+name+'.png')})}
 await page.goto(pathToFileURL(filename).href)
 await page.waitForSelector('.pane figure svg')
 await capture('desktop')
 const report=await page.evaluate(()=>{
   const bad=[],n=rows.length,main=rows.filter(r=>r.main).length
   let maths=0,links=0,docs=0,previews=0,notes=0,firstCitation=null
   const catalogue=[]
   for(const r of rows){
     sel=r.label;article()
     const t=read.querySelector('.pane')
     const one=s=>t.querySelectorAll(s).length===1
     if(!one('figure svg')||!one('figure svg [data-zt]')||!one('figure button.enlarge')||!one('p.guide')||!one('p.source')||
       !t.querySelector('.source a.doc')||/\[\[|==FIGURE==|^##|\$\$|\]\(scholar:|@\w+19|@\w+20/m.test(t.textContent))bad.push([r.label,'missing'])
     if(document.documentElement.scrollWidth>innerWidth+2)bad.push([r.label,'wide'])
     const refs=[...t.querySelectorAll('.ref.cite')]
     const toggle=read.querySelector('#citations')
     if(toggle.hidden!==!refs.length)bad.push([r.label,'toggle'])
     if(refs.length){
       firstCitation??=r.label
       const orig=document.createElement('div')
       orig.innerHTML=r.body
       const clone=t.cloneNode(true)
       clone.querySelectorAll('.note-no').forEach(n=>n.remove())
       const lines=root=>[...root.querySelectorAll(':scope > p')].map(el=>el.textContent)
       if(JSON.stringify(lines(orig))!==JSON.stringify(lines(clone)))bad.push([r.label,'missing original citation'])
       refs.forEach((node,i)=>{
         if(!node.title||node.querySelector('.note-no').textContent!==String(i+1)||
            !node.getAttribute('aria-label')?.includes(node.title)||node.querySelector('.address').offsetWidth)bad.push([r.label,'citation'])
       })
       toggle.click()
       if(!refs[0].querySelector('.address').offsetWidth||refs[0].querySelector('.note-no').offsetWidth||
         document.documentElement.scrollWidth>innerWidth+2)bad.push([r.label,'expanded'])
       toggle.click()
       notes+=refs.length
     }
     if(r.hasBook){
       if(!read.querySelector('details:not([open]) .on')||read.querySelectorAll('details a').length!==rows.filter(x=>x.key===r.key).length)
         bad.push([r.label,'toc'])
     }
     const buttons=[...t.querySelectorAll('.chartActions a,.chartPair')]
     if(r.atlas){
       const dest=[r.atlas.kind,...r.atlas.pairs.map(p=>'compare/'+p.id)]
       if(buttons.length!==dest.length||!one('.chartActions .enlarge')||buttons.some((a,i)=>
          a.getAttribute('href')!=='EconDiagramAtlas.html#'+dest[i]||a.rel!=='noopener'||a.target!=='_blank'||
          i&&a.querySelector('span')?.textContent!==r.atlas.pairs[i-1].question))bad.push([r.label,'gallery'])
       catalogue.push({label:r.label,title:t.querySelector('figure svg title').textContent,...r.atlas})
     }else if(buttons.length)bad.push([r.label,'unexpected gallery'])
     for(const a of t.querySelectorAll('a')){
       const href=a.getAttribute('href')
       if(buttons.includes(a))continue
       if(a.hasAttribute('aria-haspopup')&&a.dataset.term){
         const d=dictionary.get(a.dataset.term)
         if(!d||!d.name||!d.html||/\[\[|\$[^$]+\$|<script/i.test(d.html))bad.push([r.label,'bad term'])
         previews++
       }
       if(a.classList.contains('doc')){
         if(!href.startsWith(service+'/scholar/file/')||!/^\/scholar\/file\/\d+$/.test(a.pathname))bad.push([r.label,href])
         docs++
       }else{
         if(href.startsWith('#')?!byId.has(hashValue(a.hash)):!href.startsWith(service+'/#/card/'))bad.push([r.label,href])
         links++
       }
     }
     maths+=t.querySelectorAll('math').length
   }
   sel=start;redraw(false,true)
   return {bad,n,main,maths,links,docs,start,previews,heads:dictionary.size,notes,firstCitation,catalogue}
 })
 assert.deepEqual(report.bad,[])
 const {catalogue}=report
 delete report.catalogue
 report.catalogueLinks=catalogue.length
 report.pairLinks=catalogue.reduce((n,r)=>n+r.pairs.length,0)
 if(catalogue.length){
   const file=path.join(path.dirname(filename),'EconDiagramAtlas.html')
   const data=fs.readFileSync(file,'utf8').match(/<script id="data" type="application\/json">([\s\S]*?)<\/script>/)
   assert.ok(data)
   const {records,comparisons}=JSON.parse(data[1])
   assert.equal(records.filter(f=>f.href.startsWith('EconMethods.html#')).length,catalogue.length)
   for(const {label,kind,title,pairs}of catalogue){
     const figure=records.find(f=>f.kind===kind)
     assert.equal(figure.title,title)
     assert.equal(figure.href,'EconMethods.html#'+encodeURIComponent(label))
     assert.deepEqual(pairs,comparisons.filter(p=>p.columns.some(c=>c.kind===kind)).map(({id,question})=>({id,question})))
   }
   const probe=catalogue.find(c=>c.pairs.length)||catalogue[0]
   await page.evaluate(label=>jump(label),probe.label)
   const inspect=async(selector,id)=>{
     const link=page.locator(selector).first()
     await link.evaluate(e=>e.scrollIntoView({block:'center'}))
     const before=await page.evaluate(()=>[sel,scrollY])
     if(id.startsWith('compare/'))await capture('comparison')
     const [dest]=await Promise.all([page.context().waitForEvent('page',{timeout:6500}),link.click()])
     try{
       await dest.waitForURL(pathToFileURL(file).href+'#'+id,{timeout:6500})
       await dest.waitForFunction(k=>typeof current!=='undefined'&&current===k,id,{timeout:6500})
       const turns=await dest.locator(id.startsWith('compare/')?'#compass .full':'#link').evaluateAll(as=>as.map(a=>a.getAttribute('href')))
       assert.ok(turns.includes('EconMethods.html#'+encodeURIComponent(probe.label)))
       assert.equal(await dest.evaluate(()=>window.opener===null),true)
     }finally{await dest.close()}
     assert.deepEqual(await page.evaluate(()=>[sel,scrollY]),before)
   }
   await inspect('.chartActions a',probe.kind)
   if(probe.pairs.length)await inspect('.chartPair','compare/'+probe.pairs[0].id)
   await page.evaluate(()=>jump(start))
 }
 if(report.notes){
   await page.evaluate(label=>jump(label),report.firstCitation)
   await page.locator('#citations').click()
   await capture('citations')
   await page.locator('#citations').click()
   await page.evaluate(()=>jump(start))
 }
 const checkDetail=async name=>{
   const fig=page.locator('.pane figure')
   const target=await fig.locator('[data-zt]').getAttribute('data-zt')
   const expected=await page.locator('p.guide').textContent()
   await fig.locator('button.enlarge').click()
   const modal=page.locator('#detail')
   await modal.waitFor({state:'visible'})
   assert.equal(await modal.locator('[data-zt]').getAttribute('data-zt'),target)
   assert.equal(await modal.locator('details p').textContent(),expected)
   const size=()=>modal.locator('svg').evaluate(el=>el.getBoundingClientRect().width)
   const before=await size()
   await modal.locator('.plus').click()
   assert.ok(await size()>before)
   await modal.locator('summary').click()
   await modal.locator('.fit').click()
   const inside=await modal.locator('.stage').evaluate(s=>s.scrollHeight<=s.clientHeight+2&&s.scrollWidth<=s.clientWidth+2)
   assert.equal(inside,true)
   await capture(name+'-fit')
   await modal.locator('.wide').click()
   await page.keyboard.press('+')
   await capture(name+'-enlarged')
   // Inspect navigation without connecting to the user's ZT service.
   const destination=await modal.locator('[role=link]').evaluate(link=>{
     const old=window.open
     let result
     try{
       window.open=(...args)=>{result=args}
       link.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}))
     }finally{window.open=old}
     return result
   })
   assert.deepEqual(destination,[await page.evaluate(t=>zt(t),target),'_blank','noopener'])
   await page.keyboard.press('Escape')
   await modal.waitFor({state:'hidden'})
   await fig.locator('svg').evaluate(s=>s.dispatchEvent(new MouseEvent('click',{bubbles:true})))
   await modal.locator('.dismiss').click()
   await modal.waitFor({state:'hidden'})
   await page.evaluate(()=>window.scrollTo(0,0))
 }
 await checkDetail('diagram')
 if(report.previews){
   await page.evaluate(()=>{const r=rows.find(r=>r.body.includes('data-term='));jump(r.label)})
   const anchor=page.locator('a[aria-haspopup="dialog"]').first()
   const href=await anchor.getAttribute('href')
   await anchor.click()
   assert.equal(await page.locator('#glossary').isVisible(),true)
   assert.equal(await page.locator('#termZt').getAttribute('href'),href)
   await capture('glossary')
   await page.keyboard.press('Escape')
   assert.equal(await page.locator('#glossary').isVisible(),false)
   await page.evaluate(()=>jump(start))
 }
 const chosen=()=>page.evaluate(()=>sel)
 const probe=await page.evaluate(()=>({first:rows.find(r=>r.label!==start)?.ref||rows[0].ref,
   largest:rows.filter(r=>r.main&&r.hasBook).sort((a,b)=>rows.filter(x=>x.key===b.key).length-rows.filter(x=>x.key===a.key).length)[0]?.label}))
 await page.locator('#q').fill(probe.first)
 assert.equal(await page.locator('#list a').first().count(),1)
 await page.locator('#list a').first().click()
 assert.equal(await page.evaluate(()=>hashValue(location.hash)),await chosen())
 await page.reload()
 assert.equal(await page.evaluate(()=>hashValue(location.hash)),await chosen())
 if(probe.largest){
   await page.locator('#shelf').click()
   await page.locator('#list a[href="#'+encodeURIComponent(probe.largest)+'"]').click()
   assert.ok(await page.locator('details a').count()>=2)
   await capture('book')
   if(await page.locator('.parts a').count()){
     await page.locator('.parts a').first().click()
     assert.equal(await page.locator('.trail a').first().innerText(),'全书总览')
     await page.goBack()
     assert.equal(await chosen(),probe.largest)
   }
   await page.locator('.branchlist summary').click()
   await page.locator('details a').last().click()
   assert.notEqual(await chosen(),probe.largest)
   await page.locator('.branchlist summary').click()
   await page.waitForFunction(()=>{
     const a=document.querySelector('details .on').getBoundingClientRect(),b=document.querySelector('details .entries').getBoundingClientRect()
     return a.top>=b.top-1&&a.bottom<=b.bottom+1
   })
   await capture('toc')
   await page.locator('.branchlist summary').click()
   await page.locator('.trail a').first().click()
   assert.equal(await chosen(),probe.largest)
   await page.locator('#clear').click()
 }
 const paths=await page.evaluate(()=>routes.map(p=>p.steps))
 if(paths.length){
   await page.locator('#routeOpen').click()
   await capture('routes')
   assert.equal(await page.locator('#routeGrid button').count(),paths.length)
   await page.locator('#routeGrid button').first().click()
   assert.equal(await chosen(),paths[0][0][0])
   assert.equal(await page.locator('#list a').count(),paths[0].length)
   await page.locator('#routeNext').click()
   assert.equal(await chosen(),paths[0][1][0])
   await page.reload()
   assert.equal(await page.locator('.learning p').textContent(),paths[0][1][1])
   await page.goBack()
   await page.waitForFunction(key=>sel===key,paths[0][0][0])
   await capture('path')
   await page.locator('#endRoute').click()
   assert.equal(await page.locator('#list a').count(),report.n)
   assert.equal(await page.locator('.learning').count(),0)
   await page.evaluate(()=>jump(start))
 }else assert.equal(await page.locator('#routeOpen').isVisible(),false)
 await page.locator('#tone').click()
 assert.equal(await page.locator('html').getAttribute('data-theme'),'dark')
 await page.setViewportSize({width:390,height:844})
 await capture('dark-phone')
 await checkDetail('diagram-phone')
 await page.locator('#contents').click()
 await page.locator('#q').fill('没有相应的方法卡—空结果')
 assert.equal(await page.locator('#empty').count(),1)
 await page.locator('#clear').click()
 await page.locator('#q').fill(report.start)
 await page.locator('#list a[href="#'+encodeURIComponent(report.start)+'"]').click()
 assert.equal(await page.locator('#left').isVisible(),false)
 if(report.previews){
   await page.evaluate(()=>{const r=rows.find(r=>r.body.includes('data-term='));jump(r.label)})
   await page.locator('a[aria-haspopup="dialog"]').first().click()
   await capture('glossary-phone')
   await page.locator('#termClose').click()
 }
 if(paths.length){
   await page.locator('#routeOpen').click()
   await capture('routes-phone')
   await page.locator('#routeGrid button').last().click()
   assert.equal(await chosen(),paths.at(-1)[0][0])
   await page.locator('#routeNext').click()
   await capture('path-phone')
   await page.locator('#routeBack').click()
   assert.equal(await chosen(),paths.at(-1)[0][0])
   await page.setViewportSize({width:320,height:760})
   for(const [i,steps] of paths.entries()){
     await page.locator('#routeOpen').click()
     await page.locator('#routeGrid button').nth(i).click()
     for(const [j,[key,hint]] of steps.entries()){
       assert.equal(await chosen(),key)
       assert.equal(await page.locator('.learning p').textContent(),hint)
       assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1),true)
       if(j+1<steps.length)await page.locator('#routeNext').click()
     }
   }
   await page.locator('#routeNext').click()
   assert.ok(await page.locator('#routeMenu').isVisible())
   await page.keyboard.press('Escape')
   await page.locator('#contents').click()
   await page.locator('#q').fill(report.start)
   assert.equal(await page.locator('.learning').count(),0)
   await page.locator('#list a[href="#'+encodeURIComponent(report.start)+'"]').click()
   await page.setViewportSize({width:390,height:844})
 }
 report.routes=paths.length
 report.steps=paths.flat().length
 const phone=[]
 for(const width of [390,320]){
  await page.setViewportSize({width,height:width===390?844:760})
  phone.push(...await page.evaluate(()=>{
   reset();shown=rows
   const problems=[]
   for(const r of rows){
     sel=r.label;article()
     if(document.documentElement.scrollWidth>innerWidth+1)problems.push([r.label,innerWidth,document.documentElement.scrollWidth])
   }
   return problems
  }))
 }
 report.phoneWidths=[390,320]
 console.log(JSON.stringify({report,phone,errors}))
 assert.deepEqual(errors,[])
 assert.deepEqual(phone,[])
}finally{await b.close()}

// Owner: Xingtong Chen
import {createRequire} from 'node:module'
import fs from 'node:fs'
import path from 'node:path'
import assert from 'node:assert/strict'
import {pathToFileURL} from 'node:url'
import {examples,template,legacyTemplate,comparisons} from './atlas.mjs'
import {relation} from './relations.mjs'
import {inspectStrokes} from './strokes.mjs'
import {inspectArrows} from './arrows.mjs'
const {chromium}=createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE||'playwright-core')
const [file,shots]=process.argv.slice(2)
assert.ok(file,'atlas-test.mjs file.html [screenshot directory]')
if(shots)fs.mkdirSync(shots,{recursive:true})
const browser=await chromium.launch({headless:true})
try{
 const errors=[],page=await browser.newPage({viewport:{width:1460,height:980},colorScheme:'light'})
 await page.route(/^https?:/,route=>{errors.push(route.request().url());return route.abort()})
 page.on('pageerror',e=>errors.push(e.message))
 page.setDefaultTimeout(6000)
 const image=async label=>{if(shots)await page.screenshot({path:path.join(shots,'atlas-'+label+'.png')})}
 const url=pathToFileURL(file)
 await page.goto(url.href)
 assert.equal(await page.locator('#list a').count(),examples.length)
 await image('wide')
 const report=await page.evaluate(()=>{
  const errors=[]
  for(const r of records){
   view(r.kind)
   const svg=document.querySelector('figure svg'),json=JSON.parse(document.getElementById('json').textContent)
   if(json.kind!==r.kind||json.target!==''||json.guide!==r.guide||svg.querySelector('title').textContent!==r.title||
     svg.querySelector('[data-zt]')||document.querySelector('html').scrollWidth>innerWidth+1)errors.push(r.kind)
   if(r.href&&(!/^(EconMethods|sylla2018alexander)\.html#[a-z0-9._%-]+$/i.test(r.href)||
      !svg.querySelector('[data-read]')||byId('link').getAttribute('href')!==r.href))errors.push(r.href)
  }
  return {n:records.length,linked:records.filter(r=>r.href).length,errors}
 })
 assert.deepEqual(report.errors,[])
 await page.locator('#q').fill('跨过门槛')
 assert.ok(await page.locator('#list a').count()>0)
 await page.locator('#clear').click()
 await page.locator('#topic').selectOption({label:'优化与数学证明'})
 await page.locator('#mode').selectOption({label:'固定推导'})
 await page.locator('#row-cobweb').click()
 assert.equal(await page.evaluate(()=>current),'cobweb')
 await image('chosen')
 await page.locator('figure .enlarge').click()
 assert.equal(await page.locator('#detail details p').textContent(),await page.locator('#guide').textContent())
 await page.locator('#detail .fit').click()
 await page.keyboard.press('Escape')
 await page.locator('#spec summary').click()
 const [packet]=await Promise.all([page.waitForEvent('download'),page.locator('#download').click()])
 assert.equal(packet.suggestedFilename(),'cobweb.figure.json')
 const saved=JSON.parse(fs.readFileSync(await packet.path(),'utf8'))
 assert.equal(saved.kind,'cobweb');assert.equal(saved.target,'')
 await page.reload()
 await page.waitForSelector('#row-cobweb[aria-current]')
 assert.equal(await page.evaluate(()=>current),'cobweb')
 if(report.linked&&await page.locator('#link').isVisible()){
   const href=await page.locator('#link').getAttribute('href')
   await page.locator('[data-read]').click()
   await page.waitForURL(new URL(href,url).href)
   await page.waitForSelector('.pane figure')
   assert.equal(await page.locator('.pane figure title').first().textContent(),saved.title)
   await page.goBack()
 }
 await page.locator('#theme').click()
 await page.setViewportSize({width:390,height:844})
 await image('phone')
 await page.locator('#drawer').click()
 await page.locator('#q').fill('根本不会有这项构图的检索词')
 assert.equal(await page.locator('#list a').count(),0)
 await page.locator('#clear').click()
 await page.locator('#q').fill('票数')
 await image('filter')
 await page.locator('#row-voteshares').click()
 assert.equal(await page.locator('#side').isVisible(),false)
 await page.locator('figure .enlarge').click()
 await page.locator('#detail .plus').click()
 await page.locator('#detail .dismiss').click()
 if(report.linked&&await page.locator('#link').isVisible()){
   const href=await page.locator('#link').getAttribute('href')
   await page.locator('#link').click()
   await page.waitForURL(new URL(href,url).href)
   await page.waitForSelector('#poll')
   await page.goBack()
 }
 await page.setViewportSize({width:320,height:755})
 const bad=await page.evaluate(()=>{
   reset()
   return records.flatMap(r=>{
     view(r.kind);byId('spec').open=true
     return document.documentElement.scrollWidth>innerWidth+1?[r.kind]:[]
   })
 })
 assert.deepEqual(bad,[])
 assert.deepEqual(errors,[])
 // Use a fresh direct URL so no prior single selection can influence the return path.
 const pair=await browser.newPage({viewport:{width:1460,height:980},colorScheme:'light'})
 pair.setDefaultTimeout(7000)
 await pair.route(/^https?:/,r=>{errors.push(r.request().url());return r.abort()})
 pair.on('pageerror',e=>errors.push(e.message))
 const select=id=>pair.waitForFunction(k=>typeof current!=='undefined'&&current===k&&location.hash==='#'+k&&document.querySelector('#list a[aria-current]')?.id==='row-'+k,id)
 const snap=async label=>{if(shots)await pair.screenshot({path:path.join(shots,'atlas-pair-'+label+'.png')})}
 await pair.goto(url.href+'#compare/weights')
 await select('compare/weights')
 assert.equal(await pair.locator('#list a').count(),comparisons.length)
 assert.equal(await pair.locator('#compass figure').count(),2)
 await snap('wide')
 await pair.locator('#two').click()
 await select('blend')
 await pair.locator('#together a').first().click()
 await select('compare/weights')
 await pair.locator('#walk a[rel=next]').click()
 await select('compare/averages')
 assert.equal(await pair.evaluate(()=>scrollY),0)
 await pair.goBack()
 await select('compare/weights')
 await pair.locator('#q').fill('COBWEB 三处出清')
 await select('compare/fixedpoint')
 assert.equal(await pair.locator('#list a').count(),1)
 assert.equal(await pair.locator('#walk a').count(),0)
 await pair.locator('#compass article').last().locator('.enlarge').click()
 assert.equal(await pair.locator('#detail h2').textContent(),template('cobweb').title)
 assert.equal(await pair.locator('#detail details p').textContent(),template('cobweb').guide)
 await pair.locator('#detail .plus').click()
 await pair.keyboard.press('Escape')
 assert.equal(await pair.locator('#detail').isVisible(),false)
 await pair.locator('#compass article').last().locator('.row a').first().click()
 await select('cobweb')
 assert.equal(await pair.locator('#q').inputValue(),'')
 await pair.locator('#two').click()
 await select('compare/fixedpoint')
 assert.equal(await pair.locator('#q').inputValue(),'COBWEB 三处出清')
 await pair.locator('#q').fill('空目录的测试条件')
 assert.ok(await pair.locator('#reset').isVisible())
 assert.equal(await pair.locator('#compass').isVisible(),false)
 await pair.locator('#two').click()
 await select('cobweb')
 await pair.locator('#two').click()
 await select('compare/fixedpoint')
 assert.equal(await pair.locator('#q').inputValue(),'')
 await pair.locator('#topic').selectOption({label:'推导与证明'})
 assert.equal(await pair.locator('#list a').count(),comparisons.filter(p=>p.topic==='推导与证明').length)
 await pair.locator('#clear').click()
 await pair.locator('#theme').click()
 await snap('night')
 await pair.setViewportSize({width:390,height:844})
 await pair.locator('#drawer').click()
 await pair.locator('#q').fill('平均短缺 抵押品')
 await pair.locator('[id="row-compare/shortfall"]').click()
 await select('compare/shortfall')
 assert.equal(await pair.locator('#side').isVisible(),false)
 await snap('narrow')
 await pair.reload()
 await select('compare/shortfall')
 assert.equal(await pair.locator('#list a').count(),comparisons.length)
 const open=pair.locator('#compass article').last()
 if(await open.locator('.full').count()){
   const read=await open.locator('.full').getAttribute('href')
   await open.locator('.enlarge').click()
   await pair.locator('#detail [data-read]').press('Enter')
   await pair.waitForURL(new URL(read,url).href)
   await pair.waitForSelector('.pane figure')
   assert.equal(await pair.locator('.pane figure title').first().textContent(),template('riskspread').title)
   await pair.goBack()
   await select('compare/shortfall')
 }
 await pair.locator('#drawer').click()
 await pair.locator('#q').fill('没有这组图')
 await pair.locator('#clear').click()
 await pair.locator('#drawer').click()
 await pair.evaluate(()=>document.activeElement?.blur())
 await pair.keyboard.press('ArrowRight')
 await select('compare/liquidate')
 await pair.keyboard.press('ArrowLeft')
 await select('compare/shortfall')
 const widths=[1460,1080,969,834,720,390,320]
 let pairedLinks=0
 for(const width of widths){
   await pair.setViewportSize({width,height:940})
   const result=await pair.evaluate(()=>{
     const faults=[]
     let links=0
     for(const r of pairs){
       view(r.kind)
       const columns=[...document.querySelectorAll('#compass article')]
       const bad=message=>faults.push(r.kind+' '+message)
       if(columns.length!==2||byId('question').textContent!==r.question||byId('premise').textContent!==r.intro||byId('inference').textContent!==r.conclusion)bad('text')
       if(document.documentElement.scrollWidth>innerWidth+1)bad('width')
       for(const [i,el]of columns.entries()){
         const col=r.columns[i],fig=figures.get(col.kind),svg=el.querySelector('figure svg')
         if(el.querySelector('.glance').textContent!==col.read||!el.querySelector('h3').textContent.endsWith(col.head)||
            el.querySelector('.guide').textContent!==fig.guide||svg.querySelector('title').textContent!==fig.title)bad('column '+i)
         if(!el.querySelector('.enlarge')||el.querySelector('.row a').getAttribute('href')!=='#'+col.kind)bad('reading '+i)
         if((el.querySelector('.full')?.getAttribute('href')||'')!==fig.href||!!el.querySelector('[data-read]')!==!!fig.href)bad('link '+i)
         if(fig.href)links++
         if(el.scrollWidth>el.clientWidth+1||svg.getBoundingClientRect().width<260)bad('fit '+i)
       }
       const [a,b]=columns.map(v=>v.querySelector('figure').getBoundingClientRect())
       if(innerWidth>=969||innerWidth>700&&innerWidth<=830){
         if(a.right>b.left||Math.abs(a.top-b.top)>1)bad('two columns')
       }else if(a.bottom>b.top)bad('single column')
       const [first,last]=[shown[0]===r,shown.at(-1)===r]
       if(first!==byId('prev').disabled||first===!!byId('walk').querySelector('a[rel=prev]')||
          last!==byId('next').disabled||last===!!byId('walk').querySelector('a[rel=next]'))bad('paging')
     }
     return {faults,links}
   })
   assert.deepEqual(result.faults,[],'Paired reading layout at width '+width+': '+JSON.stringify(result.faults.slice(0,5)))
   if(report.linked===examples.length)assert.equal(result.links,2*comparisons.length)
   if(!report.linked)assert.equal(result.links,0)
   pairedLinks=result.links
 }
 await pair.close()
 assert.deepEqual(errors,[])
 // Force a stroke through a title. An opaque mask must hide it while a
 // translucent background should leave the same collision visible.
 const strokeTest=await browser.newPage()
 const fixture=mask=>'<section><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 424 100">'+
    '<path d="M30 44H260" stroke="#333" stroke-width="3"/>'+mask+
    '<text x="40" y="51" font-size="20">Equal costs</text></svg></section>'
 const mask='<rect x="35" y="15" width="200" height="50" fill="white"'
 await strokeTest.setContent(fixture('')+fixture(mask+'/>')+fixture(mask+' opacity=".1"/>'))
 const result=await strokeTest.evaluate(inspectStrokes)
 assert.deepEqual(result.map(v=>v.length),[1,0,1])
 assert.ok(result[0][0].overlap>1)
 // Exercise inputs that put the control group on the long side or the
 // estimate and error bars close to zero. These variants are test data.
 const variants=[...['-0.5~0.125','-0.1~0.1','-0.1~0.5','-1~0.05','-0.05~1'].map(v=>['regimediff',2,v]),
    ...['0.001','0.0134','0.025','0.15','0.002'].map(v=>['skillgap',7,v])]
 const html=variants.map(([kind,i,v])=>{
   const spec=legacyTemplate(kind)
   spec.parts[i]=v
   return '<section>'+relation(spec,'example').svg+'</section>'
 }).join('')
 const css=await page.evaluate(()=>getComputedStyle(document.documentElement).getPropertyValue('--zt-sans'))
 await strokeTest.setContent('<style>:root{--zt-sans:'+css+'}body{font-family:var(--zt-sans)}</style>'+html)
 const strokes=await strokeTest.evaluate(inspectStrokes)
 const bounds=await strokeTest.evaluate(()=>[...document.querySelectorAll('section>svg')].map(s=>{
   const seen=[],issues=[]
   for(const t of s.querySelectorAll('text')){
     const b=t.getBBox()
     if(b.x<0||b.y<0||b.x+b.width>s.viewBox.baseVal.width||b.y+b.height>s.viewBox.baseVal.height)issues.push(t.textContent)
     for(const a of seen)if(a.x<b.x+b.width-1&&b.x<a.x+a.width-1&&a.y<b.y+b.height-1&&b.y<a.y+a.height-1)issues.push(t.textContent)
     seen.push(b)
   }
   return issues
 }))
 assert.equal(strokes.length,variants.length)
 for(const [i,v]of variants.entries()){
   assert.deepEqual(strokes[i],[],v.join(' ')+JSON.stringify(strokes[i]))
   assert.deepEqual(bounds[i],[],v.join(' ')+JSON.stringify(bounds[i]))
 }
 // A direction error does not change label bounds. Check both ends of
 // one path, a backwards head and the terminal tangent of a curve.
 const head=(x,y,d)=>'<g transform="translate('+x+' '+y+') rotate('+d+')"><path d="M0 0L-8 -4L-6 0L-8 4Z"/></g>'
 const arrow=(d,h)=>'<section><svg viewBox="0 0 424 100"><path d="'+d+'"/>'+h+'</svg></section>'
 await strokeTest.setContent(arrow('M20 88V10',head(20,10,-90)+head(20,88,90))+
   arrow('M20 88V10',head(20,10,90))+
   arrow('M25 85Q225 85 225 25',head(225,25,-90))+
   arrow('M25 85Q225 85 225 25',head(225,25,0))+
   arrow('M25 85H220M120 85V20',head(225,85,0)+head(120,17,-90))+
   arrow('M25 85H220M120 85V20',head(225,85,-90))+
   arrow('M25 85H220',head(153,85,0))+
   arrow('M25 85H229L231 85',head(231,85,0)))
 const before=await strokeTest.content()
 const arrows=await strokeTest.evaluate(inspectArrows)
 assert.deepEqual(arrows.map(r=>[r.count,r.matched,r.issues.length]),
   [[2,2,0],[1,1,1],[1,1,0],[1,1,1],[2,2,0],[1,1,1],[1,0,0],[1,1,0]])
 assert.equal(await strokeTest.content(),before)
 // Check every published arrowhead, including arrows in bracketed subpaths.
 const svgs=await page.evaluate(()=>records.map(r=>[r.kind,r.svg]))
 let heads=0
 for(let i=0;i<svgs.length;i+=16){
   const group=svgs.slice(i,i+16)
   await strokeTest.setContent(group.map(([,svg])=>'<section>'+svg+'</section>').join(''))
   const checked=await strokeTest.evaluate(inspectArrows)
   assert.equal(checked.length,group.length)
   for(const [j,h] of checked.entries()){
     const kind=group[j][0]
     assert.deepEqual(h.issues,[],kind)
     assert.equal(h.matched,h.count,'Unmatched arrowhead in '+kind)
     heads+=h.matched
   }
 }
 assert.ok(heads>0)
 await strokeTest.close()
 console.log(JSON.stringify({...report,narrow:bad,pairs:comparisons.length,pairedLinks,widths,variants:variants.length,strokeFixtures:result.length,arrowFixtures:arrows.length,heads}))
}finally{await browser.close()}

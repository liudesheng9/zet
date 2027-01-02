// Owner: Xingtong Chen
// Decode the actual files and test the local index with all remote requests disabled.
import fs from 'node:fs'
import path from 'node:path'
import {createRequire} from 'node:module'
import {pathToFileURL} from 'node:url'
import assert from 'node:assert/strict'
const {chromium}=createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE||'playwright-core')
const [folder,proof]=process.argv.slice(2)
assert.ok(folder,'test-album.mjs <album-directory> [screen-proof-directory]')
const index=pathToFileURL(path.join(folder,'索引.html')).href
const all=JSON.parse(fs.readFileSync(path.join(folder,'manifest.json'),'utf8'))
const files=all.rows.flatMap(r=>r.pages.flatMap(p=>['light','dark'].map(theme=>({...p,file:p[theme]}))))
assert.equal(files.length,all.files)
assert.equal(files.length,all.pages*2)
assert.equal(all.rows.length,all.studies)
assert.equal(new Set(files.map(x=>x.file)).size,files.length)
const browser=await chromium.launch({headless:true})
const errors=[]
if(proof)fs.mkdirSync(proof,{recursive:true})
try{
 const page=await browser.newPage({viewport:{width:1440,height:998},colorScheme:'light'})
 await page.route(/^https?:/,r=>{errors.push(r.request().url());return r.abort()})
 page.on('pageerror',e=>errors.push(e.message))
 await page.goto(index)
 assert.deepEqual(await page.evaluate(()=>JSON.parse(document.getElementById('data').textContent)),all)
 for(let j=0;j<files.length;j+=20){
  const batch=files.slice(j,j+20).map(x=>{
   assert.match(x.file,/^[\w.-]+\.svg$/)
   return {...x,svg:fs.readFileSync(path.join(folder,'svg',x.file),'utf8')}
  })
  const bad=await page.evaluate(async batch=>{
   const reports=[]
   await Promise.all(batch.map(async({file,svg,w,h,title})=>{
    const doc=new DOMParser().parseFromString(svg,'image/svg+xml')
    const check=(ok,what)=>{if(!ok)reports.push(file+' '+what)}
    check(!doc.querySelector('parsererror,script,image,foreignObject,[data-zt],[data-pin],[data-state],[data-focus]'),'external content, parser or inactive layer')
    check(doc.documentElement.dataset.d3==='model'&&doc.querySelector('metadata')?.textContent==='Owner: Xingtong Chen','origin')
    check(doc.querySelector('title')?.textContent===title,'heading')
    check(!/color-mix\(|\bvar\(|(?:file|javascript):|scholar:/.test(svg),'unresolved style or link')
    const ids=[...doc.querySelectorAll('[id]')].map(n=>n.id)
    check(new Set(ids).size===ids.length,'duplicate id')
    for(const node of doc.querySelectorAll('use')){
     const target=node.getAttribute('href')
     check(target?.startsWith('#')&&target===node.getAttributeNS('http://www.w3.org/1999/xlink','href')&&doc.getElementById(target.slice(1)),'formula glyph')
    }
    for(const [,id] of svg.matchAll(/url\(#([\w-]+)\)/g))check(doc.getElementById(id),'clip or marker')
    const image=new Image()
    image.src='svg/'+file
    try{await image.decode()}catch{reports.push(file+' decode failure')}
    check(image.naturalWidth===2*(w+24)&&image.naturalHeight===2*(h+24),'size')
   }))
   return reports
  },batch)
  errors.push(...bad)
 }
 const embeddedErrors=await page.evaluate(async()=>{
  const bad=[]
  for(const r of rows){
   const drawings=await unpack(r.label)
   for(const p of r.pages)for(const key of ['light','dark']){
    const file=p[key],content=drawings[file]
    if(!content?.includes('data-d3="model"')||!content.includes('Owner: Xingtong Chen'))bad.push(file)
   }
  }
  return bad
 })
 assert.deepEqual(embeddedErrors,[])
 const find=all.rows.find(r=>r.kind==='cobweb')||all.rows[0]
 await page.fill('#q',find.kind)
 await page.locator('#list a[data-label="'+find.label+'"]').click()
 await page.waitForFunction(k=>current.label===k,find.label)
 await page.keyboard.press('ArrowRight')
 await page.waitForFunction(()=>index===1)
 await page.evaluate(()=>document.getElementById('image').decode())
 const downloadable=async file=>{
  await page.waitForFunction(f=>document.getElementById('download').download===f&&document.getElementById('download').href.startsWith('blob:'),file)
  const [download]=await Promise.all([page.waitForEvent('download',{timeout:5000}),page.click('#download')])
  assert.equal(download.suggestedFilename(),file)
  assert.ok(fs.readFileSync(await download.path()).equals(fs.readFileSync(path.join(folder,'svg',file))))
 }
 await downloadable(find.pages[1].light)
 await page.fill('#q','')
 await page.selectOption('#cat',{label:find.subjects[0]})
 assert.equal(await page.locator('#list a').count(),all.rows.filter(r=>r.subjects.includes(find.subjects[0])).length)
 await page.selectOption('#cat','')
 if(proof)await page.screenshot({path:path.join(proof,'desktop.png')})
 await page.click('#theme')
 await page.reload()
 await page.waitForFunction(k=>index===1&&current.label===k,find.label)
 await page.waitForFunction(f=>document.getElementById('download').download===f,find.pages[1].light)
 await page.setViewportSize({width:320,height:780})
 await page.click('#theme')
 await page.click('#toggle')
 await page.fill('#q','---no-such-result---')
 assert.equal(await page.locator('#list a').count(),0)
 await page.fill('#q',find.label)
 await page.locator('#list a[data-label="'+find.label+'"]').click()
 await page.locator('#tabs button').last().click()
 await page.waitForFunction(()=>index===current.pages.length-1)
 assert.equal(await page.getAttribute('#toggle','aria-expanded'),'false')
 await downloadable(find.pages.at(-1).dark)
 await page.evaluate(()=>document.getElementById('image').decode())
 if(proof)await page.screenshot({path:path.join(proof,'mobile.png'),fullPage:true})
 for(const size of [320,390,872,1200]){
  await page.setViewportSize({width:size,height:780})
  const bad=await page.evaluate(()=>{
   const bad=[]
   for(const r of rows){
    selectStudy(r.label,1)
    if(current.label!==r.label)throw Error(r.label)
    if(document.documentElement.scrollWidth>innerWidth+1||
     [...document.querySelectorAll('nav button,#heading,#meta,#title,figure')].some(n=>n.scrollWidth>n.clientWidth+1))bad.push(r.label)
   }
   return bad
  })
  if(bad.length)errors.push([size,bad])
 }
 console.log(JSON.stringify({files:files.length,studies:all.studies,widths:[320,390,872,1200],downloads:2,errors:errors.slice(0,12)}))
 assert.equal(errors.length,0)
}finally{await browser.close()}

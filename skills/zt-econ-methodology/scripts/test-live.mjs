// Owner: Xingtong Chen
// Exercise the actual ZT web reader after auditing. No card or selection state
// is written to the archive. Use a separate headless browser for the checks.
import fs from 'node:fs'
import path from 'node:path'
import assert from 'node:assert/strict'
import {createRequire} from 'node:module'
import {load,save,plan,withArchive,cards,check,location,checkScope} from './archive.mjs'
import {modelKinds,modelAsset} from './models.mjs'
import {digest} from './note.mjs'
import {diagram} from './diagram.mjs'
import {panelEvidence} from './reader.mjs'
const [work,dest,...args]=process.argv.slice(2)
const shots=args.includes('--shots'),labels=args.filter(s=>s!=='--shots')
check(work&&dest&&(!labels.includes('--all')||labels.length===1)&&labels.length,
 'test-live.mjs <workdir> <proof-dir> <label ...|--all> [--shots]')
const audit=load(path.join(work,'audit.json'))
check(!audit.issues.length&&!audit.missing.length&&!audit.blockedReceipts.length&&audit.start_revision===audit.end_revision,
 'First run a clean full audit')
const all=labels[0]==='--all'
const selection=audit.rows.filter(r=>modelKinds.includes(r.kind)&&(all||labels.includes(r.label)))
check(selection.length&&(all||selection.length===labels.length)&&new Set(labels).size===labels.length,'Choose audited local D3 labels')
const origin='http://127.0.0.1:4717'
const {chromium}=createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE||'playwright-core')
const keys=selection.map(r=>r.key)
async function verify(call){
 const env=await plan(call,work)
 check(audit.box===env.archive_identity.id,'Archive changed')
 const allowed=new Set(env.writable.map(t=>t.root))
 checkScope(work,keys)
 check(keys.every(k=>allowed.has(k)),'Tree scope changed')
 const entries=await cards(call,selection.map(r=>r.address),'full')
 const items=entries.map((c,i)=>{
  const r=selection[i]
  check(r.card_id===c.card_id&&r.address===c.address&&r.hash===digest(c.body)&&r.title===c.title&&
   r.parent===c.parent?.address&&c.tree===r.key&&c.workspace==='agent'&&!c.lock&&!c.outbound.some(a=>a.broken),
   'Card changed since audit '+r.label)
  const spec=load(location(work,r.label,'figure.json')),asset=modelAsset(r.kind)
  const {native}=diagram(r.key,c.body,spec)
  check(spec.kind===r.kind&&native&&c.body.includes(native),'Changed chart '+r.label)
  const tree=load(location(work,r.key))
  const ref=new Map(tree.titles.map(([suffix,title])=>[r.key+'/'+suffix,title]))
  const links=panelEvidence(native,r.key,ref,c.outbound)
  check(links.length===asset.views.length,'Incomplete evidence '+r.label)
  return {r,views:asset.views,links}
 })
 const evidence=new Map(items.flatMap(it=>it.links.flat()))
 for(const c of await cards(call,[...evidence.keys()]))check(c.title===evidence.get(c.address),'Renamed evidence '+c.address)
 return items
}
const items=await withArchive(verify)
const browser=await chromium.launch({headless:true})
const warnings=[],failed=[]
const summary={cards:0,panels:0,choices:0,links:0,failed}
const head=(addr,title)=>({addr,pieces:title.split(/\$[^$]*\$/).map(t=>t.trim()).filter(Boolean)})
const sameHeading=({addr,pieces})=>{
 const title=document.querySelector('#reader .card-head h1')?.textContent
 return title&&decodeURIComponent(location.hash)==='#/card/'+addr&&pieces.every(s=>title.includes(s))
}
const center=el=>el.scrollIntoView({block:'center',behavior:'instant'})
try{
 fs.mkdirSync(dest,{recursive:true})
 const page=await browser.newPage({viewport:{width:1536,height:1070},deviceScaleFactor:1})
 page.setDefaultTimeout(22000)
 await page.route(/^https?:/,route=>{
  const req=route.request(),u=new URL(req.url())
  if(u.origin===origin&&(['GET','HEAD'].includes(req.method())||
    req.method()==='POST'&&u.pathname==='/api/connection'))return route.continue()
  warnings.push([req.method(),u.pathname])
  return route.abort()
 })
 page.on('pageerror',e=>warnings.push(e.message))
 const sheet=page.frameLocator('iframe.chart-sheet-frame')
 for(const {r,views,links}of items){
  const {address,title,label,hash}=r
  const log={label,address,hash,ok:false,links:[],picks:[],issues:[]}
  const filepath=location(dest,label,'live.json')
  const shot=tag=>page.screenshot({path:location(dest,label,tag+'.png'),animations:'disabled'})
  warnings.length=0
  checkScope(work,[r.key])
  try{
   await page.goto('about:blank')
   for(const [j,v]of views.entries()){
    for(const [k,[addr,target]]of links[j].entries()){
     await page.goto(origin+'/#/card/'+encodeURIComponent(address))
     await page.waitForFunction(sameHeading,head(address,title))
     const inline=page.frameLocator('#reader iframe.zt-chart-frame').first()
     await page.locator('#reader iframe.zt-chart-frame').first().evaluate(center)
     await inline.locator('section[data-part] svg').first().waitFor()
     assert.equal(await inline.locator('section[data-part]').count(),views.length)
     const open=page.locator('#reader figure.zt-print[role=button]').first()
     await open.evaluate(center)
     if(shots&&!j&&!k)await shot('inline')
     await open.click({position:{x:23,y:24}})
     await sheet.locator('section.zt-part-on svg').waitFor()
     await page.getByText(v.tab,{exact:true}).first().click()
     const panel=sheet.locator('section.zt-part-on').filter({has:sheet.locator('svg#'+v.id)})
     await panel.locator('svg#'+v.id).waitFor()
     assert.equal(await panel.getAttribute('data-part'),v.tab)
     const opts=panel.locator('.zm-pick label')
     assert.equal(await opts.count(),v.choices.length)
     if(shots&&!k)await shot('page'+(j+1))
     if(!k)for(const [n,name]of v.choices.entries()){
      const node=opts.nth(n)
      assert.equal((await node.textContent()).trim(),name)
      await node.click()
      const info=await panel.evaluate(el=>({
       index:el.querySelector('input:checked')?.value,
       visible:[...el.querySelectorAll('g[data-state]')].filter(g=>getComputedStyle(g).display!=='none').map(g=>g.dataset.state),
       missing:[...el.querySelectorAll('use')].filter(g=>!el.querySelector(g.getAttribute('href'))).length,
       haveLayers:!!el.querySelector('[data-state]')
      }))
      assert.equal(+info.index,n)
      assert.deepEqual(info.visible,info.haveLayers?[String(n)]:[])
      assert.equal(info.missing,0)
      log.picks.push([j,n,name])
     }
     const targets=await panel.locator('[data-zt]').evaluateAll(ns=>[...new Set(ns.map(n=>n.dataset.zt))])
     assert.deepEqual(targets,links[j].map(s=>s[0]))
     await panel.locator('[data-zt="'+addr+'"]').first().click()
     await page.waitForFunction(sameHeading,head(addr,target))
     log.links.push([j,addr,target])
     await page.keyboard.press('Escape')
     await page.locator('iframe.chart-sheet-frame').waitFor({state:'hidden'})
    }
   }
   log.ok=!warnings.length
  }catch(e){
   warnings.push(e.stack.slice(0,680))
   if(shots)await shot('failed').catch(()=>{})
  }
  log.issues=warnings.slice()
  save(filepath,log)
  if(!log.ok)failed.push(label)
  else{
   summary.cards++;summary.panels+=views.length
   summary.choices+=log.picks.length;summary.links+=log.links.length
  }
  console.log(label,log.ok?'ok':JSON.stringify(log.issues).slice(0,260))
 }
}finally{await browser.close()}
await withArchive(verify)
console.log(JSON.stringify(summary))
if(failed.length)process.exitCode=1

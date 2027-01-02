// Owner: Xingtong Chen
// A single study or a batch. Render and inspect each radio choice in both
// themes, and exercise the native chart stylesheet down to phone widths.
import fs from 'node:fs'
import path from 'node:path'
import assert from 'node:assert/strict'
import {fileURLToPath} from 'node:url'
import {modelKinds,modelAsset} from './models.mjs'
import {digest} from './note.mjs'
import {locate,lint} from './figures/model-kit.mjs'
const {chartPage}=await import(locate('kit/page.mjs'))
const {launch}=await import(locate('kit/browser.mjs'))
const {audit,closeQa}=await import(locate('kit/qa.mjs'))
const themes=['light','dark']
const styles=[860,390,320]
function states({views,chart}){
 const choices=views.flatMap(({id,choices,initial})=>choices.map((name,index)=>({id,name,index})).filter(c=>c.index!==initial))
 return choices.map(({id,index})=>({name:id+'-'+index,
  src:chart.replace(/<input\b[^>]+>/g,t=>!t.includes('name="'+id+'"')?t:t.includes('value="'+index+'"')?t.replace('>',' checked>'):t.replace(' checked',''))}))
}
function testControls(views){
 const picks=[]
 for(const {id,choices,initial}of views){
  const svg=document.getElementById(id),root=svg.closest('[data-part]')
  const buttons=Array.from(root.querySelectorAll('input[type=radio]'))
  if(buttons.length!==choices.length||buttons.length&&!buttons[initial].checked)throw Error(id+' bad initial control')
  if(svg.getBoundingClientRect().width<=0||root.scrollWidth>root.clientWidth+1)throw Error(id+' overflow')
  for(const node of svg.querySelectorAll('use'))if(!svg.querySelector(node.getAttribute('href')))throw Error(id+' missing glyph')
  const groups=Array.from(svg.querySelectorAll('[data-state]'))
  const focus=Array.from(svg.querySelectorAll('[data-focus]'))
  for(const [i,input]of buttons.entries()){
   const option=input.closest('label')
   if(option.textContent.trim()!==choices[i]||!option.getBoundingClientRect().width)throw Error(id+' label mismatch')
   option.click()
   const visible=groups.filter(g=>getComputedStyle(g).display!=='none')
   if(!input.checked||visible.some(g=>Number(g.dataset.state)!==i)||groups.length&&visible.length!==1)
    throw Error(id+' wrong state '+i)
   if(focus.length&&i&&focus.every(n=>!n.dataset.focus.split(' ').includes(String(i))))
    throw Error(id+' empty focus '+i)
   if(!focus.length&&!groups.length)throw Error(id+' choice without graphics')
   if(root.scrollWidth>root.clientWidth+1)throw Error(id+' option overflow')
   picks.push({id,choice:choices[i]})
  }
 }
 return picks
}
export async function reviewModels(kinds,out,{subdirs=true,reuse=false,shots=true}={}){
 assert.ok(kinds.length&&out&&kinds.every(k=>modelKinds.includes(k)),'check-model.mjs <kind[,kind...]|--all> <output directory>')
 const browser=await launch()
 const results=[]
 try{
  const page=await browser.newPage()
  let errors=[]
  page.on('pageerror',e=>errors.push(String(e)))
  await page.setRequestInterception(true)
  page.on('request',r=>{
   if(/^https?:/.test(r.url()))errors.push(r.url())
   r.abort()
  })
  for(const kind of kinds){
   const asset=modelAsset(kind)
   const {chart,views}=asset
   assert.deepEqual(lint(chart,{model:views.length>=3}),[])
   const folder=subdirs?path.join(out,kind):out
   const proof=path.join(folder,'checks.json')
   const hash=digest(chart)
   if(reuse&&fs.existsSync(proof)){
    const {summary}=JSON.parse(fs.readFileSync(proof,'utf8'))
    if(summary.hash===hash&&summary.shots===shots&&!summary.errors.length&&!summary.faults.length){
     results.push(summary)
     continue
    }
   }
   const variants=states(asset),checks=[],clicks=[]
   errors=[]
   checks.push(...await audit([{name:kind,src:chart}],{out:folder,themes,solo:true,shots}))
   if(variants.length)checks.push(...await audit(variants,{themes,shots:false}))
   for(const width of styles){
    await page.setViewport({width,height:950})
    for(const theme of themes){
     await page.setContent(chartPage(chart,theme),{waitUntil:'load'})
     try{
      const found=await page.evaluate(testControls,views)
      clicks.push(...found.map(q=>({width,theme,...q})))
     }catch(e){errors.push([width,theme,e.message])}
    }
   }
   const faults=checks.flatMap(({name,theme,faults})=>faults.map(f=>({name,theme,...f})))
   const summary={kind,hash,shots,renderings:checks.length,clicks:clicks.length,errors,faults}
   fs.writeFileSync(proof,JSON.stringify({summary,checks,clicks},null,1)+'\n')
   console.log(JSON.stringify(summary))
   results.push(summary)
  }
 }finally{await browser.close();await closeQa()}
 return results
}
if(process.argv[1]&&fs.realpathSync(process.argv[1])===fileURLToPath(import.meta.url)){
 const [name,out,...args]=process.argv.slice(2)
 const list=name==='--all'?modelKinds:name?.split(',')||[]
 const results=await reviewModels(list,out,{subdirs:list.length>1,reuse:args.includes('--reuse'),shots:!args.includes('--no-shots')})
 assert.deepEqual(results.filter(v=>v.errors.length||v.faults.length).map(v=>v.kind),[])
}

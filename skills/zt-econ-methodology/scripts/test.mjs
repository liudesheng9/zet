// Owner: Xingtong Chen
import test from 'node:test'
import './study-test.mjs'
import assert from 'node:assert/strict'
import os from 'node:os'
import fs from 'node:fs'
import path from 'node:path'
import {compile,operation,mathCount,compare} from './note.mjs'
import {diagram,illustrate} from './diagram.mjs'
import {unit,plan,checkScope} from './archive.mjs'
import {embedded,inline,definition,exportReader,readingPaths} from './reader.mjs'
import {auditArchive} from './audit.mjs'
import {examples,validateAtlas,findExamples,template,legacyTemplate,atlasHTML,comparisons,findComparisons,validateComparisons,catalogueIndex} from './atlas.mjs'
import {revise,extraEvidence} from './revise.mjs'
import {market,trial,choice} from './figures/market.mjs'
import {verifyModel} from './models.mjs'
import {authoredFingerprint} from '../../zt-original-text-subtree/scripts/lib.mjs'
import {digest} from './note.mjs'

const data={key:'study',rootId:'root',titles:[['2','分组','idea','a'],['3','对照组','term','b']],
  hash:'source',md:21,docs:[{id:20,label:'PDF'},{id:21,label:'原文 Markdown'}]}
const fig={kind:'flow',title:'比较之前',parts:['分组~抽签','跟踪~两年','计算~工资差'],
  target:'2',lesson:'随机分组后再算工资差',guide:'假设两个工人同时申请培训。研究者用抽签来决定谁先参加，再观察两个人的工资。'}
const raw='# 先抽签再比较\n\n谁先得到培训名额？\n\n## 分组\n\n培训名额的分配对应 [[2]]。观察[[对照组]]的工资 $x_1$。\n\n定位：表一'
test('the D3 illustration re-solves shares, pricing and concentrated moments at every trial',()=>{
  const all=Array.from({length:201},(_,i)=>trial(i/100))
  const near=(x,y,tol=1e-8)=>assert.ok(Math.abs(x-y)<tol,x+' vs '+y)
  const dot=(v,w)=>v.reduce((sum,x,j)=>sum+x*w[j],0)
  const {x,s,p,alpha,y}=market
  const outside=1-s.reduce((a,b)=>a+b,0)
  const z=[x.map(()=>1),x,x.map((_,j)=>x[j^1])]
  const moments=v=>z.map(a=>dot(v,a)/v.length)
  for(const t of all){
    assert.ok(t.history.at(-1).max<1e-10&&t.history.at(-2).max>=1e-10)
    for(let j=0;j<s.length;j++){
      if(t.sigma===0)near(t.delta[j],Math.log(s[j]/outside)-alpha*Math.log1p(-p[j]/y))
      near(t.share[j],s[j],1e-10)
      near(dot(t.D[j],t.margin),s[j])
      assert.ok(t.margin[j]>0&&t.cost[j]>0)
      near(t.cost[j]+t.margin[j],p[j])
      for(let k=0;k<s.length;k++)if((k>>1)!==(j>>1))assert.equal(t.D[j][k],0)
    }
    for(const [side,lhs]of [[t.demand,t.delta],[t.supply,t.cost.map(Math.log)]]){
      const g=moments(lhs.map((v,j)=>v-side.coef[0]-x[j]*side.coef[1]))
      near(dot(g,g),side.q)
      for(const col of z.slice(0,2))near(dot(g,moments(col)),0)
    }
    near(t.q,t.demand.q+t.supply.q)
  }
  const best=all.reduce((a,b)=>a.q<b.q?a:b)
  near(best.sigma,.94)
  near(best.q*1e5,2.022,.0005)
  assert.deepEqual([all[0],all[100]].map(v=>v.history.length-1),[20,32])
  for(const [t,diversion]of [[all[0],8.25],[all[100],9.86]]){
    near(-100*t.D[1][0]/t.D[1][1],diversion,.005)
    // Differentiate independently by repricing without calling the inverter.
    const h=.0001
    for(let j=0;j<p.length;j++){
      const at=eps=>choice(t.delta,t.sigma,{...market,p:p.map((v,l)=>v+(j===l?eps:0))}).share
      const up=at(h),down=at(-h)
      for(const k of [j,j^1])near((up[k]-down[k])/(2*h),-t.D[j][k])
    }
  }
  near(100*all[100].prob[0][1],.03,.005)
  near(100*all[100].prob[1][1],5.97,.005)
})
test('the Model chart binds every tab to reviewed evidence and protects its geometry',()=>{
  const spec={...template('sharefit'),target:'2',refs:{invert:'4',price:'5',moments:'6',search:'2',derivatives:'7'}}
  const links=['2','4','5','6','7'].map(k=>'[[study/'+k+']]').join(' ')
  const {native,svg}=diagram('study',links,spec)
  assert.equal((native.match(/<section class="zpart" data-part=/g)||[]).length,3)
  assert.equal((native.match(/data-zt="study\//g)||[]).length,7)
  assert.equal((native.match(/data-axis-scale="(?:x|y)"/g)||[]).length,4)
  assert.equal((native.match(/<input type="radio"/g)||[]).length,16)
  assert.equal((svg.match(/ data-panel="/g)||[]).length,3)
  assert.ok(!/<script|foreignObject|\[\[|data-zt="@/.test(native))
  assert.throws(()=>diagram('study','[[study/2]]',spec),/each Model evidence/)
  assert.throws(()=>diagram('study',links,{...spec,parts:spec.parts.slice(1)}),/Redraw/)
  assert.throws(()=>diagram('study',links,{...spec,refs:{...spec.refs,search:'elsewhere/2'}}),/evidence roles/)
  const asset=JSON.parse(fs.readFileSync(new URL('../assets/models/sharefit.json',import.meta.url),'utf8'))
  for(const insert of ['<script>bad</script>','<image href="x"/>','<use href="#absent"/>','<g onclick="no()"/>'])
    assert.throws(()=>verifyModel({...asset,chart:asset.chart.replace('</svg>',insert+'</svg>')}))
})
test('a revision may only add explicit, same-tree Model citations and cannot drop old links',()=>{
  const c={tree:'study',address:'study/1|a',body:'[[study/2]]',outbound:[{address:'study/2'}]}
  const spec={kind:'sharefit',refs:{invert:'4'}}
  const note={body:'[[study/2]] [[study/4]] <g data-zt="study/4"></g>',used:new Map([['study/4','id']])}
  assert.throws(()=>extraEvidence(c,note,spec))
  assert.deepEqual(extraEvidence(c,note,spec,true),['study/4'])
  for(const body of [note.body.replace('[[study/2]]',''),note.body.replace('data-zt','data-view'),
    note.body+' [[elsewhere/4]]',note.body+' [[study/3]]',note.body+' [[name@study/4]]'])
    assert.throws(()=>extraEvidence(c,{...note,body},spec,true))
})
test('writing instructions stay outside article and figure text',()=>{
  for(const phrase of ['请按用户要求重画','按你刚才的要求','不要老是用四字词语','把这条写进skill','SVG使用D3']){
    assert.throws(()=>compile(data,raw.replace('谁先得到',phrase+'谁先得到'),new Map(),fig),/editing instructions/)
    assert.throws(()=>compile(data,raw,new Map(),{...fig,guide:fig.guide+phrase}),/editing instructions/)
  }
})
test('one readable card with a clickable target and source',()=>{
  const note=compile(data,raw,new Map(),fig)
  assert.match(note.body,/\[\[对照组@study\/3\]\]/u)
  assert.match(note.body,/data-zt="study\/2"/)
  assert.match(note.body,/viewBox="0 0 424 \d+" width="848"/)
  assert.ok(note.body.indexOf(fig.guide)<note.body.indexOf('## 分组'))
  assert.equal(note.math,1)
  assert.equal(note.used.size,2)
  assert.equal(note.body.match(/scholar:/g).length,2)
  assert.throws(()=>illustrate('study',note.body,fig))
  assert.throws(()=>compile(data,raw.replace('[[2]]','[[9]]'),new Map(),fig))
  assert.throws(()=>compile(data,raw,new Map(),{...fig,target:'3'}))
  assert.throws(()=>compile(data,raw+'；',new Map(),{...fig,title:'<script>'}))
  assert.throws(()=>mathCount('$x'))
  assert.throws(()=>mathCount('$\\notacommand{x}$'))
})
test('ribbons preserve relative weights from entry to exit, including the control points',()=>{
  for(const u of [13.5,42,67,88.2]){
    const spec=legacyTemplate('blend')
    spec.parts[1]=u+'~'+(+(100-u).toFixed(4))
    const svg=diagram('study','[[study/2]]',{...spec,target:'2'}).svg
    const bands=[...svg.matchAll(/d="(M[\d.]+ 222C[^"]+ 222Z)"/g)].map(m=>m[1].match(/[\d.]+/g).map(Number))
    assert.equal(bands.length,2)
    for(const [j,k] of [[0,13],[2,11],[4,9],[6,8]]){
      const widths=bands.map(a=>a[k]-a[j])
      assert.ok(widths.every(w=>w>0))
      assert.ok(Math.abs(widths[0]/(widths[0]+widths[1])-u/100)<1e-9)
    }
  }
})
test('both orders and both states have the same mass in the symmetric order-flow example',()=>{
  const svg=diagram('study','[[study/2]]',{...legacyTemplate('orderflow'),target:'2'}).svg
  const strips=[...svg.matchAll(/d="M96 (\d+)C190 \d+ 234 \d+ 328 (\d+)v(\d+)C/g)].map(m=>m.slice(1).map(Number))
  assert.equal(strips.length,4)
  for(const side of [0,1]){
    const intervals=strips.map(row=>[row[side],row[side]+row[2]]).sort((a,b)=>a[0]-b[0])
    assert.deepEqual(intervals,[[103,169],[169,213],[292,336],[336,402]])
  }
  assert.equal(strips.filter(([x,y])=>x===y).reduce((a,r)=>a+r[2],0)/220,.6)
})
test('branch keys retain the original citation key and use distinct operations',()=>{
  const note=compile(data,raw,new Map(),fig)
  const u=unit('study.part-numerical.part-costs')
  assert.deepEqual([u.key,u.slug,u.parent],['study','numerical','costs'])
  const child=operation(data,{...note,unit:u.label,parent:'study/1|b|a'})
  assert.notEqual(child.op_key,operation(data,note).op_key)
  assert.equal(child.arguments.at,'study/1|b|a')
  assert.throws(()=>unit('study.part-.part-test'))
  assert.throws(()=>unit('study.part-x.part-x'))
})
test('reader keeps quotes inert, links primary files and uses the definition from this paper',()=>{
  const s='</script><img src=x> [[对照组@study/3]] $1+2$ [对照 Markdown](scholar:21#page=4)'
  const html=inline(s,'study',new Map(),new Map([['study/3','对照组']]))
  assert.ok(!html.includes('<img')&&html.includes('data-term="study/3"')&&html.includes('<math '))
  assert.match(html,/scholar\/file\/21#page=4/)
  assert.ok(!embedded({s}).includes('<'))
  assert.deepEqual(JSON.parse(embedded({s})),{s})
  const term={tree:'study',title:'对照组',body:'原文：control group\n\n## 释义\n\n未参加[[培训@study/4]]的一组。\n这里由抽签决定。\n\n## 用法\n\n后续内容。'}
  assert.deepEqual(definition(term),{name:'对照组',en:'control group',html:'未参加培训的一组。这里由抽签决定。'})
  assert.equal(definition({...term,body:'无释义段'}),null)
  assert.equal(definition({...term,body:'## 释义\n\n<script>危险</script>'}),null)
})
test('export verifies the tree, body and diagram and refuses a changed or excluded card',async t=>{
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'zt-method-reader-'))
  const put=(label,obj)=>fs.writeFileSync(path.join(dir,label+'.json'),JSON.stringify(obj))
  t.after(()=>{for(const f of fs.readdirSync(dir))fs.unlinkSync(path.join(dir,f));fs.rmdirSync(dir)})
  const note=compile(data,raw,new Map(),fig)
  const original={tree:'study',workspace:'agent',address:'study/1|b',card_id:'id',type:'idea',
    title:note.title,body:note.body,parent:{address:'study/1'},style_ids:['badge','surface'],
    outbound:[{address:'study/2'},{address:'study/3',form:'term'}]}
  const receipt={address:original.address,box:'testbox',verified:true,title:note.title,card_id:'id',
    hash:digest(note.body),receipt:{result:{check:{complete:true}}}}
  const term={address:'study/3',tree:'study',workspace:'agent',title:'对照组',type:'term',body:'## 释义\n\n本次未参加培训的一组。'}
  const archive_identity={id:'testbox'}
  put('inventory',{archive_identity})
  put('study',{...data,box:'testbox',title:'研究',about:'DO_NOT_EXPORT'})
  put('study.figure',fig)
  put('study.result',receipt)
  const call=async(tool,args)=>{
    if(tool==='list_trees')return {archive_identity,archive_revision:8,trees:[{root:'study',workspace:'agent',literature_type:'economics'}]}
    if(tool==='list_card_styles')return {styles:[{name:'方法论',workspace:'agent',style_id:'badge',svg:'svg'},
      {name:'方法论 · 纸面',workspace:'agent',style_id:'surface'}]}
    if(tool==='get_cards')return {complete:true,missing:[],cards:args.addresses.map(a=>a===original.address?original:term)}
    throw Error(tool)
  }
  const out=path.join(dir,'reader.html'),run=()=>exportReader(call,dir,out)
  const summary=await run()
  assert.deepEqual([summary.literature,summary.figures,summary.terms],[1,1,1])
  const text=fs.readFileSync(out,'utf8')
  assert.ok(!text.includes('DO_NOT_EXPORT')&&text.includes('本次未参加培训的一组'))
  original.body+='。'
  await assert.rejects(run,/live Card/)
  original.body=note.body
  put('study.figure',{...fig,title:'另一张图'})
  await assert.rejects(run,/Diagram mismatch/)
  put('exclude',['study'])
  await assert.rejects(run,/exclusions/)
  assert.equal(fs.readFileSync(out,'utf8'),text)
})
test('guard explicitly skipped, locked and human trees after a concurrent ingest',async t=>{
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'zt-econ-check-'))
  const file=path.join(dir,'exclude.json')
  t.after(()=>{fs.unlinkSync(file);fs.rmdirSync(dir)})
  fs.writeFileSync(file,'["incoming"]')
  const trees=['ok','incoming','locked','owned','other'].map(root=>({root,workspace:root==='owned'?'human':'agent',
    literature_type:root==='other'?'history':'economics',locked:root==='locked'}))
  const p=await plan(async()=>({trees}),dir)
  assert.deepEqual(p.writable.map(t=>t.root),['ok'])
  assert.throws(()=>checkScope(dir,[unit('incoming.part-test').key]))
  fs.writeFileSync(file,'["ok"]')
  assert.throws(()=>checkScope(dir,['ok']))
  fs.writeFileSync(file,'["ok","ok"]')
  assert.throws(()=>checkScope(dir,['ok']))
})
test('reading paths refer only to available, distinct cards and carry no private fields',()=>{
  const ids=new Set(['study','study.part-extra'])
  const path={name:'比较组',intro:'抽签后还要查什么？',steps:[['study','先看开头'],['study.part-extra','自己算一次']]}
  assert.deepEqual(readingPaths([{...path,private:'local notes'}],ids),[path])
  assert.throws(()=>readingPaths([{...path,steps:[path.steps[0],['excluded','不要引用']]}],ids))
  assert.throws(()=>readingPaths([{...path,steps:[path.steps[0],path.steps[0]]}],ids))
  assert.throws(()=>readingPaths([path,path],ids))
})
test('a fresh audit reads old book branches without owning them and reports excluded references and receipts',async t=>{
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'zt-econ-audit-'))
  t.after(()=>{for(const file of fs.readdirSync(dir))fs.unlinkSync(path.join(dir,file));fs.rmdirSync(dir)})
  const put=(k,v)=>fs.writeFileSync(path.join(dir,k+'.json'),JSON.stringify(v))
  const archive_identity={id:'scope'}
  put('inventory',{archive_identity})
  put('exclude',['incoming'])
  put('study',data)
  const note=compile(data,raw,new Map(),fig)
  const items=new Map(['study/1|a','study/1|a|a','study/1|a|a|a'].map((address,i)=>[address,{
    workspace:'agent',tree:'study',card_id:'id'+i,address,type:'idea',title:i?'方法详解｜推导'+i:note.title,
    body:note.body,style_ids:['badge','page'],parent:{address:address.slice(0,address.lastIndexOf('|'))},
    outbound:[{address:'study'},{address:'study/2'},{address:'study/3',form:'term'}]
  }]))
  let changed=false,phase=0
  const call=async(tool,args)=>{
    if(tool==='list_trees')return {archive_identity,archive_revision:8,trees:['study','incoming'].map(root=>({root,workspace:'agent',literature_type:'economics'}))}
    if(tool==='list_card_styles')return {archive_revision:changed&&++phase>1?9:8,styles:[
      {name:'方法论',workspace:'agent',style_id:'badge',svg:'svg'},
      {name:'方法论 · 纸面',workspace:'agent',style_id:'page'}]}
    if(tool==='export_titles'){
      assert.equal(args.tree,'study')
      return {complete:true,count:items.size,titles:[...items.values()]}
    }
    if(tool==='get_cards')return {complete:true,missing:[],cards:args.addresses.map(a=>items.get(a))}
    throw Error(tool)
  }
  const good=await auditArchive(call,dir)
  assert.deepEqual(good.issues,[])
  assert.deepEqual([good.expected,good.rows.length,good.preexistingParts],[1,3,2])
  assert.ok(good.rows.every(r=>!r.created))
  const leaf=items.get('study/1|a|a|a')
  leaf.parent.address='study/1|a'
  leaf.outbound.push({address:'incoming/1'})
  put('incoming.part-ch1.result',{verified:true})
  changed=true
  const bad=await auditArchive(call,dir)
  assert.deepEqual(bad.blockedReceipts,['incoming.part-ch1.result.json'])
  assert.deepEqual(bad.issues.map(x=>x[1]),['Excluded receipts','Excluded reference','placement, source, links or style','Archive changed during audit'])
})
test('readback checks both styles, correct parent and unbroken evidence',()=>{
  const note=compile(data,raw,new Map(),fig)
  const a={...note,tree:'study',type:'idea',workspace:'agent',style_ids:['foil','seal'],parent:{address:'study/1'},
    outbound:['study','study/2','study/3'].map(address=>({address,broken:false}))}
  const go=c=>compare(note,c,'study',['foil','seal'])
  go(a)
  assert.throws(()=>go({...a,style_ids:['foil']}))
  assert.throws(()=>go({...a,parent:null}))
  assert.throws(()=>go({...a,outbound:[...a.outbound,{address:'none',broken:true}]}))
})
test('coordinate figures follow numeric scales and reject missing or clipped points',()=>{
  const draw=(series,axis='件数|0|8|4')=>diagram('study','[[study/2]]',
    {...fig,kind:'plot',parts:[axis,'净收入（元）|-4|4|4',series]}).svg
  const svg=draw('利润|0,-4 4,0 8,4|both')
  assert.match(svg,/M55 223L222 144L389 65/)
  assert.match(svg,/cx="222" cy="144"/)
  assert.ok(draw('均衡|2,0|dots').includes('cx="138.5"'))
  for(const s of ['收入|2,','收入|2,-5 3,2','收入|x,y','收入|0,0','收入|1,0|bad'])
    assert.throws(()=>draw(s))
  assert.throws(()=>draw('点|1,0|dots','件数|1|1|4'))
  assert.throws(()=>draw('点|1,0|dots','件数|0|2|40'))
})
test('graphics validate intervals, comparable units and bounds',()=>{
  const make=(kind,parts)=>diagram('study','[[study/2]]',{...fig,kind,parts})
  assert.ok(make('range',['低|难','中|可','高|易','1','2']).svg.includes('viewBox'))
  for(const kind of ['peak','jump']){
    const svg=make(kind,['结果','横轴','门槛左侧','门槛右侧','分界点']).svg
    assert.ok(svg.includes('分界点') && svg.includes('stroke-dasharray'))
    assert.throws(()=>make(kind,['少了轴名','左右','门槛']))
  }
  assert.throws(()=>make('bars',['甲|2|2','乙|-2|-2']))
  assert.ok(make('diamond',['甲~起点','乙~路径一','丙~路径二','丁~汇总','11%|21%','25%|7%']).svg.includes('21%'))
  assert.throws(()=>make('diamond',['少','边']))
  const curves=make('lorenz',['甲|6|1|5','乙|2|3|7']).svg
  assert.ok(curves.includes('1、5、6') && curves.includes('L165.33 201.5') && curves.includes('L279.67 147.5'))
  assert.throws(()=>make('lorenz',['甲|0|0','乙|2|3']))
  assert.throws(()=>make('lorenz',['甲|-1|3','乙|2|3']))
  assert.throws(()=>make('grid',['甲|乙','甲|乙','甲|乙']))
  assert.throws(()=>make('flow',['甲~乙','甲~乙','甲~'+'超宽文本'.repeat(21)]))
})

test('place a single figure next to the inference, reject malformed or duplicate markers',()=>{
  const line='\n\n{{figure}}\n\n'
  const draft=raw.replace('\n\n定位',line+'最后确定比较对象。\n\n定位')
  const {body}=compile(data,draft,new Map(),fig)
  assert.ok(body.indexOf(fig.guide)>body.indexOf('## 分组'))
  assert.ok(body.indexOf('</svg>')<body.indexOf('最后确定比较对象'))
  assert.ok(!body.includes('{{figure}}'))
  for(const bad of ['\n{{figure}}\n',' {{figure}} ','\n\n{{ figure }}\n\n',line+'{{figure}}\n\n',line+line,'\n\n{{figure}\n\n'])
    assert.throws(()=>compile(data,draft.replace(line,bad),new Map(),fig),/marker/)
  for(const target of ['',null,undefined,'2|','|a','2||a'])assert.throws(()=>diagram('study','[[study/'+target+']]',{...fig,target}))
})
test('every atlas entry has an explanatory caption and a distinct accessible diagram',()=>{
  const n=validateAtlas()
  assert.ok(n>=300)
  const shapes=new Set()
  for(const e of examples){
    const spec=template(e.kind)
    assert.equal(spec.target,'')
    assert.throws(()=>diagram('study','[[study/2]]',spec),/section/)
    const {svg,address}=diagram('study','[[study/2]]',{...spec,target:'2'})
    assert.match(svg,/<title>.+<\/title><desc>.{30,}<\/desc>/u)
    assert.equal(address,'study/2')
    assert.equal(svg.match(/data-zt=/g).length,1)
    // MathJax may reuse an internal path, but no external href is allowed.
    const local=e.kind==='sharefit'||e.model==='d3'?svg.replace(/<use href="#([\w-]+)"/g,(_,id)=>{
      assert.ok(svg.includes('<path id="'+id+'"'))
      return '<use'
    }):svg
    assert.ok(!/foreignObject|javascript:|href=|<image|style="?url\(|<script/.test(local))
    // Distinct explanations must differ beyond their captions and colours.
    const structure=svg.replace(/<(text|title|desc)[ >].*?<\/\1>/g,'').replace(/var\(--zt-[a-z-]+\)/g,'#')
    assert.ok(!shapes.has(structure),'Duplicated drawing in '+e.kind)
    shapes.add(structure)
  }
  assert.equal(shapes.size,n)
  assert.ok(findExamples('预期 分离').some(t=>t.kind==='orbit'))
  assert.ok(findExamples('   ORbIt  ').some(t=>t.kind==='orbit'))
  assert.deepEqual(findExamples('没有这种图的名称'),[])
  assert.throws(()=>template('invalid'))
})
test('paired readings compare two diagrams and can be found through either diagram',()=>{
  assert.equal(validateComparisons(),comparisons.length)
  assert.ok(comparisons.length>=42)
  assert.ok(new Set(comparisons.map(p=>p.topic)).size>=7)
  assert.ok(new Set(comparisons.flatMap(p=>p.columns.map(c=>c.kind))).size>=84)
  assert.ok(findComparisons('  CoBweb   三处出清 ').some(p=>p.id==='fixedpoint'))
  assert.ok(findComparisons('抵押品 平均短缺').some(p=>p.id==='shortfall'))
  assert.deepEqual(findComparisons('没有这个对读标题'),[])
  const column=(id,i)=>comparisons.find(c=>c.id===id).columns[i].read
  // These are the initial guess and response of the *drawn* path.
  assert.match(column('fixedpoint',1),/0\.2.*0\.8.*0\.2/)
  assert.match(column('switchers',1),/死亡/)
  assert.match(column('complements',0),/0\.0039.*0\.0089.*0\.0050/)
  assert.match(column('complements',1),/0\.0262.*0\.0195/)
})
test('paired reading validation rejects singletons, repetition, missing proposals and private targets',()=>{
  const [sample]=comparisons,[a,b]=sample.columns
  for(const rows of [[],[sample,sample],[sample,{...sample,id:'second'}]])
    assert.throws(()=>validateComparisons(rows))
  for(const update of [{id:'../a'},{id:9},{question:'很短'},{intro:''},{conclusion:''},
    {target:'inbox/2'},{intro:sample.intro+'file:///not-a-resource'},
    ...[[a],[a,a],[a,b,a],[a,{...b,kind:'no-such-design'}],[a,{...b,read:a.read}],
      [null,b],[a,{...b,href:'example'}]].map(columns=>({columns}))])
    assert.throws(()=>validateComparisons([{...sample,...update}]))
})
test('a matched starting point does not identify a slope or its uncertainty',()=>{
  const draw=(kind,vals={})=>{
    const spec=legacyTemplate(kind)
    for(const [i,v] of Object.entries(vals))spec.parts[+i]=v
    return diagram('study','[[study/2]]',{...spec,target:'2'}).svg
  }
  const gap=draw('skillgap')
  assert.match(gap,/>−0\.012<\/text>/)
  assert.match(gap,/>0\.064<\/text>/)
  assert.match(gap,/>0\.0262<\/text>/)
  assert.match(draw('skillgap',{2:'0.0400~0.0600',7:'0.012'}),/>−0\.004<\/text>/)
  assert.match(draw('skillgap',{7:'0.0134'}),/>−0\.0001<\/text>/)
  assert.match(draw('skillgap',{7:'0.001'}),/>0.024<\/text>/)
  for(const value of ['0','-1','Infinity','NaN','','1e308','1e-9'])
    assert.throws(()=>draw('skillgap',{7:value}))
  assert.match(draw('regimediff'),/两组相差 0\.398/)
  assert.match(draw('regimediff',{2:'-0.1~0.5'}),/两组相差 0\.6/)
  const alternate=draw('regimediff',{2:'-0.5~0.125'})
  assert.match(alternate,/两组相差 0\.625/)
  assert.match(alternate,/M299\.6 208H66/)
  assert.match(alternate,/M299\.6 351H358/)
  for(const bad of ['1~2','-1~-1','-1~Infinity','0~1','-1e308~1e308','-2~0.00003','-0.0000001~0.0000001'])
    assert.throws(()=>draw('regimediff',{2:bad}))
  assert.throws(()=>draw('referencepay',{5:'73~100.1'}))
  assert.throws(()=>draw('referencepay',{5:'-1~5'}))
})
test('payoffs, opportunities and study windows are drawn on the intended denominators',()=>{
  const draw=kind=>diagram('study','[[study/2]]',{...legacyTemplate(kind),target:'2'}).svg
  const share=draw('coverage')
  assert.match(share,/\(3 \+ 2 \+ 4\) ÷ 3 = 3/)
  assert.match(share,/1 \+ 1 \+ 1 \+ 1 \+ 1 \+ 0 = 5/)
  assert.match(share,/3 ÷ 5 = 0\.6/)
  assert.ok(draw('exercisable').includes('width="'+(36+352*113/697-36)+'"'))
  const bets=draw('twostage')
  assert.ok(bets.includes('25% × 80% = 20%')&&bets.includes('25% × 100% = 25%'))
  assert.ok(bets.includes('>35%</text>')&&bets.includes('>78%</text>'))
  const window=draw('reversaltest')
  assert.ok(window.includes('width="255"')&&window.includes('M284 85V198')&&window.includes('M287 99V131'))
  assert.ok(window.includes('>−5.0</text>')&&window.includes('>19.6</text>'))
  const pay=draw('riskspread')
  assert.ok(pay.includes('M92 277L344 169')&&pay.includes('M92 397L344 289'))
  for(const y of [(277+169)/2,(397+289)/2])assert.ok(pay.includes('cx="218" cy="'+y+'"'))
  assert.ok(draw('redemption').includes('cx="218.636" cy="283.727"'))
})
test('an unlinked gallery is portable and carries no old evidence links',t=>{
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'zt-gallery-'))
  const file=path.join(dir,'sample.html')
  t.after(()=>{if(fs.existsSync(file))fs.unlinkSync(file);fs.rmdirSync(dir)})
  assert.throws(()=>atlasHTML(path.join(dir,'EconMethods.html')))
  assert.throws(()=>atlasHTML(path.join(dir,'notes.md')))
  const {total,readback,bytes}=atlasHTML(file,true)
  assert.deepEqual([total,readback,bytes],[examples.length,0,fs.statSync(file).size])
  assert.doesNotMatch(fs.readFileSync(file,'utf8'),/127\.0\.0\.1|scholar:|data-zt=|file:\/\/\//)
})
test('a reader and gallery agree on unique exact diagrams and do not bind a lookalike',t=>{
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'zt-illustrations-'))
  const file=path.join(dir,'EconDiagramAtlas.html')
  t.after(()=>{if(fs.existsSync(file))fs.unlinkSync(file);fs.rmdirSync(dir)})
  const pic=template('cobweb')
  const entry=(label,guide)=>({label,body:'<figure>'+diagram('study','[[study/2]]',{...pic,guide,target:'2'}).svg+'</figure>'})
  const one=entry('study',pic.guide),another=entry('study.part-appendix',pic.guide+'图中起点另有假设。')
  const rows=[one,another],index=catalogueIndex(rows)
  assert.equal(index.size,1)
  assert.equal(index.get('study').kind,'cobweb')
  assert.equal(index.get('study').pairs[0].id,'fixedpoint')
  assert.equal(atlasHTML(file,true,rows).readback,1)
  assert.match(fs.readFileSync(file,'utf8'),/"href":"EconMethods\.html#study"/)
  rows.push(entry('duplicate',pic.guide))
  assert.equal(catalogueIndex(rows).size,0)
  assert.equal(atlasHTML(file,true,rows).readback,0)
})
test('a reasoning panel leaves the full quantitative plot intact and keeps one source link',()=>{
  const draw=(parts)=>diagram('study','[[study/2]]',{...legacyTemplate('intervals'),parts,target:'2'}).svg
  const base=legacyTemplate('intervals').parts.slice(0,7)
  const before=draw(base)
  const plot=before.split('\n').find(line=>line.includes('>0.702</text>'))
  assert.ok(plot)
  for(const p of ['对读~评估起点~一~甲~乙~二~丙~丁~共同要求',
    '共源~评估起点~甲~乙~结构~组成~合并',
    '分算~评估起点~乙~固定总额~固定次数~甲~乙~差额',
    '时序~评估起点~之前~当时~之后~后来~一~二~三~四']){
    const extended=draw([...base,p])
    assert.ok(extended.indexOf('>评估起点</text>')<extended.indexOf(plot))
    assert.ok(extended.includes(plot))
    assert.equal(extended.match(/data-zt="study\/2"/g).length,1)
    assert.throws(()=>draw([...base,p+'~附加项']))
    assert.throws(()=>draw([...base,p.replace('评估起点','')]))
    assert.throws(()=>draw([...base,p,p]))
  }
  assert.equal(draw(base),before)
})
test('feedback labels, numeric bounds and malformed inputs fail early',()=>{
  const draw=(kind,changes={})=>diagram('study','[[study/2]]',{...legacyTemplate(kind),...changes,target:'2'}).svg
  const orig=legacyTemplate('orbit'),parts=orig.parts
  assert.match(draw('orbit'),/分离均衡/)
  for(const bad of [parts.slice(1),[...parts,null],['<script>'],[],null,'a',parts.map((v,i)=>i===4?'仅一条':v)])
    assert.throws(()=>draw('orbit',{parts:bad}))
  for(const key of ['title','guide','lesson'])assert.throws(()=>draw('orbit',{[key]:'<b>unsafe</b>'}))
  const v=legacyTemplate('blend').parts
  v[1]='0~Infinity'
  assert.throws(()=>draw('blend',{parts:v}))
  assert.notEqual(v[1],legacyTemplate('blend').parts[1])
})

// Simulate the archive's actual preview contract. A preview omits the stable
// card_id, but does return op_key, address, fingerprints and check results.
function revisionFixture(t){
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'zt-method-revise-'))
  t.after(()=>{for(const f of fs.readdirSync(dir))fs.unlinkSync(path.join(dir,f));fs.rmdirSync(dir)})
  const file=k=>path.join(dir,k+'.json'),put=(k,v)=>fs.writeFileSync(file(k),JSON.stringify(v))
  const get=k=>JSON.parse(fs.readFileSync(file(k),'utf8'))
  const draft=s=>fs.writeFileSync(path.join(dir,'study.draft.md'),s)
  const box='testbox',archive_identity={id:box}
  const note=compile(data,raw,new Map(),fig)
  const address='study/1|b'
  const card={tree:'study',workspace:'agent',address,card_id:'stable',type:'idea',
    title:note.title,body:note.body,parent:{address:'study/1'},style_ids:['badge','paper'],writable:true,
    outbound:[{address:'study',form:'ordinary'},{address:'study/2',form:'ordinary'},{address:'study/3',form:'term'}]}
  const check={complete:true}
  const first={verified:true,box,address,title:card.title,hash:digest(card.body),card_id:card.card_id,
    receipt:{result:{card_id:card.card_id,address,check,warnings:[]}}}
  const rewrite=raw.replace('先抽签再比较','抽签如何让两组可比').replace('谁先得到培训名额？','两组原先就可能有差异，抽签能解决哪一部分？')
  draft(rewrite)
  put('inventory',{archive_identity})
  put('exclude',['excluded'])
  put('study',{...data,box})
  put('study.result',first)
  put('study.sync',first)
  put('study.figure',fig)
  const state={card,dir,get,put,draft,first,rewrite,locked:false,mutations:0,previews:0}
  const call=async(tool,args)=>{
    if(tool==='list_trees')return {archive_identity,trees:[{root:'study',workspace:'agent',literature_type:'economics',locked:state.locked}]}
    if(tool==='list_card_styles')return {styles:[
      {name:'方法论',workspace:'agent',style_id:'badge',svg:'svg'},{name:'方法论 · 纸面',workspace:'agent',style_id:'paper'}]}
    if(tool==='get_cards'){
      assert.deepEqual(args.addresses,[card.address])
      return {complete:true,missing:[],cards:[structuredClone(card)]}
    }
    assert.equal(tool,'apply_batch')
    assert.equal(args.items.length,1)
    const [item]=args.items,edit=item.arguments
    assert.equal(item.tool,'edit_card')
    assert.equal(edit.at,address)
    assert.equal(edit.base_fingerprint,authoredFingerprint(card),'concurrent edit after preview')
    const after={...card,title:edit.title??card.title,body:edit.body}
    const receipt={op_key:item.op_key,replayed:false,result:{address,before_fingerprint:edit.base_fingerprint,
      after_fingerprint:authoredFingerprint(after),warnings:[],check:{...check}}}
    if(args.preview){
      state.previews++
      const p={complete:true,preview:true,applied:false,results:[receipt],cards:[after],refusals:[]}
      state.hook?.(p)
      return p
    }
    state.mutations++
    Object.assign(card,after)
    receipt.result.card_id=card.card_id
    return {results:[receipt]}
  }
  state.run=(apply=false,review=false)=>revise(call,dir,['study'],apply,false,review)
  return state
}
test('revision previews and commits once, keeps both records and verifies an identical retry',async t=>{
  const m=revisionFixture(t)
  const before=structuredClone(m.card)
  assert.deepEqual(await m.run(),{apply:false,pending:1,same:0})
  assert.deepEqual(m.card,before)
  assert.equal(m.mutations,0)
  assert.deepEqual(await m.run(true),{apply:true,pending:1,same:0})
  const backup=fs.readdirSync(m.dir).find(f=>f.startsWith('study.before-revision-'))
  assert.deepEqual(m.get(backup.slice(0,-5)).card,before)
  const saved=m.get('study.result')
  assert.deepEqual(saved,m.get('study.sync'))
  assert.notEqual(saved.title,before.title)
  assert.equal(saved.title,m.card.title)
  assert.equal(saved.hash,digest(m.card.body))
  assert.equal(saved.reviewEdits[0].before,digest(before.body))
  assert.equal(saved.reviewEdits[0].receipt.result.card_id,before.card_id)
  assert.deepEqual(await m.run(true),{apply:true,pending:0,same:1})
  assert.deepEqual([m.previews,m.mutations],[2,1])
})
test('only an exact reviewed locator changes and all source links survive',async t=>{
  const m=revisionFixture(t)
  const r={address:m.card.address,before:'表一',after:'表一、图二',reason:'图二给出第二个分组。'}
  m.draft(m.rewrite.replace('定位：表一','定位：表一、图二'))
  const prior=m.card.body.slice(m.card.body.indexOf('表一。 [')+2)
  await assert.rejects(m.run(true),/source attribution/)
  for(const patch of [{address:'study/1|d'},{before:'表二'},{after:'表一'},{reason:''}]){
    m.put('locator-reviews',{study:{...r,...patch}})
    await assert.rejects(m.run(true,true),/source attribution/)
  }
  assert.equal(m.mutations,0)
  m.put('locator-reviews',{study:r})
  assert.equal((await m.run(false,true)).pending,1)
  assert.equal((await m.run(true,true)).pending,1)
  assert.equal((await m.run(true,true)).same,1)
  assert.equal(m.mutations,1)
  assert.ok(m.card.body.includes('表一、图二。 ['))
  assert.ok(m.card.body.endsWith(prior))
  assert.deepEqual(m.get('study.result').reviewEdits.at(-1).locator,r)
})
test('revisions refuse stale or excluded data, moved cards and changed references',async t=>{
  for(const change of [
    m=>{m.card.body='改过的正文。\n\n'+m.card.body},
    m=>{m.card.title+='改'},
    m=>{m.card.style_ids.pop()},
    m=>{m.card.writable=false},
    m=>{m.card.workspace='human'},
    m=>{m.card.parent.address='study/2'},
    m=>{m.card.card_id='elsewhere'},
    m=>{m.card.outbound[0].broken=true},
    m=>{m.card.outbound.push({address:'excluded/1'})},
    m=>m.put('study.sync',{...m.first,title:'不同标题'}),
    m=>m.put('study.result',{...m.first,box:'other'}),
    m=>m.put('exclude',['study']),
    m=>m.draft(m.rewrite.replace('表一','表五')),
    m=>{m.put('study',{...m.get('study'),titles:[...data.titles,['4','原件','idea','c']]});m.draft(m.rewrite.replace('[[对照组]]','[[4]]'))}
  ]){
    const m=revisionFixture(t);change(m)
    await assert.rejects(m.run(true))
    assert.deepEqual([m.previews,m.mutations],[0,0])
  }
})
test('a warning, mismatch or change between preview and commit prevents an unsafe revision',async t=>{
  for(const change of [
    (m,p)=>{p.results[0].result.warnings.push({message:'clarify the evidence'})},
    (m,p)=>{p.results[0].result.after_fingerprint='changed'},
    (m,p)=>{p.results[0].result.check.complete=false},
    (m,p)=>{p.results[0].op_key='wrong'},
    (m,p)=>{p.results[0].replayed=true},
    (m,p)=>{p.cards[0].title='incorrect'},
    (m,p)=>{p.complete=false},
    m=>{m.locked=true},
    m=>m.put('exclude',['another']),
    m=>m.put('study.sync',{...m.first,hash:'changed'}),
    m=>{m.card.title+='其他人的修改'}
  ]){
    const m=revisionFixture(t)
    m.hook=p=>change(m,p)
    await assert.rejects(m.run(true))
    assert.deepEqual([m.previews,m.mutations],[1,0])
    assert.equal(m.get('study.result').hash,m.first.hash)
  }
})

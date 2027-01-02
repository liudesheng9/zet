// Owner: Xingtong Chen
import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import os from 'node:os'
import {spawnSync} from 'node:child_process'
import {modelKinds,modelAsset} from './models.mjs'
import {validateStudy} from './study.mjs'
import {relations} from './relations.mjs'
const imported=new URL('./use-card-models.mjs',import.meta.url)
const src=new URL('./models.mjs',import.meta.url).href
const rel=new URL('./relations.mjs',import.meta.url).href

test('load reviewed panels only in the selected process and check the identity and SVG',t=>{
 const dir=fs.mkdtempSync(path.join(os.tmpdir(),'zt-card-models-'))
 t.after(()=>fs.rmdirSync(dir))
 const check=(filename,asset)=>{
  const file=path.join(dir,filename+'.json')
  fs.writeFileSync(file,JSON.stringify(asset))
  try{
   return spawnSync(process.execPath,['--import',imported.href,'--input-type=module','-e',
    "import {modelAsset} from '"+src+"';import {relations} from '"+rel+"';if(!relations.includes('localpaper'))throw Error('not loaded');console.log(modelAsset('localpaper').kind)"],
    {env:{...process.env,ZT_METHOD_MODELS:dir},encoding:'utf8'})
  }finally{fs.unlinkSync(file)}
 }
 const original=modelAsset('candidates')
 const local={...original,kind:'localpaper'}
 const result=check('localpaper',local)
 assert.equal(result.status,0,result.stderr)
 assert.equal(result.stdout.trim(),'localpaper')
 assert.ok(!modelKinds.includes('localpaper')&&!relations.includes('localpaper'))
 assert.throws(()=>modelAsset('localpaper'),/Unknown Model/)
 assert.match(check('candidates',original).stderr,/Invalid or reused/)
 assert.match(check('wrong',local).stderr,/Mismatched/)
 assert.match(check('localpaper',{...local,chart:local.chart.replace('</svg>','<script/></svg>')}).stderr,/self-contained/)
})
test('inner iterations have their own endpoints wholly inside the outer loop',async()=>{
 const {default:drawing}=await import('./studies/candidates.mjs')
 const graph={
  type:'map',tab:'计算',title:'两个判断何时成立',intro:'给定参数，先求出满足观察量的解。',foot:'两层分别判断是否需要重算。',
  rows:['a','b','c','d'].map(id=>[[id,id,'说明']]),
  edges:[['a','b'],['b','c'],['c','d']],loop:['d','a','换参数'],inner:['c','b','未满足'],
  focus:[['观察量',['b','c'],'比较预测与观察量']]
 }
 const study=p=>({...drawing,pages:[{...graph,...p},drawing.pages[0]]})
 assert.ok(validateStudy(study({})))
 for(const inner of [['b','c','向下'],['c','a','越界'],['d','b','共用终点'],['c','b',''],['z','b','缺失']])
  assert.throws(()=>validateStudy(study({inner})),/nested feedback/)
 assert.throws(()=>validateStudy(study({loop:null})),/nested feedback/)
})

// Owner: Xingtong Chen
// Optional Node preload. Accept local, already built D3 data, never JS or
// archive text. The shared catalogue and other runs stay untouched.
import fs from 'node:fs'
import path from 'node:path'
import {check,load} from './archive.mjs'
import {registerCardModel} from './models.mjs'
import {relations} from './relations.mjs'

const dir=process.env.ZT_METHOD_MODELS
check(dir&&path.isAbsolute(dir),'Set ZT_METHOD_MODELS to the absolute directory of this run’s reviewed D3 JSON files')
for(const file of fs.readdirSync(dir,{withFileTypes:true})){
  if(!file.name.endsWith('.json'))continue
  const kind=file.name.slice(0,-5)
  check(file.isFile()&&/^[a-z][a-z0-9]+$/.test(kind)&&!relations.includes(kind),'Invalid or reused Card design '+kind)
  const asset=load(path.join(dir,file.name))
  check(asset.kind===kind,'Mismatched Card design '+kind)
  registerCardModel(asset)
  relations.push(kind)
}

// Owner: Xingtong Chen
// One locally authored program per study, never executing code from the archive.
import {validateStudy,roles} from '../study.mjs'
import {verifyModel} from '../models.mjs'
import {assemble} from './model-kit.mjs'
import {page,clean} from './study-layout.mjs'
import {amounts,plot} from './study-values.mjs'
import {map,proof,timeline,compare} from './study-paths.mjs'
const render={map,proof,timeline,compare,plot,bars:amounts,forest:amounts}
export function studySpec(kind,drawing,defaultTarget){
 const {title,guide,lesson,pages}=drawing
 const parts=pages.map(p=>clean(p.title+'。'+p.foot))
 const refs=Object.fromEntries(pages.map((p,i)=>[roles[i],p.target||defaultTarget]))
 return {kind,model:'d3',title,parts,guide,lesson,target:refs.a,refs}
}
export function chartRecord(kind,parts,views){
 const chart=assemble(views).slice('\x60\x60\x60chart\n'.length,-4)
 const record={owner:'Owner: Xingtong Chen',kind,parts,views:views.map(({id,tab,w,h,prompt,choices,initial})=>
  ({id,tab,w,h,prompt,choices,initial})),chart}
 verifyModel(record,[kind])
 return record
}
export async function createStudy(kind,drawing){
 validateStudy(drawing)
 const views=[]
 for(const [k,p]of drawing.pages.entries()){
  try{views.push(await page(kind,p,k,render[p.type]))}
  catch(e){throw Error(kind+' part '+(k+1)+' '+p.tab+' · '+e.message,{cause:e})}
 }
 const {title,guide,lesson,rule,pages}=drawing
 const mode=drawing.mode||(pages.some(p=>p.type==='proof'||p.lines?.some(d=>typeof d[1]==='function'))?'固定推导':
  pages.some(p=>['plot','forest','bars'].includes(p.type))?'数值输入':'概念关系')
 const entry={model:'d3',mode,title,lesson,guide,rule,types:pages.map(p=>p.type)}
 return {...chartRecord(kind,studySpec(kind,drawing).parts,views),entry}
}

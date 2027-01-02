// Owner: Xingtong Chen
// Group reusable constructions by question. Each returns the drawing and
// the y position of its linked conclusion in the common ZT view box.
import incentives from './incentives.mjs'
import prices from './prices.mjs'
import selection from './selection.mjs'
import measurement from './measurement.mjs'
import tax from './tax.mjs'
import beliefs from './beliefs.mjs'
import estimation from './estimation.mjs'
import policy from './policy.mjs'

function curve(point,a=0,b=1,steps=96){
  const coords=[]
  for(let i=0;i<=steps;i++){
    const xy=point(a+(b-a)*i/steps)
    coords.push(xy.map(v=>+v.toFixed(3)).join(' '))
  }
  return 'M'+coords.join('L')
}

export function register(g){
  const all=new Map()
  for(const group of [incentives,prices,selection,measurement,tax,beliefs,estimation,policy]){
    for(const [name,draw] of Object.entries(group({...g,curve}))){
      g.check(/^[a-z][a-z0-9]*$/.test(name)&&!all.has(name),'Check the figure name '+name)
      all.set(name,draw)
    }
  }
  return all
}

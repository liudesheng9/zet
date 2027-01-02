// Owner: Xingtong Chen
// A single illustrative market, NOT the BLP data or the authors' optimiser log.
// Two equiprobable tastes ±1, same income, outside utility normalised to zero.
// Adjacent pairs belong to one firm. Demand and log cost both use (1,x).
export const market={
  x:[.5,3,1.5,1,2,2.5],
  p:[5,9,6.5,6,7.5,8.5],
  s:[.08,.03,.06,.07,.05,.04],
  y:16,alpha:4,
  tastes:[-1,1]
}
const sum=a=>a.reduce((v,w)=>v+w,0)
const mean=a=>sum(a)/a.length
const dot=(x,y)=>sum(x.map((v,k)=>v*y[k]))
const peer=j=>j^1
const same=(j,k)=>j===k||peer(j)===k
// Solve a 2×2 system. Used for two-product pricing and the two normal equations.
function solve(a,b,c,d,u,v){
  const det=a*d-c*b
  if(!Number.isFinite(det)||Math.abs(det)<1e-12)throw Error('Singular example')
  return [(u*d-b*v)/det,(a*v-c*u)/det]
}
export function choice(delta,sigma,data=market){
  const {x,p,y,alpha,tastes}=data
  const prob=tastes.map(t=>{
    const a=x.map((v,j)=>Math.exp(delta[j]+alpha*Math.log1p(-p[j]/y)+sigma*t*v))
    const denominator=1+sum(a)
    return a.map(v=>v/denominator)
  })
  return {prob,share:x.map((_,j)=>mean(prob.map(row=>row[j])))}
}
// The extra instrument is the attribute of the other product sold by j's firm.
// Minimise ||Z'(lhs-Xb)/J||² (identity weight) conditional on the nonlinear trial.
function profile(lhs,x){
  const z=[x.map(()=>1),x,x.map((_,j)=>x[peer(j)])]
  const M=v=>z.map(col=>dot(col,v)/x.length)
  const a=M(z[0]),b=M(x),l=M(lhs)
  const coef=solve(dot(a,a),dot(a,b),dot(a,b),dot(b,b),dot(a,l),dot(b,l))
  const residual=lhs.map((u,j)=>u-coef[0]-x[j]*coef[1])
  const g=M(residual)
  return {coef,residual,g,q:dot(g,g)}
}
export function trial(sigma,data=market,tolerance=1e-10){
  const {x,p,y,alpha,s}=data
  let delta=x.map(()=>0)
  const history=[]
  for(let step=0;step<1000;step++){
    const {prob,share}=choice(delta,sigma,data)
    const gap=s.map((v,j)=>Math.log(v/share[j]))
    const max=Math.max(...gap.map(Math.abs))
    history.push({step,delta,share,gap,max})
    if(max>tolerance){
      delta=delta.map((u,j)=>u+gap[j])
      continue
    }
    // Hold δ and tastes fixed while differentiating. Rows are price indices.
    const D=x.map((_,j)=>x.map((_,k)=>same(j,k)
      ?alpha/(y-p[j])*mean(prob.map(a=>a[k]*(Number(j===k)-a[j]))) :0))
    const margin=[]
    for(let j=0;j<x.length;j+=2){
      const k=j+1
      margin.push(...solve(D[j][j],D[j][k],D[k][j],D[k][k],s[j],s[k]))
    }
    const cost=p.map((v,j)=>v-margin[j])
    if(!cost.every(v=>v>0))throw Error('Illustration requires positive costs')
    const demand=profile(delta,x),supply=profile(cost.map(Math.log),x)
    return {sigma,history,delta,prob,share,D,margin,cost,demand,supply,q:demand.q+supply.q}
  }
  throw Error('Share inversion did not converge')
}

// Owner: Xingtong Chen
// Executed in Chromium. Compare endpoint arrowheads with the final path
// tangent. A head drawn deliberately inside a curve has no endpoint here
// and still needs a visual check. Work on a copy of the transform list.
export function inspectArrows(){
  return [...document.querySelectorAll('section > svg')].map(svg=>{
    let count=0,matched=0
    const issues=[]
    // A composite path can carry a head at the end of each subpath.
    // The template only uses absolute M for these separate strokes.
    const endpoints=node=>{
      const ds=node.getAttribute('d').split(/(?=M)/)
      return ds.flatMap(d=>{
        let line=node
        if(ds.length>1){
          line=node.cloneNode(false)
          line.setAttribute('d',d.trim())
        }
        const n=line.getTotalLength()
        if(n===0)return []
        return [0,n].map((length,i)=>{
          const p=line.getPointAtLength(length)
          const q=line.getPointAtLength(i?Math.max(0,n-.45):Math.min(.45,n))
          return {p,q,d}
        })
      })
    }
    for(const g of svg.querySelectorAll('g[transform*="rotate"]')){
      if(g.firstElementChild?.getAttribute('d')!=='M0 0L-8 -4L-6 0L-8 4Z')continue
      count++
      let edge=g.previousElementSibling
      while(edge?.localName==='g'&&edge.hasAttribute('transform'))edge=edge.previousElementSibling
      if(edge?.localName!=='path')continue
      const m=g.cloneNode(false).transform.baseVal.consolidate()?.matrix
      if(!m)continue
      // Some paths end a few units inside the eight-unit arrowhead.
      // Compare the direction at the nearest endpoint, never the opposite
      // end of a short line merely because it was enumerated first.
      const matches=endpoints(edge).map(({p,q,d})=>({
        distance:Math.hypot(m.e-p.x,m.f-p.y),angle:Math.atan2(p.y-q.y,p.x-q.x),d
      })).filter(e=>e.distance<=5.25).sort((a,b)=>a.distance-b.distance)
      if(matches.length===0)continue
      matched++
      const {angle,d}=matches[0]
      const delta=(Math.atan2(m.b,m.a)-angle)*180/Math.PI
      const diff=Math.abs((delta+540)%360-180)
      if(diff>36)issues.push([Math.round(diff)+'°',d.slice(-92),[m.e,m.f]])
    }
    // A Model axis or feedback line uses an SVG marker. The renderer
    // orients the head along the tangent when the marker is local and auto.
    for(const line of svg.querySelectorAll('path[marker-end]')){
      count++
      const id=line.getAttribute('marker-end').match(/^url\(#([\w-]+)\)$/)?.[1]
      const m=id&&svg.querySelector('marker[id="'+id+'"]')
      if(m&&['auto','auto-start-reverse'].includes(m.getAttribute('orient'))&&
          m.querySelector('path[d]')&&line.getTotalLength()>0)matched++
      else issues.push(['Invalid marker or zero-length path',id])
    }
    return {count,matched,issues}
  })
}

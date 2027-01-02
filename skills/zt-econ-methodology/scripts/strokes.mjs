// Owner: Xingtong Chen
// Runs inside a Chromium page, once per batch. Render glyphs and visible
// foreground marks separately. Matching pixels catch a line through a word
// even when every label has enough width and no two text boxes intersect.
export async function inspectStrokes(){
  await document.fonts.ready
  const originals=[...document.querySelectorAll('section > svg')]
  const root=document.createElement('div')
  root.style.cssText='position:absolute;top:0;left:0;width:848px;font-family:var(--zt-sans);pointer-events:none'
  document.body.append(root)
  const out=[]
  try{
    for(const original of originals){
      const s=original.cloneNode(true)
      root.replaceChildren(s)
      const W=848,H=Math.round(s.viewBox.baseVal.height*2)
      s.style.cssText='width:'+W+'px;height:'+H+'px;display:block'
      const b=s.getBoundingClientRect()
      const bounds=[...s.querySelectorAll('text')].map(t=>{
        const a=t.getBoundingClientRect()
        return [t.textContent,Math.ceil(a.x-b.x),Math.ceil(a.y-b.y),Math.floor(a.width),Math.floor(a.height)]
      })
      async function layer(glyphs){
        const x=s.cloneNode(true)
        x.setAttribute('width',W)
        x.setAttribute('height',H)
        x.style.fontFamily=getComputedStyle(s).fontFamily
        for(const a of x.querySelectorAll('path,circle,ellipse,text,rect,line,polygon,polyline')){
          if(a.localName==='text'){
            if(glyphs)a.style.fill='#000'
            else a.remove()
            continue
          }
          if(glyphs){a.remove();continue}
          // Keep opaque paper masks in their original paint order. Faint
          // background shading and gridlines are not foreground strokes.
          if(a.hasAttribute('stroke'))a.style.stroke=/zt-line|^none$/.test(a.getAttribute('stroke'))?'#eee':'#000'
          const fill=a.getAttribute('fill')||'none'
          if(fill!=='none')a.style.fill=/paper|line/.test(fill)||a.localName==='rect'?'white':'black'
          if(Number(a.getAttribute('opacity')||'1')<.38)a.style.opacity=0
        }
        const cv=document.createElement('canvas')
        cv.width=W;cv.height=H
        const ctx=cv.getContext('2d',{willReadFrequently:true})
        ctx.fillStyle='#fff'
        ctx.fillRect(0,0,W,H)
        const img=new Image()
        const url=URL.createObjectURL(new Blob([new XMLSerializer().serializeToString(x)],{type:'image/svg+xml'}))
        try{
          img.src=url
          await img.decode()
          ctx.drawImage(img,0,0)
        }finally{URL.revokeObjectURL(url)}
        return ctx.getImageData(0,0,W,H).data
      }
      const glyphs=await layer(true),marks=await layer(false),hits=[]
      for(const [label,l,t,w,h]of bounds){
        let overlap=0,inner=0
        for(let y=Math.max(0,t);y<Math.min(H,t+h);y++)for(let x=Math.max(0,l);x<Math.min(W,l+w);x++){
          const pos=4*(W*y+x)
          if(glyphs[pos]<110&&marks[pos]<108)overlap++
          if(marks[pos]<110&&y>t+4&&y<t+h-5&&x>l+1&&x<l+w-2)inner++
        }
        // The second threshold also catches a line running between letters.
        if(overlap>1||inner>24)hits.push({label,overlap,inner})
      }
      out.push(hits)
    }
    return out
  }finally{root.remove()}
}

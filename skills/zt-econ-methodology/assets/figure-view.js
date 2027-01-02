// Owner: Xingtong Chen
// Local, dependency-free detail view. Leave the evidence link active at both sizes.
const prepareFigures=(()=>{
 /*FREEZE_PANEL*/
 const css=document.createElement('style')
 css.textContent=[
   '.method-controls{display:flex;flex-wrap:wrap;align-items:center;justify-content:center;gap:5px;margin:6px 0 10px;padding:0 5px;font:13px/1.5 var(--zt-sans);color:var(--zt-ink-soft)}.method-controls span{margin-right:4px}.method-controls button,#detail .method-controls button{min-width:auto;min-height:30px;margin:0;padding:3px 9px;font:inherit;color:var(--zt-ink-soft);background:var(--zt-paper);border:1px solid var(--zt-line);border-radius:6px;cursor:pointer}.method-controls button:is(:hover,:focus-visible){border-color:var(--zt-topic)}.method-controls button[aria-pressed=true],#detail .method-controls button[aria-pressed=true]{background:var(--zt-model-soft);color:var(--zt-model);border-color:var(--zt-model);font-weight:600}.method-pages{margin:9px 0}.method-pages button,#detail .method-pages button{font-size:14px;padding:4px 12px}.method-options{flex:none}.method-controls{flex:none}#detail .method-options{border-top:1px solid var(--zt-line)}#detail .method-options:empty{display:none}',
   '@media(max-width:480px){.method-controls{gap:3px;padding:0;font-size:12px}.method-controls button,#detail .method-controls button{padding:3px 6px}.method-controls span{width:100%;text-align:center}.method-pages button,#detail .method-pages button{font-size:12px}.method-pages{gap:3px}}',
   '.method-origin{display:flex;gap:3px 12px;flex-wrap:wrap;justify-content:center;align-items:baseline;font:13px/1.6 var(--zt-sans);margin:0 10px 6px;color:var(--mute);overflow-wrap:anywhere}.method-origin a{color:var(--focus);text-decoration:underline;text-underline-offset:.22em;text-decoration-color:var(--border)}.method-origin a:hover{color:var(--zt-topic);text-decoration-color:currentColor}#detail .method-origin{max-height:min(13dvh,90px);overflow:auto}',
   '@media print{.method-controls,.method-options{display:none!important}}',
   'article figure > svg{cursor:zoom-in}figure .enlarge{display:flex;align-items:center;justify-content:center;margin:6px auto 0;gap:7px;font-size:13px;font-weight:570;color:var(--focus);line-height:1.5;min-height:32px;padding:6px 14px}',
   'figure .enlarge:before{content:"⤢";font:19px/1 var(--zt-sans)}',
   '#detail{color:var(--text);padding:0;margin:auto;width:min(1030px,96vw);height:min(1180px,94dvh);max-height:96dvh;max-width:98vw;border:1px solid var(--border);border-radius:12px;background:var(--page);box-shadow:0 20px 80px #08172845}',
   '#detail[open]{display:flex;flex-direction:column}#detail::backdrop{background:#09192d88}body:has(#detail[open]){overflow:hidden}',
   '#detail .tools{display:flex;gap:6px;align-items:center;justify-content:space-between;padding:10px 14px;border-bottom:1px solid var(--border);color:var(--title);flex:none}#detail h2{font-size:15px;margin:0 18px 0 2px;flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}',
   '#detail button{font-size:14px;padding:4px 9px;min-height:35px;min-width:35px}#detail .scale{min-width:54px;text-align:center;font-size:14px;font-variant-numeric:tabular-nums}#detail .symbol{font:23px/1 var(--zt-sans)}#detail [aria-pressed="true"]{background:var(--sel)}',
   '#detail .save-svg{font-size:13px;white-space:nowrap;color:var(--focus)}@media(max-width:380px){#detail .tools button{min-width:29px;padding-inline:5px}#detail .scale{min-width:42px;font-size:12px}#detail .save-svg{font-size:12px}}',
   '#detail .stage{min-height:0;flex:1 1 auto;overflow:auto;overscroll-behavior:contain;scrollbar-width:thin;background:var(--zt-paper);scrollbar-gutter:stable both-edges}#detail svg{height:auto;max-width:none!important;display:block;margin:auto;cursor:default}#detail [role="link"]{cursor:pointer}',
   '#detail details{border-top:1px solid var(--border);background:var(--wash);padding:10px 18px;max-height:min(210px,30dvh);flex:none;overflow:auto;font-size:15px;line-height:1.75}#detail summary{cursor:pointer;font-weight:590;color:var(--zt-topic);font-size:14px}#detail p{margin:5px 0 2px}',
   '@media(max-width:610px){#detail{width:100vw;height:100dvh;max-width:none;max-height:none;border-radius:0;border:0}#detail h2{display:none}#detail .tools{padding:8px 7px;gap:1px}#detail button{padding:4px 8px}#detail .stage{scrollbar-gutter:auto}}',
   '@media print{#detail,figure .enlarge{display:none!important}}'
 ].join('\n')
 document.head.append(css)
 const modal=document.createElement('dialog')
 modal.id='detail'
 modal.setAttribute('aria-label','放大图解')
 modal.innerHTML='<div class="tools"><h2></h2><button class="symbol minus" aria-label="缩小图解">−</button><output class="scale" aria-label="图像比例"></output><button class="symbol plus" aria-label="放大一级">+</button><button class="fit">整图</button><button class="wide">适宽</button><button class="save-svg" aria-label="保存当前分图为 SVG" title="保存当前分图为 SVG" hidden>↓ SVG</button><button class="symbol dismiss" autofocus aria-label="关闭图解">×</button></div><div class="stage" tabindex="0" role="region" aria-label="放大的图解，可上下左右滚动"></div><details><summary>读图提示</summary><p></p></details>'
 document.body.append(modal)
 const select=q=>modal.querySelector(q)
 const stage=select('.stage'),help=select('details')
 let base=424,boxH=0,w=424,mode='auto',svg
 function resize(next,reset=false){
   if(!modal.open||!svg)return
   const x=stage.clientWidth,h=stage.clientHeight
   const midX=(stage.scrollLeft+x/2)/Math.max(w,x),midY=(stage.scrollTop+h/2)/Math.max(boxH,h)
   const fit=Math.floor(Math.min(x,h*base/svg.viewBox.baseVal.height))
   const wide=x,lo=Math.min(fit,base)
   if(next==='auto'&&svg.dataset.panels)next=fit>=480?'fit':'wide'
   const target=next==='fit'?fit:next==='wide'?wide:next==='auto'?Math.max(Math.min(1.45*base,wide),Math.min(1.8*base,fit)):next
   mode=next
   w=Math.round(Math.min(Math.max(target,lo),Math.max(4*base,wide)))
   svg.style.width=w+'px'
   boxH=svg.getBoundingClientRect().height
   stage.scrollLeft=reset?0:w*midX-x/2
   stage.scrollTop=reset?0:boxH*midY-h/2
   select('.scale').textContent=Math.round(100*w/base)+'%'
   select('.fit').setAttribute('aria-pressed',String(next==='fit'))
   select('.wide').setAttribute('aria-pressed',String(next==='wide'))
   select('.minus').disabled=w<=lo
   select('.plus').disabled=w>=Math.max(4*base,wide)
 }
 // The offline reader and the catalogue reuse the exact Model layers.
 // No script is copied out of a Card. Local marks have a complete static view.
 const panelState=new WeakMap()
 function controls(svg,before,after,onPage){
   if(svg.dataset.panels!=='model')return
   const layers=Array.from(svg.querySelectorAll(':scope > g[data-panel]'))
   const data=layers.map(el=>JSON.parse(el.dataset.panel))
   const evidence=svg.dataset.evidence?JSON.parse(svg.dataset.evidence):null
   const buttons=(names,caption)=>{
     const row=document.createElement('div')
     row.className='method-controls'
     row.role='group'
     row.setAttribute('aria-label',caption)
     if(caption!=='选择分图'){
       const label=document.createElement('span')
       label.textContent=caption
       row.append(label)
     }
     for(const name of names){
       const node=document.createElement('button')
       node.type='button'
       node.textContent=name
       row.append(node)
     }
     return row
   }
   const state=panelState.get(svg)||{page:0,picks:data.map(d=>d.initial)}
   panelState.set(svg,state)
   const tabs=buttons(data.map(d=>d.tab),'选择分图')
   tabs.classList.add('method-pages')
   if(layers.length>1)before.before(tabs)
   const options=document.createElement('div')
   options.className='method-options'
   after.after(options)
   const set=(row,cur,change)=>{
     const items=Array.from(row.querySelectorAll('button'))
     items.forEach((btn,i)=>{
       btn.setAttribute('aria-pressed',String(cur===i))
       btn.onclick=()=>change(i)
       btn.onkeydown=e=>{
         if(!['ArrowLeft','ArrowRight'].includes(e.key))return
         e.preventDefault()
         e.stopPropagation()
         const n=(items.length+i+(e.key==='ArrowRight'?1:-1))%items.length
         items[n].focus()
         items[n].click()
       }
     })
   }
   function show(i){
     const layer=layers[i],d=data[i]
     state.page=i
     set(tabs,i,show)
     layers.forEach((g,j)=>{
       g.setAttribute('display',i===j?'inline':'none')
       if(i===j)g.setAttribute('transform',g.getAttribute('transform').replace(/^translate\([^)]+\)/,'translate(3 3)'))
     })
     svg.setAttribute('viewBox','0 0 424 '+(d.tall+42))
     svg.setAttribute('aria-label',layer.querySelector('desc').textContent)
     svg.querySelector('[data-foot]').setAttribute('transform','translate(0 '+(d.tall+4)+')')
     const row=buttons(d.choices,d.prompt)
     options.replaceChildren(...(d.choices.length?[row]:[]))
     if(evidence?.[i]?.length){
       const group=document.createElement('div')
       group.className='method-origin'
       group.append('本图依据')
       const pin=svg.querySelector('[data-foot] [data-zt]')
       const [first,name]=evidence[i][0]
       pin.dataset.zt=first
       pin.setAttribute('aria-label','在 ZT 查看依据　'+name)
       pin.querySelector('title').textContent=name
       for(const [,title,url]of evidence[i]){
         const a=document.createElement('a')
         a.href=url
         a.target='_blank'
         a.rel='noopener'
         a.textContent=title+' ↗'
         group.append(a)
       }
       options.append(group)
     }
     function apply(n){
       set(row,n,apply)
       state.picks[i]=n
       for(const a of layer.querySelectorAll('[data-state]'))a.setAttribute('display',Number(a.dataset.state)===n?'inline':'none')
       for(const a of layer.querySelectorAll('[data-focus]'))a.style.opacity=!n||a.dataset.focus.split(' ').includes(String(n))?1:.21
     }
     apply(state.picks[i])
     onPage?.()
   }
   show(state.page)
 }
 // MathJax uses local paths. A second copy must not resolve glyphs or
 // markers in a hidden layer of the underlying article.
 function clonePanel(original,copy){
   const ids=new Set([...copy.querySelectorAll('[id]')].map(n=>n.id))
   for(const n of copy.querySelectorAll('[id]'))n.id='detail-'+n.id
   const refs=['href','marker-end','marker-start','marker-mid','clip-path','mask','fill','stroke','filter']
   for(const n of copy.querySelectorAll(refs.map(k=>'['+k+']').join(','))){
     for(const k of refs){
       const v=n.getAttribute(k)
       if(v)n.setAttribute(k,v.replace(/#([\w-]+)/,(_,id)=>ids.has(id)?'#detail-'+id:'#'+id))
     }
   }
   panelState.set(copy,structuredClone(panelState.get(original)))
 }
 function open(fig){
   const original=fig.querySelector('svg')
   const guide=fig.previousElementSibling
   select('h2').textContent=original.querySelector('title')?.textContent||'图解'
   help.open=false
   help.hidden=!guide?.classList.contains('guide')
   select('details p').textContent=help.hidden?'':guide.textContent
   svg=original.cloneNode(true)
   base=svg.viewBox.baseVal.width
   select('.save-svg').hidden=svg.dataset.panels!=='model'
   stage.replaceChildren(svg)
   if(svg.dataset.panels){
     clonePanel(original,svg)
     controls(svg,stage,stage,()=>resize(mode,true))
   }
   const hit=svg.querySelector('[role="link"]')
   if(hit){
     const origin=original.querySelector('[role="link"]')
     hit.onclick=()=>hit.dataset.zt&&origin.onclick?origin.onclick.call(hit):origin.dispatchEvent(new MouseEvent('click',{bubbles:true}))
     hit.onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();hit.onclick()}}
   }
   modal.showModal()
   resize('auto',true)
 }
 // Export the current detail state without hidden layers, site styles or addresses.
 function selectedSheet(){
   const state=panelState.get(svg)
   const layer=svg.querySelectorAll(':scope > g[data-panel]')[state.page]
   const view={...JSON.parse(layer.dataset.panel),id:layer.id}
   const copy=document.createElementNS('http://www.w3.org/2000/svg','svg')
   copy.id=layer.id
   copy.setAttribute('font-size','12')
   copy.setAttribute('role','img')
   for(const child of layer.childNodes)copy.append(child.cloneNode(true))
   for(const el of copy.querySelectorAll('[data-focus]'))el.style.removeProperty('opacity')
   const raw=new XMLSerializer().serializeToString(copy)
   const theme=document.documentElement.dataset.theme==='dark'?'dark':'light'
   const choice=state.picks[state.page]
   const result=freezeDrawing(raw,view,theme,choice,diagramPalettes,DOMParser,XMLSerializer)
   const stem=layer.id.replace(/^detail-zm/,'').replace(/v(\d+)$/,'-$1')
   return {result,name:stem+'-'+(choice+1)+'-'+theme+'.svg'}
 }
 select('.save-svg').onclick=()=>{
   const file=selectedSheet()
   const data=new Blob([file.result],{type:'image/svg+xml;charset=utf-8'})
   const a=document.createElement('a')
   a.download=file.name
   a.href=URL.createObjectURL(data)
   document.body.append(a)
   a.click()
   a.remove()
   setTimeout(()=>URL.revokeObjectURL(a.href),30000)
 }
 select('.dismiss').onclick=()=>modal.close()
 select('.fit').onclick=()=>resize('fit',true)
 select('.wide').onclick=()=>resize('wide',true)
 select('.plus').onclick=()=>resize(w*1.25)
 select('.minus').onclick=()=>resize(w/1.25)
 modal.addEventListener('keydown',e=>{
   if(e.ctrlKey||e.metaKey||e.altKey)return
   if(e.key==='+'||e.key==='=')resize(w*1.25)
   else if(e.key==='-')resize(w/1.25)
   else if(e.key==='0')resize('fit',true)
   else return
   e.preventDefault()
 })
 modal.onclick=e=>{
   if(e.target!==modal)return
   const b=modal.getBoundingClientRect()
   if(e.clientX<b.left||e.clientX>b.right||e.clientY<b.top||e.clientY>b.bottom)modal.close()
 }
 modal.onclose=()=>{if(!modal.open){stage.replaceChildren();modal.querySelectorAll('.method-pages,.method-options').forEach(n=>n.remove());svg=null}}
 new ResizeObserver(()=>{if(modal.open&&typeof mode==='string')resize(mode)}).observe(stage)
 addEventListener('hashchange',()=>{if(modal.open)modal.close()})
 return parent=>{
   for(const fig of parent.querySelectorAll('article figure')){
     if(fig.querySelector('.enlarge'))continue
     const source=fig.querySelector('svg')
     if(source?.dataset.panels)controls(source,source,source)
     const button=document.createElement('button')
     button.className='enlarge'
     button.type='button'
     button.setAttribute('aria-haspopup','dialog')
     button.setAttribute('aria-controls','detail')
     button.textContent='放大图解'
     button.onclick=()=>open(fig)
     fig.append(button)
     fig.querySelector('svg').addEventListener('click',e=>{
       if(!e.target.closest('[role="link"]'))button.click()
     })
   }
 }
})()

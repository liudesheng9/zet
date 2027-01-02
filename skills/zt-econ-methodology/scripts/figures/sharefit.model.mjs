// Owner: Xingtong Chen
// BLP (1995) ``3,5,6.2,6.5. Topology is specific to the nested estimator.
// The two plots share one exactly reproducible, explicitly hypothetical market.
import {kit,bind,scaleLinear,area,edges,rect,dot,hair,mix,group,jump,pin,labels,axes,series,panel} from './model-kit.mjs'
import {ink,muted,paper,rule,navy,teal,ochre} from './model-kit.mjs'
import {market,trial} from './market.mjs'
const {tone}=kit
const R=String.raw
const blueWash=tone('emp')[1],greenWash=tone('set')[1]
const W=636
const scope=(k,s)=>group(s,'data-focus="'+k+'"')
const fixed=(n,k=2)=>n.toFixed(k).replace('-','−')
const pct=v=>fixed(v*100)+'%'
const state=(i,d,html)=>group(html,`data-state="${i}"${i===d?'':' display="none"'}`)
const art=cfg=>body=>panel({w:W,...cfg},body)

async function logic(){
  const draw=art({h:566,id:'zmbLoop',tab:'一 · 两层循环',heading:'BLP 的内层和外层各在求什么',
    desc:'外层给定一组偏好参数。内层逐年调整各车的共同效用，直至预测份额符合观测。利用共同效用和选择概率还原质量与成本冲击，求本轮的最小矩距离。外层依据各轮得分决定下次试什么，换一组参数就重新反演。',
    prompt:'沿回路读',choices:['完整过程','内层 · 调效用','外层 · 换参数'],initial:0})
  // Never let the small loop terminate at the estimator. Its exit *forks*
  // into two sources of restrictions, which meet again in the GMM score.
  const trialBox=jump('search',
    rect(56,6,572,58,blueWash,navy,9,1.15,.68)+pin(609,15,navy)+
    await labels([
      [74,34,R`外层　试一组偏好参数 $\eta=(\alpha,\sigma)$`,17,navy,true,'start',308],
      [489,23,'用同一批价格、份额和家庭抽样',12.8,muted,false,'middle',220],
      [489,44,'改变价格敏感度和偏好差异',12.8,ink,false,'middle',220]
    ]),'第 6.5 节　非线性搜索的对象')
  const toInner=edges([['M342 65V84','emp',1.75]])
  let middle=rect(56,86,572,180,mix(greenWash,58),teal,11,1.15,.57)
  middle+=await labels([
    [74,106,R`内层　固定 $\eta$，逐年推算每款车的共同效用`,16.3,teal,true,'start',382],
    [608,106,R`停止条件　$\max_j |e_j|<\varepsilon$`,13.7,teal,false,'end',213]
  ])
  middle+=edges([['M203 159H228','set'],['M393 159H418','set'],
    ['M463 192V218Q463 232 449 232H422','set',1.8],
    ['M183 232H151Q137 232 137 218V193','set',1.8]])
  const nodes=[
    [73,129,'从当前的效用出发',R`每款车一个 $\delta_j^r$`],
    [230,162,'算家庭选各车的概率',R`加权得到份额 $\hat s_j^r$`],
    [420,189,'各车份额都足够接近吗',R`$e_j=\ln s_j^{\rm obs}-\ln\hat s_j^r$`]]
  middle+=bind('rect',nodes,a=>a.attr('x',d=>d[0]).attr('y',128).attr('width',d=>d[1]).attr('height',63).attr('rx',7)
    .attr('stroke',teal).attr('stroke-opacity',.52).attr('fill',paper))
  middle+=await labels(nodes.flatMap(([x,w,head,sub],i)=>[
    [x+w/2,146.5,head,14.2,ink,true,'middle',w-10],
    [x+w/2,171,sub,i===2?15.5:13.6,teal,false,'middle',w-10]
  ]))
  middle+=jump('invert',
    rect(184,211,236,42,greenWash,teal,8,1.05,.62)+pin(403,219,teal)+
    await labels([[300,231,R`否　同时改 $\delta_j^{r+1}=\delta_j^r+e_j$`,15.8,teal,true,'middle',211]]),
    '第 6.2 节　对数份额误差如何更新共同效用')
  // The exit belongs to both readings. At the observed prices the returned
  // probabilities feed the price Jacobian without another share inversion.
  const out=edges([['M563 192V236Q563 252 547 252H452Q437 252 437 267V274','set',1.65],
    ['M206 294H198Q191 294 191 303V315','ink',1.4],
    ['M474 294H487Q494 294 494 303V315','ink',1.4]])
  const handoff=rect(207,275,267,37,paper,teal,18,1.2,.65)+
    await labels([[340,293,R`是　得到 $\delta^*$ 和家庭选择概率 $P^*$`,14.8,teal,true,'middle',256]])
  const demand=jump('moments',
    rect(56,317,270,74,paper,navy,8,1,.55)+pin(308,326,navy)+
    await labels([[191,337,'需求侧　扣掉可见属性的作用',14.5,navy,true,'middle',248],
      [191,367,R`未观测质量　$\xi=\delta^*-X\bar\beta$`,15,ink,false,'middle',248]]),'第 5 节　构造需求与成本残差')
  const supply=jump('price',
    rect(358,317,270,74,paper,navy,8,1,.55)+pin(610,326,navy)+
    await labels([[493,337,'供给侧　由替代关系推回成本',14.5,navy,true,'middle',247],
      [493,367,R`成本冲击　$\omega=\ln(p-\Delta^{-1}s)-w\gamma$`,14.9,ink,false,'middle',248]]),'第 3 节　同厂车型的价格反应和加成')
  const assess=edges([['M191 392V413','emp'],['M494 392V413','emp']])+
    jump('search',rect(56,415,572,67,blueWash,navy,9,1.14,.65)+pin(609,424,navy)+
    await labels([[74,434,'这一组偏好的得分',15.3,navy,true,'start'],
      [74,460,R`$Q^*(\eta)=\min_{\bar\beta,\gamma}\ g^\prime Wg$`,17,navy,true,'start',243],
      [462,435,R`先求这一轮最合适的 $\bar\beta$ 和 $\gamma$`,14,ink,false,'middle',292],
      [462,459,'工具与残差的关联越弱，得分越低',13.6,ink,false,'middle',298]]),
    '第 6.5 节　求出线性系数后比较矩距离')
  const feed=edges([
    ['M342 483V491Q342 497 335 497H187Q180 497 180 504V512','emp',1.4],
    ['M342 483V491Q342 497 349 497H486Q493 497 493 504V512','emp',1.4],
    ['M55 535H37Q17 535 17 515V292','emp',2.1],
    ['M17 292V54Q17 35 36 35H54','emp',2.1]
  ])+rect(56,514,270,43,blueWash,navy,8,1,.6)+rect(358,514,270,43,paper,navy,8,1,.6)+
  await labels([
    [191,535,R`换一组 $\eta$，从头再算一遍`,15,navy,true,'middle',249],
    [493,535,R`搜索结束，保留 $Q^*$ 最小的一组`,14.5,navy,true,'middle',251]
  ])
  return draw(trialBox+toInner+scope('1',middle)+out+handoff+scope('2',demand+supply+assess+feed))
}

const results=Array.from({length:201},(_,i)=>trial(i/100))
const A=results[0],B=results[100],best=results.reduce((a,b)=>a.q<b.q?a:b)
const observed=pct(market.s[1])
const examples=[A,B]
const trialName=t=>t===A?'甲':'乙'
const typeset=e=>Math.abs(e)>.001?fixed(e,3):e.toExponential(1).replace(/([\d.]+)e(-?\d+)/,'$1\\times10^{$2}')
const lineKey=(x,y,color,dash)=>`<path d="M${x} ${y}h26" fill="none" stroke="${color}" stroke-width="2.5" stroke-linecap="round"${dash?' stroke-dasharray="'+dash+'"':''}/>`
const slab=(x,y,w,h)=>rect(x,y,w,h,paper,rule,9)
const title=async(text,sub)=>await labels([[10,18,text,18,ink,true,'start',510],[624,18,'虚构市场 · 6 款车',13,ochre,true,'end',115],[10,47,sub,14,muted,false,'start',614]])+hair(10,67,616)
const bookEnd=async (key,note,text)=>jump(key,rect(8,515,620,40,greenWash,teal,7,1,.48)+pin(607,532,teal)+await labels([[22,534,text,14.1,teal,true,'start',574]]),note)
const table=async(cols,data)=>{
  let s=hair(9,410,618)+hair(9,455,618)
  s+=await labels(cols.map(([x,h],i)=>[x,391,h,13.1,muted,false,i?'middle':'start']))
  for(const [i,d]of data.entries()){
    const y=433+i*44
    const labelsForRow=cols.map(([x,,at],k)=>[x,y,d[k],14.3,i?teal:ink,true,at||'middle']).filter(([,,t])=>t)
    s+=await labels(labelsForRow)
  }
  return s
}
async function inside(){
  const steps=[0,1,2,5,10,20,32],initial=0
  const draw=art({h:564,id:'zmbInside',tab:'二 · 内层反演',heading:'为什么两组偏好都能还原同一份额',
    desc:'两次从零效用出发，六款车同时调整。甲经过二十次、乙经过三十二次更新后，最大对数份额差均小于十的负十次方。两次都得到第二款车百分之三的份额，其购买者构成却不同。',
    prompt:'查看乙的更新',choices:steps.map(i=>i?'第 '+i+' 次':'起点'),initial})
  let g=await title('内层　份额相同，买车的会是同一批人吗',
    R`固定 $\alpha=4$。甲取 $\sigma=0$，乙取 $\sigma=1$。两次都从 $\delta=0$ 出发，直到六款车的份额都对上。`)
  const box={left:68,top:119,pw:315,ph:173}
  const x=scaleLinear([0,32],[box.left,box.left+box.pw])
  const y=scaleLinear([-11,1],[box.top+box.ph,box.top])
  const exps=[-10,-8,-6,-4,-2,0]
  g+=lineKey(69,90,muted,'6 4')+lineKey(231,90,teal)
  g+=await labels([[103,89,R`甲　$\sigma=0$`,13.7,muted,true,'start'],[266,89,R`乙　$\sigma=1$`,13.7,teal,true,'start']])
  g+=await axes(x,y,box,{label:R`更新次数 $r$`,ticks:[0,4,8,12,16,20,24,28,32].map(n=>[n,''+n]),minor:false},
    {label:R`最大对数份额差 $\max_j |e_j|$`,ticks:exps.map(n=>[n,n===0?'1':'$10^{'+n+'}$']),minor:false})
  g+=edges([[`M68 ${y(-10)}H383`,'asm',1.5,'3 3',false]])
  g+=await labels([[79,y(-10)-13,'演示停止线',12.2,ochre,true,'start']])
  g+=series([{values:A.history,color:muted,dash:'6 4',weight:2.1},{values:B.history,color:teal,weight:2.55}],
    v=>x(v.step),v=>y(Math.log10(v.max)))
  for(const [i,t] of examples.entries()){
    const z=t.history.at(-1)
    g+=dot(x(z.step),y(Math.log10(z.max)),3.4,i?teal:muted)
  }
  g+=slab(406,82,219,253)
  g+=await labels([[21,362,'两组都收敛后，再看第 2 款车',15.6,ink,true,'start'],
    [612,362,'两类家庭各占一半',13,muted,false,'end']])
  // A live cursor on the error plot and a numerically linked update of one car.
  for(const [i,r] of steps.entries()){
    const a=B.history[r],b=B.history[r+1]
    const h=a.share[1],gap=a.gap[1],pos=y(Math.log10(a.max))
    const path=r<=5?`M${x(r)} ${pos}V${y(-10)-24}M${x(r)} ${y(-10)-3}V292`:`M${x(r)} ${pos}V292`
    const cursor=r>0&&r<32?edges([[path,'set',1.2,'2 3',false]]):''
    let c=cursor+
      dot(x(r),pos,7,teal,greenWash,1.1)+dot(x(r),pos,3,teal,teal)
    const val=h=>r<10?pct(h):r<20?fixed(h*100,4)+'%':fixed(h*100,6)+'%'
    c+=await labels([
      [420,102,r?'乙　更新 '+r+' 次后':'乙　还没更新时',14.6,teal,true,'start',190],
      [420,130,'第 2 款车',13.6,muted,false,'start'],[610,130,'目标 '+observed,13.4,ink,false,'end'],
      [420,159,'预测份额',13.3,muted,false,'start'],[610,158,val(h),16.4,teal,true,'end'],
      [420,188,R`当前效用 $\delta_2$`,13.3,muted,false,'start'],[610,188,fixed(a.delta[1],3),14.5,ink,true,'end'],
      [420,216,R`对数差 $e_2$`,13.3,muted,false,'start'],[610,216,Math.abs(gap)>.001?fixed(gap,3):'$'+typeset(gap)+'$',14,ink,true,'end'],
      [515,260,b?'预测偏高，调低共同效用':'六款车全部达到精度要求',13.8,teal,true,'middle',195],
      [515,288,b?'下一次预测为 '+val(b.share[1]):'把结果交给外层',13.6,ink,false,'middle',198],
      [515,315,R`最大偏差为 `+'$'+typeset(a.max)+'$',12.8,muted,false,'middle',196]
    ])+hair(420,239,191)
    g+=state(i,initial,c)
  }
  const cols=[[21,'试算','start'],[150,R`共同效用 $\delta_2^*$`],[284,R`购买率 $(\nu=-1)$`],[443,R`购买率 $(\nu=+1)$`],[577,'平均份额']]
  g+=await table(cols,examples.map(t=>[trialName(t)+'　$\\sigma='+t.sigma+'$',fixed(t.delta[1],3),null,null,pct(t.share[1])]))
  // Matched lengths: each half of the population has its own 0–6% scale.
  const L=scaleLinear([0,.06],[0,65])
  for(const [i,t]of examples.entries()){
    const y=433+44*i
    const color=i?teal:muted
    const bars=t.prob.map((p,j)=>({v:p[1],x:cols[j+2][0]-64}))
    for(const {v,x}of bars)g+=rect(x,y-4,65,8,rule,'none',2)+rect(x,y-4,L(v),8,color,'none',.8)
    g+=await labels(bars.map(({v,x})=>[x+128,y,pct(v),13.6,color,true,'end']))
  }
  g+=await bookEnd('derivatives','第 6.2 节　选择概率怎样进入价格导数','两组都解释了 3% 的份额。乙的买家几乎都来自更偏爱这项属性的家庭。')
  return draw(g)
}

async function outside(){
  const picks=[A,results[50],best,B,results[150],results[200]],initial=picks.indexOf(best)
  const draw=art({h:564,id:'zmbOutside',tab:'三 · 外层搜索',heading:'份额一样时，外层凭什么选参数',
    desc:'固定收入效用系数为四，在零至二之间试二百零一个偏好离散度。每一点都重新反演并求解线性参数。绿、橙两个区域厚度分别表示需求和成本矩的平方和。两者之和在网格上以零点九四处最小。',
    prompt:'查看这组偏好',choices:picks.map(t=>(t===A?'甲 ':t===B?'乙 ':'')+'σ = '+t.sigma),initial})
  let g=await title('外层　份额都对上了，凭什么挑一组偏好',
    R`每个点都已完成内层反演。这里把两类矩各自的平方和相加。绿色和橙色越薄，蓝线越低。`)
  const box={left:68,top:119,pw:315,ph:173}
  const x=scaleLinear([0,2],[box.left,box.left+box.pw])
  const y=scaleLinear([0,8],[box.top+box.ph,box.top])
  const display=v=>v*1e5
  const priceShare=t=>-t.D[1][0]/t.D[1][1]
  const val=t=>display(t.q)
  const demand=t=>display(t.demand.q)
  const supply=t=>display(t.supply.q)
  const fill=(lo,hi,color)=>{
    const a=area().x(d=>x(d.sigma)).y0(d=>y(lo(d))).y1(d=>y(hi(d))).digits(2)
    return bind('path',[results],u=>u.attr('d',a).attr('fill',color).attr('stroke','none'))
  }
  g+=rect(65,84,16,11,mix(teal,22),teal,2,1,.6)+rect(170,84,16,11,mix(ochre,23),ochre,2,1,.6)+lineKey(278,90,navy)
  g+=await labels([[88,89,'需求矩',13.7,teal,true,'start'],[193,89,'成本矩',13.7,ochre,true,'start'],[311,89,'合计',13.7,navy,true,'start']])
  g+=fill(()=>0,demand,mix(teal,22))+fill(demand,val,mix(ochre,23))
  g+=await axes(x,y,box,{label:R`偏好离散度 $\sigma$`,ticks:[0,.5,1,1.5,2].map(v=>[v,''+v])},
    {label:R`本轮得分 $Q^*(\sigma)\times 10^5$`,ticks:4})
  g+=series([{values:results,color:teal,weight:1.55}],
    t=>x(t.sigma),t=>y(demand(t)))
  // The upper boundary of the orange area is the full profiled objective.
  g+=series([{values:results,color:navy,weight:2.55}],v=>x(v.sigma),v=>y(val(v)))
  const bx=x(best.sigma),by=y(val(best))
  g+=edges([[`M${bx} ${by-6}V174`,'emp',1.15,'3 3',false]])+
    await labels([[bx,145,'网格最低点',13.4,navy,true],[bx,164,'$\\sigma='+best.sigma+'$',14,navy,true]])+
    dot(bx,by,4,navy)
  g+=slab(406,82,219,253)
  for(const [i,t]of picks.entries()){
    const u=x(t.sigma),v=y(val(t))
    const names=['甲','试算','网格最低点','乙','试算','试算']
    const q=val(t),h=demand(t),l=supply(t)
    const k=scaleLinear([0,q],[0,189])
    const decomp=[[0,h,teal],[h,l,ochre]]
    const cursor=edges([[`M${u} ${v}V292`,'emp',1.2,'2 3',false]])+dot(u,v,7,navy,blueWash,1.2)+dot(u,v,3,navy,navy)
    const strip=bind('rect',decomp,a=>a.attr('x',d=>421+k(d[0])).attr('y',263)
      .attr('width',d=>k(d[1])).attr('height',7).attr('fill',d=>d[2]))
    g+=state(i,initial,cursor+
      await labels([
        [420,103,names[i],14.5,navy,true,'start'],[610,103,'$\\sigma='+t.sigma+'$',15,navy,true,'end'],
        [420,134,'第 2 款车份额',13.4,muted,false,'start'],[610,134,pct(t.share[1]),14.3,ink,true,'end'],
        [420,165,'需求矩得分',13.7,teal,false,'start'],[610,165,fixed(h,3),14.8,teal,true,'end'],
        [420,193,'成本矩得分',13.7,ochre,false,'start'],[610,193,fixed(l,3),14.8,ochre,true,'end'],
        [420,237,'合计',15,navy,true,'start'],[610,237,fixed(q,3),18,navy,true,'end'],
        [515,292,t===best?'本次网格的最小值':'比最低点高 '+fixed(q-val(best),3),13.8,ink,true],
        [515,316,'得分均放大十万倍',12.6,muted]
      ])+hair(420,213,191)+strip)
  }
  g+=await labels([[21,362,'第 2 款车微幅提价后',15.6,ink,true,'start'],
    [615,362,'同厂分流率指流失顾客中转买第 1 款车的比例',12.8,muted,false,'end']])
  const cols=[[21,'试算','start'],[151,'原份额'],[262,'同厂分流率'],[391,'估计加成'],[502,'边际成本'],[592,'得分']]
  g+=await table(cols,examples.map(t=>[trialName(t)+'　$\\sigma='+t.sigma+'$',pct(t.share[1]),pct(priceShare(t)),
    fixed(t.margin[1],3),fixed(t.cost[1],3),fixed(val(t),3)]))
  g+=jump('search',rect(8,515,620,40,blueWash,navy,7,1,.48)+pin(607,532,navy)+
    await labels([[22,534,R`演示固定 $\alpha=4$，每隔 $0.01$ 试一次 $\sigma$。原文用单纯形法同时搜索多个参数。`,14,navy,true,'start',573]]),
    '第 6.5 节　原文如何在多维空间中搜索')
  return draw(g)
}

export async function pages(){return [await logic(),await inside(),await outside()]}

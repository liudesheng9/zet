// Owner: Xingtong Chen
const R=String.raw
const s=.49
const game=(a,b)=>{
 const payoff=(ownsA,cash)=>[(ownsA?100*a+50*b:50*a)+cash-76*a,(ownsA?50*b:100*b+50*a)-cash-76*b]
 const draw=payoff(true,0).map((v,i)=>Math.round(10*(s*v+(1-s)*payoff(false,0)[i]))/10)
 const buy=payoff(false,23),counter=payoff(true,-50)
 const react=buy[0]>counter[0]?buy:counter,final=react[1]>draw[1]?react:draw
 return {draw,buy,counter,react,final}
}
const outcomes=[[1,1],[0,1],[1,0],[0,0]].map(z=>game(...z))
const [both,bOnly,aOnly,none]=outcomes.map(g=>g.final)
const advantage=mu=>mu*(both[1]-aOnly[1])+(1-mu)*(bOnly[1]-none[1])
const pair=z=>'甲 '+z[0]+'，乙 '+z[1]
export default {
 title:'先解买断的选择，再看谁肯投资',
 guide:'乙提出买断后要留给甲最后一次选择。两人都投资时，甲会反买，乙提前看见这一步，因而保留抽签。把其他三种情况也按同样次序推回去，就能用四对所得检查乙是否愿意先花掉投资成本。',
 lesson:'反买权即使没有行使，也会改变投资的回报',
 rule:'机器的初始抽签概率固定。倒推谁会买断后，再改变甲是否投资的概率。乙始终投资需要其期望优势非负。',
 pages:[
 {type:'plot',tab:'固定的抽签',title:'只调整中签概率为什么凑不齐两笔成本',
 intro:'横轴是甲拿到机器的概率。两条线只算各自多做一项改进能带来的回报，还没有扣掉成本。',
 x:['甲中签的概率',0,1,[0,.25,.5,.75,1]],y:['追加回报',45,105,[50,60,70,80,90,100]],
 lines:[['甲',x=>50+50*x,'blue'],['乙',x=>100-50*x,'green','dash']],horizontal:[[76,'成本 76','orange']],
 states:[['各一半',.5,'两人都只能收回 75，各差一元。'],['甲恰好够',.52,'甲得到 76，乙只能得到 74。'],['乙恰好够',.48,'乙得到 76，甲只能得到 74。']],
 foot:'追加回报相加始终只有 150，低于两笔投资成本合计的 152。'},
 {type:'compare',tab:'倒推买断',title:'甲可以反买以后，乙实际能拿到多少钱',
 intro:'甲中签概率 0.49。左列列出发起买断后甲的两种净所得，右列把乙预见的结果与抽签比较。',
 columns:['甲收 23 或反付 50','乙发起买断或保留抽签'],
 rows:outcomes.map((g,i)=>[['都投','只乙投','只甲投','都不投'][i],'接受 '+g.buy[0]+'，反买 '+g.counter[0], '发起得 '+g.react[1]+'，抽签得 '+g.draw[1]]),
 focus:outcomes.map((g,i)=>[['都投','只乙投','只甲投','都不投'][i],[i],(g.final===g.draw?'乙保留抽签机会。':'乙买断，甲接受。')+'最终净得 '+pair(g.final)+'。']),
 foot:'两人都投时，乙若发起只得 24，低于抽签的 25。'},
 {type:'plot',tab:'事前的投资',title:'要让乙一直投资，甲投资的概率上限是多少',
 intro:'横轴换成甲投资的概率。纵轴为乙投资比不投多得的钱，用四种事后所得加权计算。',
 x:['甲投资的概率',0,1,[[0,'0'],[1/3,'1/3'],[2/3,'2/3'],[1,'1']]],y:['乙投资的净优势',-2.2,1.3,[-2,-1,0,1]],
 lines:[['多得的金额',advantage,'green']],horizontal:[[0,'无差异','gray']],bands:[[0,1/3,'green']],
 states:[['三分之一',1/3,'甲乙都无差异，乙可以一直投。总净收益达到 32。'],['甲不投',0,'乙投比不投多得 1。甲若改投，自己仍为 23。'],['甲必投',1,'乙投只得 25，不投得 27。双方必投并非均衡。']],
 foot:'甲投资概率不超过三分之一时，乙没有单方面放弃投资的理由。'}
 ]
}

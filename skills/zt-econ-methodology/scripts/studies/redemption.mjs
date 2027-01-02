// Owner: Xingtong Chen
const V=1,F=.2,a=1.2,x=.3,z=.4
function solve(d){
 const p=V-x+d,t=(V-z+F-a*d)/(1-a*d/p),f=t-(V-z)
 return {p,t,f,d,q:(V/p-1)/(V/t-1),first:d/p,second:f/t}
}
const full=solve(F), edge=solve(7/36)
function choice(q){
 if(q<=full.q)return full
 let lo=0,hi=F
 for(let k=0;k<58;k++){
  const m=(lo+hi)/2
  if(solve(m).q>q)lo=m;else hi=m
 }
 return solve((lo+hi)/2)
}
const asks=t=>t-(V-z),offers=t=>F-a*F*(1-t/full.p)
const fixed=n=>n.toFixed(4)
const figureRecord={
 title:'价格下跌后，经理究竟卖了多少',
 guide:'在同一价格上，一条线给出买完剩余资产需要的资金，另一条线给出业绩受损后还能留下的钱。交点决定了第二期的价格。要知道是否真的减持，还得在这个价格上算出保住旧仓位需要多少，再看第一期有没有留下足够的现金。',
 lesson:'现金不够支付额外赎回时才需要卖',
 rule:'先固定首期投入，同时求坏情形的价格和可用资金。再改变坏情形的概率，逐次重求首期投入和两期持有量。',
 pages:[
 {type:'plot',tab:'价格与资金',title:'第二期的价格为什么会低于 0.8',intro:'按原文算例，第一期满仓，悲观程度由 0.3 加深为 0.4。横轴每个价格都要同时满足两种资金要求。',
 x:['第二期价格',.7,.84,[.7,.72,.74,.76,.78,.8,.82,.84]],y:['资金',.09,.25],
 lines:[['出清所需',asks,'blue'],['按业绩留下',offers,'green'],['补足原有资金',t=>F,'gray','dash']],points:[[full.t,full.f,'同时满足','orange'],[.8,F,'补足资金','gray']],
 states:[['补足时',.8,'若价格为 0.8，需要 0.2，但按业绩只留 '+fixed(offers(.8))+'，买不完。'],['交点',full.t,'两边同为 '+fixed(full.f)+'，故价格为 '+fixed(full.t)+'。'],['更低时',.72,'若价格为 0.72，能留下 '+fixed(offers(.72))+'，已多于所需的 0.12。']],
 foot:'若第一期满仓，按业绩调整资金会将原本 0.1 的跌幅扩大到约 0.1364。'},
 {type:'bars',tab:'保住旧仓位',title:'跌到均衡价格时，原来的份数还买得回来吗',intro:'原文参数不变，第二期悲观加深。按不同的首期投入重求两期价格，下列每行都比较同一仓位。',x:['第二期所需和可用的金额',.147,.188],mode:'dumbbell',series:['保留原份数需要','业绩调整后可用'],digits:4,colors:['orange','green'],
 rows:[full,edge,choice(.5)].map(({t,first,f},i)=>[['第一期满仓','恰好不卖','下跌概率一半'][i],t*first,f]),
 focus:[['缺钱',[0],'满仓时没有备用现金，缺口约为 '+fixed(full.t*full.first-full.f)+'。'],['刚好够用',[1],'初期只投入 '+fixed(edge.d)+'，余下的现金正好抵额外赎回。'],['还能多买',[2],'当下跌概率为一半，第一期留了更多钱，下跌时仍有余力。']],foot:'可用金额低于保留原份数的成本，才说明经理被迫卖出了资产。'},
 {type:'plot',tab:'两道分界',title:'开始留钱以后，仍有一段区间要被迫卖出',intro:'按式（8）逐点重算。横轴是事先预期的下跌概率，第二期持有量只取下跌真的发生时的结果。',
 x:['悲观加深的概率',.3,.55,[.3,.35,.4,.45,.5,.55]],y:['占资产总量的份额',.18,.24],
 lines:[['首期持有',q=>choice(q).first,'blue'],['次期持有',q=>choice(q).second,'green','dash']],bands:[[full.q,edge.q,'orange']],
 states:[['开始留钱',full.q,'按方程复算，首个界限为 '+full.q.toFixed(3)+'，原文报 0.35。'],['仍需卖出',.37,'首期持有 '+fixed(choice(.37).first)+'，次期降到 '+fixed(choice(.37).second)+'，现金还不够。'],['不再减持',edge.q,'两期持有量均为 '+fixed(edge.first)+'，下跌概率约为 '+edge.q.toFixed(3)+'。'],['一半概率',.5,'首期投入 '+fixed(choice(.5).d)+'，若继续下跌，持有量增至 '+fixed(choice(.5).second)+'。']],
 foot:'阴影从首期开始留现金延伸到两条线相交，交点右侧才有余钱加仓。'}
 ]
}
figureRecord.pages[1].category="持仓条件"
export default figureRecord

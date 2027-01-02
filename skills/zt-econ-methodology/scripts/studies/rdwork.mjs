// Owner: Xingtong Chen
const payoff=s=>(1-s)/(.4+s)
const rho=1,h=.22,leader=.5
function solve(d) {
 const tie=(1-d)*leader
 const a=rho+h,z=Math.sqrt(a*a+2*(leader-tie))-a
 const b=a+z,t=Math.sqrt(b*b+2*tie+z*z)-b
 const m=2*z/(2*z+t+h),x=2*m*(t+h)
 return {z,t,m,x}
}
const grid=['竞争程度',.5,1,[.5,.6,.7,.8,.9,1]]
const peak=Array.from({length:501},(_,i)=>.5+i/1000).reduce((p,d)=>solve(d).x>solve(p).x?d:p,.5)
const choices=[['较弱',.5],['最高点附近',peak],['最强',1]]
export default {title:'先算谁做研究，再算哪一步等得更久',
guide:'第一图把个人回报都折成当期工资，看多一人做研究怎样改变其他人的选择。后两图换成逐级追赶的行业。竞争同时改变两家各自的努力和行业处在两种状态的时间，只有重新计算这两项，才知道全行业的创新怎样变。',
lesson:'领先后的利润和追赶所需的时间都影响创新',
rule:'首图按基础模型式（1.5）演示。后两图使用另一组参数，按式（1.14）至（1.16）重解每个竞争程度下并列和落后者的速率与稳态占比。',
pages:[
{type:'plot',tab:'职业选择',title:'当研究者越来越多，下一项发明还值多少工资',
intro:'基础模型演示。把生产工资定为一，研究预期回报等于生产人数占比除以研究占比加 0.4 的和。',
x:['研究人数占比',0,.9,[[0,'0'],[.15,'15%'],[.3,'30%'],[.6,'60%'],[.9,'90%']]],y:['相对于生产工资的回报',0,2.7],
lines:[['做研究',payoff,'blue'],['去生产',x=>1,'orange','dash']],
points:[[.3,1,'回报相等','green']],
states:[['无人研究',0,'研究的预期回报是工资的 2.5 倍，会吸引人离开生产。'],['三成研究',.3,'两边回报都是一，职业选择与研究人数相容。'],['六成研究',.6,'研究只值工资的四成，生产市场变小，成功后还更快被取代。']],
foot:'只有两种工作都有人做的内点，才要求预期回报恰好相等。'},
{type:'plot',tab:'突破和追赶',title:'竞争更强，为什么并列者更想突破而落后者放慢',
intro:'逐级追赶的演示取质量倍率二、贴现率一、额外追赶速率 0.22。图里只画企业自己的研发。',
x:grid,y:['各企业的研发速率',0,.4],
lines:[['并列的一家',d=>solve(d).z,'blue'],['落后的一家',d=>solve(d).t,'orange','dash']],
states:choices.map(([s,d])=>[s,d,'竞争程度 '+d+'。并列时每家速率 '+solve(d).z.toFixed(3)+'，落后者自身追赶速率 '+solve(d).t.toFixed(3)+'。']),
foot:'并列有两家都能先走一步，落后时还有额外追赶机会。',},
{type:'plot',tab:'全行业的速率',title:'两种状态停留的时间变了，创新总速率先升后降',
intro:'沿用前图的两条速率，按两种状态间流量相等重算行业占比。纵轴从 0.37 开始。',
x:grid,y:['合计创新速率',.37,.421],
lines:[['两种流量之和',d=>solve(d).x,'green']],points:[[peak,solve(peak).x,'网格峰顶','blue']],
states:choices.map(([s,d])=>[s,d,'一方领先的行业占 '+(100*solve(d).m).toFixed(1)+'%，合计速率 '+solve(d).x.toFixed(4)+'，完成一轮的速率 '+(solve(d).x/2).toFixed(4)+'。']),
foot:'每隔 0.001 比较一次得到演示峰顶，竞争过强时主要在等追平。',}
]}

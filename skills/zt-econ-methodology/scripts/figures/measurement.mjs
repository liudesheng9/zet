// Owner: Xingtong Chen
export default function measurement(g) {
  const {check,N,J,O,F,I,P,G,words,t,path,patch,circle,ring,box,tip,dot,conn,down,rule,pair,pill,legend,half,fork,merge,banner,curve,compose}=g
  return {
    reversaltest(p,count){
      count(11)
      const a=words(p[9]),[chart,z]=compose('signed',p.slice(0,7)),X=m=>32+3*m
      let s=t(212,73,p[7],390,14.2,I,640)
      for(let i=0;i<11;i++)s+=path('M'+X(12*i)+' 97V186',G,1.05)
      s+=box(32,99,255,32,F,2,.138)+t(156,120,p[8],236,13.55,F,630)
      s+=path('M284 85V198',I,1.38)+path('M287 99V131',O,2.1)
      for(let i=0;i<2;i++){
        const c=i?O:N
        s+=box(X(48+i*36),149,108,30,c,3,.16)+t(X(66+i*36),169,a[i],106,13.25,c,630)
      }
      s+=t(281,216,'0',45,13.5,F,625)+t(212,254,p[10],391,13.65,I,625)+rule(274)
      s+='<g transform="translate(0 235)">'+chart+'</g>'
      return [s,z+235]
    },
    referencepay(p,count){
      count(8)
      const a=words(p[1]),b=words(p[2]),d=words(p[3]),v=words(p[5]).map(Number),n=words(p[6])
      check(v.every(x=>Number.isFinite(x)&&x>=0&&x<=100),'Use two percentages')
      let s=t(212,74,p[0],393,14.5,I,650)+pill(106,121,a[0],N,178)+pill(318,121,a[1],J,178)
      s+=path('M26 267H398',F,1.38,.89,'3 5')+path('M49 191H108',N,2.4)+dot(108,191,N)+conn('M108 198V259',108,259,90,N)
      s+=ring(108,267,5,N)+dot(318,267,J)+path('M318 267H392',J,2.25)
      for(let i=0;i<2;i++){
        const x=106+212*i,c=i?J:N
        s+=t(x,170,b[i],182,13.65,i?F:N,615)+t(x,304,d[i],193,14.8,c,655)
      }
      s+=rule(330)+t(212,369,p[4],391,14.35,I,655)
      for(let i=0;i<2;i++){
        const c=i?J:N,y=418+i*77
        s+=t(60,y,a[i],103,13.1,c,630)+t(60,y+22,n[i],98,12.9,F,555)+box(123,y-9,223,25,F,4,.079)
        s+=box(123,y-9,223*v[i]/100,25,c,4,.73)+t(377,y+8,v[i]+'%',62,14.5,c,675)
      }
      s+=t(123,554,'0',39,13.05,F,560)+t(346,554,'100%',73,13.1,F,560)+rule(578)+pair(212,616,p[7],390,I)
      return [s,668]
    },
    retest(p,count){
      count(9)
      const v=words(p[1]),a=words(p[2]),d=words(p[4],4),b=words(p[7])
      let s=t(212,74,p[0],386,14.35,I,635)+t(212,110,p[3],383,13.8,F,560)
      s+=t(256,149,v[1],202,14.55,J,650)+path('M120 164V157H392V164',J,1.35)
      s+=t(57,188,v[0],97,14.1,N,665)+path('M24 202H17V333H24',N,1.38)
      for(let i=0;i<2;i++){
        s+=t(188+136*i,188,a[i],116,13.45,J,660)+t(66,239+67*i,a[i],76,13.35,N,645)
        for(let j=0;j<2;j++){
          const x=122+j*136,y=203+67*i,k=i*2+j,c=k?F:N
          s+=box(x,y,131,62,c,6,k?.06:.14)+t(x+65,y+27,d[k],120,13.35,c,635)+t(x+65,y+48,k?'相关为零？':'稳定部分的方差',110,13,c,520)
        }
      }
      s+=t(212,370,p[5],394,13.9,N,630)+down(212,386,416,N)+t(212,449,p[6],385,14.1,I,625)
      s+=box(34,480,356*.734,37,N,3,.16)+box(34+356*.734,480,356*.266,37,O,3,.15)
      s+=t(161,504,b[0]+' 73.4%',220,14.4,N,655)+t(342,504,b[1],87,13.4,O,645)
      s+=pair(212,565,p[8],391,I)
      return [s,617]
    },
    licensing(p,count){
      count(8)
      const [firm,other,user]=words(p[2],3),a=words(p[3]),b=words(p[6])
      let s=t(212,73,p[0],385,14.15,I,635)+rule(95)+pill(212,129,p[1],N,259)
      s+=t(71,183,firm,112,16.6,N,725)+t(71,290,other,112,15.7,J,695)+t(350,234,user,121,15.1,I,660)
      s+=conn('M114 178H195Q265 178 287 218',287,218,61,N)+conn('M114 285H195Q265 285 287 245',287,245,-61,J)
      s+=t(204,165,a[0],163,13.45,N,595)+t(204,309,a[1],163,13.45,J,595)+pair(212,357,p[4],385,I)
      s+=rule(408)+pill(212,443,p[5],J,274)
      s+=t(58,528,firm,86,16.6,N,725)+t(200,528,other,75,15.7,J,695)+t(356,528,user,112,15.1,I,660)
      s+=conn('M94 523H165',165,523,0,N)+conn('M235 523H304',304,523,0,J)
      s+=t(128,500,b[0],113,13.35,N,630)+t(268,500,b[1],124,13.35,J,630)
      s+=pair(212,590,p[7],385,I)
      return [s,642]
    },
    coverage(p,count){
      count(8)
      const a=words(p[1]),rows=[[1,0,1,0,1,0],[1,1,0,0,0,0],[0,1,1,1,1,0]],used=rows[0].map((_,j)=>Number(rows.some(r=>r[j])))
      const per=rows.map(r=>r.reduce((b,x)=>b+x,0)),total=used.reduce((b,x)=>b+x,0),avg=per.reduce((b,x)=>b+x,0)/rows.length
      let s=t(212,74,p[0],381,14.4,I,635)+t(351,115,a[0],100,13.65,N,650)+t(51,291,a[1],85,13.4,J,670)
      for(let j=0;j<6;j++){
        const x=104+38*j
        s+=box(x-15,128,30,177,J,6,used[j]?.085:.018)+t(x,292,String(used[j]),25,15.1,J,610)
      }
      for(let i=0;i<3;i++){
        const y=150+i*43
        s+=t(51,y+5,'工人'+String(i+1),70,13.2,F,550)+box(81,y-16,297,32,N,6,.068)+t(351,y+5,String(per[i]),33,15.8,N,690)
        for(let j=0;j<6;j++)s+=rows[i][j]?circle(104+j*38,y,5.6,N):''
      }
      s+=path('M83 262H314M322 129V251',F,1.1,.73)+legend(40,342,p[2],N,345)+legend(40,372,p[3],J,342)+rule(397)
      s+=half(430,p[4],p[5])+t(106,489,'('+per.join(' + ')+') ÷ 3 = '+avg,179,15,N,665)+t(318,489,used.join(' + ')+' = '+total,187,14.6,J,665)
      s+=merge(509,542)+t(212,572,p[6],376,14,I,645)+t(212,608,avg+' ÷ '+total+' = '+avg/total,218,18,J,680)+pair(212,647,p[7],385,I)
      return [s,700]
    },
    listing(p,count){
      count(9)
      const a=words(p[0],3),b=words(p[1]),[result,before,after]=words(p[2],3)
      let s=conn('M40 120H390',390,120,0,F)
      for(let i=0;i<3;i++)s+=t([60,212,352][i],86,a[i],126,13.8,I,630)+dot([43,212,382][i],120,F)
      for(let i=0;i<2;i++){
        const x=i?305:117,c=i?O:N
        s+=box(x-69,110,138,20,c,3,.15)+t(x,162,b[i],170,13.65,c,665)+t(x,214,i?after:before,153,13.4,c,550)
      }
      s+=conn('M117 228Q117 262 145 262',145,262,0,N)+path('M305 228Q305 262 278 262M270 255L281 269M281 255L270 269',O,1.85,.9,'')
      s+=t(212,267,result,125,14.6,I,650)+down(212,284,320,N)
      s+=conn('M41 173V277Q41 345 115 345',115,345,0,O,'4 5')+conn('M383 173V277Q383 345 309 345',309,345,180,O,'4 5')
      s+=t(212,350,p[3],183,14.7,N,660)+t(212,398,p[4],380,13.3,O,565)+rule(426)
      s+=t(212,462,p[5],380,14.3,I,640)+half(505,p[6],p[7])+t(212,525,'÷',26,18,F,600)+merge(548,576)+pair(212,608,p[8],396,I)
      return [s,657]
    },
    varietywords(p,count){
      count(9)
      const rows=words(p[1],3),dates=words(p[5],3),names=words(p[6],3)
      let s=t(212,74,p[0],391,14.35,I,645)
      for(let i=0;i<3;i++){
        const y=119+i*52
        s+=t(61,y+4,rows[i],107,13.7,F,600)
        let x=121
        for(const [j,w] of (i<2?[153,56,44,27]:[70,70,70,70]).entries()){
          s+=box(x,y-13,w,26,[N,J,O,F][j],1,.67)
          x+=w
        }
      }
      s+=t(212,276,p[2],395,13.6,I,590)+pair(212,321,p[3],396,N)+rule(370)
      s+=t(212,409,p[4],395,14.8,I,635)
      for(let i=0;i<3;i++){
        const x=32+120*i
        s+=t(x+60,458,dates[i],111,13.7,I,580)+path('M'+x+' 470v48',F,1.3)
      }
      s+=path('M392 470v48',F,1.3)
      for(const [i,x,w] of [[0,32,86],[1,118,165],[2,283,109]]){
        const c=[N,J,O][i]
        s+=box(x,481,w,26,c,2,.3)+t(x+w/2,540,names[i],w+5,13.4,c,630)
      }
      s+=t(212,584,p[7],394,13.7,F,565)+rule(609)+pair(212,646,p[8],395,I)
      return [s,691]
    },
    sentiment(p,count){
      count(10)
      const [a,b]=words(p[8]),[v,u]=words(p[1]).map(Number)
      check(v<0&&u>0,'Use a negative and a positive return gap')
      let s=t(212,77,p[7],390,14.6,I,625)
      for(let i=0;i<10;i++){
        const x=36+39*i,h=13+3.6*i
        s+=box(x-12,153-h,24,h,F,2,i===0||i===9?.79:.15)
      }
      s+=t(47,185,a,73,13.5,I,640)+t(378,185,b,73,13.5,I,640)
      s+=path('M87 181H338',F,1.35)+pill(213,185,'最小减最大',F,116)
      s+=t(212,226,p[9],395,13.7,I,605)+rule(250)
      const [chart,z]=compose('signed',p.slice(0,7))
      s+='<g transform="translate(0 206)">'+chart+'</g>'
      return [s,z+206]
    },
    questionorder(p,count){
      count(8)
      const rows=words(p[1]),items=words(p[2])
      let s=t(212,73,p[0],393,14.2,I,595)
      for(let i=0;i<2;i++){
        const y=124+96*i,c=i?O:N
        s+=t(57,y+5,rows[i],90,14.3,c,665)+pill(161,y+5,items[i],c,108)+conn('M215 '+y+'H284',284,y,0,c)+pill(341,y+5,items[1-i],c,109)
      }
      s+=path('M161 145C161 178 341 163 341 200',N,1.3,.76,'3 5')+path('M341 145C341 178 161 163 161 200',O,1.3,.8,'3 5')
      s+=rule(258)+half(294,p[3],p[4],N,O)+rule(343)+t(212,378,p[5],394,14.13,I,590)
      for(const [j,x] of [106,255,404].entries())s+=path('M'+x+' 398v115',j===1?F:G,1,.75,'3 4')+t(x,532,String(j-1),37,13.4,F,540)
      for(const i of [0,1]){
        const y=426+64*i,r=i?.66:.12,c=i?O:N,x=255+149*r
        s+=t(55,y+5,rows[i],85,13.9,c,665)+path('M106 '+y+'H404',G,1.3)+path('M255 '+y+'H'+x,c,3.25)
        s+=ring(x,y,4.2,c)+t(x,y-12,String(r),51,13.4,c,650)
      }
      s+=pair(212,579,p[6],394,I)+t(212,643,p[7],395,13.5,F,575)
      return [s,669]
    },
    outside(p,count){
      count(10)
      const [inner,other]=words(p[2]),[money,economy]=words(p[3])
      let s=t(212,74,p[0],396,14.55,I,625)+pair(164,120,p[1],306,F)
      s+=conn('M106 158v36',106,194,90,F)+box(21,203,157,38,F,4,.115)+box(178,203,225,38,N,4,.195)
      s+=t(99,227,inner,145,13.8,F,620)+t(289,227,other,176,14.1,N,665)
      s+=conn('M291 250C291 269 212 266 212 291',212,291,90,N)
      s+=t(212,318,money,390,14.25,N,665)+path('M54 331H370',F,1.3)+t(212,357,economy,289,14.4,I,620)
      s+=t(212,405,p[4],395,13.95,F,565)+down(212,420,447,N)+pair(212,471,p[5],392,N)
      s+=rule(516)+t(212,552,p[6],396,14.5,I,640)+fork(568,601,J,J)+half(628,p[7],p[8],J,J)
      s+=t(212,690,p[9],395,13.75,I,565)
      return [s,715]
    },
    reversecharge(p,count){
      count(11)
      let s=t(212,74,p[0],389,14.75,I,665)
      for(let i=0;i<3;i++){
        const x=74+138*i
        s+=pair(x,124,p[1+i],128,N)+path('M'+x+' 158v19',N,1.5)
      }
      s+=path('M74 177H350',N,1.45)+down(212,177,206,N)+t(212,233,p[4],396,14.25,I,645)
      s+=fork(248,281)+half(308,p[5],p[6])
      s+=conn('M106 345C106 367 212 350 212 384',212,384,90,N)+t(212,411,p[7],397,14.85,I,625)
      const h=words(p[8]),r=words(p[9],3)
      s+=legend(136,447,h[0],J,103)+legend(294,447,h[1],O,103)
      for(let i=0;i<3;i++){
        const y=486+i*45,w=[0,165,279][i]
        s+=t(48,y+4,r[i],79,13.75,F,610)
        if(w)s+=box(112,y-11,w,22,J,3,.61)
        if(w<279)s+=box(112+w,y-11,279-w,22,O,3,.52)
      }
      s+=rule(615)+pair(212,651,p[10],390,I)
      return [s,696]
    },
    pairedforms(p,count){
      count(7)
      const r=words(p[1]),col=words(p[3]),row=words(p[4])
      let s=t(212,73,p[0],394,14.7,I,605)
      for(let i=0;i<2;i++){
        const y=119+81*i,q=i?.588:.749,c=i?J:N
        s+=t(27,y,r[i],287,14.55,c,660,'start')+t(396,y,i?'58.8%':'74.9%',83,15.1,c,665,'end')
        s+=box(27,y+14,369,20,F,4,.086)+box(27,y+14,q*369,20,c,4,.7)
      }
      s+=rule(267)+t(212,305,p[2],387,15.2,I,660)
      for(let i=0;i<2;i++){
        s+=t(207+136*i,354,col[i],128,13.5,J,660)+t(71,402+71*i,row[i],118,14,N,635)
        for(let j=0;j<2;j++){
          const x=207+136*j,y=397+71*i,main=i+j===0
          s+=box(x-63,y-28,126,56,main?O:F,6,main?.134:.052)+t(x,y+7,'?',64,20,main?O:F,690)
        }
      }
      s+=conn('M207 428V428Q207 432 201 432H140Q128 432 128 448V503Q128 515 145 515H212V536',212,536,90,O)
      s+=pair(212,563,p[5],391,O)+rule(608)+pair(212,643,p[6],394,I)
      return [s,687]
    },
    historicalmix(p,count){
      count(8)
      const [span,normalized]=words(p[5])
      let s=half(74,p[0],p[1])+merge(114,153)+pair(212,184,p[2],390,I)+t(212,246,p[3],389,14.4,J,680)
      for(const x of [42,178,314]){
        s+=conn('M212 263C212 301 '+x+' 304 '+x+' 339',x,339,90,J)
      }
      s+=ring(212,263,4.3,J)+path('M42 357H382',F,1.3)
      for(const [i,x] of [42,178,314,382].entries()){
        s+=ring(x,357,4,i===3?F:J)+t(x,384,['1980','1990','2000','2005'][i],53,13.5,I,615)
      }
      s+=t(212,422,p[4],396,14.25,N,645)
      for(let i=0;i<2;i++){
        const y=468+50*i
        s+=t(17,y+4,i?normalized:span,131,13.5,F,575,'start')
        for(let j=0;j<3;j++){
          const x=146+87*j,w=i||j<2?78:39
          s+=box(x,y-13,w,26,j===2?O:N,3,.16)+t(x+w/2,y+5,w===39?'5':'10',37,14,j===2?O:N,660)
        }
      }
      s+=t(212,572,p[6],396,14.4,O,610)+rule(596)+pair(212,632,p[7],393,I)
      return [s,679]
    },
    issuance(p,count){
      count(9)
      const [year,mb,weight]=words(p[1],3),conditions=words(p[2],3),dates=words(p[7])
      let s=t(212,75,p[0],395,15.1,I,650)
      for(let i=0;i<3;i++){
        const y=[126,221,166][i],x=141+102*i
        s+=path('M'+x+' '+y+'V328',F,1.1,.72,'3 5')+dot(x,y,N)
        s+=i?circle(x,285,i===1?10:23,J,.62):ring(x,285,6,F)+path('M136 280l10 10',F,1.45)
        s+=t(x,345,conditions[i],94,13.4,i?J:F,600)
      }
      s+=path('M141 126L243 221L345 166',N,1.65)+conn('M100 245H399',399,245,0,F)
      s+=t(15,153,mb,78,13.7,N,610,'start')+t(15,249,year,82,13.6,F,550,'start')+t(15,290,weight,80,13.9,J,650,'start')
      s+=t(212,388,p[3],392,14.3,I,660)+t(212,412,p[4],393,13.3,F,535)
      s+=rule(433)+pair(212,466,p[5],395,N)+t(212,528,p[6],391,14.1,I,615)
      for(const i of [0,1]){
        const y=565+i*51,g=i?5.05:6.91,x=384-g*33
        s+=t(22,y+5,dates[i],59,14.1,F,575,'start')+box(x,y-6,g*33,12,N,3,.43)+t(x-13,y+5,'−'+g,62,14.25,N,660,'end')+ring(x,y,4.3,N)
      }
      s+=path('M384 550V643',F,1.2)+t(384,660,'0',33,13.1,F)+t(212,684,p[8],398,14.35,I,585)
      return [s,710]
    },
    tasks(p,count){
      count(8)
      const a=words(p[1],3)
      let s=t(212,73,p[0],393,14.4,I,580)+legend(53,108,a[0],N,95)+legend(178,108,a[1],J,95)+legend(310,108,a[2],O,89)
      for(let i=0;i<3;i++){
        const y=227+i*142,[main,u,v]=words(p[2+i],3),x=i===1?272:220,z=i===2?71:32
        s+=t(19,y-66,main,116,15,I,665,'start')+t(19,y-37,u,116,13.3,F,485,'start')+t(19,y-15,v,116,13.3,F,480,'start')
        s+=box(139,y-94,x-139,94,N,0,.28)+box(x,y-z,396-x,z,J,0,.26)
        if(i===1)s+=box(220,y-94,52,62,O,0,.69)+path('M220 '+(y-94)+'v94',F,1.2,.97,'3 4')+conn('M220 '+(y-106)+'h52',272,y-106,0,O)
        if(i===2)s+=box(220,y-z,176,z-32,O,0,.65)+path('M220 '+(y-32)+'h176',F,1.25,.88,'4 4')+conn('M407 '+(y-32)+'v-39',407,y-71,-90,O)
        s+=path('M139 '+(y-94)+'H'+x+'V'+y,N,1.8)+path('M'+x+' '+(y-z)+'H396V'+y,J,1.8)
        s+=path('M139 '+(y-103)+'V'+y+'H397',F,1.2)
      }
      s+=t(212,548,p[5],394,14.4,I,610)+rule(569)+pair(212,601,p[6],393,N)+t(212,658,p[7],390,13.7,F)
      return [s,682]
    },
    destinations(p,count){
      count(10)
      const [instrument,treatment]=words(p[3]),[first,reduced]=words(p[8])
      let s=pair(212,73,p[0],388,N)+fork(111,145,N,N)+half(171,p[1],p[2],N,N)
      s+=down(106,208,240,N)+down(318,208,240,N)
      s+=pill(106,264,instrument,N,175)+pill(318,264,treatment,N,175)
      s+=conn('M163 260H236',236,260,0,J)+t(199,249,p[4],77,13.1,J,620)
      s+=down(318,281,377,N)+t(318,402,p[6],183,15,N,660)
      s+=pair(106,367,p[5],174,O)+conn('M106 339V280',106,280,-90,O,'4 5')
      s+=conn('M106 405C106 440 182 401 233 401',233,401,0,O,'4 5')
      s+=rule(446)+t(212,477,p[7],398,14.25,I,640)
      for(const [i,c] of [[0,J],[1,N]]){
        const y=522+i*51
        s+=t(82,y,i?first:reduced,133,14.2,c,655)+t(231,y,i?'0.82 千美元':'−0.34 个百分点',128,14.6,c,635)
      }
      s+=path('M18 540H301',F,1.3)+t(357,547,'≈ −0.41',97,18.3,I,640)
      s+=t(212,618,p[9],396,13.7,F,600)
      return [s,645]
    },
  }
}

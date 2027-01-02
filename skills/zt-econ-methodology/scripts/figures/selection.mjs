// Owner: Xingtong Chen
export default function selection(g) {
  const {check,N,J,O,F,I,P,G,words,t,path,patch,circle,ring,box,tip,dot,conn,down,rule,pair,pill,legend,half,fork,merge,banner,curve,compose}=g
  return {
    residualsuccess(p,count){
      count(9)
      const a=words(p[1],3),d=words(p[3]),u=words(p[4]),b=words(p[7])
      let s=t(212,75,p[0],390,14.15,I,640)+t(212,109,p[2],386,13.65,F,580)
      s+=path('M54 181H370M216 181V391',F,1.35,.87,'4 5')
      for(const [i,x] of [54,216,370].entries())s+=t(x,153,a[i],i?107:85,13.35,i===1?N:F,620)+dot(x,181,i===1?N:F)
      s+=t(54,209,'0',35,13.35,F,655)+t(370,209,'1',35,13.35,F,655)
      for(let i=0;i<2;i++){
        const y=i?354:264,c=i?O:J
        s+=t(i?299:128,y+4,d[i],149,13.65,I,660)+dot(216,y,N)
        s+=conn('M216 '+y+'H'+(i?61:363),i?61:363,y,i?180:0,c)+t(i?128:299,y-17,u[i],145,13.35,c,630)
        s+=ring(i?54:370,y,4.2,c)
      }
      s+=t(212,421,p[5],391,13.85,N,630)+rule(447)+t(212,480,p[6],389,14.45,I,635)
      for(let i=0;i<2;i++){
        const x=106+212*i,c=i?J:N
        s+=t(x,523,b[i],175,13.8,c,630)+t(x,556,i?'0.0746':'0.2983',152,17.6,c,675)
      }
      s+=merge(575,603)+pair(212,639,p[8],390,I)
      return [s,692]
    },
    multipleentry(p,count){
      count(7)
      const a=words(p[1]),b=words(p[3]),x=u=>42+340*u
      let s=t(212,74,p[0],390,14.25,I,650)+legend(38,110,a[0],N,163)+legend(227,110,a[1],J,165)
      for(let i=0;i<2;i++){
        const y=i?571:280,Ft=i?u=>146*(u-.5):u=>75*Math.tanh(68*(u-.26)*(u-.5)*(u-.74))
        const cuts=i?[0,.5,1]:[0,.26,.5,.74,1]
        s+=pill(212,y-119,p[i?4:2],I,365)+path('M42 '+(y-92)+'v184',F,1.2)+conn('M42 '+y+'H397',397,y,0,F)+t(24,y+5,'0',21,13.15,F,560)
        for(let j=1;j<cuts.length;j++){
          const v=cuts[j-1],w=cuts[j],c=j%2?N:J,q=t=>v+(w-v)*t
          const P=i?'M'+x(v)+' '+(y-Ft(v))+'L'+x(w)+' '+(y-Ft(w)):curve(t=>[x(q(t)),y-Ft(q(t))])
          s+=patch(P+'L'+x(w)+' '+y+'H'+x(v)+'Z',c,.138)+path(P,c,2.22)
        }
        for(const q of cuts.slice(1,-1))s+=ring(x(q),y,4.5,I)
      }
      s+=t(127,238,b[0],98,13.25,N,675)+t(296,331,b[1],108,13.25,J,685)+path('M130 249V268M294 292V310',F,1.16)
      s+=rule(398)+t(212,698,p[5],382,13.8,F,555)+pair(212,749,p[6],391,I)
      return [s,797]
    },
    workerflow(p,count){
      count(9)
      const a=words(p[0]),b=words(p[1]),d=words(p[3])
      let s=t(94,75,a[0],159,14.4,N,650)+t(327,75,a[1],168,14.4,J,650)
      s+=box(22,103,142,126,N,8,.075)+box(258,103,137,166,J,8,.083)
      for(let i=0;i<2;i++){
        const y=139+i*54
        s+=t(90,y+5,b[i],120,13.95,N,615)+conn('M146 '+y+'C219 '+y+' 215 '+(148+i*27)+' 287 '+(148+i*27),287,148+i*27,0,N)+dot(311,148+27*i,N)
      }
      s+=path('M128 267H158',F,1.13)+conn('M158 267C228 267 223 220 288 220',288,220,0,F,'4 4')+dot(311,220,F)+t(93,294,p[2],176,13.2,F,570)
      s+=rule(319)
      for(let i=0;i<2;i++){
        const x=106+i*212,c=i?J:N,[n,z]=words(p[4+i])
        s+=t(x,357,d[i],190,13.35,c,655)+t(x,400,n,183,13.65,I,590)+path('M'+(x-76)+' 413h152',F,1.25)
        s+=t(x,439,z,181,13.6,I,575)+down(x,459,487,c)+pair(x,517,p[6+i],189,c)
      }
      s+=merge(565,595)+pair(212,627,p[8],395,I)
      return [s,678]
    },
    transferwindow(p,count){
      count(8)
      const a=words(p[0])
      let s=t(98,89,a[0],178,14.35,N,655)+t(326,89,a[1],162,14.45,J,650)
      s+=conn('M59 124H372',372,124,0,F)+dot(89,124,N)+dot(326,124,J)+path('M89 141V148H326V141',F,1.3)+pair(212,186,p[1],393,I)
      s+=rule(232)+t(212,269,p[2],394,14.65,I,650)
      s+=conn('M212 286C212 314 106 314 106 347',106,347,90,N)+conn('M212 286C212 314 318 314 318 347',318,347,90,O,'4 5')+ring(212,286,3.5,N)
      s+=half(375,p[3],p[4],N,O)+conn('M106 417Q106 458 190 458',190,458,0,N)+conn('M318 417Q318 458 234 458',234,458,180,O,'4 5')
      s+=dot(212,458,I)+t(212,494,p[5],389,14.3,I,655)+rule(522)+pair(212,561,p[6],393,O)
      s+=t(212,631,p[7],391,13.6,F,570)
      return [s,662]
    },
    rankgap(p,count){
      count(9)
      const a=words(p[1],3),[review,lag]=words(p[2]),dates=words(p[4]),changes=words(p[7])
      let s=t(212,74,p[0],395,13.6,I,620)+box(44,107,224,28,N,3,.15)+box(268,107,112,28,O,3,.16)
      s+=t(156,126,review,191,13.85,N,670)+t(324,126,lag,104,13.65,O,650)
      for(const [i,x] of [44,268,380].entries())s+=path('M'+x+' 138v9',F,1.35)+t(i===0?53:x,169,a[i],86,13.1,F,550)
      s+=rule(193)+t(212,224,p[3],395,13.85,I,635)
      for(let i=0;i<2;i++){
        const x=106+i*212,c=i?J:N
        s+=t(x,262,'log（Amazon 名次）',173,14.1,c,655)+t(x,286,'−',36,15,F,675)+t(x,309,'log（BN.com 名次）',175,14.3,c,655)
        s+=path('M'+(x-70)+' 322h140',c,1.25)+pill(x,352,dates[i],c,171)
      }
      s+=t(212,391,p[5],375,13.4,F,545)+merge(410,443)+pair(212,477,p[6],393,I)+rule(524)
      for(let i=0;i<2;i++)s+=t(i?318:106,571,changes[i],184,13.6,i?J:N,625)
      s+=path('M106 588v10H318v-10',F,1.2)+down(212,598,616,O,'3 4')+t(212,643,p[8],398,13.7,O,575)
      return [s,669]
    },
    veto(p,count){
      count(8)
      const a=words(p[1]),[high,loss]=words(p[2]),ends=words(p[4])
      let s=t(212,73,p[0],394,14.1,I,595)+legend(75,109,a[0],F,131)+legend(267,109,a[1],N,131)
      const X=q=>40+344*q,Y=r=>422-253*r,payoff=q=>(1-q)*(1-Math.exp(-6*q)),f=q=>[X(q),Y(payoff(q))]
      s+=patch(curve(f)+'L40 169Z',O,.12)+path('M40 150V422H399',F,1.35)+path('M40 169L384 422',F,2)
      s+=path(curve(f),N,2.6)+t(243,196,high,221,13.7,F,620)
      s+=box(169,135,22,14,O,2,.19)+t(202,147,loss,199,13.45,O,645,'start')+path('M207 207L146 246',F,1.2)
      const u=49/344,hi=Y(1-u),lo=Y(payoff(u))
      s+=path('M89 '+hi+'V'+lo,O,1.65)+path('M85 '+hi+'h8M85 '+lo+'h8',O,1.65)
      s+=conn('M77 376Q96 313 131 296',131,296,-26,J)
      s+=t(166,355,p[3],135,13.65,J,665)
      s+=t(60,449,ends[0],108,13.1,F,565)+t(355,449,ends[1],108,13.1,F,565)
      s+=rule(479)+half(513,p[5],p[6],F,N)+merge(550,586,F,N)+pair(212,616,p[7],393,I)
      return [s,663]
    },
    ancestry(p,count){
      count(9)
      const a=words(p[1]),b=words(p[2]),[d,e]=words(p[4])
      let s=t(212,72,p[0],387,14.7,I,640)+t(72,171,a[0],122,14.4,N,665)+t(352,171,a[1],114,14.5,J,665)
      s+=conn('M104 149Q212 71 320 149',320,149,36,N)+t(212,98,b[0],165,13.55,N,630)
      s+=conn('M320 184Q212 260 104 184',104,184,-145,J)+t(212,246,b[1],226,13.45,J,625)
      s+=rule(271)+t(212,305,p[3],389,14.5,I,625)+pill(100,359,d,N,175)
      s+=conn('M181 355H245',245,355,0,N)+pill(324,359,e,N,159)
      s+=down(324,380,476,N)+conn('M100 378V424Q100 493 213 493',213,493,0,O,'4 5')
      s+=pill(124,432,p[5],O,199)+t(316,498,p[6],191,14.4,N,630)
      s+=pair(212,553,p[7],392,O)+rule(600)+pair(212,638,p[8],393,I)
      return [s,684]
    },
    preparation(p,count){
      count(9)
      const [strong,weak]=words(p[1]),h=words(p[2]),labels=words(p[3]),ends=words(p[4])
      let s=t(212,73,p[0],398,14.5,I,585)+legend(62,107,strong,N,151)+legend(250,107,weak,J,147)
      for(let i=0;i<2;i++){
        const x=41+i*206,end=209-i*38
        s+=t(x+68,148,h[i],192,14.15,I,665)+path('M'+(x-16)+' 169V370h178',F,1.25)
        s+=path('M'+x+' 251v79M'+(x+133)+' '+end+'V288',F,1.1,.93,'3 4')
        s+=path('M'+x+' 251L'+(x+133)+' '+end,N,2.5)+path('M'+x+' 330l133 -42',J,2.5)
        for(const [k,c,y,z] of [[0,N,251,end],[1,J,330,288]])s+=ring(x,y,4,c)+ring(x+133,z,4,c)
        s+=path('M'+(x+145)+' '+end+'h5V288h-5',O,1.7)
        s+=t(x+5,394,labels[0],67,13.1,F,560)+t(x+122,394,labels[1],76,13.1,F,560)+pill(x+65,436,ends[i],O,168)
      }
      s+=t(212,480,p[5],392,14.8,I,645)+half(528,p[6],p[7])+merge(568,609)+pair(212,645,p[8],395,I)
      return [s,693]
    },
    omitperson(p,count){
      count(11)
      const [own,rest]=words(p[1]),names=words(p[2],3),[num,den]=words(p[4])
      let s=t(212,75,p[0],391,14.55,I,620)+t(129,119,own,194,14.1,O,650)+t(331,119,rest,140,14.1,J,650)
      s+=path('M22 137v-6H234v6',O,1.3)
      for(let i=0;i<3;i++){
        const x=i===2?256:22+109*i,w=i===2?147:103,c=i===2?J:O
        s+=box(x,145,w,48,c,5,.102)+t(x+w/2+9,174,names[i],w-26,13.5,c,635)
        s+=i<2?path('M'+(x+9)+' 164l10 10M'+(x+19)+' 164l-10 10',O,1.9):path('M275 168l5 5l10 -12',J,1.9)
      }
      s+=pair(157,231,p[3],287,O)+conn('M331 199V243Q331 258 308 261Q280 264 280 288',280,288,90,J)
      s+=t(74,331,p[5],112,14.1,J,665)+t(139,331,'=',28,15,I,640)
      s+=t(280,311,num,245,13.75,J,650)+path('M160 325H400',F,1.25)+t(280,352,den,245,13.75,J,650)
      s+=down(212,373,440,J)+pill(212,408,p[6],J,342)+pair(212,466,p[7],388,N)
      s+=fork(501,541)+half(567,p[8],p[9])+rule(614)+t(212,648,p[10],396,13.83,O,610)
      return [s,675]
    },
    versions(p,count){
      count(10)
      const dates=words(p[1]),when=words(p[2]),diff=words(p[3]),group=words(p[6]),[base,extra]=words(p[7])
      let s=t(212,74,p[0],390,15,I,655)
      for(let i=0;i<2;i++){
        const x=149+170*i,c=i?J:N
        s+=t(46,154+64*i,when[i],63,14.4,F,620)+t(x,114,dates[i],158,14.3,c,665)
        s+=path('M'+x+' 149v64',c,1.75)+ring(x,149,5,c)+ring(x,213,5,c)
        s+=path('M'+(x+16)+' 149h10v64h-10',c,1.3)+t(x+39,187,'差',26,13.1,c,530)
        s+=pill(x,253,diff[i],c,136)
      }
      s+=path('M149 267v17H319v-17',F,1.3)+down(234,284,302,F)
      s+=pair(212,329,p[4],393,I)+rule(374)+t(212,409,p[5],389,15,I,655)
      for(let i=0;i<2;i++){
        const y=453+i*55
        s+=t(63,y+5,group[i],102,14,I,645)+box(127,y-17,140,34,N,4,.132)+t(197,y+5,base,133,14.3,N,670)
        if(i)s+=box(271,y-17,129,34,J,4,.175)+t(335,y+5,extra,124,13.85,J,670)
      }
      s+=path('M127 535v7H267v-7',N,1.4)+pair(212,576,p[8],386,N)+t(212,641,p[9],391,13.6,F,555)
      return [s,668]
    },
    ambition(p,count){
      count(8)
      const a=words(p[1]),h=words(p[4]),cohort=words(p[5],3)
      let s=t(212,73,p[0],395,15.2,N,675)
      for(let i=0;i<=3;i++)s+=t(66+93*i,117,String(2000+i),60,13.5,F,540)+path('M'+(66+93*i)+' 132v109',G,1.1,.85,'3 4')
      for(let i=0;i<2;i++){
        const y=160+61*i,x=i?66:252
        s+=path('M'+x+' '+y+'H345',N,2.15)+ring(x,y,4.1,N)+dot(345,y,N)
        s+=t(191,y-10,a[i],112,13.6,N,630)+t(381,y+5,i?'21%':'14%',51,14.5,N,645)
      }
      s+=t(212,268,p[2],389,13.7,F,525)+rule(295)+t(212,330,p[3],392,15.5,J,640)
      s+=t(195,368,h[0],107,13.6,J,620)+t(329,368,h[1],160,13.45,J,620)
      for(let i=0;i<3;i++){
        const y=403+44*i
        s+=path('M18 '+(y+14)+'H406',G,1.1)+t(20,y,cohort[i],155,13.9,I,560,'start')
        s+=t(195,y,['24.3%','23.0%','28.3%'][i],84,15.2,J,650)+t(329,y,i?'3 人':'4 人',75,14.6,J,540)
      }
      s+=t(212,541,p[6],394,13.7,F,510)+rule(567)+pair(212,603,p[7],392,O)
      return [s,650]
    },
    schooling(p,count){
      count(9)
      const key=words(p[1]),who=words(p[2]),[yr,more]=words(p[3]),[signal,error]=words(p[6]),rows=words(p[7])
      let s=t(212,73,p[0],388,14,I,580)+legend(89,108,key[0],N,111)+legend(249,108,key[1],O,111)
      s+=path('M45 128V352H400',F,1.25)+path('M206 142V352',F,1.2,.72,'4 4')
      for(const i of [0,1]){
        const y=194+92*i
        for(const j of [0,1]){
          const h=(j?-1:1)*.222
          s+=path('M55 '+(y-151*h)+'L381 '+(y+175*h),j?O:N,2.3,.98,i?'5 5':'')
        }
        s+=ring(206,y,4.2,I)+t(130,y+5,who[i],28,14.3,I,685)
      }
      s+=t(206,375,yr,121,13.4,F,605)+t(298,140,more,141,13.85,N,630)
      s+=pair(212,408,p[4],386,J)+rule(451)+t(212,481,p[5],392,15.1,I,650)
      s+=legend(102,512,signal,N,153)+legend(269,512,error,O,107)
      for(const i of [0,1]){
        const r=i?9/13:.9,w=r*291,y=547+i*39
        s+=t(101,y+4,rows[i],87,13.5,F,585,'end')+box(111,y-13,w,26,N,2,.22)+box(111+w,y-13,291-w,26,O,2,.38)
        s+=t(111+w/2,y+4,i?'约 69%':'90%',98,14.1,N,660)
      }
      s+=pair(212,641,p[8],391,I)
      return [s,687]
    },
    agency(p,count){
      count(9)
      let s=pair(212,75,p[0],393,N)+down(212,110,146,N)+pair(212,173,p[1],381,N)
      s+=down(212,208,240,O,'3 5')+pair(212,267,p[2],389,O)
      for(let i=0;i<2;i++){
        const x=106+212*i
        s+=path('M212 305C212 324 '+x+' 318 '+x+' 350',O,1.5,1,'3 5')
        s+=ring(x,350,4,J)+pair(x,382,p[3+i],193,J)+down(x,417,456,J)+pair(x,482,p[5+i],179,J)
      }
      s+=path('M106 519C106 541 212 530 212 563M318 519C318 541 212 530 212 563',O,1.5,1,'3 5')
      s+=pair(212,590,p[7],380,O)+rule(632)+t(212,661,p[8],391,13.5,I,550)
      return [s,686]
    },
  }
}

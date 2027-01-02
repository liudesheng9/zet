// Owner: Xingtong Chen
export default function policy(g) {
  const {check,N,J,O,F,I,P,G,words,t,path,patch,circle,ring,box,tip,dot,conn,down,rule,pair,pill,legend,half,fork,merge,banner,curve,compose}=g
  return {
    crown(p,count){
      count(7)
      const a=words(p[0]),b=words(p[1],3),d=words(p[2]),e=words(p[3]),u=words(p[4])
      let s=legend(43,80,b[0],N,87)+legend(154,80,b[1],J,89)+legend(259,80,b[2],O,129)
      for(let i=0;i<2;i++){
        const x=108+i*208,c=i?J:N,y=261,z=i?-1:1
        s+=t(x,130,a[i],186,14.7,c,660)+t(x-65,169,d[0],59,13.15,F,550)
        s+=path('M'+(x-71)+' 180V343h157',F,1.28)+t(x+53,365,d[1],72,13.25,F,575)
        s+=path('M'+(x-58)+' 319l125 -125',N,1.74)+path('M'+(x-58)+' 203l125 125',J,1.74)
        s+=path('M'+(x-23)+' '+(y+63*z)+'l96 '+(-96*z),O,2.22,1,'5 4')
        s+=ring(x,y,4.45,F)+dot(x+20,y+20*z,O)+path('M'+(x-71)+' '+(y+20*z)+'H'+(x+20)+'V343',O,1.13,.7,'2 5')
        s+=conn('M'+(x-45)+' '+(y+45*z)+'h34',x-11,y+45*z,0,O)
        s+=pair(x,407,e[i]+'~'+u[i],182,c)
      }
      s+=merge(446,476)+pair(212,510,p[5],394,I)+rule(551)+pair(212,589,p[6],393,O)
      return [s,637]
    },
    debtprice(p,count){
      count(9)
      const a=words(p[2]),b=words(p[6])
      let s=t(212,74,p[0],388,14.25,I,650)+pill(212,125,p[1],N,298)+fork(141,175,N,J)
      s+=t(106,201,a[0],169,14.65,N,650)+t(318,201,a[1],181,14.3,J,640)+t(212,201,'＋',24,15.4,I,665)
      s+=merge(220,254)+t(212,282,p[3],390,13.85,I,650)+rule(308)
      s+=pill(212,352,p[4],O,315)+t(212,398,p[5],379,14.45,I,620)+fork(416,448,O,N)
      s+=t(106,477,b[0],180,14.2,O,640)+t(318,477,b[1],192,14.2,N,645)
      s+=conn('M318 493C318 515 212 504 212 535',212,535,90,N)+t(212,560,p[7],391,13.95,N,650)
      s+=down(212,577,606,N)+pair(212,636,p[8],390,I)
      return [s,689]
    },
    attainability(p,count){
      count(8)
      const a=words(p[1],3),b=words(p[3])
      let s=t(212,74,p[0],390,14.45,I,655)
      for(const [i,x] of [82,235,355].entries())s+=t(x,120,a[i],[148,127,105][i],13.35,[N,J,O][i],635)+path('M'+x+' 138V154',[N,J,O][i],1.52)
      s+=path('M82 154H355',F,1.2)+down(212,154,179,F)+t(212,205,p[2],386,13.85,I,615)
      s+=t(40,248,b[0],225,13.6,F,575,'start')+path('M40 267V504H398',F,1.37)+t(382,531,b[1],154,13.65,F,565,'end')
      const f=u=>[40+333*u,274+230*u*u]
      s+=patch(curve(f)+'H40Z',N,.105)+path(curve(f),N,2.49)+dot(113,441,J)
      const [x,y]=f(.5),[xx,yy]=f(.77)
      s+=conn('M119 434L202 337',202,337,-49,J)+ring(x,y,5,N)+ring(xx,yy,5,N)
      s+=t(116,386,p[4],125,13.25,J,665)+t(291,294,p[5],218,13.3,O,645)+path('M290 303L265 371',O,1.3)
      const [x0,y0]=f(.525),[x1,y1]=f(.745)
      s+=conn('M'+x0+' '+y0+'Q'+(x0+x1)/2+' '+(y0+460*.525*.11)+' '+x1+' '+y1,x1,y1,46,O)
      s+=rule(550)+pair(212,585,p[6],392,N)+pair(212,654,p[7],392,J)
      return [s,700]
    },
    capitaluse(p,count){
      count(9)
      const a=words(p[1]),b=words(p[2]),d=words(p[3])
      let s=t(212,75,p[0],382,14.35,I,655)
      for(let i=0;i<2;i++){
        const x=41+202*i,c=i?J:N
        s+=pill(x+70,117,b[i],c,183)+t(x+63,153,a[0],135,13.25,F,555)
        s+=path('M'+x+' 172V322h157',F,1.25)+box(x,185,140,137,c,1,.083)+t(x+134,349,a[1],68,13.15,F,540)
        s+=box(x+(i?114:0),185,i?26:140,i?137:26,c,1,.37)+t(x+59,267,d[i],98,13.55,c,635)
        if(i)s+=conn('M'+(x+128)+' 246h-26',x+102,246,180,c)
        else s+=down(x+59,189,229,c)
      }
      s+=half(391,p[4],p[5])+merge(433,465)+t(212,496,p[6],388,14.25,I,635)
      s+=down(212,512,540,J)+pair(212,570,p[7],389,J)+rule(616)+pair(212,655,p[8],394,I)
      return [s,704]
    },
    residualize(p,count){
      count(9)
      let s=t(212,74,p[0],392,14.3,I,635)+patch('M51 309L301 126V309Z',N,.053)
      s+=conn('M51 309L301 126',301,126,-36,N)+conn('M51 309H301',301,309,0,F)+conn('M301 309V126',301,126,-90,J)
      s+=path('M287 309V295H301',J,1.35)+ring(51,309,4,I)+ring(301,126,3.8,N)
      s+=t(116,146,p[1],193,13.85,N,665)+path('M114 157L152 220',N,1.22)
      s+=t(174,338,p[2],293,13.4,F,600)
      const label=[...p[3]]
      for(let j=0;j<label.length;j++)s+=t(337,221+(j-(label.length-1)/2)*20,label[j],25,14.2,J,665)
      s+=rule(362)+t(212,399,p[4],388,14,I,635)+fork(414,450,J,N)+half(477,p[5],p[6],J,N)
      s+=merge(521,550,J,N)+pair(212,583,p[7],391,I)+rule(627)+pair(212,664,p[8],390,J)
      return [s,713]
    },
    openness(p,count){
      count(11)
      const a=words(p[2]),b=words(p[3]),d=words(p[4]),f=words(p[9])
      let s=t(212,74,p[0],383,14,N,650)+t(212,101,p[1],381,14,J,650)
      for(let i=0;i<2;i++){
        s+=t(180+i*139,145,a[i],118,13.8,J,650)+t(55,193+i*87,b[i],101,13.45,N,625)
        for(let j=0;j<2;j++){
          const x=122+j*139,y=161+i*87,v=i*j,c=v?J:F
          s+=box(x,y,116,56,c,6,v?.165:.094)+t(x+58,y+34,d[v]+'  '+v,103,14.4,c,655)
        }
        s+=conn('M242 '+(189+87*i)+'h15',257,189+87*i,0,J)+down(180+139*i,221,244,N)
      }
      s+=t(212,345,p[5],392,14.15,F,615)+rule(371)+t(212,408,p[6],388,14.15,I,665)+half(454,p[7],p[8])
      for(let i=0;i<2;i++)s+=t(106+212*i,518,f[i],135,18,i?J:N,685)
      s+=merge(538,566)+pair(212,601,p[10],391,I)
      return [s,651]
    },
    slackness(p,count){
      count(10)
      let s=t(34,72,p[1],232,13.75,N,665,'start')
      s+=box(53,103,324,212,O,0,.052)+path('M53 103V315',N,3.7)+path('M53 315H384',J,3.7)
      s+=dot(53,161,N)+pair(126,153,p[2],123,N)+dot(304,315,J)+pair(304,261,p[3],147,J)
      s+=path('M53 207H228V315',O,1.35,.65,'4 5')+ring(228,207,4.5,O)+pair(284,145,p[4],169,O)
      s+=ring(53,315,5.8,I)+path('M59 308L108 248H175',I,1.18)+t(151,239,p[5],178,13.15,I,555)
      s+=t(378,345,p[0],351,13.85,J,625,'end')+rule(369)
      s+=t(212,403,p[6],391,14.35,I,655)+fork(420,454,O,N)+half(483,p[7],p[8],O,N)
      s+=merge(523,554,O,N)+pair(212,585,p[9],375,I)
      return [s,636]
    },
    holdout(p,count){
      count(9)
      const a=words(p[1]),b=words(p[2]),[limit,mean]=words(p[3])
      let s=t(212,72,p[0],383,14.55,I,650)+conn('M36 94H388',388,94,0,F)+legend(87,126,a[0],F,136)+legend(249,126,a[1],J,136)
      s+=patch('M136 189H388V304H218Z',J,.055)
      for(const [i,x] of [136,218].entries()){
        const y=189+115*i,m=(388+x)/2
        s+=box(36,y-8,x-36,16,F,3,.17)+box(x,y-8,388-x,16,J,3,.24)+path('M'+x+' '+(y-16)+'v32',N,2.15)
        s+=t(35,y-24,b[i],102,13.8,F,655,'start')+t(x,i?y+37:y-25,limit,108,13.25,N,610)+dot(m,y,J)+t(i?335:m,i?y+37:y-25,mean,140,13.25,J,620)
      }
      s+=conn('M143 200L211 291',211,291,53,N,'4 4')+conn('M264 200L300 294',300,294,69,J)
      s+=rule(369)+t(212,399,p[4],391,14.2,N,635)+down(212,413,434,J)+t(212,459,p[5],388,14.1,J,640)
      s+=fork(477,515,J,N)+half(544,p[6],p[7],J,N)+path('M106 583V594H318V583',F,1.35)+t(212,626,p[8],395,13.9,I,650)
      return [s,655]
    },
  }
}

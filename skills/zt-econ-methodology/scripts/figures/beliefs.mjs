// Owner: Xingtong Chen
export default function beliefs(g) {
  const {check,N,J,O,F,I,P,G,words,t,path,patch,circle,ring,box,tip,dot,conn,down,rule,pair,pill,legend,half,fork,merge,banner,curve,compose}=g
  return {
    twostage(p,count){
      count(9)
      const [miss,pass]=words(p[1]),a=words(p[2]),b=words(p[4]),d=words(p[5]),v=words(p[6])
      let s=t(212,72,p[0],390,14.15,I,645)+box(36,102,264,31,F,3,.129)+box(300,102,88,31,J,3,.26)
      s+=t(168,123,'75% '+miss,224,13.7,F,615)+t(344,123,'25% '+pass,85,13.55,J,665)+path('M300 139V342',F,1.24,.95,'3 5')
      for(let i=0;i<2;i++){
        const y=195+i*93,c=i?J:N,q=i?.25:.20
        s+=box(36,y,352,20,F,2,.08)+box(300,y,352*q,20,c,2,.68)
        s+=t(36,y-15,a[i],251,13.1,I,570,'start')+t(36,y+44,b[i]+'　25% × '+(i?'100%':'80%')+' = '+(q*100)+'%',247,14.1,c,680,'start')
      }
      s+=t(212,370,p[3],389,14.1,I,655)+rule(397)+t(212,435,p[7],381,14.1,I,660)
      for(let i=0;i<2;i++){
        const y=481+i*71,q=i?78:35
        s+=t(84,y,d[i],142,13.9,J,630)+t(84,y+20,v[i],124,13.05,F,535)
        s+=box(162,y-9,188,24,J,4,.109)+box(162,y-9,188*q/100,24,J,4,.8)+t(381,y+9,q+'%',51,14.15,J,645)
      }
      s+=rule(606)+pair(212,642,p[8],394,I)
      return [s,694]
    },
    controlchain(p,count){
      count(8)
      const a=words(p[1]),b=words(p[2]),v=words(p[6],3)
      let s=t(212,73,p[0],388,14.15,I,635)
      for(let i=0;i<2;i++){
        const x=96+110*(i+1),c=i?O:J
        s+=path('M'+x+' 133V259',c,1.65,.85,'4 4')+t(x,118,b[i],106,13.35,c,635)
        const w=110*(i?2.3:1.9),y=162+66*i
        s+=t(50,y+5,a[i],71,14.45,I,655)+box(96,y-9,w,18,N,2,.225)+ring(96+w,y,4.5,N)
        s+=t(122+w,y+5,(i?'23':'19')+'%',50,13.65,N,665,'start')
      }
      s+=half(292,p[3],p[4],J,O)+rule(339)+t(212,375,p[5],391,14.1,I,645)
      for(let i=0;i<3;i++){
        const y=423+i*73,m=[1,.23,.23*.19][i]
        s+=t(187,y,v[i],171,13.65,I,625,'end')+box(218,y-14,180,18,F,1,.093)+box(218,y-14,180*m,18,N,1,.8)
        if(i<2)s+=down(81,y+9,y+52,J)+t(132,y+35,(i?'× 19%':'× 23%'),76,13.45,J,625)
      }
      s+=rule(602)+pair(212,639,p[7],395,I)
      return [s,688]
    },
    reputation(p,count){
      count(9)
      const a=words(p[5])
      let s=t(212,74,p[0],388,14.2,I,645)+fork(94,135,N,J)+half(166,p[1],p[2],N,J)
      s+=down(106,204,393,N)+pill(106,305,p[4],N,171)+t(308,226,p[3],198,13.6,J,610)
      for(let i=0;i<2;i++){
        const x=256+103*i
        s+=path('M307 240Q307 255 '+x+' 263',J,1.55)+t(x,289,a[i],44,14.6,J,665)
        s+=t(x,318,i?'2θ（1−p）':'2θp',102,13.85,I,605)+path('M'+(x-40)+' 326h80',F,1.3)+t(x,348,'1 + θ',91,13.65,I,605)
        s+=path('M'+x+' 362Q'+x+' 391 307 391',J,1.55)
      }
      s+=pill(307,396,p[6],J,151)+t(106,449,'θ',110,19,N,710)+t(307,449,'θ /（1 + θ）',184,17.2,J,710)
      s+=path('M106 464V476H307V464',F,1.23)+t(208,508,p[7],388,13.85,F,545)
      s+=rule(534)+pair(212,572,p[8],391,I)+t(212,630,'θ − θ /（1 + θ） = θ² /（1 + θ）',360,16.05,N,655)
      return [s,658]
    },
    historysign(p,count){
      count(9)
      const a=words(p[0]),b=words(p[1]),d=words(p[2]),z=words(p[3]),u=words(p[6],3),v=words(p[7])
      let s=''
      for(let i=0;i<2;i++){
        const xc=163+158*i
        s+=t(xc,78,a[i],153,14.05,I,655)+t(xc,103,b[i],146,13.1,F,555)+t(51,166+i*138,d[i],85,13.7,I,625)
        for(let j=0;j<2;j++){
          const y=211+j*138,x=xc-59,c=i*j?O:N
          if(i*j)s+=box(x-9,y-97,145,123,O,8,.065)
          s+=path('M'+x+' '+(y-88)+'v88h125',F,1.2)
          s+=path('M'+(x+12)+' '+(y-(i*j?76:16))+'l96 '+(i*j?60:-60),c,2.5)+t(xc,y+20,z[i*j],124,13.3,c,650)
        }
      }
      s+=t(212,410,p[4],393,13.65,F,585)+rule(433)+t(212,469,p[5],392,14.45,I,655)
      s+=path('M42 535H381',F,1.2)+box(41,527,141,16,N,2,.18)+box(266,527,108,16,O,2,.2)
      for(const [i,x] of [42,182,321].entries())s+=t(x,512,u[i],88,13.35,i<2?N:O,630)+dot(x,535,i<2?N:O)
      s+=t(110,575,v[0],181,13.65,N,655)+t(316,575,v[1],188,13.5,O,655)+rule(599)+pair(212,637,p[8],391,I)
      return [s,685]
    },
    repeated(p,count){
      count(9)
      const a=words(p[1]),b=words(p[5]),d=words(p[7])
      let s=t(212,74,p[0],391,14.25,I,635)+fork(91,125,N,J)
      for(let i=0;i<2;i++)s+=pill(i?318:106,155,a[i],i?J:N,179)
      s+=t(212,198,p[2],380,13.65,I,575)+path('M212 263V398',G,1.1)+box(13,221,398,84,F,8,.056)
      s+=t(212,249,p[3],380,13.85,F,660)
      for(let i=0;i<2;i++){
        const x=i?318:106
        s+=t(x,286,'1 − α',114,18,F,655)+t(x,365,b[i],186,14,i?O:N,650)
      }
      s+=pill(212,333,p[4],I,243)+t(106,398,'+ αβ',111,17,N,655)+path('M308 390H328',O,1.9)
      s+=rule(421)+t(212,451,p[6],366,13.85,I,575)
      for(let i=0;i<2;i++)s+=box(95,473+42*i,129,29,F,4,.12)+t(159,493+i*42,'1 − α',97,15,F,655)+t(64,493+42*i,i?'乙':'甲',51,14.85,i?J:N,660)
      s+=t(244,493,'+',21,16,N,670)+box(263,473,106,29,N,4,.13)+t(316,493,'αβ',87,15.4,N,690)
      s+=legend(31,577,d[0],F,147)+legend(208,577,d[1],N,183)+pair(212,624,p[8],392,I)
      return [s,676]
    },
    arbitrage(p,count){
      count(9)
      const a=words(p[5]),f=words(p[6]),z=words(p[7])
      let s=t(212,74,p[0],390,14.2,I,660)+fork(97,128,O,N)+half(157,p[1],p[2],O,N)
      s+=rule(204)+t(212,236,p[3],393,14.35,I,645)+t(37,276,p[4],209,13.7,N,645,'start')
      s+=path('M37 292V514H398',F,1.3)+patch('M50 429C85 435 114 365 161 350S228 342 259 395S339 512 382 514V514H50Z',N,.083)
      s+=path('M50 429C85 435 114 365 161 350S228 342 259 395S339 512 382 514',N,2.65)
      s+=path('M50 429H235M161 350V514',O,1.3,.85,'4 4')+dot(50,429,N)+ring(161,350,5,O)+dot(382,514,J)
      s+=t(111,548,a[0],156,13.4,N,650)+path('M50 436V527',N,1.18,.84,'3 4')+t(149,316,a[1],201,13.45,O,655)
      s+=path('M170 344L235 305H259',O,1.3)+t(331,300,f[0],137,13.65,O,645)+t(331,322,f[1],137,13.25,F,550)
      s+=t(328,548,z[0],151,14.1,J,655)+t(328,570,z[1],149,13.25,F,550)+rule(593)+pair(212,630,p[8],393,I)
      return [s,678]
    },
    diminishing(p,count){
      count(7)
      const [alone,joined]=words(p[1]),xlabels=words(p[2],5),[pleasure,pain]=words(p[3])
      const X=u=>212+78*u,Y=u=>327+(u>=0?-1:1.25)*102*Math.sqrt(Math.abs(u))
      let s=t(212,74,p[0],391,14.2,I,575)+legend(44,108,alone,N,156)+legend(227,108,joined,O,170)
      s+=path('M25 327H400M212 140V525',F,1.2,.92)
      for(let i=-2;i<=2;i++){
        s+=t(i?X(i):182,327+(i<=0?-14:24),xlabels[2+i],70,13.25,F,560)
        if(i===0)continue
        const x=X(i),v=Y(i),z=Y(i-Math.sign(i)),c=Math.abs(i)===1?N:O
        s+=path('M'+X(i-Math.sign(i))+' '+z+'H'+x,F,1.1,.71,'4 5')
        s+=path('M'+x+' '+v+'V'+z,c,4.4)
        if(Math.abs(i)===2)s+=path('M'+x+' '+z+'V327',F,1.2,.81,'3 4')
      }
      for(const v of [-1,1])s+=path(curve(u=>[X(u),Y(u)],0,2*v,80),I,2.05)
      for(const i of [-2,-1,0,1,2])s+=ring(X(i),Y(i),3.5,I)
      s+=t(320,150,pleasure,157,14.7,N,650)+t(121,538,pain,171,14.7,N,635)
      s+=pair(212,585,p[4],394,I)+rule(631)+half(664,p[5],p[6],J,O)
      return [s,713]
    },
    eventgap(p,count){
      count(8)
      const when=words(p[1])
      let s=t(212,75,p[0],397,14.1,I,630)
      for(let i=0;i<2;i++){
        const y=128+i*63
        s+=t(67,y+4,when[i],107,13.55,F,625)+conn('M131 '+y+'H397',397,y,0,F)
        s+=dot(169,y,N)+dot(i?350:169,i?y:y-18,O)
      }
      s+=down(212,212,269,N)+pill(212,246,p[2],N,229)+fork(271,306,N,N)+half(335,p[3],p[4],N,N)
      s+=merge(374,410,N,N)+pair(212,437,p[5],365,N)
      s+=conn('M350 207H386Q407 207 407 231V478Q407 507 314 507',314,507,180,O,'4 5')
      s+=pair(212,513,p[6],374,O)+rule(560)+pair(212,600,p[7],388,I)
      return [s,648]
    },
  }
}

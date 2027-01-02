// Owner: Xingtong Chen
export default function incentives(g) {
  const {check,N,J,O,F,I,P,G,words,t,path,patch,circle,ring,box,tip,dot,conn,down,rule,pair,pill,legend,half,fork,merge,banner,curve,compose}=g
  return {
    redemption(p,count){
      count(8)
      const a=words(p[1]),b=words(p[2]),X=u=>+(55+1000*(u-.6)).toFixed(3),Y=f=>+(413-790*f).toFixed(3)
      const f=u=>.2-1.2*.2*(1-u/.9),q=(.6+.2-.24)/(1-.24/.9),x=X(q),y=Y(f(q))
      let s=t(212,73,p[0],380,14.2,I,630)+legend(36,107,a[0],N,140)+legend(224,107,a[1],J,176)
      s+=path('M55 133V413H398',F,1.32)+path('M155 413L380 '+Y(.225),N,1.65,.67,'6 5')
      s+=path('M55 413L380 '+Y(.325),N,2.65)+path('M55 '+Y(f(.6))+'L380 '+Y(f(.925)),J,2.55)
      s+=t(215,170,b[1],202,13.45,N,635)+path('M262 181L311 209',N,1.2)+t(296,370,b[0],110,13.4,N,610)+path('M293 347L272 324',N,1.2)
      for(const [u,v,lab] of [[.9,.2,'0.90'],[q,f(q),'0.7636']]){
        const h=X(u),w=Y(v)
        s+=path('M55 '+w+'H'+h+'V413',F,1.05,.63,'3 5')+t(h,437,lab,78,13.1,F,545)+ring(h,w,4.8,u===q?N:F)
      }
      s+=t(55,437,'0.60',46,13.1,F,545)+t(30,Y(.2)+5,'0.2',43,13.05,F,555)+t(29,y+5,'0.164',47,12.8,F,565)+t(391,460,p[3],55,13.05,F,560)
      s+=conn('M348 255H258',258,255,180,O)+ring(255,255,3.85,O)+conn('M251 259L'+(x+6)+' '+(y-5),x+6,y-5,142,O)
      s+=t(212,490,p[4],388,13.65,O,605)+rule(511)+half(552,p[5],p[6],F,N)+merge(591,623,F,N)+pair(212,656,p[7],394,I)
      return [s,702]
    },
    controlshare(p,count){
      count(10)
      const d=words(p[3])
      let s=t(212,74,p[0],395,14.05,I,650)+fork(92,129,N,J)+half(161,p[1],p[2])+rule(202)
      for(let i=0;i<2;i++)s+=t(106+i*212,234,d[i],194,13.35,i?J:N,630)
      s+=t(41,282,p[4],338,14.2,I,630,'start')+path('M54 311V580H399',F,1.31)+patch('M54 342H378L54 580Z',O,.124)
      s+=path('M54 342H378',N,1.85)+path('M54 580L378 342',J,2.4)+t(265,327,p[5],227,13.35,N,660)
      s+=pair(148,397,p[6],162,O)+t(295,529,p[7],182,14.4,F,640)
      s+=t(38,347,'1',20,13.3,I,600)+t(378,602,'1',20,13.3,I,600)+t(43,600,'0',22,13.25,F,580)+t(312,603,p[8],81,13.5,F,605)
      s+=legend(62,648,p[9],J,323)
      return [s,677]
    },
    exercisable(p,count){
      count(10)
      const a=words(p[1]),b=words(p[4]),c=words(p[5]),d=words(p[7]),e=words(p[8])
      const h=36+352*113/697,j=36+352*58/113
      let s=t(212,74,p[0],391,14.2,I,640)+box(36,128,h-36,20,N,2,.87)+box(h,128,388-h,20,F,2,.17)
      s+=t(65,112,a[0],113,13.35,N,665)+t(267,112,a[1],177,13.35,F,630)
      s+=patch('M36 150H'+h+'L388 263H36Z',N,.064)+path('M36 150V263M'+h+' 150L388 263',N,1.12,.56)
      s+=t(282,174,p[2],245,13.45,N,580)+box(65,208,297,31,P,6)+t(212,229,p[3],286,14.1,I,640)
      s+=box(36,263,j-36,39,N,4,.15)+box(j,263,388-j,39,J,4,.15)
      for(let i=0;i<2;i++){
        const x=i?(j+388)/2:(36+j)/2,q=i?J:N
        s+=t(x,289,b[i],146,17,q,720)+t(x,329,c[i],178,13.55,q,635)
        s+=dot(i?313:111,429,q)+t(i?313:111,411,d[i],172,13.5,q,630)+t(i?313:111,457,e[i],176,13.5,q,630)
      }
      s+=rule(350)+t(212,379,p[6],392,13.85,I,600)+conn('M37 429H391',391,429,0,F)
      s+=conn('M313 471C313 539 111 539 111 471',111,471,-90,O)+pill(212,526,words(p[9])[0],O,196)
      s+=t(212,570,words(p[9])[1],391,14.3,I,630)
      return [s,598]
    },
    bidinfo(p,count){
      count(9)
      const labels=words(p[1],3)
      let s=t(212,74,p[0],392,14.2,I,620)
      for(let i=0;i<3;i++){
        const y=123+i*97,c=[F,N,J][i]
        s+=t(27,y,labels[i],163,14,c,645,'start')+conn('M28 '+(y+17)+'H218',218,y+17,0,c)
        s+=dot(66,y+17,c)+pair(317,y+10,p[i+2],178,c)
      }
      s+=conn('M167 237V275Q167 295 189 295H218',218,295,0,N,'3 4')
      s+=t(319,290,'更新估值',154,13.2,N,605)+conn('M358 285Q397 285 397 308Q397 327 378 327H362',362,327,180,N)
      s+=rule(384)+pair(212,422,p[5],392,N)+down(212,460,488,N)+banner(518,p[6],J)
      s+=t(212,583,p[7],390,13.45,F,520)+t(212,621,p[8],386,16.6,I,675)
      return [s,648]
    },
    recognition(p,count){
      count(8)
      const [real,reported,placebo]=words(p[1],3),names=words(p[3])
      let s=t(212,73,p[0],397,14.25,I,645)
      s+=legend(23,115,real,N,83)+legend(133,115,reported,O,119)+legend(275,115,placebo,J,123)
      for(let i=0;i<2;i++){
        const y=211+i*224,w=i?123:184
        s+=t(212,y-49,p[2+i*3],385,15.2,I,630)
        s+=t(52,y+5,names[0],85,13.55,F,615)+t(52,y+61,names[1],85,13.55,F,615)
        s+=box(114,y-14,184,28,O,2,.38)+box(298,y-14,94,28,N,2,.61)+box(114,y+42,w,28,J,2,.46)
        s+=path('M298 '+(y-22)+'v106',F,1.2,.95,'3 4')
        if(i)s+=path('M237 '+(y+41)+'V'+(y-19),F,1,.94,'3 4')+path('M237 '+(y+76)+'v10H298v-10',O,1.5)
        else s+=path('M298 '+(y+76)+'v10H392v-10',N,1.5)+path('M392 '+(y+15)+'v53',N,1,.62,'3 4')
        s+=t(212,y+121,p[4+i*2],394,14.25,i?O:N,620)
      }
      s+=rule(588)+pair(212,625,p[7],395,I)
      return [s,675]
    },
    disclosure(p,count){
      count(9)
      const [min,max]=words(p[1])
      let s=t(212,72,p[0],393,14.4,I,565)+legend(45,111,min,N,163)+legend(238,111,max,J,161)
      for(let i=0;i<2;i++){
        const y=261+i*224,u=i?338:98
        s+=t(212,y-95,p[2+i*3],393,15.15,I,655)
        const a=words(p[3+i*3])
        s+=t(i?312:95,y-47,a[i],189,13.7,N,630)+t(i?125:319,y-47,a[1-i],194,13.5,J,625)
        s+=path('M251 '+y+'Q251 '+(y-23)+' '+(i?125:319)+' '+(y-31),J,1.55)
        s+=path('M'+u+' '+y+'Q'+u+' '+(y-23)+' '+(i?312:95)+' '+(y-31),N,1.55)
        s+=conn('M25 '+y+'H401',401,y,0,F)+ring(u,y,4.1,N)+ring(251,y,4.1,J)
        s+=box(i?251:98,y+14,i?87:153,28,i?O:J,4,.14)+t(i?294:174,y+33,p[4+i*3],i?84:150,13.4,i?O:J,650)
        s+=conn('M'+u+' '+(y+58)+'H392',392,y+58,0,N)
        s+=conn('M251 '+(y+73)+'H35',35,y+73,180,J)
      }
      s+=rule(595)+pair(212,629,p[8],391,I)
      return [s,675]
    },
    monitor(p,count){
      count(10)
      const [ret,hi,lo]=words(p[4],3),steps=words(p[7],3)
      let s=half(73,p[0],p[1])+merge(112,144)+t(212,174,p[2],392,14.6,I,620)+t(212,205,p[3],387,13.65,F,540)
      s+=path('M42 229V439H404',F,1.25)+path('M42 439L398 241',N,2.45)+t(210,248,ret,167,14.1,N,660)
      for(const [x,label,c] of [[274,hi,O],[153,lo,J]]){
        const y=439-(x-42)*198/356
        s+=path('M42 '+y+'H402',c,1.8)+path('M'+x+' '+y+'V439',c,1,.9,'3 4')+ring(x,y,4,c)+t(54,y-10,label,92,13.25,c,600,'start')
      }
      s+=conn('M268 425H159',159,425,180,J)+t(212,414,p[5],105,13.4,J,625)
      s+=rule(466)+t(212,497,p[6],390,14.7,I,620)+t(212,527,p[8],394,13.6,F,535)
      for(let i=0;i<3;i++){
        const x=75+137*i,c=i===1?O:N,[n,m]=steps[i].split('，')
        if(i<2)s+=conn('M'+(x+44)+' 563h49',x+93,563,0,F,'3 4')
        s+=t(x,568,['12.96','?','7.33'][i],80,16.4,c,678)+t(x,598,n,100,13.3,I,615)+t(x,620,m,137,13.5,F,540)
      }
      s+=t(212,664,p[9],395,13.78,I,595)
      return [s,690]
    },
    tenure(p,count){
      count(9)
      const a=words(p[1]),[risk,gain]=words(p[5]),[indifferent,z]=words(p[6])
      let s=t(25,73,p[0],380,14.45,I,625,'start')+legend(76,105,a[0],N,133)+legend(262,105,a[1],O,135)
      s+=path('M50 129V273H399',F,1.2)+t(34,137,'1',27,13,F)+t(34,278,'0',27,13,F)
      for(let i=0;i<2;i++){
        const f=u=>[50+344*u,273-140*Math.exp(-(i?4.6:1.32)*u)]
        s+=path(curve(f),i?O:N,2.3)
      }
      s+=t(394,295,p[2],279,13,F,585,'end')+t(212,327,p[3],394,13.7,I,550)+rule(346)
      s+=t(212,376,p[4],390,14.75,I,690)+legend(28,407,risk,O,121)+legend(174,407,gain,N,220)
      s+=path('M48 429V599H400',F,1.3)+path('M48 569L396 439',O,2.25)+path('M48 439L396 599',N,2.25)
      s+=path('M204 510.72V599',J,1.25,.88,'4 4')+ring(204,510.72,4.2,J)
      s+=t(212,455,indifferent,186,13.5,J,630)+t(204,620,z,126,13.55,J,670)+t(390,646,p[8],383,13.6,F,500,'end')
      s+=pair(212,682,p[7],392,I)
      return [s,730]
    },
    embedded(p,count){
      count(11)
      const [person,owner]=words(p[3]),who=words(p[5],3),rights=words(p[6],3),value=words(p[8],3),[keep,other]=words(p[7])
      let s=t(212,74,p[0],380,15.5,I,690)+fork(88,124)+half(148,p[1],p[2])
      s+=down(106,185,212,N)+down(318,185,212,J)
      s+=pill(106,237,person,N,194)+pill(318,237,owner,J,194)
      s+=conn('M318 256C318 278 212 268 212 296',212,296,90,J)
      s+=t(212,320,p[4],389,15.4,J,680)+legend(43,355,keep,N,222)+legend(298,355,other,F,102)
      for(let i=0;i<3;i++){
        const y=401+i*66
        s+=t(18,y-2,who[i],129,14.3,I,660,'start')+t(18,y+17,rights[i],132,12.9,F,490,'start')
        s+=box(152,y-9,192,20,F,3,.185)+box(152,y-9,i*96,20,N,3,.88)
        s+=t(379,y+6,value[i],54,14.1,N,700)
      }
      s+=t(212,581,p[9],392,13.3,F,550)+rule(601)+t(212,631,p[10],396,14.2,I,610)
      return [s,657]
    },
    pledge(p,count){
      count(10)
      const a=words(p[2]),b=words(p[3]),c=words(p[4]),d=words(p[6]),e=words(p[7])
      let s=t(212,73,p[0],385,14.3,I,600)+t(17,114,p[1],384,15.2,N,680,'start')
      for(const y of [148,374]){
        s+=path('M365 '+(y-9)+'v'+(y===148?142:82),F,1.15,1,'4 4')+t(366,y-18,'60',43,14,F,620)
      }
      for(let i=0;i<2;i++){
        const y=168+i*77,w=i?144:288
        s+=t(42,y+5,a[i],62,13.7,I,570)
        s+=box(77,y-14,288,29,F,4,.062)+box(77,y-14,w,29,N,4,.19)+t(77+w/2,y+5,b[i],w-7,14,N,680)
        if(i)s+=path('M221 245H365',O,1.9,.86,'4 4')
        s+=t(77,y+39,c[i],286,13.4,i?O:J,640,'start')
      }
      s+=rule(305)+t(17,345,p[5],390,15.1,N,690,'start')
      s+=box(77,382,240,27,J,3,.21)+box(317,382,48,27,O,3,.39)+t(196,401,d[0],219,14,J,655)
      s+=t(42,401,a[0],62,13.7,I,575)+path('M341 412V439H311',O,1.4)+t(301,444,d[1],213,14,O,600,'end')
      for(let i=0;i<6;i++)s+=box(77+48*i,473,44,31,i===5?O:J,4,i===5?.16:.64)+path('M'+(77+48*i)+' 508h44',i===5?O:J,1.6)
      s+=path('M320 475l37 27M357 475l-37 27',O,1.6)+t(193,531,e[1],206,13.8,J,690)+t(338,531,e[0],112,13.7,O,620)
      s+=t(212,568,p[8],390,14.35,I,615)+rule(587)+pair(212,623,p[9],390,F)
      return [s,669]
    },
    passthrough(p,count){
      count(9)
      const [fixed,buy,sell]=words(p[3],3),[all,some,none]=words(p[5],3)
      let s=t(212,73,p[0],394,14.4,I,615)+half(116,p[1],p[2],N,O)
      s+=down(106,152,193,N)+pill(106,218,fixed,N,182)
      s+=path('M248 156H238V220H248M238 188h-9',O,1.4)
      s+=t(326,166,buy,153,13.7,O,630)+t(326,222,sell,153,13.7,O,630)
      s+=rule(249)+t(212,280,p[4],394,13.8,I,580)
      s+=patch('M55 504L375 312V408Z',J,.086)+path('M55 310V504H397',F,1.3)
      s+=path('M55 504L375 312',J,1.7,1,'5 5')+path('M55 504L375 408',O,2.5)+path('M55 504H375',N,2.7)
      s+=path('M375 312V504M55 312H375M55 408H375',F,1,.6,'3 5')
      for(const [v,y,c] of [['1',312,J],['½',408,O],['0',504,N]])s+=t(37,y+5,v,31,14.2,c,650)+ring(375,y,4,c)
      s+=t(375,528,'1',32,14,F,570)+t(55,528,'0',32,14,F,570)
      s+=pill(180,345,all,J,146)+pill(296,480,some,O,151)+pill(184,531,none,N,171)
      s+=half(580,p[6],p[7],N,O)+rule(626)+t(212,656,p[8],399,13.6,I,590)
      return [s,681]
    },
    transplant(p,count){
      count(10)
      const companies=words(p[0]),[pay,bonus,external]=words(p[4],3)
      let s=''
      for(let i=0;i<2;i++){
        const x=106+i*212,c=i?J:N,[how,a,b]=words(p[1+i],3)
        s+=t(x,73,companies[i],180,16.7,c,680)
        if(i)s+=box(x-86,96,172,72,c,12,.11)+path('M'+x+' 104v56',c,1,.52,'3 4')
        for(let j=0;j<2;j++){
          const v=x-43+86*j
          if(!i)s+=box(v-39,96,78,72,c,12,.107)
          s+=path('M'+(v-19)+' 130v-15l9 6v-6l10 6v-6l10 6v-13h7v22Z',c,1.5)
          s+=t(v,153,j?b:a,68,14,c,600)
        }
        s+=t(x,194,how,194,13.7,c,570)
      }
      s+=path('M199 127h26M199 136h26',F,1.65)+t(212,228,p[3],404,13.2,I,510)
      s+=rule(249)+t(212,281,pay,390,14.3,I,640)
      s+=pill(106,325,bonus,N)+pill(318,325,external,J)+conn('M174 321H250',250,321,0,F)
      s+=t(212,369,p[5],398,13.8,I,510)+rule(391)
      s+=t(212,424,p[6],391,15.2,I,660)+fork(437,472)
      s+=half(498,p[7],p[8])+merge(537,575)+t(212,607,p[9],398,14.2,I,590)
      return [s,632]
    },
    arrears(p,count){
      count(9)
      const [liquid,debt,cash]=words(p[1],3),[loan,direct]=words(p[2]),[tooSoon,tooLate]=words(p[3])
      let s=t(17,75,p[0],346,14.4,I,640,'start')
      s+=patch('M48 116L174 242H48Z',O,.23)+patch('M174 242H400V398H264V332Z',O,.158)
      s+=patch('M48 242H174L264 332V398H48Z',N,.079)
      s+=conn('M48 399V96',48,96,-90,F)+conn('M48 398H410',410,398,0,F)
      s+=path('M48 242H400',J,2.05)+path('M264 109V332',F,1,.67,'4 4')
      s+=path('M48 116L264 332V398',N,2.6)+ring(174,242,3.7,J)+ring(264,332,4.1,N)
      s+=t(26,237,liquid.slice(0,2),38,13.1,J,650)+t(26,256,liquid.slice(2),38,13.1,J,650)
      s+=t(264,421,debt,121,13,N,600)+t(398,421,cash,77,13.2,F,530,'end')
      s+=pill(175,134,loan,N,156)+pill(336,134,direct,J,123)+pill(113,343,p[4],N)
      s+=t(87,227,tooSoon,78,14,O,670)+t(331,301,tooLate,116,14.6,O,655)
      s+=t(212,457,p[5],396,13.5,N,590)+rule(477)
      s+=half(512,p[6],p[7],O,O)+merge(551,587,O,O)+pair(212,617,p[8],390,I)
      return [s,665]
    },
    optiongame(p,count){
      count(12)
      const a=words(p[0]),b=words(p[1]),[same,less,more]=words(p[6],3),d=words(p[9])
      let s=t(145,78,a[0],116,15,N,675)+t(303,78,a[1],116,15,J,675)
      for(let i=0;i<2;i++){
        const y=124+107*i
        s+=t(42,y+11,b[i],64,14.4,F,630)
        for(let j=0;j<2;j++){
          const x=145+158*j,c=j?J:N
          s+=box(x-70,y-24,140,59,c,8,.074)+pair(x,y,p[2+i*2+j],130,c)
        }
        s+=conn('M303 '+(y+40)+'q0 19-30 19H175q-30 0-30-19',145,y+40,-90,i?J:O)+pill(224,y+63,i?more:less,i?J:O,106)
      }
      s+=pill(82,336,same,N,115)+t(276,336,p[7],244,14.1,I,570)+rule(360)
      s+=t(21,390,p[8],380,14.1,I,630,'start')
      s+=patch('M62 420L172 464H62Z',J,.17)+patch('M172 464H392V552Z',O,.16)
      s+=path('M62 408V552M62 464H398',F,1.2)+path('M62 420L392 552',N,2.35)
      for(const [x,y,u] of [[62,420,'1'],[62,464,'0'],[62,552,'−2']])s+=t(x-11,y+5,u,40,13.3,F,550,'end')
      for(const [x,u] of [[62,'0'],[172,'1/3'],[392,'1']])s+=t(x,574,u,44,13.3,F,575)
      s+=path('M172 464V552',N,1.1,.75,'4 5')+ring(172,464,4,N)
      s+=t(106,492,d[0],82,13.4,J,650)+t(327,452,d[1],98,13.4,O,640)
      s+=t(228,600,p[10],334,13.7,F,560)+t(212,633,p[11],399,13.8,I,585)
      return [s,660]
    },
    candidates(p,count){
      count(7)
      const [a,b]=words(p[1]),[lo,hi]=words(p[5])
      let s=t(212,73,p[0],395,13.6,I,570)+legend(75,103,a,N,109)+legend(248,103,b,O,110)
      for(const j of [0,1]){
        const y=308+j*224,x0=123,x1=204
        const wave=(x,k)=>y-124*k*Math.pow(1+(x-26)/139,-1.78)
        const high=(x)=>[x,wave(x,1)],low=(x)=>[x,wave(x,j?1:.67)]
        s+=pair(395,y-153,p[2+j*2],360,j?J:N,'end')
        s+=conn('M25 '+y+'v-136',25,y-136,-90,F)+conn('M25 '+y+'H407',407,y,0,F)
        s+=patch(curve(low,x1,397)+'L397 '+y+'H'+x1+'Z',N,.28)
        if(!j)s+=patch(curve(high,x1,397)+'L'+curve(low,397,x1).slice(1)+'Z',O,.45)
        else s+=patch(curve(high,x0,x1)+'L204 '+y+'H123Z',O,.41)
        s+=path(curve(high,26,399),j?N:O,2)+path(curve(low,26,399),N,1.8,1,j?'':'4 5')
        s+=path('M204 '+(y+4)+'V'+(y-90),F,1.3,1,'4 4')+ring(x1,wave(x1,j?1:.67),3.3,N)
        s+=t(214,y+23,j?hi:p[3],111,13.2,N)
        if(j)s+=t(106,y+23,lo,98,13,O)+path('M123 '+y+'v-90',O,1.4)+conn('M199 '+(y-73)+'h-71',128,y-73,180,O)+ring(123,wave(123,1),3,O)
        else for(const x of [233,289,345]){
          s+=conn('M'+x+' '+(wave(x,1)-4)+'v-33',x,wave(x,1)-37,-90,O)
        }
      }
      return [s+rule(575)+t(212,603,p[6],392,13.7,F),623]
    },
    staffing(p,count){
      count(8)
      const [more,less]=words(p[1])
      const X=r=>45+(r-.4)*400,Y=z=>374-(z-.5)*142
      const price=r=>[X(r),Y(1/r)]
      let s=t(19,75,p[0],380,14.1,I,580,'start')
      s+=patch(curve(price,.5,1.25)+'V161H85Z',J,.079)+patch(curve(price,.5,1.25)+'V374H85Z',O,.069)
      for(const r of [.5,.75,1,1.25])s+=path('M'+X(r)+' 106V374',r===1?F:G,1,.8,'4 4')+t(X(r),395,String(r),50,13,F)
      for(const z of [.5,1,1.5,2])s+=path('M45 '+Y(z)+'H391',z===1?F:G,1,.8,'4 4')+t(36,Y(z)+5,String(z),34,13,F,500,'end')
      s+=path('M45 105V374H398',F,1.2)+path(curve(price,.5,1.25),N,2.4)
      s+=conn('M277 303H185',185,303,180,O)+conn('M185 295V259',185,259,-90,J)
      s+=ring(285,303,5,N)+pill(333,288,p[3],N,83)+pill(294,180,more,J)+pill(117,342,less,O)
      s+=pill(221,232,p[2],N)+t(212,426,p[4],392,13.9,I,610)+rule(448)
      s+=half(482,p[5],p[6])+merge(522,560)+pair(212,590,p[7],393,I)
      return [s,636]
    },
    privategain(p,count){
      count(8)
      const [a,b]=words(p[1]),side=words(p[2]),arrow=words(p[4])
      let s=t(212,70,p[0],388,13.9,I,560)+path('M24 99H51',F,1.6,1,'4 4')+t(60,104,a,140,13.3,F,590,'start')+path('M231 99H258',N,2.3)+t(267,104,b,145,13.3,N,600,'start')
      for(let i=0;i<2;i++){
        const x=24+204*i,A=x+(i?114:56),B=x+(i?56:114)
        const fn=(v,mid)=>[v,234+1.16*(v-mid)/(1+Math.abs(v-mid)/250)]
        s+=t(x+84,141,side[i],183,15.3,I,660)+path('M'+x+' 161V344h178',F,1.2)
        s+=path('M'+x+' 234h177',O,1.45)
        s+=path(curve(v=>fn(v,A),x+19,x+166),F,1.7,1,'4 4')+path(curve(v=>fn(v,B),x+19,x+166),N,2.4)
        for(const [w,c] of [[A,F],[B,N]])s+=path('M'+w+' 234V344',c,1,.89,'3 4')+ring(w,234,3.8,c)
        const d=i?-1:1
        s+=conn('M'+(A+5*d)+' 334H'+(B-4*d),B-4*d,334,i?180:0,J)
        s+=t(x+84,370,arrow[i],155,14.7,J,650)
      }
      s+=pill(212,238,p[3],O,77)+rule(394)+half(428,p[5],p[6])+merge(467,502)+pair(212,531,p[7],380,I)
      return [s,578]
    },
  }
}

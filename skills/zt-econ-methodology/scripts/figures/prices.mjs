// Owner: Xingtong Chen
export default function prices(g) {
  const {check,N,J,O,F,I,P,G,words,t,path,patch,circle,ring,box,tip,dot,conn,down,rule,pair,pill,legend,half,fork,merge,banner,curve,compose}=g
  return {
    savingresponse(p,count){
      count(8)
      const a=words(p[3])
      let s=t(212,74,p[0],390,14.2,I,645)+half(125,p[1],p[2],N,O)+rule(171)
      s+=t(50,210,a[0],169,14.1,N,655,'start')+path('M53 230V508H393',F,1.33)+t(362,535,a[1],116,13.65,O,645)
      s+=patch('M53 508V241H377Z',N,.112)+patch('M53 508H377V241Z',O,.1)+path('M53 508L377 241',J,2.35)
      s+=pair(150,301,p[4],136,N)+pair(291,436,p[5],145,O)+ring(215,374.5,4.2,J)
      s+=legend(75,577,p[6],J,312)+rule(606)+pair(212,645,p[7],390,I)
      return [s,692]
    },
    rdintensity(p,count){
      count(11)
      const a=words(p[7]),b=words(p[10]),[chart,z]=compose('slopes',p.slice(0,7))
      let s=path('M212 67V247',G,1.2)
      for(let i=0;i<2;i++){
        const x=i?318:106,[n,d]=words(p[8+i]),c=i?J:N
        s+=pill(x,82,a[i],c,165)+t(x,128,n,184,13.4,I,605)+path('M'+(x-82)+' 141h164',F,1.24)
        s+=t(x,168,d,187,13.45,I,575)+down(x,184,212,c)+t(x,238,b[i],189,13.5,c,620)
      }
      s+=rule(266)+'<g transform="translate(0 225)">'+chart+'</g>'
      return [s,z+225]
    },
    riskspread(p,count){
      count(9)
      const a=words(p[0]),b=words(p[2]),d=words(p[3])
      let s=legend(48,76,a[0],N,146)+legend(229,76,a[1],J,150)+t(212,117,p[1],386,13.85,I,635)
      s+=path('M50 146V430M50 355H398',F,1.26)+t(32,360,'0',19,13.3,F,600)
      s+=path('M218 156V416',F,1.15,.82,'3 5')+path('M50 313L218 169H386',N,2.5)+path('M50 397H218L386 253',J,2.5)
      s+=path('M92 277L344 169',N,1.75,.9,'5 5')+path('M92 397L344 289',J,1.75,.9,'5 5')
      for(const [x,y,c] of [[92,277,N],[344,169,N],[92,397,J],[344,289,J],[218,169,N],[218,397,J]])s+=dot(x,y,c)
      s+=conn('M218 178V216',218,216,90,O)+conn('M218 389V350',218,350,-90,O)+ring(218,223,5,N)+ring(218,343,5,J)
      s+=t(219,149,b[0],119,13.05,I,650)+t(344,150,b[1],104,13.15,N,625)
      s+=t(92,450,d[0],115,13.25,F,635)+t(344,450,d[1],115,13.25,F,635)+t(142,420,p[4],111,13.45,J,600)
      s+=rule(473)+t(212,509,p[5],394,13.9,I,620)+half(552,p[6],p[7])+rule(600)+pair(212,640,p[8],392,I)
      return [s,687]
    },
    assignment(p,count){
      count(9)
      const a=words(p[1],3),b=words(p[4]),d=words(p[5],3),colors=[N,J,O]
      let s=t(212,73,p[0],389,14.2,I,635)+path('M44 134V336H393',F,1.3)
      for(let i=0;i<3;i++)s+=legend(53+i*130,109,a[i],colors[i],79)
      s+=path('M44 320L380 152',N,1.6,.67)+path('M44 152L380 320',O,1.6,.67)
      s+=path('M44 268H380',J,1.7,.55)+path('M44 244H380',J,1.9,1,'5 5')
      s+=path('M44 320L148 268',N,3.5)+path('M148 268H276',J,3.5)+path('M276 268L380 320',O,3.5)
      s+=t(212,159,p[2],121,14,J,655)+conn('M105 265V246',105,246,-90,J)+path('M212 170Q212 189 181 200L105 237',J,1.15,.75,'3 4')
      for(let i=0;i<2;i++){
        const y=407+55*i,x=148+48*i,z=424-x,points=[44,x,z,380],h=i?244:268
        s+=t(51,y-18,b[i],95,13.15,F,635,'start')
        for(const q of [x,z])s+=path('M'+q+' '+h+'V'+(y-15),J,1.2,.72,'3 5')+ring(q,h,4,J)
        for(let j=0;j<3;j++)s+=box(points[j],y-12,points[j+1]-points[j],24,colors[j],2,.14)+t((points[j]+points[j+1])/2,y+5,d[j],26,13.3,colors[j],655)
      }
      s+=box(130,342,164,25,P,5)+t(212,360,p[3],160,13.35,F,600)
      s+=conn('M150 434H193',193,434,0,N)+conn('M274 434H231',231,434,180,O)+t(212,505,p[6],372,14.1,J,665)
      s+=rule(527)+pair(212,561,p[7],387,I)+down(212,599,621,J)+pair(212,650,p[8],380,J)
      return [s,702]
    },
    adoption(p,count){
      count(10)
      const a=words(p[8])
      let s=half(80,p[0],p[1])+merge(119,151)+t(212,180,p[2],390,14,N,655)
      s+=box(55,201,314,38,N,7,.074)+t(212,225,p[3],305,14.35,I,665)+fork(246,288,N,J)
      s+=half(318,p[4],p[5],N,J)+t(212,334,'÷',26,20,F,665)+merge(360,389,N,J)+pair(212,420,p[6],388,I)
      s+=rule(464)+t(212,507,p[7],374,15,O,680)+fork(525,562,O,O)
      for(let i=0;i<2;i++)s+=t(i?318:106,589,a[i],185,13.65,O,615)
      s+=path('M106 603V614H318V603',O,1.3,.85,'4 4')+t(212,645,p[9],396,13.6,F,550)
      return [s,673]
    },
    reservecredit(p,count){
      count(9)
      const keys=words(p[4],3),stages=words(p[5],3),names=words(p[6])
      let s=t(212,74,p[0],394,14.85,I,655)+fork(88,118)+half(143,p[1],p[2])
      s+=conn('M106 181C106 203 212 196 212 220',212,220,90,N)+t(212,249,p[3],396,14.1,I,625)
      for(let j=0;j<3;j++)s+=legend(94+110*j,287,keys[j],[N,F,J][j],63)
      for(let i=0;i<3;i++){
        const y=317+i*87,assets=i?202:256,equity=assets-158
        s+=t(16,y+24,stages[i],93,14.1,I,590,'start')
        s+=box(117,y,assets,19,N,3,.65)+box(117,y+23,158,19,F,3,.38)+box(275,y+23,equity,19,J,2,.88)
        if(i===1)s+=path('M319 '+y+'h54v42h-54',O,1.15,.98,'4 4')
        if(i===2){
          for(let j=0;j<2;j++){
            const x=319,u=y+j*23
            s+=box(x,u,75,19,O,3,.18)+t(x+37.5,u+14,names[j],72,12.9,O,675)
          }
        }
      }
      s+=rule(561)+pair(212,596,p[7],394,J)+t(212,655,p[8],400,13.6,I,540)
      return [s,680]
    },
    resale(p,count){
      count(8)
      const [low,high,marginal]=words(p[3],3),[larger,smaller]=words(p[5])
      let s=pair(212,75,p[0],386,N)+fork(115,151)+half(177,p[1],p[2])
      s+=rule(225)+t(29,255,p[4],383,14.1,I,610,'start')+legend(21,288,low,N,77)+legend(113,288,high,O,77)+legend(204,288,marginal,J,193)
      s+=path('M43 315V552H404',F,1.3)+path('M43 424H397',J,1.8)
      s+=path('M43 552L397 385.41',N,2.2)+path('M43 552L245 317',O,2.2)
      for(const [x,c,v] of [[43+354*128/166.59,N,larger],[43+202*128/235,O,smaller]]){
        s+=path('M'+x+' 424V552',c,1.25,.94,'3 4')+ring(x,424,4.1,c)+t(x,577,v,135,13.65,c,640)
      }
      s+=t(211,607,p[6],377,13.2,F,575)
      s+=rule(627)+pair(212,659,p[7],398,I)
      return [s,704]
    },
    orderflow(p,count){
      count(9)
      const a=words(p[1]),b=words(p[2]),h=words(p[3]),d=words(p[5])
      let s=t(212,72,p[0],398,13.8,I,550)
      for(const [l,r,w,c] of [[169,292,44,N],[292,169,44,J],[103,103,66,N],[336,336,66,J]]){
        const z='M96 '+l+'C190 '+l+' 234 '+r+' 328 '+r+'v'+w+'C234 '+(r+w)+' 190 '+(l+w)+' 96 '+(l+w)+'Z'
        s+=patch(z,c,.24)+path('M96 '+l+'C190 '+l+' 234 '+r+' 328 '+r,c,1.15,.88)
        s+=t(128,l+w/2+5,w===66?'30%':'20%',46,13.75,c,650)
      }
      for(let i=0;i<2;i++){
        const y=103+i*189,c=i?J:N
        s+=box(87,y,9,110,c,2)+box(328,y,9,110,I,2,.75)
        s+=t(45,y+60,a[i],69,14.2,c,700)+t(381,y+60,b[i],69,14.1,I,615)
      }
      s+=t(212,435,p[4],393,13.9,F,540)
      for(let i=0;i<2;i++){
        const x=106+212*i,c=i?J:N
        s+=t(x,470,h[i],190,13.6,c,640)+t(x,496,i?'20% ÷ 50% = 0.4':'30% ÷ 50% = 0.6',187,15.6,c,670)
        s+=t(x,532,d[i],188,14.2,I,580)+down(x,546,576,c)+pair(x,603,p[6+i],190,c)
      }
      s+=rule(650)+pair(212,681,p[8],397,I)
      return [s,728]
    },
  }
}

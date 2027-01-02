// Owner: Xingtong Chen
export default function estimation(g) {
  const {check,N,J,O,F,I,P,G,words,t,path,patch,circle,ring,box,tip,dot,conn,down,rule,pair,pill,legend,half,fork,merge,banner,curve,compose}=g
  return {
    skillgap(p,count){
      count(10)
      const [s,z]=compose('slopes',p.slice(0,7)),[l,h]=words(p[2]).map(Number),se=Number(p[7])
      check(Number.isFinite(se)&&se>0,'Provide the standard error of the difference')
      const v=h-l,lo=v-1.96*se,hi=v+1.96*se,lb=Math.min(0,lo),X=u=>65+292*(u-lb)/(hi-lb)
      check([lo,hi,hi-lb,X(0),X(v),X(lo),X(hi)].every(Number.isFinite)&&lo<v&&v<hi,'Rescale the confidence interval')
      // Round only when the reported sign, particularly at the lower end, is preserved.
      const fmt=(q,j=3)=>{
        while(j<7&&q!==0&&+q.toFixed(j)===0)j++
        check(q===0||+q.toFixed(j)!==0,'Change units before rounding the confidence interval')
        return q.toFixed(j).replace('-','−')
      }
      const narrow=X(hi)-X(lo)<99
      check(X(hi)-X(lo)>=19,'Use a magnified interval alongside the full scale')
      const center=X(v)-X(0)<45,collinear=Math.abs(X(0)-X(lo))<43
      let a=rule(z+6)+t(212,z+39,p[8],385,14.2,I,645)
      const y0=center?91:65,y1=collinear?113:139
      a+=path('M'+X(0)+' '+(z+y0)+'v'+(y1-y0),F,1.32,.83,'3 5')+t(X(0),z+159,'0',34,13,F,575)
      a+=path('M'+X(lo)+' '+(z+101)+'H357',J,2.35)+ring(X(v),z+101,5,J)+t(X(v),z+85,fmt(v,4),87,14.1,J,695)
      for(const u of [lo,hi]){
        const anchor=narrow?(u===lo?'end':'start'):'middle'
        a+=path('M'+X(u)+' '+(z+95)+'v12',J,1.7)+t(X(u),z+133,fmt(u),narrow&&u===hi?62:92,13.45,F,620,anchor)
      }
      a+=t(212,z+196,p[9],391,13.85,I,655)
      return [s+a,z+222]
    },
    signedweights(p,count){
      count(7)
      const d=words(p[0]),b=words(p[3]),a=words(p[4])
      let s=t(106,76,d[0],178,13.75,N,655)+t(314,76,d[1],191,13.75,J,655)+merge(95,127)
      s+=t(212,157,p[1],391,14.15,I,645)+t(212,193,p[2],388,13.8,F,610)
      s+=legend(85,231,a[0],N,112)+legend(234,231,a[1],O,119)
      for(let i=0;i<2;i++){
        const y=317+i*230,v=i?1.29:1.368,w=i?-.074:-.368,e=35+v*252,k=35+(v+w)*252,delta='−'+Math.abs(w).toFixed(3)
        s+=rule(y-66)+t(212,y-32,b[i],391,14.1,I,640)
        s+=box(35,y,e-35,26,N,3,.18)+t(126,y+18,'+'+v.toFixed(3),137,14.35,N,665)
        s+=path('M'+e+' '+(y+28)+'v21',F,1.17,.75,'2 4')+conn('M'+e+' '+(y+49)+'H'+k,k,y+49,180,O)
        s+=path('M'+k+' '+(y-6)+'v65',J,1.4)+t(k-15,y+54,delta,91,13.95,O,655,'end')
        s+=t(k,y+85,i?(v+w).toFixed(3):'1',105,15.15,J,690)+pair(212,y+130,p[5+i],391,I)
      }
      return [s,727]
    },
    regimediff(p,count){
      count(7)
      const a=words(p[1]),v=words(p[2]).map(Number),d=words(p[3]),m=Math.max(...v.map(Math.abs))
      check(v[0]<0&&v[1]>0&&v.every(Number.isFinite),'For a negative base and a positive second slope')
      const pos=v.map(x=>163+x*175/m),delta=v[1]-v[0],gap=+delta.toFixed(6)
      check(Number.isFinite(delta)&&gap>0&&v.every(x=>Number.isFinite(175*x)),'Rescale the two slopes')
      // On the original scale the negative point can leave the page, or a
      // projection may pass through the second group name. Put the two rows
      // between common endpoints and move both group labels above the marks.
      if(pos[0]<122||pos[0]>133||[a[1],d[1]].some(x=>g.units(x)>6.6)){
        const x0=66-292*v[0]/delta
        check(x0>78&&x0<346,'Use a detail view to distinguish a near-zero slope')
        let s=pair(212,75,p[0],395,I)
        for(let i=0;i<2;i++){
          const y=208+i*143,c=i?J:N,x=i?358:66
          s+=t(155,y-67,a[i],150,14.35,c,655)+t(311,y-67,d[i],144,13.45,F,570)
          s+=path('M'+x0+' '+(y-11)+'v35',F,1.4)+path('M'+x0+' '+y+'H'+x,c,2.47)+ring(x,y,5.35,c)
          s+=t(x,y-24,String(v[i]).replace('-','−'),105,14.2,c,655)
          s+=path('M'+x+' '+(y+9)+'V421',c,1.24,.89,'4 5')+t(x0,y+42,'0',35,13.45,F,600)
        }
        s+=path('M66 421v12H358v-12',O,1.88)+pill(212,463,p[4]+' '+gap,O,228)
        s+=rule(498)+pair(212,537,p[5],392,I)+rule(579)+pair(212,619,p[6],394,O)
        return [s,672]
      }
      let s=pair(212,75,p[0],395,I)+path('M163 131V372',F,1.4)+t(163,398,'0',38,13.55,F,625)
      for(let i=0;i<2;i++){
        const x=pos[i],y=194+i*112,c=i?J:N
        s+=t(i?30:222,y-17,a[i],152,14.7,c,655,'start')+t(i?30:222,y+6,d[i],142,13.45,F,570,'start')
        s+=path('M163 '+y+'H'+x,c,2.47)+ring(x,y,5.35,c)+t(x,y-21,String(v[i]).replace('-','−'),102,14.2,c,655)
        s+=path('M'+x+' '+(y+9)+'V421',c,1.24,.89,'4 5')
      }
      s+=path('M'+pos[0]+' 421v12H'+pos[1]+'v-12',O,1.88)+pill((pos[0]+pos[1])/2,463,p[4]+' '+gap,O,228)
      s+=rule(498)+pair(212,537,p[5],392,I)+rule(579)+pair(212,619,p[6],394,O)
      return [s,672]
    },
    additionality(p,count){
      count(7)
      const a=words(p[1]),b=words(p[2],4),d=words(p[3]),f=words(p[5]),colors=[F,N,J,O]
      let s=t(212,73,p[0],391,14.3,I,665)
      for(let i=0;i<4;i++)s+=legend(32+(i%2)*196,114+31*Math.floor(i/2),b[i],colors[i],166)
      for(let i=0;i<2;i++){
        const y=222+150*i,c=i?N:F
        s+=t(40,y-35,a[i],160,14.25,c,655,'start')
        for(let j=0;j<2;j++){
          const h=y+j*46
          let x=111
          s+=t(52,h+5,d[j],95,13.2,F,570)
          for(const [k,w] of [82,i?61:0,j?86:0,i*j?46:0].entries())if(w){
            s+=box(x,h-13,w,26,colors[k],2,.17)+t(x+w/2,h+5,'acbd'[k],37,14.65,colors[k],655)
            x+=w
          }
        }
        const m=i?254:193
        s+=path('M'+m+' '+(y+69)+'v9H'+(i?386:279)+'v-9',i?O:J,1.63)
      }
      s+=rule(477)+t(212,512,p[4],390,14.4,I,650)+t(107,551,f[0],189,14.1,J,650)+t(317,551,f[1],189,14.15,O,645)
      s+=merge(568,598,J,O)+pair(212,634,p[6],393,I)
      return [s,679]
    },
    laghistory(p,count){
      count(12)
      const a=words(p[8]),[chart,z]=compose('paired',p.slice(0,7),{parts:p})
      let s=t(212,73,p[7],390,14.2,I,660)
      for(let i=0;i<2;i++){
        const c=i?J:N,y=124+i*85,b=words(p[9+i])
        s+=pill(62,y,a[i],c,99)+t(165,y,b[0],96,14.3,c,650)+conn('M204 '+(y-4)+'H304',304,y-4,0,c)+t(354,y,b[1],102,14.25,c,650)
      }
      s+=path('M354 136C354 184 165 146 165 188',F,1.27,.82,'3 5')+pill(260,168,'同一项记录',F,119)+t(212,252,p[11],392,13.6,O,605)
      s+=rule(273)+'<g transform="translate(0 233)">'+chart+'</g>'
      return [s,z+233]
    },
    originshare(p,count){
      count(7)
      const a=words(p[0]),b=words(p[1]),d=words(p[2],3)
      let s=legend(70,76,a[0],N,126)+legend(245,76,a[1],J,151)
      for(let i=0;i<2;i++){
        const y=235+208*i,heights=i?[101,69,25]:[64,101,76]
        s+=t(212,y-120,b[i],340,14.3,I,660)+path('M29 '+y+'H395',F,1.13)
        for(let j=0;j<3;j++){
          const x=91+j*121,h=heights[j]
          s+=box(x-37,y-h,74,h*.6,J,1,.23)+box(x-37,y-h*.4,74,h*.4,N,1,.73)
          s+=path('M'+(x-37)+' '+(y-h*.4)+'h74',P,1.12)+t(x,y+24,d[j],110,13.35,F,555)
        }
      }
      s+=pill(212,292,p[3],N,375)+rule(493)+pair(212,528,p[4],394,I)+down(212,568,591,N)+pair(212,618,p[5],387,N)+rule(665)+pair(212,702,p[6],392,J)
      return [s,752]
    },
    censoring(p,count){
      count(8)
      const a=words(p[1]),b=words(p[3],3),d=words(p[4],3)
      const x=28+368*21/40
      let s=t(212,76,p[0],387,14.55,I,650)+box(28,106,x-28,40,N,5,.14)+box(x,106,396-x,40,J,5,.13)
      s+=t((28+x)/2,131,a[0],169,14,N,680)+t((396+x)/2,131,a[1],163,13.8,J,655)
      s+=t(212,191,p[2],387,14.15,F,620)+path('M111 220V403',F,1.24)
      for(let i=0;i<3;i++){
        const y=248+i*63,e=[223,183,269][i],c=i?J:N
        s+=t(18,y+5,b[i],85,13.6,c,620,'start')+path('M111 '+y+'H'+e,c,2.65)
        if(i)s+=conn('M'+(e+5)+' '+y+'H397',397,y,0,c,'3 6')+ring(e,y,5,c)
        else s+=dot(e,y,N)+path('M223 240V256',N,2.25)
        s+=t(e,y-16,d[i],142,13.25,c,620)
      }
      s+=rule(423)+dot(42,460,N)+pair(68,463,p[5],323,N,'start')+ring(42,535,5,J)+pair(68,539,p[6],323,J,'start')
      s+=rule(586)+pair(212,620,p[7],390,I)
      return [s,670]
    },
    latefunds(p,count){
      count(11)
      const a=words(p[8],4),b=words(p[9],4),[chart,z]=compose('intervals',p.slice(0,7))
      let s=t(212,75,p[7],390,14.25,I,635)+conn('M28 169H397',397,169,0,F)
      for(let i=0;i<4;i++){
        const x=58+102*i,c=[N,F,I,O][i]
        s+=t(x,145,a[i],89,13.4,c,630)+dot(x,169,c)+t(x,201,b[i],93,13.65,c,650)
      }
      s+=conn('M58 121C70 82 230 81 259 121',259,121,54,N)
      s+=path('M364 213Q349 244 276 228',O,1.7,.92,'4 4')+path('M268 220L281 235M281 220L268 235',O,1.8)
      s+=t(212,268,p[10],396,13.6,O,625)+rule(291)+'<g transform="translate(0 249)">'+chart+'</g>'
      return [s,z+249]
    },
    islands(p,count){
      count(12)
      let s=t(212,73,p[7],394,14.55,I,655)
      for(let i=0;i<4;i++){
        const y=112+i*39,a=words(p[8+i],3),c=[F,N,O,J][i]
        if(i>0)s+=box(17,y-21,390,32,c,5,.057)+t(41,y,'ABC'[i-1],32,14.2,c,675)
        for(const [j,x] of [128,264,363].entries())s+=t(x,y,a[j],[143,117,73][j],13.85,c,i?600:570)
      }
      const [plot,end]=compose('intervals',p.slice(0,7))
      s+=rule(255)+'<g transform="translate(0 211)">'+plot+'</g>'
      return [s,end+211]
    },
    scorearea(p,count){
      count(9)
      const [base,more]=words(p[4]),X=x=>212+x*55,Y=x=>444-154*Math.exp(-.5*x*x),f=x=>[X(x),Y(x)]
      let s=half(77,p[0],p[1])+merge(116,146)+pair(212,176,p[2],396,I)
      s+=rule(216)+t(212,247,p[3],393,13.8,F,570)+legend(63,279,base,N,163)+legend(238,279,more,O,160)
      for(const [a,b,c] of [[-3.5,-.904,N],[-.904,-.22,O]])s+=patch(curve(f,a,b,52)+'V444H'+X(a)+'Z',c,.38)+path('M'+X(b)+' 444V'+Y(b),c,1.6)
      s+=path(curve(f,-3.5,3.5),I,2)+path('M16 444H408',F,1.3)
      for(const x of [-3,-2,0,1,2,3])s+=t(X(x),467,String(x),27,13.2,F,540)
      s+=conn('M'+X(-.904)+' 458H'+X(-.22),X(-.22),458,0,O)
      s+=t(212,500,p[5],393,14.05,O,655)+half(543,p[6],p[7],N,O)
      s+=merge(580,614,N,O)+pair(212,645,p[8],396,I)
      return [s,698]
    },
    breadth(p,count){
      count(9)
      const [work,direct,older]=words(p[1],3),a=words(p[7])
      let s=t(212,73,p[0],390,14.5,I,630)+t(20,115,work,112,13.2,N,570,'start')+t(20,160,direct,112,13.2,J,570,'start')+t(20,205,older,112,13.2,F,570,'start')
      for(let i=0;i<3;i++){
        const x=153+i*97
        s+=path('M250 110Q250 130 '+x+' 155',N,1.65)
        for(let j=0;j<2;j++){
          const v=x-24+48*j
          s+=path('M'+x+' 155Q'+x+' 180 '+v+' 200',J,1.4)+ring(v,200,4,F)
        }
        s+=dot(x,155,J)
      }
      s+=dot(250,110,N)+pair(212,244,p[2],392,N)+fork(280,313)+half(337,p[3],p[4])
      s+=rule(377)+t(212,407,p[5],393,14.3,I,620)
      const X=z=>55+165*z,Y=z=>611-414*(.0849*z+.0609*z*z)
      s+=path('M55 432V611H392',F,1.15)+path(curve(z=>[X(z),Y(z)],0,2),N,2.27)
      for(let i=0;i<=2;i++){
        const x=X(i),y=Y(i)
        if(i>0){
          s+=path('M'+X(i-1)+' '+Y(i-1)+'H'+x+'V'+y,J,1.55,.91,'3 4')
          s+=t(212,464+(i-1)*28,a[i-1],243,13.9,J,635)
        }
        s+=ring(x,y,3.5,N)+t(x,632,String(i),26,13.7,F,570)
      }
      s+=t(212,660,p[6],397,13.45,F,560)+pair(212,698,p[8],394,I)
      return [s,744]
    },
  }
}

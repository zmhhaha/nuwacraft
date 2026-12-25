// Fixed topology and vertex order shared with eyes.rs. Colors are sRGB.
function fitEyes(p, normals, colors, bodyComponents, scale, values) {
  const top=[7769,7768,7772,7767,7766,7765,7748,7747,7749,7750,7751,7752,7753];
  const bottom=[7770,7771,7771,7764,7763,7762,7761,7760,7759,7758,7757,7756,7755];
  const brow=[[[6942,6957,6943,165,181,166],[0.454199,0.357767,0.188034]],[[6983,6984,6957,208,209,181],[0.427352,0.380464,0.192184]],[[7006,7001,6983,233,228,208],[0.492491,0.210703,0.296806]],[[6942,6951,6957,165,175,181],[0.355077,0.552252,0.092672]],[[6983,6957,6956,208,181,180],[0.484155,0.384522,0.131323]],[[6980,7006,6983,205,233,208],[0.051077,0.529362,0.419561]],[[6933,6951,6934,155,175,156],[0.01357,0.690682,0.295747]],[[6983,6957,6956,208,181,180],[0.320979,0.080402,0.59862]],[[6980,7006,6983,205,233,208],[0.30774,0.5314,0.160859]],[[6933,6951,6934,155,175,156],[0.42539,0.506508,0.068102]],[[6980,6983,6956,205,208,180],[0.204652,0.107962,0.687387]],[[6980,6997,7006,205,223,233],[0.406727,0.160247,0.433026]],[[6933,6950,6951,155,174,175],[0.650425,0.177808,0.171767]],[[6980,6956,6953,205,180,177],[0.363173,0.479414,0.157413]],[[6980,6997,7006,205,223,233],[0.273295,0.555346,0.171359]],[[6930,6950,6933,152,174,155],[0.280041,0.327855,0.392104]],[[6980,6956,6953,205,180,177],[0.421794,0.128812,0.449394]],[[6996,6997,6980,222,223,205],[0.100886,0.794488,0.104626]],[[6930,6947,6950,152,171,174],[0.596371,0.151622,0.252007]],[[6979,6980,6953,204,205,177],[0.218791,0.369042,0.412168]],[[7002,6997,6996,229,223,222],[0.117729,0.617531,0.26474]],[[6929,6947,6930,151,171,152],[0.208797,0.557588,0.233615]],[[6979,6980,6953,204,205,177],[0.561747,0.243189,0.195064]],[[7002,6997,6996,229,223,222],[0.34326,0.344669,0.312071]],[[6929,6946,6947,151,170,171],[0.155146,0.497152,0.347701]],[[6979,6980,6953,204,205,177],[0.898541,0.099474,0.001986]],[[7002,6997,6996,229,223,222],[0.548203,0.071597,0.3802]],[[6954,6952,6946,178,176,170],[0.057801,0.035821,0.906378]],[[6998,6996,6979,224,222,204],[0.199502,0.012318,0.78818]],[[7004,7002,6996,231,229,222],[0.208544,0.572543,0.218913]],[[6954,6946,6948,178,170,172],[0.392914,0.546231,0.060855]],[[6998,6979,6981,224,204,206],[0.407022,0.488817,0.104161]],[[7004,7002,6996,231,229,222],[0.491623,0.492135,0.016242]],[[6954,6946,6948,178,170,172],[0.586507,0.135567,0.277926]],[[6998,6979,6981,224,204,206],[0.52609,0.172086,0.301824]],[[7004,7598,7002,231,896,229],[0.772152,0.116362,0.111486]],[[6955,6954,6948,179,178,172],[0.283069,0.492311,0.22462]],[[6999,6998,6981,225,224,206],[0.168818,0.462262,0.368919]],[[7005,11867,7004,232,5259,231],[0.059512,0.213996,0.726492]],[[6955,6954,6948,179,178,172],[0.712511,0.178179,0.10931]],[[6999,6998,6981,225,224,206],[0.537888,0.191277,0.270835]],[[7005,11867,7004,232,5259,231],[0.401802,0.332132,0.266066]],[[6949,6966,6955,173,190,179],[0.041969,0.207686,0.750345]],[[6999,6981,6982,225,206,207],[0.726416,0.080045,0.193539]],[[7005,11868,11867,232,5260,5259],[0.632207,0.111244,0.256549]],[[6955,6966,6987,179,190,212],[0.216128,0.736993,0.046879]],[[6999,6987,7024,225,212,255],[0.615363,0.207146,0.177491]],[[11868,7005,7031,5260,232,262],[0.394402,0.501189,0.104409]],[[6986,6966,6965,211,190,189],[0.260655,0.529082,0.210262]],[[6999,6987,7024,225,212,255],[0.154484,0.121629,0.723886]],[[11868,7031,11869,5260,262,5261],[0.449319,0.441535,0.109146]]];
  const lashTop=[[6886,6844,6844,6844,6841,6838,6785,6784,6790,6793,6796,6799,6802],[102,60,60,60,57,54,1,0,6,9,12,15,18]];
  const blink=values.blink??0;
  const PI=Math.PI, cols=72, rows=28, sectors=96, rings=20;
  const clamp=(v,a,b)=>Math.min(b,Math.max(a,v));
  const mix=(a,b,t)=>a.map((v,i)=>v+(b[i]-v)*t);
  const unit=a=>{const d=Math.hypot(...a)||1;return a.map(x=>x/d);};
  const smooth=(a,b,x)=>{const t=clamp((x-a)/(b-a),0,1);return t*t*(3-2*t);};
  const random=i=>((Math.imul(i,1664525)+1013904223)&65535)/65535;
  const get=(a,i)=>[a[i*3],a[i*3+1],a[i*3+2]];
  let cursor=bodyComponents;
  const vertex=(v,n,c)=>{p.set(v,cursor);normals.set(n,cursor);colors.set(c,cursor);cursor+=3;};
  const lids=(side,q)=>{
    const k=Math.min(11,Math.floor(q)), f=q-k,offset=side?6692:0;
    const sample=ids=>mix(get(p,ids[k]-offset),get(p,ids[k+1]-offset),f);
    return [sample(top),sample(bottom)];
  };
  const atX=(side,x)=>{
    const sign=side?-1:1,offset=side?6692:0;
    let k=0;while(k<11&&sign*p[(top[k+1]-offset)*3]<sign*x)k++;
    const a=p[(top[k]-offset)*3],b=p[(top[k+1]-offset)*3];
    const f=Math.abs(b-a)>1e-9?(x-a)/(b-a):0;
    return lids(side,k+clamp(f,0,1));
  };
  const lashBottom=[[6837,6834,6831,6828,6825,6820,6817,6814,6811,6808],[53,50,47,44,41,36,33,30,27,24]];
  const lidEdge=(side,x,ids)=>{
    const sign=side?-1:1;let k=0;
    while(k+2<ids.length&&sign*p[ids[k+1]*3]<sign*x)k++;
    const a=get(p,ids[k]),b=get(p,ids[k+1]),t=Math.abs(b[0]-a[0])>1e-9?clamp((x-a[0])/(b[0]-a[0]),0,1):0;
    return mix(a,b,t);
  };
  const lashRoot=(side,x)=>{
    const root=lidEdge(side,x,lashTop[side]),[up]=atX(side,x);root[1]+=(up[1]-root[1])*blink;root[2]=Math.max(root[2],up[2]+.00055*scale*blink)+.0015*scale*blink;return root;
  };
  const ocular=(up,down,t,u)=>{
    const v=mix(down,up,t),bulge=Math.max(0,1-((u-.47)/.53)**2);
    v[2]+=((.00024+.00109*bulge*Math.max(0,4*t*(1-t)))*(1-blink)-.0006*blink**8)*scale;
    return [v,unit([(u-.47)*1.7,(t-.5)*.56,1])];
  };
  const irisColor=(x,y,hue)=>{
    const r=Math.hypot(x,y),angle=Math.atan2(y,x);
    const base=hue<0?mix([.36,.21,.085],[.15,.075,.036],-hue):mix([.36,.21,.085],[.10,.36,.42],hue);
    const fiber=Math.sin(angle*67+r*13+Math.sin(angle*17)*.8)*.5+.5;
    const fine=Math.sin(angle*131-r*24)*.5+.5;
    const crypt=Math.sin(angle*29+Math.sin(r*31)*.65)*.5+.5;
    const light=(.57+.32*fiber+.11*fine+.19*crypt)*(.46+.90*smooth(-.47,.78,-y));
    let c=base.map(v=>v*light);
    const collar=(1-smooth(0,.17,Math.abs(r-.51-.075*crypt)))*(.23+.13*fine);
    c=mix(c,[.56,.33,.14],collar*light);
    c=mix(c,[.052,.05,.056],smooth(.77,.97,r)*.95);
    c=mix([.012,.019,.021],c,smooth(.385,.45,r));
    const shine=Math.hypot((x+.32)*.87,(y-.315)*1.13);
    const reflection=.21*(1-smooth(.10,.25,shine))+.79*(1-smooth(.097,.17,shine));
    c=mix(c,[1,.993,.976],reflection);
    const small=1-smooth(.035,.091,Math.hypot(x-.31,y+.37));
    return mix(c,[.75,.86,.92],small*.76);
  };
  const browSkin=(side,u,v)=>{
    const q=clamp(u,0,1)*16,k=Math.min(15,Math.floor(q)),f=q-k;
    const sample=(station,band)=>{
      const [ids,w]=brow[station*3+band],v=[0,0,0],n=[0,0,0],c=[0,0,0];
      for(let i=0;i<3;i++)for(let j=0;j<3;j++){
        v[j]+=p[ids[i+side*3]*3+j]*w[i];n[j]+=normals[ids[i+side*3]*3+j]*w[i];c[j]+=colors[ids[i+side*3]*3+j]*w[i];
      }
      const correction=[0,0,0];
      for(let i=0;i<3;i++){
        const id=ids[i+side*3],point=get(p,id),normal=get(normals,id);
        const d=v.reduce((a,x,j)=>a+(x-point[j])*normal[j],0);
        for(let j=0;j<3;j++)correction[j]-=.5*w[i]*d*normal[j];
      }
      for(let j=0;j<3;j++)v[j]+=correction[j];
      return [v,n,c];
    };
    const b=v<0?0:1,t=v<0?v+1:v;
    const band=s=>{const [a,n,c]=sample(s,b),[d,m,e]=sample(s,b+1);return [mix(a,d,t),mix(n,m,t),mix(c,e,t)];};
    const [a,n,c]=band(k),[b1,m,d]=band(k+1);return [mix(a,b1,f),unit(mix(n,m,f)),mix(c,d,f)];
  };
  const gazeX=values.gaze_x||0,gazeY=values.gaze_y||0,irisSize=values.iris_size||0,irisHue=values.iris_hue||0;
  for(let side=0;side<2;side++){
    const sign=side?-1:1,[inner]=lids(side,0),[outer]=lids(side,12),width=Math.abs(outer[0]-inner[0]);
    const centerX=inner[0]+(outer[0]-inner[0])*.456+gazeX*width*.16;
    const [cu,cd]=atX(side,centerX),centerY=cd[1]+(cu[1]-cd[1])*.525+gazeY*width*.105;
    const radius=width*.265*(1+irisSize*.24);
    for(let i=0;i<=cols;i++){
      const [up,down]=lids(side,i*12/cols),u=(up[0]-inner[0])/(outer[0]-inner[0]);
      for(let j=0;j<=rows;j++){
        const t=1.09*j/rows-.045,[v,n]=ocular(up,down,t,u);n[0]*=sign;
        const shadow=.31*smooth(.46,1,t)+.15*(1-smooth(0,.18,t))+.19*(1-Math.max(0,Math.sin(PI*u)));
        const corner=1-smooth(.04,.26,u)+smooth(.79,1,u);
        const white=[.825-shadow,.821-shadow,.81-shadow*.93];
        const c=mix(white,[.61,.335,.285],corner*.83);
        vertex(v,n,mix(c,[.72,.48,.405],1-smooth(-.01,.069,t)));
      }
    }
    for(let ring=0;ring<=rings;ring++){
      const count=ring?sectors:1;
      for(let j=0;j<count;j++){
        const a=2*PI*j/sectors,r=ring/rings,x=r*Math.cos(a),y=r*Math.sin(a),px=centerX+radius*x,py=centerY+radius*y;
        const [up,down]=atX(side,px),u=(px-inner[0])/(outer[0]-inner[0]);
        const t=clamp((py-down[1])/Math.max(.00003*scale,up[1]-down[1]),-.35,1.35);
        const [v,n]=ocular(up,down,t,u);v[0]=px;v[1]=py;v[2]+=(.000066-.0018*smooth(1,1.18,t)-.0018*(1-smooth(-.18,0,t)))*scale;n[0]*=sign;
        v[2]-=.008*smooth(.86,1,blink)**4*scale;
        const closed=smooth(.9,1,blink);v[2]=v[2]*(1-closed)+(Math.min(cu[2],cd[2])-.01*scale)*closed;
        const closedNormal=unit(mix(n,[0,0,1],closed));
        vertex(v,closedNormal,irisColor(x,y,irisHue));
      }
    }
    const thickness=((values.brow_thickness||0)+1)*.5;
    for(let i=0;i<=64;i++){
      const u=i/64,envelope=(.50+.50*smooth(0,.24,u))*(1-smooth(.70,1,u))**.6;
      for(let j=0;j<=8;j++){
        const v=j/4-1,[root,n,skin]=browSkin(side,u,v*(.46+.53*thickness)*envelope);
        const lift=thickness<.001?-.0008:.00037*(1-v*v)-.00013;
        const p1=root.map((x,k)=>x+n[k]*lift*scale);
        const opacity=(1-smooth(.18,1,Math.abs(v)))*smooth(0,.145,u)*(1-smooth(.88,1,u))*(.67+.25*thickness);
        vertex(p1,n,mix(skin.map(x=>x*.83),[.145,.091,.064],opacity));
      }
    }
    for(let hair=0;hair<108;hair++){
      const row=Math.floor(hair/36),index=hair%36,u=(index+.24+random(hair)*.5)/36,spread=.46+.53*thickness;
      const envelope=(.58+.42*smooth(0,.24,u))*(1-smooth(.7,1,u))**.6,band=row-1;
      const rootV=(band*.46+(random(hair+113)-.5)*.29)*spread*envelope;
      const sweep=smooth(0,.43,u);
      const length=(.67-.6*sweep-.26*band+.2*random(hair+221))*spread*envelope;
      const flow=(.024+.055*sweep)*(.82+.30*random(hair+77))*(1-smooth(.81,1,u));
      for(let step=0;step<=5;step++){
        const t=step/5,v=rootV+length*(t-.43)+.085*Math.sin(PI*t)*envelope,[root,n]=browSkin(side,u+flow*t,v);
        const lift=thickness<.001?-.00065:.00031+.00012*Math.sin(PI*t);
        const half=(.000042+.000065*thickness)*(.55+.45*random(hair+73))*(1-t*.96)*envelope*scale;
        for(const edge of [-1,1]){
          const p1=root.map((x,j)=>x+n[j]*lift*scale);p1[0]+=edge*half*sign*(1-sweep);p1[1]-=edge*half*(.4+.6*sweep);
          vertex(p1,n,mix([.12,.09,.065],[.28,.20,.13],t*.65+random(hair+359)*.16));
        }
      }
    }
    const fullness=((values.lash_length||0)+1)*.5;
    for(let i=0;i<=72;i++){
      const u=.026+.967*i/72,px=inner[0]+(outer[0]-inner[0])*u,root=lashRoot(side,px);
      const envelope=Math.max(0,Math.sin(PI*u))**.61*smooth(.026,.19,u);
      const half=(.00027+.00053*fullness)*envelope*scale;
      for(let j=0;j<=4;j++){
        const t=j/4,v=root.slice();
        v[1]+=(2*t-1.37)*half;
        v[2]+=(.00016+.00022*Math.sin(PI*t))*scale;
        const color=mix([.094,.052,.044],[.46,.275,.19],smooth(.59,1,t));
        vertex(v,unit([sign*(u-.5)*.5,.2,1]),color);
      }
    }
    for(let i=0;i<=72;i++){
      const u=.06+.925*i/72,px=inner[0]+(outer[0]-inner[0])*u,root=lidEdge(side,px,lashBottom[side]);
      const envelope=Math.sqrt(Math.max(0,Math.sin(PI*i/72)))*(1-blink);
      for(let j=0;j<=3;j++){
        const t=j/3,v=root.slice();
        v[1]+=(t-.4)*.00077*envelope*scale;
        v[2]+=(.00017*Math.sin(PI*t)+.00009-.0006*blink)*scale;
        const color=[[.56,.32,.25],[.42,.215,.162],[.83,.605,.51],[.63,.37,.32]][j];
        vertex(v,unit([sign*(u-.5)*.6,.46,1]),color);
      }
    }
    for(let hair=0;hair<48;hair++){
      const u=.10+.85*(hair+.25+.48*random(hair+921))/48,px=inner[0]+(outer[0]-inner[0])*u,root=lashRoot(side,px);
      const envelope=Math.max(0,Math.sin(PI*u))**.65,length=(.00115+.0042*fullness)*envelope*(.78+.22*random(hair+827))*scale;
      for(let step=0;step<=5;step++){
        const t=step/5,half=(.000045+.000087*fullness)*(1-.985*t)*scale;
        for(const edge of [-1,1]){
          const v=root.slice();v[0]+=sign*length*(-.23+1.05*u+.16*random(hair+13))*t+edge*half*sign;
          v[1]+=length*(.16*t+.57*t*t)*(1-.65*blink);
          v[2]+=fullness<.001?-.0007*scale:.00036*scale+length*(.76*t-.28*t*t);
          vertex(v,unit([sign*(u-.5)*.45,.3,1]),mix([.095,.09,.073],[.24,.22,.17],t*.55));
        }
      }
    }
  }
  if(cursor!==p.length)throw new Error('Ocular topology does not match the embedded template');
}

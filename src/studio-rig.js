// World-space bind-to-pose transforms, sharing the Rust CC0 skeleton/weights.
// positions is the original 13,380-point neutral body; source contains all
// 19,158 deformed OBJ points, so helper-based joint placement stays exact.
function solveRig(positions, pose, amount, data, source, values={}) {
  const add=(a,b)=>a.map((x,i)=>x+b[i]),sub=(a,b)=>a.map((x,i)=>x-b[i]);
  const mul=(a,s)=>a.map(x=>x*s),dot=(a,b)=>a[0]*b[0]+a[1]*b[1]+a[2]*b[2];
  const cross=(a,b)=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
  const len=a=>Math.sqrt(dot(a,a)),unit=a=>mul(a,1/Math.max(1e-12,len(a)));
  const mix=(a,b,t)=>add(mul(a,1-t),mul(b,t)),clamp=(x,a,b)=>Math.max(a,Math.min(b,x));
  const ID=[0,0,0,1];
  const qm=(a,b)=>{
    const v=add(add(mul(b.slice(0,3),a[3]),mul(a.slice(0,3),b[3])),cross(a.slice(0,3),b.slice(0,3)));
    return [...v,a[3]*b[3]-dot(a,b)];
  };
  const qr=(q,v)=>{
    const t=mul(cross(q,v),2);
    return add(v,add(mul(t,q[3]),cross(q,t)));
  };
  const axis=(v,degrees)=>{
    const a=degrees*Math.PI/360;
    return [...mul(unit(v),Math.sin(a)),Math.cos(a)];
  };
  const align=(a,b)=>{
    a=unit(a);b=unit(b);const c=clamp(dot(a,b),-1,1);
    if(c<-.999999)return axis(cross(a,Math.abs(a[0])<.9?[1,0,0]:[0,1,0]),180);
    const v=cross(a,b),s=Math.max(1e-12,Math.sqrt(2*(1+c)));
    return [...mul(v,1/s),s*.5];
  };
  const slerp=(a,b,t)=>{
    let c=a.reduce((v,x,i)=>v+x*b[i],0);
    if(c<0){b=b.map(x=>-x);c=-c;}
    let u=1-t,v=t;
    if(c<=.9995){const angle=Math.acos(clamp(c,-1,1));u=Math.sin((1-t)*angle)/Math.sin(angle);v=Math.sin(t*angle)/Math.sin(angle);}
    const q=a.map((x,i)=>x*u+b[i]*v),n=Math.max(1e-12,Math.sqrt(q.reduce((v,x)=>v+x*x,0)));
    return q.map(x=>x/n);
  };
  const direction=(rest,target,t)=>qr(slerp(ID,align(rest,target),t),rest);
  const transformed=(b,p)=>add(qr(b.rotation,sub(p,b.rest)),b.posed);
  const point=(p,i)=>[p[i*3],p[i*3+1],p[i*3+2]];
  const anchors=data.anchors.map(ids=>mul(ids.reduce((v,i)=>add(v,point(source,i)),[0,0,0]),1/ids.length));
  const rest=data.bones.map(b=>anchors[b[2]]),tails=data.bones.map(b=>anchors[b[3]]);
  const bones=data.bones.map((b,i)=>({name:b[0],parent:b[1],rest:rest[i],posed:rest[i].slice(),rotation:ID.slice()}));
  const indices=new Map(bones.map((b,i)=>[b.name,i]));
  const joints=new Uint16Array(data.joints),weights=new Float32Array(data.weights),head=indices.get('head');
  const rig={bones,joints,weights,head};
  amount=Number.isFinite(amount)?clamp(amount,0,1):1;
  pose=pose>=0&&pose<=8?pose:0;
  amount=pose===0?0:amount;amount=amount*amount*(3-2*amount);
  const mirror=Number(values.pose_mirror)===1?-1:1;
  const control=x=>Number.isFinite(Number(x))?clamp(Number(x),-1,1):0;
  const extraYaw=control(values.head_yaw)*55,extraPitch=control(values.head_pitch)*35;
  if(amount===0&&extraYaw===0&&extraPitch===0&&control(values.hand_left)===0&&control(values.hand_right)===0)return rig;
  const index=name=>indices.get(name),get=name=>rest[index(name)];
  const root=get('root'),neck=get('neck01'),mid=mul(add(get('upperleg01.L'),get('upperleg01.R')),.5);
  let top=-Infinity,bottom=Infinity;
  for(let i=1;i<positions.length;i+=3){top=Math.max(top,positions[i]);bottom=Math.min(bottom,positions[i]);}
  const h=top-bottom;
  const config=pose===7?[0,.76,0,-10,0,-18]:pose===8?[-.055,.84,-3,24,12,38]:pose===4?[-.045,.77,-8,15,21,25]:pose===5?[-.068,.985,3,16,8,22]:pose===6?[-.096,.98,25,7,-5,24]:pose===3?[-.055,.985,0,0,0,0]:[0,1,0,0,0,0];
  const [rawOffset,lower,rawLean,rawYaw,rawHipYaw,rawHeadYaw]=config;
  const [offset,lean,yaw,hipYaw,headYaw]=[rawOffset,rawLean,rawYaw,rawHipYaw,rawHeadYaw].map(x=>x*mirror);
  const center=mix(mid,[mid[0]+offset*h,mid[1]*lower,mid[2]],amount);
  const bodyQ=slerp(ID,qm(axis([0,0,1],lean),axis([0,1,0],yaw)),amount),hipQ=axis([0,1,0],hipYaw*amount);
  const qroot=add(center,qr(hipQ,sub(root,mid))),torso=v=>add(qroot,qr(bodyQ,sub(v,root))),qneck=torso(neck);
  const targets=new Map();
  const setSegment=(names,side,a,b,x,y,reference)=>{
    const q=qm(align(qr(reference,sub(b,a)),sub(y,x)),reference);
    for(const stem of names){const name=stem+side;targets.set(name,[add(x,qr(q,sub(get(name),a))),q]);}
  };
  const hinge=(start,end,pole,a,b)=>{
    const line=unit(sub(end,start)),d=clamp(len(sub(end,start)),Math.abs(a-b)+1e-6,a+b-1e-6);
    const along=(a*a-b*b+d*d)/(2*d);
    let normal=sub(pole,mul(line,dot(line,pole)));
    if(len(normal)<1e-6)normal=cross(line,[1,0,0]);
    return add(start,add(mul(line,along),mul(unit(normal),Math.sqrt(Math.max(0,a*a-along*along)))));
  };
  for(const [side,bodySign] of [['.L',1],['.R',-1]]){
    const sign=bodySign*mirror;
    const left=sign>0,sh=get('upperarm01'+side),el=get('lowerarm01'+side),wr=get('wrist'+side);
    const hip=get('upperleg01'+side),knee=get('lowerleg01'+side),ankle=get('foot'+side);
    const foot=sub(tails[index('foot'+side)],ankle);
    let upper,lower,hand;
    if(pose===0){upper=sub(el,sh);lower=sub(wr,el);hand=sub(get('finger3-1'+side),wr);}
    else if(pose===7&&left){upper=[.58,.50,.64];lower=[-.36,.84,.42];hand=[-.18,.94,.28];}
    else if(pose===7){upper=[-.52,-.20,.83];lower=[.14,.08,.99];hand=[.12,.06,.99];}
    else if(pose===8&&left){upper=[.70,.57,.42];lower=[.28,.91,.30];hand=[.04,.98,.20];}
    else if(pose===8){upper=[-.61,-.68,.40];lower=[.42,-.78,.46];hand=[.64,-.54,.55];}
    else if(pose===1){upper=[sign*.84,.53,.10];lower=[sign*.72,.69,.10];hand=[sign*.70,.70,.10];}
    else if(pose===2){upper=[sign*.65,-.74,.17];lower=[sign*.10,.91,.40];hand=[sign*.12,.96,.20];}
    else if(pose===3){upper=[sign*.63,-.65,.30];lower=[-sign*.12,.90,.30];hand=[sign*.10,.96,.20];}
    else if(pose===4&&left){upper=[1,.02,.16];lower=[1,.09,.11];hand=[1,.05,.08];}
    else if(pose===4){upper=[-.65,-.74,.18];lower=[.88,.22,.42];hand=[.94,.12,.31];}
    else if(pose===5&&left){upper=[.94,-.18,.35];lower=[.05,1,.12];hand=[.15,1,.15];}
    else if(pose===5){upper=[-.70,-.68,.14];lower=[-.35,-.90,.25];hand=[-1,-.05,.10];}
    else if(left){upper=[.83,-.48,.32];lower=[.30,.88,.42];hand=[.25,.95,.15];}
    else {upper=[-.38,-.90,.20];lower=[.90,.35,.35];hand=[.88,.50,.12];}
    if(pose!==0){upper[0]*=mirror;lower[0]*=mirror;hand[0]*=mirror;}
    const elevation=Math.asin(unit(upper)[1])-Math.asin(unit(sub(el,sh))[1]);
    const scap=clamp(elevation*180/Math.PI/3,0,30),clav=get('clavicle'+side),clavPos=torso(clav);
    const scapQ=qm(bodyQ,axis([0,0,1],bodySign*scap*amount)),qsh=add(clavPos,qr(scapQ,sub(sh,clav)));
    for(const stem of ['clavicle','shoulder01']){const name=stem+side;targets.set(name,[add(clavPos,qr(scapQ,sub(get(name),clav))),scapQ]);}
    const qel=add(qsh,direction(qr(bodyQ,sub(el,sh)),mul(unit(upper),len(sub(el,sh))),amount));
    const qwr=add(qel,direction(qr(bodyQ,sub(wr,el)),mul(unit(lower),len(sub(wr,el))),amount));
    setSegment(['upperarm01','upperarm02'],side,sh,el,qsh,qel,bodyQ);
    setSegment(['lowerarm01','lowerarm02'],side,el,wr,qel,qwr,bodyQ);
    const foreQ=targets.get('lowerarm01'+side)[1],palmAxis=sub(get('finger3-1'+side),wr);
    const handDir=direction(qr(bodyQ,palmAxis),mul(unit(hand),len(palmAxis)),amount);
    targets.set('wrist'+side,[qwr,qm(align(qr(foreQ,palmAxis),handDir),foreQ)]);
    const qhip=add(center,qr(hipQ,sub(hip,mid))),a=len(sub(knee,hip)),b=len(sub(ankle,knee));
    let qknee,qankle,footQ;
    if(left&&[3,5,6].includes(pose)){
      const [thigh,shin,tip]=pose===3?[[.35,.55,.76],[-.20,-.97,-.12],[0,-.65,.76]]:pose===5?[[.82,.38,.55],[-.28,-.96,-.04],[.55,-.75,.35]]:[[.94,.34,.06],[1,.16,.04],[-.12,.98,.15]];
      thigh[0]*=mirror;shin[0]*=mirror;tip[0]*=mirror;
      qknee=add(qhip,direction(qr(hipQ,sub(knee,hip)),mul(unit(thigh),a),amount));
      qankle=add(qknee,direction(qr(hipQ,sub(ankle,knee)),mul(unit(shin),b),amount));
      footQ=slerp(ID,align(foot,tip),amount);
    }else{
      const dest=pose===4?(left?[mirror*.26*h,ankle[1],.045*h]:[-mirror*.43*h,ankle[1],-.065*h]):pose===7?[bodySign*.24*h,ankle[1],.015*h]:pose===8&&left?[mirror*.12*h,ankle[1],.17*h]:ankle;
      qankle=mix(ankle,dest,amount);
      if(pose===8&&left){
        const pitch=axis([1,0,0],18*amount);
        qankle[1]=0;
        for(let j=0;j<positions.length;j+=3){
          if(positions[j]*bodySign>0&&positions[j+1]<ankle[1]){
            qankle[1]=Math.max(qankle[1],-qr(pitch,sub(point(positions,j/3),ankle))[1]);
          }
        }
      }
      const reach=(a+b)*.9999,dy=qhip[1]-qankle[1],horizontal=[qankle[0]-qhip[0],0,qankle[2]-qhip[2]];
      const maxH=Math.sqrt(Math.max(1e-8,reach*reach-dy*dy));
      if(len(horizontal)>maxH){const v=mul(unit(horizontal),maxH);qankle[0]=qhip[0]+v[0];qankle[2]=qhip[2]+v[2];}
      const line=unit(sub(ankle,hip)),restPole=unit(sub(sub(knee,hip),mul(line,dot(sub(knee,hip),line))));
      const authoredPole=pose===7?[bodySign*.65,0,1]:pose===8?[bodySign*.25,0,1]:pose===4?(left?[mirror,0,.55]:[mirror*.15,0,1]):[.1,0,1];
      qknee=hinge(qhip,qankle,direction(restPole,unit(authoredPole),amount),a,b);
      const turn=pose===4?mirror*(left?60:-35):pose===7?bodySign*18:pose===8&&left?mirror*12:0;
      footQ=qm(axis([0,1,0],turn*amount),axis([1,0,0],pose===8&&left?18*amount:0));
    }
    setSegment(['upperleg01','upperleg02'],side,hip,knee,qhip,qknee,hipQ);
    setSegment(['lowerleg01','lowerleg02'],side,knee,ankle,qknee,qankle,hipQ);
    targets.set('foot'+side,[qankle,footQ]);
  }
  const grip=amount*([2,3,4,6,7].includes(pose)?1:0);
  for(let i=0;i<bones.length;i++){
    const name=bones[i].name,r=rest[i],parent=bones[i].parent;
    let posed,rotation;
    if(name==='root'||name.startsWith('pelvis.')){posed=add(center,qr(hipQ,sub(r,mid)));rotation=hipQ;}
    else if(name.startsWith('spine')||name.startsWith('neck')||name.startsWith('breast.')){posed=torso(r);rotation=bodyQ;}
    else if(name==='head'){posed=add(qneck,qr(bodyQ,sub(r,neck)));rotation=qm(axis([0,0,1],lean*.25*amount),qm(axis([0,1,0],headYaw*amount+extraYaw),axis([1,0,0],extraPitch)));}
    else if(targets.has(name)){[posed,rotation]=targets.get(name);}
    else if(parent!==null){posed=transformed(bones[parent],r);rotation=bones[parent].rotation;}
    else {posed=torso(r);rotation=bodyQ;}
    const manual=control(name.endsWith('.L')?values.hand_left:values.hand_right);
    const fingerGrip=manual>=0?grip+(1-grip)*manual:grip*(1+manual);
    if(name.startsWith('finger')&&(fingerGrip>0||manual<0)){
      const grip=fingerGrip;
      const side=name.slice(-2),digit=Number(name[6]),phalanx=Number(name[8])-1,wristI=index('wrist'+side),wrist=rest[wristI];
      const long=unit(sub(get('finger3-1'+side),wrist)),idx=get('finger2-1'+side),pinky=get('finger5-1'+side),lateral=unit(sub(idx,pinky));
      const palm=mul(unit(cross(long,lateral)),side==='.L'?1:-1),original=sub(tails[i],r);
      let correction;
      if(digit===1){
        const goal=add(add(phalanx===0?idx:mul(add(idx,pinky),.5),mul(palm,h*.009)),mul(long,-h*.006));
        const desired=phalanx===2?add(add(mul(lateral,-.8),mul(long,.2)),mul(palm,.15)):sub(goal,r);
        correction=slerp(ID,align(original,desired),grip);
      }else{
        const curl=axis(cross(long,palm),[68,158,228][phalanx]*grip);
        correction=qm(curl,slerp(ID,align(original,long),grip));
      }
      if(manual<0)correction=slerp(correction,digit===1?ID:align(original,long),-manual);
      rotation=qm(bones[wristI].rotation,correction);
      posed=transformed(bones[parent],r);
    }
    bones[i].posed=posed;bones[i].rotation=rotation;
  }
  // Grounding only needs the vertical row of the skinning matrix.
  const rows=bones.map(({rest,posed,rotation:[x,y,z,w]})=>{
    const a=2*(x*y+z*w), b=1-2*(x*x+z*z), c=2*(y*z-x*w);
    return [a,b,c,posed[1]-a*rest[0]-b*rest[1]-c*rest[2]];
  });
  let floor=Infinity;
  for(let i=0;i<positions.length/3;i++){
    let y=0;
    for(let k=4*i;k<4*i+4;k++)if(weights[k]){
      const r=rows[joints[k]];
      y+=weights[k]*(r[0]*positions[i*3]+r[1]*positions[i*3+1]+r[2]*positions[i*3+2]+r[3]);
    }
    floor=Math.min(floor,y);
  }
  if(Number.isFinite(floor))for(const b of bones)b.posed=[b.posed[0],b.posed[1]-floor,b.posed[2]];
  return rig;
}

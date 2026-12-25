// Skin the editor's bind-space vertices with the same four-influence palette as glTF.
function skinStudio(out,rig,edges,clothing) {
  const count=out.positions.length/3;
  const joints=new Uint16Array(count*4),weights=new Float32Array(count*4);
  joints.set(rig.joints);weights.set(rig.weights);
  const mask=new Uint8Array(out.eyeStart);
  if(clothing.covered.length)mask.set(clothing.covered);
  for(let ii=0;ii<edges.length;ii++){
    const [a,b]=edges[ii], id=13380+ii;
    mask[id]=mask[a]&mask[b];
    if(joints[4*a]===joints[4*b] && weights[4*a]===1 && weights[4*b]===1){
      joints[id*4]=joints[a*4];weights[id*4]=1;continue;
    }
    const sum=new Map();
    for(const point of [a,b])for(let k=4*point;k<4*point+4;k++){
      if(weights[k]>0)sum.set(joints[k],Math.fround((sum.get(joints[k])||0)+weights[k]));
    }
    const top=Array.from(sum).sort((a,b)=>b[1]-a[1]||a[0]-b[0]).slice(0,4);
    const mass=top.reduce((s,x)=>s+x[1],0);
    for(let k=0;k<top.length;k++){joints[id*4+k]=top[k][0];weights[id*4+k]=top[k][1]/mass;}
  }
  if(clothing.anchors.length){
    const f=out.bodyIndices;
    const t=new Uint32Array(f.length);
    let m=0;
    for(let k=0;k<f.length;k+=3){
      if(mask[f[k]]&&mask[f[k+1]]&&mask[f[k+2]])continue;
      t[m++]=f[k]; t[m++]=f[k+1]; t[m++]=f[k+2];
    }
    out.bodyIndices=t.subarray(0,m);
  }
  for(let i=out.eyeStart;i<out.garmentStart;i++){joints[4*i]=rig.head;weights[4*i]=1;}
  for(let i=0;i<clothing.anchors.length;i++){
    const a=clothing.anchors[i];
    for(let k=0;k<4;k++){
      const ix=4*(i+out.garmentStart)+k;
      joints[ix]=joints[a*4+k];weights[ix]=weights[a*4+k];
    }
  }
  out.palette=clothing.palette;
  out.rig=rig;out.joints=joints;out.weights=weights;
  out.bind=out.positions;out.bindNormals=out.normals;
  poseStudio(out);
}
function poseStudio(out) {
  const {rig,values,joints,weights}=out;
  const count=out.bind.length/3;
  out.positions=out.bind.slice();out.normals=out.bindNormals.slice();
  if((values.pose && values.pose_amount!==0)||values.head_yaw||values.head_pitch||values.hand_left||values.hand_right){
    const matrices=rig.bones.map(({rest,posed,rotation})=>{
      const [x,y,z,w]=rotation;
      const r=[1-2*(y*y+z*z),2*(x*y-w*z),2*(x*z+w*y),
        2*(x*y+w*z),1-2*(x*x+z*z),2*(y*z-w*x),
        2*(x*z-w*y),2*(y*z+w*x),1-2*(x*x+y*y)];
      for(let k=0;k<3;k++)r.push(posed[k]-r[k*3]*rest[0]-r[k*3+1]*rest[1]-r[k*3+2]*rest[2]);
      return r;
    });
    const p=out.bind,n=out.bindNormals;
    for(let i=0;i<count;i++){
      const j=3*i;
      let x=0,y=0,z=0,nx=0,ny=0,nz=0;
      for(let k=i*4;k<i*4+4;k++){
        const weight=weights[k];if(!weight)continue;
        const m=matrices[joints[k]];
        x+=weight*(m[0]*p[j]+m[1]*p[j+1]+m[2]*p[j+2]+m[9]);
        y+=weight*(m[3]*p[j]+m[4]*p[j+1]+m[5]*p[j+2]+m[10]);
        z+=weight*(m[6]*p[j]+m[7]*p[j+1]+m[8]*p[j+2]+m[11]);
        nx+=weight*(m[0]*n[j]+m[1]*n[j+1]+m[2]*n[j+2]);
        ny+=weight*(m[3]*n[j]+m[4]*n[j+1]+m[5]*n[j+2]);
        nz+=weight*(m[6]*n[j]+m[7]*n[j+1]+m[8]*n[j+2]);
      }
      out.positions[j]=x;out.positions[j+1]=y;out.positions[j+2]=z;
      const length=Math.sqrt(nx*nx+ny*ny+nz*nz);
      if(length>1e-9){out.normals[j]=nx/length;out.normals[j+1]=ny/length;out.normals[j+2]=nz/length;}
    }
  }
}

function bindStudio(doc,mesh,parts,append,rigData,sequence) {
  const {bones}=mesh.rig;
  const inverse=new Float32Array(bones.length*16);
  const rotationProduct=([x,y,z,w],[u,v,k,t])=>[w*u+x*t+y*k-z*v,w*v-x*k+y*t+z*u,w*k+x*v-y*u+z*t,w*t-x*u-y*v-z*k];
  function normalized(q){const norm=Math.hypot(...q);return q.map(v=>v/norm);}
  function local(bone,all){
    if(bone.parent===null || bone.parent<0)return [bone.posed,normalized(bone.rotation)];
    const parent=all[bone.parent], [x,y,z,w]=parent.rotation;
    const v=bone.posed.map((v,k)=>v-parent.posed[k]);
    const q=[-x,-y,-z,w];
    const tr=rotationProduct(rotationProduct(q,[...v,0]),parent.rotation);
    return [tr.slice(0,3),normalized(rotationProduct(q,bone.rotation))];
  }
  for(const [i,part] of parts.entries()){
    const attrs=doc.meshes[0].primitives[i].attributes;
    attrs.JOINTS_0=append(mesh.joints.subarray(part.start*4,part.end*4),'VEC4',34962);
    attrs.WEIGHTS_0=append(mesh.weights.subarray(part.start*4,part.end*4),'VEC4',34962);
  }
  bones.forEach((bone,i)=>{
    const [translation,rotation]=local(bone,bones);
    const [x,y,z]=bone.rest;
    inverse.set([1,0,0,0,0,1,0,0,0,0,1,0,-x,-y,-z,1],16*i);
    doc.nodes.push({name:bone.name,translation,rotation});
    if(bone.parent===null||bone.parent<0)doc.scenes[0].nodes.push(i+1);
    else (doc.nodes[bone.parent+1].children??=[]).push(i+1);
  });
  doc.skins=[{name:'NuwaCraft',inverseBindMatrices:append(inverse,'MAT4'),joints:bones.map((_,i)=>i+1)}];
  doc.nodes[0].skin=0;
  doc.cameras=[{name:'InkPose front',type:'orthographic',orthographic:{xmag:1.2,ymag:1.2,znear:.01,zfar:10}}];
  doc.scenes[0].nodes.push(doc.nodes.length);doc.nodes.push({name:'Front',camera:0,translation:[0,1.02,4]});
  const {pose,pose_amount:amount,outfit}=mesh.values;
  const feet=[];
  for(const side of ['L','R']){
    let position;
    const isFoot=bones.map(b=>b.name.endsWith('.'+side)&&/^(foot|toe)/.test(b.name));
    for(let j=0;j<13380;j++)if(isFoot[mesh.joints[j*4]]&&(!position||mesh.positions[j*3+1]<position[1]))position=Array.from(mesh.positions.subarray(j*3,j*3+3));
    if(position)feet.push({side,position,support:Math.abs(position[1])<.004});
  }
  const outside=mesh.positions.some((v,i)=>i%3===0?Math.abs(v)>1.2:i%3===1&&(v<-.18||v>2.22));
  const camera={width:1000,height:1000,span:2.4,center:[0,1.02,0],near:.01,far:10,outside,
    layout:'column-major',view:[1,0,0,0,0,1,0,0,0,0,1,0,0,-1.02,-4,1],
    projection:[1/1.2,0,0,0,0,1/1.2,0,0,0,0,-2/9.99,0,0,0,-10.01/9.99,1]};
  doc.extras={nuwacraft:{version:'1.0.0',mirror:mesh.values.pose_mirror,headYaw:mesh.values.head_yaw,headPitch:mesh.values.head_pitch,handLeft:mesh.values.hand_left,handRight:mesh.values.hand_right,pose,amount,outfit,garmentPaletteSrgb:mesh.palette,frame:pose&&amount?8:0,seconds:pose&&amount?1:0,
    hand:[2,3,4,6,7].includes(pose)&&amount?'closing':'open',units:'m',up:'+Y',front:'+Z',jointSpace:'world',orientation:'xyzw',
    joints:bones.map(({name,rest,posed,rotation})=>({name,rest,position:posed,orientation:rotation})),feet,camera}};
  if(!pose||!amount)return;
  const frames=[],order=[0];
  doc.extras.nuwacraft.sequence=sequence||[pose];
  for(const id of doc.extras.nuwacraft.sequence){
    const offset=frames.length;
    for(let i=0;i<=8;i++)frames.push(solveRig(mesh.original,id,amount*i/8,rigData,mesh.source,mesh.values).bones);
    order.push(...[1,2,3,4,5,6,7,8,8,7,6,5,4,3,2,1,0].map(i=>i+offset));
  }
  const input=append(Float32Array.from(order,(_,i)=>i*.125),'SCALAR');
  doc.accessors[input].min=[0];doc.accessors[input].max=[(order.length-1)*.125];
  const channels=[],samplers=[];
  for(let i=0;i<bones.length;i++){
    const transforms=order.map(k=>local(frames[k][i],frames[k]));
    for(const [index,path] of ['translation','rotation'].entries()){
      const output=append(new Float32Array(transforms.flatMap(pair=>Array.from(pair[index]))),index?'VEC4':'VEC3');
      channels.push({sampler:samplers.length,target:{node:i+1,path}});samplers.push({input,output,interpolation:'LINEAR'});
    }
  }
  doc.animations=[{name:'NuwaCraft motion',channels,samplers}];
}

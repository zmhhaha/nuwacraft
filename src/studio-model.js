// The input is the embedded GLB plus sparse, unscaled endpoint deltas.
function makeStudio(data) {
  const raw = s => Uint8Array.from(atob(s), c=>c.charCodeAt(0)).buffer;
  const glb=raw(data.base), jsonLength=new DataView(glb).getUint32(12,true);
  const template=JSON.parse(new TextDecoder().decode(new Uint8Array(glb,20,jsonLength)));
  const bin=glb.slice(28+jsonLength);
  const [v,n,t,eyeV,eyeN,eyeC,eyeT,bodyC]=template.bufferViews;
  const bodyInitial=new Float64Array(raw(data.origin));
  const bodyComponents=bodyInitial.length;
  const components=bodyComponents+eyeV.byteLength/4;
  const bodyTriangles=new Uint32Array(bin,t.byteOffset||0,t.byteLength/4);
  const eyeTriangles=new Uint32Array(bin,eyeT.byteOffset||0,eyeT.byteLength/4);
  const styles=data.styles.map(([points,indices])=>({samples:new Float32Array(raw(points)),triangles:new Uint32Array(raw(indices))}));
  function fitHair(out,from,samples,scale,values){
    const mm=scale*0.001, p=out.positions;
    const width=p[7702*3]/(75.21*mm);
    const front=p[251*3+2]/mm-147.27, back=p[962*3+2]/mm+39.1;
    const smooth=x=>{x=Math.min(1,Math.max(0,x));return x*x*(3-2*x)};
    const volume=values.hair_volume??0, c=values.hair_color??0;
    const tint=c<0?[.205+.125*c,.134+.068*c,.101+.027*c]:[.205+.285*c,.134+.137*c,.101+.051*c];
    for(let i=0,j=from*3;i<samples.length;i+=10,j+=3){
      const x=samples[i]+volume*samples[i+3],y=samples[i+1]+volume*samples[i+4],z=samples[i+2]+volume*samples[i+5];
      p[j]=x*mm*width; p[j+1]=p[881*3+1]+y*mm;
      p[j+2]=mm*(z+front*smooth((z-62)/70)+back*smooth((49-z)/70));
      const nx=samples[i+6]/width,ny=samples[i+7],nz=samples[i+8],len=Math.sqrt(nx*nx+ny*ny+nz*nz);
      out.normals[j]=nx/len;out.normals[j+1]=ny/len;out.normals[j+2]=nz/len;
      for(let k=0;k<3;k++)out.colors[j+k]=tint[k]*samples[i+9];
    }
  }
  const skin=new Float32Array(bin,bodyC.byteOffset,bodyC.byteLength/4).map(x=>Math.pow(x,1/2.2));
  const unpack=table=>Object.entries(table).map(([k,pair])=>[k,pair.map(text=>{
    const bytes=raw(text);
    return {ids:new Uint32Array(bytes),d:new Float32Array(bytes)};
  })]);
  const morphs=unpack(data.targets), tints=unpack(data.tints);
  function apply(p,targets,values){
    for(const [k,pair] of targets){
      const weight=values[k];
      if(!weight)continue;
      const {ids,d}=pair[weight>0?1:0];
      for(let j=0;j<ids.length;j+=2)p[ids[j]]+=Math.abs(weight)*d[j+1];
    }
  }
  function shape(values){
    const p=new Float32Array(components),normals=new Float32Array(components);
    const colors=new Float32Array(components);
    const local=bodyInitial.slice(); colors.set(skin);
    apply(local,morphs,values);
    apply(colors,tints,values);
    for(let i=0;i<bodyComponents;i++)colors[i]=Math.min(1,Math.max(0.015,colors[i]));
    let floor=Infinity,top=-Infinity;
    // Height and ground are properties of the body, never of the ocular surfaces.
    for(let j=1;j<bodyComponents;j+=3){floor=Math.min(floor,local[j]);top=Math.max(top,local[j]);}
    const height=(values.height_cm??166.589)/100,scale=height/(top-floor);
    for(let i=0;i<bodyComponents;i+=3){
      p[i]=local[i]*scale;p[i+1]=(local[i+1]-floor)*scale;p[i+2]=local[i+2]*scale;
    }
    for(let i=0;i<bodyTriangles.length;i+=3){
      const a=bodyTriangles[i]*3,b=bodyTriangles[i+1]*3,c=bodyTriangles[i+2]*3;
      const x=p[b]-p[a],y=p[b+1]-p[a+1],z=p[b+2]-p[a+2];
      const u=p[c]-p[a],v=p[c+1]-p[a+1],w=p[c+2]-p[a+2];
      const nx=y*w-z*v,ny=z*u-x*w,nz=x*v-y*u;
      for(let j=0;j<3;j++){
        const k=bodyTriangles[i+j]*3;
        normals[k]+=nx;normals[k+1]+=ny;normals[k+2]+=nz;
      }
    }
    for(let i=0;i<bodyComponents;i+=3){
      const len=Math.sqrt(normals[i]**2+normals[i+1]**2+normals[i+2]**2)||1;
      normals[i]/=len;normals[i+1]/=len;normals[i+2]/=len;
    }
    fitEyes(p,normals,colors,bodyComponents,scale,values);
    const softness=values.skin_softness??0, hair=styles[values.hair_style??0];
    const body=refineSurface(p,normals,colors,bodyTriangles,scale,height,softness);
    const eyeStart=body.positions.length/3,hairStart=eyeStart+eyeV.byteLength/12;
    const join=(first,rest)=>{
      const result=new Float32Array(hairStart*3+hair.samples.length/10*3);
      result.set(first); result.set(rest.subarray(bodyComponents),first.length);
      return result;
    };
    const triangles=new Uint32Array(body.triangles.length+eyeTriangles.length+hair.triangles.length);
    triangles.set(body.triangles);
    for(let j=0;j<eyeTriangles.length;j++)triangles[body.triangles.length+j]=eyeStart+eyeTriangles[j];
    for(let j=0;j<hair.triangles.length;j++)triangles[body.triangles.length+eyeTriangles.length+j]=hairStart+hair.triangles[j];
    const out={positions:join(body.positions,p),normals:join(body.normals,normals),colors:join(body.colors,colors),
      triangles,eyeStart,hairStart,scale,height,softness,bodyIndices:body.triangles,hairIndices:hair.triangles};
    fitHair(out,hairStart,hair.samples,scale,values);
    return out;
  }
  function exportGLB(mesh){
    const doc=JSON.parse(JSON.stringify(template));
    const chunks=[];
    let size=0;
    doc.bufferViews=[];doc.accessors=[];
    function append(values,semantic){
      const index=chunks.length,indices=semantic==='indices';
      doc.bufferViews.push({buffer:0,byteOffset:size,byteLength:values.byteLength,target:indices?34963:34962});
      const accessor={bufferView:index,componentType:indices?5125:5126,count:values.length/(indices?1:3),type:indices?'SCALAR':'VEC3'};
      if(semantic==='POSITION'){
        accessor.min=[Infinity,Infinity,Infinity]; accessor.max=[-Infinity,-Infinity,-Infinity];
        for(let j=0;j<values.length;j++){
          const k=j%3;
          accessor.min[k]=Math.min(accessor.min[k],values[j]);accessor.max[k]=Math.max(accessor.max[k],values[j]);
        }
      }
      doc.accessors.push(accessor);chunks.push(values);size+=values.byteLength;
    }
    const eyes=mesh.eyeStart*3,hair=mesh.hairStart*3;
    const linear=mesh.colors.map(x=>Math.pow(x,2.2));
    append(mesh.positions.subarray(0,eyes),'POSITION');
    append(mesh.normals.subarray(0,eyes),'NORMAL');
    append(mesh.bodyIndices,'indices');
    append(mesh.positions.subarray(eyes,hair),'POSITION');
    append(mesh.normals.subarray(eyes,hair),'NORMAL');
    append(linear.subarray(eyes,hair),'COLOR_0');
    append(eyeTriangles,'indices');
    append(linear.subarray(0,eyes),'COLOR_0');
    if(mesh.hairIndices.length){
      append(mesh.positions.subarray(hair),'POSITION');
      append(mesh.normals.subarray(hair),'NORMAL');
      append(linear.subarray(hair),'COLOR_0');
      append(mesh.hairIndices,'indices');
      doc.meshes[0].primitives.push({attributes:{POSITION:8,NORMAL:9,COLOR_0:10},indices:11,material:2});
      doc.materials.push({name:'Sculpted hair',doubleSided:true,pbrMetallicRoughness:{metallicFactor:0,roughnessFactor:.52}});
    }
    doc.buffers[0].byteLength=size;
    const text=new TextEncoder().encode(JSON.stringify(doc));
    const padded=new Uint8Array((text.length+3)&~3).fill(32);padded.set(text);
    const header=new Uint32Array([0x46546c67,2,28+padded.length+size,padded.length,0x4e4f534a]);
    return new Blob([header,padded,new Uint32Array([size,0x004e4942]),...chunks],{type:'model/gltf-binary'});
  }
  function readCard(text){
    const card=JSON.parse(text);
    const matches=(obj,keys)=>obj && typeof obj==='object' && !Array.isArray(obj) &&
      Object.keys(obj).length===keys.length && keys.every(k=>Object.hasOwn(obj,k));
    if(!matches(card,['asset_pack','evaluator_version','locked','name','schema_version','values']) ||
        !matches(card.asset_pack,['id','digest']) || card.asset_pack.id!=='mh-reference' ||
        typeof card.name!=='string' || !card.name.trim() || Array.from(card.name).length>80)throw Error('Invalid card');
    const params=data.catalog.parameters;
    const schemas=[
      [1,'0.1','bca0ce43e537e9dc6d50eceb8cbb16ba69fb796065293adfb99dbe8276fb46d5',['shoulder_width','nose_width']],
      [2,'0.2','5ebc57cabe3fbade4a6fdfa581b3b55dab287ce51ebe4e208a1d414f2c1fb797',data.legacyKeys],
      [3,'0.2.1','cc06e51f227b2d5dd06f66806dcbf3314bfd49536348849e3c3f3b4b80124a02',data.v021Keys],
      [4,'0.2.2',data.pack,data.v022Keys],
      [5,'0.2.3',data.pack,params.map(p=>p.name)]
    ];
    const schema=schemas.find(([version,evaluator,digest])=>version===card.schema_version &&
      evaluator===card.evaluator_version && digest===card.asset_pack.digest);
    if(!schema || !matches(card.values,schema[3]) || !Array.isArray(card.locked) ||
        new Set(card.locked).size!==card.locked.length || card.locked.some(k=>!schema[3].includes(k)))throw Error('Invalid schema');
    const values={};
    for(const p of params){
      const value=Object.hasOwn(card.values,p.name)?card.values[p.name]:p.default;
      if(!Number.isFinite(value)||value<p.min||value>p.max||(p.type==='integer'&&!Number.isInteger(value)))throw Error('Invalid parameter');
      values[p.name]=value;
    }
    return {name:card.name,values,locked:card.locked,migrated:card.schema_version!==5};
  }
  return {shape,exportGLB,readCard};
}

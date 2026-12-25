// The input is the embedded GLB plus sparse, unscaled endpoint deltas.
function makeStudio(data) {
  const raw = s => Uint8Array.from(atob(s), c=>c.charCodeAt(0)).buffer;
  const glb=raw(data.base), jsonLength=new DataView(glb).getUint32(12,true);
  const template=JSON.parse(new TextDecoder().decode(new Uint8Array(glb,20,jsonLength)));
  const bin=glb.slice(28+jsonLength);
  const [v,n,t,eyeV,eyeN,eyeC,eyeT,bodyC]=template.bufferViews;
  const bodyInitial=new Float64Array(raw(data.origin));
  const bodyComponents=data.bodyIds.length*3;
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
  const defaults=Object.fromEntries(data.catalog.parameters.map(p=>[p.name,p.default]));
  // Changing the pose only needs fresh bone transforms. Keep the bind mesh and
  // its material ranges, weights and exact (pre-subdivision) body for playback.
  const staticKeys=data.catalog.parameters.filter(p=>p.group!=='pose').map(p=>p.name);
  let cached=null;
  function shape(values){
    values={...defaults,...values};
    if(cached && staticKeys.every(k=>cached.values[k]===values[k])){
      const rig=solveRig(cached.original,values.pose,values.pose_amount,data.rig,cached.source,values);
      const out={...cached,rig,values};
      poseStudio(out);
      return out;
    }
    const p=new Float32Array(components),normals=new Float32Array(components);
    const colors=new Float32Array(components);
    const local=bodyInitial.slice(); colors.set(skin);
    apply(local,morphs,values);
    apply(colors,tints,values);
    for(let i=0;i<bodyComponents;i++)colors[i]=Math.min(1,Math.max(0.015,colors[i]));
    let floor=Infinity,top=-Infinity;
    // Height and ground are properties of the body, never of the ocular surfaces.
    for(const id of data.bodyIds){const y=local[3*id+1];floor=Math.min(floor,y);top=Math.max(top,y);}
    const height=(values.height_cm??166.589)/100,scale=height/(top-floor);
    const source=new Float32Array(local.length);
    for(let i=0;i<source.length;i+=3){
      source[i]=local[i]*scale;source[i+1]=(local[i+1]-floor)*scale;source[i+2]=local[i+2]*scale;
    }
    for(let i=0;i<data.bodyIds.length;i++){
      const j=data.bodyIds[i]*3;p[i*3]=source[j];p[i*3+1]=source[j+1];p[i*3+2]=source[j+2];
    }
    const original=p.slice(0,bodyComponents);
    const rig=solveRig(original,values.pose,values.pose_amount,data.rig,source,values);
    applyExpression(p,colors,scale,values,data.expression);
    normals.fill(0);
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
    const clothing=dress(p.subarray(0,bodyComponents),normals.subarray(0,bodyComponents),colors.subarray(0,bodyComponents),bodyTriangles,scale,height,values,data.wardrobe);
    fitEyes(p,normals,colors,bodyComponents,scale,values);
    const softness=values.skin_softness??0, hair=styles[values.hair_style??0];
    const body=refineSurface(p,normals,colors,bodyTriangles,scale,height,softness);
    const eyeStart=body.positions.length/3,hairStart=eyeStart+eyeV.byteLength/12;
    const garmentStart=hairStart+hair.samples.length/10;
    const join=(first,rest,garment)=>{
      const result=new Float32Array(garmentStart*3+garment.length);
      result.set(first); result.set(rest.subarray(bodyComponents),first.length);result.set(garment,garmentStart*3);
      return result;
    };
    const out={positions:join(body.positions,p,clothing.positions),normals:join(body.normals,normals,clothing.normals),colors:join(body.colors,colors,clothing.colors),
      eyeStart,hairStart,garmentStart,scale,height,softness,values,source,original,bodyIndices:body.triangles,hairIndices:hair.triangles,garmentIndices:clothing.triangles};
    fitHair(out,hairStart,hair.samples,scale,values);
    skinStudio(out,rig,body.edges,clothing);
    const parts=[{name:'body',start:0,end:eyeStart,indices:out.bodyIndices},{name:'eyes',start:eyeStart,end:hairStart,indices:eyeTriangles}];
    if(hair.triangles.length)parts.push({name:'hair',start:hairStart,end:garmentStart,indices:hair.triangles});
    if(clothing.triangles.length)parts.push({name:'garment',start:garmentStart,end:out.positions.length/3,indices:clothing.triangles});
    const triangles=new Uint32Array(parts.reduce((n,part)=>n+part.indices.length,0));
    let cursor=0;
    for(const part of parts)for(let j=0;j<part.indices.length;j++)triangles[cursor++]=part.start+part.indices[j];
    out.triangles=triangles;out.parts=parts;
    cached=out;
    return out;
  }
  function exportGLB(mesh,sequence=null){
    if(sequence!==null){
      if(!Array.isArray(sequence)||!sequence.length||sequence.length>8||sequence.some(p=>!Number.isInteger(p)||p<1||p>8))throw Error('Invalid sequence');
      mesh=shape({...mesh.values,pose:sequence[0],pose_amount:1});
    }
    const doc=JSON.parse(JSON.stringify(template));
    const chunks=[];
    let size=0;
    doc.bufferViews=[];doc.accessors=[];
    function append(values,type,target=0,bounds=false){
      const index=chunks.length;
      const view={buffer:0,byteOffset:size,byteLength:values.byteLength};
      if(target)view.target=target;
      doc.bufferViews.push(view);
      const componentType=values instanceof Uint16Array?5123:values instanceof Uint32Array?5125:5126;
      const count=values.length/({SCALAR:1,VEC3:3,VEC4:4,MAT4:16})[type];
      const accessor={bufferView:index,componentType,count,type};
      if(bounds){
        accessor.min=[Infinity,Infinity,Infinity]; accessor.max=[-Infinity,-Infinity,-Infinity];
        for(let j=0;j<values.length;j++){
          const k=j%3;
          accessor.min[k]=Math.min(accessor.min[k],values[j]);accessor.max[k]=Math.max(accessor.max[k],values[j]);
        }
      }
      doc.accessors.push(accessor);chunks.push(values);size+=values.byteLength;return index;
    }
    const linear=mesh.colors.map(x=>Math.pow(x,2.2));
    const primitives=doc.meshes[0].primitives=[];doc.materials=[];
    for(const [i,part] of mesh.parts.entries()){
      const a=part.start*3,b=part.end*3;
      const attributes={POSITION:append(mesh.bind.subarray(a,b),'VEC3',34962,true),NORMAL:append(mesh.bindNormals.subarray(a,b),'VEC3',34962)};
      if(i)attributes.COLOR_0=append(linear.subarray(a,b),'VEC3',34962);
      const indices=append(part.indices,'SCALAR',34963);
      primitives.push({attributes,indices,material:i});
      const roughnessFactor=({body:.78,eyes:.55,hair:.52,garment:.92})[part.name];
      doc.materials.push({name:part.name,doubleSided:i!==0,pbrMetallicRoughness:{metallicFactor:0,roughnessFactor}});
      if(i===1)primitives[0].attributes.COLOR_0=append(linear.subarray(0,mesh.eyeStart*3),'VEC3',34962);
    }
    bindStudio(doc,mesh,mesh.parts,append,data.rig,sequence);
    doc.buffers[0].byteLength=size;
    const text=new TextEncoder().encode(JSON.stringify(doc));
    const padded=new Uint8Array((text.length+3)&~3).fill(32);padded.set(text);
    const header=new Uint32Array([0x46546c67,2,28+padded.length+size,padded.length,0x4e4f534a]);
    return new Blob([header,padded,new Uint32Array([size,0x004e4942]),...chunks],{type:'model/gltf-binary'});
  }
  function makeCard(name,weights,locked) {
    const values={...weights},morphs={};
    for(const p of data.catalog.parameters){
      if(!p.morph?.external) continue;
      if(values[p.name]!==0 || locked.includes(p.name)) morphs[p.name]=p.morph.sha256;
      else delete values[p.name];
    }
    const asset_pack={id:'mh-reference',digest:data.pack};
    if(Object.keys(morphs).length)asset_pack.morphs=morphs;
    return {schema_version:9,evaluator_version:'2.0.0',name,values,locked,asset_pack};
  }
  function readCard(text){
    const card=JSON.parse(text);
    const matches=(obj,keys)=>obj && typeof obj==='object' && !Array.isArray(obj) &&
      Object.keys(obj).length===keys.length && keys.every(k=>Object.hasOwn(obj,k));
    if(!matches(card,['asset_pack','evaluator_version','locked','name','schema_version','values']) ||
        !(matches(card.asset_pack,['id','digest']) || (card.schema_version===9 && matches(card.asset_pack,['id','digest','morphs']))) || card.asset_pack.id!=='mh-reference' ||
        typeof card.name!=='string' || !card.name.trim() || Array.from(card.name).length>80)throw Error('Invalid card');
    const params=data.catalog.parameters;
    const refs=card.asset_pack.morphs??{};
    if(typeof refs!=='object'||Array.isArray(refs)||card.asset_pack.morphs===null)throw Error('Invalid Morph metadata');
    const required=params.filter(p=>!p.morph?.external || Object.hasOwn(refs,p.name)).map(p=>p.name);
    for(const [id,hash] of Object.entries(refs)){
      if(!params.some(p=>p.name===id&&p.morph?.external&&p.morph.sha256===hash))throw Error('Missing or changed Morph: '+id);
    }
    const schemas=[
      [1,'0.1','bca0ce43e537e9dc6d50eceb8cbb16ba69fb796065293adfb99dbe8276fb46d5',['shoulder_width','nose_width']],
      [2,'0.2','5ebc57cabe3fbade4a6fdfa581b3b55dab287ce51ebe4e208a1d414f2c1fb797',data.legacyKeys],
      [3,'0.2.1','cc06e51f227b2d5dd06f66806dcbf3314bfd49536348849e3c3f3b4b80124a02',data.v021Keys],
      [4,'0.2.2','cc06e51f227b2d5dd06f66806dcbf3314bfd49536348849e3c3f3b4b80124a02',data.v022Keys],
      [5,'0.2.3','cc06e51f227b2d5dd06f66806dcbf3314bfd49536348849e3c3f3b4b80124a02',data.v023Keys],
      [6,'0.5.0','cc06e51f227b2d5dd06f66806dcbf3314bfd49536348849e3c3f3b4b80124a02',data.v05Keys],
      [7,'1.0.0','cc06e51f227b2d5dd06f66806dcbf3314bfd49536348849e3c3f3b4b80124a02',data.v10Keys],
      [8,'1.2.0',data.pack,data.v12Keys],
      [9,'2.0.0',data.pack,required]
    ];
    const schema=schemas.find(([version,evaluator,digest])=>version===card.schema_version &&
      evaluator===card.evaluator_version && digest===card.asset_pack.digest);
    if(!schema || !matches(card.values,schema[3]) || !Array.isArray(card.locked) ||
        new Set(card.locked).size!==card.locked.length || card.locked.some(k=>!schema[3].includes(k)))throw Error('Invalid schema');
    const values={};
    for(const p of params){
      const value=Object.hasOwn(card.values,p.name)?card.values[p.name]:p.default;
      if(!Number.isFinite(value)||value<p.min||value>p.max||(p.type==='integer'&&!Number.isInteger(value)))throw Error('Invalid parameter');
      if(card.schema_version<7 && ((p.name==='pose'&&value>6)||(p.name==='hair_style'&&value>3)))throw Error('Invalid legacy range');
      values[p.name]=value;
    }
    return {name:card.name,values,locked:card.locked,migrated:card.schema_version!==9};
  }
  return {shape,exportGLB,readCard,makeCard};
}

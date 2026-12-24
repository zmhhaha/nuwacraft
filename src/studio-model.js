// The input is the embedded GLB plus sparse, unscaled endpoint deltas.
function makeStudio(data) {
  const raw = s => Uint8Array.from(atob(s), c=>c.charCodeAt(0)).buffer;
  const glb=raw(data.base), jsonLength=new DataView(glb).getUint32(12,true);
  const template=JSON.parse(new TextDecoder().decode(new Uint8Array(glb,20,jsonLength)));
  const bin=glb.slice(28+jsonLength);
  const [v,n,t,eyeV,eyeN,eyeC,eyeT]=template.bufferViews;
  const bodyInitial=new Float32Array(bin,v.byteOffset||0,v.byteLength/4);
  const bodyComponents=bodyInitial.length, eyeStart=bodyComponents/3;
  const eyeInitial=eyeV?new Float32Array(bin,eyeV.byteOffset||0,eyeV.byteLength/4):new Float32Array(0);
  const initial=new Float32Array(bodyComponents+eyeInitial.length);
  initial.set(bodyInitial);initial.set(eyeInitial,bodyComponents);
  const bodyTriangles=new Uint32Array(bin,t.byteOffset||0,t.byteLength/4);
  const eyeTriangles=eyeT?new Uint32Array(bin,eyeT.byteOffset||0,eyeT.byteLength/4):new Uint32Array(0);
  const triangles=new Uint32Array(bodyTriangles.length+eyeTriangles.length);
  triangles.set(bodyTriangles);
  for(let i=0;i<eyeTriangles.length;i++)triangles[bodyTriangles.length+i]=eyeTriangles[i]+eyeStart;
  const eyeNormals=eyeN?new Float32Array(bin,eyeN.byteOffset||0,eyeN.byteLength/4):new Float32Array(0);
  const colors=new Float32Array(initial.length);
  if(eyeC){
    const linear=new Float32Array(bin,eyeC.byteOffset||0,eyeC.byteLength/4);
    for(let i=0;i<linear.length;i++)colors[bodyComponents+i]=Math.pow(Math.max(0,linear[i]),1/2.2);
  }
  const targets=Object.entries(data.targets).map(([k,pair])=>[k,pair.map(text=>{
    const bytes=raw(text);
    return {ids:new Uint32Array(bytes),d:new Float32Array(bytes)};
  })]);
  function shape(values){
    const p=new Float32Array(initial),normals=new Float32Array(p.length);
    for(const [k,pair] of targets){
      const weight=values[k];
      if(!weight)continue;
      const {ids,d}=pair[weight>0?1:0];
      for(let j=0;j<ids.length;j+=2)p[ids[j]]+=Math.abs(weight)*d[j+1];
    }
    let floor=Infinity,top=-Infinity;
    // Height and ground are properties of the body, never of the ocular surfaces.
    for(let j=1;j<bodyComponents;j+=3){floor=Math.min(floor,p[j]);top=Math.max(top,p[j]);}
    const height=(values.height_cm??166.589)/100,scale=height/(top-floor);
    for(let i=0;i<p.length;i+=3){
      p[i]*=scale;p[i+1]=(p[i+1]-floor)*scale;p[i+2]*=scale;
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
    normals.set(eyeNormals,bodyComponents);
    return {positions:p,normals,triangles,colors,eyeStart,scale,height};
  }
  function exportGLB(mesh){
    const doc=JSON.parse(JSON.stringify(template));
    const copy=bin.slice(0);
    function write(view,source){
      if(source.length!==view.byteLength/4)throw new Error('GLB view length mismatch');
      new Float32Array(copy,view.byteOffset||0,source.length).set(source);
    }
    function positions(accessor,view,source){
      write(view,source);
      const bounds=doc.accessors[accessor];
      bounds.min=[Infinity,Infinity,Infinity];bounds.max=[-Infinity,-Infinity,-Infinity];
      for(let i=0;i<source.length;i++){
        const axis=i%3,x=source[i];
        bounds.min[axis]=Math.min(bounds.min[axis],x);bounds.max[axis]=Math.max(bounds.max[axis],x);
      }
    }
    positions(0,v,mesh.positions.subarray(0,bodyComponents));
    write(n,mesh.normals.subarray(0,bodyComponents));
    if(eyeV){
      positions(3,eyeV,mesh.positions.subarray(bodyComponents));
      write(eyeN,mesh.normals.subarray(bodyComponents));
    }
    // Local index buffers and linear-RGB COLOR_0 remain byte-exact from the template.
    const text=new TextEncoder().encode(JSON.stringify(doc));
    const padded=new Uint8Array((text.length+3)&~3).fill(32);padded.set(text);
    const header=new Uint32Array([0x46546c67,2,28+padded.length+copy.byteLength,padded.length,0x4e4f534a]);
    return new Blob([header,padded,new Uint32Array([copy.byteLength,0x004e4942]),copy],{type:'model/gltf-binary'});
  }
  return {shape,exportGLB};
}

// The input is the embedded GLB plus sparse, unscaled endpoint deltas.
function makeStudio(data) {
  const raw = s => Uint8Array.from(atob(s), c=>c.charCodeAt(0)).buffer;
  const glb=raw(data.base), jsonLength=new DataView(glb).getUint32(12,true);
  const template=JSON.parse(new TextDecoder().decode(new Uint8Array(glb,20,jsonLength)));
  const bin=glb.slice(28+jsonLength);
  const [v,n,t]=template.bufferViews;
  const initial=new Float32Array(bin,v.byteOffset,v.byteLength/4);
  const triangles=new Uint32Array(bin,t.byteOffset,t.byteLength/4);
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
    for(let j=1;j<p.length;j+=3){floor=Math.min(floor,p[j]);top=Math.max(top,p[j]);}
    const height=values.height_cm/100,scale=height/(top-floor);
    for(let i=0;i<p.length;i+=3){
      p[i]*=scale;p[i+1]=(p[i+1]-floor)*scale;p[i+2]*=scale;
    }
    for(let i=0;i<triangles.length;i+=3){
      const a=triangles[i]*3,b=triangles[i+1]*3,c=triangles[i+2]*3;
      const x=p[b]-p[a],y=p[b+1]-p[a+1],z=p[b+2]-p[a+2];
      const u=p[c]-p[a],v=p[c+1]-p[a+1],w=p[c+2]-p[a+2];
      const nx=y*w-z*v,ny=z*u-x*w,nz=x*v-y*u;
      for(let j=0;j<3;j++){
        const k=triangles[i+j]*3;
        normals[k]+=nx;normals[k+1]+=ny;normals[k+2]+=nz;
      }
    }
    for(let i=0;i<p.length;i+=3){
      const len=Math.sqrt(normals[i]**2+normals[i+1]**2+normals[i+2]**2)||1;
      normals[i]/=len;normals[i+1]/=len;normals[i+2]/=len;
    }
    return {positions:p,normals,triangles,scale,height};
  }
  function exportGLB(mesh){
    const doc=JSON.parse(JSON.stringify(template)),bounds=doc.accessors[0];
    bounds.min=[Infinity,Infinity,Infinity];bounds.max=[-Infinity,-Infinity,-Infinity];
    mesh.positions.forEach((x,i)=>{
      const a=i%3;
      bounds.min[a]=Math.min(bounds.min[a],x);bounds.max[a]=Math.max(bounds.max[a],x);
    });
    const copy=bin.slice(0);
    new Float32Array(copy,v.byteOffset,mesh.positions.length).set(mesh.positions);
    new Float32Array(copy,n.byteOffset,mesh.normals.length).set(mesh.normals);
    const text=new TextEncoder().encode(JSON.stringify(doc));
    const padded=new Uint8Array((text.length+3)&~3).fill(32);padded.set(text);
    const header=new Uint32Array([0x46546c67,2,28+padded.length+copy.byteLength,padded.length,0x4e4f534a]);
    return new Blob([header,padded,new Uint32Array([copy.byteLength,0x004e4942]),copy],{type:'model/gltf-binary'});
  }
  return {shape,exportGLB};
}

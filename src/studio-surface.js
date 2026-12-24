// Keep constants, sorted edge IDs and numerical operations in sync with surface.rs.
// Classification uses pinned neutral IDs; deformed coordinates never choose topology.
const surfaceHeadRanges=[
  [0,1354],[1366,1367],[1375,1377],[1385,1387],[1395,1398],[1451,1454],
  [1460,1470],[1478,1501],[1503,1505],[1510,1522],[1537,1547],[1552,1558],
  [1601,1604],[3687,3754],[4847,4898],[5049,5770],[6756,8046],[8058,8059],
  [8067,8069],[8077,8079],[8087,8090],[8139,8142],[8148,8157],[8164,8185],
  [8187,8189],[8194,8205],[8217,8226],[8230,8236],[8273,8276],[10355,10421],
  [11465,11516],[11667,12367],[13352,13379]
];
const surfacePlans=new WeakMap();
function refineSurface(p,normals,colors,bodyTriangles,scale,height,softness){
  const body=13380,components=body*3;
  const smooth=x=>{const t=Math.min(1,Math.max(0,x));return t*t*(3-2*t);};
  const dot=(v,i,w,j)=>v[i]*w[j]+v[i+1]*w[j+1]+v[i+2]*w[j+2];
  function normalize(v,i){
    const length=Math.sqrt(dot(v,i,v,i));
    if(length<=1e-20){v[i]=0;v[i+1]=0;v[i+2]=1;}
    else for(let k=0;k<3;k++)v[i+k]/=length;
  }
  let plan=surfacePlans.get(bodyTriangles);
  if(!plan){
    const head=new Uint8Array(body),selected=new Set();
    for(const [a,b] of surfaceHeadRanges)head.fill(1,a,b+1);
    const key=(a,b)=>Math.min(a,b)*body+Math.max(a,b);
    for(let t=0;t<bodyTriangles.length;t+=3){
      for(let k=0;k<3;k++){
        const a=bodyTriangles[t+k],b=bodyTriangles[t+(k+1)%3];
        if(head[a]&&head[b])selected.add(key(a,b));
      }
    }
    const keys=Array.from(selected).sort((a,b)=>a-b),edges=keys.map(k=>[Math.floor(k/body),k%body]);
    const ids=new Map(keys.map((k,i)=>[k,body+i]));
    const triangles=[];
    for(let t=0;t<bodyTriangles.length;t+=3){
      const [a,b,c]=bodyTriangles.subarray(t,t+3);
      const d=ids.get(key(a,b)),e=ids.get(key(b,c)),f=ids.get(key(c,a));
      const mask=(d===undefined?0:1)|(e===undefined?0:2)|(f===undefined?0:4);
      switch(mask){
        case 0:triangles.push(a,b,c);break;
        case 1:triangles.push(a,d,c,d,b,c);break;
        case 2:triangles.push(b,e,a,e,c,a);break;
        case 4:triangles.push(c,f,b,f,a,b);break;
        case 3:triangles.push(b,e,d,a,d,c,d,e,c);break;
        case 6:triangles.push(c,f,e,b,e,a,e,f,a);break;
        case 5:triangles.push(a,d,f,c,f,b,f,d,b);break;
        case 7:triangles.push(a,d,f,b,e,d,c,f,e,d,e,f);break;
      }
    }
    plan={head,edges,triangles:new Uint32Array(triangles)};
    surfacePlans.set(bodyTriangles,plan);
  }
  const {head,edges,triangles}=plan;
  const original=new Float64Array(components);
  original.set(normals.subarray(0,components));
  for(let i=0;i<components;i+=3)normalize(original,i);
  let filtered=original.slice();
  const sigma2=(0.018*scale)**2;
  const weights=new Float64Array(edges.length);
  for(let j=0;j<edges.length;j++){
    const [a,b]=edges[j].map(i=>i*3);
    const x=p[b]-p[a],y=p[b+1]-p[a+1],z=p[b+2]-p[a+2];
    weights[j]=Math.exp(-(x*x+y*y+z*z)/sigma2)*Math.max(0,dot(original,a,original,b))**8;
  }
  for(let pass=0;pass<2;pass++){
    const sum=filtered.slice(),mass=new Float64Array(body).fill(1);
    for(let j=0;j<edges.length;j++){
      const [a,b]=edges[j],weight=weights[j];
      for(let k=0;k<3;k++){
        sum[a*3+k]+=filtered[b*3+k]*weight;
        sum[b*3+k]+=filtered[a*3+k]*weight;
      }
      mass[a]+=weight;mass[b]+=weight;
    }
    const next=filtered.slice();
    for(let i=0;i<body;i++)if(head[i]){
      for(let k=0;k<3;k++)next[i*3+k]=filtered[i*3+k]*0.28+sum[i*3+k]/mass[i]*0.72;
      normalize(next,i*3);
    }
    filtered=next;
  }
  const positions=new Float32Array((body+edges.length)*3);
  const outNormals=new Float32Array(positions.length),outColors=new Float32Array(positions.length);
  positions.set(p.subarray(0,components));
  outNormals.set(normals.subarray(0,components));outColors.set(colors.subarray(0,components));
  const strength=0.22+0.30*(Math.min(1,Math.max(-1,softness??0))+1);
  const fourth=x=>{const a=x*x;return a*a;};
  const spot=(x,y)=>Math.exp(-(fourth(x)+fourth(y)));
  for(let i=0;i<body;i++)if(head[i]){
    const j=i*3,x=Math.abs(p[j])/scale,h=(height-p[j+1])/scale,z=p[j+2]/scale;
    const nose=spot(x/0.027,(h-0.158)/0.043),mouth=spot(x/0.032,(h-0.188)/0.022);
    const socket=spot((x-0.032)/0.026,(h-0.114)/0.020);
    const amount=strength*smooth((0.290-h)/0.055)*smooth((z-0.065)/0.050)*
      (1-0.90*Math.max(nose,mouth,socket));
    if(amount>0){
      const v=Array.from({length:3},(_,k)=>original[j+k]*(1-amount)+filtered[j+k]*amount);
      const length=Math.sqrt(v[0]*v[0]+v[1]*v[1]+v[2]*v[2]);
      for(let k=0;k<3;k++)outNormals[j+k]=v[k]/length;
    }
  }
  for(let j=0;j<edges.length;j++){
    const [a,b]=edges[j].map(i=>i*3),id=(body+j)*3;
    const delta=[p[b]-p[a],p[b+1]-p[a+1],p[b+2]-p[a+2]];
    const bend=0.125*smooth((dot(original,a,original,b)-0.35)/0.55);
    const x=dot(delta,0,original,a)*bend,y=dot(delta,0,original,b)*bend;
    const v=Array.from({length:3},(_,k)=>outNormals[a+k]+outNormals[b+k]);
    const length=Math.sqrt(v[0]*v[0]+v[1]*v[1]+v[2]*v[2]);
    for(let k=0;k<3;k++){
      positions[id+k]=(p[a+k]+p[b+k])*0.5-original[a+k]*x+original[b+k]*y;
      outNormals[id+k]=length<=1e-20?(k===2?1:0):v[k]/length;
      outColors[id+k]=(colors[a+k]+colors[b+k])*0.5;
    }
  }
  return {positions,normals:outNormals,colors:outColors,triangles,edges};
}

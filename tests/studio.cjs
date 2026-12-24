// Node 20+ verifies the offline model against the Rust CLI, without a browser.
const fs = require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict'), {execFileSync}=require('node:child_process');
const qa=path.resolve(__dirname,'../output/qa022');fs.mkdirSync(qa,{recursive:true});
const binary=path.resolve(process.argv[2]),dir=fs.mkdtempSync(path.join(qa,'studio-'));
const run=(...args)=>execFileSync(binary,args,{cwd:dir});
async function test(){
  run('demo','gallery.html');
  const html=fs.readFileSync(path.join(dir,'gallery.html'),'utf8');
  const data=JSON.parse(html.match(/^const data=(.*);$/m)[1]);
  // Use the scripts embedded in this binary's generated HTML: source files can
  // change while an independently copied build is under test.
  const start=html.indexOf('\n',html.indexOf('const data='))+1;
  const end=html.indexOf('function drawMesh(',start);
  assert(start>0&&end>start,'embedded studio model and renderer found');
  const model=new Function('data',html.slice(start,end)+'\nreturn makeStudio(data)')(data);
  const parse=b=>{
    const length=b.readUInt32LE(12);
    const doc=JSON.parse(b.subarray(20,20+length).toString());
    return {doc,bin:b.subarray(28+length)};
  };
  const view=(glb,index)=>{
    const accessor=glb.doc.accessors[index],v=glb.doc.bufferViews[accessor.bufferView];
    const offset=(v.byteOffset||0)+(accessor.byteOffset||0);
    const components=accessor.type==='VEC3'?3:1;
    return glb.bin.subarray(offset,offset+accessor.count*components*4);
  };
  const baseGLB=parse(Buffer.from(data.base,'base64'));
  assert.equal(baseGLB.doc.accessors.length,8,'body color accessor added after existing accessors');
  const pack=data.catalog,base=Object.fromEntries(pack.parameters.map(p=>[p.name,p.default]));
  const card={schema_version:3,evaluator_version:'0.2.1',asset_pack:{id:'mh-reference',digest:data.pack},
    name:'丹枫',locked:['eye_size'],values:Object.fromEntries(data.v021Keys.map(key=>[key,pack.presets[1].values[key]]))};
  const decode=card=>model.readCard(JSON.stringify(card));
  assert.deepEqual(decode(card),{name:card.name,values:{...base,...card.values},locked:card.locked,migrated:true});
  assert.throws(()=>decode({...card,locked:['iris_size']}));
  assert.throws(()=>decode({...card,values:{...card.values,lip_tint:0}}));
  const current={...card,schema_version:4,evaluator_version:'0.2.2',values:pack.presets[0].values};
  assert.deepEqual(decode(current).values,current.values);
  assert.throws(()=>decode({...current,values:{...current.values,skin_tone:null}}));
  assert.throws(()=>decode({...current,asset_pack:{id:'mh-reference',digest:'unknown'}}));
  const cases=pack.presets.map(p=>({...base,...p.values}));
  cases.push(base);
  const added=['gaze_x','gaze_y','iris_size','iris_hue','brow_thickness','lash_length','skin_tone','skin_warmth','lip_tint'];
  for(const key of added)for(const value of [-1,1])cases.push({...base,[key]:value});
  for(let i=0;i<4;i++){
    const fields={...base,height_cm:[145,192,166.589,181.1][i]};
    for(const [j,key] of Object.keys(fields).entries()){
      if(key!=='height_cm')fields[key]=i<2?(i===1?1:-1):Math.cos(i+j);
    }
    cases.push(fields);
  }
  let max=0,maxNormal=0,maxColor=0,worstNormal='',worstColor='';
  for(const fields of cases){
    run('render','test','--values',...Object.entries(fields).map(([k,v])=>k+'='+v));
    const ref=fs.readFileSync(path.join(dir,'test','model.glb'));
    const mesh=model.shape(fields);
    const buf=Buffer.from(await model.exportGLB(mesh).arrayBuffer());
    const expected=parse(ref),actual=parse(buf);
    assert.equal(expected.bin.length,actual.bin.length);
    assert.equal(mesh.eyeStart,expected.doc.accessors[0].count);
    assert.equal(mesh.positions.length/3,mesh.eyeStart+expected.doc.accessors[3].count);
    for(const primitive of expected.doc.meshes[0].primitives){
      const index=primitive.attributes.POSITION,a=view(expected,index),b=view(actual,index);
      assert.equal(a.length,b.length);
      for(let i=0;i<a.length;i+=4){
        const delta=Math.abs(a.readFloatLE(i)-b.readFloatLE(i));
        assert(delta<0.000002,'position accessor '+index+' delta '+delta+' at '+i);
        max=Math.max(delta,max);
      }
      const bounds=actual.doc.accessors[index];
      for(let i=0;i<b.length;i+=4){
        const axis=(i/4)%3,x=b.readFloatLE(i);
        assert(x>=bounds.min[axis]&&x<=bounds.max[axis],'export bounds contain every position');
      }
    }
    // Topology is fixed; normals and colors change and must match the Rust evaluator.
    for(const index of [2,6])assert(view(expected,index).equals(view(actual,index)),'index accessor '+index+' differs');
    for(const index of [1,4,5,7]){
      const a=view(expected,index),b=view(actual,index);
      assert.equal(a.length,b.length);
      for(let i=0;i<a.length;i+=4){
        const delta=Math.abs(a.readFloatLE(i)-b.readFloatLE(i));
        assert(Number.isFinite(delta),'nonfinite accessor '+index+' at '+i);
        if(index===1||index===4){if(delta>maxNormal){maxNormal=delta;worstNormal='accessor '+index+' byte '+i+' case '+JSON.stringify(fields);}}
        else if(delta>maxColor){maxColor=delta;worstColor='accessor '+index+' byte '+i+' case '+JSON.stringify(fields);}
      }
    }
    const bodyIndices=view(actual,2),eyeIndices=view(actual,6),linearColors=view(actual,5);
    for(let i=0;i<eyeIndices.length;i+=4)assert.equal(mesh.triangles[bodyIndices.length/4+i/4],eyeIndices.readUInt32LE(i)+mesh.eyeStart);
    for(let i=0;i<linearColors.length;i+=4)assert(Math.abs(mesh.colors[mesh.eyeStart*3+i/4]-Math.pow(linearColors.readFloatLE(i),1/2.2))<1e-7);
    if(process.argv[3]&&fields.height_cm===185)fs.writeFileSync(process.argv[3],buf);
  }
  // Exercise ocular vertex colors through the CPU renderer, without a browser.
  const uiStart=html.indexOf('const $=id=>',end);
  assert(uiStart>end,'embedded studio UI found');
  const rendererStart=html.lastIndexOf('const nuwaRasterCache',end);
  assert(rendererStart>=start,'embedded renderer cache found');
  const renderer=html.slice(rendererStart,uiStart);
  const draw=new Function(renderer+'\nreturn drawMesh')();
  let image;
  const context={createImageData:(w,h)=>({data:new Uint8ClampedArray(w*h*4)}),putImageData:i=>{image=i.data;}};
  const canvas={width:64,height:64,getContext:()=>context};
  draw(canvas,{positions:new Float32Array([-.3,.65,0,.3,.65,0,0,1.25,0]),normals:new Float32Array([0,0,1,0,0,1,0,0,1]),triangles:new Uint32Array([0,1,2]),colors:new Float32Array([1,0,0,1,0,0,1,0,0]),eyeStart:0,scale:1,height:1.66589},0,false);
  assert(image.some((value,index)=>index%4===3&&value),'ocular triangle rendered');
  for(let i=0;i<image.length;i+=4)if(image[i+3]){assert(image[i]>0);assert.equal(image[i+1],0);assert.equal(image[i+2],0);}
  console.log(cases.length,'studio samples. Max errors: positions metres',max,'normals',maxNormal,'linear colors',maxColor);
  // Recomputed normals amplify sub-micrometre position rounding at tiny triangles.
  assert(maxNormal<0.001,'normal delta '+maxNormal+' '+worstNormal);
  assert(maxColor<0.00005,'color delta '+maxColor+' '+worstColor);
}
test().finally(()=>fs.rmSync(dir,{recursive:true,force:true}));

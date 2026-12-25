// Node 20+ verifies the offline model against the Rust CLI, without a browser.
const fs = require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict'), {execFileSync}=require('node:child_process');
const qa=path.resolve(__dirname,'../output/qa10');fs.mkdirSync(qa,{recursive:true});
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
  assert.equal(baseGLB.doc.meshes[0].primitives.length,2);
  assert.equal(baseGLB.doc.accessors[0].count,13380);
  const pack=data.catalog,base=Object.fromEntries(pack.parameters.map(p=>[p.name,p.default]));
  const card={schema_version:3,evaluator_version:'0.2.1',asset_pack:{id:'mh-reference',digest:data.pack},
    name:'丹枫',locked:['eye_size'],values:Object.fromEntries(data.v021Keys.map(key=>[key,pack.presets[1].values[key]]))};
  const decode=card=>model.readCard(JSON.stringify(card));
  assert.deepEqual(decode(card),{name:card.name,values:{...base,...card.values},locked:card.locked,migrated:true});
  assert.throws(()=>decode({...card,locked:['iris_size']}));
  assert.throws(()=>decode({...card,values:{...card.values,lip_tint:0}}));
  const legacyCards=[
    {...card,schema_version:1,evaluator_version:'0.1',asset_pack:{id:'mh-reference',digest:'bca0ce43e537e9dc6d50eceb8cbb16ba69fb796065293adfb99dbe8276fb46d5'},values:{shoulder_width:0.2,nose_width:-0.4},locked:['nose_width']},
    {...card,schema_version:2,evaluator_version:'0.2',asset_pack:{id:'mh-reference',digest:'5ebc57cabe3fbade4a6fdfa581b3b55dab287ce51ebe4e208a1d414f2c1fb797'},values:Object.fromEntries(data.legacyKeys.map(k=>[k,pack.presets[1].values[k]])),locked:['face_width']},
    card,
    {...card,schema_version:4,evaluator_version:'0.2.2',values:Object.fromEntries(data.v022Keys.map(k=>[k,pack.presets[1].values[k]]))}
  ];
  for(const old of legacyCards)assert.deepEqual(decode(old),{name:old.name,values:{...base,...old.values},locked:old.locked,migrated:true});
  const legacy5={...card,schema_version:5,evaluator_version:'0.2.3',values:Object.fromEntries([...data.v022Keys,'hair_style','hair_volume','hair_color','skin_softness'].map(k=>[k,base[k]]))};
  assert.deepEqual(decode(legacy5),{name:legacy5.name,values:{...base,...legacy5.values},locked:legacy5.locked,migrated:true});
  const legacy6={...card,schema_version:6,evaluator_version:'0.5.0',values:Object.fromEntries(data.v05Keys.map(k=>[k,base[k]]))};
  assert.deepEqual(decode(legacy6),{name:legacy6.name,values:{...base,...legacy6.values},locked:legacy6.locked,migrated:true});
  for(const [key,value] of [['hair_style',4],['pose',7]])assert.throws(()=>decode({...legacy6,values:{...legacy6.values,[key]:value}}));
  const v12Keys=['orbital_rim','malar_arch','cheek_hollow','jaw_angle','chin_taper','nasal_root'];
  const morphFace=['midface_length','orbital_depth','cheek_lift','nose_profile','lip_profile','jaw_contour'];
  const morphBody=['shoulder_slope','deltoids','upper_arm_shape','pectorals','back_v','core_definition','quadriceps','calf_shape'];
  const morphKeys=[...morphFace,...morphBody];
  const legacy7={...card,schema_version:7,evaluator_version:'1.0.0',values:Object.fromEntries(Object.entries(base).filter(([k])=>![...v12Keys,...morphKeys].includes(k)))};
  assert.deepEqual(decode(legacy7),{name:legacy7.name,values:{...base,...legacy7.values},locked:legacy7.locked,migrated:true});
  const legacy8={...card,schema_version:8,evaluator_version:'1.2.0',values:Object.fromEntries(Object.entries(base).filter(([k])=>!morphKeys.includes(k)))};
  legacy8.values.orbital_rim=.4; legacy8.locked=['orbital_rim'];
  assert.deepEqual(decode(legacy8),{name:legacy8.name,values:{...base,...legacy8.values},locked:legacy8.locked,migrated:true});
  const current={...card,schema_version:9,evaluator_version:'2.0.0',values:{...base,...pack.presets[0].values}};
  assert.deepEqual(decode(current),{name:current.name,values:current.values,locked:current.locked,migrated:false});
  for(const value of [-1,0.5,2.5,5])assert.throws(()=>decode({...current,values:{...current.values,hair_style:value}}));
  for(const key of ['hair_volume','hair_color','skin_softness'])for(const value of [-1.01,1.01])assert.throws(()=>decode({...current,values:{...current.values,[key]:value}}));
  assert.throws(()=>decode({...current,values:{...current.values,skin_tone:null}}));
  assert.throws(()=>decode({...current,asset_pack:{id:'mh-reference',digest:'unknown'}}));
  assert.equal(pack.parameters.length,104);
  assert.deepEqual(pack.parameters.slice(-14).map(p=>p.name),morphKeys);
  for(const key of morphKeys){const p=pack.parameters.find(p=>p.name===key);assert.deepEqual([p.group,p.min,p.max,p.default,p.morph.external],[morphFace.includes(key)?'face':'body',-1,1,0,false]);for(const value of [-1.01,1.01])assert.throws(()=>decode({...current,values:{...current.values,[key]:value}}));}
  assert.deepEqual(pack.parameters.slice(-20,-14).map(p=>p.name),v12Keys);
  for(const key of v12Keys){const p=pack.parameters.find(p=>p.name===key);assert.deepEqual([p.group,p.min,p.max,p.default],['face',-1,1,0]);for(const value of [-1.01,1.01])assert.throws(()=>decode({...current,values:{...current.values,[key]:value}}));}
  assert.deepEqual(pack.presets.map(p=>p.id),['willow','ember','stone','willow_face','ember_face','stone_face','jade','lark','peak']);
  assert(pack.presets.slice(-2).every(p=>p.scope==='full'));
  assert.equal(data.v05Keys.length,71);
  const bodyKeys=['neck_width','chest_width','waist_width','hip_width','arm_girth','thigh_girth','calf_girth','torso_depth'];
  for(const preset of pack.presets.filter(p=>p.scope==='full'))for(const key of bodyKeys)assert(key in preset.values);
  for(const preset of pack.presets.filter(p=>p.scope==='face'))assert(Object.keys(preset.values).length>=60);
  const seqMesh=model.shape({...base,pose_mirror:1,head_yaw:.4,hand_left:.6,hand_right:-.3});
  const seq=parse(Buffer.from(await model.exportGLB(seqMesh,[4,7,6]).arrayBuffer()));
  assert.equal(seq.doc.animations.length,1);
  for(const sampler of seq.doc.animations[0].samplers){assert.equal(seq.doc.accessors[sampler.input].count,52);assert.equal(seq.doc.accessors[sampler.output].count,52);}
  for(const key of bodyKeys)for(const value of [-1,1])assert.notDeepEqual(Array.from(model.shape({...base,[key]:value}).positions),Array.from(model.shape(base).positions),key);
  const cases=pack.presets.map(p=>({...base,...p.values}));
  cases.push(base);
  for(const key of ['blink','jaw_open','smile','brow_mood','pose_amount','cloth_color'])for(const value of (['smile','brow_mood','cloth_color'].includes(key)?[-1,1]:[0,1]))cases.push({...base,[key]:value});
  for(const pose of [1,2,3,4,5,6,7,8])for(const outfit of [0,1,2])cases.push({...base,pose,outfit,hair_style:pose%5});
  const added=['gaze_x','gaze_y','iris_size','iris_hue','brow_thickness','lash_length','skin_tone','skin_warmth','lip_tint'];
  for(const key of added)for(const value of [-1,1])cases.push({...base,[key]:value});
  for(const key of v12Keys)for(const value of [-1,1]){assert.notDeepEqual(Array.from(model.shape({...base,[key]:value}).positions),Array.from(model.shape(base).positions),key);cases.push({...base,[key]:value});}
  for(const key of morphKeys)for(const value of [-1,1]){assert.notDeepEqual(Array.from(model.shape({...base,[key]:value}).positions),Array.from(model.shape(base).positions),key);cases.push({...base,[key]:value});}
  cases.push({...base,...Object.fromEntries(morphKeys.map((key,i)=>[key,i%2?.7:-.6])),orbital_rim:.3,shoulder_width:-.4});
  cases.push({...base,orbital_rim:.7,malar_arch:-.5,cheek_hollow:.6,jaw_angle:-.4,chin_taper:.8,nasal_root:-.3});
  for(const key of bodyKeys)for(const value of [-1,1])cases.push({...base,[key]:value});
  for(const key of ['head_yaw','head_pitch','hand_left','hand_right'])for(const value of [-1,1])cases.push({...base,pose:7,pose_mirror:1,[key]:value});
  for(const style of [1,2,3,4])for(const volume of [-1,0,1])for(const color of [-1,1])cases.push({...base,hair_style:style,hair_volume:volume,hair_color:color});
  for(const value of [-1,1])cases.push({...base,skin_softness:value,hair_style:2});
  for(let i=0;i<4;i++){
    const fields={...base,height_cm:[145,192,166.589,181.1][i]};
    for(const [j,key] of Object.keys(fields).entries()){
      if(key==='hair_style')fields[key]=i;
      else if(key==='pose')fields[key]=i;
      else if(key==='outfit')fields[key]=i%3;
      else if(key==='pose_mirror')fields[key]=i%2;
      else if(['blink','jaw_open','pose_amount'].includes(key))fields[key]=i%2;
      else if(key!=='height_cm')fields[key]=i<2?(i===1?1:-1):Math.cos(i+j);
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
    assert.equal(expected.bin.length,actual.bin.length,JSON.stringify(fields));
    assert.equal(expected.doc.skins[0].joints.length,163);
    assert.equal(actual.doc.skins[0].joints.length,163);
    assert.equal(expected.doc.nodes.length,165);
    assert.equal(expected.doc.cameras.length,1);
    for(const key of ['version','pose','amount','outfit','frame','seconds','hand'])assert.equal(actual.doc.extras.nuwacraft[key],expected.doc.extras.nuwacraft[key]);
    for(const doc of [expected.doc,actual.doc]) {
      for(const p of doc.meshes[0].primitives)assert(['JOINTS_0','WEIGHTS_0'].every(k=>k in p.attributes));
      if(fields.pose && fields.pose_amount){assert.equal(doc.animations[0].channels.length,326);for(const sampler of doc.animations[0].samplers){assert.equal(doc.accessors[sampler.input].count,18);assert.equal(doc.accessors[sampler.output].count,18);}}
      else assert.equal(doc.animations,undefined);
    }
    assert.equal(mesh.eyeStart,expected.doc.accessors[0].count);
    assert.equal(mesh.hairStart,mesh.eyeStart+expected.doc.accessors[3].count);
    assert.equal(mesh.bind.length,mesh.positions.length);
    assert.equal(expected.doc.meshes[0].primitives.length,2+(fields.hair_style?1:0)+(fields.outfit?1:0));
    assert.equal(actual.doc.meshes[0].primitives.length,2+(fields.hair_style?1:0)+(fields.outfit?1:0));
    assert.deepEqual(actual.doc.meshes[0].primitives.map(p=>({attributes:p.attributes,indices:p.indices})),expected.doc.meshes[0].primitives.map(p=>({attributes:p.attributes,indices:p.indices})));
    assert.deepEqual(Object.fromEntries(Object.entries(expected.doc.meshes[0].primitives[0].attributes).filter(([k])=>!['JOINTS_0','WEIGHTS_0'].includes(k))),{POSITION:0,NORMAL:1,COLOR_0:7});
    assert.deepEqual(Object.fromEntries(Object.entries(expected.doc.meshes[0].primitives[1].attributes).filter(([k])=>!['JOINTS_0','WEIGHTS_0'].includes(k))),{POSITION:3,NORMAL:4,COLOR_0:5});
    if(fields.hair_style){assert.deepEqual(Object.fromEntries(Object.entries(expected.doc.meshes[0].primitives[2].attributes).filter(([k])=>!['JOINTS_0','WEIGHTS_0'].includes(k))),{POSITION:8,NORMAL:9,COLOR_0:10});assert.equal(expected.doc.meshes[0].primitives[2].indices,11);}
    for(const primitive of expected.doc.meshes[0].primitives){
      const index=primitive.attributes.POSITION,a=view(expected,index),b=view(actual,index);
      assert.equal(a.length,b.length);
      for(let i=0;i<a.length;i+=4){
        const delta=Math.abs(a.readFloatLE(i)-b.readFloatLE(i));
        assert(delta<0.000002,'position accessor '+index+' delta '+delta+' at '+i+' case '+JSON.stringify(fields));
        max=Math.max(delta,max);
      }
      const bounds=actual.doc.accessors[index];
      for(let i=0;i<b.length;i+=4){
        const axis=(i/4)%3,x=b.readFloatLE(i);
        assert(x>=bounds.min[axis]&&x<=bounds.max[axis],'export bounds contain every position');
      }
    }
    // Topology is fixed; normals and colors change and must match the Rust evaluator.
    for(const index of expected.doc.meshes[0].primitives.map(p=>p.indices))assert(view(expected,index).equals(view(actual,index)),'index accessor '+index+' differs');
    for(const index of expected.doc.meshes[0].primitives.flatMap(p=>[p.attributes.NORMAL,p.attributes.COLOR_0])){
      const a=view(expected,index),b=view(actual,index);
      assert.equal(a.length,b.length);
      for(let i=0;i<a.length;i+=4){
        const delta=Math.abs(a.readFloatLE(i)-b.readFloatLE(i));
        assert(Number.isFinite(delta),'nonfinite accessor '+index+' at '+i);
        if(expected.doc.meshes[0].primitives.some(p=>p.attributes.NORMAL===index)){if(delta>maxNormal){maxNormal=delta;worstNormal='accessor '+index+' byte '+i+' case '+JSON.stringify(fields);}}
        else if(delta>maxColor){maxColor=delta;worstColor='accessor '+index+' byte '+i+' case '+JSON.stringify(fields);}
      }
    }
    const bodyIndices=view(actual,2),eyeIndices=view(actual,6),linearColors=view(actual,5);
    for(let i=0;i<eyeIndices.length;i+=4)assert.equal(mesh.triangles[bodyIndices.length/4+i/4],eyeIndices.readUInt32LE(i)+mesh.eyeStart);
    for(let i=0;i<linearColors.length;i+=4)assert(Math.abs(mesh.colors[mesh.eyeStart*3+i/4]-Math.pow(linearColors.readFloatLE(i),1/2.2))<1e-7);
    if(fields.hair_style){
      const hairIndices=view(actual,11);
      for(let i=0;i<hairIndices.length;i+=4)assert.equal(mesh.triangles[(bodyIndices.length+eyeIndices.length+i)/4],hairIndices.readUInt32LE(i)+mesh.hairStart);
    }
    if(process.argv[3]&&fields.pose===4&&fields.outfit===1)fs.writeFileSync(process.argv[3],buf);
  }
  const plain=model.shape(base),soft=model.shape({...base,skin_softness:1});
  const posed=model.shape({...base,pose:4,pose_amount:1});
  assert.deepEqual(Array.from(posed.bind),Array.from(plain.bind),'pose keeps binding positions');
  assert.notDeepEqual(Array.from(posed.positions),Array.from(plain.positions),'pose changes displayed positions');
  assert.equal(plain.eyeStart>13380,true);
  assert.deepEqual(Array.from(plain.positions.slice(0,13380*3)),Array.from(soft.positions.slice(0,13380*3)));
  for(const style of [1,2,3,4]){
    const hair=model.shape({...base,hair_style:style});
    assert.deepEqual(Array.from(hair.positions.slice(0,plain.eyeStart*3)),Array.from(plain.positions.slice(0,plain.eyeStart*3)));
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

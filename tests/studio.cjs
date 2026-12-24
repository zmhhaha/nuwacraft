// Node 20+ verifies the offline model against the Rust CLI, without a browser.
const fs = require('node:fs'),path=require('node:path'),os=require('node:os');
const assert=require('node:assert/strict'), {execFileSync}=require('node:child_process');
const binary=path.resolve(process.argv[2]),dir=fs.mkdtempSync(path.join(os.tmpdir(),'nuwa-'));
const run=(...args)=>execFileSync(binary,args,{cwd:dir});
async function test(){
  run('demo','gallery.html');
  const html=fs.readFileSync(path.join(dir,'gallery.html'),'utf8');
  const data=JSON.parse(html.match(/^const data=(.*);$/m)[1]);
  const source=fs.readFileSync(path.join(__dirname,'../src/studio-model.js'),'utf8').trim();
  assert(html.includes(source));
  const model=new Function('data',source+'\nreturn makeStudio(data)')(data);
  const pack=data.catalog,base=Object.fromEntries(pack.parameters.map(p=>[p.name,p.default]));
  const cases=pack.presets.map(p=>({...base,...p.values}));
  cases.push(base);
  for(let i=0;i<4;i++){
    const fields={...base,height_cm:[145,192,166.589,181.1][i]};
    for(const [j,key] of Object.keys(fields).entries()){
      if(key!=='height_cm')fields[key]=i<2?(i===1?1:-1):Math.cos(i+j);
    }
    cases.push(fields);
  }
  let max=0;
  for(const fields of cases){
    run('render','test','--values',...Object.entries(fields).map(([k,v])=>k+'='+v));
    const ref=fs.readFileSync(path.join(dir,'test','model.glb'));
    const mesh=model.shape(fields);
    const buf=Buffer.from(await model.exportGLB(mesh).arrayBuffer());
    const bin=b=>b.subarray(28+b.readUInt32LE(12));
    const a=bin(ref),b=bin(buf);
    assert.equal(a.length,b.length);
    for(let i=0;i<mesh.positions.byteLength;i+=4){
      const delta=Math.abs(a.readFloatLE(i)-b.readFloatLE(i));
      assert(delta<0.000002,'coordinate delta '+delta+' at '+i);
      max=Math.max(delta,max);
    }
    assert(a.subarray(mesh.positions.byteLength*2).equals(b.subarray(mesh.positions.byteLength*2)));
    if(process.argv[3]&&fields.height_cm===185)fs.writeFileSync(process.argv[3],buf);
  }
  console.log(cases.length,'studio samples match Rust. Max absolute error in metres',max);
}
test().finally(()=>fs.rmSync(dir,{recursive:true,force:true}));

const $=id=>document.getElementById(id);
const {parameters,presets}=data.catalog, model=makeStudio(data);
const base=Object.fromEntries(parameters.map(p=>[p.name,p.default]));
const canvas=$('sculpt'),neutralMesh=model.shape(base);
let values={...presets[0].values},name=presets[0].label,locked=[],mesh=model.shape(values);
let section='eyes',detail=false,head=true,angle=18,comparing=false,drag=null,queue=0,timer;
function status(text){
  clearTimeout(timer);$('status').textContent=text;$('status').hidden=false;
  timer=setTimeout(()=>$('status').hidden=true,3400);
}
function draw(){
  queue=0;
  const box=canvas.getBoundingClientRect(),ratio=Math.min(2,1350/Math.max(box.height,box.width));
  const w=Math.max(1,Math.round(box.width*ratio)),h=Math.max(1,Math.round(box.height*ratio));
  if(canvas.width!==w||canvas.height!==h){canvas.width=w;canvas.height=h}
  drawMesh(canvas,comparing?neutralMesh:mesh,angle,head,detail?section:'');
  $('detail').hidden=!head;
  $('detail').setAttribute('aria-pressed',detail);
  $('detail').textContent=detail?'返回头像':'局部放大';
  $('degrees').textContent=Math.round(angle)+'°';
  for(const b of document.querySelectorAll('[data-angle]'))b.setAttribute('aria-pressed',Math.round(angle)===+b.dataset.angle);
}
function requestDraw(){if(!queue)queue=requestAnimationFrame(draw)}
function update(){
  mesh=model.shape(values);
  $('title').textContent=name;
  $('feet').hidden=head;
  for(const b of $('presets').children){
    const p=presets.find(x=>x.id===b.dataset.id+($('only').checked?'_face':''));
    b.setAttribute('aria-pressed',Object.entries(p.values).every(([k,v])=>values[k]===v));
  }
  requestDraw();
}
function visible(){return parameters.filter(p=>p.group===section)}
function controls(){
  for(const b of document.querySelectorAll('[data-section]'))b.setAttribute('aria-pressed',b.dataset.section===section);
  const group=$('controls');group.replaceChildren();
  for(const p of visible()){
    const k=p.name,field=document.createElement('div'),cm=k==='height_cm';
    field.className='field';
    const label=k==='face_shape'?'脸型 · 椭圆至方形':p.label;
    field.innerHTML='<div class="row"><label for="'+k+'">'+label+'</label><output for="'+k+'"></output></div>';
    const slider=document.createElement('input');slider.type='range';slider.id=k;
    slider.min=p.min;slider.max=p.max;slider.step=cm?0.1:0.01;slider.value=values[k];
    slider.disabled=locked.includes(k);
    const show=()=>field.querySelector('output').textContent=(slider.disabled?'已锁定　':'')+(cm?values[k].toFixed(1)+' cm':values[k].toFixed(2));
    slider.oninput=()=>{values[k]=+slider.value;show();update()};
    slider.ondblclick=()=>{if(!slider.disabled){values[k]=p.default;slider.value=p.default;show();update()}};
    field.append(slider);show();group.append(field);
  }
  const note=document.createElement('p');note.id='note';
  note.textContent=head?'双击滑块恢复单项中立值。勾选「只换脸」可保留当前身体比例。':'腿长改变时保持设定身高。所有视角使用相同的取景比例。';
  group.append(note);group.scrollTop=0;
}
function replace(fields,label){
  if(locked.some(k=>k in fields && values[k]!==fields[k]))return status('该组合会改动锁定项。请先通过 MCP 解锁。');
  Object.assign(values,fields);name=label;controls();update();
}
for(const p of presets.filter(p=>p.scope==='full')){
  const b=document.createElement('button');b.className='portrait';b.dataset.id=p.id;
  b.innerHTML='<canvas width="220" height="190"></canvas><span>'+p.label+'</span>';
  $('presets').append(b);
  drawMesh(b.firstChild,model.shape(p.values),15,true);
  b.onclick=()=>{
    const part=$('only').checked;
    const next=presets.find(q=>q.id===p.id+(part?'_face':''));
    replace(next.values,part?p.label+' · 局部':p.label);
  };
}
$('only').onchange=update;
$('neutral').onclick=()=>replace(base,'中立');
$('reset').onclick=()=>replace(Object.fromEntries(visible().map(p=>[p.name,p.default])),name);
for(const b of document.querySelectorAll('[data-section]'))b.onclick=()=>{
  section=b.dataset.section;head=section!=='body';if(!head)detail=false;controls();update();
};
$('detail').onclick=()=>{detail=!detail;requestDraw()};
for(const b of document.querySelectorAll('[data-angle]'))b.onclick=()=>{angle=+b.dataset.angle;requestDraw()};
canvas.onpointerdown=e=>{drag={x:e.clientX,a:angle};canvas.setPointerCapture(e.pointerId)};
canvas.onpointermove=e=>{if(drag){angle=(drag.a+(drag.x-e.clientX)*0.52+3600)%360;requestDraw()}};
canvas.onlostpointercapture=()=>drag=null;
canvas.onkeydown=e=>{
  if(['ArrowLeft','ArrowRight'].includes(e.key)){e.preventDefault();angle=(angle+(e.key==='ArrowRight'?15:-15)+360)%360;requestDraw()}
};
function compare(value){
  comparing=value;$('compare').setAttribute('aria-pressed',value);
  $('title').textContent=value?'中立 · 对照':name;
  requestDraw();
}
$('compare').onpointerdown=e=>{$('compare').setPointerCapture(e.pointerId);compare(true)};
$('compare').onlostpointercapture=()=>compare(false);
$('compare').onkeydown=e=>{if(e.key===' '||e.key==='Enter'){e.preventDefault();compare(true)}};
$('compare').onkeyup=()=>compare(false);
window.addEventListener('blur',()=>{if(comparing)compare(false)});
function download(blob,ext){
  const a=document.createElement('a');a.href=URL.createObjectURL(blob);a.download='NuwaCraft-'+name.replace(/[^A-Za-z0-9_\u4e00-\u9fff-]/g,'_')+'.'+ext;
  a.click();setTimeout(()=>URL.revokeObjectURL(a.href),30000);
}
$('glb').onclick=()=>download(model.exportGLB(mesh),'glb');
$('snapshot').onclick=()=>canvas.toBlob(blob=>download(blob,'png'));
$('save').onclick=()=>{
 const card={schema_version:3,evaluator_version:'0.2.1',name,values,locked,asset_pack:{id:'mh-reference',digest:data.pack}};
 download(new Blob([JSON.stringify(card,null,2)],{type:'application/json'}),'json');
};
$('load').onclick=()=>$('file').click();
$('file').onchange=async e=>{
 const file=e.target.files[0];e.target.value='';
 if(!file)return;
 try{
  if(file.size>65536)throw Error();
  const card=JSON.parse(await file.text());
  const old=card.schema_version===1&&card.evaluator_version==='0.1'&&card.asset_pack.digest==='bca0ce43e537e9dc6d50eceb8cbb16ba69fb796065293adfb99dbe8276fb46d5';
  const v02=card.schema_version===2&&card.evaluator_version==='0.2'&&card.asset_pack.digest==='5ebc57cabe3fbade4a6fdfa581b3b55dab287ce51ebe4e208a1d414f2c1fb797';
  const valid=card.schema_version===3&&card.evaluator_version==='0.2.1'&&card.asset_pack.digest===data.pack;
  if(!(old||v02||valid)||card.asset_pack.id!=='mh-reference'||typeof card.name!=='string'||!card.name.trim()||Array.from(card.name).length>80)throw Error();
  const keys=old?['shoulder_width','nose_width']:v02?data.legacyKeys:Object.keys(base);
  if(Object.keys(card.values).length!==keys.length||!Array.isArray(card.locked)||new Set(card.locked).size!==card.locked.length||card.locked.some(k=>!keys.includes(k)))throw Error();
  for(const k of keys){
    const p=parameters.find(x=>x.name===k),v=card.values[k];
    if(!Number.isFinite(v)||v<p.min||v>p.max)throw Error();
  }
  values={...base,...card.values};locked=card.locked;name=card.name;controls();update();
  status(old||v02?'已载入旧版角色卡，新增项采用中立值':'角色卡已载入');
 }catch{status('无法读取。请检查角色卡版本、参数和资产摘要。')}
};
new ResizeObserver(requestDraw).observe(canvas);
controls();update();

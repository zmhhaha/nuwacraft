const $=id=>document.getElementById(id);
const {parameters,presets}=data.catalog, model=makeStudio(data);
const base=Object.fromEntries(parameters.map(p=>[p.name,p.default]));
const canvas=$('sculpt'),neutralMesh=model.shape(base);
let values={...presets[0].values},name=presets[0].label,locked=[],mesh=model.shape(values);
let section='hair',detail=false,head=true,angle=12,comparing=false,drag=null,queue=0,timer;
const ends={gaze_x:['屏幕左','屏幕右'],gaze_y:['向下','向上'],iris_size:['小','大'],iris_hue:['深棕','青蓝'],brow_thickness:['纤细','浓厚'],lash_length:['短','长'],skin_tone:['浅','深'],skin_warmth:['冷','暖'],lip_tint:['淡','浓'],hair_volume:['贴合','蓬松'],hair_color:['墨黑','栗色'],skin_softness:['立体','柔和']};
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
  syncGaze();
  syncHair();
  $('title').textContent=name;
  $('feet').hidden=head;
  for(const b of $('presets').children){
    const p=presets.find(x=>x.id===b.dataset.id+($('only').checked?'_face':''));
    b.setAttribute('aria-pressed',Object.entries(p.values).every(([k,v])=>values[k]===v));
  }
  requestDraw();
}
function visible(){return parameters.filter(p=>p.group===section)}
function syncGaze(){
  const dot=$('gazeDot');
  if(!dot)return;
  dot.style.left=(50+values.gaze_x*43)+'%';dot.style.top=(50-values.gaze_y*43)+'%';
  $('gazeReadout').textContent='左右 '+values.gaze_x.toFixed(2)+' / 上下 '+values.gaze_y.toFixed(2);
  for(const k of ['gaze_x','gaze_y']){
    const slider=$(k);if(!slider)continue;
    slider.value=values[k];
    slider.previousElementSibling.querySelector('output').textContent=(slider.disabled?'已锁定　':'')+values[k].toFixed(2);
  }
}
const hairNames=['无发','侧分','挽髻','短发'];
const hairHints=['保留头部轮廓','自然侧分层次','收束于脑后','利落短发轮廓'];
const hairCache=new Map();
let hairTimer=0;
function syncHair(){
  const grid=$('hairOptions');
  if(!grid)return;
  const isLocked=locked.includes('hair_style');
  $('hairChoice').textContent=(isLocked?'已锁定 · ':'')+hairNames[values.hair_style];
  $('hairHint').textContent=values.hair_style===0?'当前为无发。先调好发色与蓬松度，再选择发型。':'缩略图同步当前脸型、发色与蓬松度。';
  for(const button of grid.children){
    button.setAttribute('aria-pressed',+button.dataset.style===values.hair_style);
    button.disabled=isLocked;
  }
  const signature=JSON.stringify(parameters.filter(p=>p.name!=='hair_style').map(p=>values[p.name]));
  if(grid.dataset.signature===signature)return;
  clearTimeout(hairTimer);
  const paint=()=>{
    if(!grid.isConnected)return;
    let previews=hairCache.get(signature);
    if(!previews){
      previews=hairNames.map((_,i)=>{
        const canvas=document.createElement('canvas');canvas.width=184;canvas.height=156;
        drawMesh(canvas,model.shape({...values,hair_style:i}),15,true);
        return canvas;
      });
      if(hairCache.size>=4)hairCache.delete(hairCache.keys().next().value);
      hairCache.set(signature,previews);
    }
    Array.from(grid.children).forEach((button,i)=>{
      const canvas=button.querySelector('canvas'),ctx=canvas.getContext('2d');
      ctx.clearRect(0,0,canvas.width,canvas.height);ctx.drawImage(previews[i],0,0);
    });
    grid.dataset.signature=signature;
  };
  if(hairCache.has(signature))paint();else hairTimer=setTimeout(paint,grid.dataset.signature?140:0);
}
function hairControl(){
  const panel=document.createElement('div');panel.className='hair-control';
  panel.innerHTML='<div class="row"><strong id="hairHeading">选择发型</strong><output id="hairChoice"></output></div><div id="hairOptions" class="hair-options" role="group" aria-labelledby="hairHeading"></div><p id="hairHint" class="hair-hint"></p>';
  const grid=panel.querySelector('#hairOptions');
  hairNames.forEach((label,i)=>{
    const button=document.createElement('button');button.type='button';button.dataset.style=i;
    button.className='hair-option';button.title=hairHints[i];button.setAttribute('aria-label',label+'：'+hairHints[i]);
    button.innerHTML='<canvas width="184" height="156" aria-hidden="true"></canvas><span>'+label+'</span><small>'+hairHints[i]+'</small>';
    button.onclick=()=>{if(!locked.includes('hair_style')){values.hair_style=i;update()}};
    grid.append(button);
  });
  return panel;
}
function gazeControl(){
  const panel=document.createElement('div');panel.className='gaze-control';
  panel.innerHTML='<div class="row"><strong>视线方向</strong><button id="gazeCenter" type="button">回中</button></div><div id="gazePad" tabindex="0" role="application" aria-label="视线二维控制器，拖动或点击设置视线；方向键微调，Home 回中" aria-describedby="gazeReadout"><span class="gaze-axis horizontal"></span><span class="gaze-axis vertical"></span><span class="gaze-label up">上</span><span class="gaze-label right">右</span><span class="gaze-label down">下</span><span class="gaze-label left">左</span><span id="gazeDot"></span></div><p id="gazeReadout"></p><p class="gaze-hint">点选或拖动，方向与屏幕一致</p>';
  const pad=panel.querySelector('#gazePad');
  const set=(x,y)=>{
    if(!locked.includes('gaze_x'))values.gaze_x=Math.round(Math.max(-1,Math.min(1,x))*100)/100;
    if(!locked.includes('gaze_y'))values.gaze_y=Math.round(Math.max(-1,Math.min(1,y))*100)/100;
    update();
  };
  const point=e=>{const b=pad.getBoundingClientRect();set((e.clientX-b.left-b.width/2)/(b.width*.43),(b.top+b.height/2-e.clientY)/(b.height*.43))};
  pad.onpointerdown=e=>{e.preventDefault();pad.focus();pad.setPointerCapture(e.pointerId);point(e)};
  pad.onpointermove=e=>{if(pad.hasPointerCapture(e.pointerId))point(e)};
  pad.onpointerup=e=>{if(pad.hasPointerCapture(e.pointerId))pad.releasePointerCapture(e.pointerId)};
  pad.onkeydown=e=>{
    if(!['ArrowLeft','ArrowRight','ArrowUp','ArrowDown','Home'].includes(e.key))return;
    e.preventDefault();const step=e.shiftKey ? .1 : .02;
    set(e.key==='Home'?0:values.gaze_x+(e.key==='ArrowRight'?step:e.key==='ArrowLeft'?-step:0),e.key==='Home'?0:values.gaze_y+(e.key==='ArrowUp'?step:e.key==='ArrowDown'?-step:0));
  };
  const center=panel.querySelector('#gazeCenter');center.disabled=locked.includes('gaze_x')&&locked.includes('gaze_y');center.onclick=()=>set(0,0);
  return panel;
}
function controls(){
  for(const b of document.querySelectorAll('[data-section]'))b.setAttribute('aria-pressed',b.dataset.section===section);
  const group=$('controls');group.replaceChildren();
  if(section==='look')group.append(gazeControl());
  if(section==='hair')group.append(hairControl());
  for(const p of visible()){
    if(p.name==='hair_style')continue;
    const k=p.name,field=document.createElement('div'),cm=k==='height_cm';
    field.className='field';
    const label=k==='face_shape'?'脸型 · 椭圆至方形':p.label;
    field.innerHTML='<div class="row"><label for="'+k+'">'+label+'</label><output for="'+k+'"></output></div>';
    const slider=document.createElement('input');slider.type='range';slider.id=k;
    slider.min=p.min;slider.max=p.max;slider.step=p.step??(cm?0.1:0.01);slider.value=values[k];
    slider.disabled=locked.includes(k);
    const show=()=>field.querySelector('output').textContent=(slider.disabled?'已锁定　':'')+(cm?values[k].toFixed(1)+' cm':values[k].toFixed(2));
    slider.oninput=()=>{values[k]=+slider.value;show();update()};
    slider.ondblclick=()=>{if(!slider.disabled){values[k]=p.default;slider.value=p.default;show();update()}};
    field.append(slider);
    if(ends[k]){const labels=document.createElement('div');labels.className='range-ends';labels.innerHTML='<span>'+ends[k][0]+'</span><span>'+ends[k][1]+'</span>';field.append(labels)}
    show();group.append(field);
  }
  const note=document.createElement('p');note.id='note';
  note.textContent=head?'双击滑块恢复单项中立值。「只换脸」保留身体与发型，并替换肤色和肤质。':'腿长改变时保持设定身高。所有视角使用相同的取景比例。';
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
 const card={schema_version:5,evaluator_version:'0.2.3',name,values,locked,asset_pack:{id:'mh-reference',digest:data.pack}};
 download(new Blob([JSON.stringify(card,null,2)],{type:'application/json'}),'json');
};
$('load').onclick=()=>$('file').click();
$('file').onchange=async e=>{
 const file=e.target.files[0];e.target.value='';
 if(!file)return;
 try{
  if(file.size>65536)throw Error();
  const card=model.readCard(await file.text());
  values=card.values;locked=card.locked;name=card.name;controls();update();
  status(card.migrated?'已载入旧版角色卡，新增项采用中立值，原卡保持不变':'角色卡已载入');
 }catch{status('无法读取。请检查角色卡版本、参数和资产摘要。')}
};
new ResizeObserver(requestDraw).observe(canvas);
controls();update();

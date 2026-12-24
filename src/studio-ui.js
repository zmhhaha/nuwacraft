const $=id=>document.getElementById(id);
const {parameters,presets}=data.catalog, model=makeStudio(data);
const base=Object.fromEntries(parameters.map(p=>[p.name,p.default]));
const canvas=$('sculpt'),neutralMesh=model.shape(base);
let values={...presets[0].values,pose:4,pose_amount:1},name=presets[0].label,locked=[],mesh=model.shape(values);
let section='pose',detail=false,head=false,angle=12,comparing=false,drag=null,queue=0,timer;
const ends={gaze_x:['屏幕左','屏幕右'],gaze_y:['向下','向上'],iris_size:['小','大'],iris_hue:['深棕','青蓝'],brow_thickness:['纤细','浓厚'],lash_length:['短','长'],skin_tone:['浅','深'],skin_warmth:['冷','暖'],lip_tint:['淡','浓'],hair_volume:['贴合','蓬松'],hair_color:['墨黑','栗色'],skin_softness:['立体','柔和'],blink:['睁眼','闭眼'],jaw_open:['闭嘴','张嘴'],smile:['垂落','微笑'],brow_mood:['舒展','皱眉'],pose_amount:['中立','完整动作'],cloth_color:['青碧','暖赭']};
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
  syncPose();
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
const poseNames=['中立','抬臂','屈肘','提膝','弓步冲拳','金鸡独立','侧踢'];
const outfitNames=['青色素模','交领练功服','短打'];
let playback=0,playStart=0,playRestore=1;
function stopPlayback(restore=true){
  if(!playback)return;
  cancelAnimationFrame(playback);playback=0;
  if(restore){values.pose_amount=playRestore;update()}
  const b=$('playPose');if(b){b.textContent='播放一轮';b.setAttribute('aria-pressed',false)}
}
function syncPose(){
  const slider=$('pose_amount');
  if(slider){slider.value=values.pose_amount;slider.previousElementSibling.querySelector('output').textContent=(slider.disabled?'已锁定　':'')+Math.round(values.pose_amount*100)+'%'}
  for(const b of document.querySelectorAll('[data-pose]'))b.setAttribute('aria-pressed',+b.dataset.pose===values.pose);
  const play=$('playPose');if(play){play.disabled=locked.includes('pose_amount')||values.pose===0;play.textContent=playback?'停止预览':'播放一轮';play.setAttribute('aria-pressed',!!playback)}
}
function choices(labels,key){
  const grid=document.createElement('div');grid.className='choice-grid';grid.setAttribute('role','group');grid.setAttribute('aria-label',key==='pose'?'动作选择':'服装选择');
  labels.forEach((label,i)=>{
    const b=document.createElement('button');b.type='button';b.textContent=label;b.disabled=locked.includes(key);b.setAttribute('aria-pressed',values[key]===i);
    if(key==='pose')b.dataset.pose=i;
    b.onclick=()=>{stopPlayback();values[key]=i;controls();update()};grid.append(b);
  });
  return grid;
}
function poseControl(){
  const panel=document.createElement('div');panel.className='action-control';
  panel.innerHTML='<div class="row"><strong>武术动作</strong><button id="playPose" type="button">播放一轮</button></div><p class="control-hint">选择动作后拖动进度，或播放完整一轮。</p>';
  panel.append(choices(poseNames,'pose'));
  panel.querySelector('#playPose').onclick=()=>{
    if(playback){stopPlayback();return}
    if(locked.includes('pose_amount')||values.pose===0)return;
    playRestore=values.pose_amount;playStart=0;
    const step=time=>{
      if(!playStart)playStart=time;
      const t=Math.min(1,(time-playStart)/2600);
      values.pose_amount=Math.round((.5-.5*Math.cos(2*Math.PI*t))*1000)/1000;
      if(t>=1){playback=0;values.pose_amount=playRestore;update();return}
      playback=requestAnimationFrame(step);update();
    };
    playback=requestAnimationFrame(step);syncPose();
  };
  return panel;
}
function expressionControl(){
  const panel=document.createElement('div');panel.className='action-control';panel.innerHTML='<strong>表情预置</strong>';
  const grid=document.createElement('div');grid.className='choice-grid';
  for(const [label,fields] of [['温和',{blink:0,jaw_open:0,smile:.18,brow_mood:-.15}],['微笑',{blink:.12,jaw_open:.1,smile:.85,brow_mood:-.25}],['愤怒',{blink:0,jaw_open:.18,smile:-.55,brow_mood:.9}],['放松',{blink:.55,jaw_open:0,smile:.08,brow_mood:-.5}]]){
    const b=document.createElement('button');b.type='button';b.textContent=label;
    b.setAttribute('aria-pressed',Object.entries(fields).every(([k,v])=>values[k]===v));
    b.disabled=locked.some(k=>k in fields&&values[k]!==fields[k]);b.onclick=()=>replace(fields,name);grid.append(b);
  }
  panel.append(grid);return panel;
}
function controls(){
  for(const b of document.querySelectorAll('[data-section]'))b.setAttribute('aria-pressed',b.dataset.section===section);
  const group=$('controls');group.replaceChildren();
  if(section==='look')group.append(gazeControl());
  if(section==='hair')group.append(hairControl());
  if(section==='pose')group.append(poseControl());
  if(section==='expression')group.append(expressionControl());
  if(section==='wardrobe')group.append(choices(outfitNames,'outfit'));
  for(const p of visible()){
    if(['hair_style','pose','outfit'].includes(p.name))continue;
    const k=p.name,field=document.createElement('div'),cm=k==='height_cm';
    field.className='field';
    const label=k==='face_shape'?'脸型 · 椭圆至方形':p.label;
    field.innerHTML='<div class="row"><label for="'+k+'">'+label+'</label><output for="'+k+'"></output></div>';
    const slider=document.createElement('input');slider.type='range';slider.id=k;
    slider.min=p.min;slider.max=p.max;slider.step=p.step??(cm?0.1:0.01);slider.value=values[k];
    slider.disabled=locked.includes(k);
    const show=()=>field.querySelector('output').textContent=(slider.disabled?'已锁定　':'')+(cm?values[k].toFixed(1)+' cm':k==='pose_amount'?Math.round(values[k]*100)+'%':values[k].toFixed(2));
    slider.oninput=()=>{if(k==='pose_amount')stopPlayback(false);values[k]=+slider.value;show();update()};
    slider.ondblclick=()=>{if(!slider.disabled){values[k]=p.default;slider.value=p.default;show();update()}};
    field.append(slider);
    if(ends[k]){const labels=document.createElement('div');labels.className='range-ends';labels.innerHTML='<span>'+ends[k][0]+'</span><span>'+ends[k][1]+'</span>';field.append(labels)}
    show();group.append(field);
  }
  const note=document.createElement('p');note.id='note';
  note.textContent=section==='pose'?'动作从中立骨架过渡。播放仅预览一轮，结束后恢复设定进度。':section==='wardrobe'?'练功服随骨骼运动。切换角色时勾选「只换脸」可保留当前服装。':head?'双击滑块恢复单项中立值。「只换脸」保留体型、服装、发型与动作。':'腿长改变时保持设定身高。所有视角使用相同的取景比例。';
  group.append(note);group.scrollTop=0;
}
function replace(fields,label){
  stopPlayback();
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
  stopPlayback();section=b.dataset.section;head=!['body','pose','wardrobe'].includes(section);if(!head)detail=false;controls();update();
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
 const card={schema_version:6,evaluator_version:'0.5.0',name,values,locked,asset_pack:{id:'mh-reference',digest:data.pack}};
 download(new Blob([JSON.stringify(card,null,2)],{type:'application/json'}),'json');
};
$('load').onclick=()=>$('file').click();
$('file').onchange=async e=>{
 const file=e.target.files[0];e.target.value='';
 if(!file)return;
 try{
  if(file.size>65536)throw Error();
  const card=model.readCard(await file.text());
  stopPlayback(false);values=card.values;locked=card.locked;name=card.name;controls();update();
  status(card.migrated?'已载入旧版角色卡，新增项采用中立值，原卡保持不变':'角色卡已载入');
 }catch{status('无法读取。请检查角色卡版本、参数和资产摘要。')}
};
new ResizeObserver(requestDraw).observe(canvas);
controls();update();

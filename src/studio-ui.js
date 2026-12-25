const $=id=>document.getElementById(id);
const {parameters,presets}=data.catalog, model=makeStudio(data);
const base=Object.fromEntries(parameters.map(p=>[p.name,p.default]));
const canvas=$('sculpt'),neutralMesh=model.shape(base);
const initialPreset=presets.find(p=>p.id==='lark')??presets[0];
let values={...initialPreset.values},name=initialPreset.label,locked=[],mesh=model.shape(values);
let section='face',detail=false,head=true,angle=18,comparing=false,drag=null,queue=0,timer;
const ends={orbital_rim:['平缓','立体'],malar_arch:['收拢','展开'],cheek_hollow:['饱满','收紧'],jaw_angle:['收窄','增宽'],chin_taper:['宽','窄'],nasal_root:['降低','抬高'],gaze_x:['屏幕左','屏幕右'],gaze_y:['向下','向上'],iris_size:['小','大'],iris_hue:['深棕','青蓝'],brow_thickness:['纤细','浓厚'],lash_length:['短','长'],skin_tone:['浅','深'],skin_warmth:['冷','暖'],lip_tint:['淡','浓'],hair_volume:['贴合','蓬松'],hair_color:['墨黑','栗色'],skin_softness:['立体','柔和'],blink:['睁眼','闭眼'],jaw_open:['闭嘴','张嘴'],smile:['垂落','微笑'],brow_mood:['舒展','皱眉'],pose_amount:['中立','完整动作'],cloth_color:['青碧','暖赭'],head_yaw:['向画面左','向画面右'],head_pitch:['抬头','低头'],hand_left:['张掌','握拳'],hand_right:['张掌','握拳']};
function status(text){
  clearTimeout(timer);$('status').textContent=text;$('status').hidden=false;
  timer=setTimeout(()=>$('status').hidden=true,3400);
}
let clay=false, previewPitch=0;
const previews=new WeakMap();
function previewMesh(source){
  if(!head||!previewPitch)return source;
  const previous=previews.get(source);
  if(previous?.pitch===previewPitch)return previous.mesh;
  const result=model.shape({...source.values,head_pitch:previewPitch});
  previews.set(source,{mesh:result,pitch:previewPitch});
  return result;
}
const sculptKeys=new Set(parameters.slice(data.v10Keys.length).map(p=>p.name));
function draw(){
  queue=0;
  const box=canvas.getBoundingClientRect(),ratio=Math.min(2,1350/Math.max(box.height,box.width));
  const w=Math.max(1,Math.round(box.width*ratio)),h=Math.max(1,Math.round(box.height*ratio));
  if(canvas.width!==w||canvas.height!==h){canvas.width=w;canvas.height=h}
  const inspecting=head && clay;
  $('clay').hidden=!head;
  $('clay').setAttribute('aria-pressed',inspecting);
  $('clay').textContent=inspecting?'看上色':'看灰模';
  const shown=previewMesh(comparing?(pinned?.mesh??neutralMesh):mesh);
  drawMesh(canvas,shown,angle,head,detail?section:'',zoomFactor,inspecting);
  for(const b of document.querySelectorAll('[data-pitch]')){
    b.hidden=!head;
    b.setAttribute('aria-pressed',previewPitch===Number(b.dataset.pitch));
  }
  $('detail').hidden=!head;
  $('detail').setAttribute('aria-pressed',detail);
  $('detail').textContent=detail?'返回头像':'局部放大';
  $('degrees').textContent=Math.round(angle)+'°';
  for(const b of document.querySelectorAll('[data-angle]'))b.setAttribute('aria-pressed',!previewPitch&&Math.round(angle)===+b.dataset.angle);
}
function requestDraw(){if(!queue)queue=requestAnimationFrame(draw)}
function update(){
  mesh=model.shape(values);
  syncGaze();
  syncHair();
  syncPose();
  $('title').textContent=name;
  $('summary').textContent=[Number(values.height_cm.toFixed(1))+' cm',poseNames[values.pose]+(values.pose_mirror?' · 反向':''),outfitNames[values.outfit]].join('　/　');
  if(!playback)syncQueue();
  $('feet').hidden=head;
  for(const b of $('presets').children){
    const p=presetSelection(b.dataset.id,$('only').checked);
    b.setAttribute('aria-pressed',Object.entries(p.values).every(([k,v])=>values[k]===v));
  }
  requestDraw();
}
function visible(){
  const fields=parameters.filter(p=>p.group===section);
  const rank=p=>p.morph?.external?0:p.morph?1:sculptKeys.has(p.name)?2:3;
  if(section==='face'||section==='body')fields.sort((a,b)=>rank(a)-rank(b));
  return fields;
}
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
const hairNames=['无发','侧分','挽髻','短发','高马尾'];
const hairHints=['保留头部轮廓','自然侧分层次','收束于脑后','利落短发轮廓','高束长尾'];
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
    button.onclick=()=>{if(!locked.includes('hair_style')){remember();values.hair_style=i;update()}};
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
  pad.onpointerdown=e=>{e.preventDefault();remember();pad.focus();pad.setPointerCapture(e.pointerId);point(e)};
  pad.onpointermove=e=>{if(pad.hasPointerCapture(e.pointerId))point(e)};
  pad.onpointerup=e=>{if(pad.hasPointerCapture(e.pointerId))pad.releasePointerCapture(e.pointerId)};
  pad.onkeydown=e=>{
    if(!['ArrowLeft','ArrowRight','ArrowUp','ArrowDown','Home'].includes(e.key))return;
    e.preventDefault();remember();const step=e.shiftKey ? .1 : .02;
    set(e.key==='Home'?0:values.gaze_x+(e.key==='ArrowRight'?step:e.key==='ArrowLeft'?-step:0),e.key==='Home'?0:values.gaze_y+(e.key==='ArrowUp'?step:e.key==='ArrowDown'?-step:0));
  };
  const center=panel.querySelector('#gazeCenter');center.disabled=locked.includes('gaze_x')&&locked.includes('gaze_y');center.onclick=()=>{remember();set(0,0)};
  return panel;
}
const poseNames=['中立','抬臂','屈肘','提膝','弓步冲拳','金鸡独立','侧踢','马步架打','虚步亮掌'];
const outfitNames=['青色素模','交领练功服','短打'];
let playback=0,playRestore=null;
function stopPlayback(){
  if(!playback)return;
  cancelAnimationFrame(playback);playback=0;playingRoutine=false;
  values=playRestore;playRestore=null;
  $('playQueue').textContent='播放编排';
  update();
}
function play(sequence=null){
  const poses=sequence||[values.pose],length=poses.length*17;
  playingRoutine=!!sequence;
  if(sequence)$('playQueue').textContent='停止编排';
  playRestore=values;
  let start;
  function step(time){
    start??=time;
    const tick=(time-start)/125;
    if(tick>=length){stopPlayback();return}
    const offset=tick%17;
    const amount=Math.min(1,offset/8,(17-offset)/8);
    values={...playRestore,pose:poses[Math.floor(tick/17)],pose_amount:amount};
    playback=requestAnimationFrame(step);update();
  }
  playback=requestAnimationFrame(step);
  syncPose();
}
// History holds only editable card data and the current session's action list.
// Playback is a temporary preview. Saving, editing or undoing restores the card first.
let pinned=null, zoomFactor=1, routine=[], playingRoutine=false;
const undoStack=[], redoStack=[];
function snapshot(){
  return {values:{...values},locked:[...locked],name,routine:[...routine]};
}
function refreshHistory(){
  $('undo').disabled=!undoStack.length;$('redo').disabled=!redoStack.length;
}
function remember(){
  stopPlayback();
  const now=snapshot();
  if(JSON.stringify(undoStack.at(-1))!==JSON.stringify(now)){
    undoStack.push(now);if(undoStack.length>60)undoStack.shift();
  }
  redoStack.length=0;
  refreshHistory();
}
function restore(from,to){
  stopPlayback();
  if(!from.length)return;
  to.push(snapshot());
  ({values,locked,name,routine}=from.pop());
  controls();update();refreshHistory();syncQueue();
}
$('undo').onclick=()=>restore(undoStack,redoStack);
$('redo').onclick=()=>restore(redoStack,undoStack);
document.addEventListener('keydown',e=>{
  if(e.target===$('nameInput') || !(e.ctrlKey||e.metaKey))return;
  const k=e.key.toLowerCase();
  if(k!=='z'&&k!=='y')return;
  e.preventDefault();
  if(k==='y'||e.shiftKey)$('redo').click();else $('undo').click();
});
function lockButton(k){
  const b=document.createElement('button'),p=parameters.find(p=>p.name===k);
  b.className='lockToggle';b.type='button';
  const on=locked.includes(k);
  b.textContent=on?'已锁定':'锁定';
  b.setAttribute('aria-label',(on?'解锁':'锁定')+p.label);
  b.setAttribute('aria-pressed',on);
  b.onclick=()=>{
    remember();
    if(on)locked=locked.filter(v=>v!==k);else locked.push(k);
    const scroll=$('controls').scrollTop;
    controls();update();$('controls').scrollTop=scroll;
  };
  return b;
}
function discreteLocks(parent,keys){
  const row=document.createElement('div');row.className='lockrow';
  for(const key of keys){
    const b=lockButton(key);
    b.textContent=b.getAttribute('aria-label');row.append(b);
  }
  parent.append(row);
}
$('rename').onclick=()=>{
  const f=$('nameInput');f.value=name;f.hidden=false;
  $('title').hidden=true;$('rename').hidden=true;f.focus();f.select();
};
$('nameInput').onblur=e=>{
  const next=e.target.value.trim();
  if(next && next!==name){remember();name=next;$('title').textContent=name}
  e.target.hidden=true;$('title').hidden=false;$('rename').hidden=false;
};
$('nameInput').onkeydown=e=>{
  if(e.key==='Escape')e.target.value=name;
  if(e.key==='Enter'||e.key==='Escape')e.target.blur();
};
$('pin').onclick=()=>{
  stopPlayback();pinned={mesh,name};
  $('pin').textContent='更新对照';status('已固定当前形象。按住对照按钮查看。');
};
function setZoom(v){
  zoomFactor=Math.min(2.5,Math.max(.6,Math.round(v*10)/10));
  $('zoomReset').textContent=Math.round(zoomFactor*100)+'%';requestDraw();
}
$('plus').onclick=()=>setZoom(zoomFactor+.1);
$('minus').onclick=()=>setZoom(zoomFactor-.1);
$('zoomReset').onclick=()=>setZoom(1);
canvas.addEventListener('wheel',e=>{
  if(e.ctrlKey||e.metaKey)return;
  e.preventDefault();setZoom(zoomFactor-.1*Math.sign(e.deltaY));
},{passive:false});

function syncQueue(){
  $('badge').textContent=routine.length?'· '+routine.length:'';
  const list=$('queueList');list.replaceChildren();
  routine.forEach((id,index)=>{
    const button=document.createElement('button');
    button.textContent=(index+1)+' '+poseNames[id]+' ×';
    button.title='移除'+poseNames[id];
    button.onclick=()=>{remember();routine.splice(index,1);syncQueue()};
    list.append(button);
  });
  $('addPose').disabled=routine.length>=8||!values.pose;
  for(const k of ['clearQueue','playQueue','exportQueue'])$(k).disabled=!routine.length;
  $('duration').textContent=routine.length+'/8 式  ·  '+Number((routine.length*2.125).toFixed(3))+' 秒。编排仅保留在本页，角色卡保存单式。';
}
function showSequence(open){
  $('sequence').hidden=!open;
  $('showSequence').setAttribute('aria-expanded',open);
  if(open)syncQueue();
}
$('showSequence').onclick=()=>showSequence(true);
$('closeSequence').onclick=()=>showSequence(false);
$('addPose').onclick=()=>{remember();if(values.pose&&routine.length<8)routine.push(values.pose);syncQueue()};
$('example').onclick=()=>{remember();routine=[4,7,6];syncQueue()};
$('clearQueue').onclick=()=>{remember();routine=[];syncQueue()};
function sequenceAllowed(){
  if(locked.includes('pose')&&routine.some(p=>p!==values.pose)||locked.includes('pose_amount')&&values.pose_amount!==1){
    status('编排与锁定的动作或进度冲突，请先解锁。');return false;
  }
  return routine.length>0;
}
$('playQueue').onclick=()=>{
  if(playingRoutine){stopPlayback();return}
  stopPlayback();if(!sequenceAllowed())return;
  if(section!=='pose'){section='pose';head=false;detail=false;controls();setZoom(1);update()}
  play(routine);
};
$('exportQueue').onclick=()=>{
  stopPlayback();
  if(sequenceAllowed())download(model.exportGLB(mesh,routine),'glb','-sequence');
};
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
    b.onclick=()=>{remember();values[key]=i;controls();update()};grid.append(b);
  });
  return grid;
}
function poseControl(){
  const panel=document.createElement('div');panel.className='action-control';
  panel.innerHTML='<div class="row"><strong>武术动作</strong><button id="playPose" type="button">播放一轮</button></div><p class="control-hint">选择动作后拖动进度，或播放完整一轮。</p>';
  panel.append(choices(poseNames,'pose'));
  const row=document.createElement('div');row.className='lockrow';
  const mirror=document.createElement('button');
  mirror.textContent='反向动作';mirror.setAttribute('aria-pressed',!!values.pose_mirror);mirror.disabled=locked.includes('pose_mirror');
  mirror.onclick=()=>{remember();values.pose_mirror=1-values.pose_mirror;controls();update()};
  row.append(mirror);
  for(const k of ['pose','pose_mirror']){const b=lockButton(k);b.textContent=b.getAttribute('aria-label');row.append(b)}
  panel.append(row);
  panel.querySelector('#playPose').onclick=()=>{
    if(playback){stopPlayback();return}
    if(locked.includes('pose_amount')||values.pose===0)return;
    play();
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
  if(section==='hair'){group.append(hairControl());discreteLocks(group,['hair_style'])}
  if(section==='pose')group.append(poseControl());
  if(section==='expression')group.append(expressionControl());
  if(section==='wardrobe'){group.append(choices(outfitNames,'outfit'));discreteLocks(group,['outfit'])}
  for(const p of visible()){
    if(p.type==='integer')continue;
    const k=p.name,field=document.createElement('div'),cm=k==='height_cm';
    field.className='field';
    const label=k==='face_shape'?'脸型 · 椭圆至方形':p.label;
    const inputId=p.morph?.external?'morph-'+k:k;
    field.innerHTML='<div class="row"><label for="'+inputId+'"></label><output for="'+inputId+'"></output></div>';
    field.querySelector('label').textContent=label;
    if(p.description)field.title=p.description;
    field.querySelector('.row').append(lockButton(k));
    const slider=document.createElement('input');slider.type='range';slider.id=inputId;
    slider.min=p.min;slider.max=p.max;slider.step=p.step??(cm?0.1:0.01);slider.value=values[k];
    slider.disabled=locked.includes(k);
    const show=()=>field.querySelector('output').textContent=(slider.disabled?'已锁定　':'')+(cm?values[k].toFixed(1)+' cm':k==='pose_amount'?Math.round(values[k]*100)+'%':values[k].toFixed(2));
    let adjusting=false;
    slider.oninput=()=>{
      const value=+slider.value;
      if(!adjusting){remember();adjusting=true}
      values[k]=value;show();update()
    };
    slider.onchange=slider.onblur=()=>{adjusting=false};
    slider.ondblclick=()=>{if(!slider.disabled){remember();values[k]=p.default;slider.value=p.default;show();update()}};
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
  if(locked.some(k=>k in fields && values[k]!==fields[k]))return status('组合会改动锁定项。解锁后可应用。');
  remember();Object.assign(values,fields);name=label;controls();update();
}
function presetSelection(id,part){
  const full=presets.find(p=>p.id===id);
  return presets.find(p=>p.id===id+(part?'_face':''))??{...full,values:Object.fromEntries(Object.entries(full.values).filter(([k])=>!part||!['body','hair','pose','wardrobe'].includes(parameters.find(p=>p.name===k).group)))};
}
function applyPreset(id){
  const p=presets.find(p=>p.id===id),part=$('only').checked,next=presetSelection(id,part);
  previewPitch=0;clay=id==='jade';
  if(['jade','lark','peak'].includes(id)){section='face';head=true;detail=false;angle=clay?0:18;setZoom(1)}
  replace(next.values,part?p.label+' · 局部':p.label);
}
$('presetSelect').onchange=e=>applyPreset(e.target.value);
for(const p of presets.filter(p=>p.scope==='full')){
  const option=document.createElement('option');option.value=p.id;option.textContent=p.label;$('presetSelect').append(option);
  const b=document.createElement('button');b.className='portrait';b.dataset.id=p.id;
  b.innerHTML='<canvas width="220" height="190"></canvas><span>'+p.label+'</span>';
  $('presets').append(b);
  drawMesh(b.firstChild,model.shape(p.values),15,true);
  b.onclick=()=>{$('presetSelect').value=p.id;applyPreset(p.id)};
}
$('presetSelect').value=initialPreset.id;
$('only').onchange=update;
$('neutral').onclick=()=>replace(base,'中立');
$('reset').onclick=()=>replace(Object.fromEntries(visible().map(p=>[p.name,p.default])),name);
for(const b of document.querySelectorAll('[data-section]'))b.onclick=()=>{
  stopPlayback();setZoom(1);previewPitch=0;section=b.dataset.section;if(['look','skin','hair'].includes(section))clay=false;head=!['body','pose','wardrobe'].includes(section);if(!head)detail=false;controls();update();
};
$('clay').onclick=()=>{clay=!clay;requestDraw()};
$('detail').onclick=()=>{setZoom(1);detail=!detail;requestDraw()};
for(const b of document.querySelectorAll('[data-angle]'))b.onclick=()=>{previewPitch=0;angle=+b.dataset.angle;requestDraw()};
for(const b of document.querySelectorAll('[data-pitch]'))b.onclick=()=>{
  previewPitch=previewPitch===Number(b.dataset.pitch)?0:Number(b.dataset.pitch);
  angle=previewPitch?20:0;requestDraw();
  if(previewPitch)status('仅预览头部俯仰，保存角色卡和 GLB 时沿用原姿势。');
};
canvas.onpointerdown=e=>{drag={x:e.clientX,a:angle};canvas.setPointerCapture(e.pointerId)};
canvas.onpointermove=e=>{if(drag){angle=(drag.a+(drag.x-e.clientX)*0.52+3600)%360;requestDraw()}};
canvas.onlostpointercapture=()=>drag=null;
canvas.onkeydown=e=>{
  if(['ArrowLeft','ArrowRight'].includes(e.key)){e.preventDefault();angle=(angle+(e.key==='ArrowRight'?15:-15)+360)%360;requestDraw()}
};
function compare(value){
  comparing=value;$('compare').setAttribute('aria-pressed',value);
  $('title').textContent=value?(pinned?.name??'中立')+' · 对照':name;
  requestDraw();
}
$('compare').onpointerdown=e=>{$('compare').setPointerCapture(e.pointerId);compare(true)};
$('compare').onlostpointercapture=()=>compare(false);
$('compare').onkeydown=e=>{if(e.key===' '||e.key==='Enter'){e.preventDefault();compare(true)}};
$('compare').onkeyup=()=>compare(false);
window.addEventListener('blur',()=>{if(comparing)compare(false)});
function download(blob,ext,suffix=''){
  const a=document.createElement('a');a.href=URL.createObjectURL(blob);a.download='NuwaCraft-'+name.replace(/[^A-Za-z0-9_\u4e00-\u9fff-]/g,'_')+suffix+'.'+ext;
  a.click();setTimeout(()=>URL.revokeObjectURL(a.href),30000);
}
$('glb').onclick=()=>{stopPlayback();download(model.exportGLB(mesh),'glb')};
$('snapshot').onclick=()=>canvas.toBlob(blob=>download(blob,'png'));
$('save').onclick=()=>{
 stopPlayback();const card=model.makeCard(name,values,locked);
 download(new Blob([JSON.stringify(card,null,2)],{type:'application/json'}),'json');
};
$('load').onclick=()=>$('file').click();
$('file').onchange=async e=>{
 const file=e.target.files[0];e.target.value='';
 if(!file)return;
 try{
  if(file.size>65536)throw Error();
  const card=model.readCard(await file.text());
  remember();previewPitch=0;clay=false;values=card.values;locked=card.locked;name=card.name;controls();update();
  status(card.migrated?'已载入旧版角色卡，新增项采用中立值，原卡保持不变':'角色卡已载入');
 }catch{status('无法读取。请检查角色卡版本、参数和资产摘要。')}
};
new ResizeObserver(requestDraw).observe(canvas);
controls();update();

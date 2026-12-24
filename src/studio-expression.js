// Source topology expression deformation. Keep coefficients synchronized with expression.rs.
function applyExpression(positions,colors,scale,values,expression){
  const {targets:expressionTargets,oral:oralInterior,top:expressionTop,bottom:expressionBottom}=expression;
  const blink=values.blink??0,jaw=values.jaw_open??0,smile=values.smile??0,mood=values.brow_mood??0;
  if(!blink&&!jaw&&!smile&&!mood)return;
  const smooth=(a,b,x)=>{const t=Math.max(0,Math.min(1,(x-a)/(b-a)));return t*t*(3-2*t)};
  const target=(key,weight)=>{for(const [i,[x,y,z]] of expressionTargets[key]){
    positions[i*3]+=x*weight*.1*scale;positions[i*3+1]+=y*weight*.1*scale;positions[i*3+2]+=z*weight*.1*scale;
  }};
  if(smile)target(smile>0?0:1,Math.abs(smile)*.9);
  if(mood)target(mood>0?2:3,Math.abs(mood)*.9);
  if(jaw){
    // Measured upper/lower vermilion edges, not the philtrum above them.
    // Match the Rust f32 split point, especially for the 0.4 mm transition.
    const f=Math.fround, seam=f((positions[474*3+1]+positions[493*3+1])*.5);
    const epsilon=f(f(.0002)*f(scale));
    const front=positions[474*3+2],width=Math.max(.014*scale,Math.abs(positions[481*3])*2.5);
    for(let i=0;i<13380;i++){
      const j=i*3,x=positions[j],y=positions[j+1],z=positions[j+2];
      const face=(1-smooth(width,width*1.9,Math.abs(x)))*smooth(front-.07*scale,front-.015*scale,z);
      const split=f(seam+f(front-z)*.25);
      const lower=1-smooth(f(split-epsilon),f(split+epsilon),y);
      const chin=smooth(seam-.09*scale,seam-.045*scale,y);
      positions[j+1]-=jaw*.012*scale*face*lower*chin;
      positions[j+2]-=jaw*.0015*scale*face*lower*chin;
    }
    for(const i of oralInterior)for(let k=0;k<3;k++)colors[i*3+k]*=1-jaw*.92;
  }
  if(blink){
    const original=positions.slice(0,13380*3);
    for(let side=0;side<2;side++){
      const offset=side?6692:0,sign=side?-1:1;
      const get=(ids,k,axis)=>original[(ids[k]-offset)*3+axis];
      const inner=sign*get(expressionTop,0,0),outer=sign*get(expressionTop,12,0);
      for(let i=0;i<13380;i++){
        const j=i*3,x=sign*original[j];if(x<inner-.008*scale||x>outer+.008*scale)continue;
        let k=0;while(k<11&&sign*get(expressionTop,k+1,0)<x)k++;
        const a=sign*get(expressionTop,k,0),b=sign*get(expressionTop,k+1,0);
        const t=Math.max(0,Math.min(1,(x-a)/(b-a||1)));
        const sample=(ids,axis)=>get(ids,k,axis)+(get(ids,k+1,axis)-get(ids,k,axis))*t;
        const up=sample(expressionTop,1),down=sample(expressionBottom,1),mid=up*.45+down*.55;
        const y=original[j+1],z=original[j+2],above=y>=mid,rim=above?up:down;
        const dy=(mid-rim)*blink;
        const edge=smooth(inner-.008*scale,inner,x)*(1-smooth(outer,outer+.008*scale,x));
        const distance=(y-rim)/(.0085*scale),depth=(z-sample(expressionTop,2))/(.016*scale);
        const weight=Math.exp(-distance*distance-depth*depth)*edge;
        positions[j+1]+=dy*weight;
      }
      // Exact pairing prevents white slivers at full closure.
      for(let k=0;k<13;k++){
        const a=(expressionTop[k]-offset)*3,b=(expressionBottom[k]-offset)*3;
        const y=original[a+1]*.45+original[b+1]*.55,z=Math.max(original[a+2],original[b+2])+.00012*scale;
        positions[a+1]=original[a+1]+(y-original[a+1])*blink;
        positions[b+1]=original[b+1]+(y-original[b+1])*blink;
        positions[a+2]=original[a+2]+(z-original[a+2])*blink;
        positions[b+2]=original[b+2]+(z-original[b+2])*blink;
      }
    }
  }
}

/* Offline orthographic portrait renderer. All buffers stay local to their canvas. */
const nuwaRasterCache = new WeakMap();

function drawMesh(canvas, mesh, angle, head, focus='', zoom=1, clay=false) {
  const width = canvas.width | 0, height = canvas.height | 0;
  if (width <= 0 || height <= 0) return;
  const ctx = canvas.getContext('2d', { alpha: true });
  if (!ctx) return;
  const positions = mesh.positions, normals = mesh.normals, triangles = mesh.triangles;
  const colors = mesh.colors, eyeStart = mesh.eyeStart ?? Infinity;
  const hairStart=mesh.hairStart??Infinity, softness=mesh.softness??0;
  const count = positions.length / 3, pixels = width * height;
  let cache = nuwaRasterCache.get(canvas);
  if (!cache || cache.width !== width || cache.height !== height || cache.count !== count) {
    cache = {
      width, height, count,
      image: ctx.createImageData(width, height),
      depth: new Float32Array(pixels),
      surface: new Float32Array(pixels),
      projected: new Float32Array(count * 6)
    };
    nuwaRasterCache.set(canvas, cache);
  }
  const depth = cache.depth, surface = cache.surface, projected = cache.projected;
  const rgba = cache.image.data;
  depth.fill(-Infinity);
  rgba.fill(0);
  const radians = angle * Math.PI / 180;
  const cosine = Math.cos(radians), sine = Math.sin(radians);
  const scale = mesh.scale || 1;
  const bodyHeight = (mesh.rig ? positions[881*3+1] : mesh.height) || 1.66589;
  // Camera dimensions are absolute world dimensions, never silhouette fitting.
  const lens={expression:[.212,.15],hair:[0.307,0.09],look:[0.133,0.114],skin:[0.229,0.145],eyes:[0.145,0.12],brow:[0.165,0.097],nose:[0.156,0.154],mouth:[0.142,0.192],face:[0.288,0.132]}[focus];
  const span = (lens ? lens[0]*scale : (head ? (clay ? .303 : .38)*scale : 2.4))/Math.max(.5,Math.min(3,Number.isFinite(zoom)?zoom:1));
  const center = head ? bodyHeight - (lens?lens[1]:0.124) * scale : 1.02;
  const pixelsPerMeter = height / span, cx = width * 0.5, cy = height * 0.5;
  for (let i = 0, j = 0; i < positions.length; i += 3, j += 6) {
    const x=positions[i]-(head&&mesh.rig?positions[881*3]:0);
    const z=positions[i+2]-(head&&mesh.rig?positions[881*3+2]+(lens&&focus!=='hair'?0.056:-0.0196)*scale:0);
    projected[j] = cx + (cosine * x - sine * z) * pixelsPerMeter;
    projected[j + 1] = cy - (positions[i + 1] - center) * pixelsPerMeter;
    projected[j + 2] = sine * x + cosine * z;
    projected[j + 3] = cosine * normals[i] - sine * normals[i + 2];
    projected[j + 4] = normals[i + 1];
    projected[j + 5] = sine * normals[i] + cosine * normals[i + 2];
  }
  const keyLength=Math.hypot(-.48,.62,.62),fillLength=Math.hypot(.69,.12,.71);
  const halfLength=Math.hypot(-.48/keyLength,.62/keyLength,.62/keyLength+1);
  const hx=-.48/keyLength/halfLength,hy=.62/keyLength/halfLength,hz=(.62/keyLength+1)/halfLength;
  for (let t = 0; t < triangles.length; t += 3) {
    if(clay && triangles[t] >= hairStart) continue;
    const ocular = colors && triangles[t] >= eyeStart && triangles[t] < (mesh.garmentStart??Infinity);
    const ca = triangles[t]*3, cb = triangles[t+1]*3, cc = triangles[t+2]*3;
    const a = triangles[t] * 6, b = triangles[t + 1] * 6, c = triangles[t + 2] * 6;
    const ax = projected[a], ay = projected[a + 1];
    const bx = projected[b], by = projected[b + 1];
    const cx1 = projected[c], cy1 = projected[c + 1];
    const signedArea = (bx - ax) * (cy1 - ay) - (by - ay) * (cx1 - ax);
    if (Math.abs(signedArea) < 1e-7) continue;
    const left = Math.max(0, Math.ceil(Math.min(ax, bx, cx1) - 0.5));
    const right = Math.min(width - 1, Math.floor(Math.max(ax, bx, cx1) - 0.5));
    const top = Math.max(0, Math.ceil(Math.min(ay, by, cy1) - 0.5));
    const bottom = Math.min(height - 1, Math.floor(Math.max(ay, by, cy1) - 0.5));
    if (left > right || top > bottom) continue;
    const inv = 1 / signedArea;
    const dxA = (by - cy1) * inv, dyA = (cx1 - bx) * inv;
    const dxB = (cy1 - ay) * inv, dyB = (ax - cx1) * inv;
    const az = projected[a + 2], bz = projected[b + 2], cz = projected[c + 2];
    const anx = projected[a + 3], any = projected[a + 4], anz = projected[a + 5];
    const bnx = projected[b + 3], bny = projected[b + 4], bnz = projected[b + 5];
    const cnx = projected[c + 3], cny = projected[c + 4], cnz = projected[c + 5];
    let rowA = ((bx - left - 0.5) * (cy1 - top - 0.5) - (by - top - 0.5) * (cx1 - left - 0.5)) * inv;
    let rowB = ((cx1 - left - 0.5) * (ay - top - 0.5) - (cy1 - top - 0.5) * (ax - left - 0.5)) * inv;
    for (let y = top; y <= bottom; y++, rowA += dyA, rowB += dyB) {
      let wa = rowA, wb = rowB, pixel = y * width + left;
      for (let x = left; x <= right; x++, pixel++, wa += dxA, wb += dxB) {
        const wc = 1 - wa - wb;
        if (wa < -1e-6 || wb < -1e-6 || wc < -1e-6) continue;
        const z = wa * az + wb * bz + wc * cz;
        if (z <= depth[pixel]) continue;
        depth[pixel] = z;
        let nx = wa * anx + wb * bnx + wc * cnx;
        let ny = wa * any + wb * bny + wc * cny;
        let nz = wa * anz + wb * bnz + wc * cnz;
        const length = 1 / Math.sqrt(nx * nx + ny * ny + nz * nz || 1);
        nx *= length; ny *= length; nz *= length;
        // Broad, camera-relative softboxes; Phong-normal interpolation avoids faceting.
        const key = Math.max(0, (-0.48 * nx + 0.62 * ny + 0.62 * nz)/keyLength);
        const offset = pixel * 4;
        const red=wa*colors[ca]+wb*colors[cb]+wc*colors[cc];
        const green=wa*colors[ca+1]+wb*colors[cb+1]+wc*colors[cc+1];
        const blue=wa*colors[ca+2]+wb*colors[cb+2]+wc*colors[cc+2];
        if(clay){
          const d=Math.max(0,((-0.58*nx+0.74*ny+0.48*nz)/Math.hypot(.58,.74,.48)+.21)/1.21);
          const f=Math.max(0,(0.69*nx+0.12*ny+0.71*nz)/fillLength);
          const edge=(1-Math.abs(nz))**3;
          const gloss=Math.max(0,hx*nx+hy*ny+hz*nz)**17;
          const light=255*(.28+.47*d+.115*f+.026*ny+.12*edge+.082*gloss);
          rgba[offset]=light*1.025;
          rgba[offset+1]=light*1.005;
          rgba[offset+2]=light*.972;
        }else if(ocular&&triangles[t]>=hairStart){
          const fill=Math.max(0,(0.69*nx+0.12*ny+0.71*nz)/fillLength);
          const gloss=Math.max(0,hx*nx+hy*ny+hz*nz)**21;
          const edge=(1-Math.abs(nz))**3*Math.max(0,ny);
          const hairLight=0.50+0.58*key+0.16*fill, shine=0.055*gloss+0.10*edge;
          rgba[offset]=255*(red*hairLight+shine);
          rgba[offset+1]=255*(green*hairLight+shine);
          rgba[offset+2]=255*(blue*hairLight+shine);
        }else if (ocular) {
          const eyeLight=255*(0.77+0.23*key);
          rgba[offset]=red*eyeLight;
          rgba[offset+1]=green*eyeLight;
          rgba[offset+2]=blue*eyeLight;
        } else {
          const fill = Math.max(0,(0.69*nx+0.12*ny+0.71*nz)/fillLength);
          const rim = (1-Math.abs(nz))**3 * (0.35 + 0.65*Math.max(0,ny));
          let spec = Math.max(0,hx*nx+hy*ny+hz*nz);
          spec *= spec; spec *= spec; spec *= spec; spec *= spec; spec *= spec;
          const light=0.50+0.42*key+0.14*fill+0.035*ny+softness*0.044*(1-key);
          const bounce = Math.max(0,1-light);
          rgba[offset] = 255*(red*(light+0.13*bounce)+(0.035-0.017*softness)*spec+0.115*rim);
          rgba[offset+1] = 255*(green*(light+0.01*bounce)+(0.035-0.017*softness)*spec+0.105*rim);
          rgba[offset+2] = 255*(blue*(light-0.02*bounce)+(0.035-0.017*softness)*spec+0.09*rim);
        }
        rgba[offset + 3] = 255;
        surface[pixel] = nz;
      }
    }
  }
  // Small screen-space contact shading. Samples across an unrelated silhouette are ignored.
  // A separate depth pass keeps the result independent of triangle ordering.
  const radius=Math.max(2,Math.round(height*(head?14:9)/1024));
  const directions=[[-1,0],[1,0],[0,-1],[0,1],[-1,-1],[1,-1],[-1,1],[1,1]];
  for (let y = 1; y < height - 1; y++) {
    let pixel = y * width + 1;
    for (let x = 1; x < width - 1; x++, pixel++) {
      const offset = pixel * 4;
      if (rgba[offset + 3] === 0) continue;
      const z = depth[pixel];
      let occlusion = 0;
      for(const [dx,dy] of directions)for(const r of [Math.floor(radius/2),radius]){
        const xx=x+dx*r,yy=y+dy*r;
        if(xx<0||yy<0||xx>=width||yy>=height)continue;
        const delta=depth[yy*width+xx]-z;
        if(delta>.002&&delta<.09)occlusion+=Math.min(1,delta/.018)*(1-delta/.09);
      }
      const shade=1-(clay ? .047 : .025)*occlusion;
      rgba[offset] *= shade; rgba[offset + 1] *= shade; rgba[offset + 2] *= shade;
      // Single-pixel coverage softening affects the silhouette only, never interior eye surfaces.
      let outside = 0;
      if (depth[pixel - 1] === -Infinity) outside++;
      if (depth[pixel + 1] === -Infinity) outside++;
      if (depth[pixel - width] === -Infinity) outside++;
      if (depth[pixel + width] === -Infinity) outside++;
      if (outside) rgba[offset + 3] = Math.max(64, 255 - outside * 48);
    }
  }
  ctx.putImageData(cache.image, 0, 0);
}

"""Reproducible original anatomical morphs, in millimetres (stdlib only).

Run python scripts/body_morphs.py from any directory. The neutral MakeHuman
reference is measured directly; no external morph or game asset is consumed.
Fields are C-infinity compact ellipsoidal lobes, reflected across the midline.
Their support deliberately ends before wrists, ankles, neck, elbows and knees.
"""
import json
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def bump(p, center, radius):
    r2 = sum(((a-b)/r)**2 for a, b, r in zip(p, center, radius))
    return math.exp(1 - 1/(1-r2)) if r2 < 1 else 0.0


# Coordinates are neutral OBJ units; vector amplitudes below are millimetres.
# Each lobe: center (absolute X), support radii, displacement (+X,+Y,+Z).
FIELDS = {
    'shoulder_slope': ('平肩与溜肩', '抬高肩峰外侧表面，柔和衔接斜方肌；负值形成溜肩。', [
        ((1.73,5.25,.18),(1.12,.72,.95),(0,11,0))]),
    'deltoids': ('三角肌', '前中后三角肌圆润饱满，肩峰到上臂渐变。', [
        ((2.28,4.85,.17),(.68,.84,.85),(10,2,0)),
        ((2.12,4.78,.63),(.65,.75,.52),(2,0,7)),
        ((2.12,4.79,-.35),(.65,.75,.5),(2,0,-7))]),
    'upper_arm_shape': ('上臂肌群', '沿上臂轴塑造肱二头肌及肱三头肌，肘部保持中立。', [
        ((2.82,4.12,.47),(.78,.73,.70),(2,1,6)),
        ((2.79,4.12,-.18),(.79,.72,.67),(2,0,-6))]),
    'pectorals': ('上胸胸肌', '上胸横向展开，下胸前凸柔和压平，形成成年运动员的宽平胸肌。', [
        ((.80,3.78,1.43),(1.35,1.12,1.05),(2,2,-17)),
        ((.85,4.76,1.02),(1.15,.82,.88),(6,1,8)),
        ((1.30,4.32,.85),(.72,.82,.85),(4,0,1))]),
    'back_v': ('背阔肌', '宽缓展开背阔肌与胸廓两侧，避免局部球状隆起和过细腰线。', [
        ((1.26,3.76,-.27),(.98,1.53,.95),(12,0,-5)),
        ((1.10,2.96,-.35),(.95,1.30,.80),(5,0,-3))]),
    'core_definition': ('腰腹肌群', '腹斜肌支撑腰侧厚度，腹直肌宽浅起伏，下胸至上腹自然衔接。', [
        ((1.28,1.95,.24),(.68,1.30,1.15),(5,0,-1)),
        ((.70,3.42,1.40),(1.12,.80,.85),(1,1,-7)),
        ((.38,3.35,.91),(.46,.47,.66),(0,0,5)),
        ((.36,2.67,.92),(.43,.47,.64),(0,0,5)),
        ((.33,1.99,.98),(.40,.46,.62),(0,0,4)),
        ((.29,1.34,.92),(.37,.48,.64),(0,0,3))]),
    'quadriceps': ('股四头肌', '股外侧与股直肌形成长弧肌腹，髌骨与髋关节区域渐隐。', [
        ((1.31,-1.68,.74),(.70,1.56,.67),(3,0,10)),
        ((1.66,-1.76,.22),(.57,1.45,.69),(8,0,1)),
        ((.89,-2.52,.65),(.43,.72,.53),(-2,0,5))]),
    'calf_shape': ('腓肠肌', '小腿后侧双肌腹，上内侧略高，跟腱与膝窝保持纤细。', [
        ((1.56,-4.78,-.26),(.52,1.00,.56),(2,0,-10)),
        ((1.91,-4.91,-.18),(.45,.88,.53),(4,0,-7))]),
}


def sub(a,b): return tuple(x-y for x,y in zip(a,b))
def cross(a,b): return (a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0])
def dot(a,b): return sum(x*y for x,y in zip(a,b))


def main():
    vertices, faces, group = [], [], ''
    for line in (ROOT/'assets/base.obj').read_text().splitlines():
        parts = line.split()
        if not parts: continue
        if parts[0] == 'v': vertices.append(tuple(map(float,parts[1:4])))
        elif parts[0] == 'g': group = parts[1]
        elif parts[0] == 'f' and group == 'body':
            ids = [int(x.split('/')[0])-1 for x in parts[1:]]
            faces.extend((ids[0],ids[i],ids[i+1]) for i in range(1,len(ids)-1))
    joints = json.loads((ROOT/'assets/default.mhskel').read_text(encoding='utf8'))['joints']
    # Breast tail landmarks are skin surface points, not fixed skeletal pivots.
    # They follow their skin patch, while every helper and real joint stays fixed.
    fixed = {i for name,ids in joints.items() if not name.startswith('breast.') for i in ids if i < 13380}
    # Smoothly fade near the rare visible vertices used as joint landmarks.
    protected = [vertices[i] for i in sorted(fixed)]
    fades = []
    for p in vertices[:13380]:
        nearest2 = min((sum((a-b)**2 for a,b in zip(p,j)) for j in protected),default=100.)
        t = min(1., math.sqrt(nearest2)/.26)
        fades.append(t*t*t*(10+t*(-15+6*t)))
    destination = ROOT/'morphs/builtin'
    destination.mkdir(parents=True,exist_ok=True)
    print('Neutral bounds:', [(min(p[k] for p in vertices[:13380]),max(p[k] for p in vertices[:13380])) for k in range(3)])
    for name, (label, description, lobes) in FIELDS.items():
        deltas = []
        for i, p in enumerate(vertices[:13380]):
            if i in fixed: continue
            q = (abs(p[0]),p[1],p[2])
            d = [0.,0.,0.]
            for center, radius, vector in lobes:
                w = bump(q,center,radius)
                for k in range(3): d[k] += w*vector[k]
            if not any(d): continue
            fade = fades[i]
            d = [x*fade for x in d]
            d[0] *= 1 if p[0] >= 0 else -1
            length = math.sqrt(dot(d,d))
            if length > 14.95: d = [x*14.95/length for x in d]
            d = [round(x,3)+0.0 for x in d]
            if any(d): deltas.append([i,*d])
        obj = dict(version=1,topology='mh-reference-13380',id=name,label=label,group='body',description=description)
        rows = ','.join('[%d,%.3f,%.3f,%.3f]' % tuple(row) for row in deltas)
        serialized = json.dumps(obj,ensure_ascii=False,separators=(',',':'))[:-1]+',"deltas":['+rows+']}\n'
        (destination/(name+'.morph.json')).write_text(serialized,encoding='utf8')
        moved = {i: tuple(x/100 for x in d) for i,*d in deltas}
        worst, flips, stretch = 1., 0, 1.
        for sign in [-1,1]:
            for a,b,c in faces:
                old = [vertices[i] for i in [a,b,c]]
                new = [tuple(x+sign*d for x,d in zip(vertices[i],moved.get(i,(0,0,0)))) for i in [a,b,c]]
                n0,n1 = cross(sub(old[1],old[0]),sub(old[2],old[0])),cross(sub(new[1],new[0]),sub(new[2],new[0]))
                denom = math.sqrt(dot(n0,n0)*dot(n1,n1))
                if denom:
                    cosine = dot(n0,n1)/denom
                    worst = min(worst,cosine)
                    flips += cosine <= 0
                for j,k in [(0,1),(1,2),(2,0)]:
                    before = math.sqrt(dot(sub(old[j],old[k]),sub(old[j],old[k])))
                    after = math.sqrt(dot(sub(new[j],new[k]),sub(new[j],new[k])))
                    if before and after: stretch = max(stretch,after/before,before/after)
        assert flips == 0, (name,flips)
        print(name,len(deltas),'max_mm',round(max(math.sqrt(dot(d[1:],d[1:])) for d in deltas),3),'normal_cos',round(worst,4),'edge_ratio',round(stretch,4),'flips',flips)


if __name__ == '__main__': main()

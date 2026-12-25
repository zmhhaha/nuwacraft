"""Author six original coordinated facial fields on the pinned neutral mesh.

Only the Python standard library is needed. Run from any directory; --check
verifies the existing files without rewriting them. OBJ units are 100 mm.
These are independent analytic sculpts, not mixtures of upstream targets.
The compact C2 fields keep neighbouring eyelid/lip vertices moving together.
All 64 signed corners of the six-dimensional control cube are checked against
the neutral triangle normals. This detects inversion, not self-intersection.
"""
from pathlib import Path
import argparse
import itertools
import json
import math

ROOT = Path(__file__).resolve().parents[1]
N = 13380
SPECS = [
    ('midface_length', '面中长度', '眉眼保持稳定，鼻唇与下颊渐进下移，延长面中并由颏部承接。'),
    ('orbital_depth', '眼眶深邃', '眶周柔和内收，眉弓与颧上缘相对前移，保持眼睑开合轮廓。'),
    ('cheek_lift', '颧颊上提', '颧颊向上外侧提升并增加前部支撑，与下眶和鼻唇沟平滑衔接。'),
    ('nose_profile', '鼻部立体', '山根、鼻梁与鼻尖渐进前挺，鼻翼和眉间柔和过渡。'),
    ('lip_profile', '唇峰立体', '双唇共同前挺，强调双侧唇峰与人中支撑，维持唇缝贴合。'),
    ('jaw_contour', '颏颌轮廓', '颏部向下延展，颌缘柔和收束；反向形成较短圆的下颌。'),
]


def smooth(a, b, t):
    t = max(0., min(1., (t-a)/(b-a)))
    return t*t*(3.-2.*t)


def bump(x, y, cx, cy, rx, ry):
    """Compact Wendland radial basis; zero value/gradient at support edge."""
    r = math.hypot((x-cx)/rx, (y-cy)/ry)
    return (1-r)**4*(4*r+1) if r < 1 else 0.


def field(key, p):
    x, y, z = p
    a = abs(x)
    # Freeze neck, rear skull, temples, crown. Broad depth ramp also includes
    # mucosa behind the vermilion, avoiding a discontinuity at the lip seam.
    mask = smooth(5.95, 6.25, y)*(1-smooth(7.8, 8.05, y))*smooth(.55, 1.12, z)
    if not mask:
        return (0., 0., 0.)
    if key == 'midface_length':
        # A broad vertical translation plateau carries both lips and nasal base;
        # decay at the eye line lengthens the intervening midface smoothly.
        f = (1-smooth(.38, .8, a))*smooth(6.05, 6.42, y)*(1-smooth(6.88, 7.42, y))
        d = (0., -7.0*f, .7*f)
    elif key == 'orbital_depth':
        orbit = bump(a, y, .32, 7.29, .46, .29)
        brow = bump(a, y, .31, 7.59, .53, .22)
        cheek = bump(a, y, .43, 7.01, .47, .27)
        # Move the eye opening and immediate surround mostly as one depth field;
        # no vertical displacement can close or split the lids.
        d = (0., 0., -3.8*orbit+3.1*brow+1.4*cheek)
    elif key == 'cheek_lift':
        f = bump(a, y, .46, 6.96, .5, .53)
        d = ((1 if x > 0 else -1)*1.5*f*smooth(.06, .25, a), 5.4*f, 3.1*f)
    elif key == 'nose_profile':
        bridge = bump(x, y, 0., 7.21, .28, .58)
        tip = bump(x, y, 0., 6.94, .26, .26)
        root = bump(x, y, 0., 7.53, .34, .3)
        wings = bump(a, y, .14, 6.89, .24, .24)
        d = (0., .35*tip, 5.2*bridge+3.2*tip+1.5*root+1.1*wings)
    elif key == 'lip_profile':
        lips = bump(x, y, 0., 6.61, .34, .23)
        cupid = bump(a, y, .065, 6.68, .13, .1)
        philtrum = bump(a, y, .045, 6.77, .16, .18)
        # Pure forward sculpt preserves paired top/bottom seam heights.
        d = (0., 0., 3.4*lips+1.5*cupid+1.1*philtrum)
    elif key == 'jaw_contour':
        chin = bump(x, y, 0., 6.25, .59, .5)
        edge = bump(a, y, .49, 6.38, .44, .39)
        d = (-x*1.7*edge, -7.0*chin-2.2*edge, 1.4*chin-.6*edge)
    else:
        raise ValueError(key)
    return tuple(v*mask for v in d)


def mesh():
    vertices, triangles = [], []
    for line in (ROOT/'assets/base.obj').read_text().splitlines():
        w = line.split()
        if not w:
            continue
        if w[0] == 'v':
            vertices.append(tuple(map(float, w[1:4])))
        elif w[0] == 'f':
            ids = [int(t.split('/')[0])-1 for t in w[1:]]
            if all(0 <= i < N for i in ids):
                triangles.extend((ids[0], ids[j], ids[j+1]) for j in range(1, len(ids)-1))
    assert len(vertices) == 19158
    return vertices[:N], triangles


def normal(a, b, c):
    u = [b[k]-a[k] for k in range(3)]
    v = [c[k]-a[k] for k in range(3)]
    return (u[1]*v[2]-u[2]*v[1], u[2]*v[0]-u[0]*v[2], u[0]*v[1]-u[1]*v[0])


def dot(a, b):
    return sum(x*y for x, y in zip(a, b))


def validate(vertices, triangles, tables):
    active = set().union(*(set(t) for t in tables))
    faces = [(t, normal(*(vertices[i] for i in t))) for t in triangles if any(i in active for i in t)]
    worst_cos, worst_area, inversions = 1., 1., 0
    # Each individual endpoint plus every signed corner, including opposing
    # controls that can be more demanding than all-positive/all-negative.
    samples = list(itertools.product((-1, 1), repeat=6))
    samples += [tuple(sign if j == k else 0 for j in range(6)) for k in range(6) for sign in (-1, 1)]
    for weights in samples:
        moved = vertices.copy()
        for i in active:
            moved[i] = tuple(vertices[i][axis]+sum(w*t.get(i, (0., 0., 0.))[axis] for w, t in zip(weights, tables))/100 for axis in range(3))
        for ids, n in faces:
            n2 = normal(*(moved[i] for i in ids))
            aa, bb, ab = dot(n, n), dot(n2, n2), dot(n, n2)
            if aa < 1e-20:
                continue
            inversions += ab <= 0
            worst_cos = min(worst_cos, ab/math.sqrt(aa*bb) if bb else 0.)
            worst_area = min(worst_area, math.sqrt(bb/aa))
    return {'samples': len(samples), 'affected_triangles': len(faces), 'inversions': inversions, 'min_normal_cosine': round(worst_cos, 6), 'min_area_ratio': round(worst_area, 6)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    vertices, triangles = mesh()
    tables = []
    if args.check:
        for key, _, _ in SPECS:
            data = json.loads((ROOT/f'morphs/builtin/{key}.morph.json').read_text(encoding='utf-8'))
            rows = data['deltas']
            assert data['version'] == 1 and data['topology'] == 'mh-reference-13380'
            assert data['id'] == key and data['group'] == 'face'
            assert [r[0] for r in rows] == sorted(set(r[0] for r in rows))
            assert all(0 <= r[0] < N and any(r[1:]) and sum(x*x for x in r[1:]) <= 225 for r in rows)
            assert all(vertices[r[0]][1] > 5.95 for r in rows)
            tables.append({r[0]: tuple(r[1:]) for r in rows})
    else:
        for key, _, _ in SPECS:
            t = {}
            for i, p in enumerate(vertices):
                d = tuple(round(v, 3)+0. for v in field(key, p))
                if any(d):
                    t[i] = d
            tables.append(t)
    report = validate(vertices, triangles, tables)
    print(json.dumps(report))
    assert report['inversions'] == 0 and report['min_normal_cosine'] > .25 and report['min_area_ratio'] > .3, 'unsafe morph combination'
    if not args.check:
        out = ROOT/'morphs/builtin'
        out.mkdir(parents=True, exist_ok=True)
        for (key, label, description), table in zip(SPECS, tables):
            data = dict(version=1, topology='mh-reference-13380', id=key, label=label, group='face', description=description)
            # Fixed three-decimal literals, compact delta text, deterministic IDs.
            header = json.dumps(data, ensure_ascii=False, separators=(',', ':'))[:-1]
            rows = ','.join('['+str(i)+','+','.join(f'{v:.3f}' for v in d)+']' for i, d in table.items())
            (out/f'{key}.morph.json').write_text(header+',"deltas":['+rows+']}\n', encoding='utf-8')
    for (key, _, _), table in zip(SPECS, tables):
        print(key, 'vertices=', len(table), 'max_mm=', round(max(math.sqrt(dot(d, d)) for d in table.values()), 3))


if __name__ == '__main__':
    main()

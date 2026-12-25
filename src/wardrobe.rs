//! Fitted garment shells on the pinned, unsubdivided body. Classification is
//! performed once in the neutral pose; neither morphs nor poses change topology.
//! Offsets and their original body anchors are shared with the offline editor.
use crate::geometry::{Mesh, Pack};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::OnceLock;

type V = [f64; 3];
fn add(a: V, b: V) -> V {
    std::array::from_fn(|k| a[k] + b[k])
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|k| a[k] - b[k])
}
fn mul(a: V, s: f64) -> V {
    a.map(|x| x * s)
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: V) -> V {
    mul(a, 1. / dot(a, a).sqrt().max(1e-20))
}
fn smooth(t: f64) -> f64 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

#[derive(Default)]
pub struct Outfit {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
    pub anchors: Vec<usize>,
    pub covered: Vec<bool>,
}
struct Pattern {
    offsets: Vec<V>,
    anchors: Vec<usize>,
    materials: Vec<u8>,
    triangles: Vec<[u32; 3]>,
    covered: Vec<bool>,
    smooth: Vec<usize>,
}
struct Patterns {
    reference: Vec<V>,
    outfits: [Pattern; 2],
}
static PATTERNS: OnceLock<Patterns> = OnceLock::new();

// A-pose centre lines in metres, measured from the pinned CC0 source mesh.
fn arm(p: V) -> (f64, V) {
    let a = [0.1677, 1.3413, 0.0146];
    let b = [0.4312, 1.0619, 0.1757];
    let q = [p[0].abs(), p[1], p[2]];
    let axis = sub(b, a);
    let t = dot(sub(q, a), axis) / dot(axis, axis);
    let mut c = add(a, mul(axis, t));
    c[0] *= p[0].signum();
    (t, c)
}
fn is_arm(p: V) -> bool {
    p[0].abs() > 0.19 && p[1] > 0.94
}
fn selected(p: V, outfit: u8) -> bool {
    if is_arm(p) {
        return arm(p).0 < if outfit == 1 { 0.91 } else { 0.60 };
    }
    // The V at the throat is an actual opening, rather than painted-on skin.
    let neck = if p[2] > 0.025 && p[0].abs() < 0.11 {
        1.278 + 1.12 * p[0].abs()
    } else {
        1.389
    };
    p[1] < neck && p[0].abs() < 0.29
}
fn material(p: V, outfit: u8) -> u8 {
    let y = p[1];
    let (t, _) = arm(p);
    if y < 0.145 {
        return 5;
    } // soft martial-arts shoes
    if is_arm(p) {
        let end = if outfit == 1 { 0.91 } else { 0.60 };
        return if t > end - 0.105 { 3 } else { 0 };
    }
    if (y - 1.008).abs() < 0.032 {
        return 3;
    } // a broad, real gathered sash
    if y < 0.31 {
        return 3;
    } // bound lower trouser legs
    if y < 0.875 {
        return 1;
    }
    if (y - 0.896).abs() < 0.018 {
        return 2;
    } // tunic hem piping
    0
}

fn make_pattern(mesh: &Mesh, outfit: u8) -> Pattern {
    let reference: Vec<V> = mesh.positions.iter().map(|p| p.map(f64::from)).collect();
    let count = reference.len();
    let covered: Vec<bool> = reference.iter().map(|&p| selected(p, outfit)).collect();
    let mut adjacent = vec![Vec::new(); count];
    for tri in &mesh.triangles {
        for k in 0..3 {
            let a = tri[k] as usize;
            let b = tri[(k + 1) % 3] as usize;
            adjacent[a].push(b);
            adjacent[b].push(a);
        }
    }
    for ring in &mut adjacent {
        ring.sort_unstable();
        ring.dedup();
    }
    let mut softened = reference.clone();
    // Remove skin creases and muscular detail before adding garment ease.
    for _ in 0..10 {
        let mut next = softened.clone();
        for i in 0..count {
            if !covered[i] || adjacent[i].is_empty() {
                continue;
            }
            let mean = mul(
                adjacent[i]
                    .iter()
                    .fold([0.; 3], |s, &j| add(s, softened[j])),
                1. / adjacent[i].len() as f64,
            );
            next[i] = add(mul(softened[i], 0.45), mul(mean, 0.55));
        }
        softened = next;
    }
    let mut shell = vec![[0.; 3]; count];
    for i in 0..count {
        if !covered[i] {
            continue;
        }
        let p = reference[i];
        let y = p[1];
        let n = mesh.normals[i].map(f64::from);
        let mut q = softened[i];
        if is_arm(p) {
            let (t, c) = arm(p);
            let axis = unit([p[0].signum() * 0.2635, -0.2794, 0.1611]);
            let d = sub(q, c);
            let radial = sub(d, mul(axis, dot(d, axis)));
            let r = dot(radial, radial).sqrt();
            let end = if outfit == 1 { 0.91 } else { 0.60 };
            let cuff = smooth((t - (end - 0.16)) / 0.13);
            let radius = mix(
                if outfit == 1 { 0.084 } else { 0.087 },
                if outfit == 1 { 0.046 } else { 0.062 },
                cuff,
            );
            let folds = 1. + 0.025 * (6. * (radial[2].atan2(radial[1])) + t * 2.).sin();
            q = add(c, mul(unit(radial), (r + 0.021).max(radius) * folds));
            // Gentle gravity below the sleeve's centre line.
            q[1] -= 0.012 * (1. - cuff) * smooth(t * 5.);
        } else if y > 0.84 {
            // Elliptic torso sections smooth the bust and give the tunic a hem.
            let waist = smooth((y - 0.99) / 0.28);
            let hem = 1. - smooth((y - 0.87) / 0.14);
            let rx = 0.167 + 0.033 * waist + 0.026 * hem;
            let rz = 0.119 + 0.016 * waist + 0.017 * hem;
            let center_z = 0.014;
            let u = q[0] / rx;
            let v = (q[2] - center_z) / rz;
            let r = (u * u + v * v).sqrt().max(1e-10);
            let belt = 1. - 0.035 * (1. - smooth(((y - 1.008).abs() - 0.022) / 0.012));
            let ease = (1. + 0.022 * (6. * v.atan2(u) + y * 6.).sin()) * belt;
            let radius = r.max(ease);
            q[0] = u / r * rx * radius;
            q[2] = center_z + v / r * rz * radius;
            // Taper into the open neck so it sits above the shoulders.
            let shoulder = smooth((y - 1.305) / 0.08);
            q = add(
                mul(q, 1. - 0.72 * shoulder),
                mul(add(p, mul(n, 0.013)), 0.72 * shoulder),
            );
        } else if y > 0.145 {
            let cx = p[0].signum() * (0.1104 + (0.8654 - y) * 0.151);
            let cz = if y > 0.447 {
                mix(0.0123, 0.032, (0.8654 - y) / 0.4181)
            } else {
                mix(0.032, -0.0009, (0.4473 - y) / 0.3753)
            };
            let d = [q[0] - cx, 0., q[2] - cz];
            let r = dot(d, d).sqrt();
            let low = 1. - smooth((y - 0.20) / 0.19);
            let radius = mix(0.116, 0.046, low);
            let folds = 1. + 0.026 * (7. * d[2].atan2(d[0]) + y * 7.).sin() * (1. - low);
            let rr = (r + mix(0.024, 0.009, low)).max(radius) * folds;
            let direction = unit(d);
            q[0] = cx + direction[0] * rr;
            q[2] = cz + direction[2] * rr;
        } else {
            q = add(p, mul(n, 0.006));
            q[1] = (p[1] + n[1] * 0.006 * smooth(p[1] / 0.012)).max(0.);
        }
        // Preserve an air gap at every retained anchor, including the armpits.
        let gap = dot(sub(q, p), n);
        if gap < 0.008 && y > 0.145 {
            q = add(q, mul(n, 0.008 - gap));
        }
        shell[i] = q;
    }
    // Blend tube joins without smoothing across an open neckline or cuff.
    for _ in 0..3 {
        let previous = shell.clone();
        for i in 0..count {
            if !covered[i] || reference[i][1] < 0.145 || adjacent[i].iter().any(|&j| !covered[j]) {
                continue;
            }
            let mean = mul(
                adjacent[i]
                    .iter()
                    .fold([0.; 3], |s, &j| add(s, previous[j])),
                1. / adjacent[i].len() as f64,
            );
            shell[i] = add(mul(previous[i], 0.6), mul(mean, 0.4));
        }
    }
    // The cut follows a continuous V rather than the stair-stepped source IDs.
    for i in 0..count {
        let p = reference[i];
        if covered[i]
            && p[1] > 1.23
            && p[0].abs() < 0.145
            && adjacent[i].iter().any(|&j| !covered[j])
        {
            if p[2] > 0.025 {
                let x = ((shell[i][0].abs() + 1.12 * (shell[i][1] - 1.278)) / (1. + 1.12 * 1.12))
                    .clamp(0., 0.0991);
                shell[i][0] = x * p[0].signum();
                shell[i][1] = 1.278 + 1.12 * x;
            } else {
                shell[i][1] = 1.389;
            }
        }
    }
    let mut pattern = Pattern {
        offsets: Vec::new(),
        anchors: Vec::new(),
        materials: Vec::new(),
        triangles: Vec::new(),
        covered,
        smooth: Vec::new(),
    };
    let mut ids = vec![u32::MAX; count];
    for i in 0..count {
        if pattern.covered[i] {
            ids[i] = pattern.anchors.len() as u32;
            pattern.anchors.push(i);
            pattern.offsets.push(sub(shell[i], reference[i]));
            pattern.materials.push(material(reference[i], outfit));
        }
    }
    let mut edges: BTreeMap<(u32, u32), (u32, u32, usize)> = BTreeMap::new();
    for tri in &mesh.triangles {
        if tri.iter().all(|&i| pattern.covered[i as usize]) {
            let tri = tri.map(|i| ids[i as usize]);
            pattern.triangles.push(tri);
            for k in 0..3 {
                let a = tri[k];
                let b = tri[(k + 1) % 3];
                let e = edges.entry((a.min(b), a.max(b))).or_insert((a, b, 0));
                e.2 += 1;
            }
        }
    }
    // Turn the raw boundary into a visibly thick fabric edge, not a paper cut.
    let mut lining = BTreeMap::new();
    for &(a, b, n) in edges.values() {
        if n != 1 {
            continue;
        }
        let mut rim = |v: u32| -> u32 {
            *lining.entry(v).or_insert_with(|| {
                let id = pattern.anchors.len() as u32;
                let anchor = pattern.anchors[v as usize];
                pattern.anchors.push(anchor);
                let mut offset = mul(pattern.offsets[v as usize], 0.58);
                let p = reference[anchor];
                if p[1] > 1.23 && p[0].abs() < 0.145 {
                    // A lining lies immediately under its cut edge. Scaling
                    // the body-to-cut offset pulled it back towards uncut skin,
                    // producing wide triangular tabs beside the neck.
                    offset = sub(
                        pattern.offsets[v as usize],
                        mul(mesh.normals[anchor].map(f64::from), 0.002),
                    );
                }
                pattern.offsets.push(offset);
                pattern.materials.push(2);
                id
            })
        };
        let aa = rim(a);
        let bb = rim(b);
        pattern.triangles.extend([[a, aa, b], [b, aa, bb]]);
        let neck_edge = [a, b].iter().all(|&v| {
            let p = reference[pattern.anchors[v as usize]];
            p[1] > 1.23 && p[0].abs() < 0.17
        });
        if neck_edge {
            // Bind the entire opening, including the back neck. The diagonal
            // facings begin at this band, so the collar is one continuous cut.
            let start = pattern.anchors.len() as u32;
            for (v, lower) in [(a, false), (b, false), (a, true), (b, true)] {
                let anchor = pattern.anchors[v as usize];
                let mut offset = pattern.offsets[v as usize];
                let normal = mesh.normals[anchor].map(f64::from);
                offset = add(offset, mul(normal, 0.0025));
                if lower {
                    offset[1] -= 0.010;
                }
                pattern.anchors.push(anchor);
                pattern.offsets.push(offset);
                pattern.materials.push(2);
            }
            pattern.triangles.extend([
                [start, start + 2, start + 1],
                [start + 1, start + 2, start + 3],
            ]);
        }
    }
    split_color_bands(&mut pattern, &reference);
    // A tied sash, with two separate cloth ends in front of the tunic.
    let closest = |p: V| -> usize {
        reference
            .iter()
            .enumerate()
            .filter(|(i, _)| pattern.covered[*i])
            .min_by(|(_, a), (_, b)| {
                dot(sub(**a, p), sub(**a, p)).total_cmp(&dot(sub(**b, p), sub(**b, p)))
            })
            .unwrap()
            .0
    };
    let mut strips = Vec::new();
    for side in [-1., 1.] {
        let mut points = Vec::new();
        for j in 0..=12 {
            let t = j as f64 / 12.;
            let x = 0.035 + side * 0.034 * t + 0.011 * (t * 3.3).sin();
            let y = 1.015 - t * if side < 0. { 0.202 } else { 0.163 };
            let z = 0.164 + 0.014 * (t * 3.0).sin();
            for edge in [-1., 1.] {
                let p = [x + edge * 0.014 * (1. - 0.15 * t), y, z + edge * 0.0015];
                points.push((p, closest(p)));
            }
        }
        strips.push(points);
    }
    for points in strips {
        let start = pattern.anchors.len() as u32;
        for (p, anchor) in points {
            pattern.anchors.push(anchor);
            pattern.offsets.push(sub(p, reference[anchor]));
            pattern.materials.push(3);
        }
        for j in 0..12 {
            let a = start + j * 2;
            pattern
                .triangles
                .extend([[a, a + 2, a + 1], [a + 1, a + 2, a + 3]]);
        }
    }
    lapels(&mut pattern, &reference);
    let mut groups = BTreeMap::new();
    for (&a, &o) in pattern.anchors.iter().zip(&pattern.offsets) {
        let p = add(reference[a], o);
        let key = p.map(|v| (v * 1e9).round() as i64);
        let next = groups.len();
        pattern.smooth.push(*groups.entry(key).or_insert(next));
    }
    pattern
}

/// Clip horizontal cloth panels and duplicate their boundary vertices by
/// material. Every coincident vertex shares one canonical body anchor, so
/// skinning preserves the closed seam even in the deepest training poses.
fn split_color_bands(pattern: &mut Pattern, reference: &[V]) {
    #[derive(Clone, Copy)]
    struct Vertex {
        p: V,
        a: usize,
    }
    fn clip(poly: &[Vertex], height: f64, above: bool) -> Vec<Vertex> {
        let mut out = Vec::new();
        for i in 0..poly.len() {
            let a = poly[i];
            let b = poly[(i + 1) % poly.len()];
            let inside = |v: Vertex| {
                if above {
                    v.p[1] >= height
                } else {
                    v.p[1] <= height
                }
            };
            if inside(a) {
                out.push(a);
            }
            if inside(a) != inside(b) {
                let t = (height - a.p[1]) / (b.p[1] - a.p[1]);
                let mut p = add(a.p, mul(sub(b.p, a.p), t));
                p[1] = height;
                out.push(Vertex {
                    p,
                    a: if t < 0.5 {
                        a.a
                    } else if t > 0.5 {
                        b.a
                    } else {
                        a.a.min(b.a)
                    },
                });
            }
        }
        out
    }
    let limits = [
        f64::NEG_INFINITY,
        0.145,
        0.31,
        0.875,
        0.905,
        0.976,
        1.04,
        f64::INFINITY,
    ];
    let mats = [5, 3, 1, 2, 0, 3, 0];
    let original = std::mem::take(&mut pattern.triangles);
    let old_anchors = std::mem::take(&mut pattern.anchors);
    let old_offsets = std::mem::take(&mut pattern.offsets);
    let old_materials = std::mem::take(&mut pattern.materials);
    let mut vertices = BTreeMap::new();
    let mut canonical: BTreeMap<[i64; 3], (usize, V)> = BTreeMap::new();
    for tri in original {
        let poly = tri.map(|i| Vertex {
            p: add(reference[old_anchors[i as usize]], old_offsets[i as usize]),
            a: old_anchors[i as usize],
        });
        let centre = mul(poly.iter().fold([0.; 3], |s, v| add(s, v.p)), 1. / 3.);
        let sleeve = is_arm(centre);
        for band in 0..mats.len() {
            let lo = limits[band];
            let hi = limits[band + 1];
            let mut polygon = poly.to_vec();
            if lo.is_finite() {
                polygon = clip(&polygon, lo, true);
            }
            if hi.is_finite() && !polygon.is_empty() {
                polygon = clip(&polygon, hi, false);
            }
            if polygon.len() < 3 {
                continue;
            }
            let mat = if sleeve || tri.iter().all(|&i| old_materials[i as usize] == 2) {
                old_materials[tri[0] as usize]
            } else {
                mats[band]
            };
            let mut ids = Vec::new();
            for v in polygon {
                let pos = v.p.map(|x| (x * 1e9).round() as i64);
                let (anchor, point) = *canonical.entry(pos).or_insert((v.a, v.p));
                let id = *vertices.entry((pos, mat)).or_insert_with(|| {
                    let id = pattern.anchors.len() as u32;
                    pattern.anchors.push(anchor);
                    pattern.offsets.push(sub(point, reference[anchor]));
                    pattern.materials.push(mat);
                    id
                });
                ids.push(id);
            }
            for j in 1..ids.len() - 1 {
                let t = [ids[0], ids[j], ids[j + 1]];
                if t[0] != t[1] && t[0] != t[2] && t[1] != t[2] {
                    pattern.triangles.push(t);
                }
            }
        }
    }
}

fn lapels(pattern: &mut Pattern, reference: &[V]) {
    let surface: Vec<V> = pattern
        .anchors
        .iter()
        .zip(&pattern.offsets)
        .map(|(&a, &o)| add(reference[a], o))
        .collect();
    let front_z = |x: f64, y: f64| -> f64 {
        let mut z = f64::NEG_INFINITY;
        for tri in &pattern.triangles {
            let [a, b, c] = tri.map(|i| surface[i as usize]);
            let den = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
            if den.abs() < 1e-12 {
                continue;
            }
            let u = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) / den;
            let v = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) / den;
            if u >= 0. && v >= 0. && u + v <= 1. {
                z = z.max(u * a[2] + v * b[2] + (1. - u - v) * c[2]);
            }
        }
        if !z.is_finite() {
            let p = surface
                .iter()
                .filter(|p| p[2] > 0.025)
                .min_by(|a, b| {
                    ((a[0] - x).powi(2) + (a[1] - y).powi(2))
                        .total_cmp(&((b[0] - x).powi(2) + (b[1] - y).powi(2)))
                })
                .unwrap();
            z = p[2];
        }
        z + 0.004
    };
    let mut ribbons = Vec::new();
    // Inner facing is drawn first; the longer outer diagonal overlaps it.
    for (a, b) in [
        ([0.095f64, 1.384], [-0.045, 1.229]),
        ([-0.095, 1.384], [0.145, 1.084]),
    ] {
        // A cloth facing inside a narrow rolled binding reads as a sewn collar,
        // rather than two flat decorative stripes crossing over the chest.
        for inset in [false, true] {
            let mut points = Vec::new();
            let d = [b[0] - a[0], b[1] - a[1]];
            let length = (d[0] * d[0] + d[1] * d[1]).sqrt();
            let across = [-d[1] / length, d[0] / length];
            for j in 0..=36 {
                let t = j as f64 / 36.;
                for side in [-1., 1.] {
                    let width = if inset { 0.0105 } else { 0.015 } * smooth(t / 0.10);
                    let x = mix(a[0], b[0], t) + across[0] * side * width;
                    let y = mix(a[1], b[1], t) + across[1] * side * width;
                    let p = [x, y, front_z(x, y) + if inset { 0.0015 } else { 0. }];
                    let anchor = reference
                        .iter()
                        .enumerate()
                        .min_by(|(_, a), (_, b)| {
                            dot(sub(**a, p), sub(**a, p)).total_cmp(&dot(sub(**b, p), sub(**b, p)))
                        })
                        .unwrap()
                        .0;
                    points.push((p, anchor));
                }
            }
            ribbons.push((points, if inset { 0 } else { 2 }));
        }
    }
    for (points, material) in ribbons {
        let start = pattern.anchors.len() as u32;
        for (p, anchor) in points {
            pattern.anchors.push(anchor);
            pattern.offsets.push(sub(p, reference[anchor]));
            pattern.materials.push(material);
        }
        for j in 0..36 {
            let a = start + j * 2;
            for mut tri in [[a, a + 1, a + 2], [a + 1, a + 3, a + 2]] {
                let [p, q, r] = tri.map(|i| {
                    add(
                        reference[pattern.anchors[i as usize]],
                        pattern.offsets[i as usize],
                    )
                });
                if cross(sub(q, p), sub(r, p))[2] < 0. {
                    tri.swap(1, 2);
                }
                pattern.triangles.push(tri);
            }
        }
    }
}
fn patterns() -> &'static Patterns {
    PATTERNS.get_or_init(|| {
        let mesh = Pack::load()
            .expect("validated embedded body")
            .evaluate(0., 0.)
            .expect("neutral body");
        Patterns {
            reference: mesh.positions.iter().map(|p| p.map(f64::from)).collect(),
            outfits: [make_pattern(&mesh, 1), make_pattern(&mesh, 2)],
        }
    })
}

pub(crate) fn palette(outfit: u8, cloth_color: f32) -> [[f32; 3]; 6] {
    let c = f64::from(cloth_color.clamp(-1., 1.));
    let base = if outfit == 1 {
        [
            [0.125, 0.30, 0.315],
            [0.105, 0.16, 0.215],
            [0.80, 0.765, 0.62],
            [0.075, 0.125, 0.14],
            [0.68, 0.48, 0.23],
            [0.065, 0.075, 0.085],
        ]
    } else {
        [
            [0.69, 0.57, 0.40],
            [0.14, 0.205, 0.29],
            [0.31, 0.235, 0.17],
            [0.105, 0.145, 0.195],
            [0.68, 0.36, 0.20],
            [0.075, 0.065, 0.055],
        ]
    };
    std::array::from_fn(|m| {
        std::array::from_fn(|k| {
            let shift = if m == 0 || m == 1 {
                c * [0.13, 0.075, -0.075][k]
            } else {
                0.
            };
            (base[m][k] + shift).clamp(0.025, 0.95) as f32
        })
    })
}

/// Reset the study material below the neck to skin before adding clothing.
/// Facial pigment is untouched, including the user's lips and complexion.
pub fn tint(mesh: &mut Mesh, outfit: u8) {
    if !(1..=2).contains(&outfit) {
        return;
    }
    let l = mesh.look;
    let light = (-l.skin_tone).max(0.);
    let deep = l.skin_tone.max(0.);
    let skin = [
        0.917 + 0.059 * light - 0.35 * deep + 0.021 * l.skin_warmth,
        0.708 + 0.126 * light - 0.365 * deep + 0.006 * l.skin_warmth,
        0.587 + 0.158 * light - 0.34 * deep - 0.064 * l.skin_warmth,
    ];
    for (i, p) in patterns().reference.iter().enumerate() {
        if p[1] < 1.46 {
            mesh.colors[i] = skin.map(|c| c.clamp(0.015, 1.));
        }
    }
}

/// Fit a garment to a shaped, unposed body. Skin with its `anchors` afterwards.
pub fn dress(mesh: &Mesh, outfit: u8, cloth_color: f32) -> Outfit {
    if !(1..=2).contains(&outfit) {
        return Outfit {
            covered: vec![false; mesh.positions.len()],
            ..Outfit::default()
        };
    }
    let pattern = &patterns().outfits[outfit as usize - 1];
    let colors = palette(outfit, cloth_color);
    let positions: Vec<[f32; 3]> = pattern
        .anchors
        .iter()
        .zip(&pattern.offsets)
        .map(|(&id, off)| {
            let ease = fit_ease(mesh, id);
            std::array::from_fn(|k| {
                (f64::from(mesh.positions[id][k]) + off[k] * mesh.scale * ease) as f32
            })
        })
        .collect();
    let mut normals = vec![[0f64; 3]; positions.len()];
    for &[a, b, c] in &pattern.triangles {
        let [p, q, r] = [a, b, c].map(|i| positions[i as usize].map(f64::from));
        let n = cross(sub(q, p), sub(r, p));
        for i in [a, b, c] {
            normals[i as usize] = add(normals[i as usize], n);
        }
    }
    let mut sums = vec![[0f64; 3]; pattern.smooth.iter().copied().max().unwrap_or(0) + 1];
    for (n, &g) in normals.iter().zip(&pattern.smooth) {
        sums[g] = add(sums[g], *n);
    }
    for (n, &g) in normals.iter_mut().zip(&pattern.smooth) {
        *n = sums[g];
    }
    Outfit {
        positions,
        normals: normals
            .into_iter()
            .map(|n| unit(n).map(|x| x as f32))
            .collect(),
        colors: pattern
            .materials
            .iter()
            .map(|&m| colors[m as usize])
            .collect(),
        triangles: pattern.triangles.clone(),
        anchors: pattern.anchors.clone(),
        covered: pattern.covered.clone(),
    }
}

// Preserve the neutral cut and add a little extra fabric when a body section
// grows. One factor per canonical anchor keeps material seams exactly welded.
fn fit_ease(mesh: &Mesh, id: usize) -> f64 {
    let reference = patterns().reference[id];
    if reference[1] < 0.145 || reference[1] > 1.40 {
        return 1.;
    }
    let current = mesh.positions[id].map(|v| f64::from(v) / mesh.scale);
    let center = if is_arm(reference) {
        arm(reference).1
    } else if reference[1] < 0.84 {
        [
            (if reference[0] == 0. {
                0.
            } else {
                reference[0].signum()
            }) * (0.1104 + (0.8654 - reference[1]) * 0.151),
            reference[1],
            0.02,
        ]
    } else {
        [0., reference[1], 0.014]
    };
    let radius = |p: V| ((p[0] - center[0]).powi(2) + (p[2] - center[2]).powi(2)).sqrt();
    (1. + 0.5 * (radius(current) / radius(reference).max(0.025) - 1.).max(0.)).min(1.3)
}

/// Compact neutral garment guides consumed by studio-wardrobe.js.
pub fn data() -> Value {
    let p = patterns();
    json!({"reference":p.reference.iter().flatten().copied().collect::<Vec<_>>(),
        "skin":p.reference.iter().map(|v|u8::from(v[1]<1.46)).collect::<Vec<_>>(),
        "outfits":p.outfits.iter().map(|o|json!({
            "offsets":o.offsets.iter().flatten().copied().collect::<Vec<_>>(),
            "anchors":o.anchors,"materials":o.materials,
            "smooth":o.smooth,
            "triangles":o.triangles.iter().flatten().copied().collect::<Vec<_>>(),
            "covered":o.covered.iter().map(|&b|u8::from(b)).collect::<Vec<_>>()
        })).collect::<Vec<_>>()})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn v10_extreme_proportions_keep_garments_finite_and_seams_welded() {
        let pack = Pack::load().unwrap();
        let keys = [
            "neck_width",
            "chest_width",
            "waist_width",
            "hip_width",
            "arm_girth",
            "thigh_girth",
            "calf_girth",
            "torso_depth",
        ];
        for bits in [0u16, 255, 85, 170, 15, 240] {
            let values = BTreeMap::from(keys.map(|k| {
                let i = keys.iter().position(|n| *n == k).unwrap();
                (k.into(), if bits & (1 << i) == 0 { -1. } else { 1. })
            }));
            let mesh = pack.shape(&values).unwrap();
            for style in [1, 2] {
                let cloth = dress(&mesh, style, 0.);
                assert!(cloth
                    .positions
                    .iter()
                    .flatten()
                    .chain(cloth.normals.iter().flatten())
                    .all(|x| x.is_finite()));
                assert!(cloth
                    .normals
                    .iter()
                    .all(|n| (dot(n.map(f64::from), n.map(f64::from)) - 1.).abs() < 1e-5));
                let mut seams = BTreeMap::new();
                for (i, &g) in patterns().outfits[style as usize - 1]
                    .smooth
                    .iter()
                    .enumerate()
                {
                    if let Some(&j) = seams.get(&g) {
                        assert_eq!(
                            cloth.positions[i], cloth.positions[j],
                            "opened seam at {bits}"
                        );
                    } else {
                        seams.insert(g, i);
                    }
                }
                assert!(cloth.positions.iter().all(|p| p[1] >= -1e-7));
            }
        }
    }
    #[test]
    fn neutral_study_stays_untouched() {
        let mut m = Pack::load().unwrap().evaluate(0., 0.).unwrap();
        let c = m.colors.clone();
        tint(&mut m, 0);
        let o = dress(&m, 0, 0.);
        assert_eq!(m.colors, c);
        assert!(o.positions.is_empty());
        assert!(o.covered.iter().all(|&b| !b));
    }
    #[test]
    fn both_outfits_fit_all_body_presets_and_have_finite_normals() {
        let pack = Pack::load().unwrap();
        for preset in ["willow", "ember", "stone"] {
            let mut m = pack.shape(&crate::params::preset(preset).unwrap()).unwrap();
            for style in [1, 2] {
                tint(&mut m, style);
                let o = dress(&m, style, 0.);
                assert_eq!(o.covered.len(), 13380);
                assert!(o.covered.iter().filter(|&&b| b).count() > 2500);
                assert_eq!(o.positions.len(), o.anchors.len());
                assert_eq!(o.colors.len(), o.anchors.len());
                assert!(o.anchors.iter().all(|&i| i < 13380));
                assert!(o
                    .triangles
                    .iter()
                    .flatten()
                    .all(|&i| (i as usize) < o.positions.len()));
                assert!(o
                    .positions
                    .iter()
                    .flatten()
                    .chain(o.normals.iter().flatten())
                    .all(|x| x.is_finite()));
                assert!(o.normals.iter().all(|n| {
                    let d = n.iter().map(|v| v * v).sum::<f32>();
                    d > 0.99 && d < 1.01
                }));
            }
        }
    }
    #[test]
    fn shared_guides_reconstruct_world_positions() {
        let mesh = Pack::load()
            .unwrap()
            .shape(&crate::params::preset("stone").unwrap())
            .unwrap();
        let shared = data();
        for style in [1, 2] {
            let o = dress(&mesh, style, 0.4);
            let p = &shared["outfits"][style as usize - 1];
            for (i, &anchor) in o.anchors.iter().enumerate() {
                for k in 0..3 {
                    let expected = (f64::from(mesh.positions[anchor][k])
                        + p["offsets"][i * 3 + k].as_f64().unwrap()
                            * mesh.scale
                            * fit_ease(&mesh, anchor)) as f32;
                    assert_eq!(expected, o.positions[i][k]);
                }
            }
        }
    }
    #[test]
    fn material_seams_remain_welded_after_any_anchor_transform_and_soles_touch_ground() {
        let p = patterns();
        for pattern in &p.outfits {
            let mut seams = BTreeMap::new();
            for (i, &g) in pattern.smooth.iter().enumerate() {
                if let Some(&j) = seams.get(&g) {
                    assert_eq!(
                        pattern.anchors[i], pattern.anchors[j],
                        "a split seam must share its skin influence"
                    );
                    assert_eq!(
                        pattern.offsets[i], pattern.offsets[j],
                        "split seam positions must remain bit exact"
                    );
                } else {
                    seams.insert(g, i);
                }
            }
            assert!(p
                .reference
                .iter()
                .enumerate()
                .filter(|(_, v)| v[1] < 0.09)
                .all(|(i, _)| pattern.covered[i]));
        }
        let pack = Pack::load().unwrap();
        for id in ["willow", "ember", "stone"] {
            let mesh = pack.shape(&crate::params::preset(id).unwrap()).unwrap();
            for style in [1, 2] {
                let cloth = dress(&mesh, style, 0.);
                let bottom = cloth
                    .positions
                    .iter()
                    .map(|v| v[1])
                    .fold(f32::INFINITY, f32::min);
                assert!(bottom.abs() < 2e-6, "{id}/{style} shoe floor {bottom}");
            }
        }
    }
}

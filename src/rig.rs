//! CC0 MakeHuman skeleton, four-influence skinning, and continuous full-body poses.
//! The browser solver consumes the same ordered skeleton and weight tables.
use crate::geometry::Mesh;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

type V = [f32; 3];
type Q = [f32; 4];
const ID: Q = [0., 0., 0., 1.];

#[derive(Clone, Debug)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub rest: V,
    pub posed: V,
    /// World rotation from the bind pose, in xyzw order.
    pub rotation: Q,
}
#[derive(Clone, Debug)]
pub struct Rig {
    pub bones: Vec<Bone>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub head: usize,
}
struct Def {
    name: String,
    parent: Option<usize>,
    head: usize,
    tail: usize,
}
struct Pack {
    bones: Vec<Def>,
    anchors: Vec<Vec<usize>>,
    indices: BTreeMap<String, usize>,
    joints: Vec<[u16; 4]>,
    weights: Vec<[f32; 4]>,
}
fn pack() -> &'static Pack {
    static PACK: OnceLock<Pack> = OnceLock::new();
    PACK.get_or_init(|| {
        let s: Value = serde_json::from_str(include_str!("../assets/default.mhskel")).unwrap();
        let w: Value = serde_json::from_str(include_str!("../assets/default_weights.mhw")).unwrap();
        let mut used = BTreeSet::new();
        let mut body = false;
        for line in include_str!("../assets/base.obj").lines() {
            let fields: Vec<_> = line.split_whitespace().collect();
            match fields.first().copied() {
                Some("g") => body = fields[1..].contains(&"body"),
                Some("f") if body => {
                    for field in &fields[1..] {
                        used.insert(field.split('/').next().unwrap().parse::<usize>().unwrap() - 1);
                    }
                }
                _ => (),
            }
        }
        let remap: BTreeMap<_, _> = used.into_iter().enumerate().map(|(i, x)| (x, i)).collect();
        let anchor_names: Vec<_> = s["joints"].as_object().unwrap().keys().cloned().collect();
        let anchors = anchor_names
            .iter()
            .map(|name| {
                s["joints"][name]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_u64().unwrap() as usize)
                    .collect()
            })
            .collect();
        let mut bones = Vec::new();
        let mut indices = BTreeMap::new();
        fn visit(
            name: &str,
            s: &Value,
            anchors: &[String],
            bones: &mut Vec<Def>,
            indices: &mut BTreeMap<String, usize>,
        ) {
            if indices.contains_key(name) {
                return;
            }
            let b = &s["bones"][name];
            let parent = b["parent"].as_str().map(|p| {
                visit(p, s, anchors, bones, indices);
                indices[p]
            });
            indices.insert(name.to_owned(), bones.len());
            bones.push(Def {
                name: name.to_owned(),
                parent,
                head: anchors
                    .binary_search(&b["head"].as_str().unwrap().to_owned())
                    .unwrap(),
                tail: anchors
                    .binary_search(&b["tail"].as_str().unwrap().to_owned())
                    .unwrap(),
            });
        }
        for name in s["bones"].as_object().unwrap().keys() {
            visit(name, &s, &anchor_names, &mut bones, &mut indices);
        }
        let mut all = vec![Vec::<(u16, f32)>::new(); remap.len()];
        for (name, entries) in w["weights"].as_object().unwrap() {
            for pair in entries.as_array().unwrap() {
                if let Some(&i) = remap.get(&(pair[0].as_u64().unwrap() as usize)) {
                    all[i].push((indices[name] as u16, pair[1].as_f64().unwrap() as f32));
                }
            }
        }
        let mut joints = Vec::new();
        let mut weights = Vec::new();
        for mut entries in all {
            entries.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            entries.truncate(4);
            if entries.is_empty() {
                entries.push((indices["root"] as u16, 1.));
            }
            let sum: f32 = entries.iter().map(|x| x.1).sum();
            let mut j = [0; 4];
            let mut w = [0.; 4];
            for (k, &(bone, weight)) in entries.iter().enumerate() {
                j[k] = bone;
                w[k] = weight / sum;
            }
            joints.push(j);
            weights.push(w);
        }
        Pack {
            bones,
            anchors,
            indices,
            joints,
            weights,
        }
    })
}

/// Compact numeric tables; source indices refer to the original 19,158 OBJ points.
pub fn data() -> Value {
    let p = pack();
    json!({"bones": p.bones.iter().map(|b| json!([b.name,b.parent,b.head,b.tail])).collect::<Vec<_>>(),
        "anchors": p.anchors,
        "joints": p.joints.iter().flatten().copied().collect::<Vec<_>>(),
        "weights": p.weights.iter().flatten().copied().collect::<Vec<_>>()})
}

fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: V, s: f32) -> V {
    a.map(|x| x * s)
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn len(a: V) -> f32 {
    dot(a, a).sqrt()
}
fn unit(a: V) -> V {
    mul(a, 1. / len(a).max(1e-12))
}
fn mix(a: V, b: V, t: f32) -> V {
    add(mul(a, 1. - t), mul(b, t))
}
fn qm(a: Q, b: Q) -> Q {
    let v = add(
        add(mul([b[0], b[1], b[2]], a[3]), mul([a[0], a[1], a[2]], b[3])),
        cross([a[0], a[1], a[2]], [b[0], b[1], b[2]]),
    );
    [
        v[0],
        v[1],
        v[2],
        a[3] * b[3] - dot([a[0], a[1], a[2]], [b[0], b[1], b[2]]),
    ]
}
fn qr(q: Q, v: V) -> V {
    let t = mul(cross([q[0], q[1], q[2]], v), 2.);
    add(v, add(mul(t, q[3]), cross([q[0], q[1], q[2]], t)))
}
fn axis(v: V, degrees: f32) -> Q {
    let a = degrees.to_radians() * 0.5;
    let v = mul(unit(v), a.sin());
    [v[0], v[1], v[2], a.cos()]
}
fn align(a: V, b: V) -> Q {
    let a = unit(a);
    let b = unit(b);
    let c = dot(a, b).clamp(-1., 1.);
    if c < -0.999999 {
        return axis(
            cross(
                a,
                if a[0].abs() < 0.9 {
                    [1., 0., 0.]
                } else {
                    [0., 1., 0.]
                },
            ),
            180.,
        );
    }
    let v = cross(a, b);
    let s = (2. * (1. + c)).sqrt().max(1e-12);
    [v[0] / s, v[1] / s, v[2] / s, s * 0.5]
}
fn slerp(a: Q, mut b: Q, t: f32) -> Q {
    let mut c: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    if c < 0. {
        b = b.map(|x| -x);
        c = -c;
    }
    let (u, v) = if c > 0.9995 {
        (1. - t, t)
    } else {
        let angle = c.clamp(-1., 1.).acos();
        (
            ((1. - t) * angle).sin() / angle.sin(),
            (t * angle).sin() / angle.sin(),
        )
    };
    let q: Q = std::array::from_fn(|i| a[i] * u + b[i] * v);
    let n = q.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
    q.map(|x| x / n)
}
fn direction(rest: V, target: V, amount: f32) -> V {
    qr(slerp(ID, align(rest, target), amount), rest)
}
fn transformed(b: &Bone, p: V) -> V {
    add(qr(b.rotation, sub(p, b.rest)), b.posed)
}

/// Skin one original body vertex. Accessories can use the same world transforms.
pub fn skin_point(rig: &Rig, index: usize, position: V) -> V {
    let mut p = [0.; 3];
    for k in 0..4 {
        p = add(
            p,
            mul(
                transformed(&rig.bones[rig.joints[index][k] as usize], position),
                rig.weights[index][k],
            ),
        );
    }
    p
}

fn hinge(start: V, end: V, pole: V, a: f32, b: f32) -> V {
    let line = unit(sub(end, start));
    let d = len(sub(end, start)).clamp((a - b).abs() + 1e-6, a + b - 1e-6);
    let along = (a * a - b * b + d * d) / (2. * d);
    let mut normal = sub(pole, mul(line, dot(line, pole)));
    if len(normal) < 1e-6 {
        normal = cross(line, [1., 0., 0.]);
    }
    add(
        start,
        add(
            mul(line, along),
            mul(unit(normal), (a * a - along * along).max(0.).sqrt()),
        ),
    )
}

/// Solve in the already shaped and height-scaled neutral mesh coordinate system.
pub fn solve(mesh: &Mesh, pose: u8, amount: f32) -> Rig {
    let p = pack();
    let anchors: Vec<V> = p
        .anchors
        .iter()
        .map(|ids| {
            mul(
                ids.iter().fold([0.; 3], |a, &i| add(a, mesh.source[i])),
                1. / ids.len() as f32,
            )
        })
        .collect();
    let rest: Vec<V> = p.bones.iter().map(|b| anchors[b.head]).collect();
    let tails: Vec<V> = p.bones.iter().map(|b| anchors[b.tail]).collect();
    let mut rig = Rig {
        bones: p
            .bones
            .iter()
            .enumerate()
            .map(|(i, b)| Bone {
                name: b.name.clone(),
                parent: b.parent,
                rest: rest[i],
                posed: rest[i],
                rotation: ID,
            })
            .collect(),
        joints: p.joints.clone(),
        weights: p.weights.clone(),
        head: p.indices["head"],
    };
    let amount = if amount.is_finite() {
        amount.clamp(0., 1.)
    } else {
        1.
    };
    let pose = if pose <= 8 { pose } else { 0 };
    let amount = if pose == 0 { 0. } else { amount };
    // Smooth endpoint acceleration while preserving all authored intermediate frames.
    let amount = amount * amount * (3. - 2. * amount);
    let mirror = if mesh.look.pose_mirror == 1 { -1. } else { 1. };
    let control = |v: f32| if v.is_finite() { v.clamp(-1., 1.) } else { 0. };
    let extra_yaw = control(mesh.look.head_yaw) * 55.;
    // Positive pitch is a nod down; the character faces +Z.
    let extra_pitch = control(mesh.look.head_pitch) * 35.;
    if amount == 0.
        && extra_yaw == 0.
        && extra_pitch == 0.
        && control(mesh.look.hand_left) == 0.
        && control(mesh.look.hand_right) == 0.
    {
        return rig;
    }
    let index = |name: &str| p.indices[name];
    let get = |name: &str| rest[index(name)];
    let root = get("root");
    let neck = get("neck01");
    let mid = mul(add(get("upperleg01.L"), get("upperleg01.R")), 0.5);
    let h = mesh
        .positions
        .iter()
        .map(|v| v[1])
        .fold(f32::NEG_INFINITY, f32::max)
        - mesh
            .positions
            .iter()
            .map(|v| v[1])
            .fold(f32::INFINITY, f32::min);
    let (offset, lower, lean, yaw, hip_yaw, head_yaw) = match pose {
        7 => (0., 0.76, 0., -10., 0., -18.),
        8 => (-0.055, 0.84, -3., 24., 12., 38.),
        4 => (-0.045, 0.77, -8., 15., 21., 25.),
        5 => (-0.068, 0.985, 3., 16., 8., 22.),
        6 => (-0.096, 0.98, 25., 7., -5., 24.),
        3 => (-0.055, 0.985, 0., 0., 0., 0.),
        _ => (0., 1., 0., 0., 0., 0.),
    };
    let (offset, lean, yaw, hip_yaw, head_yaw) = (
        offset * mirror,
        lean * mirror,
        yaw * mirror,
        hip_yaw * mirror,
        head_yaw * mirror,
    );
    let center = mix(mid, [mid[0] + offset * h, mid[1] * lower, mid[2]], amount);
    let body_q = slerp(
        ID,
        qm(axis([0., 0., 1.], lean), axis([0., 1., 0.], yaw)),
        amount,
    );
    let hip_q = axis([0., 1., 0.], hip_yaw * amount);
    let qroot = add(center, qr(hip_q, sub(root, mid)));
    let torso = |v: V| add(qroot, qr(body_q, sub(v, root)));
    let qneck = torso(neck);
    let mut targets = BTreeMap::<String, (V, Q)>::new();
    // Every bone in a split upper/lower limb uses the same rigid segment frame.
    let segment = |a: V, b: V, x: V, y: V, reference: Q| {
        let q = qm(align(qr(reference, sub(b, a)), sub(y, x)), reference);
        (x, q)
    };
    let set_segment = |targets: &mut BTreeMap<String, (V, Q)>,
                       names: &[&str],
                       suffix: &str,
                       a: V,
                       b: V,
                       x: V,
                       y: V,
                       reference: Q| {
        let (origin, q) = segment(a, b, x, y, reference);
        for name in names {
            let name = format!("{name}{suffix}");
            targets.insert(name.clone(), (add(origin, qr(q, sub(get(&name), a))), q));
        }
    };
    for (side, sign) in [(".L", 1.), (".R", -1.)] {
        let authored_sign = sign * mirror;
        let left = authored_sign > 0.;
        let sh = get(&format!("upperarm01{side}"));
        let el = get(&format!("lowerarm01{side}"));
        let wr = get(&format!("wrist{side}"));
        let hip = get(&format!("upperleg01{side}"));
        let knee = get(&format!("lowerleg01{side}"));
        let ankle = get(&format!("foot{side}"));
        let foot = sub(tails[index(&format!("foot{side}"))], ankle);
        let sign = authored_sign;
        let (mut upper, mut lower, mut hand) = match pose {
            0 => (
                sub(el, sh),
                sub(wr, el),
                sub(get(&format!("finger3-1{side}")), wr),
            ),
            7 if left => ([0.58, 0.50, 0.64], [-0.36, 0.84, 0.42], [-0.18, 0.94, 0.28]),
            7 => ([-0.52, -0.20, 0.83], [0.14, 0.08, 0.99], [0.12, 0.06, 0.99]),
            8 if left => ([0.70, 0.57, 0.42], [0.28, 0.91, 0.30], [0.04, 0.98, 0.20]),
            8 => (
                [-0.61, -0.68, 0.40],
                [0.42, -0.78, 0.46],
                [0.64, -0.54, 0.55],
            ),
            1 => (
                [sign * 0.84, 0.53, 0.10],
                [sign * 0.72, 0.69, 0.10],
                [sign * 0.70, 0.70, 0.10],
            ),
            2 => (
                [sign * 0.65, -0.74, 0.17],
                [sign * 0.10, 0.91, 0.40],
                [sign * 0.12, 0.96, 0.20],
            ),
            3 => (
                [sign * 0.63, -0.65, 0.30],
                [-sign * 0.12, 0.90, 0.30],
                [sign * 0.10, 0.96, 0.20],
            ),
            4 if left => ([1., 0.02, 0.16], [1., 0.09, 0.11], [1., 0.05, 0.08]),
            4 => ([-0.65, -0.74, 0.18], [0.88, 0.22, 0.42], [0.94, 0.12, 0.31]),
            5 if left => ([0.94, -0.18, 0.35], [0.05, 1., 0.12], [0.15, 1., 0.15]),
            5 => (
                [-0.70, -0.68, 0.14],
                [-0.35, -0.90, 0.25],
                [-1., -0.05, 0.10],
            ),
            6 if left => ([0.83, -0.48, 0.32], [0.30, 0.88, 0.42], [0.25, 0.95, 0.15]),
            _ => ([-0.38, -0.90, 0.20], [0.90, 0.35, 0.35], [0.88, 0.50, 0.12]),
        };
        if pose != 0 {
            upper[0] *= mirror;
            lower[0] *= mirror;
            hand[0] *= mirror;
        }
        let sign = sign * mirror;
        // Scapulohumeral rhythm: upward clavicle/scapula rotation shares about
        // one third of the arm elevation. The shoulder girdle keeps its length.
        let elevation = unit(upper)[1].asin() - unit(sub(el, sh))[1].asin();
        let scap = (elevation.to_degrees() / 3.).clamp(0., 30.);
        let clav = get(&format!("clavicle{side}"));
        let clav_pos = torso(clav);
        let scap_q = qm(body_q, axis([0., 0., 1.], sign * scap * amount));
        let qsh = add(clav_pos, qr(scap_q, sub(sh, clav)));
        for name in ["clavicle", "shoulder01"] {
            let name = format!("{name}{side}");
            targets.insert(
                name.clone(),
                (add(clav_pos, qr(scap_q, sub(get(&name), clav))), scap_q),
            );
        }
        let qel = add(
            qsh,
            direction(
                qr(body_q, sub(el, sh)),
                mul(unit(upper), len(sub(el, sh))),
                amount,
            ),
        );
        let qwr = add(
            qel,
            direction(
                qr(body_q, sub(wr, el)),
                mul(unit(lower), len(sub(wr, el))),
                amount,
            ),
        );
        set_segment(
            &mut targets,
            &["upperarm01", "upperarm02"],
            side,
            sh,
            el,
            qsh,
            qel,
            body_q,
        );
        set_segment(
            &mut targets,
            &["lowerarm01", "lowerarm02"],
            side,
            el,
            wr,
            qel,
            qwr,
            body_q,
        );
        let fore_q = targets[&format!("lowerarm01{side}")].1;
        let palm_axis = sub(get(&format!("finger3-1{side}")), wr);
        let hand_dir = direction(
            qr(body_q, palm_axis),
            mul(unit(hand), len(palm_axis)),
            amount,
        );
        let hand_q = qm(align(qr(fore_q, palm_axis), hand_dir), fore_q);
        targets.insert(format!("wrist{side}"), (qwr, hand_q));
        let qhip = add(center, qr(hip_q, sub(hip, mid)));
        let a = len(sub(knee, hip));
        let b = len(sub(ankle, knee));
        let (qknee, qankle, foot_q) = if left && matches!(pose, 3 | 5 | 6) {
            let (mut thigh, mut shin, mut tip) = match pose {
                3 => ([0.35, 0.55, 0.76], [-0.20, -0.97, -0.12], [0., -0.65, 0.76]),
                5 => (
                    [0.82, 0.38, 0.55],
                    [-0.28, -0.96, -0.04],
                    [0.55, -0.75, 0.35],
                ),
                _ => ([0.94, 0.34, 0.06], [1., 0.16, 0.04], [-0.12, 0.98, 0.15]),
            };
            thigh[0] *= mirror;
            shin[0] *= mirror;
            tip[0] *= mirror;
            let k = add(
                qhip,
                direction(qr(hip_q, sub(knee, hip)), mul(unit(thigh), a), amount),
            );
            let an = add(
                k,
                direction(qr(hip_q, sub(ankle, knee)), mul(unit(shin), b), amount),
            );
            (k, an, slerp(ID, align(foot, tip), amount))
        } else {
            let dest = match pose {
                4 if left => [mirror * 0.26 * h, ankle[1], 0.045 * h],
                4 => [-mirror * 0.43 * h, ankle[1], -0.065 * h],
                7 => [sign * 0.24 * h, ankle[1], 0.015 * h],
                8 if left => [mirror * 0.12 * h, ankle[1], 0.17 * h],
                8 => ankle,
                // A planted support foot stays in its original world frame;
                // the pelvis shifts over it rather than sliding it inward.
                3 | 5 | 6 => ankle,
                _ => ankle,
            };
            let mut an = mix(ankle, dest, amount);
            if pose == 8 && left {
                // Foot bones stop before the tips of the toes. Use the actual
                // plantar surface so the supporting heel never lifts off.
                let pitch = axis([1., 0., 0.], 18. * amount);
                an[1] = mesh
                    .positions
                    .iter()
                    .filter(|p| p[0] * sign > 0. && p[1] < ankle[1])
                    .map(|p| -qr(pitch, sub(*p, ankle))[1])
                    .fold(0., f32::max);
            }
            // Keep the sole height even for extreme limb-length morphs.
            let reach = (a + b) * 0.9999;
            let dy = qhip[1] - an[1];
            let horizontal = [an[0] - qhip[0], 0., an[2] - qhip[2]];
            let max_h = (reach * reach - dy * dy).max(1e-8).sqrt();
            if len(horizontal) > max_h {
                let v = mul(unit(horizontal), max_h);
                an[0] = qhip[0] + v[0];
                an[2] = qhip[2] + v[2];
            }
            let line = unit(sub(ankle, hip));
            let rest_pole = unit(sub(sub(knee, hip), mul(line, dot(sub(knee, hip), line))));
            let mut authored_pole = if pose == 7 {
                [sign * 0.65, 0., 1.]
            } else if pose == 8 {
                [sign * 0.25, 0., 1.]
            } else if pose == 4 {
                if left {
                    [1., 0., 0.55]
                } else {
                    [0.15, 0., 1.]
                }
            } else {
                [0.1, 0., 1.]
            };
            if pose == 4 {
                authored_pole[0] *= mirror;
            }
            let pole = direction(rest_pole, unit(authored_pole), amount);
            let k = hinge(qhip, an, pole, a, b);
            let turn = match pose {
                4 if left => mirror * 60.,
                4 => -mirror * 35.,
                7 => sign * 18.,
                8 if left => mirror * 12.,
                _ => 0.,
            };
            (
                k,
                an,
                qm(
                    axis([0., 1., 0.], turn * amount),
                    axis(
                        [1., 0., 0.],
                        if pose == 8 && left { 18. * amount } else { 0. },
                    ),
                ),
            )
        };
        set_segment(
            &mut targets,
            &["upperleg01", "upperleg02"],
            side,
            hip,
            knee,
            qhip,
            qknee,
            hip_q,
        );
        set_segment(
            &mut targets,
            &["lowerleg01", "lowerleg02"],
            side,
            knee,
            ankle,
            qknee,
            qankle,
            hip_q,
        );
        targets.insert(format!("foot{side}"), (qankle, foot_q));
    }
    let grip = amount
        * if matches!(pose, 2 | 3 | 4 | 6 | 7) {
            1.
        } else {
            0.
        };
    for i in 0..rig.bones.len() {
        let name = p.bones[i].name.as_str();
        let r = rest[i];
        let (mut posed, mut rotation) = if name == "root" || name.starts_with("pelvis.") {
            (add(center, qr(hip_q, sub(r, mid))), hip_q)
        } else if name.starts_with("spine")
            || name.starts_with("neck")
            || name.starts_with("breast.")
        {
            (torso(r), body_q)
        } else if name == "head" {
            (
                add(qneck, qr(body_q, sub(r, neck))),
                qm(
                    axis([0., 0., 1.], lean * 0.25 * amount),
                    qm(
                        axis([0., 1., 0.], head_yaw * amount + extra_yaw),
                        axis([1., 0., 0.], extra_pitch),
                    ),
                ),
            )
        } else if let Some(&(pos, q)) = targets.get(name) {
            (pos, q)
        } else if let Some(parent) = p.bones[i].parent {
            (
                transformed(&rig.bones[parent], r),
                rig.bones[parent].rotation,
            )
        } else {
            (torso(r), body_q)
        };
        let manual = if name.ends_with(".L") {
            control(mesh.look.hand_left)
        } else {
            control(mesh.look.hand_right)
        };
        let grip = if manual >= 0. {
            grip + (1. - grip) * manual
        } else {
            grip * (1. + manual)
        };
        if name.starts_with("finger") && (grip > 0. || manual < 0.) {
            let side = &name[name.len() - 2..];
            let digit = name.as_bytes()[6] - b'0';
            let phalanx = (name.as_bytes()[8] - b'1') as usize;
            let wrist_i = index(&format!("wrist{side}"));
            let wrist = rest[wrist_i];
            let long = unit(sub(get(&format!("finger3-1{side}")), wrist));
            let idx = get(&format!("finger2-1{side}"));
            let pinky = get(&format!("finger5-1{side}"));
            let lateral = unit(sub(idx, pinky));
            let palm = mul(
                unit(cross(long, lateral)),
                if side == ".L" { 1. } else { -1. },
            );
            let original = sub(tails[i], r);
            let correction = if digit == 1 {
                let goal = add(
                    add(
                        if phalanx == 0 {
                            idx
                        } else {
                            mul(add(idx, pinky), 0.5)
                        },
                        mul(palm, h * 0.009),
                    ),
                    mul(long, -h * 0.006),
                );
                let desired = if phalanx == 2 {
                    add(add(mul(lateral, -0.8), mul(long, 0.2)), mul(palm, 0.15))
                } else {
                    sub(goal, r)
                };
                slerp(ID, align(original, desired), grip)
            } else {
                let curl = axis(cross(long, palm), [68., 158., 228.][phalanx] * grip);
                qm(curl, slerp(ID, align(original, long), grip))
            };
            let correction = if manual < 0. {
                // Straighten each phalanx into the palm frame without scaling bones.
                let open = if digit == 1 {
                    ID
                } else {
                    align(original, long)
                };
                slerp(correction, open, -manual)
            } else {
                correction
            };
            rotation = qm(rig.bones[wrist_i].rotation, correction);
            posed = transformed(&rig.bones[p.bones[i].parent.unwrap()], r);
        }
        rig.bones[i].posed = posed;
        rig.bones[i].rotation = rotation;
    }
    // The support is the actual skinned sole, including toe/heel weights.
    // Apply one global correction, preserving every solved bone length.
    let floor = mesh
        .positions
        .iter()
        .enumerate()
        .map(|(i, &v)| skin_point(&rig, i, v)[1])
        .fold(f32::INFINITY, f32::min);
    if floor.is_finite() {
        for bone in &mut rig.bones {
            bone.posed[1] -= floor;
        }
    }
    rig
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Pack as Geometry;
    #[test]
    fn tables_are_parent_ordered_and_weights_normalized() {
        let p = pack();
        assert_eq!(p.bones.len(), 163);
        assert_eq!(p.joints.len(), 13380);
        for (i, b) in p.bones.iter().enumerate() {
            assert!(b.parent.is_none_or(|parent| parent < i));
        }
        for w in &p.weights {
            assert!((w.iter().sum::<f32>() - 1.).abs() < 2e-6);
        }
        let d = data();
        assert_eq!(d["joints"].as_array().unwrap().len(), 13380 * 4);
    }
    #[test]
    fn poses_keep_segment_lengths_and_ground_contact() {
        let mesh = Geometry::load().unwrap().evaluate(0., 0.).unwrap();
        for pose in 0..=8 {
            for amount in [0., 0.01, 0.25, 0.5, 1.] {
                let rig = solve(&mesh, pose, amount);
                for b in &rig.bones {
                    assert!(b.posed.iter().chain(&b.rotation).all(|x| x.is_finite()));
                    assert!((b.rotation.iter().map(|x| x * x).sum::<f32>() - 1.).abs() < 1e-4);
                }
                let minimum = mesh
                    .positions
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| skin_point(&rig, i, v)[1])
                    .fold(f32::INFINITY, f32::min);
                assert!(
                    minimum.abs() < 2e-6,
                    "pose {pose}, amount {amount}: floor {minimum}"
                );
                for side in [".L", ".R"] {
                    for (a, b) in [
                        ("upperarm01", "lowerarm01"),
                        ("lowerarm01", "wrist"),
                        ("upperleg01", "lowerleg01"),
                        ("lowerleg01", "foot"),
                    ] {
                        let x = &rig.bones[pack().indices[&format!("{a}{side}")]];
                        let y = &rig.bones[pack().indices[&format!("{b}{side}")]];
                        assert!(
                            (len(sub(x.rest, y.rest)) - len(sub(x.posed, y.posed))).abs() < 3e-4,
                            "{pose} {amount} {a}{side}"
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn neutral_is_identity_and_motion_is_continuous() {
        let mesh = Geometry::load().unwrap().evaluate(0., 0.).unwrap();
        for pose in 0..=8 {
            let zero = solve(&mesh, pose, 0.);
            let tiny = solve(&mesh, pose, 0.0001);
            for (i, &v) in mesh.positions.iter().enumerate() {
                assert!(len(sub(skin_point(&zero, i, v), v)) < 1e-6);
                assert!(len(sub(skin_point(&tiny, i, v), v)) < 0.001);
            }
        }
    }
    #[test]
    fn independent_controls_and_mirrored_poses_preserve_rigid_segments() {
        let mut mesh = Geometry::load().unwrap().evaluate(0., 0.).unwrap();
        for mirror in [0, 1] {
            mesh.look.pose_mirror = mirror;
            mesh.look.head_yaw = 0.6;
            mesh.look.head_pitch = -0.4;
            mesh.look.hand_left = 1.;
            mesh.look.hand_right = -1.;
            for pose in 0..=8 {
                for amount in [0., 0.5, 1.] {
                    let rig = solve(&mesh, pose, amount);
                    assert!(rig.bones[rig.head].rotation != ID);
                    for side in [".L", ".R"] {
                        for (a, b) in [
                            ("upperarm01", "lowerarm01"),
                            ("lowerarm01", "wrist"),
                            ("upperleg01", "lowerleg01"),
                            ("lowerleg01", "foot"),
                        ] {
                            let a = &rig.bones[pack().indices[&format!("{a}{side}")]];
                            let b = &rig.bones[pack().indices[&format!("{b}{side}")]];
                            assert!(
                                (len(sub(a.rest, b.rest)) - len(sub(a.posed, b.posed))).abs()
                                    < 3e-4
                            );
                        }
                    }
                    assert!(rig.bones.iter().all(|b| b
                        .posed
                        .iter()
                        .chain(&b.rotation)
                        .all(|v| v.is_finite())));
                }
            }
        }
    }
    #[test]
    fn empty_stance_keeps_the_supporting_sole_on_the_floor() {
        let mut mesh = Geometry::load().unwrap().evaluate(0., 0.).unwrap();
        for mirror in [0, 1] {
            mesh.look.pose_mirror = mirror;
            for step in 0..=8 {
                let rig = solve(&mesh, 8, step as f32 / 8.);
                for side in [-1., 1.] {
                    let min = mesh
                        .positions
                        .iter()
                        .enumerate()
                        .filter(|(_, v)| v[0] * side > 0. && v[1] < 0.12)
                        .map(|(i, &p)| skin_point(&rig, i, p)[1])
                        .fold(f32::INFINITY, f32::min);
                    assert!(min.abs() < 0.0001, "step {step}, side {side}, y={min}");
                }
            }
        }
    }
    #[test]
    fn single_leg_support_has_no_horizontal_slide() {
        let mesh = Geometry::load().unwrap().evaluate(0., 0.).unwrap();
        let ankle = pack().indices["foot.R"];
        for pose in [3, 5, 6] {
            for amount in [0.01, 0.25, 0.5, 0.75, 1.] {
                let rig = solve(&mesh, pose, amount);
                let b = &rig.bones[ankle];
                assert!(
                    (b.posed[0] - b.rest[0]).abs() < 1e-7,
                    "pose {pose} at {amount}"
                );
                assert!((b.posed[2] - b.rest[2]).abs() < 1e-7);
                assert_eq!(b.rotation, ID);
            }
        }
    }
}

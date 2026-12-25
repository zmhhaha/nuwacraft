//! One bind-space mesh per material. The CPU preview and glTF skin use the
//! same four normalized influences, including the split edges at the neck.
use crate::{
    geometry::Mesh,
    rig::{self, Bone, Rig},
};
use serde_json::{json, Value};
pub type V = [f32; 3];
pub type Q = [f32; 4];

pub struct Scene {
    pub body: Mesh,
    pub rig: Rig,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub parts: Vec<Part>,
}
pub struct Part {
    pub name: &'static str,
    pub start: usize,
    pub end: usize,
    pub triangles: Vec<[u32; 3]>,
}

pub fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
pub fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: V, m: f32) -> V {
    a.map(|x| x * m)
}
pub fn inv(q: Q) -> Q {
    [-q[0], -q[1], -q[2], q[3]]
}
pub fn product(a: Q, b: Q) -> Q {
    let [x, y, z, w] = a;
    let [u, v, k, t] = b;
    [
        w * u + x * t + y * k - z * v,
        w * v - x * k + y * t + z * u,
        w * k + x * v - y * u + z * t,
        w * t - x * u - y * v - z * k,
    ]
}
pub fn rotate(q: Q, v: V) -> V {
    let r = [q[0], q[1], q[2]];
    let t = mul(cross(r, v), 2.);
    add(v, add(mul(t, q[3]), cross(r, t)))
}
fn normalized(q: Q) -> Q {
    let norm = q.iter().map(|v| v * v).sum::<f32>().sqrt();
    q.map(|v| (v / norm).clamp(-1., 1.))
}
pub fn local(b: &Bone, bones: &[Bone]) -> (V, Q) {
    if let Some(i) = b.parent {
        let parent = &bones[i];
        let q = inv(parent.rotation);
        (
            rotate(q, sub(b.posed, parent.posed)),
            normalized(product(q, b.rotation)),
        )
    } else {
        (b.posed, normalized(b.rotation))
    }
}
fn midpoint(rig: &Rig, a: usize, b: usize) -> ([u16; 4], [f32; 4]) {
    let mut pairs = [(0u16, 0f32); 8];
    let mut n = 0;
    for i in [a, b] {
        for (&id, &weight) in rig.joints[i].iter().zip(&rig.weights[i]) {
            if weight <= 0. {
                continue;
            }
            if let Some(slot) = pairs[..n].iter_mut().find(|c| c.0 == id) {
                slot.1 += weight;
            } else {
                pairs[n] = (id, weight);
                n += 1;
            }
        }
    }
    pairs.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let sum = pairs[..4].iter().map(|p| p.1).sum::<f32>();
    (
        std::array::from_fn(|i| pairs[i].0),
        std::array::from_fn(|i| pairs[i].1 / sum),
    )
}

impl Scene {
    pub fn new(mesh: &Mesh, template: bool) -> Self {
        let look = mesh.look;
        let mut base = mesh.clone();
        // Studio templates supply the unmodified paint table. The editor
        // applies oral shading together with expressions after sampling it.
        if !template {
            crate::expression::shade_mouth(&mut base);
            crate::expression::apply(&mut base);
        }
        crate::wardrobe::tint(&mut base, look.outfit);
        let outfit = crate::wardrobe::dress(&base, look.outfit, look.cloth_color);
        let rig = rig::solve(mesh, look.pose, look.pose_amount);
        let mut edges = Vec::new();
        let mut body = if template {
            base.clone()
        } else {
            crate::surface::refine_with_edges(&base, &mut edges)
        };
        let mut joints = rig.joints.clone();
        let mut weights = rig.weights.clone();
        let mut covered = outfit.covered;
        covered.resize(base.positions.len(), false);
        for (a, b) in edges {
            let (a, b) = (a as usize, b as usize);
            let (jj, ww) = midpoint(&rig, a, b);
            joints.push(jj);
            weights.push(ww);
            covered.push(covered[a] && covered[b]);
        }
        body.triangles
            .retain(|f| !f.iter().all(|&i| covered[i as usize]));
        let mut parts = vec![Part {
            name: "body",
            start: 0,
            end: body.positions.len(),
            triangles: std::mem::take(&mut body.triangles),
        }];
        let eyes = crate::eyes::fit(&base);
        let hair = crate::hair::fit(&base);
        for (name, points, normals, colors, triangles) in [
            (
                "eyes",
                eyes.points,
                eyes.normals,
                eyes.colors,
                eyes.triangles,
            ),
            (
                "hair",
                hair.positions,
                hair.normals,
                hair.colors,
                hair.triangles,
            ),
            (
                "garment",
                outfit.positions,
                outfit.normals,
                outfit.colors,
                outfit.triangles,
            ),
        ] {
            if points.is_empty() {
                continue;
            }
            let start = body.positions.len();
            if name == "garment" {
                for &a in &outfit.anchors {
                    joints.push(rig.joints[a]);
                    weights.push(rig.weights[a]);
                }
            } else {
                joints.resize(start + points.len(), [rig.head as u16, 0, 0, 0]);
                weights.resize(start + points.len(), [1., 0., 0., 0.]);
            }
            body.positions.extend(points);
            body.normals.extend(normals);
            body.colors.extend(colors);
            parts.push(Part {
                name,
                start,
                end: body.positions.len(),
                triangles,
            });
        }
        debug_assert_eq!(joints.len(), body.positions.len());
        Self {
            body,
            rig,
            joints,
            weights,
            parts,
        }
    }
    pub fn start(&self, name: &str) -> usize {
        self.parts
            .iter()
            .find(|p| p.name == name)
            .map_or(self.body.positions.len(), |p| p.start)
    }
    pub fn posed(&self) -> Mesh {
        let mut out = self.body.clone();
        for part in &self.parts {
            out.triangles.extend(
                part.triangles
                    .iter()
                    .map(|t| t.map(|v| v + part.start as u32)),
            );
        }
        if (out.look.pose == 0 || out.look.pose_amount == 0.)
            && out.look.head_yaw == 0.
            && out.look.head_pitch == 0.
            && out.look.hand_left == 0.
            && out.look.hand_right == 0.
        {
            return out;
        }
        for i in 0..out.positions.len() {
            let mut p = [0.; 3];
            let mut n = [0.; 3];
            for (&j, &w) in self.joints[i].iter().zip(&self.weights[i]) {
                if w == 0. {
                    continue;
                }
                let b = &self.rig.bones[j as usize];
                p = add(
                    p,
                    mul(
                        add(
                            rotate(b.rotation, sub(self.body.positions[i], b.rest)),
                            b.posed,
                        ),
                        w,
                    ),
                );
                n = add(n, mul(rotate(b.rotation, self.body.normals[i]), w));
            }
            let len = n.iter().map(|v| v * v).sum::<f32>().sqrt();
            out.positions[i] = p;
            if len > 1e-9 {
                out.normals[i] = mul(n, 1. / len);
            }
        }
        out
    }
    pub fn exchange(&self) -> Value {
        let look = self.body.look;
        let bones:Vec<_>=self.rig.bones.iter().map(|b|json!({"name":b.name,"position":b.posed,"orientation":b.rotation,"rest":b.rest})).collect();
        let posed = self.posed();
        let mut feet = Vec::new();
        for side in [".L", ".R"] {
            let is_foot: Vec<_> = self
                .rig
                .bones
                .iter()
                .map(|b| {
                    b.name.ends_with(side)
                        && (b.name.starts_with("foot") || b.name.starts_with("toe"))
                })
                .collect();
            let point = (0..13380)
                .filter(|&i| is_foot[self.joints[i][0] as usize])
                .map(|i| posed.positions[i])
                .min_by(|a, b| a[1].total_cmp(&b[1]));
            if let Some(p) = point {
                feet.push(json!({"side":side.trim_start_matches('.'),"position":p,"support":p[1].abs()<0.004}));
            }
        }
        let palette = if look.outfit == 0 {
            vec![]
        } else {
            crate::wardrobe::palette(look.outfit, look.cloth_color).to_vec()
        };
        let outside = posed
            .positions
            .iter()
            .any(|p| p[0].abs() > 1.2 || p[1] < -0.18 || p[1] > 2.22);
        // Scene format shared with the offline editor and InkPose. Keep its
        // version independent of MCP releases that leave the evaluator intact.
        json!({"version":"1.0.0","mirror":look.pose_mirror,"headYaw":look.head_yaw,"headPitch":look.head_pitch,"handLeft":look.hand_left,"handRight":look.hand_right,"pose":look.pose,"amount":look.pose_amount,"outfit":look.outfit,"garmentPaletteSrgb":palette,
          "frame":if look.pose>0 && look.pose_amount>0. {8}else{0},
          "seconds":if look.pose>0 && look.pose_amount>0. {1.0}else{0.0},
          "hand":if [2,3,4,6,7].contains(&look.pose) && look.pose_amount>0. {"closing"}else{"open"},
          "units":"m","up":"+Y","front":"+Z","jointSpace":"world","orientation":"xyzw","joints":bones,"feet":feet,
          "camera":{"width":1000,"height":1000,"span":2.4,"center":[0.,1.02,0.],"near":0.01,"far":10.,"outside":outside,
            "layout":"column-major","view":[1,0,0,0,0,1,0,0,0,0,1,0,0,-1.02,-4,1],
            "projection":[1./1.2,0,0,0,0,1./1.2,0,0,0,0,-2./9.99,0,0,0,-10.01/9.99,1]}})
    }
}

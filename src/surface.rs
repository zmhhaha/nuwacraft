//! One conforming, selective Phong subdivision of the pinned MakeHuman body.
//! The original 13,380 points never move: eyelid/brow bindings keep their IDs.
//! Keep the numerical operations and edge ordering in sync with studio-surface.js.
use crate::geometry::Mesh;
use std::collections::BTreeMap;

const BODY: usize = 13_380;
type Point = [f64; 3];

// Body-local IDs selected once from the neutral CC0 base.obj: crown - y <= 3.1
// source units (310 mm). Never classify a deformed point to choose topology.
const HEAD: [(usize, usize); 33] = [
    (0, 1354),
    (1366, 1367),
    (1375, 1377),
    (1385, 1387),
    (1395, 1398),
    (1451, 1454),
    (1460, 1470),
    (1478, 1501),
    (1503, 1505),
    (1510, 1522),
    (1537, 1547),
    (1552, 1558),
    (1601, 1604),
    (3687, 3754),
    (4847, 4898),
    (5049, 5770),
    (6756, 8046),
    (8058, 8059),
    (8067, 8069),
    (8077, 8079),
    (8087, 8090),
    (8139, 8142),
    (8148, 8157),
    (8164, 8185),
    (8187, 8189),
    (8194, 8205),
    (8217, 8226),
    (8230, 8236),
    (8273, 8276),
    (10355, 10421),
    (11465, 11516),
    (11667, 12367),
    (13352, 13379),
];

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(v: Point) -> Point {
    let length = dot(v, v).sqrt();
    if length <= 1e-20 {
        [0., 0., 1.]
    } else {
        v.map(|x| x / length)
    }
}
fn smooth(x: f64) -> f64 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn pair(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}
fn head_mask() -> Vec<bool> {
    let mut head = vec![false; BODY];
    for (a, b) in HEAD {
        head[a..=b].fill(true);
    }
    head
}

// These are continuous shading weights, never topology or position predicates.
// Protect lips, the bridge/tip and the sockets while softening broad cheek planes.
fn face_weight([x, y, z]: Point, scale: f64, height: f64) -> f64 {
    let x = x.abs() / scale;
    let h = (height - y) / scale;
    let z = z / scale;
    let spot = |x: f64, y: f64| (-(x.powi(4) + y.powi(4))).exp();
    let nose = spot(x / 0.027, (h - 0.158) / 0.043);
    let mouth = spot(x / 0.032, (h - 0.188) / 0.022);
    let socket = spot((x - 0.032) / 0.026, (h - 0.114) / 0.020);
    smooth((0.290 - h) / 0.055)
        * smooth((z - 0.065) / 0.050)
        * (1. - 0.90 * nose.max(mouth).max(socket))
}

/// Refine the base body only. Original point order, positions and colors are exact.
/// Softness changes shading normals continuously, independently of the geometry.
/// The count guard also makes accidental repeated refinement harmless.
pub fn refine(mesh: &Mesh) -> Mesh {
    refine_with_edges(mesh, &mut Vec::new())
}
pub fn refine_with_edges(mesh: &Mesh, source_edges: &mut Vec<(u32, u32)>) -> Mesh {
    if mesh.positions.len() != BODY {
        return mesh.clone();
    }
    let head = head_mask();
    let mut edges = BTreeMap::new();
    for &[a, b, c] in &mesh.triangles {
        for (a, b) in [(a, b), (b, c), (c, a)] {
            if head[a as usize] && head[b as usize] {
                edges.insert(pair(a, b), 0u32);
            }
        }
    }
    for (i, id) in edges.values_mut().enumerate() {
        *id = (BODY + i) as u32;
    }
    source_edges.extend(edges.keys().copied());
    let original: Vec<Point> = mesh
        .normals
        .iter()
        .map(|n| unit(n.map(f64::from)))
        .collect();
    let mut filtered = original.clone();
    let scale = mesh.scale;
    let sigma2 = (0.018 * scale).powi(2);
    let weights: Vec<_> = edges
        .keys()
        .map(|&(a, b)| {
            let (a, b) = (a as usize, b as usize);
            let d = std::array::from_fn(|k| {
                f64::from(mesh.positions[b][k]) - f64::from(mesh.positions[a][k])
            });
            (-dot(d, d) / sigma2).exp() * dot(original[a], original[b]).max(0.).powi(8)
        })
        .collect();
    // Two bilateral passes remove triangulation bias without blurring creases.
    // Fixed original-normal weights prevent smoothing across a sharp feature.
    for _ in 0..2 {
        let mut sum = filtered.clone();
        let mut mass = vec![1.; BODY];
        for ((&(a, b), _), &weight) in edges.iter().zip(&weights) {
            let (a, b) = (a as usize, b as usize);
            for k in 0..3 {
                sum[a][k] += filtered[b][k] * weight;
                sum[b][k] += filtered[a][k] * weight;
            }
            mass[a] += weight;
            mass[b] += weight;
        }
        for i in 0..BODY {
            if head[i] {
                filtered[i] = unit(std::array::from_fn(|k| {
                    filtered[i][k] * 0.28 + sum[i][k] / mass[i] * 0.72
                }));
            }
        }
    }
    let mut out = mesh.clone();
    let softness = f64::from(mesh.look.skin_softness).clamp(-1., 1.);
    let strength = 0.22 + 0.30 * (softness + 1.);
    for i in 0..BODY {
        if head[i] {
            let amount = strength
                * face_weight(
                    mesh.positions[i].map(f64::from),
                    scale,
                    mesh.height_cm / 100.,
                );
            if amount > 0. {
                out.normals[i] = unit(std::array::from_fn(|k| {
                    original[i][k] * (1. - amount) + filtered[i][k] * amount
                }))
                .map(|x| x as f32);
            }
        }
    }
    for (&(a, b), &id) in &edges {
        let (a, b) = (a as usize, b as usize);
        let [p, q] = [
            mesh.positions[a].map(f64::from),
            mesh.positions[b].map(f64::from),
        ];
        let [u, v] = [original[a], original[b]];
        let delta = std::array::from_fn(|k| q[k] - p[k]);
        // A continuous normal-compatibility weight avoids endpoint drift when
        // Rust/JS differ by a rounding bit. Geometry never depends on softness.
        let bend = 0.125 * smooth((dot(u, v) - 0.35) / 0.55);
        let x = dot(delta, u) * bend;
        let y = dot(delta, v) * bend;
        debug_assert_eq!(id as usize, out.positions.len());
        out.positions.push(std::array::from_fn(|k| {
            ((p[k] + q[k]) * 0.5 - u[k] * x + v[k] * y) as f32
        }));
        out.normals.push(
            unit(std::array::from_fn(|k| {
                f64::from(out.normals[a][k]) + f64::from(out.normals[b][k])
            }))
            .map(|x| x as f32),
        );
        out.colors.push(std::array::from_fn(|k| {
            ((f64::from(mesh.colors[a][k]) + f64::from(mesh.colors[b][k])) * 0.5) as f32
        }));
    }
    out.triangles.clear();
    for &[a, b, c] in &mesh.triangles {
        let [ab, bc, ca] = [(a, b), (b, c), (c, a)].map(|(a, b)| edges.get(&pair(a, b)).copied());
        // Shared split-edge IDs are used by both incident faces. Transition
        // faces split the very same edge, so the neck has no hanging vertices.
        match (ab, bc, ca) {
            (None, None, None) => out.triangles.push([a, b, c]),
            (Some(d), None, None) => out.triangles.extend([[a, d, c], [d, b, c]]),
            (None, Some(e), None) => out.triangles.extend([[b, e, a], [e, c, a]]),
            (None, None, Some(f)) => out.triangles.extend([[c, f, b], [f, a, b]]),
            (Some(d), Some(e), None) => out.triangles.extend([[b, e, d], [a, d, c], [d, e, c]]),
            (None, Some(e), Some(f)) => out.triangles.extend([[c, f, e], [b, e, a], [e, f, a]]),
            (Some(d), None, Some(f)) => out.triangles.extend([[a, d, f], [c, f, b], [f, d, b]]),
            (Some(d), Some(e), Some(f)) => {
                out.triangles
                    .extend([[a, d, f], [b, e, d], [c, f, e], [d, e, f]])
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Pack;

    #[test]
    fn refinement_is_closed_conforming_and_keeps_all_bindings() {
        let base = Pack::load().unwrap().evaluate(0., 0.).unwrap();
        let mesh = refine(&base);
        assert_eq!(mesh.positions.len(), 26_850);
        assert_eq!(mesh.triangles.len(), 53_696);
        assert_eq!(&mesh.positions[..BODY], base.positions);
        assert_eq!(&mesh.colors[..BODY], base.colors);
        assert_eq!(mesh.positions.len(), mesh.normals.len());
        assert_eq!(mesh.positions.len(), mesh.colors.len());
        let mut incidence = BTreeMap::<_, Vec<_>>::new();
        for &[a, b, c] in &mesh.triangles {
            for (a, b) in [(a, b), (b, c), (c, a)] {
                incidence.entry(pair(a, b)).or_default().push(a < b);
            }
        }
        assert!(incidence
            .values()
            .all(|faces| faces.len() == 2 && faces[0] != faces[1]));
        for n in &mesh.normals {
            assert!((dot(n.map(f64::from), n.map(f64::from)) - 1.).abs() < 1e-5);
        }
        assert_eq!(refine(&mesh).positions, mesh.positions);
    }

    #[test]
    fn topology_is_parameter_independent_and_body_is_untouched() {
        let pack = Pack::load().unwrap();
        let neutral = refine(&pack.shape(&BTreeMap::new()).unwrap());
        let head = head_mask();
        for values in [
            [
                ("face_width", -1.),
                ("nose_width", 1.),
                ("mouth_width", -1.),
            ],
            [("face_width", 1.), ("nose_width", -1.), ("mouth_width", 1.)],
            [
                ("shoulder_width", 1.),
                ("arm_length", -1.),
                ("leg_length", 1.),
            ],
        ] {
            let base = pack
                .shape(&values.into_iter().map(|(k, v)| (k.into(), v)).collect())
                .unwrap();
            let mesh = refine(&base);
            assert_eq!(mesh.triangles, neutral.triangles);
            assert_eq!(&mesh.positions[..BODY], base.positions);
            for (i, &is_head) in head.iter().enumerate() {
                if !is_head {
                    assert_eq!(mesh.normals[i], base.normals[i]);
                }
            }
            let triangles: std::collections::BTreeSet<_> = mesh.triangles.iter().copied().collect();
            for &tri in &base.triangles {
                if tri.iter().all(|&i| !head[i as usize]) {
                    assert!(triangles.contains(&tri));
                }
            }
        }
    }

    #[test]
    fn softness_is_continuous_and_changes_only_face_normals() {
        let mut base = Pack::load().unwrap().evaluate(0., 0.).unwrap();
        base.look.skin_softness = -1.;
        let firm = refine(&base);
        base.look.skin_softness = 1.;
        let soft = refine(&base);
        base.look.skin_softness = 0.0001;
        let near = refine(&base);
        base.look.skin_softness = 0.;
        let mid = refine(&base);
        assert_eq!(firm.positions, soft.positions);
        assert_eq!(firm.colors, soft.colors);
        assert_eq!(firm.triangles, soft.triangles);
        let max_delta = firm
            .normals
            .iter()
            .zip(&soft.normals)
            .flat_map(|(a, b)| (0..3).map(move |k| (a[k] - b[k]).abs()))
            .fold(0f32, f32::max);
        assert!(max_delta > 0.005, "softness must be visible: {max_delta}");
        let near_delta = mid
            .normals
            .iter()
            .zip(&near.normals)
            .flat_map(|(a, b)| (0..3).map(move |k| (a[k] - b[k]).abs()))
            .fold(0f32, f32::max);
        assert!(near_delta < 0.0001, "continuous control: {near_delta}");
        for i in 0..BODY {
            if face_weight(
                base.positions[i].map(f64::from),
                base.scale,
                base.height_cm / 100.,
            ) == 0.
            {
                assert_eq!(firm.normals[i], soft.normals[i]);
            }
        }
    }

    #[test]
    fn refinement_commutes_with_uniform_height() {
        let pack = Pack::load().unwrap();
        let base = pack.shape(&BTreeMap::new()).unwrap();
        let reference = refine(&base);
        for height in [145., 192.] {
            let mesh = refine(
                &pack
                    .shape(&BTreeMap::from([("height_cm".into(), height)]))
                    .unwrap(),
            );
            assert_eq!(mesh.triangles, reference.triangles);
            let ratio = height / base.height_cm;
            for (a, b) in reference.positions.iter().zip(&mesh.positions) {
                for k in 0..3 {
                    assert!((f64::from(a[k]) * ratio - f64::from(b[k])).abs() < 2e-6);
                }
            }
            for (a, b) in reference.normals.iter().zip(&mesh.normals) {
                for k in 0..3 {
                    assert!((a[k] - b[k]).abs() < 0.001);
                }
            }
        }
    }

    #[test]
    fn extreme_faces_keep_finite_noncollapsed_subtriangles() {
        let pack = Pack::load().unwrap();
        let head = head_mask();
        for sign in [-1., 0., 1.] {
            let values = crate::params::V021_KEYS
                .into_iter()
                .filter(|&key| key != "height_cm")
                .map(|key| (key.to_string(), sign))
                .collect();
            let base = pack.shape(&values).unwrap();
            let mesh = refine(&base);
            let mut child = 0;
            for &tri in &base.triangles {
                let edges = (0..3)
                    .filter(|&k| head[tri[k] as usize] && head[tri[(k + 1) % 3] as usize])
                    .count();
                let count = match edges {
                    0 => 1,
                    1 => 2,
                    2 => 3,
                    _ => 4,
                };
                for &[a, b, c] in &mesh.triangles[child..child + count] {
                    let p = mesh.positions[a as usize].map(f64::from);
                    let q = mesh.positions[b as usize].map(f64::from);
                    let r = mesh.positions[c as usize].map(f64::from);
                    let u: Point = std::array::from_fn(|k| q[k] - p[k]);
                    let v: Point = std::array::from_fn(|k| r[k] - p[k]);
                    let n = [
                        u[1] * v[2] - u[2] * v[1],
                        u[2] * v[0] - u[0] * v[2],
                        u[0] * v[1] - u[1] * v[0],
                    ];
                    assert!(n.iter().all(|v| v.is_finite()) && dot(n, n) > 1e-24);
                }
                child += count;
            }
        }
    }
}

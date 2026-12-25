//! Lid-bound eyes and skin-bound, tapered individual brow hairs and lashes.
//! Keep generation order and constants synchronized with studio-eyes.js.
use crate::geometry::Mesh;
type Point = [f32; 3];
pub struct Eyes {
    pub points: Vec<Point>,
    pub normals: Vec<Point>,
    pub colors: Vec<Point>,
    pub triangles: Vec<[u32; 3]>,
}
const TOP: [usize; 13] = [
    7769, 7768, 7772, 7767, 7766, 7765, 7748, 7747, 7749, 7750, 7751, 7752, 7753,
];
const BOTTOM: [usize; 13] = [
    7770, 7771, 7771, 7764, 7763, 7762, 7761, 7760, 7759, 7758, 7757, 7756, 7755,
];
const LASH_TOP: [[usize; 13]; 2] = [
    [
        6886, 6844, 6844, 6844, 6841, 6838, 6785, 6784, 6790, 6793, 6796, 6799, 6802,
    ],
    [102, 60, 60, 60, 57, 54, 1, 0, 6, 9, 12, 15, 18],
];
const COLS: usize = 72;
const ROWS: usize = 28;
const SECTORS: usize = 96;
const RINGS: usize = 20;
const PI: f32 = std::f32::consts::PI;
// Three barycentrically bound skin bands at each of 17 brow stations. The
// mirrored indices are measured on the pinned CC0 source, never guessed.
const BROW: [([usize; 6], Point); 51] = [
    (
        [6942, 6957, 6943, 165, 181, 166],
        [0.454199, 0.357767, 0.188034],
    ),
    (
        [6983, 6984, 6957, 208, 209, 181],
        [0.427352, 0.380464, 0.192184],
    ),
    (
        [7006, 7001, 6983, 233, 228, 208],
        [0.492491, 0.210703, 0.296806],
    ),
    (
        [6942, 6951, 6957, 165, 175, 181],
        [0.355077, 0.552252, 0.092672],
    ),
    (
        [6983, 6957, 6956, 208, 181, 180],
        [0.484155, 0.384522, 0.131323],
    ),
    (
        [6980, 7006, 6983, 205, 233, 208],
        [0.051077, 0.529362, 0.419561],
    ),
    (
        [6933, 6951, 6934, 155, 175, 156],
        [0.01357, 0.690682, 0.295747],
    ),
    (
        [6983, 6957, 6956, 208, 181, 180],
        [0.320979, 0.080402, 0.59862],
    ),
    (
        [6980, 7006, 6983, 205, 233, 208],
        [0.30774, 0.5314, 0.160859],
    ),
    (
        [6933, 6951, 6934, 155, 175, 156],
        [0.42539, 0.506508, 0.068102],
    ),
    (
        [6980, 6983, 6956, 205, 208, 180],
        [0.204652, 0.107962, 0.687387],
    ),
    (
        [6980, 6997, 7006, 205, 223, 233],
        [0.406727, 0.160247, 0.433026],
    ),
    (
        [6933, 6950, 6951, 155, 174, 175],
        [0.650425, 0.177808, 0.171767],
    ),
    (
        [6980, 6956, 6953, 205, 180, 177],
        [0.363173, 0.479414, 0.157413],
    ),
    (
        [6980, 6997, 7006, 205, 223, 233],
        [0.273295, 0.555346, 0.171359],
    ),
    (
        [6930, 6950, 6933, 152, 174, 155],
        [0.280041, 0.327855, 0.392104],
    ),
    (
        [6980, 6956, 6953, 205, 180, 177],
        [0.421794, 0.128812, 0.449394],
    ),
    (
        [6996, 6997, 6980, 222, 223, 205],
        [0.100886, 0.794488, 0.104626],
    ),
    (
        [6930, 6947, 6950, 152, 171, 174],
        [0.596371, 0.151622, 0.252007],
    ),
    (
        [6979, 6980, 6953, 204, 205, 177],
        [0.218791, 0.369042, 0.412168],
    ),
    (
        [7002, 6997, 6996, 229, 223, 222],
        [0.117729, 0.617531, 0.26474],
    ),
    (
        [6929, 6947, 6930, 151, 171, 152],
        [0.208797, 0.557588, 0.233615],
    ),
    (
        [6979, 6980, 6953, 204, 205, 177],
        [0.561747, 0.243189, 0.195064],
    ),
    (
        [7002, 6997, 6996, 229, 223, 222],
        [0.34326, 0.344669, 0.312071],
    ),
    (
        [6929, 6946, 6947, 151, 170, 171],
        [0.155146, 0.497152, 0.347701],
    ),
    (
        [6979, 6980, 6953, 204, 205, 177],
        [0.898541, 0.099474, 0.001986],
    ),
    (
        [7002, 6997, 6996, 229, 223, 222],
        [0.548203, 0.071597, 0.3802],
    ),
    (
        [6954, 6952, 6946, 178, 176, 170],
        [0.057801, 0.035821, 0.906378],
    ),
    (
        [6998, 6996, 6979, 224, 222, 204],
        [0.199502, 0.012318, 0.78818],
    ),
    (
        [7004, 7002, 6996, 231, 229, 222],
        [0.208544, 0.572543, 0.218913],
    ),
    (
        [6954, 6946, 6948, 178, 170, 172],
        [0.392914, 0.546231, 0.060855],
    ),
    (
        [6998, 6979, 6981, 224, 204, 206],
        [0.407022, 0.488817, 0.104161],
    ),
    (
        [7004, 7002, 6996, 231, 229, 222],
        [0.491623, 0.492135, 0.016242],
    ),
    (
        [6954, 6946, 6948, 178, 170, 172],
        [0.586507, 0.135567, 0.277926],
    ),
    (
        [6998, 6979, 6981, 224, 204, 206],
        [0.52609, 0.172086, 0.301824],
    ),
    (
        [7004, 7598, 7002, 231, 896, 229],
        [0.772152, 0.116362, 0.111486],
    ),
    (
        [6955, 6954, 6948, 179, 178, 172],
        [0.283069, 0.492311, 0.22462],
    ),
    (
        [6999, 6998, 6981, 225, 224, 206],
        [0.168818, 0.462262, 0.368919],
    ),
    (
        [7005, 11867, 7004, 232, 5259, 231],
        [0.059512, 0.213996, 0.726492],
    ),
    (
        [6955, 6954, 6948, 179, 178, 172],
        [0.712511, 0.178179, 0.10931],
    ),
    (
        [6999, 6998, 6981, 225, 224, 206],
        [0.537888, 0.191277, 0.270835],
    ),
    (
        [7005, 11867, 7004, 232, 5259, 231],
        [0.401802, 0.332132, 0.266066],
    ),
    (
        [6949, 6966, 6955, 173, 190, 179],
        [0.041969, 0.207686, 0.750345],
    ),
    (
        [6999, 6981, 6982, 225, 206, 207],
        [0.726416, 0.080045, 0.193539],
    ),
    (
        [7005, 11868, 11867, 232, 5260, 5259],
        [0.632207, 0.111244, 0.256549],
    ),
    (
        [6955, 6966, 6987, 179, 190, 212],
        [0.216128, 0.736993, 0.046879],
    ),
    (
        [6999, 6987, 7024, 225, 212, 255],
        [0.615363, 0.207146, 0.177491],
    ),
    (
        [11868, 7005, 7031, 5260, 232, 262],
        [0.394402, 0.501189, 0.104409],
    ),
    (
        [6986, 6966, 6965, 211, 190, 189],
        [0.260655, 0.529082, 0.210262],
    ),
    (
        [6999, 6987, 7024, 225, 212, 255],
        [0.154484, 0.121629, 0.723886],
    ),
    (
        [11868, 7031, 11869, 5260, 262, 5261],
        [0.449319, 0.441535, 0.109146],
    ),
];
fn mix(a: Point, b: Point, t: f32) -> Point {
    std::array::from_fn(|j| a[j] + (b[j] - a[j]) * t)
}
fn unit(p: Point) -> Point {
    let l = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt().max(1e-12);
    p.map(|v| v / l)
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn random(i: usize) -> f32 {
    let n = ((i as u32).wrapping_mul(1664525).wrapping_add(1013904223)) & 65535;
    n as f32 / 65535.
}
impl Eyes {
    fn vertex(&mut self, p: Point, n: Point, c: Point) {
        self.points.push(p);
        self.normals.push(n);
        self.colors.push(c);
    }
    fn grid(&mut self, start: u32, cols: usize, rows: usize, mirror: bool) {
        for i in 0..cols {
            for j in 0..rows {
                let a = start + (i * (rows + 1) + j) as u32;
                let b = a + rows as u32 + 1;
                for mut t in [[a, b, b + 1], [a, b + 1, a + 1]] {
                    if mirror {
                        t.swap(1, 2);
                    }
                    self.triangles.push(t);
                }
            }
        }
    }
}
fn lids(mesh: &Mesh, side: usize, q: f32) -> (Point, Point) {
    let k = (q as usize).min(11);
    let f = q - k as f32;
    let offset = if side == 0 { 0 } else { 6692 };
    let sample = |ids: &[usize]| {
        mix(
            mesh.positions[ids[k] - offset],
            mesh.positions[ids[k + 1] - offset],
            f,
        )
    };
    (sample(&TOP), sample(&BOTTOM))
}
fn at_x(mesh: &Mesh, side: usize, x: f32) -> (Point, Point) {
    let sign = if side == 0 { 1. } else { -1. };
    let offset = if side == 0 { 0 } else { 6692 };
    let mut k = 0;
    while k < 11 && sign * mesh.positions[TOP[k + 1] - offset][0] < sign * x {
        k += 1;
    }
    let a = mesh.positions[TOP[k] - offset][0];
    let b = mesh.positions[TOP[k + 1] - offset][0];
    let f = if (b - a).abs() > 1e-9 {
        (x - a) / (b - a)
    } else {
        0.
    };
    lids(mesh, side, k as f32 + f.clamp(0., 1.))
}
// Measured edge of the lower lid on the same two mirrored skin loops.
const LASH_BOTTOM: [[usize; 10]; 2] = [
    [6837, 6834, 6831, 6828, 6825, 6820, 6817, 6814, 6811, 6808],
    [53, 50, 47, 44, 41, 36, 33, 30, 27, 24],
];
fn lid_edge(mesh: &Mesh, side: usize, x: f32, ids: &[usize]) -> Point {
    let sign = if side == 0 { 1. } else { -1. };
    let mut k = 0;
    while k + 2 < ids.len() && sign * mesh.positions[ids[k + 1]][0] < sign * x {
        k += 1;
    }
    let a = mesh.positions[ids[k]];
    let b = mesh.positions[ids[k + 1]];
    let t = if (b[0] - a[0]).abs() > 1e-9 {
        ((x - a[0]) / (b[0] - a[0])).clamp(0., 1.)
    } else {
        0.
    };
    mix(a, b, t)
}
fn lash_root(mesh: &Mesh, side: usize, x: f32) -> Point {
    let mut root = lid_edge(mesh, side, x, &LASH_TOP[side]);
    let (up, _) = at_x(mesh, side, x);
    root[1] += (up[1] - root[1]) * mesh.look.blink;
    root[2] = root[2].max(up[2] + 0.00055 * mesh.scale as f32 * mesh.look.blink);
    root[2] += 0.0015 * mesh.scale as f32 * mesh.look.blink;
    root
}
fn ocular(up: Point, down: Point, t: f32, u: f32, scale: f32, blink: f32) -> (Point, Point) {
    let mut p = mix(down, up, t);
    let bulge = (1. - ((u - 0.47) / 0.53).powi(2)).max(0.);
    p[2] += ((0.00024 + 0.00109 * bulge * (4. * t * (1. - t)).max(0.)) * (1. - blink)
        - 0.0006 * blink.powi(8))
        * scale;
    (p, unit([(u - 0.47) * 1.7, (t - 0.5) * 0.56, 1.]))
}
fn iris_color(x: f32, y: f32, hue: f32) -> Point {
    let r = x.hypot(y);
    let angle = y.atan2(x);
    let base = if hue < 0. {
        mix([0.36, 0.21, 0.085], [0.15, 0.075, 0.036], -hue)
    } else {
        mix([0.36, 0.21, 0.085], [0.10, 0.36, 0.42], hue)
    };
    let fiber = (angle * 67. + r * 13. + (angle * 17.).sin() * 0.8).sin() * 0.5 + 0.5;
    let fine = (angle * 131. - r * 24.).sin() * 0.5 + 0.5;
    let crypt = (angle * 29. + (r * 31.).sin() * 0.65).sin() * 0.5 + 0.5;
    // Upper lid occlusion and warm transmitted light opposite the softbox.
    let light = (0.57 + 0.32 * fiber + 0.11 * fine + 0.19 * crypt)
        * (0.46 + 0.90 * smooth(-0.47, 0.78, -y));
    let mut c = base.map(|v| v * light);
    let collar = (1. - smooth(0., 0.17, (r - 0.51 - 0.075 * crypt).abs())) * (0.23 + 0.13 * fine);
    c = mix(c, [0.56, 0.33, 0.14], collar * light);
    c = mix(c, [0.052, 0.05, 0.056], smooth(0.77, 0.97, r) * 0.95);
    c = mix([0.012, 0.019, 0.021], c, smooth(0.385, 0.45, r));
    let shine = ((x + 0.32) * 0.87).hypot((y - 0.315) * 1.13);
    let reflection =
        0.21 * (1. - smooth(0.10, 0.25, shine)) + 0.79 * (1. - smooth(0.097, 0.17, shine));
    c = mix(c, [1., 0.993, 0.976], reflection);
    let small = 1. - smooth(0.035, 0.091, (x - 0.31).hypot(y + 0.37));
    mix(c, [0.75, 0.86, 0.92], small * 0.76)
}
fn brow_skin(mesh: &Mesh, side: usize, u: f32, v: f32) -> (Point, Point, Point) {
    let q = u.clamp(0., 1.) * 16.;
    let k = (q as usize).min(15);
    let f = q - k as f32;
    let sample = |station: usize, band: usize| {
        let (ids, w) = BROW[station * 3 + band];
        let mut p = [0.; 3];
        let mut n = [0.; 3];
        let mut c = [0.; 3];
        for i in 0..3 {
            for j in 0..3 {
                p[j] += mesh.positions[ids[i + side * 3]][j] * w[i];
                n[j] += mesh.normals[ids[i + side * 3]][j] * w[i];
                c[j] += mesh.colors[ids[i + side * 3]][j] * w[i];
            }
        }
        // Match the preview's half-strength Phong projection onto vertex tangent
        // planes so the pigmented surface is not buried by smoothed body faces.
        let mut correction = [0.; 3];
        for i in 0..3 {
            let id = ids[i + side * 3];
            let v = mesh.positions[id];
            let normal = mesh.normals[id];
            let d = (0..3).map(|j| (p[j] - v[j]) * normal[j]).sum::<f32>();
            for j in 0..3 {
                correction[j] -= 0.5 * w[i] * d * normal[j];
            }
        }
        for j in 0..3 {
            p[j] += correction[j];
        }
        (p, n, c)
    };
    let b = if v < 0. { 0 } else { 1 };
    let t = if v < 0. { v + 1. } else { v };
    let band = |s| {
        let (a, n, c) = sample(s, b);
        let (d, m, e) = sample(s, b + 1);
        (mix(a, d, t), mix(n, m, t), mix(c, e, t))
    };
    let (a, n, c) = band(k);
    let (b, m, d) = band(k + 1);
    (mix(a, b, f), unit(mix(n, m, f)), mix(c, d, f))
}
pub fn fit(mesh: &Mesh) -> Eyes {
    let mut e = Eyes {
        points: vec![],
        normals: vec![],
        colors: vec![],
        triangles: vec![],
    };
    let scale = mesh.scale as f32;
    let look = &mesh.look;
    for (side, bottom_ids) in LASH_BOTTOM.iter().enumerate() {
        let sign = if side == 0 { 1. } else { -1. };
        let (inner, _) = lids(mesh, side, 0.);
        let (outer, _) = lids(mesh, side, 12.);
        let width = (outer[0] - inner[0]).abs();
        let center_x = inner[0] + (outer[0] - inner[0]) * 0.456 + look.gaze_x * width * 0.16;
        let (cu, cd) = at_x(mesh, side, center_x);
        let center_y = cd[1] + (cu[1] - cd[1]) * 0.525 + look.gaze_y * width * 0.105;
        let radius = width * 0.265 * (1. + look.iris_size * 0.24);
        let start = e.points.len() as u32;
        for i in 0..=COLS {
            let (up, down) = lids(mesh, side, i as f32 * 12. / COLS as f32);
            let u = (up[0] - inner[0]) / (outer[0] - inner[0]);
            for j in 0..=ROWS {
                let t = 1.09 * j as f32 / ROWS as f32 - 0.045;
                let (p, mut n) = ocular(up, down, t, u, scale, look.blink);
                n[0] *= sign;
                let shadow = 0.31 * smooth(0.46, 1., t)
                    + 0.15 * (1. - smooth(0., 0.18, t))
                    + 0.19 * (1. - (PI * u).sin().max(0.));
                let corner = 1. - smooth(0.04, 0.26, u) + smooth(0.79, 1., u);
                let white = [0.825 - shadow, 0.821 - shadow, 0.81 - shadow * 0.93];
                let c = mix(white, [0.61, 0.335, 0.285], corner * 0.83);
                let waterline = 1. - smooth(-0.01, 0.069, t);
                e.vertex(p, n, mix(c, [0.72, 0.48, 0.405], waterline));
            }
        }
        e.grid(start, COLS, ROWS, side != 0);
        // A polar disc evaluated in world X/Y keeps the iris round after morphing.
        let start = e.points.len() as u32;
        for ring in 0..=RINGS {
            let count = if ring == 0 { 1 } else { SECTORS };
            for j in 0..count {
                let a = 2. * PI * j as f32 / SECTORS as f32;
                let r = ring as f32 / RINGS as f32;
                let x = r * a.cos();
                let y = r * a.sin();
                let px = center_x + radius * x;
                let py = center_y + radius * y;
                let (up, down) = at_x(mesh, side, px);
                let u = (px - inner[0]) / (outer[0] - inner[0]);
                let t =
                    ((py - down[1]) / (up[1] - down[1]).max(0.00003 * scale)).clamp(-0.35, 1.35);
                let (mut p, mut n) = ocular(up, down, t, u, scale, look.blink);
                p[0] = px;
                p[1] = py;
                p[2] += (0.000066
                    - 0.0018 * smooth(1., 1.18, t)
                    - 0.0018 * (1. - smooth(-0.18, 0., t)))
                    * scale;
                p[2] -= 0.008 * smooth(0.86, 1., look.blink).powi(4) * scale;
                let closed = smooth(0.9, 1., look.blink);
                p[2] = p[2] * (1. - closed) + (cu[2].min(cd[2]) - 0.01 * scale) * closed;
                n = unit(mix(n, [0., 0., 1.], closed));
                n[0] *= sign;
                e.vertex(p, n, iris_color(x, y, look.iris_hue));
            }
        }
        for j in 0..SECTORS {
            e.triangles.push([
                start,
                start + 1 + j as u32,
                start + 1 + ((j + 1) % SECTORS) as u32,
            ]);
        }
        for ring in 1..RINGS {
            for j in 0..SECTORS {
                let a = start + 1 + ((ring - 1) * SECTORS + j) as u32;
                let b = start + 1 + ((ring - 1) * SECTORS + (j + 1) % SECTORS) as u32;
                let c = a + SECTORS as u32;
                let d = b + SECTORS as u32;
                e.triangles.extend([[a, c, d], [a, d, b]]);
            }
        }
        let thickness = (look.brow_thickness + 1.) * 0.5;
        // A softly pigmented, tapered base connects the fine hairs at small
        // preview sizes. Its outer edge recedes into the skin with zero pigment.
        let start = e.points.len() as u32;
        for i in 0..=64 {
            let u = i as f32 / 64.;
            let envelope =
                (0.50 + 0.50 * smooth(0., 0.24, u)) * (1. - smooth(0.70, 1., u)).powf(0.6);
            for j in 0..=8 {
                let v = j as f32 / 4. - 1.;
                let (root, n, skin) =
                    brow_skin(mesh, side, u, v * (0.46 + 0.53 * thickness) * envelope);
                let lift = if thickness < 0.001 {
                    -0.0008
                } else {
                    0.00037 * (1. - v * v) - 0.00013
                };
                let p = std::array::from_fn(|k| root[k] + n[k] * lift * scale);
                let opacity = (1. - smooth(0.18, 1., v.abs()))
                    * smooth(0., 0.145, u)
                    * (1. - smooth(0.88, 1., u))
                    * (0.67 + 0.25 * thickness);
                e.vertex(
                    p,
                    n,
                    mix(skin.map(|x| x * 0.83), [0.145, 0.091, 0.064], opacity),
                );
            }
        }
        e.grid(start, 64, 8, side != 0);
        for hair in 0..108 {
            let row = hair / 36;
            let index = hair % 36;
            let u = (index as f32 + 0.24 + random(hair) * 0.5) / 36.;
            let spread = 0.46 + 0.53 * thickness;
            let envelope =
                (0.58 + 0.42 * smooth(0., 0.24, u)) * (1. - smooth(0.7, 1., u)).powf(0.6);
            let band = row as f32 - 1.;
            let root_v = (band * 0.46 + (random(hair + 113) - 0.5) * 0.29) * spread * envelope;
            let sweep = smooth(0., 0.43, u);
            let length =
                (0.67 - 0.6 * sweep - 0.26 * band + 0.2 * random(hair + 221)) * spread * envelope;
            let flow = (0.024 + 0.055 * sweep)
                * (0.82 + 0.30 * random(hair + 77))
                * (1. - smooth(0.81, 1., u));
            let start = e.points.len() as u32;
            for step in 0..=5 {
                let t = step as f32 / 5.;
                let v = root_v + length * (t - 0.43) + 0.085 * (PI * t).sin() * envelope;
                let (root, n, _) = brow_skin(mesh, side, u + flow * t, v);
                let lift = if thickness < 0.001 {
                    -0.00065
                } else {
                    0.00031 + 0.00012 * (PI * t).sin()
                };
                let half = (0.000042 + 0.000065 * thickness)
                    * (0.55 + 0.45 * random(hair + 73))
                    * (1. - t * 0.96)
                    * envelope
                    * scale;
                for edge in [-1., 1.] {
                    let mut p = std::array::from_fn(|j| root[j] + n[j] * lift * scale);
                    p[0] += edge * half * sign * (1. - sweep);
                    p[1] -= edge * half * (0.4 + 0.6 * sweep);
                    e.vertex(
                        p,
                        n,
                        mix(
                            [0.12, 0.09, 0.065],
                            [0.28, 0.20, 0.13],
                            t * 0.65 + random(hair + 359) * 0.16,
                        ),
                    );
                }
            }
            e.grid(start, 5, 1, side != 0);
        }
        let fullness = (look.lash_length + 1.) * 0.5;
        let start = e.points.len() as u32;
        for i in 0..=72 {
            let u = 0.026 + 0.967 * i as f32 / 72.;
            let px = inner[0] + (outer[0] - inner[0]) * u;
            let root = lash_root(mesh, side, px);
            let envelope = (PI * u).sin().max(0.).powf(0.61) * smooth(0.026, 0.19, u);
            let half = (0.00027 + 0.00053 * fullness) * envelope * scale;
            for j in 0..=4 {
                let t = j as f32 / 4.;
                let mut p = root;
                p[1] += (2. * t - 1.37) * half;
                p[2] += (0.00016 + 0.00022 * (PI * t).sin()) * scale;
                let color = mix(
                    [0.094, 0.052, 0.044],
                    [0.46, 0.275, 0.19],
                    smooth(0.59, 1., t),
                );
                e.vertex(p, unit([sign * (u - 0.5) * 0.5, 0.2, 1.]), color);
            }
        }
        e.grid(start, 72, 4, side != 0);
        // A narrow rose rim and brighter wet edge travel with the lower lid.
        let start = e.points.len() as u32;
        for i in 0..=72 {
            let u = 0.06 + 0.925 * i as f32 / 72.;
            let px = inner[0] + (outer[0] - inner[0]) * u;
            let root = lid_edge(mesh, side, px, bottom_ids);
            let envelope = (PI * i as f32 / 72.).sin().max(0.).sqrt() * (1. - look.blink);
            for j in 0..=3 {
                let t = j as f32 / 3.;
                let mut p = root;
                p[1] += (t - 0.4) * 0.00077 * envelope * scale;
                p[2] += (0.00017 * (PI * t).sin() + 0.00009 - 0.0006 * look.blink) * scale;
                let color = [
                    [0.56, 0.32, 0.25],
                    [0.42, 0.215, 0.162],
                    [0.83, 0.605, 0.51],
                    [0.63, 0.37, 0.32],
                ][j];
                e.vertex(p, unit([sign * (u - 0.5) * 0.6, 0.46, 1.]), color);
            }
        }
        e.grid(start, 72, 3, side != 0);
        for hair in 0..48 {
            let u = 0.10 + 0.85 * (hair as f32 + 0.25 + 0.48 * random(hair + 921)) / 48.;
            let px = inner[0] + (outer[0] - inner[0]) * u;
            let root = lash_root(mesh, side, px);
            let envelope = (PI * u).sin().max(0.).powf(0.65);
            let length = (0.00115 + 0.0042 * fullness)
                * envelope
                * (0.78 + 0.22 * random(hair + 827))
                * scale;
            let start = e.points.len() as u32;
            for step in 0..=5 {
                let t = step as f32 / 5.;
                let half = (0.000045 + 0.000087 * fullness) * (1. - 0.985 * t) * scale;
                for edge in [-1., 1.] {
                    let mut p = root;
                    p[0] += sign * length * (-0.23 + 1.05 * u + 0.16 * random(hair + 13)) * t
                        + edge * half * sign;
                    p[1] += length * (0.16 * t + 0.57 * t * t) * (1. - 0.65 * look.blink);
                    p[2] += if fullness < 0.001 {
                        -0.0007 * scale
                    } else {
                        0.00036 * scale + length * (0.76 * t - 0.28 * t * t)
                    };
                    e.vertex(
                        p,
                        unit([sign * (u - 0.5) * 0.45, 0.3, 1.]),
                        mix([0.095, 0.09, 0.073], [0.24, 0.22, 0.17], t * 0.55),
                    );
                }
            }
            e.grid(start, 5, 1, side != 0);
        }
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_blinks_keep_the_iris_in_front_of_the_sclera() {
        let pack = crate::geometry::Pack::load().unwrap();
        for blink in [0., 0.5, 0.8, 1.] {
            let mut mesh = pack.evaluate(0., 0.).unwrap();
            mesh.look.blink = blink;
            crate::expression::apply(&mut mesh);
            let eyes = fit(&mesh);
            let iris = eyes.points[(COLS + 1) * (ROWS + 1)];
            let (up, down) = at_x(&mesh, 0, iris[0]);
            if blink < 0.9 {
                let (inner, _) = lids(&mesh, 0, 0.);
                let (outer, _) = lids(&mesh, 0, 12.);
                let u = (iris[0] - inner[0]) / (outer[0] - inner[0]);
                let t = (iris[1] - down[1]) / (up[1] - down[1]);
                let (sclera, _) = ocular(up, down, t, u, mesh.scale as f32, blink);
                assert!(iris[2] > sclera[2], "iris buried at blink={blink}");
            } else {
                assert!(iris[2] < up[2] - 0.005 * mesh.scale as f32);
            }
        }
    }
}

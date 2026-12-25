//! Expression deformation on the pinned source topology; mirrored by studio-expression.js.
use crate::geometry::Mesh;
use std::sync::OnceLock;
type Deltas = Vec<(usize, [f32; 3])>;

// These four existing CC0 targets address the contiguous body prefix of
// base.obj. Keep one copy of the coefficients for the CLI and the editor.
fn targets() -> &'static [Deltas; 4] {
    static TABLES: OnceLock<[Deltas; 4]> = OnceLock::new();
    TABLES.get_or_init(|| {
        [
            include_str!("../assets/mouth-angles-up.target"),
            include_str!("../assets/mouth-angles-down.target"),
            include_str!("../assets/eyebrows-angle-down.target"),
            include_str!("../assets/eyebrows-angle-up.target"),
        ]
        .map(|file| {
            file.lines()
                .filter(|s| !s.is_empty() && !s.starts_with('#'))
                .filter_map(|row| {
                    let mut cols = row.split_whitespace();
                    let id = cols.next()?.parse::<usize>().unwrap();
                    let d: [f32; 3] =
                        std::array::from_fn(|_| cols.next().unwrap().parse().unwrap());
                    assert!(id < 13380);
                    (d != [0.; 3]).then_some((id, d))
                })
                .collect()
        })
    })
}

pub fn data() -> serde_json::Value {
    serde_json::json!({"targets":targets(),"oral":ORAL_INTERIOR,"top":TOP,"bottom":BOTTOM})
}

// Hidden inner mouth vertices measured against the neutral lip surface.
const ORAL_INTERIOR: &[usize] = &[
    329, 345, 348, 349, 350, 351, 382, 385, 386, 387, 388, 392, 393, 395, 398, 420, 421, 434, 435,
    436, 514, 515, 516, 520, 521, 522, 524, 525, 526, 527, 528, 529, 530, 531, 532, 533, 534, 536,
    537, 538, 539, 540, 541, 542, 543, 544, 545, 546, 547, 548, 549, 550, 551, 552, 553, 554, 555,
    556, 557, 558, 559, 560, 561, 562, 563, 564, 565, 566, 567, 568, 569, 570, 571, 572, 573, 574,
    575, 576, 577, 578, 579, 580, 581, 582, 583, 584, 585, 586, 587, 588, 589, 590, 591, 592, 593,
    594, 595, 596, 597, 598, 599, 600, 601, 602, 603, 604, 605, 606, 607, 608, 609, 610, 611, 612,
    613, 614, 615, 616, 617, 618, 620, 621, 622, 623, 624, 626, 627, 628, 630, 631, 632, 633, 634,
    635, 638, 639, 640, 641, 643, 644, 647, 648, 649, 650, 651, 652, 654, 655, 656, 657, 658, 660,
    661, 664, 665, 667, 668, 669, 673, 674, 675, 677, 678, 680, 681, 682, 683, 684, 685, 686, 690,
    691, 692, 694, 695, 696, 698, 699, 700, 701, 702, 703, 704, 705, 706, 707, 708, 709, 710, 3709,
    3710, 3711, 3712, 3713, 3714, 3715, 3717, 3718, 3719, 3720, 3721, 3724, 3725, 3726, 3727, 3728,
    3729, 3730, 3731, 5347, 5348, 5349, 5350, 5355, 5356, 5357, 5358, 5359, 5360, 5365, 5366, 7091,
    7106, 7109, 7110, 7111, 7112, 7142, 7145, 7146, 7147, 7148, 7152, 7153, 7155, 7158, 7180, 7181,
    7194, 7195, 7196, 7261, 7262, 7263, 7267, 7268, 7269, 7270, 7271, 7272, 7273, 7274, 7275, 7276,
    7277, 7278, 7279, 7281, 7282, 7283, 7284, 7285, 7286, 7287, 7288, 7289, 7290, 7291, 7292, 7293,
    7294, 7295, 7296, 7297, 7298, 7299, 7300, 7301, 7302, 7303, 7304, 7305, 7306, 7307, 7308, 7309,
    7310, 7311, 7312, 7313, 7314, 7315, 7316, 7317, 7318, 7319, 7320, 7321, 7322, 7323, 7324, 7325,
    7326, 7327, 7328, 7329, 7330, 7331, 7332, 7333, 7334, 7335, 7336, 7337, 7338, 7339, 7340, 7341,
    7342, 7343, 7344, 7345, 7346, 7347, 7348, 7349, 7350, 7351, 7352, 7353, 7355, 7356, 7357, 7358,
    7359, 7360, 7361, 7363, 7364, 7365, 7366, 7367, 7368, 7371, 7372, 7373, 7374, 7375, 7378, 7379,
    7380, 7381, 7382, 7383, 7385, 7386, 7387, 7388, 7389, 7390, 7393, 7394, 7396, 7397, 7398, 7402,
    7403, 7404, 7405, 7407, 7408, 7409, 7410, 7411, 7412, 7413, 7417, 7418, 7419, 7420, 7421, 7423,
    7424, 7425, 7426, 7427, 7428, 7429, 7430, 7431, 7432, 7433, 10377, 10378, 10379, 10380, 10381,
    10382, 10383, 10385, 10386, 10387, 10388, 10389, 10392, 10393, 10394, 10395, 10396, 10397,
    10398, 10399, 11949, 11950, 11951, 11952, 11957, 11958, 11959, 11960, 11961, 11962, 11967,
    11968,
];
const TOP: [usize; 13] = [
    7769, 7768, 7772, 7767, 7766, 7765, 7748, 7747, 7749, 7750, 7751, 7752, 7753,
];
const BOTTOM: [usize; 13] = [
    7770, 7771, 7771, 7764, 7763, 7762, 7761, 7760, 7759, 7758, 7757, 7756, 7755,
];
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
/// Surface shading is independent of expression deformation. Even a relaxed
/// mouth can expose the inside along the lip seam.
pub(crate) fn shade_mouth(mesh: &mut Mesh) {
    for &i in ORAL_INTERIOR {
        for channel in &mut mesh.colors[i] {
            *channel *= 0.27 - mesh.look.jaw_open * 0.19;
        }
    }
}

pub fn apply(mesh: &mut Mesh) {
    let look = mesh.look;
    let (blink, jaw, smile, mood) = (look.blink, look.jaw_open, look.smile, look.brow_mood);
    if blink == 0. && jaw == 0. && smile == 0. && mood == 0. {
        return;
    }
    let scale = mesh.scale as f32;
    let [up, down, frown, relax] = targets();
    for (value, positive, negative) in [(smile, up, down), (mood, frown, relax)] {
        if value == 0. {
            continue;
        }
        for &(i, d) in if value > 0. { positive } else { negative } {
            for (coordinate, delta) in mesh.positions[i].iter_mut().zip(d) {
                *coordinate += delta * value.abs() * 0.9 * 0.1 * scale;
            }
        }
    }
    if jaw > 0. {
        // Measured vermilion edges bracket the real mouth opening.
        let seam = (mesh.positions[474][1] + mesh.positions[493][1]) * 0.5;
        let front = mesh.positions[474][2];
        let width = (0.014 * scale).max(mesh.positions[481][0].abs() * 2.5);
        for p in &mut mesh.positions {
            let [x, y, z] = *p;
            let face = (1. - smooth(width, width * 1.9, x.abs()))
                * smooth(front - 0.07 * scale, front - 0.015 * scale, z);
            let split = seam + (front - z) * 0.25;
            let lower = 1. - smooth(split - 0.0002 * scale, split + 0.0002 * scale, y);
            let chin = smooth(seam - 0.09 * scale, seam - 0.045 * scale, y);
            p[1] -= jaw * 0.012 * scale * face * lower * chin;
            p[2] -= jaw * 0.0015 * scale * face * lower * chin;
        }
    }

    if blink > 0. {
        let original = mesh.positions.clone();
        for side in 0..2 {
            let offset = if side == 0 { 0 } else { 6692 };
            let sign = if side == 0 { 1. } else { -1. };
            let get = |ids: &[usize; 13], k: usize, axis: usize| original[ids[k] - offset][axis];
            let inner = sign * get(&TOP, 0, 0);
            let outer = sign * get(&TOP, 12, 0);
            for (i, p) in mesh.positions.iter_mut().enumerate() {
                let x = sign * original[i][0];
                if x < inner - 0.008 * scale || x > outer + 0.008 * scale {
                    continue;
                }
                let mut k = 0;
                while k < 11 && sign * get(&TOP, k + 1, 0) < x {
                    k += 1;
                }
                let a = sign * get(&TOP, k, 0);
                let b = sign * get(&TOP, k + 1, 0);
                let t = ((x - a) / if b == a { 1. } else { b - a }).clamp(0., 1.);
                let sample = |ids: &[usize; 13], axis: usize| {
                    get(ids, k, axis) + (get(ids, k + 1, axis) - get(ids, k, axis)) * t
                };
                let up = sample(&TOP, 1);
                let down = sample(&BOTTOM, 1);
                let mid = up * 0.45 + down * 0.55;
                let y = original[i][1];
                let z = original[i][2];
                let rim = if y >= mid { up } else { down };
                let edge = smooth(inner - 0.008 * scale, inner, x)
                    * (1. - smooth(outer, outer + 0.008 * scale, x));
                let distance = (y - rim) / (0.0085 * scale);
                let depth = (z - sample(&TOP, 2)) / (0.016 * scale);
                let weight = (-distance * distance - depth * depth).exp() * edge;
                p[1] += (mid - rim) * blink * weight;
            }
            for k in 0..13 {
                let a = TOP[k] - offset;
                let b = BOTTOM[k] - offset;
                let y = original[a][1] * 0.45 + original[b][1] * 0.55;
                let z = original[a][2].max(original[b][2]) + 0.00012 * scale;
                mesh.positions[a][1] = original[a][1] + (y - original[a][1]) * blink;
                mesh.positions[b][1] = original[b][1] + (y - original[b][1]) * blink;
                mesh.positions[a][2] = original[a][2] + (z - original[a][2]) * blink;
                mesh.positions[b][2] = original[b][2] + (z - original[b][2]) * blink;
            }
        }
    }
    mesh.normals.fill([0.; 3]);
    for &[a, b, c] in &mesh.triangles {
        let pa = mesh.positions[a as usize];
        let pb = mesh.positions[b as usize];
        let pc = mesh.positions[c as usize];
        let u = std::array::from_fn::<_, 3, _>(|k| pb[k] - pa[k]);
        let v = std::array::from_fn::<_, 3, _>(|k| pc[k] - pa[k]);
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        for i in [a, b, c] {
            for (normal, component) in mesh.normals[i as usize].iter_mut().zip(n) {
                *normal += component;
            }
        }
    }
    for n in &mut mesh.normals {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
        for c in n {
            *c /= len;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{eyes, geometry::Pack, params};
    #[test]
    fn expressions_preserve_neutral_and_keep_ocular_topology_fixed() {
        let pack = Pack::load().unwrap();
        let base = pack.shape(&params::defaults()).unwrap();
        let mut neutral = base.clone();
        apply(&mut neutral);
        assert_eq!(neutral.positions, base.positions);
        assert_eq!(neutral.colors, base.colors);
        assert_eq!(neutral.normals, base.normals);
        let initial = eyes::fit(&base);
        for blink in [0.25, 0.5, 1.] {
            let mut mesh = base.clone();
            mesh.look.blink = blink;
            apply(&mut mesh);
            let ocular = eyes::fit(&mesh);
            assert_eq!(ocular.points.len(), initial.points.len());
            assert_eq!(ocular.triangles, initial.triangles);
            assert!(mesh
                .positions
                .iter()
                .chain(&mesh.normals)
                .chain(&ocular.points)
                .flatten()
                .all(|x| x.is_finite()));
            for (a, b) in base.positions.iter().zip(&mesh.positions) {
                if a[1] < base.height_cm as f32 / 100. - 0.35 {
                    assert_eq!(a, b);
                }
            }
            if blink == 1. {
                for side in [0, 6692] {
                    for k in 3..13 {
                        assert!(
                            (mesh.positions[TOP[k] - side][1]
                                - mesh.positions[BOTTOM[k] - side][1])
                                .abs()
                                < 1e-6
                        );
                    }
                }
                let iris = 73 * 29;
                assert!(ocular.points[iris][2] < initial.points[iris][2] - 0.006);
            }
        }
    }
    #[test]
    fn opening_jaw_retains_outer_lip_pigment_and_smile_moves_corners() {
        let pack = Pack::load().unwrap();
        let base = pack.shape(&params::defaults()).unwrap();
        let mut jaw = base.clone();
        jaw.look.jaw_open = 1.;
        apply(&mut jaw);
        for i in [466, 468, 455, 454, 463, 7222, 7214, 474] {
            assert_eq!(jaw.colors[i], base.colors[i]);
        }
        assert!(jaw.positions[493][1] < base.positions[493][1] - 0.009);
        let mut smile = base.clone();
        smile.look.smile = 1.;
        apply(&mut smile);
        assert_ne!(smile.positions, base.positions);
        assert_eq!(smile.colors, base.colors);
    }
}

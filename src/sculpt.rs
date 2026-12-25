//! Face relief in the pinned MakeHuman neutral frame (decimetres).
use std::collections::BTreeMap;

const KEYS: [&str; 6] = [
    "orbital_rim",
    "malar_arch",
    "cheek_hollow",
    "jaw_angle",
    "chin_taper",
    "nasal_root",
];

fn ramp(x: f64, from: f64, to: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn band(x: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
    ramp(x, a, b) * ramp(x, d, c)
}

pub(super) fn apply(base: &[[f64; 3]], points: &mut [[f64; 3]], values: &BTreeMap<String, f64>) {
    let weights = KEYS.map(|k| values.get(k).copied().unwrap_or_default());
    if weights == [0.; 6] {
        return;
    }
    let [orbital, malar, cheek, jaw, chin, nasal] = weights;
    // The body group occupies source indices 0..13380. Helpers overlap the face.
    for (&[x, y, z], p) in base.iter().zip(points).take(13380) {
        if !(6.12..7.90).contains(&y) || z <= 0.54 {
            continue;
        }
        let a = x.abs();

        // Follow the brow arch above the lid attachments (highest y = 7.332).
        let crest = y + 0.60 * (a - 0.32).powi(2);
        let brow = orbital
            * band(crest, 7.38, 7.52, 7.56, 7.90)
            * band(a, 0., 0.18, 0.39, 0.69)
            * ramp(z, 0.94, 1.26);
        let bridge =
            nasal * band(y, 6.99, 7.26, 7.34, 7.64) * ramp(a, 0.18, 0.025) * ramp(z, 1.26, 1.46);

        // Wrap from the anterior cheek pad around to the arch ahead of the ear.
        let lateral = ramp(a, 0.32, 0.70);
        let arch = malar
            * band(y, 6.79, 7.04, 7.10, 7.23 + 0.22 * lateral)
            * ramp(a, 0.22, 0.58)
            * ramp(z, 0.65, 0.91)
            * (1. - band(y, 7.12, 7.23, 7.36, 7.48) * ramp(a, 0.57, 0.46));
        // The buccal depression slopes down towards the mouth corner.
        let hollow = cheek
            * band(y - 0.40 * (a - 0.51), 6.52, 6.78, 6.83, 7.04)
            * ramp(a, 0.27, 0.51)
            * ramp(z, 0.70, 1.12);
        let angle = jaw
            * band(y, 6.26, 6.54, 6.64, 6.99)
            * ramp(a, 0.28, 0.54)
            * band(z, 0.54, 0.76, 0.95, 1.36);
        let taper =
            chin * band(y, 6.12, 6.24, 6.34, 6.54) * ramp(z, 0.81, 1.19) * ramp(a, 0.50, 0.28);

        p[0] += x.signum()
            * (0.013 * brow + (0.026 + 0.042 * lateral) * arch - 0.046 * hollow + 0.084 * angle)
            - 0.23 * x * taper;
        p[1] += 0.016 * arch - 0.024 * angle - 0.014 * taper;
        p[2] += 0.057 * brow + 0.063 * bridge + (0.052 - 0.050 * lateral) * arch
            - 0.041 * hollow
            - 0.012 * angle
            + 0.019 * taper;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Pack, Point};

    #[test]
    fn fields_move_anatomical_probes_and_spare_bindings() {
        let pack = Pack::load().unwrap();
        assert!(pack.body.iter().copied().eq(0..13380));
        // Zero-based source index, measured coordinate, expected sign at +1.
        let probes = [
            (229, 2, 1.),
            (5201, 0, -1.),
            (5154, 2, -1.),
            (739, 0, -1.),
            (922, 0, 1.),
            (132, 2, 1.),
        ];
        for (key, (id, axis, sign)) in KEYS.into_iter().zip(probes) {
            let mut p = pack.base.clone();
            apply(&pack.base, &mut p, &[(key.to_owned(), 1.)].into());
            assert!(sign * (p[id][axis] - pack.base[id][axis]) > 0.035, "{key}");
            let mut count = 0;
            for (i, &[x, y, z]) in pack.base.iter().enumerate() {
                if p[i] == pack.base[i] {
                    continue;
                }
                count += 1;
                let lid = (0.19..0.45).contains(&x.abs()) && (7.24..7.335).contains(&y);
                let lips = x.abs() < 0.26 && (6.54..6.70).contains(&y);
                assert!(
                    i < 13380 && (6.15..7.90).contains(&y) && z > 0.54 && !lid && !lips,
                    "{key} moved {i}"
                );
            }
            assert!((100..800).contains(&count), "{key} changed {count} points");
        }
    }

    #[test]
    fn mixed_fields_match_sparse_deltas_on_an_existing_shape() {
        let pack = Pack::load().unwrap();
        let values: BTreeMap<_, _> = KEYS
            .into_iter()
            .map(String::from)
            .zip([0.7, -0.55, 0.9, 0.45, -0.35, -0.8])
            .collect();
        let mut points = pack.base.clone();
        for p in &mut points {
            p[0] *= 1.1;
            p[2] += 0.08;
        }
        let mut expected = points.clone();
        for (key, weight) in &values {
            let mut sample = pack.base.clone();
            apply(&pack.base, &mut sample, &[(key.clone(), 1.)].into());
            for ((dst, src), base) in expected
                .iter_mut()
                .flatten()
                .zip(sample.iter().flatten())
                .zip(pack.base.iter().flatten())
            {
                *dst += weight * (src - base);
            }
        }
        apply(&pack.base, &mut points, &values);
        for (a, b) in points.iter().flatten().zip(expected.iter().flatten()) {
            assert!((a - b).abs() < 1e-12);
        }
    }

    fn area([a, b, c]: [Point; 3]) -> Point {
        let [x, y, z] = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let [u, v, w] = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        [y * w - z * v, z * u - x * w, x * v - y * u]
    }

    #[test]
    fn all_extreme_combinations_preserve_face_orientation() {
        let pack = Pack::load().unwrap();
        let dot = |a: Point, b: Point| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let faces: Vec<_> = pack
            .triangles
            .iter()
            .map(|t| t.map(|i| pack.body[i as usize]))
            .filter(|ids| ids.iter().any(|&i| pack.base[i][1] > 6.1))
            .map(|ids| (ids, area(ids.map(|i| pack.base[i]))))
            .filter(|(_, n)| dot(*n, *n) > 0.)
            .collect();
        for mask in 0..64 {
            let mut p = pack.base.clone();
            let values = KEYS
                .iter()
                .enumerate()
                .map(|(i, k)| (k.to_string(), if mask & (1 << i) == 0 { -1. } else { 1. }))
                .collect();
            apply(&pack.base, &mut p, &values);
            for &(ids, before) in &faces {
                let after = area(ids.map(|i| p[i]));
                assert!(
                    dot(before, after) > 0.50 * dot(before, before),
                    "{mask} {ids:?}"
                );
            }
        }
    }
}

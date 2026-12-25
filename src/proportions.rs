//! Neutral-space, additive anatomical fields. Helpers receive the same field as skin.
use std::collections::BTreeMap;
pub const KEYS: [&str; 8] = [
    "neck_width",
    "chest_width",
    "waist_width",
    "hip_width",
    "arm_girth",
    "thigh_girth",
    "calf_girth",
    "torso_depth",
];
fn smooth(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn band(y: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
    smooth((y - a) / (b - a)) * (1. - smooth((y - c) / (d - c)))
}
pub fn apply(
    base: &[[f64; 3]],
    points: &mut [[f64; 3]],
    ground: f64,
    values: &BTreeMap<String, f64>,
) {
    let v = KEYS.map(|k| values.get(k).copied().unwrap_or(0.));
    if v.iter().all(|&x| x == 0.) {
        return;
    }
    for (p, q) in base.iter().zip(points) {
        let [x, _, z] = p.map(|n| n * 0.1);
        let y = (p[1] - ground) * 0.1;
        let ax = x.abs();
        let torso = 1. - smooth((ax - 0.17) / 0.065);
        let neck = band(y, 1.345, 1.395, 1.445, 1.48) * (1. - smooth((ax - 0.065) / 0.04));
        let chest = band(y, 1.08, 1.19, 1.27, 1.335) * torso;
        let waist = band(y, 0.90, 0.99, 1.065, 1.19) * torso;
        let hip = band(y, 0.70, 0.82, 0.90, 1.01) * torso;
        let depth = band(y, 0.76, 0.90, 1.26, 1.34) * torso;
        let mut dx = x
            * (0.24 * v[0] * neck + 0.24 * v[1] * chest + 0.30 * v[2] * waist + 0.23 * v[3] * hip);
        let mut dz = (z - 0.014) * (0.15 * v[0] * neck + 0.22 * v[7] * depth);
        // Radial sleeve volume around the measured shoulder-to-wrist axis.
        let axis = [0.2635, -0.2794, 0.1611];
        let d = [ax - 0.1677, y - 1.3413, z - 0.0146];
        let length2 = axis.iter().map(|n| n * n).sum::<f64>();
        let t = d.iter().zip(axis).map(|(a, b)| a * b).sum::<f64>() / length2;
        let arm = band(t, 0.06, 0.23, 0.78, 1.02) * smooth((ax - 0.17) / 0.06) * 0.32 * v[4];
        dx += (d[0] - axis[0] * t) * x.signum() * arm;
        dz += (d[2] - axis[2] * t) * arm;
        let dy = (d[1] - axis[1] * t) * arm;
        let leg = 0.30 * v[5] * band(y, 0.40, 0.53, 0.76, 0.88)
            + 0.32 * v[6] * band(y, 0.12, 0.23, 0.36, 0.48);
        let side = if x == 0. { 0. } else { x.signum() };
        let cx = side * (0.1104 + (0.8654 - y) * 0.151);
        let cz = if y > 0.447 {
            0.0123 + (0.032 - 0.0123) * (0.8654 - y) / 0.4181
        } else {
            0.032 + (-0.0009 - 0.032) * (0.4473 - y) / 0.3753
        };
        dx += (x - cx) * leg;
        dz += (z - cz) * leg;
        q[0] += dx * 10.;
        q[1] += dy * 10.;
        q[2] += dz * 10.;
    }
}

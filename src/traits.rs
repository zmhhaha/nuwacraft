//! Artistic landmarks in the existing morph space. All values are absolute.
use crate::params;
use serde_json::{json, Value};
pub type Values = std::collections::BTreeMap<String, f64>;

// Each row gives the controls above it in hundredths of slider travel.
// Order matters: local instructions override the broad build.
type Group = (
    &'static str,
    &'static [&'static str],
    &'static [(&'static str, &'static [i8])],
);
#[rustfmt::skip]
const GROUPS: &[Group] = &[
    ("build", &["shoulder_width","neck_width","chest_width","waist_width","hip_width",
                "arm_girth","thigh_girth","calf_girth","torso_depth"], &[
        ("slender",       &[-36,-34,-31,-38,-18,-36,-29,-29,-33]),
        ("balanced",      &[  0,  0,  0,  0,  0,  0,  0,  0,  0]),
        ("lean_athletic", &[ 55, 16, 27,-31, -7, 32, 24, 23,  6]),
        ("powerful",      &[ 76, 60, 57, 22, 19, 72, 58, 49, 46]),
        ("full",          &[ 16, 24, 33, 49, 54, 31, 43, 28, 55]),
    ]),
    ("shoulder", &["shoulder_width"], &[("narrow",&[-54]), ("balanced",&[0]), ("broad",&[72])]),
    ("waist", &["waist_width"], &[("narrow",&[-40]), ("balanced",&[0]), ("broad",&[45])]),
    ("limbs", &["arm_length","leg_length"], &[
        ("short",&[-44,-54]), ("balanced",&[0,0]), ("long",&[46,63]),
    ]),
    ("face_shape", &["face_shape","face_width","cheeks","cheekbones","cheek_volume",
                     "cheek_height","temple","jaw_width","chin_height","chin_depth",
                     "orbital_rim","malar_arch","cheek_hollow","jaw_angle","chin_taper","nasal_root"], &[
        ("oval",    &[-77,-35, 12, 17,  9, 11, -9,-27, 26,  8,   16, 19,  6,-24, 19, -6]),
        ("round",   &[-18, 48, 68, -7, 38,  2, 14,  5,-49,-19,  -21,-11,-43,-11,-19,-26]),
        ("square",  &[ 61, 33,-13, 22,  4, -9, 18, 51, -5,  6,   36, 28, 17, 51,-38, 21]),
        ("heart",   &[-29, 10, 22, 26, 15, 24, 34,-58,-18, 14,    8, 15, -9,-28, 36,  9]),
        ("diamond", &[  5,-12,-39, 68,-18, 37,-34,-38, 32, 26,   23, 48, 29, -8, 21, 20]),
    ]),
    ("eyes", &["eye_size","eye_opening","eye_inner","eye_outer","eyelid_height",
               "eyelid_curve","brow_height","brow_angle","brow_depth"], &[
        ("almond",   &[ 23,-13, -9, 24,  8,-15,  8, 12,  7]),
        ("round",    &[ 45, 53,  7, -7, 31, 32, 37, -7,-19]),
        ("upturned", &[ 18,  8,-19, 58, 25,  7, 18, 32,  5]),
        ("deep_set", &[-17,-18, -5,  8,-17, -8,-28,-15, 64]),
    ]),
    ("nose", &["nose_width","nose_depth","nose_tip_width","nose_tip_angle",
               "nose_flare","nose_bridge","nose_length"], &[
        ("delicate", &[-54, 12,-42, 12,-34,  6,-16]),
        ("straight", &[-15, 54, -9,-16,-12, 25, 29]),
        ("broad",    &[ 59,  9, 38,  4, 34, -6,  3]),
        ("upturned", &[  3,-22, 10, 63,  8,-19,-31]),
    ]),
    ("lips", &["mouth_width","lip_upper","lip_lower","cupid_bow","cupid_width","mouth_depth"], &[
        ("fine",     &[-16,-42,-31, 14,-13,-12]),
        ("balanced", &[  0,  0,  0,  0,  0,  0]),
        ("full",     &[ 19, 46, 60, 12, 24, 19]),
        ("defined",  &[  9, 23, 12, 56,-22,  6]),
    ]),
];

pub fn schema() -> Value {
    let (min, max) = params::range("height_cm");
    let mut properties = json!({
        "height_cm":{"type":"number","minimum":min,"maximum":max},
        "muscularity":{"type":"number","minimum":0,"maximum":1}
    });
    for &(name, _, rows) in GROUPS {
        let choices: Vec<_> = rows.iter().map(|r| r.0).collect();
        properties[name] = json!({"type":"string","enum":choices});
    }
    json!({"type":"object","properties":properties,"additionalProperties":false})
}

pub fn resolve(traits: &Value) -> Result<Values, String> {
    let obj = traits.as_object().ok_or("traits must be an object")?;
    let mut patch = Values::new();
    for (name, v) in obj {
        let (min, max) = match name.as_str() {
            "height_cm" => params::range(name),
            "muscularity" => (0., 1.),
            k if GROUPS.iter().any(|g| g.0 == k) => continue,
            _ => return Err(format!("unknown trait {name}")),
        };
        let n = v
            .as_f64()
            .filter(|x| (min..=max).contains(x))
            .ok_or_else(|| format!("traits.{name} must be a number in [{min}, {max}]"))?;
        if name == "height_cm" {
            patch.insert(name.clone(), n);
        }
    }
    for &(name, keys, rows) in GROUPS {
        let Some(v) = obj.get(name) else { continue };
        let &(_, row) = rows
            .iter()
            .find(|r| v == r.0)
            .ok_or_else(|| format!("invalid traits.{name}"))?;
        for (&key, &value) in keys.iter().zip(row) {
            patch.insert(key.into(), f64::from(value) / 100.);
        }
    }
    if let Some(shape) = traits["face_shape"].as_str() {
        let row = face_relief(shape);
        for (k, x) in crate::morphs::FACE.into_iter().zip(row) {
            patch.insert(k.into(), f64::from(x) / 100.);
        }
    }
    let build = traits["build"].as_str();
    let mass = match build {
        Some("slender") => -0.25,
        Some("lean_athletic") => 0.52,
        Some("powerful") => 0.82,
        Some("full") => -0.10,
        _ => 0.,
    };
    if build.is_some() || traits.get("muscularity").is_some() {
        let strength = traits["muscularity"]
            .as_f64()
            .map_or(mass, |m| m * 1.22 - 0.25);
        for (k, v) in crate::morphs::BODY.into_iter().zip([
            mass * 0.42,
            strength,
            strength * 0.88,
            strength * 0.83,
            strength * 0.85,
            strength * 0.91,
            strength * 0.9,
            strength * 0.81,
        ]) {
            if k != "shoulder_slope" || build.is_some() {
                patch.insert(k.into(), v);
            }
        }
    }
    // A silhouette cue, independent of height and waist. Absolute anchors
    // keep repeated requests idempotent even without the original build.
    if let Some(m) = traits["muscularity"].as_f64() {
        for (k, low, high) in [
            ("neck_width", -0.25, 0.61),
            ("chest_width", -0.25, 0.59),
            ("arm_girth", -0.4, 0.81),
            ("thigh_girth", -0.3, 0.61),
            ("calf_girth", -0.3, 0.56),
            ("torso_depth", -0.24, 0.43),
        ] {
            let target = low + (high - low) * m;
            let value = patch
                .get(k)
                .map_or(target, |build| 0.35 * build + 0.65 * target);
            patch.insert(k.into(), value);
        }
    }
    Ok(patch)
}

// Alternate taper and breadth early, then explore upper/lower mass distribution.
// Each silhouette is paired with a different facial profile.
#[rustfmt::skip]
const STUDIES: [([&str;4], [i8;11]);8] = [
    // contour, eyes, nose, lips      shoulder neck chest waist hip arm thigh calf depth reach stride
    (["oval","upturned","straight","fine"],   [-41,-36,-29,-47,  9,-39,-25,-35,-28, 46, 68]),
    (["square","deep_set","broad","defined"], [ 79, 56, 59, 24, 13, 72, 54, 49, 48, 16,-18]),
    (["round","round","upturned","full"],     [-19,  4, 21, 39, 47, 15, 34, 14, 42,-44,-57]),
    (["diamond","almond","delicate","defined"],[66, 19, 38,-38, -9, 47, 23, 27,  9, 32, 48]),
    (["heart","round","delicate","fine"],     [-38,-19,-12,-36, 54,-21, 38,  8, -6, -7, 39]),
    (["oval","deep_set","straight","full"],   [ 37,  2, 17,-12,-39, 19,-22,-17,-15, 52, 21]),
    (["square","almond","upturned","fine"],   [ 10, 34, 15, 13, 37, 23, 68, 54, 20,-21,-43]),
    (["heart","upturned","broad","full"],     [-29,-24,-26,  7,-27,-41,-34,-21,-12,-37,-28]),
];

fn face_relief(shape: &str) -> [i8; 6] {
    match shape {
        "oval" => [12, 4, 8, 16, 7, -6],
        "round" => [-34, -19, 23, -11, 16, -31],
        "square" => [9, 28, 10, 11, -8, 16],
        "heart" => [-14, 6, 32, 5, 21, -19],
        "diamond" => [6, 22, 33, 18, 8, 14],
        _ => [0; 6],
    }
}

pub fn variant(base: &Values, scope: &str, index: usize, seed: u32, strength: f64) -> Values {
    let mut patch = Values::new();
    if !(1..=8).contains(&index) || strength <= 0. {
        return patch;
    }
    // A seeded permutation keeps all eight profiles present. Vary the
    // contribution of each whole feature, never its individual sliders.
    let mix = seed.wrapping_mul(0x9e3779b9);
    let slot = ((index - 1) * (1 + 2 * ((mix >> 27) as usize % 4)) + (mix >> 29) as usize) % 8;
    let (face, body) = STUDIES[slot];
    let mut blend = |keys: &[&str], row: &[i8], group: u32| {
        let weight = strength * (0.80 + 0.20 * f64::from(mix.rotate_left(group * 6) & 255) / 255.);
        for (&key, &v) in keys.iter().zip(row) {
            let start = base.get(key).copied().unwrap_or(0.);
            let value = start + weight * (f64::from(v) / 100. - start);
            if value != start {
                patch.insert(key.into(), value);
            }
        }
    };
    if matches!(scope, "face" | "both") {
        for (i, (&style, &(_, keys, rows))) in face.iter().zip(&GROUPS[4..]).enumerate() {
            let row = rows.iter().find(|r| r.0 == style).unwrap().1;
            blend(keys, row, i as u32);
        }
        blend(&crate::morphs::FACE, &face_relief(face[0]), 3);
        blend(
            &["eye_spacing"],
            &[[-16, -24, 34, 11, 26, -32, 13, 37][slot]],
            4,
        );
    }
    if matches!(scope, "body" | "both") {
        blend(GROUPS[0].1, &body[..9], 5);
        blend(GROUPS[3].1, &body[9..], 4);
        let mass = [-12, 78, -9, 56, 6, 28, 42, -15][slot];
        blend(
            &crate::morphs::BODY,
            &[
                mass / 2,
                mass,
                mass,
                mass / 3 * 2,
                mass,
                mass,
                mass,
                mass / 3 * 2,
            ],
            5,
        );
    }
    patch
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn traits_follow_catalogue_and_reject_unknowns() {
        let base = params::defaults();
        for &(name, keys, rows) in GROUPS {
            for &(choice, row) in rows {
                assert_eq!(keys.len(), row.len());
                let patch = resolve(&json!({(name):choice})).unwrap();
                assert_eq!(
                    patch.len(),
                    keys.len()
                        + match name {
                            "build" => 8,
                            "face_shape" => 6,
                            _ => 0,
                        }
                );
                assert!(patch
                    .iter()
                    .all(|(k, v)| base.contains_key(k) && v.abs() <= 1.));
            }
        }
        for bad in [
            json!({"eyes":"bright"}),
            json!({"height_cm":193}),
            json!({"waist":null}),
            json!({"muscularity":-1}),
            json!({"body_fat":14}),
        ] {
            assert!(resolve(&bad).is_err());
        }
    }

    #[test]
    fn local_overrides_win_and_muscularity_is_monotone() {
        let mut request = json!({"height_cm":178,"build":"lean_athletic","muscularity":0.7,"shoulder":"broad","waist":"narrow","limbs":"long"});
        let patch = resolve(&request).unwrap();
        assert_eq!(patch["height_cm"], 178.);
        assert_eq!(patch["shoulder_width"], 0.72);
        assert_eq!(patch["waist_width"], -0.4);
        assert!(patch["leg_length"] > patch["arm_length"]);
        assert_eq!(patch.len(), 20);
        request["muscularity"] = json!(0.1);
        let lean = resolve(&request).unwrap();
        for k in ["arm_girth", "thigh_girth", "calf_girth", "chest_width"] {
            assert!(patch[k] > lean[k]);
        }
    }

    #[test]
    fn variants_stay_scoped_and_repeatable() {
        let base = params::preset("stone").unwrap();
        for seed in [0, 1, 42, u32::MAX] {
            let mut seen = Vec::new();
            assert!(variant(&base, "both", 0, seed, 1.).is_empty());
            for i in 1..=8 {
                let face = variant(&base, "face", i, seed, 1.);
                let body = variant(&base, "body", i, seed, 1.);
                assert!(body
                    .keys()
                    .all(|k| params::PROPORTION_KEYS.contains(&k.as_str())
                        || crate::morphs::BODY.contains(&k.as_str())
                        || params::KEYS[10..13].contains(&k.as_str())));
                assert!(face.keys().all(|k| params::KEYS[..9].contains(&k.as_str())
                    || params::KEYS[13..50].contains(&k.as_str())
                    || crate::morphs::FACE.contains(&k.as_str())
                    || params::SCULPT_KEYS.contains(&k.as_str())));
                let both = variant(&base, "both", i, seed, 1.);
                assert_eq!(both, face.into_iter().chain(body).collect());
                assert!(both.iter().all(|(k, v)| *v != base[k] && v.abs() <= 1.));
                assert!(!seen.contains(&both));
                seen.push(both);
                assert!(variant(&base, "both", i, seed, 0.).is_empty());
            }
        }
    }
}

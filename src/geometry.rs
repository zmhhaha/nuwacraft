//! Deterministic MakeHuman data evaluation; all original indices survive until display extraction.
use crate::appearance::{paint, Look};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const MANIFEST: &str = include_str!("../docs/makehuman-sources.json");
#[path = "geometry/assets.rs"]
mod embedded;
#[path = "proportions.rs"]
mod proportions;
#[path = "sculpt.rs"]
mod sculpt;
use embedded::{FILES, MANIFEST_DIGEST, MORPHS};
const COMMIT: &str = "a8bc2d54ff0ac92e78ff71431b1023eda42bf482";
type Point = [f64; 3];
type Target = Vec<(usize, Point)>;
pub struct Pack {
    pub digest: String,
    base: Vec<Point>,
    body: Vec<usize>,
    triangles: Vec<[u32; 3]>,
    targets: Vec<Target>,
    joints: Vec<Vec<usize>>,
    ground: f64,
    morphs: Vec<Morph>,
}
struct Morph {
    key: &'static str,
    negative: Vec<usize>,
    positive: Vec<usize>,
    amplitude: f64,
}
#[derive(Clone, Debug)]
pub struct Mesh {
    /// Complete evaluated source including non-rendered joint helpers.
    pub source: Vec<[f32; 3]>,
    pub look: Look,
    pub colors: Vec<[f32; 3]>,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
    pub shoulder_joint_span: f64,
    pub nose_probe_span: f64,
    pub height_cm: f64,
    pub head_center_y: f32,
    /// Uniform multiplier relative to the native source-to-meter factor 0.1.
    pub scale: f64,
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn text(bytes: &[u8]) -> Result<&str, String> {
    std::str::from_utf8(bytes).map_err(|e| e.to_string())
}
fn number(s: &str) -> Result<f64, String> {
    let n: f64 = s.parse().map_err(|_| format!("invalid coordinate {s}"))?;
    if n.is_finite() {
        Ok(n)
    } else {
        Err("nonfinite coordinate".into())
    }
}
fn validate(manifest: &str, files: &[(&str, &[u8])]) -> Result<String, String> {
    let m: Value = serde_json::from_str(manifest).map_err(|e| e.to_string())?;
    if m["commit"] != COMMIT || m["repository"] != "https://github.com/makehumancommunity/makehuman"
    {
        return Err("unexpected MakeHuman source revision".into());
    }
    let entries = m["files"]
        .as_array()
        .ok_or("missing asset manifest files")?;
    if entries.len() != 133 || files.len() != 133 {
        return Err("expected 133 source assets".into());
    }
    let digest = hash(&serde_json::to_vec(&m).map_err(|e| e.to_string())?);
    if digest != MANIFEST_DIGEST {
        return Err("untrusted canonical asset manifest SHA-256".into());
    }
    for (name, bytes) in files {
        let entry = entries
            .iter()
            .find(|e| {
                e["path"]
                    .as_str()
                    .is_some_and(|p| p.rsplit('/').next() == Some(*name))
            })
            .ok_or_else(|| format!("missing manifest entry: {name}"))?;
        let path = entry["path"].as_str().ok_or("missing source path")?;
        let expected_url = format!(
            "https://raw.githubusercontent.com/makehumancommunity/makehuman/{COMMIT}/{path}"
        );
        if entry["url"] != expected_url || entry["license"] != "CC0-1.0" {
            return Err(format!("invalid source or CC0 declaration: {name}"));
        }
        if entry["sha256"] != hash(bytes) {
            return Err(format!(
                "SHA-256 mismatch: {name}; requires ordered topology at {COMMIT}"
            ));
        }
        let s = text(bytes)?;
        if name.ends_with("target") || name.ends_with("obj") {
            if !s.lines().take(8).any(|l| l.contains("CC0")) {
                return Err(format!("missing embedded CC0 license: {name}"));
            }
        } else {
            let j: Value = serde_json::from_str(s).map_err(|e| format!("{name}: {e}"))?;
            if j["license"] != "CC0" {
                return Err(format!("missing embedded CC0 license: {name}"));
            }
        }
    }
    // serde_json's default map is lexicographically ordered, recursively, so whitespace and key order are immaterial.
    Ok(hash(&serde_json::to_vec(&m).map_err(|e| e.to_string())?))
}
impl Pack {
    pub fn load() -> Result<Self, String> {
        let digest = validate(MANIFEST, &FILES)?;
        let mut base = Vec::new();
        let mut faces = Vec::new();
        let mut body_group = false;
        for line in text(FILES[0].1)?.lines() {
            let w: Vec<_> = line.split_whitespace().collect();
            match w.first().copied() {
                Some("v") if w.len() == 4 => {
                    base.push([number(w[1])?, number(w[2])?, number(w[3])?])
                }
                Some("g") => body_group = w[1..].contains(&"body"),
                Some("f") if body_group => {
                    let face: Result<Vec<usize>, String> = w[1..]
                        .iter()
                        .map(|s| {
                            s.split('/')
                                .next()
                                .unwrap()
                                .parse::<usize>()
                                .map_err(|_| "invalid OBJ index".into())
                                .and_then(|i| i.checked_sub(1).ok_or("zero OBJ index".into()))
                        })
                        .collect();
                    let f = face?;
                    if f.len() < 3 {
                        return Err("short face".into());
                    }
                    for i in 1..f.len() - 1 {
                        faces.push([f[0], f[i], f[i + 1]]);
                    }
                }
                _ => {}
            }
        }
        if base.len() != 19158 || faces.iter().flatten().any(|&i| i >= base.len()) {
            return Err("incompatible ordered source topology".into());
        }
        let body: Vec<_> = faces
            .iter()
            .flatten()
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        if body.len() != 13380 {
            return Err(format!(
                "expected 13380 body vertices, found {}",
                body.len()
            ));
        }
        let mut remap = vec![0u32; base.len()];
        for (i, &v) in body.iter().enumerate() {
            remap[v] = i as u32;
        }
        let triangles = faces.iter().map(|f| f.map(|i| remap[i])).collect();
        let mut targets = Vec::new();
        for (name, bytes) in &FILES[3..] {
            let mut target = Vec::new();
            let mut seen = BTreeSet::new();
            for l in text(bytes)?
                .lines()
                .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
            {
                let w: Vec<_> = l.split_whitespace().collect();
                if w.len() != 4 {
                    return Err(format!("malformed target {name}"));
                }
                let i: usize = w[0]
                    .parse()
                    .map_err(|_| format!("invalid target index: {name}"))?;
                if i >= base.len() || !seen.insert(i) {
                    return Err(format!("invalid or duplicate target index: {name}"));
                }
                target.push((i, [number(w[1])?, number(w[2])?, number(w[3])?]));
            }
            targets.push(target);
        }
        if targets[..4].iter().map(Vec::len).collect::<Vec<_>>() != [5920, 5568, 62, 60] {
            return Err("incompatible target definitions".into());
        }
        let rig: Value = serde_json::from_slice(FILES[1].1).map_err(|e| e.to_string())?;
        let all_joints = rig["joints"].as_object().ok_or("missing joints")?;
        if all_joints.len() != 326 || rig["bones"].as_object().map(|v| v.len()) != Some(163) {
            return Err("incompatible default rig".into());
        }
        let weights: Value = serde_json::from_slice(FILES[2].1).map_err(|e| e.to_string())?;
        if rig["version"] != 110 || weights["version"] != 110 {
            return Err("incompatible rig/weights revision".into());
        }
        for entries in weights["weights"]
            .as_object()
            .ok_or("missing weights")?
            .values()
        {
            for entry in entries.as_array().ok_or("invalid weights")? {
                let pair = entry.as_array().ok_or("invalid weight pair")?;
                if pair.len() != 2
                    || pair[0].as_u64().is_none_or(|i| i >= base.len() as u64)
                    || pair[1]
                        .as_f64()
                        .is_none_or(|v| !v.is_finite() || !(0.0..=1.0).contains(&v))
                {
                    return Err("invalid skin weight or index".into());
                }
            }
        }
        for joint in all_joints.values() {
            let ids = joint.as_array().ok_or("invalid joint definition")?;
            if ids.is_empty()
                || ids
                    .iter()
                    .any(|i| i.as_u64().is_none_or(|i| i >= base.len() as u64))
            {
                return Err("joint index out of range".into());
            }
        }
        for bone in rig["bones"].as_object().unwrap().values() {
            for end in ["head", "tail"] {
                if bone[end]
                    .as_str()
                    .is_none_or(|name| !all_joints.contains_key(name))
                {
                    return Err("unresolved bone joint reference".into());
                }
            }
        }
        let joints = ["upperarm01.L____head", "upperarm01.R____head"]
            .iter()
            .map(|name| {
                all_joints
                    .get(*name)
                    .ok_or("missing shoulder joint")
                    .map(|v| {
                        v.as_array()
                            .unwrap()
                            .iter()
                            .map(|i| i.as_u64().unwrap() as usize)
                            .collect()
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        // Resolve the declarative paths once. The only executable asset paths are fixed
        // include_bytes! declarations above; neither manifests nor callers perform IO.
        let mut morphs = Vec::new();
        for &(key, path, negative, positive, amplitude) in MORPHS {
            let resolve = |suffix: &str| -> Result<Vec<usize>, String> {
                let mut indices = Vec::new();
                for side in if path.contains('*') {
                    &["l", "r"][..]
                } else {
                    &[""][..]
                } {
                    let stem = path
                        .rsplit('/')
                        .next()
                        .ok_or("invalid target stem")?
                        .replace('*', side);
                    let filename = format!("{stem}-{suffix}.target");
                    let index = FILES
                        .iter()
                        .position(|(name, _)| *name == filename)
                        .ok_or_else(|| format!("missing declared target {filename}"))?;
                    if index < 3 {
                        return Err("invalid morph binding".into());
                    }
                    indices.push(index - 3);
                }
                Ok(indices)
            };
            morphs.push(Morph {
                key,
                negative: resolve(negative)?,
                positive: resolve(positive)?,
                amplitude,
            });
        }
        let ground = body
            .iter()
            .map(|&i| base[i][1])
            .fold(f64::INFINITY, f64::min);
        Ok(Self {
            digest,
            base,
            body,
            triangles,
            targets,
            joints,
            ground,
            morphs,
        })
    }
    pub fn evaluate(&self, shoulder: f64, nose: f64) -> Result<Mesh, String> {
        if [shoulder, nose]
            .iter()
            .any(|v| !v.is_finite() || !(-1.0..=1.0).contains(v))
        {
            return Err("parameters must be finite and in [-1, 1]".into());
        }
        let mut p = self.base.clone();
        for (slot, value) in [(0, shoulder), (2, nose)] {
            let t = &self.targets[slot + usize::from(value > 0.0)];
            for &(i, d) in t {
                for a in 0..3 {
                    p[i][a] += value.abs() * d[a];
                }
            }
        }
        self.finish(p, self.ground, 0.1, Look::default())
    }
    /// Evaluate absolute parameters. Unspecified values use neutral defaults.
    pub fn shape(&self, values: &BTreeMap<String, f64>) -> Result<Mesh, String> {
        let p = self.morph_points(values)?;
        let ground = self
            .body
            .iter()
            .map(|&i| p[i][1])
            .fold(f64::INFINITY, f64::min);
        let top = self
            .body
            .iter()
            .map(|&i| p[i][1])
            .fold(f64::NEG_INFINITY, f64::max);
        if !ground.is_finite() || !top.is_finite() || top <= ground {
            return Err("invalid body height".into());
        }
        let mut meter_scale =
            values.get("height_cm").copied().unwrap_or(166.589) / 100.0 / (top - ground);
        // Preserve bit-exact v0.1 baseline coordinates and GLB payload at neutral scale.
        if (meter_scale - 0.1).abs() < 1e-14 {
            meter_scale = 0.1;
        }
        self.finish(p, ground, meter_scale, Look::from_values(values))
    }

    /// Keep the editor in unrounded local coordinates until height is solved.
    /// Accumulated world-space rounding distorts normals on small facial triangles.
    pub fn local_positions(&self, values: &BTreeMap<String, f64>) -> Result<Vec<Point>, String> {
        let points = self.morph_points(values)?;
        Ok(points.into_iter().map(|p| p.map(|v| v * 0.1)).collect())
    }
    pub fn body_ids(&self) -> &[usize] {
        &self.body
    }
    fn morph_points(&self, values: &BTreeMap<String, f64>) -> Result<Vec<Point>, String> {
        for (name, &value) in values {
            let (min, max) = crate::params::range(name);
            if !crate::params::keys().contains(&name.as_str())
                || !value.is_finite()
                || !(min..=max).contains(&value)
                || (crate::params::is_discrete(name) && value.fract() != 0.)
            {
                return Err(format!("invalid shape parameter: {name}"));
            }
        }
        let get = |name: &str| {
            values
                .get(name)
                .copied()
                .unwrap_or(if name == "height_cm" { 166.589 } else { 0.0 })
        };
        let mut p = self.base.clone();
        // Ordered accumulation is independent of caller map insertion order. The amplitudes
        // preserve readable anatomy while keeping additive combinations conservative.
        type Mapping<'a> = (&'a str, &'a [&'a str], &'a [&'a str], f64, bool);
        let mappings: [Mapping; 12] = [
            (
                "shoulder_width",
                &["measure-shoulder-dist-decr.target"],
                &["measure-shoulder-dist-incr.target"],
                1.0,
                false,
            ),
            (
                "nose_width",
                &["nose-width1-decr.target"],
                &["nose-width1-incr.target"],
                1.0,
                false,
            ),
            (
                "face_width",
                &["head-scale-horiz-decr.target"],
                &["head-scale-horiz-incr.target"],
                0.8,
                true,
            ),
            (
                "face_shape",
                &["head-oval.target"],
                &["head-square.target"],
                0.85,
                true,
            ),
            (
                "cheeks",
                &["head-fat-decr.target"],
                &["head-fat-incr.target"],
                0.9,
                true,
            ),
            (
                "eye_spacing",
                &["l-eye-trans-in.target", "r-eye-trans-in.target"],
                &["l-eye-trans-out.target", "r-eye-trans-out.target"],
                1.0,
                true,
            ),
            (
                "jaw_width",
                &["chin-width-decr.target"],
                &["chin-width-incr.target"],
                1.0,
                true,
            ),
            (
                "chin_depth",
                &["chin-prominent-decr.target"],
                &["chin-prominent-incr.target"],
                1.0,
                true,
            ),
            (
                "nose_depth",
                &["nose-scale-depth-decr.target"],
                &["nose-scale-depth-incr.target"],
                1.0,
                true,
            ),
            (
                "mouth_width",
                &["mouth-scale-horiz-decr.target"],
                &["mouth-scale-horiz-incr.target"],
                1.0,
                true,
            ),
            (
                "arm_length",
                &[
                    "measure-upperarm-length-decr.target",
                    "measure-lowerarm-length-decr.target",
                ],
                &[
                    "measure-upperarm-length-incr.target",
                    "measure-lowerarm-length-incr.target",
                ],
                0.65,
                false,
            ),
            (
                "leg_length",
                &[
                    "measure-upperleg-height-decr.target",
                    "measure-lowerleg-height-decr.target",
                ],
                &[
                    "measure-upperleg-height-incr.target",
                    "measure-lowerleg-height-incr.target",
                ],
                0.65,
                false,
            ),
        ];
        for (name, negative, positive, amplitude, face_only) in mappings {
            let value = get(name);
            if value == 0.0 {
                continue;
            }
            for file in if value < 0.0 { negative } else { positive } {
                let slot = FILES
                    .iter()
                    .position(|(n, _)| n == file)
                    .ok_or_else(|| format!("missing target {file}"))?
                    - 3;
                for &(i, d) in &self.targets[slot] {
                    // The source includes a stray chin entry near the pelvis and broad head
                    // helpers down into the neck. Smoothly isolate new face morphs to the head.
                    let mask = if face_only {
                        let t = ((self.base[i][1] - 5.8) / 0.35).clamp(0.0, 1.0);
                        t * t * (3.0 - 2.0 * t)
                    } else {
                        1.0
                    };
                    for axis in 0..3 {
                        // X/Z projection keeps the crown and height solver invariant under
                        // face edits. Thus a face-only edit cannot rescale the rest of the body.
                        if face_only && axis == 1 {
                            continue;
                        }
                        p[i][axis] += d[axis] * value.abs() * amplitude * mask;
                    }
                }
            }
        }
        // New face controls preserve all three authentic displacement axes. A fixed
        // smooth lower mask removes neck/body leakage; a fixed upper mask freezes the
        // crown. Masks depend only on neutral topology, keeping studio delta sampling linear.
        for morph in &self.morphs {
            let value = get(morph.key);
            if value == 0.0 {
                continue;
            }
            let indices = if value < 0.0 {
                &morph.negative
            } else {
                &morph.positive
            };
            for &slot in indices {
                for &(i, d) in &self.targets[slot] {
                    let y = self.base[i][1];
                    let lower = ((y - 5.8) / 0.35).clamp(0.0, 1.0);
                    let upper = ((8.3 - y) / 0.3).clamp(0.0, 1.0);
                    let mask =
                        lower * lower * (3.0 - 2.0 * lower) * upper * upper * (3.0 - 2.0 * upper);
                    for axis in 0..3 {
                        p[i][axis] += d[axis] * value.abs() * morph.amplitude * mask;
                    }
                }
            }
        }
        proportions::apply(&self.base, &mut p, self.ground, values);
        sculpt::apply(&self.base, &mut p, values);
        crate::morphs::apply(&mut p, values);
        Ok(p)
    }
    fn finish(
        &self,
        p: Vec<Point>,
        ground: f64,
        meter_scale: f64,
        look: Look,
    ) -> Result<Mesh, String> {
        let joint_x =
            |ids: &Vec<usize>| ids.iter().map(|&i| p[i][0]).sum::<f64>() / ids.len() as f64;
        // Diagnostic probes deliberately retain documented source-OBJ units.
        let shoulder_joint_span = (joint_x(&self.joints[0]) - joint_x(&self.joints[1])).abs();
        let nose_probe_span = (p[6899][0] - p[115][0]).abs();
        let positions: Vec<[f32; 3]> = self
            .body
            .iter()
            .map(|&i| {
                [
                    (p[i][0] * meter_scale) as f32,
                    ((p[i][1] - ground) * meter_scale) as f32,
                    (p[i][2] * meter_scale) as f32,
                ]
            })
            .collect();
        let mut normals = vec![[0f32; 3]; positions.len()];
        for &[a, b, c] in &self.triangles {
            let p0 = positions[a as usize];
            let p1 = positions[b as usize];
            let p2 = positions[c as usize];
            let u = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let v = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            if n.iter().any(|v| !v.is_finite()) || n.iter().map(|v| v * v).sum::<f32>() <= 1e-20 {
                return Err("degenerate body triangle".into());
            }
            for i in [a, b, c] {
                for k in 0..3 {
                    normals[i as usize][k] += n[k];
                }
            }
        }
        for n in &mut normals {
            let len = n.iter().map(|v| v * v).sum::<f32>().sqrt();
            if len <= 1e-12 {
                return Err("undefined body normal".into());
            }
            for v in n {
                *v /= len;
            }
        }
        let top = self
            .body
            .iter()
            .map(|&i| p[i][1])
            .fold(f64::NEG_INFINITY, f64::max);
        let height_cm = (top - ground) * meter_scale * 100.0;
        let scale = meter_scale / 0.1;
        let head_center_y = (height_cm / 100.0 - 0.14089 * scale) as f32;
        Ok(Mesh {
            source: p
                .iter()
                .map(|q| {
                    [
                        (q[0] * meter_scale) as f32,
                        ((q[1] - ground) * meter_scale) as f32,
                        (q[2] * meter_scale) as f32,
                    ]
                })
                .collect(),
            look,
            colors: self
                .body
                .iter()
                .map(|&i| paint(self.base[i], look))
                .collect(),
            positions,
            normals,
            triangles: self.triangles.clone(),
            shoulder_joint_span,
            nose_probe_span,
            height_cm,
            head_center_y,
            scale,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn v10_proportions_are_additive_neutral_and_probe_safe() {
        let pack = Pack::load().unwrap();
        let neutral = pack.shape(&BTreeMap::new()).unwrap();
        let zeros = BTreeMap::from(proportions::KEYS.map(|k| (k.into(), 0.)));
        assert_eq!(neutral.source, pack.shape(&zeros).unwrap().source);
        for key in proportions::KEYS {
            for sign in [-1., 1.] {
                let values = BTreeMap::from([(key.into(), sign)]);
                let full = pack.shape(&values).unwrap();
                let half = pack
                    .shape(&BTreeMap::from([(key.into(), sign * 0.5)]))
                    .unwrap();
                assert_eq!(full.scale, neutral.scale, "height changed: {key}");
                assert_eq!(
                    full.nose_probe_span, neutral.nose_probe_span,
                    "nose changed: {key}"
                );
                assert_eq!(
                    full.shoulder_joint_span, neutral.shoulder_joint_span,
                    "shoulder measurement changed: {key}"
                );
                for (base, shaped) in pack.base.iter().zip(&full.source) {
                    if base[0] == 0. {
                        assert_eq!(shaped[0], 0., "midline shifted: {key}");
                    }
                }
                let delta = full
                    .positions
                    .iter()
                    .zip(&neutral.positions)
                    .map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).abs()).sum::<f32>())
                    .fold(0f32, f32::max);
                assert!(delta > 0.006, "invisible control: {key}: {delta}");
                for ((a, b), h) in full.source.iter().zip(&neutral.source).zip(&half.source) {
                    for k in 0..3 {
                        assert!(
                            (h[k] - (a[k] + b[k]) * 0.5).abs() < 2e-6,
                            "nonadditive {key}"
                        );
                    }
                }
                let local = pack.local_positions(&values).unwrap();
                for (i, &id) in pack.body.iter().enumerate() {
                    assert!((local[id][0] - f64::from(full.positions[i][0])).abs() < 1e-7);
                    assert!((local[id][2] - f64::from(full.positions[i][2])).abs() < 1e-7);
                }
            }
        }
        for bits in 0..256 {
            let values = BTreeMap::from(std::array::from_fn::<_, 8, _>(|i| {
                (
                    proportions::KEYS[i].into(),
                    if bits & (1 << i) == 0 { -1. } else { 1. },
                )
            }));
            let mesh = pack.shape(&values).unwrap();
            assert!(mesh.source.iter().flatten().all(|n| n.is_finite()));
            assert_eq!(mesh.scale, neutral.scale);
        }
    }
    #[test]
    fn v021_all_controls_effective_isolated_and_linear() {
        let pack = Pack::load().unwrap();
        let neutral = pack.shape(&BTreeMap::new()).unwrap();
        assert_eq!(pack.morphs.len(), 37);
        for morph in &pack.morphs {
            for sign in [-1.0, 1.0] {
                let full = pack
                    .shape(&BTreeMap::from([(morph.key.into(), sign)]))
                    .unwrap();
                let half = pack
                    .shape(&BTreeMap::from([(morph.key.into(), sign * 0.5)]))
                    .unwrap();
                assert_ne!(full.positions, neutral.positions, "inactive {}", morph.key);
                assert_eq!(full.scale, neutral.scale, "rescaled body: {}", morph.key);
                assert_eq!(full.height_cm, neutral.height_cm);
                for (local, &source) in pack.body.iter().enumerate() {
                    let y = pack.base[source][1];
                    if y <= 5.8 || y >= 8.3 {
                        assert_eq!(
                            full.positions[local], neutral.positions[local],
                            "escaped face/crown mask: {}",
                            morph.key
                        );
                    }
                    for axis in 0..3 {
                        let midpoint =
                            (full.positions[local][axis] + neutral.positions[local][axis]) * 0.5;
                        assert!(
                            (half.positions[local][axis] - midpoint).abs() < 2e-7,
                            "nonlinear: {}",
                            morph.key
                        );
                    }
                }
            }
        }
        let mut legacy = BTreeMap::from([
            ("shoulder_width".into(), 0.5),
            ("nose_width".into(), -0.5),
            ("face_width".into(), 0.3),
            ("height_cm".into(), 180.0),
            ("leg_length".into(), 0.4),
        ]);
        let expected = pack.shape(&legacy).unwrap();
        for morph in &pack.morphs {
            legacy.insert(morph.key.into(), 0.0);
        }
        assert_eq!(expected.positions, pack.shape(&legacy).unwrap().positions);
    }
    #[test]
    fn v021_eye_corners_follow_anatomical_inner_outer_and_up() {
        let pack = Pack::load().unwrap();
        let center = |key: &str| {
            let morph = pack.morphs.iter().find(|m| m.key == key).unwrap();
            let mut weight = 0.0;
            let mut x = 0.0;
            let mut y = 0.0;
            for &slot in &morph.positive {
                for &(i, d) in &pack.targets[slot] {
                    let w = d[1].abs();
                    weight += w;
                    x += pack.base[i][0].abs() * w;
                    y += d[1];
                }
            }
            assert!(y > 0.0);
            x / weight
        };
        assert!(center("eye_inner") < 0.25);
        assert!(center("eye_outer") > 0.4);
    }
    #[test]
    fn v021_mixed_fifty_control_extremes_remain_valid() {
        let pack = Pack::load().unwrap();
        let mut seed = 33u64;
        for sample in 0..80 {
            let mut values = BTreeMap::new();
            for key in crate::params::V021_KEYS {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                values.insert(
                    key.to_string(),
                    if key == "height_cm" {
                        if sample % 2 == 0 {
                            145.0
                        } else {
                            192.0
                        }
                    } else if seed >> 63 == 0 {
                        -1.0
                    } else {
                        1.0
                    },
                );
            }
            let mesh = pack.shape(&values).unwrap();
            assert_eq!(mesh.positions.len(), 13380);
            assert!(mesh.positions.iter().flatten().all(|n| n.is_finite()));
            assert!(mesh.normals.iter().flatten().all(|n| n.is_finite()));
            assert!((mesh.height_cm - values["height_cm"]).abs() < 1e-10);
        }
    }
    #[test]
    fn v02_neutral_legacy_face_isolation_and_height() {
        let pack = Pack::load().unwrap();
        let neutral = pack.shape(&BTreeMap::new()).unwrap();
        let legacy = pack.evaluate(0.0, 0.0).unwrap();
        assert_eq!(neutral.positions, legacy.positions);
        assert_eq!(neutral.normals, legacy.normals);
        assert_eq!(crate::glb::export(&neutral), crate::glb::export(&legacy));
        assert_eq!(neutral.scale, 1.0);
        assert!((neutral.height_cm - 166.589).abs() < 1e-10);
        assert!((neutral.head_center_y - 1.525).abs() < 1e-6);
        for name in [
            "face_width",
            "face_shape",
            "cheeks",
            "eye_spacing",
            "jaw_width",
            "chin_depth",
            "nose_depth",
            "mouth_width",
        ] {
            for value in [-1.0, 1.0] {
                let mesh = pack
                    .shape(&BTreeMap::from([(name.to_string(), value)]))
                    .unwrap();
                assert_ne!(
                    mesh.positions, neutral.positions,
                    "inactive parameter {name}"
                );
                assert_eq!(mesh.scale, neutral.scale, "face rescaled body: {name}");
                for (local, &source) in pack.body.iter().enumerate() {
                    assert_eq!(mesh.positions[local][1], neutral.positions[local][1]);
                    if pack.base[source][1] <= 5.8 {
                        assert_eq!(
                            mesh.positions[local], neutral.positions[local],
                            "face touched body: {name}/{source}"
                        );
                    }
                }
            }
        }
        for height in [145.0, 166.589, 192.0] {
            for leg in [-1.0, 0.0, 1.0] {
                let mesh = pack
                    .shape(&BTreeMap::from([
                        ("height_cm".into(), height),
                        ("leg_length".into(), leg),
                        ("arm_length".into(), leg),
                    ]))
                    .unwrap();
                assert!((mesh.height_cm - height).abs() < 1e-10);
                let min = mesh
                    .positions
                    .iter()
                    .map(|p| p[1])
                    .fold(f32::INFINITY, f32::min);
                let max = mesh
                    .positions
                    .iter()
                    .map(|p| p[1])
                    .fold(f32::NEG_INFINITY, f32::max);
                assert_eq!(min, 0.0);
                assert!((max as f64 * 100.0 - height).abs() < 0.00002);
            }
        }
        for (name, value) in [
            ("unknown", 0.0),
            ("height_cm", 144.0),
            ("height_cm", 193.0),
            ("face_width", 1.1),
            ("cheeks", f64::NAN),
        ] {
            assert!(pack.shape(&BTreeMap::from([(name.into(), value)])).is_err());
        }
    }
    #[test]
    fn v02_mixed_extremes_have_finite_smooth_normals_and_no_drift() {
        let pack = Pack::load().unwrap();
        let names = [
            "shoulder_width",
            "nose_width",
            "face_width",
            "face_shape",
            "cheeks",
            "eye_spacing",
            "jaw_width",
            "chin_depth",
            "nose_depth",
            "mouth_width",
            "arm_length",
            "leg_length",
        ];
        let mut seed = 17u64;
        for _ in 0..100 {
            let mut values = BTreeMap::new();
            for name in names {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                values.insert(name.into(), if seed >> 63 == 0 { -1.0 } else { 1.0 });
            }
            let mesh = pack.shape(&values).unwrap();
            for n in &mesh.normals {
                assert!((n.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 1e-5);
            }
            assert_eq!(mesh.positions, pack.shape(&values).unwrap().positions);
        }
    }
    #[test]
    fn all_25_pairs_update_joints_without_cross_talk() {
        let pack = Pack::load().unwrap();
        let params = [-1., -0.5, 0., 0.5, 1.];
        let shoulders = [3.08625, 3.22025, 3.35425, 3.60325, 3.85225];
        let noses = [0.11540, 0.13340, 0.15140, 0.17040, 0.18940];
        for (i, &s) in params.iter().enumerate() {
            for (j, &n) in params.iter().enumerate() {
                let m = pack.evaluate(s, n).unwrap();
                assert!((m.shoulder_joint_span - shoulders[i]).abs() < 0.00001);
                assert!((m.nose_probe_span - noses[j]).abs() < 0.00001);
                assert_eq!(m.positions.len(), 13380);
            }
        }
        assert!(pack.evaluate(f64::NAN, 0.).is_err());
        assert!(pack.evaluate(1.01, 0.).is_err());
        let a = pack.evaluate(0., 0.).unwrap();
        for _ in 0..100 {
            pack.evaluate(1., -1.).unwrap();
        }
        assert_eq!(a.positions, pack.evaluate(0., 0.).unwrap().positions);
    }
    #[test]
    fn rejects_corrupted_and_reordered_assets_and_license() {
        let mut bytes = FILES[0].1.to_vec();
        bytes[100] ^= 1;
        let mut files = FILES.to_vec();
        files[0].1 = &bytes;
        assert!(validate(MANIFEST, &files).unwrap_err().contains("SHA-256"));
        let source = text(FILES[0].1).unwrap();
        let mut lines: Vec<_> = source.lines().collect();
        let ids: Vec<_> = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.starts_with("v "))
            .map(|(i, _)| i)
            .take(2)
            .collect();
        lines.swap(ids[0], ids[1]);
        let reordered = lines.join("\n");
        files[0].1 = reordered.as_bytes();
        assert!(validate(MANIFEST, &files).is_err());
        assert!(validate(&MANIFEST.replace("CC0-1.0", "MIT"), &FILES).is_err());
        let mut altered: Value = serde_json::from_str(MANIFEST).unwrap();
        altered["files"][0]["sha256"] = Value::String(hash(reordered.as_bytes()));
        assert!(validate(&altered.to_string(), &files).is_err());
        let parsed: Value = serde_json::from_str(MANIFEST).unwrap();
        assert_eq!(
            validate(MANIFEST, &FILES).unwrap(),
            validate(&parsed.to_string(), &FILES).unwrap()
        );
    }
}

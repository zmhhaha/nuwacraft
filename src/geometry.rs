//! Deterministic MakeHuman data evaluation; all original indices survive until display extraction.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const MANIFEST: &str = include_str!("../docs/makehuman-sources.json");
const FILES: [(&str, &[u8]); 33] = [
    ("base.obj", include_bytes!("../assets/base.obj")),
    ("default.mhskel", include_bytes!("../assets/default.mhskel")),
    (
        "default_weights.mhw",
        include_bytes!("../assets/default_weights.mhw"),
    ),
    (
        "measure-shoulder-dist-decr.target",
        include_bytes!("../assets/measure-shoulder-dist-decr.target"),
    ),
    (
        "measure-shoulder-dist-incr.target",
        include_bytes!("../assets/measure-shoulder-dist-incr.target"),
    ),
    (
        "nose-width1-decr.target",
        include_bytes!("../assets/nose-width1-decr.target"),
    ),
    (
        "nose-width1-incr.target",
        include_bytes!("../assets/nose-width1-incr.target"),
    ),
    (
        "head-scale-horiz-decr.target",
        include_bytes!("../assets/head-scale-horiz-decr.target"),
    ),
    (
        "head-scale-horiz-incr.target",
        include_bytes!("../assets/head-scale-horiz-incr.target"),
    ),
    (
        "head-fat-decr.target",
        include_bytes!("../assets/head-fat-decr.target"),
    ),
    (
        "head-fat-incr.target",
        include_bytes!("../assets/head-fat-incr.target"),
    ),
    (
        "chin-width-decr.target",
        include_bytes!("../assets/chin-width-decr.target"),
    ),
    (
        "chin-width-incr.target",
        include_bytes!("../assets/chin-width-incr.target"),
    ),
    (
        "chin-prominent-decr.target",
        include_bytes!("../assets/chin-prominent-decr.target"),
    ),
    (
        "chin-prominent-incr.target",
        include_bytes!("../assets/chin-prominent-incr.target"),
    ),
    (
        "nose-scale-depth-decr.target",
        include_bytes!("../assets/nose-scale-depth-decr.target"),
    ),
    (
        "nose-scale-depth-incr.target",
        include_bytes!("../assets/nose-scale-depth-incr.target"),
    ),
    (
        "mouth-scale-horiz-decr.target",
        include_bytes!("../assets/mouth-scale-horiz-decr.target"),
    ),
    (
        "mouth-scale-horiz-incr.target",
        include_bytes!("../assets/mouth-scale-horiz-incr.target"),
    ),
    (
        "measure-upperarm-length-decr.target",
        include_bytes!("../assets/measure-upperarm-length-decr.target"),
    ),
    (
        "measure-upperarm-length-incr.target",
        include_bytes!("../assets/measure-upperarm-length-incr.target"),
    ),
    (
        "measure-lowerarm-length-decr.target",
        include_bytes!("../assets/measure-lowerarm-length-decr.target"),
    ),
    (
        "measure-lowerarm-length-incr.target",
        include_bytes!("../assets/measure-lowerarm-length-incr.target"),
    ),
    (
        "measure-upperleg-height-decr.target",
        include_bytes!("../assets/measure-upperleg-height-decr.target"),
    ),
    (
        "measure-upperleg-height-incr.target",
        include_bytes!("../assets/measure-upperleg-height-incr.target"),
    ),
    (
        "measure-lowerleg-height-decr.target",
        include_bytes!("../assets/measure-lowerleg-height-decr.target"),
    ),
    (
        "measure-lowerleg-height-incr.target",
        include_bytes!("../assets/measure-lowerleg-height-incr.target"),
    ),
    (
        "l-eye-trans-in.target",
        include_bytes!("../assets/l-eye-trans-in.target"),
    ),
    (
        "l-eye-trans-out.target",
        include_bytes!("../assets/l-eye-trans-out.target"),
    ),
    (
        "r-eye-trans-in.target",
        include_bytes!("../assets/r-eye-trans-in.target"),
    ),
    (
        "r-eye-trans-out.target",
        include_bytes!("../assets/r-eye-trans-out.target"),
    ),
    (
        "head-oval.target",
        include_bytes!("../assets/head-oval.target"),
    ),
    (
        "head-square.target",
        include_bytes!("../assets/head-square.target"),
    ),
];
const COMMIT: &str = "a8bc2d54ff0ac92e78ff71431b1023eda42bf482";
const SOURCE_HASHES: [&str; 33] = [
    "8e761e6624b8f54536409135d1636da63b32486a90d4897f84e121d144f6fb4c",
    "99f179bce0aa850b45d4191a1d0d234c5851f881c057439470ded3bddf729a24",
    "0f3641d651ae3d00ad6b4ccee43142edb109d3bd909d27d9e4139ef1beed8625",
    "15034d390da69ce7a3e46dfee0e248d0649bf6fc0bfec575b4cacf48b7a1ba5a",
    "af7394300c91d64fb0b032377aae72e546c778d1d5c00daed88858c04ee9150b",
    "91a63986af9115fe944f2a3f1177e1eed2ebe8cdd9037a4734d95bd36231d9f4",
    "d340bc76601f9061826849d2fc9146ba6fbf7ee0604799849a417c934f53bea0",
    "cadb55b340cb94e96131860beb68b2e46204fccc7ee8f963f66cc9d22b03af0c",
    "31830f645c194c9451cb5f59cffb8e1d2a1c8fb215afb0c2ab36028b2c24570d",
    "00473b6069f9cf6c05a2f1fd0c0bae20bb4ec45e9552bb5695f1d1533f3cc119",
    "075d18cdfea9e781ae0152132bfea97ea9b901ffdece8d5e6866cb1744f10056",
    "ac081bd1652c203fc8973f20988a868a423a49f1fe6449cb974727fd46c26af1",
    "deef506bfe1883d9d4c38667332c9970785226566efbae4724fd3d60c02efcf4",
    "071afc623e6feb38afa5dde7abca83710c062bf1281e30a51fa42a6fbacfc00e",
    "d2493ca5f69aabeb8557d77a56c49cfcf2062ff90c0cad03073d87990d11448b",
    "b46c35046c9c451b7ffe77acc0573bd945d7c6acaefe43d8c21912d4ce1a6e4c",
    "6bb03c3065e048d6e9abbcfa58961bfbe1753a307be0d3de477cac6aeaf5f750",
    "07a9ef160755467a470bd0a1df035143d83ebddbc12e4612e69e93a64644405c",
    "ccfc39cca249883ebc46af6f2c96c4130df13a67ebce30a2550af17a48637770",
    "abe56f2b05ed531af994f50549730183bbc00b868ddc96aceb296ab997fbea44",
    "274fef021ec84e4f646e82aa1df39fe9cc781fc872f0159ee815a04f970248a9",
    "87287a1546234e55b7081192659a335af0ac0ff88bdebb732577352a088d87fa",
    "6a5c5d34fbc5051f75d6c3511911f7542da96b8ae9cdbcbccf346411a9bf1afb",
    "fb17a93a653d16b59c20c2e48eac01338e6025f5097484c5c55038213130aee5",
    "e532edd028160842297d4acf77ea961cb5a3016e29d6077bc35464ed6a4bd567",
    "267a461a42209dc1547fba016179646d38f9148fa177867e234b6018a404e98a",
    "b76887923140e6fbf91d3488f10faff33f9ad0269e614061592ba324e9384d7b",
    "a92495e3f6cda144b3c37cc07734ee2735934d263e8c20e4b5763b21650ce26b",
    "ca961a4637517aeb689fa351e9d36abb3c04108a2870b26220f3c8cda027bdee",
    "4c494f3503b219b07782ebf78132da81f2b5711232825cf261dcd1ca57add3d6",
    "02143e686611f18d36915ee70082234e37db3d38a791cb8e1a46c0c56c4be43c",
    "a17cd3a600588a344babe520fbd4d4edcb096db3328051fe692dfb997a1a678d",
    "001d0d135d964daf4ad99ba46a0f77c5bc2378f04e53c2b5a20242ab19cbf265",
];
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
}
#[derive(Clone, Debug)]
pub struct Mesh {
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
    if entries.len() != 33 || files.len() != 33 {
        return Err("expected 33 source assets".into());
    }
    for (slot, (name, bytes)) in files.iter().enumerate() {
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
        if entry["sha256"] != SOURCE_HASHES[slot] || hash(bytes) != SOURCE_HASHES[slot] {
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
        self.finish(p, self.ground, 0.1)
    }
    /// Evaluate an absolute subset of the v0.2 parameters; unspecified values use neutral defaults.
    pub fn shape(&self, values: &BTreeMap<String, f64>) -> Result<Mesh, String> {
        for (name, &value) in values {
            let range = if name == "height_cm" {
                145.0..=192.0
            } else {
                -1.0..=1.0
            };
            if !crate::params::KEYS.contains(&name.as_str())
                || !value.is_finite()
                || !range.contains(&value)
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
        let mut meter_scale = get("height_cm") / 100.0 / (top - ground);
        // Preserve bit-exact v0.1 baseline coordinates and GLB payload at neutral scale.
        if (meter_scale - 0.1).abs() < 1e-14 {
            meter_scale = 0.1;
        }
        self.finish(p, ground, meter_scale)
    }
    fn finish(&self, p: Vec<Point>, ground: f64, meter_scale: f64) -> Result<Mesh, String> {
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

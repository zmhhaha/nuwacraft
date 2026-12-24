//! Deterministic MakeHuman data evaluation; all original indices survive until display extraction.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

const MANIFEST: &str = include_str!("../docs/makehuman-sources.json");
const FILES: [(&str, &[u8]); 7] = [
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
];
const COMMIT: &str = "a8bc2d54ff0ac92e78ff71431b1023eda42bf482";
const SOURCE_HASHES: [&str; 7] = [
    "8e761e6624b8f54536409135d1636da63b32486a90d4897f84e121d144f6fb4c",
    "99f179bce0aa850b45d4191a1d0d234c5851f881c057439470ded3bddf729a24",
    "0f3641d651ae3d00ad6b4ccee43142edb109d3bd909d27d9e4139ef1beed8625",
    "15034d390da69ce7a3e46dfee0e248d0649bf6fc0bfec575b4cacf48b7a1ba5a",
    "af7394300c91d64fb0b032377aae72e546c778d1d5c00daed88858c04ee9150b",
    "91a63986af9115fe944f2a3f1177e1eed2ebe8cdd9037a4734d95bd36231d9f4",
    "d340bc76601f9061826849d2fc9146ba6fbf7ee0604799849a417c934f53bea0",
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
    if entries.len() != 7 || files.len() != 7 {
        return Err("expected seven source assets".into());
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
        if targets.iter().map(Vec::len).collect::<Vec<_>>() != [5920, 5568, 62, 60] {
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
                    (p[i][0] * 0.1) as f32,
                    ((p[i][1] - self.ground) * 0.1) as f32,
                    (p[i][2] * 0.1) as f32,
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
        Ok(Mesh {
            positions,
            normals,
            triangles: self.triangles.clone(),
            shoulder_joint_span,
            nose_probe_span,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

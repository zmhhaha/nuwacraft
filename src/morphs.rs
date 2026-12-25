//! Sparse, additive displacements on the pinned neutral body. One immutable
//! registry is used by the CLI, studio generator, validator and MCP protocol.
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path, sync::OnceLock};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Morph {
    version: u32,
    topology: String,
    pub id: String,
    pub label: String,
    pub description: String,
    pub group: String,
    deltas: Vec<(usize, f64, f64, f64)>,
    #[serde(skip)]
    pub fingerprint: String,
    #[serde(skip)]
    pub external: bool,
}
const LIMIT: u64 = 1024 * 1024;
const ROOT: &str = "mh-reference-13380";
pub const FACE: [&str; 6] = [
    "midface_length",
    "orbital_depth",
    "cheek_lift",
    "nose_profile",
    "lip_profile",
    "jaw_contour",
];
pub const BODY: [&str; 8] = [
    "shoulder_slope",
    "deltoids",
    "upper_arm_shape",
    "pectorals",
    "back_v",
    "core_definition",
    "quadriceps",
    "calf_shape",
];
macro_rules! bundled {
    ($($id:literal),*)=>{[$(include_bytes!(concat!("../morphs/builtin/",$id,".morph.json")).as_slice()),*]};
}
impl Morph {
    fn parse(bytes: &[u8], external: bool) -> Result<Self, String> {
        if bytes.len() as u64 > LIMIT {
            return Err("Morph exceeds 1 MiB".into());
        }
        let mut m: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if m.version != 1 || m.topology != ROOT {
            return Err("Expected morph v1 for mh-reference-13380".into());
        }
        let valid_text = |s: &str, max| {
            !s.trim().is_empty()
                && s.chars().count() <= max
                && !s
                    .chars()
                    .any(|c| c.is_control() || matches!(c, '<' | '>' | '&' | '"' | '\''))
        };
        if !(1..=48).contains(&m.id.len())
            || !m.id.as_bytes()[0].is_ascii_lowercase()
            || !m
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            || matches!(m.id.as_str(), "constructor" | "prototype")
            || crate::params::KEYS.contains(&m.id.as_str())
            || !valid_text(&m.label, 32)
            || !valid_text(&m.description, 200)
            || !matches!(m.group.as_str(), "face" | "body")
        {
            return Err("Invalid morph ID, label, description or group".into());
        }
        if m.deltas.is_empty() || m.deltas.len() > 13380 {
            return Err("Invalid displacement count".into());
        }
        let mut previous = None;
        for &(id, x, y, z) in &m.deltas {
            let length = x * x + y * y + z * z;
            if previous.is_some_and(|last| last >= id)
                || id >= 13380
                || !length.is_finite()
                || length <= 0.
                || length > 225.
            {
                return Err(format!(
                    "Invalid or unordered displacement at vertex {id} (maximum 15 mm)"
                ));
            }
            previous = Some(id);
        }
        m.external = external;
        m.fingerprint = format!("{:x}", Sha256::digest(bytes));
        Ok(m)
    }
    pub fn parameter(&self) -> Value {
        let framing = if self.group == "body" { "body" } else { "head" };
        json!({"name":self.id,"label":self.label,"description":self.description,"min":-1.,"max":1.,"type":"number","default":0.,"step":0.01,"unit":"unitless","group":self.group,"region":framing,"framing":framing,"morph":{"sha256":self.fingerprint,"vertices":self.deltas.len(),"external":self.external}})
    }
}

fn read_library(path: Option<&Path>) -> Result<Vec<Morph>, String> {
    let mut lib = vec![];
    let bytes = bundled!(
        "midface_length",
        "orbital_depth",
        "cheek_lift",
        "nose_profile",
        "lip_profile",
        "jaw_contour",
        "shoulder_slope",
        "deltoids",
        "upper_arm_shape",
        "pectorals",
        "back_v",
        "core_definition",
        "quadriceps",
        "calf_shape"
    );
    for (bytes, id) in bytes.into_iter().zip(FACE.into_iter().chain(BODY)) {
        let m = Morph::parse(bytes, false).map_err(|e| format!("Bundled {id}: {e}"))?;
        if m.id != id || (m.group == "face") != FACE.contains(&id) {
            return Err(format!("Malformed bundled morph {id}"));
        }
        lib.push(m);
    }
    let Some(dir) = path else { return Ok(lib) };
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(lib),
        Err(e) => return Err(e.to_string()),
    };
    let mut paths = vec![];
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        if !entry.file_name().to_string_lossy().ends_with(".morph.json") {
            continue;
        }
        if !entry.file_type().map_err(|e| e.to_string())?.is_file() || paths.len() >= 64 {
            return Err("Expected up to 64 regular .morph.json files".into());
        }
        paths.push(entry.path());
    }
    paths.sort();
    for path in paths {
        use std::io::Read;
        let mut bytes = Vec::new();
        fs::File::open(&path)
            .and_then(|file| file.take(LIMIT + 1).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        let m = Morph::parse(&bytes, true).map_err(|e| format!("{}: {e}", path.display()))?;
        if lib.iter().any(|other| other.id == m.id) {
            return Err(format!("Duplicate morph {}", m.id));
        }
        lib.push(m);
    }
    lib[FACE.len() + BODY.len()..].sort_by(|a, b| a.id.cmp(&b.id));
    Ok(lib)
}
static LIB: OnceLock<Vec<Morph>> = OnceLock::new();
pub fn initialize(dir: &Path) -> Result<(), String> {
    LIB.set(read_library(Some(dir))?)
        .map_err(|_| "Morph library already initialized".into())
}
pub fn library() -> &'static [Morph] {
    LIB.get_or_init(|| read_library(None).expect("validated embedded morphs"))
}
pub fn extensions() -> impl Iterator<Item = &'static Morph> {
    library().iter().filter(|m| m.external)
}
pub fn apply(points: &mut [[f64; 3]], values: &BTreeMap<String, f64>) {
    for m in library() {
        let weight = values.get(&m.id).copied().unwrap_or(0.);
        if weight == 0. {
            continue;
        }
        // Source OBJ units are decimetres. Apply before the height solve.
        let factor = weight * 0.01;
        for &(i, x, y, z) in &m.deltas {
            for (v, d) in points[i].iter_mut().zip([x, y, z]) {
                *v += factor * d;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sparse_data_is_typed_and_bounded() {
        let ok = json!({"version":1,"topology":ROOT,"id":"example","label":"example","description":"example","group":"face","deltas":[[1,0,0,2]]});
        assert!(Morph::parse(ok.to_string().as_bytes(), true).is_ok());
        for (k, v) in [
            ("id", json!("nose_width")),
            ("id", json!("a.*")),
            ("label", json!("</script>")),
            ("topology", json!("other")),
            ("deltas", json!([[13380, 1, 0, 0]])),
            ("deltas", json!([[3, 0, 0, 0]])),
            ("deltas", json!([[7, 1, 0, 0], [7, 2, 0, 0]])),
            ("deltas", json!([[5, 15, 15, 0]])),
        ] {
            let mut bad = ok.clone();
            bad[k] = v;
            assert!(Morph::parse(bad.to_string().as_bytes(), true).is_err());
        }
    }
}

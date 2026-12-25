//! A session owns editable inputs only. Every output is evaluated from the pinned base.
use crate::tools;
#[path = "design.rs"]
mod design;
use nuwacraft::{
    geometry::{Mesh, Pack},
    glb, params, render,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const PACK: &str = "mh-reference";
const LEGACY_DIGEST: &str = "bca0ce43e537e9dc6d50eceb8cbb16ba69fb796065293adfb99dbe8276fb46d5";
const V023_DIGEST: &str = "cc06e51f227b2d5dd06f66806dcbf3314bfd49536348849e3c3f3b4b80124a02";
const V022_DIGEST: &str = "cc06e51f227b2d5dd06f66806dcbf3314bfd49536348849e3c3f3b4b80124a02";
const V021_DIGEST: &str = "cc06e51f227b2d5dd06f66806dcbf3314bfd49536348849e3c3f3b4b80124a02";
const V02_DIGEST: &str = "5ebc57cabe3fbade4a6fdfa581b3b55dab287ce51ebe4e208a1d414f2c1fb797";
type Values = BTreeMap<String, f64>;
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct AssetRef {
    id: String,
    digest: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    morphs: BTreeMap<String, String>,
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Card {
    schema_version: u32,
    evaluator_version: String,
    asset_pack: AssetRef,
    name: String,
    #[serde(deserialize_with = "deserialize_values")]
    values: Values,
    locked: Vec<String>,
}

fn deserialize_values<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Values, D::Error> {
    struct UniqueValues;
    impl<'de> serde::de::Visitor<'de> for UniqueValues {
        type Value = Values;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a parameter object with unique numeric fields")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Values, A::Error> {
            let mut values = Values::new();
            while let Some((key, value)) = map.next_entry::<String, f64>()? {
                if values.insert(key.clone(), value).is_some() {
                    return Err(serde::de::Error::custom(format!(
                        "Duplicate parameter: {key}"
                    )));
                }
            }
            Ok(values)
        }
    }
    deserializer.deserialize_map(UniqueValues)
}
impl Card {
    fn new(pack: &Pack, name: &str, args: &Value) -> Result<Self, Value> {
        let mut values = params::defaults();
        values.extend(overrides(args)?);
        Ok(Self {
            schema_version: 9,
            evaluator_version: "2.0.0".into(),
            asset_pack: AssetRef {
                id: PACK.into(),
                digest: pack.digest.clone(),
                morphs: BTreeMap::new(),
            },
            name: name.into(),
            values,
            locked: Vec::new(),
        })
    }
    // Persist only the extension files a card actually depends on.
    fn portable(&self) -> Self {
        let mut saved = self.clone();
        saved.asset_pack.morphs.clear();
        for m in nuwacraft::morphs::extensions() {
            if self.values[&m.id] != 0. || self.locked.contains(&m.id) {
                saved
                    .asset_pack
                    .morphs
                    .insert(m.id.clone(), m.fingerprint.clone());
            } else {
                saved.values.remove(&m.id);
            }
        }
        saved
    }
    fn validate(&self, pack: &Pack) -> Result<(), Value> {
        if self.schema_version != 9 || self.evaluator_version != "2.0.0" {
            return Err(error(
                "unsupported_card_version",
                "Expected schema 9 and evaluator 2.0.0",
            ));
        }
        if self.asset_pack.id != PACK || self.asset_pack.digest != pack.digest {
            return Err(
                json!({"code":"asset_mismatch","message":"Load a card for the installed asset pack.","required":self.asset_pack,"installed_digest":pack.digest}),
            );
        }
        if self.name.trim().is_empty()
            || self.name.chars().count() > 80
            || self
                .locked
                .iter()
                .enumerate()
                .any(|(i, k)| !params::keys().contains(&k.as_str()) || self.locked[..i].contains(k))
        {
            return Err(error(
                "invalid_card",
                "Check the name and locked parameter names",
            ));
        }
        validate_values(&self.values, params::keys())?;
        Ok(())
    }
    /// Only exact released legacy formats and asset fingerprints may migrate.
    /// The caller owns this deserialized copy; the source file is never rewritten.
    fn migrate(&mut self, pack: &Pack) -> Result<bool, Value> {
        if self.schema_version == 9 {
            let deps = &self.asset_pack.morphs;
            for (id, hash) in deps {
                if !nuwacraft::morphs::extensions().any(|m| m.id == *id && m.fingerprint == *hash) {
                    return Err(error(
                        "asset_mismatch",
                        format!("Missing or changed Morph: {id}"),
                    ));
                }
            }
            for m in nuwacraft::morphs::extensions() {
                if self.values.contains_key(&m.id) != deps.contains_key(&m.id)
                    || self.locked.contains(&m.id) && !deps.contains_key(&m.id)
                {
                    return Err(error(
                        "invalid_card",
                        "Morph weights and asset fingerprints do not match",
                    ));
                }
                self.values.entry(m.id.clone()).or_insert(0.);
            }
            return Ok(false);
        }
        if !self.asset_pack.morphs.is_empty() {
            return Err(error("invalid_card", "Unexpected extension metadata"));
        }
        let (keys, evaluator, digest): (&[&str], &str, &str) = match self.schema_version {
            1 => (&["shoulder_width", "nose_width"], "0.1", LEGACY_DIGEST),
            2 => (&params::V02_KEYS, "0.2", V02_DIGEST),
            3 => (&params::V021_KEYS, "0.2.1", V021_DIGEST),
            4 => (&params::V022_KEYS, "0.2.2", V022_DIGEST),
            5 => (&params::V023_KEYS, "0.2.3", V023_DIGEST),
            6 => (&params::V05_KEYS, "0.5.0", V023_DIGEST),
            7 => (&params::V10_KEYS, "1.0.0", V023_DIGEST),
            8 => (&params::KEYS, "1.2.0", V023_DIGEST),
            _ => return Ok(false),
        };
        if self.evaluator_version != evaluator {
            return Err(error(
                "unsupported_card_version",
                format!(
                    "Schema {} requires evaluator {evaluator}",
                    self.schema_version
                ),
            ));
        }
        if self.asset_pack.id != PACK || self.asset_pack.digest != digest {
            return Err(error(
                "asset_mismatch",
                format!("Only the authentic v{evaluator} asset fingerprint can migrate"),
            ));
        }
        validate_values(&self.values, keys)?;
        if self.schema_version < 7
            && (self.values.get("pose").is_some_and(|v| *v > 6.)
                || self.values.get("hair_style").is_some_and(|v| *v > 3.))
        {
            return Err(error(
                "invalid_card",
                "Value outside the source schema range",
            ));
        }
        if self
            .locked
            .iter()
            .enumerate()
            .any(|(i, k)| !keys.contains(&k.as_str()) || self.locked[..i].contains(k))
        {
            return Err(error("invalid_card", "Invalid legacy parameter locks"));
        }
        let mut values = params::defaults();
        values.extend(self.values.clone());
        self.values = values;
        self.schema_version = 9;
        self.evaluator_version = "2.0.0".into();
        self.asset_pack.digest = pack.digest.clone();
        Ok(true)
    }
    fn mesh(&self, pack: &Pack) -> Result<Mesh, Value> {
        pack.shape(&self.values)
            .map_err(|e| error("invalid_geometry", e))
    }
}

fn validate_values(values: &Values, keys: &[&str]) -> Result<(), Value> {
    if values.len() != keys.len() || keys.iter().any(|k| !values.contains_key(*k)) {
        return Err(error(
            "invalid_card",
            "Card must contain exactly the full parameter set for its schema",
        ));
    }
    for (key, value) in values {
        let (min, max) = params::range(key);
        if !value.is_finite()
            || *value < min
            || *value > max
            || (params::is_discrete(key) && value.fract() != 0.)
        {
            return Err(error(
                "invalid_card",
                format!("Parameter {key} is outside its permitted range"),
            ));
        }
    }
    Ok(())
}

fn overrides(args: &Value) -> Result<Values, Value> {
    let mut values = if let Some(id) = args["preset"].as_str() {
        params::preset(id).ok_or_else(|| error("invalid_argument", "Unknown preset"))?
    } else {
        BTreeMap::new()
    };
    if let Some(traits) = args.get("traits") {
        values
            .extend(nuwacraft::traits::resolve(traits).map_err(|e| error("invalid_argument", e))?);
    }
    if let Some(fields) = args["values"].as_object() {
        for (key, value) in fields {
            values.insert(
                key.clone(),
                value
                    .as_f64()
                    .ok_or_else(|| error("invalid_argument", "Parameter must be numeric"))?,
            );
        }
    }
    Ok(values)
}

fn parameter_catalog(group: Option<&str>) -> Value {
    let mut catalog = params::catalog();
    if let Some(group) = group {
        catalog["parameters"]
            .as_array_mut()
            .expect("parameter catalog array")
            .retain(|parameter| parameter["group"].as_str() == Some(group));
    }
    catalog
}

struct Character {
    card: Card,
    revision: u64,
    measurements: Value,
}
impl Character {
    fn info(&self, id: &str) -> Value {
        json!({"character_id":id,"revision":self.revision,"pack_id":PACK,"asset_pack":self.card.asset_pack,"name":self.card.name,
 "values":self.card.values,"locked":self.card.locked,"measurements":self.measurements})
    }
    fn edit(&mut self, pack: &Pack, id: &str, args: &Value) -> Result<Value, Value> {
        let mut next = self.card.clone();
        if let Some(locked) = args["locked"].as_array() {
            next.locked = params::keys()
                .iter()
                .filter(|k| locked.iter().any(|v| v.as_str() == Some(**k)))
                .map(|k| k.to_string())
                .collect();
        }
        let mut changes = json!({});
        for (key, value) in overrides(args)? {
            let previous = self.card.values[&key];
            // Presets may repeat a locked value unchanged. An explicit write to a
            // locked field retains the v0.1 rejection rule, even if it is a no-op.
            if previous != value || args["values"].get(&key).is_some() {
                if self
                    .card
                    .locked
                    .iter()
                    .chain(&next.locked)
                    .any(|k| k == &key)
                {
                    return Err(
                        json!({"code":"parameter_locked","field":key,"message":"Unlock this parameter in a separate edit first."}),
                    );
                }
                if previous != value {
                    changes[&key] = json!({"from":previous,"to":value});
                    next.values.insert(key, value);
                }
            }
        }
        next.validate(pack)?;
        if next != self.card {
            let mesh = next.mesh(pack)?;
            self.measurements = measurements(&mesh);
            self.card = next;
            self.revision += 1;
        }
        let mut out = self.info(id);
        out["changes"] = changes;
        Ok(out)
    }
}

/// Load a portable card using the same strict migration and locks as the MCP service.
pub fn cli_card(path: &Path, pack: &Pack) -> Result<(Values, Vec<String>), String> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    if file.metadata().map_err(|e| e.to_string())?.len() > 65536 {
        return Err("Card exceeds 64 KiB".into());
    }
    let mut card: Card = serde_json::from_reader(file).map_err(|e| e.to_string())?;
    card.migrate(pack)
        .and_then(|_| card.validate(pack))
        .map_err(|e| e.to_string())?;
    Ok((card.values, card.locked))
}

pub fn measurements(m: &Mesh) -> Value {
    let round = |x: f64| (x * 1e10).round() / 1e10;
    json!({"unit":"source_obj","shoulder_joint_span":round(m.shoulder_joint_span),"nose_probe_span":round(m.nose_probe_span),"height_cm":round(m.height_cm)})
}
pub fn error(code: &str, message: impl ToString) -> Value {
    json!({"code":code,"message":message.to_string()})
}
fn io_error(e: std::io::Error) -> Value {
    error("storage_error", e)
}
fn new_id() -> String {
    format!(
        "{:x}-{:x}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    )
}
fn file_uri(path: &Path) -> Result<String, Value> {
    let p = path
        .to_str()
        .ok_or_else(|| error("storage_error", "Use a UTF-8 data directory"))?;
    let p = if cfg!(windows) {
        p.strip_prefix(r"\\?\").unwrap_or(p).replace('\\', "/")
    } else {
        p.to_owned()
    };
    let mut uri = if p.starts_with("//") {
        "file:".to_owned()
    } else if p.starts_with('/') {
        "file://".to_owned()
    } else {
        "file:///".to_owned()
    };
    for b in p.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/:".contains(&b) {
            uri.push(b as char)
        } else {
            uri.push_str(&format!("%{b:02X}"))
        }
    }
    Ok(uri)
}

pub struct Session {
    pub pack: Pack,
    root: PathBuf,
    actors: HashMap<String, Character>,
}
impl Session {
    pub fn new(pack: Pack, root: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        Ok(Self {
            pack,
            root: root.canonicalize().map_err(|e| e.to_string())?,
            actors: HashMap::new(),
        })
    }
    fn dir(&self, kind: &str) -> Result<PathBuf, Value> {
        let dir = self.root.join(kind);
        fs::create_dir_all(&dir).map_err(io_error)?;
        if dir.canonicalize().map_err(io_error)? != dir {
            return Err(error(
                "storage_error",
                "Use a regular subdirectory inside the data directory",
            ));
        }
        Ok(dir)
    }
    fn save(&self, folder: &str, ext: &str, data: &[u8]) -> Result<(String, String), Value> {
        let dir = self.dir(folder)?;
        let id = new_id();
        let path = dir.join(format!("{id}.{ext}"));
        let uri = file_uri(&path)?;
        let tmp = dir.join(format!(".{id}.tmp"));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(io_error)?;
        let written = file.write_all(data).and_then(|_| file.sync_all());
        drop(file);
        // Publish only a complete file, without replacing a preexisting destination.
        let result = written.and_then(|_| fs::hard_link(&tmp, &path));
        let _ = fs::remove_file(&tmp);
        result.map_err(io_error)?;
        Ok((id, uri))
    }
    fn load(&self, id: &str) -> Result<Card, Value> {
        if id.is_empty()
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(error(
                "invalid_card_id",
                "Use the card_id returned by save_character",
            ));
        }
        let path = self.dir("cards")?.join(format!("{id}.json"));
        if !path.symlink_metadata().map_err(io_error)?.is_file()
            || path.canonicalize().map_err(io_error)? != path
        {
            return Err(error(
                "invalid_card_id",
                "Only regular local card files are supported",
            ));
        }
        let mut buf = Vec::new();
        fs::File::open(path)
            .map_err(io_error)?
            .take(65537)
            .read_to_end(&mut buf)
            .map_err(io_error)?;
        if buf.len() > 65536 {
            return Err(error("invalid_card", "Card exceeds 64 KiB"));
        }
        serde_json::from_slice(&buf).map_err(|e| error("invalid_card", e))
    }
    pub fn call(&mut self, name: &str, a: &Value) -> Result<(Value, Option<Vec<u8>>), Value> {
        tools::validate(name, a).map_err(|e| error("invalid_argument", e))?;
        if a.get("pack_id").is_some_and(|v| v != PACK) {
            return Err(error("unknown_pack", "Use mh-reference"));
        }
        if name == "search_parameters" {
            return Ok((design::search(a), None));
        }
        if name == "list_parameters" {
            let mut catalog = parameter_catalog(a["group"].as_str());
            let mode = a["preset_mode"]
                .as_str()
                .unwrap_or(if a.get("group").is_some() {
                    "names"
                } else {
                    "full"
                });
            if mode == "none" {
                catalog["presets"] = json!([]);
            }
            if mode == "names" {
                for p in catalog["presets"].as_array_mut().unwrap() {
                    p.as_object_mut().unwrap().remove("values");
                }
            }
            catalog["pack_id"] = json!(PACK);
            catalog["digest"] = json!(self.pack.digest);
            catalog["frames"] = json!(["body", "head", "clay"]);
            catalog["views"] = json!(["front", "three_quarter", "side", "back"]);
            return Ok((catalog, None));
        }
        if name == "create_character" || name == "load_character" {
            let mut card = if name == "create_character" {
                Card::new(&self.pack, a["name"].as_str().unwrap(), a)?
            } else {
                self.load(a["card_id"].as_str().unwrap())?
            };
            let source_schema = card.schema_version;
            let source_evaluator = card.evaluator_version.clone();
            let migrated = if name == "load_character" {
                card.migrate(&self.pack)?
            } else {
                false
            };
            card.validate(&self.pack)?;
            let mesh = card.mesh(&self.pack)?;
            let actor = Character {
                card,
                revision: 1,
                measurements: measurements(&mesh),
            };
            let id = format!("c{}-{}", new_id(), self.actors.len() + 1);
            let mut out = actor.info(&id);
            if migrated {
                out["migration"] = json!({"from_schema_version":source_schema,"from_evaluator_version":source_evaluator,"to_schema_version":9,"to_evaluator_version":"2.0.0","source_card_unchanged":true,"message":format!("Loaded an authentic v{source_evaluator} card into v2.0.0 with defaults for new parameters. Save to create a new schema 9 card; the original is unchanged.")});
            }
            self.actors.insert(id, actor);
            return Ok((out, None));
        }
        if matches!(
            name,
            "generate_variants"
                | "compare_characters"
                | "blend_characters"
                | "measure_character"
                | "evaluate_character"
                | "solve_pose"
        ) {
            return self.design(name, a);
        }
        let id = a["character_id"].as_str().unwrap_or_default();
        let actor = self.actors.get_mut(id).ok_or_else(|| {
            error(
                "unknown_character",
                "Create or load a character in this session",
            )
        })?;
        if let Some(rev) = a.get("if_revision").or_else(|| a.get("revision")) {
            if rev.as_f64() != Some(actor.revision as f64) {
                return Err(
                    json!({"code":"revision_conflict","message":"Read the current state before retrying.","current_revision":actor.revision}),
                );
            }
        }
        let mut out = json!({"character_id":id,"revision":actor.revision});
        let mut image = None;
        match name {
            "get_character" => out = actor.info(id),
            "edit_character" => out = actor.edit(&self.pack, id, a)?,
            "preview_character" => {
                let framing = a["framing"].as_str().unwrap();
                let mesh = actor.card.mesh(&self.pack)?;
                image = Some(render::png(&mesh, framing).map_err(|e| error("preview_error", e))?);
                out["measurements"] = actor.measurements.clone();
                out["framing"] = json!(framing);
                out["camera_id"] = json!(format!("ortho-{framing}-v1"));
            }
            "save_character" => {
                let bytes = serde_json::to_vec_pretty(&actor.card.portable())
                    .map_err(|e| error("invalid_card", e))?;
                let (card_id, uri) = self.save("cards", "json", &bytes)?;
                out["card_id"] = json!(card_id);
                out["uri"] = json!(uri);
            }
            "export_character" => {
                let mesh = actor.card.mesh(&self.pack)?;
                let bytes = if let Some(items) = a["sequence"].as_array() {
                    let poses: Vec<_> = items
                        .iter()
                        .map(|v| v.as_f64().unwrap_or_default() as u8)
                        .collect();
                    if actor.card.locked.iter().any(|k| {
                        (k == "pose" && poses.iter().any(|&p| p != mesh.look.pose))
                            || (k == "pose_amount" && mesh.look.pose_amount != 1.)
                    }) {
                        return Err(error(
                            "parameter_locked",
                            "Sequence conflicts with the locked pose or amount",
                        ));
                    }
                    glb::sequence(&mesh, &poses).map_err(|e| error("invalid_argument", e))?
                } else {
                    glb::export(&mesh)
                };
                let (_, uri) = self.save("exports", "glb", &bytes)?;
                out["uri"] = json!(uri);
                out["bytes"] = json!(bytes.len());
                out["format"] = json!("glb");
            }
            _ => return Err(error("unknown_tool", name)),
        }
        Ok((out, image))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v023_cards_presets_and_v01_migration_are_strict() {
        let pack = Pack::load().unwrap();
        let card = Card::new(
            &pack,
            "青柳",
            &json!({"preset":"willow","values":{"nose_width":0.125}}),
        )
        .unwrap();
        card.validate(&pack).unwrap();
        assert_eq!(card.values.len(), params::keys().len());
        assert_eq!(card.values["nose_width"], 0.125);
        assert_eq!(
            card.values["height_cm"],
            params::preset("willow").unwrap()["height_cm"]
        );
        let roundtrip: Card = serde_json::from_value(serde_json::to_value(&card).unwrap()).unwrap();
        assert!(roundtrip == card);
        for &key in params::keys() {
            let mut bad = card.clone();
            bad.values.remove(key);
            assert!(bad.validate(&pack).is_err());
        }
        let mut bad = card.clone();
        bad.values.insert("unknown".into(), 0.);
        assert!(bad.validate(&pack).is_err());
        for (key, value) in [
            ("height_cm", 144.99),
            ("height_cm", 192.01),
            ("face_width", 1.01),
            ("hair_style", -1.),
            ("hair_style", 5.),
            ("hair_style", 1.5),
            ("nose_depth", f64::NAN),
        ] {
            let mut bad = card.clone();
            bad.values.insert(key.into(), value);
            assert!(bad.validate(&pack).is_err());
        }
        let mut bad = card.clone();
        bad.locked = vec!["height_cm".into(), "height_cm".into()];
        assert!(bad.validate(&pack).is_err());
        let mut bad = card.clone();
        bad.name = "  ".into();
        assert!(bad.validate(&pack).is_err());
        let mut bad = card.clone();
        bad.asset_pack.digest = "incorrect".into();
        assert!(bad.validate(&pack).is_err());
        let mut bad = card.clone();
        bad.evaluator_version = "0.1".into();
        assert!(bad.validate(&pack).is_err());
        let legacy = json!({"schema_version":1,"evaluator_version":"0.1","asset_pack":{"id":PACK,"digest":LEGACY_DIGEST},"name":"旧角色","values":{"shoulder_width":0.5,"nose_width":-0.5},"locked":["nose_width"]});
        let mut migrated: Card = serde_json::from_value(legacy.clone()).unwrap();
        assert!(migrated.migrate(&pack).unwrap());
        migrated.validate(&pack).unwrap();
        assert_eq!(migrated.schema_version, 9);
        assert_eq!(migrated.evaluator_version, "2.0.0");
        assert_eq!(migrated.values["shoulder_width"], 0.5);
        assert_eq!(migrated.values["nose_width"], -0.5);
        assert_eq!(migrated.values["height_cm"], 166.589);
        assert_eq!(migrated.locked, vec!["nose_width"]);
        assert!(!migrated.migrate(&pack).unwrap());
        for (field, value) in [("digest", json!("untrusted")), ("id", json!("other"))] {
            let mut bad = legacy.clone();
            bad["asset_pack"][field] = value;
            let mut bad: Card = serde_json::from_value(bad).unwrap();
            assert!(bad.migrate(&pack).is_err());
        }
        for values in [
            json!({"shoulder_width":0.}),
            json!({"shoulder_width":0.,"nose_width":0.,"face_width":0.}),
            json!({"shoulder_width":0.,"nose_width":1.1}),
        ] {
            let mut bad = legacy.clone();
            bad["values"] = values;
            let mut bad: Card = serde_json::from_value(bad).unwrap();
            assert!(bad.migrate(&pack).is_err());
        }
        let mut bad = legacy.clone();
        bad["extra"] = json!(true);
        assert!(serde_json::from_value::<Card>(bad).is_err());
        let duplicate = serde_json::to_string(&legacy).unwrap().replace(
            "\"nose_width\":-0.5",
            "\"nose_width\":-0.5,\"nose_width\":0.5",
        );
        assert!(serde_json::from_str::<Card>(&duplicate).is_err());
    }

    #[test]
    fn v02_migration_authenticates_full_legacy_values_and_locks() {
        let pack = Pack::load().unwrap();
        let values: Values = params::defaults()
            .into_iter()
            .filter(|(key, _)| params::V02_KEYS.contains(&key.as_str()))
            .collect();
        let mut legacy = json!({"schema_version":2,"evaluator_version":"0.2","asset_pack":{"id":PACK,"digest":V02_DIGEST},"name":"v0.2 角色","values":values,"locked":["height_cm","face_width"]});
        legacy["values"]["height_cm"] = json!(179.5);
        legacy["values"]["face_width"] = json!(-0.5);
        let original = serde_json::to_vec(&legacy).unwrap();
        let mut migrated: Card = serde_json::from_slice(&original).unwrap();
        assert!(migrated.migrate(&pack).unwrap());
        migrated.validate(&pack).unwrap();
        assert_eq!(migrated.schema_version, 9);
        assert_eq!(migrated.evaluator_version, "2.0.0");
        assert_eq!(migrated.asset_pack.digest, pack.digest);
        assert_eq!(migrated.values.len(), 104);
        for &key in params::keys() {
            assert_eq!(
                migrated.values[key],
                if params::V02_KEYS.contains(&key) {
                    legacy["values"][key].as_f64().unwrap()
                } else {
                    params::defaults()[key]
                }
            );
        }
        assert_eq!(migrated.locked, vec!["height_cm", "face_width"]);
        assert_eq!(serde_json::to_vec(&legacy).unwrap(), original);
        let mut failures = Vec::new();
        for (path, value) in [
            ("evaluator_version", json!("0.2.1")),
            ("locked", json!(["eye_size"])),
            ("locked", json!(["face_width", "face_width"])),
        ] {
            let mut bad = legacy.clone();
            bad[path] = value;
            failures.push(bad);
        }
        for (key, value) in [
            ("id", json!("other")),
            ("digest", json!(LEGACY_DIGEST)),
            ("digest", json!("untrusted")),
        ] {
            let mut bad = legacy.clone();
            bad["asset_pack"][key] = value;
            failures.push(bad);
        }
        let mut bad = legacy.clone();
        bad["values"].as_object_mut().unwrap().remove("nose_width");
        failures.push(bad);
        let mut bad = legacy.clone();
        bad["values"]["eye_size"] = json!(0.);
        failures.push(bad);
        let mut bad = legacy.clone();
        bad["values"]["height_cm"] = json!(192.01);
        failures.push(bad);
        for bad in failures {
            let mut card: Card = serde_json::from_value(bad).unwrap();
            let before = serde_json::to_value(&card).unwrap();
            assert!(card.migrate(&pack).is_err());
            assert_eq!(serde_json::to_value(card).unwrap(), before);
        }
    }

    #[test]
    fn v021_migration_preserves_source_file_values_and_locks() {
        let pack = Pack::load().unwrap();
        assert_eq!(pack.digest, V021_DIGEST);
        let values: Values = params::defaults()
            .into_iter()
            .filter(|(key, _)| params::V021_KEYS.contains(&key.as_str()))
            .collect();
        let mut legacy = json!({"schema_version":3,"evaluator_version":"0.2.1","asset_pack":{"id":PACK,"digest":V021_DIGEST},"name":"原始青柳","values":values,"locked":["eye_size","height_cm"]});
        legacy["values"]["eye_size"] = json!(0.32);
        legacy["values"]["height_cm"] = json!(175.1);
        let mut failures = Vec::new();
        for (key, value) in [
            ("evaluator_version", json!("0.2.2")),
            ("locked", json!(["gaze_x"])),
            ("locked", json!(["eye_size", "eye_size"])),
        ] {
            let mut bad = legacy.clone();
            bad[key] = value;
            failures.push(bad);
        }
        for digest in [LEGACY_DIGEST, V02_DIGEST, "untrusted"] {
            let mut bad = legacy.clone();
            bad["asset_pack"]["digest"] = json!(digest);
            failures.push(bad);
        }
        let mut bad = legacy.clone();
        bad["values"].as_object_mut().unwrap().remove("ear_size");
        failures.push(bad);
        let mut bad = legacy.clone();
        bad["values"]["gaze_x"] = json!(0.);
        failures.push(bad);
        let mut bad = legacy.clone();
        bad["values"]["eye_size"] = json!(1.01);
        failures.push(bad);
        for bad in failures {
            let mut card: Card = serde_json::from_value(bad).unwrap();
            let before = serde_json::to_value(&card).unwrap();
            assert!(card.migrate(&pack).is_err());
            assert_eq!(serde_json::to_value(card).unwrap(), before);
        }
        let root = std::env::temp_dir().join(format!("nuwacraft-v021-migration-{}", new_id()));
        let mut session = Session::new(pack, root.clone()).unwrap();
        let source = session.dir("cards").unwrap().join("legacy021.json");
        let original = serde_json::to_vec_pretty(&legacy).unwrap();
        fs::write(&source, &original).unwrap();
        let (loaded, _) = session
            .call("load_character", &json!({"card_id":"legacy021"}))
            .unwrap();
        assert_eq!(loaded["migration"]["to_schema_version"], 9);
        assert_eq!(loaded["migration"]["to_evaluator_version"], "2.0.0");
        assert_eq!(loaded["migration"]["source_card_unchanged"], true);
        assert_eq!(loaded["locked"], legacy["locked"]);
        for &key in params::keys() {
            assert_eq!(
                loaded["values"][key],
                if params::V021_KEYS.contains(&key) {
                    legacy["values"][key].clone()
                } else {
                    json!(params::defaults()[key])
                }
            );
        }
        let (saved, _) = session
            .call(
                "save_character",
                &json!({"character_id":loaded["character_id"],"revision":1}),
            )
            .unwrap();
        assert_ne!(saved["card_id"], "legacy021");
        let new_card = session.load(saved["card_id"].as_str().unwrap()).unwrap();
        assert_eq!(new_card.schema_version, 9);
        assert_eq!(new_card.evaluator_version, "2.0.0");
        assert_eq!(new_card.values.len(), 104);
        assert_eq!(fs::read(source).unwrap(), original);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn v022_migration_keeps_old_appearance_and_adds_bald_defaults() {
        let pack = Pack::load().unwrap();
        let values: Values = params::preset("ember")
            .unwrap()
            .into_iter()
            .filter(|(key, _)| params::V022_KEYS.contains(&key.as_str()))
            .collect();
        let legacy = json!({"schema_version":4,"evaluator_version":"0.2.2","asset_pack":{"id":PACK,"digest":V022_DIGEST},"name":"旧丹枫","values":values,"locked":["skin_tone"]});
        let mut migrated: Card = serde_json::from_value(legacy.clone()).unwrap();
        assert!(migrated.migrate(&pack).unwrap());
        migrated.validate(&pack).unwrap();
        for key in params::V022_KEYS {
            assert_eq!(migrated.values[key], values[key]);
        }
        for key in params::STYLE_KEYS {
            assert_eq!(migrated.values[key], 0.);
        }
        assert_eq!(migrated.locked, ["skin_tone"]);
        for (key, value) in [("hair_style", json!(0)), ("skin_softness", json!(0))] {
            let mut bad = legacy.clone();
            bad["values"][key] = value;
            let mut bad: Card = serde_json::from_value(bad).unwrap();
            assert!(bad.migrate(&pack).is_err());
        }
        for (key, value) in [
            ("evaluator_version", json!("0.2.3")),
            ("locked", json!(["hair_style"])),
        ] {
            let mut bad = legacy.clone();
            bad[key] = value;
            let mut bad: Card = serde_json::from_value(bad).unwrap();
            assert!(bad.migrate(&pack).is_err());
        }
    }

    #[test]
    fn v023_migration_preserves_style_and_sets_neutral_actions() {
        let pack = Pack::load().unwrap();
        let values: Values = params::preset("willow")
            .unwrap()
            .into_iter()
            .filter(|(k, _)| params::V023_KEYS.contains(&k.as_str()))
            .collect();
        let original = json!({"schema_version":5,"evaluator_version":"0.2.3","asset_pack":{"id":PACK,"digest":V023_DIGEST},"name":"青柳旧卡","values":values,"locked":["hair_style","shoulder_width"]});
        let mut card: Card = serde_json::from_value(original.clone()).unwrap();
        assert!(card.migrate(&pack).unwrap());
        card.validate(&pack).unwrap();
        assert_eq!(card.schema_version, 9);
        assert_eq!(card.evaluator_version, "2.0.0");
        for key in params::V023_KEYS {
            assert_eq!(card.values[key], values[key]);
        }
        for key in params::ACTION_KEYS {
            assert_eq!(card.values[key], if key == "pose_amount" { 1. } else { 0. });
        }
        assert_eq!(card.locked, ["hair_style", "shoulder_width"]);
        assert_eq!(original["schema_version"], 5);
        for (field, value) in [
            ("evaluator_version", json!("2.0.0")),
            ("locked", json!(["outfit"])),
        ] {
            let mut bad = original.clone();
            bad[field] = value;
            assert!(serde_json::from_value::<Card>(bad)
                .unwrap()
                .migrate(&pack)
                .is_err());
        }
        let mut bad = original;
        bad["values"]["blink"] = json!(0.);
        assert!(serde_json::from_value::<Card>(bad)
            .unwrap()
            .migrate(&pack)
            .is_err());
    }
    #[test]
    fn v10_migration_requires_exact_source_and_neutral_sculpt() {
        let pack = Pack::load().unwrap();
        let values: Values = params::preset("willow")
            .unwrap()
            .into_iter()
            .filter(|(k, _)| params::V10_KEYS.contains(&k.as_str()))
            .collect();
        let mut source = json!({"schema_version":7,"evaluator_version":"1.0.0","asset_pack":{"id":PACK,"digest":V023_DIGEST},"name":"旧版","values":values,"locked":["pose"]});
        source["values"]["pose"] = json!(8.);
        source["values"]["hair_style"] = json!(4.);
        let mut card: Card = serde_json::from_value(source.clone()).unwrap();
        assert!(card.migrate(&pack).unwrap());
        card.validate(&pack).unwrap();
        for key in params::SCULPT_KEYS {
            assert_eq!(card.values[key], 0.);
        }
        assert_eq!(card.values["pose"], 8.);
        for (field, value) in [
            ("evaluator_version", json!("2.0.0")),
            ("locked", json!(["orbital_rim"])),
            ("locked", json!(["pose", "pose"])),
        ] {
            let mut bad = source.clone();
            bad[field] = value;
            assert!(serde_json::from_value::<Card>(bad)
                .unwrap()
                .migrate(&pack)
                .is_err());
        }
        source["values"]["orbital_rim"] = json!(0.);
        assert!(serde_json::from_value::<Card>(source)
            .unwrap()
            .migrate(&pack)
            .is_err());
    }
    #[test]
    fn catalog_group_filters_only_parameters() {
        let full = parameter_catalog(None);
        assert_eq!(full["parameters"].as_array().unwrap().len(), 104);
        let mut total = 0;
        for group in [
            "face",
            "eyes",
            "brow",
            "nose",
            "mouth",
            "body",
            "look",
            "skin",
            "hair",
            "expression",
            "pose",
            "wardrobe",
        ] {
            let mut expected = full.clone();
            expected["parameters"]
                .as_array_mut()
                .unwrap()
                .retain(|p| p["group"] == group);
            let filtered = parameter_catalog(Some(group));
            assert_eq!(filtered, expected);
            let count = filtered["parameters"].as_array().unwrap().len();
            assert!(count > 0);
            if group == "body" {
                assert_eq!(count, 20);
            }
            total += count;
        }
        assert_eq!(total, 104);
        assert_eq!(parameter_catalog(None), params::catalog());
    }

    #[test]
    fn presets_overrides_locks_and_revisions_remain_atomic() {
        let pack = Pack::load().unwrap();
        let card = Card::new(
            &pack,
            "测试",
            &json!({"values":{"height_cm":180.,"arm_length":0.4,"hair_style":1.,"hair_volume":0.28,"hair_color":-0.6}}),
        )
        .unwrap();
        let mut actor = Character {
            measurements: measurements(&card.mesh(&pack).unwrap()),
            card,
            revision: 1,
        };
        let locked = actor
            .edit(&pack, "c1", &json!({"values":{},"locked":["nose_width"]}))
            .unwrap();
        assert_eq!(locked["revision"], 2);
        let before = actor.info("c1");
        assert!(actor
            .edit(
                &pack,
                "c1",
                &json!({"values":{"shoulder_width":0.5,"nose_width":0.2},"locked":[]})
            )
            .is_err());
        assert_eq!(before, actor.info("c1"));
        assert!(actor
            .edit(&pack, "c1", &json!({"values":{},"preset":"stone_face"}))
            .is_err());
        assert_eq!(before, actor.info("c1"));
        actor
            .edit(&pack, "c1", &json!({"values":{},"locked":[]}))
            .unwrap();
        let edited = actor
            .edit(
                &pack,
                "c1",
                &json!({"preset":"stone_face","values":{"nose_width":-0.25}}),
            )
            .unwrap();
        assert_eq!(edited["revision"], 4);
        assert_eq!(edited["values"]["height_cm"], 180.);
        assert_eq!(edited["values"]["arm_length"], 0.4);
        assert_eq!(edited["values"]["hair_style"], 1.);
        assert_eq!(edited["values"]["hair_volume"], 0.28);
        assert_eq!(edited["values"]["hair_color"], -0.6);
        assert_eq!(
            edited["values"]["skin_softness"],
            params::preset("stone_face").unwrap()["skin_softness"]
        );
        assert_eq!(edited["values"]["nose_width"], -0.25);
        assert_eq!(
            edited["values"]["jaw_width"],
            params::preset("stone_face").unwrap()["jaw_width"]
        );
        assert!(edited["measurements"]["height_cm"].as_f64().is_some());
        let noop = actor.edit(&pack, "c1", &json!({"values":{}})).unwrap();
        assert_eq!(noop["revision"], 4);
        actor
            .edit(&pack, "c1", &json!({"values":{},"locked":["height_cm"]}))
            .unwrap();
        let before = actor.info("c1");
        assert!(actor
            .edit(&pack, "c1", &json!({"values":{"height_cm":180.}}))
            .is_err());
        assert_eq!(before, actor.info("c1"));
    }
}

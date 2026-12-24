//! A session owns editable inputs only. Every output is evaluated from the pinned base.
use crate::tools;
use nuwacraft::{
    geometry::{Mesh, Pack},
    glb, render,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const PACK: &str = "mh-reference";
const PARAMETERS: [&str; 2] = ["shoulder_width", "nose_width"];

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Values {
    shoulder_width: f64,
    nose_width: f64,
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct AssetRef {
    id: String,
    digest: String,
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Card {
    schema_version: u32,
    evaluator_version: String,
    asset_pack: AssetRef,
    name: String,
    values: Values,
    locked: Vec<String>,
}
impl Card {
    fn new(pack: &Pack, name: &str, values: &Value) -> Self {
        Self {
            schema_version: 1,
            evaluator_version: "0.1".into(),
            asset_pack: AssetRef {
                id: PACK.into(),
                digest: pack.digest.clone(),
            },
            name: name.into(),
            values: Values {
                shoulder_width: values["shoulder_width"].as_f64().unwrap_or(0.),
                nose_width: values["nose_width"].as_f64().unwrap_or(0.),
            },
            locked: Vec::new(),
        }
    }
    fn validate(&self, pack: &Pack) -> Result<(), Value> {
        if self.schema_version != 1 || self.evaluator_version != "0.1" {
            return Err(error(
                "unsupported_card_version",
                "Expected schema 1 and evaluator 0.1",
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
                .any(|(i, k)| !PARAMETERS.contains(&k.as_str()) || self.locked[..i].contains(k))
        {
            return Err(error(
                "invalid_card",
                "Check the name and locked parameter names",
            ));
        }
        Ok(())
    }
    fn mesh(&self, pack: &Pack) -> Result<Mesh, Value> {
        pack.evaluate(self.values.shoulder_width, self.values.nose_width)
            .map_err(|e| error("invalid_geometry", e))
    }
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
            next.locked = PARAMETERS
                .iter()
                .filter(|k| locked.iter().any(|v| v.as_str() == Some(**k)))
                .map(|k| k.to_string())
                .collect();
        }
        let mut changes = json!({});
        for key in PARAMETERS {
            if let Some(value) = args["values"][key].as_f64() {
                if self
                    .card
                    .locked
                    .iter()
                    .chain(&next.locked)
                    .any(|k| k == key)
                {
                    return Err(
                        json!({"code":"parameter_locked","field":key,"message":"Unlock this parameter in a separate edit first."}),
                    );
                }
                let slot = if key == "shoulder_width" {
                    &mut next.values.shoulder_width
                } else {
                    &mut next.values.nose_width
                };
                if *slot != value {
                    changes[key] = json!({"from":*slot,"to":value});
                    *slot = value;
                }
            }
        }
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

pub fn measurements(m: &Mesh) -> Value {
    let round = |x: f64| (x * 1e10).round() / 1e10;
    json!({"unit":"source_obj","shoulder_joint_span":round(m.shoulder_joint_span),"nose_probe_span":round(m.nose_probe_span)})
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
        if name == "list_parameters" {
            return Ok((
                json!({"pack_id":PACK,"digest":self.pack.digest,"frames":["body","head"],
                "views":["front","three_quarter","side","back"],"parameters":[
                {"name":"shoulder_width","min":-1,"max":1,"default":0,"unit":"unitless","region":"shoulders","framing":"body"},
                {"name":"nose_width","min":-1,"max":1,"default":0,"unit":"unitless","region":"nose","framing":"head"}
                ]}),
                None,
            ));
        }
        if name == "create_character" || name == "load_character" {
            let card = if name == "create_character" {
                Card::new(&self.pack, a["name"].as_str().unwrap(), &a["values"])
            } else {
                self.load(a["card_id"].as_str().unwrap())?
            };
            card.validate(&self.pack)?;
            let mesh = card.mesh(&self.pack)?;
            let actor = Character {
                card,
                revision: 1,
                measurements: measurements(&mesh),
            };
            let id = format!("c{}-{}", new_id(), self.actors.len() + 1);
            let out = actor.info(&id);
            self.actors.insert(id, actor);
            return Ok((out, None));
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
                let bytes =
                    serde_json::to_vec_pretty(&actor.card).map_err(|e| error("invalid_card", e))?;
                let (card_id, uri) = self.save("cards", "json", &bytes)?;
                out["card_id"] = json!(card_id);
                out["uri"] = json!(uri);
            }
            "export_character" => {
                let bytes = glb::export(&actor.card.mesh(&self.pack)?);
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

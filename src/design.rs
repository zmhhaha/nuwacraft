//! Stateless design operations over the same versioned actors used for editing.
//! Build every candidate and render the complete sheet before publishing IDs.
use super::{error, measurements, parameter_catalog, Card, Character, Session, Values, PACK};
use nuwacraft::{anatomy, geometry::Mesh, params, render, traits};
use serde_json::{json, Value};

#[path = "fitting.rs"]
mod fitting;

type Reply = Result<(Value, Option<Vec<u8>>), Value>;

pub(super) fn search(args: &Value) -> Value {
    let query = args["query"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let limit = args["limit"].as_f64().unwrap_or(12.) as usize;
    let groups = parameter_catalog(args["group"].as_str());
    let mut results = Vec::new();
    for p in groups["parameters"].as_array().unwrap() {
        let name = p["name"].as_str().unwrap();
        let label = p["label"].as_str().unwrap();
        let group = p["group"].as_str().unwrap();
        let alias = match name {
            "orbital_rim" => "眉弓 眼眶 眼窝 面部精雕",
            "malar_arch" => "颧弓 颧骨 外颧 面部精雕",
            "cheek_hollow" => "颊下 颊凹 瘦脸 面部精雕",
            "jaw_angle" => "腮帮 下颌 方脸 面部精雕",
            "chin_taper" => "颏部 下巴 尖下巴 面部精雕",
            "nasal_root" => "鼻梁 山根 面部精雕",
            "waist_width" => "腰围 腰细 瘦腰",
            "hip_width" => "臀围 骨盆",
            "arm_girth" => "手臂 上臂 肌肉",
            "chest_width" => "胸围 胸肌",
            "neck_width" => "脖子",
            "arm_length" | "leg_length" => "四肢 修长",
            "gaze_x" | "gaze_y" => "眼神 目光",
            "pose_mirror" => "镜像 换边",
            "head_yaw" | "head_pitch" => "头部 朝向",
            _ => "",
        };
        let info = format!(
            "{name} {label} {group} {alias} {}",
            p["description"].as_str().unwrap_or_default()
        );
        let rank = if query.is_empty() || name == query || label == query {
            0
        } else if name.contains(&query) || label.contains(&query) {
            1
        } else if query.split_whitespace().all(|part| info.contains(part)) {
            2
        } else {
            continue;
        };
        let mut compact = json!({"name":name,"label":label,"group":group,"type":p["type"],"min":p["min"],"max":p["max"],"default":p["default"]});
        if let Some(d) = p.get("description") {
            compact["description"] = d.clone();
        }
        results.push((rank, compact));
    }
    results.sort_by_key(|r| r.0);
    let total = results.len();
    let hits: Vec<_> = results.into_iter().take(limit).map(|r| r.1).collect();
    json!({"pack_id":PACK,"total":total,"parameters":hits})
}

fn image(meshes: &[Mesh], framing: &str, angle: i32) -> Result<Vec<u8>, Value> {
    render::grid(meshes, framing, angle).map_err(|e| error("preview_error", e))
}

fn blend(first: &Card, other: &Card, scope: &str, amount: f64) -> Values {
    let mut patch = Values::new();
    // V021 contains all facial shape sliders and the original four body axes.
    // Exclude all appearance, expression and pose controls, including head direction.
    for key in params::V021_KEYS
        .into_iter()
        .chain(params::PROPORTION_KEYS)
        .chain(params::SCULPT_KEYS)
        .chain(nuwacraft::morphs::library().iter().map(|m| m.id.as_str()))
    {
        if key == "height_cm" || first.locked.iter().any(|k| k == key) {
            continue;
        }
        let body = matches!(key, "shoulder_width" | "arm_length" | "leg_length")
            || params::PROPORTION_KEYS.contains(&key)
            || nuwacraft::morphs::library()
                .iter()
                .any(|m| m.id == key && m.group == "body");
        if (body && scope == "face") || (!body && scope == "body") {
            continue;
        }
        let (a, b) = (first.values[key], other.values[key]);
        if a != b {
            patch.insert(key.into(), (1. - amount) * a + amount * b);
        }
    }
    patch
}

impl Session {
    fn checked(&self, reference: &Value) -> Result<&Character, Value> {
        let id = reference["character_id"].as_str().unwrap_or_default();
        let actor = self.actors.get(id).ok_or_else(|| {
            error(
                "unknown_character",
                "Create or load this character in the current session",
            )
        })?;
        if reference["revision"].as_f64() != Some(actor.revision as f64) {
            return Err(
                json!({"code":"revision_conflict","character_id":id,"current_revision":actor.revision,
                "message":"Read the current actor before retrying."}),
            );
        }
        Ok(actor)
    }

    fn candidate(&self, base: &Card, patch: Values) -> Result<(Character, Mesh), Value> {
        let mut card = base.clone();
        for (key, v) in patch {
            if !base.locked.contains(&key) {
                card.values.insert(key, v);
            }
        }
        card.validate(&self.pack)?;
        let mesh = card.mesh(&self.pack)?;
        Ok((
            Character {
                card,
                revision: 1,
                measurements: measurements(&mesh),
            },
            mesh,
        ))
    }

    pub(super) fn design(&mut self, name: &str, a: &Value) -> Reply {
        let actor = self.checked(a)?;
        let base = &actor.card;
        let scope = a["scope"].as_str().unwrap_or("face");
        let framing =
            a["framing"]
                .as_str()
                .unwrap_or(if scope == "face" && name == "generate_variants" {
                    "head"
                } else {
                    "body"
                });
        let angle = a["angle"].as_f64().unwrap_or(0.) as i32;
        let mut out = json!({"character_id":a["character_id"],"revision":actor.revision});
        match name {
            "compare_characters" => {
                let mut refs = vec![a];
                refs.extend(a["others"].as_array().unwrap());
                let mut labels = vec![];
                let mut meshes = vec![];
                for (i, r) in refs.into_iter().enumerate() {
                    let item = self.checked(r)?;
                    let changed = item
                        .card
                        .values
                        .iter()
                        .filter_map(|(key, v)| (base.values.get(key) != Some(v)).then_some(key))
                        .collect::<Vec<_>>();
                    labels.push(json!({"index":i+1,"character_id":r["character_id"],"revision":item.revision,"name":item.card.name,"changed_keys":changed}));
                    meshes.push(item.card.mesh(&self.pack)?);
                }
                out["items"] = json!(labels);
                out["angle"] = angle.into();
                out["framing"] = framing.into();
                Ok((out, Some(image(&meshes, framing, angle)?)))
            }
            "generate_variants" => {
                let seed = a["seed"].as_f64().unwrap_or(0.) as u32;
                let strength = a["strength"].as_f64().unwrap_or(0.8);
                let count = a["count"].as_f64().unwrap_or(9.) as usize;
                let batch = super::new_id();
                let mut pending = vec![];
                let mut meshes = vec![];
                let mut labels = vec![];
                for index in 0..count {
                    let patch = traits::variant(&base.values, scope, index, seed, strength);
                    let (candidate, mesh) = self.candidate(base, patch)?;
                    let id = format!("v{batch}-{}-{}", self.actors.len(), index + 1);
                    let changed = candidate
                        .card
                        .values
                        .iter()
                        .filter(|(key, v)| base.values.get(*key) != Some(*v))
                        .count();
                    labels.push(
                        json!({"index":index+1,"character_id":id,"revision":1,"changed":changed}),
                    );
                    pending.push((id, candidate));
                    meshes.push(mesh);
                }
                let sheet = image(&meshes, framing, angle)?;
                out["candidates"] = json!(labels);
                out["scope"] = scope.into();
                out["seed"] = seed.into();
                out["strength"] = strength.into();
                out["angle"] = angle.into();
                out["framing"] = framing.into();
                self.actors.extend(pending);
                Ok((out, Some(sheet)))
            }
            "blend_characters" => {
                let other = self.checked(&a["other"])?;
                let amount = a["amount"].as_f64().unwrap_or(0.5);
                let (child, _) = self.candidate(base, blend(base, &other.card, scope, amount))?;
                let id = format!("b{}-{}", super::new_id(), self.actors.len() + 1);
                let mut info = child.info(&id);
                info["sources"] = json!([a["character_id"], a["other"]["character_id"]]);
                info["amount"] = amount.into();
                info["scope"] = scope.into();
                self.actors.insert(id, child);
                Ok((info, None))
            }
            "measure_character" => {
                let mesh = base.mesh(&self.pack)?;
                out["measurements"] = anatomy::measure(&mesh);
                if let Some(targets) = a.get("targets_cm") {
                    fitting::dimensions(&self.pack, base, targets, &mut out)?;
                }
                Ok((out, None))
            }
            "evaluate_character" => {
                out.as_object_mut().unwrap().extend(
                    anatomy::evaluate(&base.mesh(&self.pack)?)
                        .as_object()
                        .unwrap()
                        .clone(),
                );
                Ok((out, None))
            }
            "solve_pose" => {
                let mesh = base.mesh(&self.pack)?;
                let mut preview = mesh;
                fitting::pose(&mut preview, base, &a["targets"], &mut out)?;
                Ok((out, Some(image(&[preview], "body", 0)?)))
            }
            _ => Err(error("unknown_tool", name)),
        }
    }
}

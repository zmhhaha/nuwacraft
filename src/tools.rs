//! MCP tool declarations and validation share one source of truth.
use nuwacraft::params;
use serde_json::{json, Value};

fn identifier() -> Value {
    json!({"type":"string","minLength":1,"maxLength":128})
}
fn revision() -> Value {
    json!({"type":"integer","minimum":1,"maximum":9007199254740991u64})
}
fn values() -> Value {
    let mut properties = json!({});
    for &key in params::keys() {
        let (min, max) = params::range(key);
        properties[key] = json!({"type": if params::is_discrete(key) {"integer"} else {"number"}, "minimum":min,"maximum":max});
        if let Some(description) = params::description(key) {
            properties[key]["description"] = json!(description);
        }
    }
    json!({"type":"object","properties":properties,"additionalProperties":false})
}
fn preset() -> Value {
    json!({"type":"string","enum":params::PRESETS})
}
fn object(properties: Value, required: &[&str]) -> Value {
    json!({"type":"object","properties":properties,"required":required,"additionalProperties":false})
}
fn output(parameters: bool) -> Value {
    let success = if parameters {
        json!({"type":"object","properties":{"pack_id":{"type":"string"}},"required":["pack_id"],"additionalProperties":true})
    } else {
        json!({"type":"object","properties":{"character_id":{"type":"string"},"revision":revision()},"required":["character_id","revision"],"additionalProperties":true})
    };
    json!({"type":"object","anyOf":[success,{"type":"object","properties":{"code":{"type":"string"},"message":{"type":"string"}},"required":["code","message"],"additionalProperties":true}]})
}

// Axis names are validated from the same catalogue used by the editor. Group
// identical ranges in the wire schema to avoid repeating the full catalogue.
fn wire_values() -> Value {
    let mut groups = std::collections::BTreeMap::<String, Vec<&str>>::new();
    let schema = values();
    for &key in params::keys() {
        let mut field = schema["properties"][key].clone();
        field.as_object_mut().unwrap().remove("description");
        groups.entry(field.to_string()).or_default().push(key);
    }
    let mut patterns = json!({});
    for (definition, keys) in groups {
        patterns[format!("^({})$", keys.join("|"))] = serde_json::from_str(&definition).unwrap();
    }
    json!({"type":"object","patternProperties":patterns,"additionalProperties":false,
        "description":"Absolute slider overrides. See search_parameters for names and ranges."})
}
fn actor(extra: Value, required: &[&str]) -> Value {
    let mut properties = json!({"character_id":identifier(),"revision":revision()});
    properties
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    let mut keys = vec!["character_id", "revision"];
    keys.extend_from_slice(required);
    object(properties, &keys)
}
fn group() -> Value {
    json!({"type":"string","enum":["face","eyes","brow","nose","mouth","body","look","skin","hair","expression","pose","wardrobe"]})
}
fn view() -> Value {
    json!({"type":"string","enum":["body","head"]})
}
fn angle() -> Value {
    json!({"type":"integer","enum":[0,45,90,180]})
}
fn scope() -> Value {
    json!({"type":"string","enum":["face","body","both"]})
}
fn unit() -> Value {
    json!({"type":"number","minimum":0,"maximum":1})
}
fn target() -> Value {
    let m = json!({"type":"number","minimum":-5,"maximum":5});
    object(
        json!({"joint":{"type":"string","enum":["wrist.L","wrist.R","foot.L","foot.R"]},"x":m,"y":m,"z":m}),
        &["joint", "x", "y", "z"],
    )
}
fn sizes() -> Value {
    let cm = json!({"type":"number","minimum":1,"maximum":300});
    object(
        json!({"shoulder_cm":cm,"chest_cm":cm,"waist_cm":cm,"hip_cm":cm}),
        &[],
    )
}

/// An unwrapped tools array suitable for the `tools/list` response.
pub fn list() -> &'static Value {
    static LIST: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    LIST.get_or_init(||{
    let specs=[
        ("list_parameters","Full catalogue. Filter by group for preset summaries, or use search_parameters for short results.",object(json!({"pack_id":identifier(),"group":group(),"preset_mode":{"type":"string","enum":["full","names","none"]}}),&[])),
        ("search_parameters","Compact slider lookup by Chinese label, English key or group. Returns up to 12 by default.",object(json!({"query":{"type":"string","minLength":1,"maxLength":80},"group":group(),"limit":{"type":"integer","minimum":1,"maximum":params::keys().len()}}),&[])),
        ("create_character","Create from defaults, optional preset, semantic traits, then absolute values in that priority order.",object(json!({"pack_id":identifier(),"name":{"type":"string","minLength":1,"maxLength":80},"preset":preset(),"traits":nuwacraft::traits::schema(),"values":wire_values()}),&["pack_id","name"])),
        ("get_character","Read the current character revision, parameters, locks and measurements.",object(json!({"character_id":identifier()}),&["character_id"])),
        ("edit_character","Atomic preset, traits, then values. Unlock parameters in a separate edit before changing them.",object(json!({"character_id":identifier(),"if_revision":revision(),"preset":preset(),"values":wire_values(),"traits":nuwacraft::traits::schema(),"locked":{"type":"array","items":{"type":"string","enum":params::keys()},"uniqueItems":true,"maxItems":params::keys().len()}}),&["character_id","if_revision"])),
        ("generate_variants","Create 2-9 independent editable candidates with a numbered PNG. First is an unchanged copy. Keeps locks, styling, expression, height and pose. Defaults: face, 9, seed 0, strength 0.8.",actor(json!({"scope":scope(),"count":{"type":"integer","minimum":2,"maximum":9},"seed":{"type":"integer","minimum":0,"maximum":4294967295u64},"strength":unit(),"framing":view(),"angle":angle()}),&[])),
        ("compare_characters","Numbered PNG in request order, starting with this character. Same camera, lighting and scale.",actor(json!({"others":{"type":"array","minItems":1,"maxItems":8,"items":actor(json!({}),&[])},"framing":view(),"angle":angle()}),&["others"])),
        ("blend_characters","New editable character. Blend only face/body shape toward other. Keep first character's locks, styling, height, expression and pose. Defaults: face, amount 0.5.",actor(json!({"other":actor(json!({}),&[]),"scope":scope(),"amount":unit()}),&["other"])),
        ("measure_character","Neutral mesh measurements in cm. Optional targets_cm returns proposed values and remaining errors without editing.",actor(json!({"targets_cm":sizes()}),&[])),
        ("evaluate_character","Read geometry warnings, foot contacts, framing, stability and clothing proxies for the current pose.",actor(json!({}),&[])),
        ("solve_pose","Find closest preset, mirror and progress for wrists/ankles in world metres (+Y up, +Z front, character sides). Returns a proposed patch, residual and image without editing.",actor(json!({"targets":{"type":"array","minItems":1,"maxItems":4,"items":target()}}),&["targets"])),
        ("preview_character","Four-view body/head PNG, or clay for six hairless monochrome head views with standardized pose and expression. Does not edit the actor.",object(json!({"character_id":identifier(),"revision":revision(),"framing":{"type":"string","enum":["body","head","clay"]}}),&["character_id","revision","framing"])),
        ("save_character","Save the requested current revision as a new persistent local character card.",object(json!({"character_id":identifier(),"revision":revision()}),&["character_id","revision"])),
        ("load_character","Create a new character instance from a persistent local card, starting at revision one.",object(json!({"card_id":identifier()}),&["card_id"])),
        ("export_character","Export the requested current revision as a self-contained GLB with skeleton, pose and camera metadata. Optional sequence plays 1 to 8 full poses in order, returning to rest between them.",object(json!({"character_id":identifier(),"revision":revision(),"format":{"type":"string","enum":["glb"]},"sequence":{"type":"array","minItems":1,"maxItems":8,"items":{"type":"integer","minimum":1,"maximum":8}}}),&["character_id","revision","format"])),
    ];
    Value::Array(specs.into_iter().map(|(name,description,input)|json!({"name":name,"description":description,"inputSchema":input,"outputSchema":output(matches!(name,"list_parameters"|"search_parameters"))} )).collect())
    })
}

pub fn known(name: &str) -> bool {
    list()
        .as_array()
        .unwrap()
        .iter()
        .any(|tool| tool["name"] == name)
}

pub fn validate(name: &str, args: &Value) -> Result<(), String> {
    let tools = list();
    let tool = tools
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == name)
        .ok_or_else(|| format!("unknown tool: {name}"))?;
    check(&tool["inputSchema"], args, "arguments")?;
    if name == "edit_character"
        && !["values", "traits", "locked", "preset"]
            .iter()
            .any(|k| args.get(*k).is_some())
    {
        return Err("Provide values, traits, locked or preset".into());
    }
    for field in ["traits", "targets_cm"] {
        if args[field].as_object().is_some_and(|obj| obj.is_empty()) {
            return Err(format!("arguments.{field}: provide at least one field"));
        }
    }
    Ok(())
}

fn check(schema: &Value, value: &Value, path: &str) -> Result<(), String> {
    let fail = |reason: &str| Err(format!("{path}: {reason}"));
    if let Some(options) = schema["enum"].as_array() {
        if !options.contains(value) {
            return fail("unsupported enum value");
        }
    }
    match schema["type"].as_str().unwrap_or("") {
        "object" => {
            let Some(fields) = value.as_object() else {
                return fail("expected object");
            };
            // Only raw slider maps use patternProperties. Validate using exact
            // lookup instead of accepting a user-supplied regular expression.
            if schema.get("patternProperties").is_some() {
                return check(&values(), value, path);
            }
            let properties = schema["properties"]
                .as_object()
                .ok_or_else(|| "invalid internal object schema".to_string())?;
            if let Some(required) = schema["required"].as_array() {
                for key in required {
                    let key = key.as_str().unwrap();
                    if !fields.contains_key(key) {
                        return Err(format!("{path}.{key}: required field missing"));
                    }
                }
            }
            for (key, child) in fields {
                if let Some(child_schema) = properties.get(key) {
                    check(child_schema, child, &format!("{path}.{key}"))?;
                } else if schema["additionalProperties"] == false {
                    return Err(format!("{path}.{key}: unknown field"));
                }
            }
        }
        "string" => {
            let Some(s) = value.as_str() else {
                return fail("expected string");
            };
            let len = s.chars().count() as u64;
            if schema["minLength"].as_u64().is_some_and(|n| len < n)
                || schema["maxLength"].as_u64().is_some_and(|n| len > n)
            {
                return fail("string length outside permitted range");
            }
        }
        "number" | "integer" => {
            let Some(n) = value.as_f64() else {
                return fail("expected number");
            };
            if !n.is_finite() {
                return fail("expected finite number");
            }
            if schema["type"] == "integer" && n.fract() != 0.0 {
                return fail("expected integer");
            }
            if schema["minimum"].as_f64().is_some_and(|min| n < min)
                || schema["maximum"].as_f64().is_some_and(|max| n > max)
            {
                return fail("number outside permitted range");
            }
        }
        "array" => {
            let Some(items) = value.as_array() else {
                return fail("expected array");
            };
            if schema["minItems"]
                .as_u64()
                .is_some_and(|min| (items.len() as u64) < min)
            {
                return fail("too few array items");
            }
            if schema["maxItems"]
                .as_u64()
                .is_some_and(|max| items.len() as u64 > max)
            {
                return fail("too many array items");
            }
            for (i, item) in items.iter().enumerate() {
                if schema["uniqueItems"] == true && items[..i].contains(item) {
                    return fail("array items must be unique");
                }
                check(&schema["items"], item, &format!("{path}[{i}]"))?;
            }
        }
        _ => return fail("unsupported internal schema type"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn declarations_and_valid_calls() {
        let calls = [
            ("list_parameters", json!({})),
            ("search_parameters", json!({"query":"腰围"})),
            (
                "generate_variants",
                json!({"character_id":"c1","revision":1,"angle":45}),
            ),
            (
                "compare_characters",
                json!({"character_id":"c1","revision":1,"others":[{"character_id":"c2","revision":2}]}),
            ),
            (
                "blend_characters",
                json!({"character_id":"c1","revision":1,"other":{"character_id":"c2","revision":2}}),
            ),
            (
                "measure_character",
                json!({"character_id":"c1","revision":1,"targets_cm":{"waist_cm":70}}),
            ),
            (
                "evaluate_character",
                json!({"character_id":"c1","revision":1}),
            ),
            (
                "solve_pose",
                json!({"character_id":"c1","revision":1,"targets":[{"joint":"foot.L","x":0.2,"y":0.0,"z":0.1}]}),
            ),
            (
                "create_character",
                json!({"pack_id":"mh-reference","name":"习武者","values":{"shoulder_width":0.5}}),
            ),
            ("get_character", json!({"character_id":"c1"})),
            (
                "edit_character",
                json!({"character_id":"c1","if_revision":1,"values":{},"locked":["nose_width"]}),
            ),
            (
                "preview_character",
                json!({"character_id":"c1","revision":1,"framing":"head"}),
            ),
            ("save_character", json!({"character_id":"c1","revision":1})),
            ("load_character", json!({"card_id":"card1"})),
            (
                "export_character",
                json!({"character_id":"c1","revision":1,"format":"glb"}),
            ),
        ];
        assert_eq!(list().as_array().unwrap().len(), calls.len());
        for (name, args) in calls {
            assert!(known(name));
            validate(name, &args).unwrap();
            let mut extra = args.clone();
            extra["unexpected"] = json!(true);
            assert!(validate(name, &extra).is_err());
        }
        assert!(!known("unknown"));
        assert!(validate("unknown", &json!({})).is_err());
    }
    #[test]
    fn rejects_bad_types_bounds_locks_and_required_fields() {
        for bad in [
            json!({"character_id":"c1","if_revision":0,"values":{}}),
            json!({"character_id":"c1","if_revision":1.5,"values":{}}),
            json!({"character_id":"c1","if_revision":1,"values":{"nose_width":1.01}}),
            json!({"character_id":"c1","if_revision":1,"values":{"height":0}}),
            json!({"character_id":"c1","if_revision":1,"values":{},"locked":["nose_width","nose_width"]}),
            json!({"character_id":"c1","if_revision":1,"values":{},"locked":["height"]}),
            json!({"character_id":"c1","if_revision":1,"values":{"nose_width":"0"}}),
            json!({"character_id":"c1","values":{}}),
        ] {
            assert!(validate("edit_character", &bad).is_err());
        }
        assert!(validate(
            "create_character",
            &json!({"pack_id":"p","name":"人".repeat(81)})
        )
        .is_err());
        assert!(validate(
            "create_character",
            &json!({"pack_id":"p","name":"人".repeat(80)})
        )
        .is_ok());
        assert!(validate("list_parameters", &Value::Null).is_err());
        assert!(validate(
            "preview_character",
            &json!({"character_id":"c1","revision":1,"framing":"front"})
        )
        .is_err());
        assert!(validate(
            "export_character",
            &json!({"character_id":"c1","revision":1,"format":"obj"})
        )
        .is_err());
    }

    #[test]
    fn all_v023_parameters_and_presets_share_the_declared_contract() {
        for &key in params::keys() {
            let (min, max) = params::range(key);
            let bounds = [min, max];
            for value in bounds {
                let args = json!({"character_id":"c1","if_revision":1,"values":{key:value},"locked":[key]});
                validate("edit_character", &args).unwrap();
            }
            for value in [bounds[0] - 0.001, bounds[1] + 0.001] {
                assert!(validate(
                    "edit_character",
                    &json!({"character_id":"c1","if_revision":1,"values":{key:value}})
                )
                .is_err());
            }
        }
        for value in [0., 1., 2., 3., 4.] {
            validate(
                "edit_character",
                &json!({"character_id":"c1","if_revision":1,"values":{"hair_style":value}}),
            )
            .unwrap();
        }
        for value in [-1., 0.5, 3.01] {
            assert!(validate(
                "edit_character",
                &json!({"character_id":"c1","if_revision":1,"values":{"hair_style":value}})
            )
            .is_err());
        }
        assert_eq!(values()["properties"]["hair_style"]["type"], "integer");
        for id in params::PRESETS {
            validate(
                "create_character",
                &json!({"pack_id":"mh-reference","name":"预设","preset":id}),
            )
            .unwrap();
            validate(
                "edit_character",
                &json!({"character_id":"c1","if_revision":1,"preset":id}),
            )
            .unwrap();
        }
        for args in [
            json!({"character_id":"c1","if_revision":1,"values":{},"preset":"missing"}),
            json!({"character_id":"c1","if_revision":1}),
            json!({"character_id":"c1","if_revision":1,"values":{},"locked":["height_cm","height_cm"]}),
        ] {
            assert!(validate("edit_character", &args).is_err());
        }
    }

    #[test]
    fn group_filter_and_compact_values_contract() {
        validate("list_parameters", &json!({})).unwrap();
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
            validate("list_parameters", &json!({"group":group})).unwrap();
            validate(
                "list_parameters",
                &json!({"pack_id":"mh-reference","group":group}),
            )
            .unwrap();
        }
        for group in [
            json!("head"),
            json!(""),
            json!(null),
            json!(1),
            json!(["eyes"]),
        ] {
            assert!(validate("list_parameters", &json!({"group":group})).is_err());
        }
        assert!(validate(
            "create_character",
            &json!({"pack_id":"mh-reference","name":"人","group":"eyes"})
        )
        .is_err());
        let schema = list();
        let create = &schema
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["name"] == "create_character")
            .unwrap()["inputSchema"];
        let wire = create["properties"]["values"]["patternProperties"]
            .as_object()
            .unwrap();
        let fields = values();
        let mut keys = std::collections::BTreeSet::new();
        for (pattern, rule) in wire {
            for key in pattern
                .trim_start_matches("^(")
                .trim_end_matches(")$")
                .split('|')
            {
                assert!(keys.insert(key));
                for field in ["type", "minimum", "maximum"] {
                    assert_eq!(rule[field], fields["properties"][key][field]);
                }
            }
        }
        assert_eq!(keys.len(), params::keys().len());
    }
}

//! Portable editor. Sample body displacements and paint on the same topology.
//! Eyes, lashes and brows are fitted *after* all morphs, as in the native CLI.
use base64::{engine::general_purpose::STANDARD, Engine};
use nuwacraft::{geometry::Pack, glb, params};
use serde_json::json;
use std::{fs, path::Path};

fn sparse(base: &[[f32; 3]], sample: &[[f32; 3]], scale: f64) -> String {
    let mut bytes = Vec::new();
    for (i, (a, b)) in base
        .iter()
        .flatten()
        .zip(sample.iter().flatten())
        .enumerate()
    {
        let offset = (*b as f64 / scale - *a as f64) as f32;
        if offset.abs() > 0.0000002 {
            bytes.extend((i as u32).to_le_bytes());
            bytes.extend(offset.to_le_bytes());
        }
    }
    STANDARD.encode(bytes)
}

pub fn generate(pack: &Pack, path: &Path) -> Result<(), String> {
    let base = pack.shape(&params::defaults())?;
    let mut targets = json!({});
    let mut tints = json!({});
    for k in params::V021_KEYS
        .into_iter()
        .chain(["skin_tone", "skin_warmth", "lip_tint"])
    {
        if k == "height_cm" {
            continue;
        }
        let paint = !params::V021_KEYS.contains(&k);
        let mut directions = Vec::new();
        for v in [-1., 1.] {
            let mut input = params::defaults();
            input.insert(k.into(), v);
            let evaluated = pack.shape(&input)?;
            directions.push(if paint {
                sparse(&base.colors, &evaluated.colors, 1.)
            } else {
                sparse(&base.positions, &evaluated.positions, evaluated.scale)
            });
        }
        if paint {
            tints[k] = json!(directions);
        } else {
            targets[k] = json!(directions);
        }
    }
    let data = json!({
        "legacyKeys":params::V02_KEYS, "v021Keys":params::V021_KEYS.as_slice(), "pack":pack.digest,
        "base":STANDARD.encode(glb::export(&base)), "targets":targets, "tints":tints,
        "catalog":params::catalog()
    });
    let html = include_str!("demo.html")
        .replace("__STUDIO_DATA__", &data.to_string())
        .replace("__STUDIO_RENDER__", include_str!("studio-render.js"))
        .replace("__STUDIO_UI__", include_str!("studio-ui.js"))
        .replace(
            "__STUDIO_MODEL__",
            concat!(
                include_str!("studio-eyes.js"),
                "\n",
                include_str!("studio-model.js")
            ),
        );
    fs::write(path, html).map_err(|e| e.to_string())
}

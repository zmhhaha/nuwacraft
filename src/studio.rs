//! A portable studio. Each slider uses displacements sampled from the same
//! evaluator as the service. Height is solved after adding all displacements.
use base64::{engine::general_purpose::STANDARD, Engine};
use nuwacraft::{geometry::Pack, glb, params};
use serde_json::json;
use std::{fs, path::Path};

pub fn generate(pack: &Pack, path: &Path) -> Result<(), String> {
    let base = pack.shape(&params::defaults())?;
    let base_eyes = nuwacraft::eyes::fit(&base);
    let mut targets = json!({});
    for k in params::KEYS {
        if k == "height_cm" {
            continue;
        }
        let mut directions = Vec::new();
        for v in [-1., 1.] {
            let mut input = params::defaults();
            input.insert(k.into(), v);
            let evaluated = pack.shape(&input)?;
            // Sparse tuples of (component index, offset in metres). Undo global scale.
            let eye = nuwacraft::eyes::fit(&evaluated);
            let mut bytes = Vec::new();
            for (i, (a, b)) in base
                .positions
                .iter()
                .flatten()
                .chain(base_eyes.points.iter().flatten())
                .zip(evaluated.positions.iter().chain(&eye.points).flatten())
                .enumerate()
            {
                let offset = (*b as f64 / evaluated.scale - *a as f64) as f32;
                if offset.abs() > 0.0000002 {
                    bytes.extend((i as u32).to_le_bytes());
                    bytes.extend(offset.to_le_bytes());
                }
            }
            directions.push(STANDARD.encode(bytes));
        }
        targets[k] = json!(directions);
    }
    let data = json!({"legacyKeys":params::V02_KEYS,"pack":pack.digest,"base":STANDARD.encode(glb::export(&base)),"targets":targets,"catalog":params::catalog()});
    let html = include_str!("demo.html")
        .replace("__STUDIO_DATA__", &data.to_string())
        .replace("__STUDIO_RENDER__", include_str!("studio-render.js"))
        .replace("__STUDIO_UI__", include_str!("studio-ui.js"))
        .replace("__STUDIO_MODEL__", include_str!("studio-model.js"));
    fs::write(path, html).map_err(|e| e.to_string())
}

//! Portable editor. Sample body displacements and paint on the same topology.
//! Eyes, lashes and brows are fitted *after* all morphs, as in the native CLI.
use base64::{engine::general_purpose::STANDARD, Engine};
use nuwacraft::{geometry::Pack, glb, params};
use serde_json::json;
use std::{fs, path::Path};

fn sparse<T: Copy + Into<f64>>(base: &[[T; 3]], sample: &[[T; 3]]) -> String {
    let mut bytes = Vec::new();
    for (i, (a, b)) in base
        .iter()
        .flatten()
        .zip(sample.iter().flatten())
        .enumerate()
    {
        let offset = ((*b).into() - (*a).into()) as f32;
        if offset != 0. {
            bytes.extend((i as u32).to_le_bytes());
            bytes.extend(offset.to_le_bytes());
        }
    }
    STANDARD.encode(bytes)
}

pub fn generate(pack: &Pack, path: &Path) -> Result<(), String> {
    let base = pack.shape(&params::defaults())?;
    let local = pack.local_positions(&params::defaults())?;
    let origin: Vec<u8> = local
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let mut targets = json!({});
    let mut tints = json!({});
    for k in params::V021_KEYS
        .into_iter()
        .chain(params::PROPORTION_KEYS)
        .chain(nuwacraft::morphs::library().iter().map(|m| m.id.as_str()))
        .chain(params::SCULPT_KEYS)
        .chain(["skin_tone", "skin_warmth", "lip_tint", "skin_softness"])
    {
        if k == "height_cm" {
            continue;
        }
        let paint = matches!(
            k,
            "skin_tone" | "skin_warmth" | "lip_tint" | "skin_softness"
        );
        let mut directions = Vec::new();
        for v in [-1., 1.] {
            let mut input = params::defaults();
            input.insert(k.into(), v);
            directions.push(if paint {
                sparse(&base.colors, &pack.shape(&input)?.colors)
            } else {
                sparse(&local, &pack.local_positions(&input)?)
            });
        }
        if paint {
            tints[k] = json!(directions);
        } else {
            targets[k] = json!(directions);
        }
    }
    let styles: Vec<_> = (0..=4)
        .map(|style| {
            let hair = nuwacraft::hair::template(style);
            let samples: Vec<u8> = hair
                .samples
                .iter()
                .flatten()
                .flat_map(|v| v.to_le_bytes())
                .collect();
            let indices: Vec<u8> = hair
                .triangles
                .iter()
                .flatten()
                .flat_map(|v| v.to_le_bytes())
                .collect();
            json!([STANDARD.encode(samples), STANDARD.encode(indices)])
        })
        .collect();
    let data = json!({
        "expression":nuwacraft::expression::data(),
        "bodyIds":pack.body_ids(),"rig":nuwacraft::rig::data(),"wardrobe":nuwacraft::wardrobe::data(),
        "v12Keys":params::KEYS.as_slice(),"v10Keys":params::V10_KEYS.as_slice(), "v05Keys":params::V05_KEYS.as_slice(), "v023Keys":params::V023_KEYS.as_slice(),
        "origin":STANDARD.encode(origin),"styles":styles,"v022Keys":params::V022_KEYS.as_slice(),
        "legacyKeys":params::V02_KEYS, "v021Keys":params::V021_KEYS.as_slice(), "pack":pack.digest,
        "base":STANDARD.encode(glb::template(&base)), "targets":targets, "tints":tints,
        "catalog":params::catalog()
    });
    let html = include_str!("demo.html")
        .replace("__STUDIO_RENDER__", include_str!("studio-render.js"))
        .replace("__STUDIO_UI__", include_str!("studio-ui.js"))
        .replace(
            "__STUDIO_MODEL__",
            concat!(
                include_str!("studio-eyes.js"),
                "\n",
                include_str!("studio-surface.js"),
                "\n",
                include_str!("studio-expression.js"),
                "\n",
                include_str!("studio-wardrobe.js"),
                "\n",
                include_str!("studio-rig.js"),
                "\n",
                include_str!("studio-scene.js"),
                "\n",
                include_str!("studio-model.js")
            ),
        )
        .replace("__STUDIO_DATA__", &data.to_string());
    fs::write(path, html).map_err(|e| e.to_string())
}

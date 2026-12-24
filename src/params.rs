//! Parameters shared by MCP, command line and the generated offline studio.
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const KEYS: [&str; 13] = [
    "face_shape",
    "face_width",
    "cheeks",
    "eye_spacing",
    "jaw_width",
    "chin_depth",
    "nose_width",
    "nose_depth",
    "mouth_width",
    "height_cm",
    "shoulder_width",
    "arm_length",
    "leg_length",
];
pub const PRESETS: [&str; 6] = [
    "willow",
    "ember",
    "stone",
    "willow_face",
    "ember_face",
    "stone_face",
];
const LABELS: [&str; 13] = [
    "脸型",
    "面宽",
    "脸颊饱满度",
    "眼距",
    "下颌宽度",
    "下巴前突",
    "鼻宽",
    "鼻部深度",
    "嘴宽",
    "身高",
    "肩宽",
    "臂长比例",
    "腿长比例",
];
const NAMES: [&str; 3] = ["青柳", "丹枫", "玄岩"];
const FACE_COUNT: usize = 9;

pub fn defaults() -> BTreeMap<String, f64> {
    KEYS.iter()
        .map(|&key| (key.into(), if key == "height_cm" { 166.589 } else { 0.0 }))
        .collect()
}
pub fn preset(id: &str) -> Option<BTreeMap<String, f64>> {
    let index = PRESETS.iter().position(|k| *k == id)?;
    // Values follow KEYS. Face presets deliberately omit the four body fields.
    let rows = [
        [
            -0.96, -0.78, -0.54, -0.28, -0.52, 0.24, -0.64, 0.88, -0.55, 176.0, -0.58, 0.38, 0.65,
        ],
        [
            -0.12, 0.34, 0.84, 0.76, -0.63, -0.82, 0.24, -0.84, 0.28, 155.0, -0.25, -0.5, -0.58,
        ],
        [
            0.96, 0.88, -0.32, -0.38, 0.95, 0.82, 0.85, 0.34, 0.87, 185.0, 0.94, 0.45, 0.04,
        ],
    ];
    let count = if index < 3 { KEYS.len() } else { FACE_COUNT };
    Some(
        KEYS.iter()
            .zip(rows[index % 3])
            .take(count)
            .map(|(&k, v)| (k.to_owned(), v))
            .collect(),
    )
}
pub fn catalog() -> Value {
    let base = defaults();
    let parameters:Vec<_>=KEYS.iter().enumerate().map(|(i,&k)|{
 let height=k=="height_cm";
 let area=if i<FACE_COUNT{"head"}else{"body"};
 json!({"name":k,"label":LABELS[i],"min":if height{145.0}else{-1.0},"max":if height{192.0}else{1.0},"unit":if height{"cm"}else{"unitless"},"default":base[k],"region":area,"framing":area})
 }).collect();
    let presets:Vec<_>=PRESETS.iter().enumerate().map(|(i,&id)|json!({"id":id,"label":NAMES[i%3],"scope":if i<3{"full"}else{"face"},"values":preset(id).unwrap()})).collect();
    json!({"parameters":parameters,"presets":presets})
}

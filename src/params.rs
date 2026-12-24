//! Single catalogue used by the native tools and the offline editor.
use serde_json::{json, Value};
use std::collections::BTreeMap;
pub const V02_KEYS: [&str; 13] = [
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
pub const KEYS: [&str; 50] = [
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
    "eye_size",
    "eye_y",
    "eye_opening",
    "eye_inner",
    "eye_outer",
    "eyelid_height",
    "eyelid_curve",
    "eye_bag",
    "eye_bag_height",
    "brow_height",
    "brow_depth",
    "brow_angle",
    "temple",
    "forehead_depth",
    "cheekbones",
    "cheek_volume",
    "cheek_height",
    "chin_height",
    "chin_cleft",
    "jaw_depth",
    "nose_tip_angle",
    "nose_tip_width",
    "nose_flare",
    "nostril_width",
    "nostril_angle",
    "nose_bridge",
    "nose_height",
    "nose_length",
    "mouth_y",
    "mouth_depth",
    "lip_upper",
    "lip_lower",
    "mouth_corners",
    "cupid_bow",
    "cupid_width",
    "philtrum",
    "ear_size",
];
const LABELS: [&str; 50] = [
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
    "眼睛大小",
    "眼睛高低",
    "眼睛开合",
    "内眼角高度",
    "外眼角高度",
    "上眼褶高度",
    "上眼褶曲度",
    "眼袋饱满度",
    "眼袋高度",
    "眉骨高度",
    "眉骨前突",
    "眉骨倾角",
    "太阳穴宽度",
    "额头前突",
    "颧骨突出度",
    "面中饱满度",
    "颧区高度",
    "下巴长度",
    "下巴凹陷",
    "下颌前突",
    "鼻尖角度",
    "鼻尖宽度",
    "鼻翼外扩",
    "鼻孔宽度",
    "鼻孔角度",
    "鼻梁曲度",
    "鼻子高低",
    "鼻子长度",
    "嘴部高低",
    "嘴部前突",
    "上唇厚度",
    "下唇厚度",
    "嘴角高度",
    "唇峰深度",
    "唇峰宽度",
    "人中深度",
    "耳朵大小",
];
const GROUPS: [&str; 50] = [
    "face", "face", "face", "eyes", "face", "face", "nose", "nose", "mouth", "body", "body",
    "body", "body", "eyes", "eyes", "eyes", "eyes", "eyes", "eyes", "eyes", "eyes", "eyes", "brow",
    "brow", "brow", "brow", "brow", "face", "face", "face", "face", "face", "face", "nose", "nose",
    "nose", "nose", "nose", "nose", "nose", "nose", "mouth", "mouth", "mouth", "mouth", "mouth",
    "mouth", "mouth", "mouth", "face",
];
pub fn defaults() -> BTreeMap<String, f64> {
    KEYS.iter()
        .map(|&k| (k.into(), if k == "height_cm" { 166.589 } else { 0. }))
        .collect()
}
pub fn preset(id: &str) -> Option<BTreeMap<String, f64>> {
    let i = PRESETS.iter().position(|v| *v == id)?;
    let rows = [
        [
            -0.86, -0.58, -0.25, -0.14, -0.3, 0.13, -0.54, 0.68, -0.35, 176.0, -0.58, 0.38, 0.65,
        ],
        [
            -0.14, 0.22, 0.67, 0.53, -0.46, -0.61, 0.14, -0.72, 0.21, 155.0, -0.25, -0.5, -0.58,
        ],
        [
            0.9, 0.64, -0.26, -0.36, 0.68, 0.56, 0.69, 0.37, 0.55, 185.0, 0.94, 0.45, 0.04,
        ],
    ];
    let extra: &[(&str, f64)] = match i % 3 {
        0 => &[
            ("eye_size", 0.31),
            ("eye_opening", 0.28),
            ("eye_outer", 0.52),
            ("eyelid_height", 0.33),
            ("brow_angle", 0.29),
            ("brow_height", 0.29),
            ("cheekbones", 0.42),
            ("chin_height", 0.29),
            ("nose_tip_angle", -0.28),
            ("nose_bridge", 0.31),
            ("nose_flare", -0.39),
            ("lip_upper", -0.19),
            ("mouth_corners", 0.24),
        ],
        1 => &[
            ("eye_size", 0.62),
            ("eye_opening", 0.58),
            ("eye_outer", -0.23),
            ("brow_height", 0.45),
            ("brow_depth", -0.21),
            ("cheek_volume", 0.38),
            ("chin_height", -0.32),
            ("nose_tip_angle", 0.62),
            ("nose_length", -0.22),
            ("lip_lower", 0.41),
            ("lip_upper", 0.46),
            ("mouth_corners", 0.38),
            ("cupid_bow", 0.2),
        ],
        _ => &[
            ("eye_size", -0.28),
            ("eye_outer", 0.16),
            ("eye_opening", -0.15),
            ("brow_height", -0.43),
            ("brow_depth", 0.83),
            ("brow_angle", -0.29),
            ("cheekbones", 0.53),
            ("chin_cleft", 0.37),
            ("nose_tip_width", 0.47),
            ("nose_flare", 0.46),
            ("lip_lower", -0.12),
            ("mouth_corners", -0.23),
        ],
    };
    let mut values = defaults();
    for (key, v) in V02_KEYS.into_iter().zip(rows[i % 3]) {
        values.insert(key.into(), v);
    }
    for &(key, v) in extra {
        values.insert(key.into(), v);
    }
    if i >= 3 {
        for (k, g) in KEYS.iter().zip(GROUPS) {
            if g == "body" {
                values.remove(*k);
            }
        }
    }
    Some(values)
}
pub fn catalog() -> Value {
    let base = defaults();
    let parameters:Vec<_>=KEYS.iter().enumerate().map(|(i,&k)|{
 let height=k=="height_cm";
 let area=if GROUPS[i]=="body"{"body"}else{"head"};
 json!({"name":k,"label":LABELS[i],"min":if height{145.0}else{-1.0},"max":if height{192.0}else{1.0},"unit":if height{"cm"}else{"unitless"},"default":base[k],"group":GROUPS[i],"region":area,"framing":area})
 }).collect();
    let presets:Vec<_>=PRESETS.iter().enumerate().map(|(i,&id)|json!({"id":id,"label":(["青柳","丹枫","玄岩"][i%3]),"scope":if i<3{"full"}else{"face"},"values":preset(id).unwrap()})).collect();
    json!({"parameters":parameters,"presets":presets})
}

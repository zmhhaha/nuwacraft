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
pub const PRESETS: [&str; 9] = [
    "willow",
    "ember",
    "stone",
    "willow_face",
    "ember_face",
    "stone_face",
    "jade",
    "lark",
    "peak",
];
pub const V021_KEYS: [&str; 50] = [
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
pub const LOOK_KEYS: [&str; 9] = [
    "gaze_x",
    "gaze_y",
    "iris_size",
    "iris_hue",
    "brow_thickness",
    "lash_length",
    "skin_tone",
    "skin_warmth",
    "lip_tint",
];
/// Preserve the released v0.2.1 order; appearance controls are append-only.
pub const V022_KEYS: [&str; 59] = {
    let mut keys = [""; 59];
    let mut i = 0;
    while i < V021_KEYS.len() {
        keys[i] = V021_KEYS[i];
        i += 1;
    }
    let mut j = 0;
    while j < LOOK_KEYS.len() {
        keys[i + j] = LOOK_KEYS[j];
        j += 1;
    }
    keys
};
/// Released parameter order is append-only.
pub const STYLE_KEYS: [&str; 4] = ["hair_style", "hair_volume", "hair_color", "skin_softness"];
pub const V023_KEYS: [&str; 63] = {
    let mut keys = [""; 63];
    let mut i = 0;
    while i < V022_KEYS.len() {
        keys[i] = V022_KEYS[i];
        i += 1;
    }
    let mut j = 0;
    while j < STYLE_KEYS.len() {
        keys[i + j] = STYLE_KEYS[j];
        j += 1;
    }
    keys
};
pub const ACTION_KEYS: [&str; 8] = [
    "blink",
    "jaw_open",
    "smile",
    "brow_mood",
    "pose",
    "pose_amount",
    "outfit",
    "cloth_color",
];
pub const V05_KEYS: [&str; 71] = {
    let mut keys = [""; 71];
    let mut i = 0;
    while i < V023_KEYS.len() {
        keys[i] = V023_KEYS[i];
        i += 1;
    }
    let mut j = 0;
    while j < ACTION_KEYS.len() {
        keys[i + j] = ACTION_KEYS[j];
        j += 1;
    }
    keys
};
pub const PROPORTION_KEYS: [&str; 8] = [
    "neck_width",
    "chest_width",
    "waist_width",
    "hip_width",
    "arm_girth",
    "thigh_girth",
    "calf_girth",
    "torso_depth",
];
pub const DIRECTION_KEYS: [&str; 5] = [
    "pose_mirror",
    "head_yaw",
    "head_pitch",
    "hand_left",
    "hand_right",
];
pub const V10_KEYS: [&str; 84] = {
    let mut keys = [""; 84];
    let mut i = 0;
    while i < keys.len() {
        keys[i] = if i < 71 {
            V05_KEYS[i]
        } else if i < 79 {
            PROPORTION_KEYS[i - 71]
        } else {
            DIRECTION_KEYS[i - 79]
        };
        i += 1;
    }
    keys
};
pub const SCULPT_KEYS: [&str; 6] = [
    "orbital_rim",
    "malar_arch",
    "cheek_hollow",
    "jaw_angle",
    "chin_taper",
    "nasal_root",
];
pub const KEYS: [&str; 90] = {
    let mut keys = [""; 90];
    let mut i = 0;
    while i < 90 {
        keys[i] = if i < 84 {
            V10_KEYS[i]
        } else {
            SCULPT_KEYS[i - 84]
        };
        i += 1;
    }
    keys
};
pub fn is_discrete(key: &str) -> bool {
    matches!(key, "hair_style" | "pose" | "outfit" | "pose_mirror")
}
pub fn range(key: &str) -> (f64, f64) {
    match key {
        "height_cm" => (145., 192.),
        "hair_style" => (0., 4.),
        "pose" => (0., 8.),
        "pose_mirror" => (0., 1.),
        "outfit" => (0., 2.),
        "blink" | "jaw_open" | "pose_amount" => (0., 1.),
        _ => (-1., 1.),
    }
}
const LABELS: [&str; 90] = [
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
    "视线左右",
    "视线上下",
    "虹膜大小",
    "虹膜色",
    "眉毛粗细",
    "睫毛长度",
    "肤色深浅",
    "肤色冷暖",
    "唇色浓度",
    "发型",
    "蓬松度",
    "发色",
    "肤质柔和度",
    "眨眼",
    "张嘴",
    "微笑",
    "眉部情绪",
    "动作",
    "姿势进度",
    "服装",
    "衣料颜色",
    "颈宽",
    "胸宽",
    "腰宽",
    "胯宽",
    "臂围",
    "大腿围",
    "小腿围",
    "躯干厚度",
    "动作方向",
    "左右转头",
    "抬头低头",
    "左手开合",
    "右手开合",
    "眉眶立体度",
    "外颧弓展开度",
    "颊下收紧度",
    "下颌角宽度",
    "颏部收窄度",
    "山根高度",
];
const GROUPS: [&str; 90] = [
    "face",
    "face",
    "face",
    "eyes",
    "face",
    "face",
    "nose",
    "nose",
    "mouth",
    "body",
    "body",
    "body",
    "body",
    "eyes",
    "eyes",
    "eyes",
    "eyes",
    "eyes",
    "eyes",
    "eyes",
    "eyes",
    "eyes",
    "brow",
    "brow",
    "brow",
    "brow",
    "brow",
    "face",
    "face",
    "face",
    "face",
    "face",
    "face",
    "nose",
    "nose",
    "nose",
    "nose",
    "nose",
    "nose",
    "nose",
    "nose",
    "mouth",
    "mouth",
    "mouth",
    "mouth",
    "mouth",
    "mouth",
    "mouth",
    "mouth",
    "face",
    "look",
    "look",
    "look",
    "look",
    "look",
    "look",
    "skin",
    "skin",
    "skin",
    "hair",
    "hair",
    "hair",
    "skin",
    "expression",
    "expression",
    "expression",
    "expression",
    "pose",
    "pose",
    "wardrobe",
    "wardrobe",
    "body",
    "body",
    "body",
    "body",
    "body",
    "body",
    "body",
    "body",
    "pose",
    "pose",
    "pose",
    "pose",
    "pose",
    "face",
    "face",
    "face",
    "face",
    "face",
    "face",
];
pub fn keys() -> &'static [&'static str] {
    static ALL: std::sync::OnceLock<Vec<&str>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        KEYS.into_iter()
            .chain(crate::morphs::library().iter().map(|m| m.id.as_str()))
            .collect()
    })
}
pub fn defaults() -> BTreeMap<String, f64> {
    keys()
        .iter()
        .map(|&k| {
            (
                k.into(),
                if k == "height_cm" {
                    166.589
                } else if k == "pose_amount" {
                    1.
                } else {
                    0.
                },
            )
        })
        .collect()
}
pub fn description(key: &str) -> Option<&'static str> {
    Some(match key {
        "orbital_rim" => "负值眉眶平缓，正值眉眶立体。",
        "malar_arch" => "负值外颧弓收拢，正值外颧弓展开。",
        "cheek_hollow" => "负值颊下饱满，正值颊下收紧。",
        "jaw_angle" => "负值下颌角收窄，正值下颌角增宽。",
        "chin_taper" => "负值颏部增宽，正值颏部变窄。",
        "nasal_root" => "负值山根降低，正值山根抬高。",

        "gaze_x" => "视线左右：负值向屏幕左，正值向屏幕右；0 为回中。",
        "gaze_y" => "视线上下：负值向下，正值向上；0 为回中。",
        "iris_size" => "虹膜大小：负值较小，正值较大。",
        "iris_hue" => "虹膜色：从 -1 的深棕过渡至 +1 的青蓝。",
        "brow_thickness" => "眉毛粗细：负值纤细，正值浓厚。",
        "lash_length" => "睫毛长度：负值较短，正值较长。",
        "skin_tone" => "肤色深浅：负值较浅，正值更深。",
        "skin_warmth" => "肤色冷暖：负值偏冷，正值偏暖。",
        "lip_tint" => "唇色浓度：负值较淡，正值较浓。",
        "hair_style" => "发型：离散整数 0 无发、1 侧分、2 挽髻、3 短发、4 高马尾。",
        "hair_volume" => "头发蓬松度：负值贴合，正值蓬松；无发时保留设置。",
        "hair_color" => "发色：从 -1 的墨黑，经 0 的深棕，过渡至 +1 的栗色。",
        "skin_softness" => "肤质：负值更立体，正值更柔和。",
        "blink" => "眼睑闭合程度：0 睁眼，1 完全闭眼；睫毛跟随眼睑。",
        "jaw_open" => "张嘴程度：0 闭嘴，1 张嘴；保留唇色。",
        "smile" => "嘴角表情：负值垂落，正值微笑。",
        "brow_mood" => "眉部情绪：负值舒展，正值皱眉。",
        "pose" => "动作整数：0 中立、1 抬臂、2 屈肘、3 提膝、4 弓步冲拳、5 金鸡独立、6 侧踢、7 马步架打、8 虚步亮掌。",
        "pose_amount" => "姿势进度：0 中立，1 完整动作。",
        "outfit" => "服装整数：0 青色素模、1 交领练功服、2 短打。",
        "cloth_color" => "衣料配色：负值偏青，正值偏暖。",
        "pose_mirror" => "0 为原式，1 左右交换动作。衣服、五官和发型保持原方向。",
        "head_yaw" => "在当前姿势基础上额外左右转头。",
        "head_pitch" => "在当前姿势基础上额外抬头或低头。",
        "hand_left" | "hand_right" => "按人物自身左右控制手势。-1 张掌，0 跟随动作，1 握拳。",
        "neck_width" | "chest_width" | "waist_width" | "hip_width" => "负值收窄，正值加宽。身高保持不变。",
        "arm_girth" | "thigh_girth" | "calf_girth" | "torso_depth" => "负值纤细，正值厚实。身高保持不变。",
        _ => return None,
    })
}
pub fn preset(id: &str) -> Option<BTreeMap<String, f64>> {
    if id == "lark" || id == "peak" {
        let athletic = id == "peak";
        let mut values = preset(if athletic { "stone" } else { "jade" })?;
        let styling: &[(&str, f64)] = if athletic {
            &[
                ("midface_length", -0.11),
                ("orbital_depth", 0.14),
                ("cheek_lift", 0.08),
                ("nose_profile", 0.07),
                ("lip_profile", -0.13),
                ("jaw_contour", -0.25),
                ("shoulder_slope", 0.45),
                ("deltoids", 0.85),
                ("upper_arm_shape", 0.72),
                ("pectorals", 1.0),
                ("back_v", 0.85),
                ("core_definition", 0.72),
                ("quadriceps", 0.7),
                ("calf_shape", 0.65),
                ("hair_style", 3.0),
                ("outfit", 2.0),
                ("face_shape", 0.09),
                ("jaw_width", -0.11),
                ("chin_depth", -0.27),
                ("nose_width", 0.14),
                ("jaw_angle", -0.15),
                ("orbital_rim", 0.16),
                ("cheek_hollow", 0.03),
                ("malar_arch", 0.09),
                ("waist_width", 0.35),
                ("thigh_girth", 0.39),
                ("nose_depth", 0.18),
                ("eye_opening", 0.21),
                ("head_yaw", 0.0),
                ("cloth_color", -0.7),
                ("face_width", 0.23),
                ("chin_taper", 0.26),
                ("chin_height", -0.17),
                ("brow_depth", 0.24),
                ("brow_angle", 0.03),
                ("brow_height", -0.08),
                ("cheekbones", 0.19),
                ("eye_size", 0.18),
                ("eye_spacing", -0.12),
                ("mouth_width", 0.28),
                ("mouth_corners", 0.15),
                ("nose_tip_width", 0.18),
                ("nose_flare", 0.18),
                ("nose_bridge", 0.18),
                ("iris_size", 0.03),
                ("hair_volume", 0.06),
                ("skin_softness", 0.05),
                ("cheek_volume", 0.23),
                ("hip_width", -0.55),
                ("shoulder_width", 0.8),
                ("chest_width", 0.28),
                ("torso_depth", -0.18),
            ]
        } else {
            &[
                ("midface_length", -0.25),
                ("orbital_depth", 0.13),
                ("cheek_lift", 0.38),
                ("nose_profile", -0.16),
                ("lip_profile", 0.05),
                ("jaw_contour", -0.21),
                ("shoulder_slope", 0.23),
                ("deltoids", 0.26),
                ("upper_arm_shape", 0.16),
                ("pectorals", 0.08),
                ("back_v", 0.21),
                ("core_definition", 0.3),
                ("quadriceps", 0.25),
                ("calf_shape", 0.25),
                ("hair_style", 2.0),
                ("hair_color", -0.78),
                ("outfit", 1.0),
                ("cloth_color", -0.35),
                ("eye_size", 0.56),
                ("eye_opening", 0.42),
                ("iris_size", 0.08),
                ("gaze_x", -0.08),
                ("skin_warmth", 0.05),
                ("brow_thickness", -0.23),
                ("brow_angle", 0.17),
                ("lip_tint", 0.19),
                ("nose_length", -0.09),
                ("nose_depth", -0.04),
                ("nose_tip_angle", 0.33),
                ("nose_bridge", 0.08),
                ("chin_depth", 0.07),
                ("chin_height", -0.28),
                ("mouth_depth", -0.24),
                ("gaze_y", 0.07),
                ("eye_outer", 0.35),
                ("brow_height", 0.14),
                ("eye_y", 0.13),
                ("smile", 0.24),
                ("jaw_angle", -0.24),
                ("cheek_hollow", 0.06),
                ("malar_arch", 0.17),
            ]
        };
        for &(k, v) in styling {
            values.insert(k.into(), v);
        }
        return Some(values);
    }
    if id == "jade" {
        let mut values = preset("willow")?;
        // Jade was tuned under neutral clay lighting, including the profile and both pitches.
        for (key, value) in [
            ("orbital_rim", 0.33),
            ("malar_arch", 0.35),
            ("cheek_hollow", 0.14),
            ("jaw_angle", -0.19),
            ("chin_taper", 0.23),
            ("nasal_root", -0.08),
            ("nose_depth", 0.24),
            ("nose_length", -0.18),
            ("nose_tip_angle", 0.16),
            ("nose_bridge", 0.12),
            ("chin_height", -0.18),
            ("eye_opening", 0.49),
            ("eye_size", 0.64),
            ("lip_upper", 0.16),
            ("lip_lower", 0.24),
            ("mouth_corners", 0.45),
            ("cheek_volume", 0.35),
            ("cheekbones", 0.22),
            ("chin_depth", 0.24),
            ("face_width", -0.42),
            ("mouth_depth", -0.22),
            ("mouth_width", -0.15),
            ("eye_spacing", -0.06),
            ("face_shape", -0.47),
            ("cheeks", 0.17),
            ("eye_outer", 0.31),
            ("nose_tip_width", -0.28),
            ("nose_width", -0.61),
            ("eye_y", 0.17),
            ("iris_size", 0.12),
            ("brow_thickness", -0.33),
            ("brow_height", 0.09),
            ("skin_tone", -0.33),
            ("hair_style", 0.00),
            ("pose", 0.00),
            ("outfit", 0.00),
        ] {
            values.insert(key.into(), value);
        }
        return Some(values);
    }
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
            ("gaze_x", 0.08),
            ("gaze_y", 0.03),
            ("iris_size", 0.08),
            ("iris_hue", -0.35),
            ("brow_thickness", -0.12),
            ("lash_length", 0.18),
            ("skin_tone", -0.18),
            ("skin_warmth", -0.08),
            ("lip_tint", 0.12),
            ("hair_style", 2.),
            ("hair_volume", 0.25),
            ("hair_color", -0.65),
            ("skin_softness", 0.3),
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
            ("gaze_x", -0.12),
            ("gaze_y", 0.06),
            ("iris_size", 0.16),
            ("iris_hue", -0.72),
            ("brow_thickness", 0.02),
            ("lash_length", 0.28),
            ("skin_tone", 0.12),
            ("skin_warmth", 0.35),
            ("lip_tint", 0.24),
            ("hair_style", 1.),
            ("hair_volume", 0.55),
            ("hair_color", 0.65),
            ("skin_softness", 0.5),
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
            ("gaze_x", 0.0),
            ("gaze_y", -0.06),
            ("iris_size", -0.12),
            ("iris_hue", 0.26),
            ("brow_thickness", 0.35),
            ("lash_length", -0.24),
            ("skin_tone", 0.36),
            ("skin_warmth", 0.10),
            ("lip_tint", -0.16),
            ("hair_style", 3.),
            ("hair_volume", -0.35),
            ("hair_color", -0.9),
            ("skin_softness", -0.4),
        ],
    };
    let mut values = defaults();
    for (key, v) in V02_KEYS.into_iter().zip(rows[i % 3]) {
        values.insert(key.into(), v);
    }
    for &(key, v) in extra {
        values.insert(key.into(), v);
    }
    let proportions = [
        [-0.25, -0.18, -0.32, 0.08, -0.15, -0.12, -0.2, -0.1],
        [-0.12, 0.03, 0.09, 0.24, -0.1, 0.08, -0.08, 0.14],
        [0.66, 0.65, 0.38, 0.16, 0.74, 0.47, 0.55, 0.52],
    ];
    for (key, v) in PROPORTION_KEYS.into_iter().zip(proportions[i % 3]) {
        values.insert(key.into(), v);
    }
    values.insert("outfit".into(), [1., 2., 1.][i % 3]);
    values.insert("cloth_color".into(), [-0.5, 0.65, 0.1][i % 3]);
    if i >= 3 {
        for m in crate::morphs::library()
            .iter()
            .filter(|m| m.group == "body")
        {
            values.remove(&m.id);
        }
        for (k, g) in KEYS.iter().zip(GROUPS) {
            if matches!(g, "body" | "hair" | "pose" | "wardrobe") {
                values.remove(*k);
            }
        }
    }
    Some(values)
}
pub fn catalog() -> Value {
    let base = defaults();
    let mut parameters:Vec<_>=KEYS.iter().enumerate().map(|(i,&k)|{
 let height=k=="height_cm";
 let (min,max)=range(k);
 let area=if matches!(GROUPS[i], "body" | "pose" | "wardrobe"){"body"}else{"head"};
 let mut parameter=json!({"name":k,"label":LABELS[i],"min":min,"max":max,"type":if is_discrete(k){"integer"}else{"number"},"step":if is_discrete(k){1.0}else if height{0.1}else{0.01},"unit":if height{"cm"}else{"unitless"},"default":base[k],"group":GROUPS[i],"region":area,"framing":area});
 if let Some(description)=description(k){parameter["description"]=json!(description);}
 parameter
 }).collect();
    parameters.extend(crate::morphs::library().iter().map(|m| m.parameter()));
    let presets:Vec<_>=PRESETS.iter().enumerate().map(|(i,&id)|json!({"id":id,"label":(if id=="lark"{"云雀"}else if id=="peak"{"岳川"}else if id=="jade"{"霁月"}else{["青柳","丹枫","玄岩"][i%3]}),"scope":if !(3..6).contains(&i){"full"}else{"face"},"values":preset(id).unwrap()})).collect();
    json!({"parameters":parameters,"presets":presets})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sculpt_catalog_and_jade_preserve_released_presets() {
        assert_eq!(&KEYS[..84], &V10_KEYS);
        assert_eq!(&KEYS[84..], &SCULPT_KEYS);
        let catalog = catalog();
        for (i, key) in SCULPT_KEYS.iter().enumerate() {
            let p = &catalog["parameters"][84 + i];
            assert_eq!(p["name"], *key);
            assert_eq!(p["group"], "face");
            assert_eq!(p["default"], 0.);
            assert_eq!(p["min"], -1.);
            assert_eq!(p["max"], 1.);
            assert_eq!(p["type"], "number");
            for id in &PRESETS[..6] {
                assert_eq!(preset(id).unwrap()[*key], 0.);
            }
        }
        let jade = preset("jade").unwrap();
        let willow = preset("willow").unwrap();
        assert!(preset("jade_face").is_none());
        for key in SCULPT_KEYS {
            assert!(jade[key].abs() > 0.05 && jade[key].abs() <= 1.);
        }
        for key in PROPORTION_KEYS {
            assert_eq!(jade[key], willow[key]);
        }
        for key in ["hair_style", "outfit", "pose"] {
            assert_eq!(jade[key], 0.);
        }
        assert_eq!(catalog["presets"][6]["scope"], "full");
        assert_eq!(catalog["presets"][6]["label"], "霁月");
    }
    #[test]
    fn v050_actions_are_append_only_and_face_presets_preserve_body_style_and_pose() {
        assert_eq!(KEYS.len(), 90);
        assert_eq!(&KEYS[..71], &V05_KEYS);
        assert_eq!(&KEYS[..63], &V023_KEYS);
        let catalog = catalog();
        for (i, key) in ACTION_KEYS.iter().enumerate() {
            let p = &catalog["parameters"][63 + i];
            assert_eq!(p["name"], *key);
            assert_eq!(
                p["group"],
                if i < 4 {
                    "expression"
                } else if i < 6 {
                    "pose"
                } else {
                    "wardrobe"
                }
            );
            assert_eq!(p["default"], if *key == "pose_amount" { 1. } else { 0. });
            assert_eq!(
                p["type"],
                if is_discrete(key) {
                    "integer"
                } else {
                    "number"
                }
            );
        }
        for (i, id) in PRESETS[..3].iter().enumerate() {
            let full = preset(id).unwrap();
            let face = preset(&format!("{id}_face")).unwrap();
            assert_eq!(full["outfit"], [1., 2., 1.][i]);
            assert_eq!(full["pose"], 0.);
            for key in [
                "height_cm",
                "shoulder_width",
                "arm_length",
                "leg_length",
                "hair_style",
                "hair_volume",
                "hair_color",
                "pose",
                "pose_amount",
                "outfit",
                "cloth_color",
            ] {
                assert!(!face.contains_key(key));
            }
        }
    }
    #[test]
    fn appearance_parameters_append_to_v021_and_presets_include_them() {
        assert_eq!(&KEYS[..50], &V021_KEYS);
        assert_eq!(&KEYS[50..59], &LOOK_KEYS);
        assert_eq!(&KEYS[..59], &V022_KEYS);
        assert_eq!(&KEYS[59..63], &STYLE_KEYS);
        assert_eq!(&KEYS[..63], &V023_KEYS);
        assert_eq!(&KEYS[63..71], &ACTION_KEYS);
        let catalog = catalog();
        let parameters = catalog["parameters"].as_array().unwrap();
        for (i, key) in LOOK_KEYS.into_iter().enumerate() {
            let parameter = &parameters[50 + i];
            assert_eq!(parameter["name"], key);
            assert_eq!(parameter["group"], if i < 6 { "look" } else { "skin" });
            assert_eq!(parameter["min"], -1.);
            assert_eq!(parameter["max"], 1.);
            assert_eq!(parameter["default"], 0.);
            assert_eq!(parameter["region"], "head");
        }
        for (i, key) in STYLE_KEYS.into_iter().enumerate() {
            let parameter = &parameters[59 + i];
            assert_eq!(parameter["name"], key);
            assert_eq!(parameter["group"], if i < 3 { "hair" } else { "skin" });
            assert_eq!(parameter["min"], if i == 0 { 0. } else { -1. });
            assert_eq!(parameter["max"], if i == 0 { 4. } else { 1. });
            assert_eq!(parameter["type"], if i == 0 { "integer" } else { "number" });
            assert_eq!(parameter["default"], 0.);
            assert_eq!(parameter["region"], "head");
        }
        let mut appearances = Vec::new();
        for id in PRESETS.into_iter().take(3) {
            let full = preset(id).unwrap();
            let face = preset(&format!("{id}_face")).unwrap();
            assert_eq!(full.len(), keys().len());
            assert_eq!(face.len(), 66 + crate::morphs::FACE.len());
            let appearance: Vec<_> = LOOK_KEYS.iter().map(|k| full[*k]).collect();
            assert!(appearance.iter().all(|v| (-1.0..=1.0).contains(v)));
            assert!(!appearances.contains(&appearance));
            for key in LOOK_KEYS {
                assert_eq!(full[key], face[key]);
            }
            assert_eq!(full["hair_style"], [2., 1., 3.][appearances.len()]);
            for key in ["hair_style", "hair_volume", "hair_color"] {
                assert!(!face.contains_key(key));
            }
            assert_eq!(face["skin_softness"], full["skin_softness"]);
            appearances.push(appearance);
        }
    }
}

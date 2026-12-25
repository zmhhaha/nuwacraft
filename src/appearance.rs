//! Vertex paint on the pinned neutral topology. Weights follow vertex IDs through
//! every morph, so lip pigment stays on the vermilion when the mouth moves.
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub gaze_x: f32,
    pub gaze_y: f32,
    pub iris_size: f32,
    pub iris_hue: f32,
    pub brow_thickness: f32,
    pub lash_length: f32,
    pub skin_tone: f32,
    pub skin_warmth: f32,
    pub lip_tint: f32,
    pub hair_style: u8,
    pub hair_volume: f32,
    pub hair_color: f32,
    pub skin_softness: f32,
    pub blink: f32,
    pub jaw_open: f32,
    pub smile: f32,
    pub brow_mood: f32,
    pub pose: u8,
    pub pose_mirror: u8,
    pub head_yaw: f32,
    pub head_pitch: f32,
    pub hand_left: f32,
    pub hand_right: f32,
    pub pose_amount: f32,
    pub outfit: u8,
    pub cloth_color: f32,
}
impl Default for Look {
    fn default() -> Self {
        Self::from_values(&BTreeMap::new())
    }
}
impl Look {
    pub fn from_values(values: &BTreeMap<String, f64>) -> Self {
        let read = |key: &str| values.get(key).copied().unwrap_or_default() as f32;
        Self {
            gaze_x: read("gaze_x"),
            gaze_y: read("gaze_y"),
            iris_size: read("iris_size"),
            iris_hue: read("iris_hue"),
            brow_thickness: read("brow_thickness"),
            lash_length: read("lash_length"),
            skin_tone: read("skin_tone"),
            skin_warmth: read("skin_warmth"),
            lip_tint: read("lip_tint"),
            hair_style: read("hair_style") as u8,
            hair_volume: read("hair_volume"),
            hair_color: read("hair_color"),
            skin_softness: read("skin_softness"),
            blink: read("blink"),
            jaw_open: read("jaw_open"),
            smile: read("smile"),
            brow_mood: read("brow_mood"),
            pose: read("pose") as u8,
            pose_mirror: read("pose_mirror") as u8,
            head_yaw: read("head_yaw"),
            head_pitch: read("head_pitch"),
            hand_left: read("hand_left"),
            hand_right: read("hand_right"),
            pose_amount: values.get("pose_amount").copied().unwrap_or(1.) as f32,
            outfit: read("outfit") as u8,
            cloth_color: read("cloth_color"),
        }
    }
}

type Rgb = [f32; 3];
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn spot(x: f32, y: f32) -> f32 {
    (-(x * x + y * y)).exp()
}

// Distances below are in mm from the midline, the crown and the origin
// of the neutral mesh. All colour controls are piecewise affine in sRGB.
// The HTML samples these same coefficients and only clamps after combining them.
pub fn paint([x, y, z]: [f64; 3], look: Look) -> Rgb {
    let x = x.abs() as f32 * 100.;
    let h = (8.4913 - y) as f32 * 100.;
    let z = z as f32 * 100.;
    // Teal study material below the collar. This is paint on the same mesh.
    let base = smooth((h - 227. - 0.21 * z.clamp(-30., 85.)) / 37.);
    let panel = smooth((x - 60.) / 120.);
    let jade = [
        0.12 + 0.04 * panel,
        0.28 + 0.075 * panel,
        0.275 + 0.06 * panel,
    ];
    if base == 1. {
        return jade;
    }
    let front = smooth((z - 82.) / 36.);
    let blush = front
        * (spot((x - 42.) / 22., (h - 148.) / 17.) + 0.48 * spot(x / 14., (h - 157.) / 9.))
        + 0.66 * spot((x - 80.) / 11., (h - 145.) / 32.);
    let socket = front * spot((x - 32.) / 18., (h - 117.) / 11.);
    let nostril = spot((x - 9.6) / 3.9, (h - 162.1) / 1.5) * spot((z - 156.) / 3.7, 0.);
    let under = front * spot(x / 12., (h - 202.) / 3.8);
    let upper = 179.9 - 2.1 * spot((x - 7.) / 4.6, 0.) + 8.1 * (x / 24.).powi(3);
    let lower = 198. - 9.4 * (x / 24.).powi(2);
    let lips = smooth((h - upper + 1.65) / 3.1)
        * smooth((lower - h + 1.75) / 3.4)
        * smooth((25.2 - x) / 3.3)
        * smooth((z - 132.) / 8.);
    let crease = lips * spot((h - 188.45) / 1.32, 0.);
    let top_lip = lips * smooth((190. - h) / 5.);
    let shadow = 1. - 0.37 * crease - 0.58 * nostril - 0.050 * under;
    // Broad warm scattering on the cheeks, cooler temples and a muted chin.
    // Keep these coefficients attached to the reference face when editing.
    let veil = (1. - base) * (0.5 + 0.5 * look.skin_softness);
    let temple = front * spot((x - 58.) / 17., (h - 96.) / 29.);
    let jaw = front * spot(x / 45., (h - 214.) / 17.);
    let light = (-look.skin_tone).max(0.);
    let deep = look.skin_tone.max(0.);
    let warmth = look.skin_warmth;
    let tone = [
        0.917 + 0.059 * light - 0.35 * deep + 0.021 * warmth,
        0.708 + 0.126 * light - 0.365 * deep + 0.006 * warmth,
        0.587 + 0.158 * light - 0.34 * deep - 0.064 * warmth,
    ];
    let tint = look.lip_tint;
    let rose = [
        0.008 - 0.055 * lips - 0.041 * top_lip - 0.022 * tint * lips,
        -0.067 * blush - (0.190 - 0.125 * deep) * lips - 0.042 * top_lip - 0.115 * tint * lips,
        -0.039 * blush - (0.127 - 0.067 * deep) * lips - 0.026 * top_lip - 0.047 * tint * lips,
    ];
    std::array::from_fn(|i| {
        let pigment = tone[i] + rose[i] - socket * [0.078, 0.105, 0.083][i];
        let scatter = veil
            * (blush * [0.025, 0.023, 0.031][i]
                + socket * [0.055, 0.047, 0.035][i]
                + temple * [-0.028, -0.014, 0.002][i]
                + jaw * [-0.022, 0.004, 0.025][i]);
        (shadow * pigment * (1. - base) + jade[i] * base + scatter).clamp(0.015, 1.)
    })
}

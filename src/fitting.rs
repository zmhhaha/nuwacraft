//! Bounded searches. No actor is mutated until the client explicitly applies
//! the returned patch with edit_character at its original revision.
use super::{anatomy, error, Card, Mesh, Values};
use nuwacraft::{geometry::Pack, rig};
use serde_json::{json, Value};

const DIMENSIONS: [(&str, &str); 4] = [
    ("shoulder_cm", "shoulder_width"),
    ("chest_cm", "chest_width"),
    ("waist_cm", "waist_width"),
    ("hip_cm", "hip_width"),
];

fn adjustable(card: &Card, name: &str) -> bool {
    !card.locked.iter().any(|k| k == name)
}
fn get_measurement(measured: &Value, field: &str) -> Result<f64, Value> {
    measured[field].as_f64().ok_or_else(|| {
        error(
            "unmeasurable",
            format!("No reliable section for {field} at this shape."),
        )
    })
}
pub(super) fn dimensions(
    pack: &Pack,
    card: &Card,
    targets: &Value,
    out: &mut Value,
) -> Result<(), Value> {
    let mut trial = card.clone();
    let fields: Vec<_> = DIMENSIONS
        .into_iter()
        .filter(|(k, _)| targets.get(k).is_some())
        .collect();
    let score = |m: &Value| -> Result<f64, Value> {
        let mut sum = 0.;
        for &(field, _) in &fields {
            sum += (get_measurement(m, field)? - targets[field].as_f64().unwrap()).powi(2);
        }
        Ok(sum)
    };
    let mut best = score(&out["measurements"])?;
    let mut measured = out["measurements"].clone();
    let fixed: Vec<_> = fields
        .iter()
        .filter_map(|&(_, key)| (!adjustable(card, key)).then_some(key))
        .collect();
    // Chest and shoulder sliders interact. Revisit a missed goal once the
    // neighbouring axes have changed, bounded to three coordinate sweeps.
    for _ in 0..3 {
        let prior = best;
        for &(field, key) in &fields {
            let target = targets[field].as_f64().unwrap();
            if !adjustable(card, key) || (get_measurement(&measured, field)? - target).abs() < 0.01
            {
                continue;
            }
            let start = trial.values[key];
            let mut chosen = start;
            // Re-measure each attempted shape, including the endpoints. Keep the
            // best joint error because neighbouring circumference fields overlap.
            let (mut lo, mut hi) = (-1., 1.);
            for step in 0..12 {
                let v = match step {
                    0 => lo,
                    1 => hi,
                    _ => (lo + hi) * 0.5,
                };
                trial.values.insert(key.into(), v);
                let m = anatomy::measure(&trial.mesh(pack)?);
                let value = get_measurement(&m, field)?;
                let loss = score(&m)?;
                if loss < best {
                    chosen = v;
                    best = loss;
                    measured = m;
                }
                if step >= 2 {
                    if (value - target).abs() < 0.01 {
                        break;
                    }
                    if value < target {
                        lo = v
                    } else {
                        hi = v
                    }
                }
            }
            trial.values.insert(key.into(), chosen);
        }
        if fields.len() < 2 || prior - best < 1e-6 || best <= 0.01 {
            break;
        }
    }
    let patch: Values = trial
        .values
        .into_iter()
        .filter(|(k, v)| card.values[k] != *v)
        .collect();
    let mut errors = json!({});
    let mut reached = true;
    for &(field, _) in &fields {
        let difference = get_measurement(&measured, field)? - targets[field].as_f64().unwrap();
        errors[field] = json!(difference);
        reached &= difference.abs() <= 0.5;
    }
    out["values"] = json!(patch);
    out["locked_fields"] = json!(fixed);
    out["fitted"] = measured;
    out["residual_cm"] = errors;
    out["within_half_cm"] = json!(reached);
    Ok(())
}

#[derive(Clone, Copy)]
struct Choice {
    pose: u8,
    mirror: u8,
    amount: f32,
    loss: f64,
}
struct Target {
    name: String,
    point: [f64; 3],
}
fn distances(mesh: &Mesh, targets: &[Target], pose: u8, amount: f32) -> Vec<([f32; 3], f64)> {
    let solved = rig::solve(mesh, pose, amount);
    targets
        .iter()
        .map(|target| {
            let p = solved
                .bones
                .iter()
                .find(|b| b.name == target.name)
                .expect("known wrist/foot joint")
                .posed;
            let squared = p
                .iter()
                .zip(target.point)
                .map(|(x, y)| (f64::from(*x) - y).powi(2))
                .sum::<f64>();
            (p, squared)
        })
        .collect()
}

pub(super) fn pose(
    mesh: &mut Mesh,
    card: &Card,
    requested: &Value,
    out: &mut Value,
) -> Result<(), Value> {
    let mut targets: Vec<Target> = Vec::new();
    for t in requested.as_array().unwrap() {
        let name = t["joint"].as_str().unwrap();
        if targets.iter().any(|q| q.name == name) {
            return Err(error("invalid_argument", "Specify each joint at most once"));
        }
        targets.push(Target {
            name: name.into(),
            point: ["x", "y", "z"].map(|k| t[k].as_f64().unwrap()),
        });
    }
    let look = mesh.look;
    let mut best = Choice {
        pose: look.pose,
        mirror: look.pose_mirror,
        amount: look.pose_amount,
        loss: f64::INFINITY,
    };
    let mut test = |pose: u8, mirror: u8, amount: f32, best: &mut Choice| {
        mesh.look.pose_mirror = mirror;
        let loss = distances(mesh, &targets, pose, amount)
            .iter()
            .map(|(_, e)| e)
            .sum::<f64>();
        if loss < best.loss {
            *best = Choice {
                pose,
                mirror,
                amount,
                loss,
            };
        }
    };
    // Include the exact input first, so matching or underconstrained requests
    // retain the current side, stance and progress when errors tie.
    test(look.pose, look.pose_mirror, look.pose_amount, &mut best);
    for id in 0..=8 {
        if id != look.pose && !adjustable(card, "pose") {
            continue;
        }
        for mirror in 0..=1 {
            if mirror != look.pose_mirror && !adjustable(card, "pose_mirror") {
                continue;
            }
            if id == 0 || !adjustable(card, "pose_amount") {
                test(id, mirror, look.pose_amount, &mut best);
                continue;
            }
            for step in 0..=8 {
                test(id, mirror, step as f32 / 8., &mut best);
            }
        }
    }
    if best.pose != 0 && adjustable(card, "pose_amount") {
        for level in 4..=11 {
            let width = 1. / (1u32 << level) as f32;
            let center = best.amount;
            for amount in [center - width, center + width] {
                if (0.0..=1.).contains(&amount) {
                    test(best.pose, best.mirror, amount, &mut best)
                }
            }
        }
    }
    mesh.look.pose = best.pose;
    mesh.look.pose_mirror = best.mirror;
    mesh.look.pose_amount = best.amount;
    let mut patch = Values::new();
    for (k, v) in [
        ("pose", f64::from(best.pose)),
        ("pose_mirror", best.mirror.into()),
        ("pose_amount", best.amount.into()),
    ] {
        if adjustable(card, k) && (card.values[k] as f32) != v as f32 {
            patch.insert(k.into(), v);
        }
    }
    let mut joints = json!({});
    for (target, (point, e)) in
        targets
            .iter()
            .zip(distances(mesh, &targets, best.pose, best.amount))
    {
        joints[&target.name] = json!({"actual_m":point,"error_cm":e.sqrt()*100.});
    }
    out["values"] = json!(patch);
    out["joints"] = joints;
    out["residual_cm"] = json!((best.loss / targets.len() as f64).sqrt() * 100.);
    out["method"]=json!("Closest sampled pose, direction and progress. Residual is RMS joint distance. Inspect before applying values.");
    Ok(())
}

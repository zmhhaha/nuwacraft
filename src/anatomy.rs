//! Anatomical measurements in neutral metres; diagnostics use the actual posed skin.
use crate::{
    geometry::Mesh,
    rig::{self, Rig},
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
type V = [f32; 3];
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: V, b: V) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
fn distance(a: V, b: V) -> f64 {
    dot(sub(a, b), sub(a, b)).sqrt() as f64
}
fn joint(r: &Rig, n: &str) -> V {
    r.bones
        .iter()
        .find(|b| b.name == n)
        .expect("pinned anatomy bone")
        .rest
}
fn chain(r: &Rig, names: &[String]) -> f64 {
    names
        .windows(2)
        .map(|w| distance(joint(r, &w[0]), joint(r, &w[1])))
        .sum()
}
// Both a negative final offset and deterioration beyond the numerical/design
// tolerance are required. A threshold crossing of a few microns is not actionable.
fn pose_inward_change(neutral: f32, posed: f32) -> (bool, bool) {
    let changed = posed < -0.001 && posed - neutral < -0.001;
    (changed && neutral >= -0.001, changed && neutral < -0.001)
}
// Triangle/plane segments are connected by source edge identity, avoiding angular
// sorting or a convex hull, either of which invents material across concavities.
fn section(mesh: &Mesh, y: f32, arms: &[bool]) -> Option<f64> {
    let mut nodes = BTreeMap::<(u32, u32), usize>::new();
    let mut points = Vec::<V>::new();
    let mut arm_points = Vec::new();
    let mut edges = Vec::new();
    for face in &mesh.triangles {
        let mut hit = Vec::new();
        for k in 0..3 {
            let a = face[k];
            let b = face[(k + 1) % 3];
            let p = mesh.positions[a as usize];
            let q = mesh.positions[b as usize];
            if (p[1] <= y && q[1] > y) || (q[1] <= y && p[1] > y) {
                let key = (a.min(b), a.max(b));
                let id = *nodes.entry(key).or_insert_with(|| {
                    let t = (y - p[1]) / (q[1] - p[1]);
                    points.push(std::array::from_fn(|i| p[i] + t * (q[i] - p[i])));
                    arm_points.push(arms[a as usize] || arms[b as usize]);
                    points.len() - 1
                });
                hit.push(id);
            }
        }
        if hit.len() == 2 {
            edges.push((hit[0], hit[1]));
        }
    }
    let mut adj = vec![Vec::new(); points.len()];
    for &(a, b) in &edges {
        adj[a].push(b);
        adj[b].push(a);
    }
    let mut seen = BTreeSet::new();
    let mut result: Option<f64> = None;
    for start in 0..points.len() {
        if seen.contains(&start) {
            continue;
        }
        let mut stack = vec![start];
        let mut component = Vec::new();
        while let Some(i) = stack.pop() {
            if seen.insert(i) {
                component.push(i);
                stack.extend(&adj[i]);
            }
        }
        if component
            .iter()
            .any(|&i| adj[i].len() != 2 || arm_points[i])
        {
            continue;
        }
        let min = component
            .iter()
            .map(|&i| points[i][0])
            .fold(f32::INFINITY, f32::min);
        let max = component
            .iter()
            .map(|&i| points[i][0])
            .fold(f32::NEG_INFINITY, f32::max);
        // Only the closed midline-spanning torso loop; disconnected arms are excluded.
        if min < 0. && max > 0. {
            let p = component
                .iter()
                .map(|&a| {
                    adj[a]
                        .iter()
                        .map(|&b| distance(points[a], points[b]))
                        .sum::<f64>()
                })
                .sum::<f64>()
                * 0.5;
            result = Some(result.map_or(p, |v| v.max(p)));
        }
    }
    result
}
fn scan(mesh: &Mesh, arms: &[bool], lo: f32, hi: f32, maximize: bool) -> Option<(f64, f32)> {
    (0..=32)
        .filter_map(|i| {
            let y = lo + (hi - lo) * i as f32 / 32.;
            section(mesh, y, arms).map(|p| (p, y))
        })
        .reduce(|a, b| if (b.0 > a.0) == maximize { b } else { a })
}
/// Flat numeric fields are centimetres, except explicitly named ratios. Null
/// circumferences indicate no closed torso section, rather than an invented size.
pub fn measure(mesh: &Mesh) -> Value {
    let r = rig::solve(mesh, 0, 0.);
    let shoulder = distance(joint(&r, "upperarm01.L"), joint(&r, "upperarm01.R")) * 100.;
    let hip_y = (joint(&r, "upperleg01.L")[1] + joint(&r, "upperleg01.R")[1]) * 0.5;
    let armpit = joint(&r, "upperarm01.L")[1].min(joint(&r, "upperarm01.R")[1]);
    let trunk = armpit - hip_y;
    let arms: Vec<_> = r
        .joints
        .iter()
        .map(|j| {
            let n = &r.bones[j[0] as usize].name;
            n.starts_with("upperarm")
                || n.starts_with("lowerarm")
                || n.starts_with("wrist")
                || n.starts_with("finger")
        })
        .collect();
    let chest = scan(mesh, &arms, hip_y + trunk * 0.58, hip_y + trunk * 0.9, true);
    let waist = scan(
        mesh,
        &arms,
        hip_y + trunk * 0.18,
        hip_y + trunk * 0.58,
        false,
    );
    let hip = scan(
        mesh,
        &arms,
        hip_y - trunk * 0.06,
        hip_y + trunk * 0.16,
        true,
    );
    let limb = |names: &[&str]| {
        ["L", "R"]
            .iter()
            .map(|s| {
                chain(
                    &r,
                    &names.iter().map(|n| format!("{n}.{s}")).collect::<Vec<_>>(),
                )
            })
            .sum::<f64>()
            * 50.
    };
    let low = mesh
        .positions
        .iter()
        .map(|p| p[1])
        .fold(f32::INFINITY, f32::min);
    let high = mesh
        .positions
        .iter()
        .map(|p| p[1])
        .fold(f32::NEG_INFINITY, f32::max);
    json!({"height_cm":(high-low)*100.,"shoulder_cm":shoulder,"chest_cm":chest.map(|x|x.0*100.),"waist_cm":waist.map(|x|x.0*100.),"hip_cm":hip.map(|x|x.0*100.),"arm_cm":limb(&["upperarm01","lowerarm01","wrist"]),"leg_cm":limb(&["upperleg01","lowerleg01","foot"]),"shoulder_waist_ratio":waist.map(|x|shoulder/(x.0*100.)),"chest_plane_cm":chest.map(|x|x.1*100.),"waist_plane_cm":waist.map(|x|x.1*100.),"hip_plane_cm":hip.map(|x|x.1*100.),"method":"neutral-body triangle-plane closed midline contour, reject arm-weighted loops; chest/hip maximum and waist minimum over 33 anatomy-relative planes; bilateral joint-chain average; shoulder joint Euclidean span","limitations":"Circumferences are horizontal surface contours, not clinical tape measurements. Plane search uses hip and shoulder skeleton anchors; unusual anatomy may need manual landmarks. Arm excludes hand; leg excludes foot. Body dimensions exclude garments and pose."})
}
/// Numeric diagnostics, not an aesthetic score. Stability is a surface-centroid
/// proxy and cannot establish physical balance or intended support contacts.
pub fn evaluate(mesh: &Mesh) -> Value {
    let rig = rig::solve(mesh, mesh.look.pose, mesh.look.pose_amount);
    let positions: Vec<_> = mesh
        .positions
        .iter()
        .enumerate()
        .map(|(i, &p)| rig::skin_point(&rig, i, p))
        .collect();
    let mut warnings = Vec::<String>::new();
    let mut suggestions = Vec::<String>::new();
    let mut contacts = Vec::new();
    let mut support = Vec::new();
    for side in ["L", "R"] {
        let ids: Vec<_> = (0..positions.len())
            .filter(|&i| {
                let b = &rig.bones[rig.joints[i][0] as usize].name;
                b.ends_with(&format!(".{side}")) && (b.starts_with("foot") || b.starts_with("toe"))
            })
            .collect();
        let min = ids
            .iter()
            .map(|&i| positions[i][1])
            .fold(f32::INFINITY, f32::min);
        for &i in &ids {
            if positions[i][1].abs() < 0.004 {
                support.push(positions[i]);
            }
        }
        contacts.push(json!({"side":side,"sole_min_cm":min*100.,"ground_contact":min.abs()<0.004}));
        if min < -0.004 {
            warnings.push(format!("foot_{side}_below_ground"));
            suggestions.push(format!("Inspect {side} sole contact and raise the character or adjust the supporting leg; the sole is more than 4 mm below ground."));
        }
    }
    if support.is_empty() {
        warnings.push("no_foot_ground_contact".into());
        suggestions.push("Review intended support: sitting, jumping and hand-supported poses require other contacts.".into());
    }
    let outside = positions
        .iter()
        .filter(|p| p[0].abs() > 1.2 || p[1] < -0.18 || p[1] > 2.22)
        .count();
    if outside > 0 {
        warnings.push("body_outside_default_front_frame".into());
        suggestions.push("Increase camera span or recenter the posed body.".into());
    }
    let mut centroid = [0.; 3];
    let mut area = 0.;
    let mut degenerate = 0;
    for f in &mesh.triangles {
        let [a, b, c] = f.map(|i| positions[i as usize]);
        let n = crate::scene::cross(sub(b, a), sub(c, a));
        let weight = dot(n, n).sqrt() * 0.5;
        if weight < 1e-12 {
            degenerate += 1;
        }
        area += weight;
        for k in 0..3 {
            centroid[k] += weight * (a[k] + b[k] + c[k]) / 3.;
        }
    }
    if area > 0. {
        for v in &mut centroid {
            *v /= area;
        }
    }
    let support_bounds = if support.is_empty() {
        None
    } else {
        Some([
            support.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min),
            support
                .iter()
                .map(|p| p[0])
                .fold(f32::NEG_INFINITY, f32::max),
            support.iter().map(|p| p[2]).fold(f32::INFINITY, f32::min),
            support
                .iter()
                .map(|p| p[2])
                .fold(f32::NEG_INFINITY, f32::max),
        ])
    };
    let proxy_outside = support_bounds.map(|b| {
        centroid[0] < b[0] || centroid[0] > b[1] || centroid[2] < b[2] || centroid[2] > b[3]
    });
    if proxy_outside == Some(true) {
        warnings.push("surface_centroid_outside_foot_contact_bounds".into());
        suggestions.push("Review supporting feet and lean in the posed view; this surface-centroid proxy cannot establish physical imbalance or account for external supports.".into());
    }
    let mut drift = 0f64;
    for b in &rig.bones {
        if let Some(i) = b.parent {
            let p = &rig.bones[i];
            drift = drift.max((distance(b.posed, p.posed) - distance(b.rest, p.rest)).abs() * 100.);
        }
    }
    if drift > 0.1 {
        warnings.push("skeleton_parent_distance_changed".into());
        suggestions.push("Inspect the pose solver's parent-to-child distances against the bind skeleton before adjusting body proportions.".into());
    }
    let outfit = crate::wardrobe::dress(mesh, mesh.look.outfit, mesh.look.cloth_color);
    let mut inward = 0;
    let mut worst = 0f32;
    let mut neutral_inward = 0;
    let mut neutral_worst = 0f32;
    let mut new_inward = 0;
    let mut worsened_inward = 0;
    let mut worst_change = 0f32;
    for (i, &anchor) in outfit.anchors.iter().enumerate() {
        let garment = rig::skin_point(&rig, anchor, outfit.positions[i]);
        let body = positions[anchor];
        let mut normal = [0.; 3];
        for (&j, &w) in rig.joints[anchor].iter().zip(&rig.weights[anchor]) {
            let n = crate::scene::rotate(rig.bones[j as usize].rotation, mesh.normals[anchor]);
            for k in 0..3 {
                normal[k] += w * n[k];
            }
        }
        let length = dot(normal, normal).sqrt().max(1e-12);
        let offset = dot(sub(garment, body), normal) / length;
        let neutral_normal = mesh.normals[anchor];
        let neutral_offset = dot(
            sub(outfit.positions[i], mesh.positions[anchor]),
            neutral_normal,
        ) / dot(neutral_normal, neutral_normal).sqrt().max(1e-12);
        neutral_worst = neutral_worst.min(neutral_offset);
        if neutral_offset < -0.001 {
            neutral_inward += 1;
        }
        let (new, worsened) = pose_inward_change(neutral_offset, offset);
        new_inward += usize::from(new);
        worsened_inward += usize::from(worsened);
        worst_change = worst_change.min(offset - neutral_offset);
        worst = worst.min(offset);
        if offset < -0.001 {
            inward += 1;
        }
    }
    if new_inward + worsened_inward > 0 {
        warnings.push("garment_anchor_inward_offsets".into());
        suggestions.push(
            format!("Compare this pose with neutral: {new_inward} newly inward and {worsened_inward} already inward garment anchors deteriorated by more than 1 mm. Inspect those regions and adjust pose or skin weights."),
        );
    } else if neutral_inward > 0 {
        suggestions.push(format!("The same shaped body's neutral garment already has {neutral_inward} inward anchor offsets; no additional inward deterioration beyond 1 mm was detected. Inspect neutral fit if these offsets are visibly problematic."));
    }
    let m = measure(mesh);
    let h = m["height_cm"].as_f64().unwrap_or(0.);
    let leg = m["leg_cm"].as_f64().unwrap_or(0.);
    if h > 0. && !(0.25..0.65).contains(&(leg / h)) {
        warnings.push("leg_height_ratio_outside_broad_reference".into());
        suggestions.push("Check intended stylization and leg-length controls; this broad ratio reference is a review prompt, not a medical or aesthetic limit.".into());
    }
    json!({"warnings":warnings,"suggestions":suggestions,"feet":contacts,"frame":{"outside_body_vertices":outside,"front_bounds_m":[-1.2,1.2,-0.18,2.22],"accessories_checked":false},"skeleton":{"max_parent_length_drift_cm":drift,"leg_height_ratio":if h>0. {Some(leg/h)}else{None},"joint_limits":"not assessed: rest-relative rotations alone do not define anatomical joint axes or validated limits"},"stability":{"surface_centroid_m":centroid,"foot_contact_bounds_xz_m":support_bounds,"proxy_outside_bounds":proxy_outside,"method":"area-weighted skin surface centroid projected into foot-contact axis-aligned bounds; not mass COM, support polygon or a dynamics simulation"},"garment":{"tested_vertices":outfit.anchors.len(),"inward_anchor_vertices":inward,"worst_signed_anchor_offset_cm":worst*100.,"neutral_inward_anchor_vertices":neutral_inward,"neutral_worst_signed_anchor_offset_cm":neutral_worst*100.,"pose_new_inward_anchor_vertices":new_inward,"pose_worsened_inward_anchor_vertices":worsened_inward,"worst_pose_offset_change_cm":worst_change*100.,"status":if new_inward+worsened_inward>0 {"pose_deterioration"}else if neutral_inward>0 {"neutral_offsets_present"}else{"no_actionable_inward_offsets"},"method":"Compare each posed garment/body-anchor signed normal offset against the same shaped neutral garment. Raw inward counts use -1 mm; warning requires final inward offset and more than 1 mm deterioration from neutral.","limitations":"Neutral offsets can reflect garment construction or fit and are not confirmed penetration. Local correspondence diagnostic only; no remote triangle intersection, cloth self-collision or collision-free certification. Skin-normal projection changes under blended rotations; delta is not an intersection depth."},"mesh":{"degenerate_triangles":degenerate,"nonfinite_vertices":positions.iter().filter(|p|p.iter().any(|v|!v.is_finite())).count()}})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inward_changes_require_material_deterioration_and_preserve_baseline() {
        assert_eq!(pose_inward_change(-0.004, -0.004), (false, false));
        assert_eq!(pose_inward_change(-0.004, -0.003), (false, false));
        assert_eq!(pose_inward_change(-0.0009, -0.0011), (false, false));
        assert_eq!(pose_inward_change(0.002, -0.002), (true, false));
        assert_eq!(pose_inward_change(-0.004, -0.006), (false, true));
        assert_eq!(pose_inward_change(0.004, 0.001), (false, false));
    }
    #[test]
    fn athletic_outfit_reports_neutral_fit_separately_from_each_pose() {
        let p = crate::geometry::Pack::load().unwrap();
        let mut values=crate::traits::resolve(&json!({"height_cm":178,"build":"lean_athletic","muscularity":0.7,"shoulder":"broad","waist":"narrow","limbs":"long"})).unwrap();
        values.insert("outfit".into(), 2.);
        values.insert("hair_style".into(), 3.);
        let mut m = p.shape(&values).unwrap();
        let neutral = evaluate(&m);
        assert!(
            neutral["garment"]["neutral_inward_anchor_vertices"]
                .as_u64()
                .unwrap()
                > 0
        );
        assert_eq!(neutral["garment"]["pose_new_inward_anchor_vertices"], 0);
        assert_eq!(
            neutral["garment"]["pose_worsened_inward_anchor_vertices"],
            0
        );
        assert!(!neutral["warnings"]
            .as_array()
            .unwrap()
            .contains(&json!("garment_anchor_inward_offsets")));
        for pose in 0..=8 {
            m.look.pose = pose;
            m.look.pose_amount = 1.;
            let result = evaluate(&m);
            let g = &result["garment"];
            assert_eq!(
                g["neutral_inward_anchor_vertices"],
                neutral["garment"]["neutral_inward_anchor_vertices"]
            );
            assert_eq!(
                g["neutral_worst_signed_anchor_offset_cm"],
                neutral["garment"]["neutral_worst_signed_anchor_offset_cm"]
            );
            let changes = g["pose_new_inward_anchor_vertices"].as_u64().unwrap()
                + g["pose_worsened_inward_anchor_vertices"].as_u64().unwrap();
            assert_eq!(
                result["warnings"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("garment_anchor_inward_offsets")),
                changes > 0
            );
            println!(
                "outfit2 pose{pose}: raw={} baseline={} new={} worsened={} delta_cm={}",
                g["inward_anchor_vertices"],
                g["neutral_inward_anchor_vertices"],
                g["pose_new_inward_anchor_vertices"],
                g["pose_worsened_inward_anchor_vertices"],
                g["worst_pose_offset_change_cm"]
            );
        }
    }
    #[test]
    fn extreme_anatomy_grid_has_closed_arm_free_sections() {
        let p = crate::geometry::Pack::load().unwrap();
        for shoulder in [-1., -0.5, 0., 0.5, 1.] {
            for width in [-1., -0.5, 0., 0.5, 1.] {
                let values = BTreeMap::from([
                    ("shoulder_width".into(), shoulder),
                    ("chest_width".into(), width),
                    ("waist_width".into(), width),
                    ("hip_width".into(), width),
                    ("height_cm".into(), if width < 0. { 145. } else { 192. }),
                ]);
                let m = p.shape(&values).unwrap();
                let dimensions = measure(&m);
                for key in ["chest_cm", "waist_cm", "hip_cm", "arm_cm", "leg_cm"] {
                    let v = dimensions[key].as_f64().unwrap_or(f64::NAN);
                    assert!(
                        v.is_finite() && v > 20. && v < 250.,
                        "{shoulder}/{width}/{key}: {dimensions}"
                    );
                }
            }
        }
    }
    #[test]
    fn dimensions_scale_and_pose_invariance() {
        let p = crate::geometry::Pack::load().unwrap();
        let m = p.evaluate(0., 0.).unwrap();
        let a = measure(&m);
        assert!(a["shoulder_cm"].as_f64().unwrap() > 20.);
        for k in ["chest_cm", "waist_cm", "hip_cm"] {
            assert!(
                (30.0..200.0).contains(&a[k].as_f64().unwrap()),
                "{k}: {}",
                a[k]
            );
        }
        let mut scaled = m.clone();
        for v in scaled.source.iter_mut().chain(scaled.positions.iter_mut()) {
            for x in v {
                *x *= 1.5;
            }
        }
        let b = measure(&scaled);
        for k in [
            "height_cm",
            "shoulder_cm",
            "chest_cm",
            "waist_cm",
            "hip_cm",
            "arm_cm",
            "leg_cm",
        ] {
            assert!(
                (b[k].as_f64().unwrap() / a[k].as_f64().unwrap() - 1.5).abs() < 0.001,
                "{k}"
            );
        }
        let mut posed = m.clone();
        posed.look.pose = 3;
        posed.look.pose_amount = 1.;
        assert_eq!(a, measure(&posed));
        assert!(evaluate(&posed)["warnings"].is_array());
    }
}

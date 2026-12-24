//! Deterministic CPU studio previews. Cameras and lighting never fit the edited silhouette.
use crate::geometry::Mesh;

const TILE: usize = 512;
const SS: usize = 2;
const W: usize = TILE * SS;

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(v: [f32; 3]) -> [f32; 3] {
    let l = dot(v, v).sqrt().max(1e-12);
    [v[0] / l, v[1] / l, v[2] / l]
}
fn edge(a: [f32; 3], b: [f32; 3], x: f32, y: f32) -> f32 {
    (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])
}

// One pass of Phong tessellation for the preview. Original vertices stay fixed.
// Only bend a chord between compatible normals. Shared edges get the same midpoint.
fn smooth_preview(mesh: &Mesh, head: bool) -> Mesh {
    let mut out = mesh.clone();
    out.triangles.clear();
    let mut edges = std::collections::HashMap::new();
    let mut midpoint = |a: u32, b: u32| {
        let pair = (a.min(b), a.max(b));
        *edges.entry(pair).or_insert_with(|| {
            let (i, j) = (pair.0 as usize, pair.1 as usize);
            let [p, q] = [mesh.positions[i], mesh.positions[j]];
            let [u, v] = [mesh.normals[i], mesh.normals[j]];
            let delta = std::array::from_fn(|k| q[k] - p[k]);
            let t = if dot(u, v) > 0.7 { 0.125 } else { 0. };
            let x = dot(delta, u) * t;
            let y = dot(delta, v) * t;
            let id = out.positions.len() as u32;
            out.positions.push(std::array::from_fn(|k| {
                (p[k] + q[k]) * 0.5 - u[k] * x + v[k] * y
            }));
            out.normals.push(unit(std::array::from_fn(|k| u[k] + v[k])));
            out.colors.push(std::array::from_fn(|k| {
                (mesh.colors[i][k] + mesh.colors[j][k]) * 0.5
            }));
            id
        })
    };
    for &[a, b, c] in &mesh.triangles {
        if head
            && [a, b, c]
                .iter()
                .all(|&i| mesh.positions[i as usize][1] < mesh.head_center_y - 0.27)
        {
            continue;
        }
        let (ab, bc, ca) = (midpoint(a, b), midpoint(b, c), midpoint(c, a));
        out.triangles
            .extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
    }
    out
}

/// A stable, orthographic front / three-quarter / side / back contact sheet.
pub fn png(mesh: &Mesh, framing: &str) -> Result<Vec<u8>, String> {
    if framing != "body" && framing != "head" {
        return Err("framing must be body or head".into());
    }
    if mesh.positions.is_empty() {
        return Err("cannot preview an empty mesh".into());
    }
    if mesh.positions.iter().flatten().any(|v| !v.is_finite()) {
        return Err("mesh contains non-finite positions".into());
    }
    if mesh.normals.len() != mesh.positions.len()
        || mesh.colors.len() != mesh.positions.len()
        || mesh
            .triangles
            .iter()
            .flatten()
            .any(|&i| i as usize >= mesh.positions.len())
    {
        return Err("Invalid topology or normal count".into());
    }
    let head = framing == "head";
    let eyes = crate::eyes::fit(mesh);
    let mut mesh = smooth_preview(mesh, head);
    let eye_start = mesh.positions.len();
    mesh.positions.extend(eyes.points);
    mesh.normals.extend(eyes.normals);
    mesh.colors.extend(eyes.colors);
    mesh.triangles.extend(
        eyes.triangles
            .iter()
            .map(|f| f.map(|a| a + eye_start as u32)),
    );
    // Baseline asset is meter-scaled, grounded, facing +Z. These are intentionally
    // constants: changing a shape parameter must remain visible at the same scale.
    let (center_y, span) = if head {
        (mesh.head_center_y, 0.44)
    } else {
        (0.96, 2.10)
    };
    let mut output = vec![0u8; TILE * TILE * 4 * 3];
    for (view, angle) in [
        0.0_f32,
        std::f32::consts::FRAC_PI_4,
        std::f32::consts::FRAC_PI_2,
        std::f32::consts::PI,
    ]
    .iter()
    .enumerate()
    {
        let (s, c) = angle.sin_cos();
        let scale = W as f32 / span;
        let mut depth = vec![f32::NEG_INFINITY; W * W];
        let mut shade = vec![[0.0f32; 3]; W * W];
        let projected: Vec<[f32; 3]> = mesh
            .positions
            .iter()
            .map(|p| {
                [
                    (c * p[0] - s * (p[2] - 0.05)) * scale + W as f32 * 0.5,
                    (center_y - p[1]) * scale + W as f32 * 0.5,
                    s * p[0] + c * p[2],
                ]
            })
            .collect();
        let normals: Vec<[f32; 3]> = mesh
            .normals
            .iter()
            .map(|n| unit([c * n[0] - s * n[2], n[1], s * n[0] + c * n[2]]))
            .collect();
        let key = unit([-0.48, 0.62, 0.62]);
        let fill = unit([0.69, 0.12, 0.71]);
        let half = unit([key[0], key[1], key[2] + 1.0]);
        for tri in &mesh.triangles {
            let ids = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            if ids.iter().any(|&i| i >= projected.len()) {
                return Err("mesh triangle index out of bounds".into());
            }
            let [a, b, d] = [projected[ids[0]], projected[ids[1]], projected[ids[2]]];
            let area = edge(a, b, d[0], d[1]);
            if area.abs() < 1e-7 {
                continue;
            }
            let lo_x = a[0].min(b[0]).min(d[0]).floor().max(0.0) as usize;
            let hi_x = a[0].max(b[0]).max(d[0]).ceil().min(W as f32 - 1.0).max(0.0) as usize;
            let lo_y = a[1].min(b[1]).min(d[1]).floor().max(0.0) as usize;
            let hi_y = a[1].max(b[1]).max(d[1]).ceil().min(W as f32 - 1.0).max(0.0) as usize;
            if lo_x >= W || lo_y >= W {
                continue;
            }
            let ns = ids.map(|i| normals[i]);
            let [albedo_a, albedo_b, albedo_c] = ids.map(|i| mesh.colors[i]);
            for y in lo_y..=hi_y {
                for x in lo_x..=hi_x {
                    let px = x as f32 + 0.5;
                    let py = y as f32 + 0.5;
                    let u = edge(b, d, px, py) / area;
                    let v = edge(d, a, px, py) / area;
                    let w = 1.0 - u - v;
                    if u < -1e-5 || v < -1e-5 || w < -1e-5 {
                        continue;
                    }
                    let z = u * a[2] + v * b[2] + w * d[2];
                    let i = y * W + x;
                    if z <= depth[i] {
                        continue;
                    }
                    depth[i] = z;
                    let n = unit([
                        u * ns[0][0] + v * ns[1][0] + w * ns[2][0],
                        u * ns[0][1] + v * ns[1][1] + w * ns[2][1],
                        u * ns[0][2] + v * ns[1][2] + w * ns[2][2],
                    ]);
                    let diffuse = dot(n, key).max(0.0);
                    let soft = dot(n, fill).max(0.0);
                    let pigment: [f32; 3] = std::array::from_fn(|k| {
                        albedo_a[k] * u + albedo_b[k] * v + albedo_c[k] * w
                    });
                    if ids[0] >= eye_start {
                        shade[i] = pigment.map(|channel| channel * (0.77 + 0.23 * diffuse));
                        continue;
                    }
                    let rim = (1.0 - n[2].abs()).powi(3) * (0.35 + 0.65 * n[1].max(0.0));
                    let spec = dot(n, half).max(0.0).powi(32);
                    let light = 0.43 + 0.48 * diffuse + 0.16 * soft + 0.055 * n[1];
                    let bounce = (1.0 - light).max(0.);
                    shade[i] = std::array::from_fn(|k| {
                        pigment[k] * (light + [0.095, 0., -0.03][k] * bounce)
                            + 0.052 * spec
                            + [0.17, 0.16, 0.14][k] * rim
                    });
                }
            }
        }
        let mut rgb = vec![[0.0f32; 3]; W * W];
        let radius = if head { 14 } else { 9 };
        let offsets = [
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ];
        for y in 0..W {
            for x in 0..W {
                let i = y * W + x;
                if depth[i].is_finite() {
                    let mut ao = 0.0;
                    for &(dx, dy) in &offsets {
                        for r in [radius / 2, radius] {
                            let xx = x as i32 + dx * r;
                            let yy = y as i32 + dy * r;
                            if xx < 0 || yy < 0 || xx >= W as i32 || yy >= W as i32 {
                                continue;
                            }
                            let delta = depth[yy as usize * W + xx as usize] - depth[i];
                            if delta > 0.002 && delta < 0.09 {
                                ao += (delta / 0.018).min(1.0) * (1.0 - delta / 0.09);
                            }
                        }
                    }
                    let ambient = 1.0 - 0.025 * ao;
                    rgb[i] = shade[i].map(|v| (v * ambient).clamp(0.0, 1.0));
                } else {
                    let nx = (x as f32 / W as f32 - 0.5) * 2.0;
                    let ny = (y as f32 / W as f32 - 0.5) * 2.0;
                    let vignette = (nx * nx + ny * ny) * 0.012;
                    let floor = (center_y * scale + W as f32 * 0.5) / W as f32;
                    let shadow = if head {
                        0.0
                    } else {
                        0.10 * (-nx * nx / 0.20 - (y as f32 / W as f32 - floor).powi(2) / 0.00038)
                            .exp()
                    };
                    rgb[i] = [
                        0.945 - vignette - shadow,
                        0.928 - vignette - shadow,
                        0.893 - vignette - shadow,
                    ];
                }
            }
        }
        for y in 0..TILE {
            for x in 0..TILE {
                let dest = ((y + (view / 2) * TILE) * TILE * 2 + x + (view % 2) * TILE) * 3;
                for ch in 0..3 {
                    let mut sum = 0.0;
                    for sy in 0..SS {
                        for sx in 0..SS {
                            sum += rgb[(y * SS + sy) * W + x * SS + sx][ch];
                        }
                    }
                    output[dest + ch] =
                        (sum / (SS * SS) as f32 * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
    // Single-pixel hairline separators, with no labels or overlays on the sculpt.
    for p in 0..TILE * 2 {
        for q in [TILE - 1, TILE] {
            for ch in 0..3 {
                output[(p * TILE * 2 + q) * 3 + ch] = [221, 217, 206][ch];
                output[(q * TILE * 2 + p) * 3 + ch] = [221, 217, 206][ch];
            }
        }
    }
    let mut bytes = Vec::new();
    {
        let mut encoder = ::png::Encoder::new(&mut bytes, (TILE * 2) as u32, (TILE * 2) as u32);
        encoder.set_color(::png::ColorType::Rgb);
        encoder.set_depth(::png::BitDepth::Eight);
        encoder.set_compression(::png::Compression::Fast);
        encoder.set_filter(::png::FilterType::Sub);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer
            .write_image_data(&output)
            .map_err(|e| e.to_string())?;
    }
    Ok(bytes)
}

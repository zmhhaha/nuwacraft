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

/// A stable, orthographic front / three-quarter / side / back contact sheet.
pub fn png(mesh: &Mesh, framing: &str) -> Result<Vec<u8>, String> {
    if framing == "clay" {
        return clay(mesh);
    }
    encode(
        &render(mesh, framing, &[0, 45, 90, 180], 2)?,
        TILE * 2,
        TILE * 2,
    )
}

/// Inspection only. Isolate the actual facial geometry from clothing, color,
/// eye direction and expression. The bottom row exercises the neck rig.
fn clay(input: &Mesh) -> Result<Vec<u8>, String> {
    let mut model = input.clone();
    model.look = crate::appearance::Look::default();
    let w = TILE * 3;
    let mut pixels = render(&model, "clay", &[0, 45, 90], 3)?;
    pixels.resize(w * TILE * 2 * 3, 0);
    for (column, (angle, pitch)) in [(-45, 0.), (20, 0.58), (20, -0.58)].into_iter().enumerate() {
        model.look.head_pitch = pitch;
        let tile = render(&model, "clay", &[angle], 1)?;
        for row in 0..TILE {
            let offset = ((row + TILE) * w + column * TILE) * 3;
            pixels[offset..offset + TILE * 3]
                .copy_from_slice(&tile[row * TILE * 3..(row + 1) * TILE * 3]);
        }
    }
    for (i, pixel) in pixels.chunks_exact_mut(3).enumerate() {
        let (x, y) = (i % w, i / w);
        if x == TILE || x == TILE * 2 || y == TILE {
            pixel.copy_from_slice(&[209, 208, 204]);
        }
    }
    encode(&pixels, w, 2 * TILE)
}

fn render(mesh: &Mesh, framing: &str, angles: &[i32], columns: usize) -> Result<Vec<u8>, String> {
    let clay = framing == "clay";
    if !clay && framing != "body" && framing != "head" {
        return Err("framing must be body, head or clay".into());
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
    let head = framing == "head" || clay;
    let scene = crate::scene::Scene::new(mesh, false);
    let eye_start = scene.start("eyes");
    let hair_start = scene.start("hair");
    let garment_start = scene.start("garment");
    let mesh = scene.posed();
    let crown = mesh.positions[881];
    let pitch = (mesh.look.head_pitch * 35.).to_radians();
    let (center_y, span) = if clay {
        (
            crown[1] - (0.121 * pitch.cos() - 0.008 * pitch.sin()) * mesh.scale as f32,
            0.303 * mesh.scale as f32,
        )
    } else if head {
        (crown[1] - 0.122 * mesh.scale as f32, 0.44)
    } else {
        (1.02, 2.4)
    };
    let center_x = if head { crown[0] } else { 0. };
    let center_z = if clay {
        crown[2] - (0.008 * pitch.cos() + 0.121 * pitch.sin()) * mesh.scale as f32
    } else if head {
        crown[2] - 0.0196 * mesh.scale as f32
    } else {
        0.
    };
    let rows = angles.len().div_ceil(columns);
    let width = TILE * columns;
    let height = TILE * rows;
    let mut output = vec![0u8; width * height * 3];
    for (view, angle) in angles.iter().enumerate() {
        let (s, c) = (*angle as f32).to_radians().sin_cos();
        let scale = W as f32 / span;
        let mut depth = vec![f32::NEG_INFINITY; W * W];
        let mut shade = vec![[0.0f32; 3]; W * W];
        let projected: Vec<[f32; 3]> = mesh
            .positions
            .iter()
            .map(|p| {
                [
                    (c * (p[0] - center_x) - s * (p[2] - center_z)) * scale + W as f32 * 0.5,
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
        let key = if clay {
            unit([-0.58, 0.74, 0.48])
        } else {
            unit([-0.48, 0.62, 0.62])
        };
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
                    if clay {
                        let edge = (1.0 - n[2].abs()).powi(3);
                        let diffuse = ((dot(n, key) + 0.21) / 1.21).max(0.);
                        let gloss = dot(n, half).max(0.).powi(17);
                        let light = 0.28
                            + 0.47 * diffuse
                            + 0.115 * soft
                            + 0.026 * n[1]
                            + 0.12 * edge
                            + 0.082 * gloss;
                        shade[i] = [light * 1.025, light * 1.005, light * 0.972];
                        continue;
                    }
                    let pigment: [f32; 3] = std::array::from_fn(|k| {
                        albedo_a[k] * u + albedo_b[k] * v + albedo_c[k] * w
                    });
                    if ids[0] >= hair_start && ids[0] < garment_start {
                        let gloss = dot(n, half).max(0.).powi(21);
                        let edge = (1. - n[2].abs()).powi(3) * n[1].max(0.);
                        shade[i] = pigment.map(|channel| {
                            channel * (0.50 + 0.58 * diffuse + 0.16 * soft)
                                + 0.055 * gloss
                                + 0.10 * edge
                        });
                        continue;
                    }
                    if ids[0] >= eye_start && ids[0] < garment_start {
                        shade[i] = pigment.map(|channel| channel * (0.77 + 0.23 * diffuse));
                        continue;
                    }
                    let rim = (1.0 - n[2].abs()).powi(3) * (0.35 + 0.65 * n[1].max(0.0));
                    let spec = dot(n, half).max(0.0).powi(32);
                    let softness = mesh.look.skin_softness;
                    let light = 0.50
                        + 0.42 * diffuse
                        + 0.14 * soft
                        + 0.035 * n[1]
                        + softness * 0.044 * (1. - diffuse);
                    let bounce = (1.0 - light).max(0.);
                    shade[i] = std::array::from_fn(|k| {
                        pigment[k] * (light + [0.13, 0.01, -0.02][k] * bounce)
                            + (0.035 - 0.017 * softness) * spec
                            + [0.115, 0.105, 0.09][k] * rim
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
                    let ambient = 1.0 - (if clay { 0.047 } else { 0.025 }) * ao;
                    rgb[i] = shade[i].map(|v| (v * ambient).clamp(0.0, 1.0));
                } else {
                    let nx = (x as f32 / W as f32 - 0.5) * 2.0;
                    let ny = (y as f32 / W as f32 - 0.5) * 2.0;
                    if clay {
                        let paper = 0.952 - 0.026 * (nx * nx + ny * ny) - 0.022 * ny;
                        rgb[i] = [paper, paper - 0.002, paper - 0.013];
                        continue;
                    }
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
                let dest =
                    ((y + (view / columns) * TILE) * width + x + (view % columns) * TILE) * 3;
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
    if columns == 2 && rows == 2 {
        for p in 0..TILE * 2 {
            for q in [TILE - 1, TILE] {
                for ch in 0..3 {
                    output[(p * TILE * 2 + q) * 3 + ch] = [221, 217, 206][ch];
                    output[(q * TILE * 2 + p) * 3 + ch] = [221, 217, 206][ch];
                }
            }
        }
    }
    Ok(output)
}

/// Compare up to nine characters with identical orthographic scale and studio lighting.
/// Cells are rendered sequentially, keeping supersampling memory independent of count.
pub fn grid(meshes: &[Mesh], framing: &str, angle: i32) -> Result<Vec<u8>, String> {
    if !(1..=9).contains(&meshes.len()) {
        return Err("grid requires 1..9 meshes".into());
    }
    if framing != "body" && framing != "head" {
        return Err("framing must be body or head".into());
    }
    if ![0, 45, 90, 180].contains(&angle) {
        return Err("angle must be 0, 45, 90 or 180".into());
    }
    let columns = match meshes.len() {
        1 => 1,
        2 | 4 => 2,
        _ => 3,
    };
    let rows = meshes.len().div_ceil(columns);
    const GAP: usize = 20;
    const FOOTER: usize = 40;
    let cell_height = TILE + FOOTER;
    let width = columns * TILE + (columns + 1) * GAP;
    let height = rows * cell_height + (rows + 1) * GAP;
    let mut output = vec![0u8; width * height * 3];
    for pixel in output.chunks_exact_mut(3) {
        pixel.copy_from_slice(&[228, 224, 216]);
    }
    // Small, crisp numerals sit in a dedicated caption strip, outside the render.
    const DIGITS: [[u8; 7]; 9] = [
        [4, 12, 4, 4, 4, 4, 14],
        [14, 17, 1, 2, 4, 8, 31],
        [30, 1, 1, 14, 1, 1, 30],
        [2, 6, 10, 18, 31, 2, 2],
        [31, 16, 16, 30, 1, 1, 30],
        [14, 16, 16, 30, 17, 17, 14],
        [31, 1, 2, 4, 8, 8, 8],
        [14, 17, 17, 14, 17, 17, 14],
        [14, 17, 17, 15, 1, 1, 14],
    ];
    for (index, mesh) in meshes.iter().enumerate() {
        let tile = render(mesh, framing, &[angle], 1)?;
        let left = GAP + (index % columns) * (TILE + GAP);
        let top = GAP + (index / columns) * (cell_height + GAP);
        for y in 0..cell_height {
            let dest = ((top + y) * width + left) * 3;
            if y < TILE {
                output[dest..dest + TILE * 3]
                    .copy_from_slice(&tile[y * TILE * 3..(y + 1) * TILE * 3]);
            } else {
                for pixel in output[dest..dest + TILE * 3].chunks_exact_mut(3) {
                    pixel.copy_from_slice(&[246, 243, 237]);
                }
            }
        }
        for (y, bits) in DIGITS[index].iter().enumerate() {
            for x in 0..5 {
                if bits & (1 << (4 - x)) != 0 {
                    for dy in 0..3 {
                        for dx in 0..3 {
                            let px = left + (TILE - 15) / 2 + x * 3 + dx;
                            let py = top + TILE + 9 + y * 3 + dy;
                            let dest = (py * width + px) * 3;
                            output[dest..dest + 3].copy_from_slice(&[73, 68, 60]);
                        }
                    }
                }
            }
        }
    }
    encode(&output, width, height)
}

fn encode(output: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    {
        let mut encoder = ::png::Encoder::new(&mut bytes, width as u32, height as u32);
        encoder.set_color(::png::ColorType::Rgb);
        encoder.set_depth(::png::BitDepth::Eight);
        encoder.set_compression(::png::Compression::Fast);
        encoder.set_filter(::png::FilterType::Sub);
        encoder
            .write_header()
            .map_err(|e| e.to_string())?
            .write_image_data(output)
            .map_err(|e| e.to_string())?;
    }
    Ok(bytes)
}

#[cfg(test)]
mod grid_tests {
    use super::*;

    #[test]
    fn grid_bounds_and_dimensions() {
        assert!(grid(&[], "body", 0).is_err());
        let mesh = crate::geometry::Pack::load()
            .unwrap()
            .evaluate(0., 0.)
            .unwrap();
        assert!(grid(std::slice::from_ref(&mesh), "body", 12).is_err());
        assert!(grid(std::slice::from_ref(&mesh), "invalid", 0).is_err());
        assert!(grid(&vec![mesh.clone(); 10], "body", 0).is_err());
        for count in [1, 9] {
            let meshes = vec![mesh.clone(); count];
            let bytes = grid(&meshes, "body", 0).unwrap();
            let decoder = ::png::Decoder::new(std::io::Cursor::new(&bytes));
            let reader = decoder.read_info().unwrap();
            assert_eq!(reader.info().width, if count == 1 { 552 } else { 1616 });
            assert_eq!(reader.info().height, if count == 1 { 592 } else { 1736 });
        }
        for (count, framing, angle) in [(2, "head", 45), (3, "body", 90), (4, "body", 180)] {
            let bytes = grid(&vec![mesh.clone(); count], framing, angle).unwrap();
            let decoder = ::png::Decoder::new(std::io::Cursor::new(&bytes));
            let reader = decoder.read_info().unwrap();
            assert_eq!(reader.info().width, if count == 3 { 1616 } else { 1084 });
            assert_eq!(reader.info().height, if count == 4 { 1164 } else { 592 });
        }
    }
}

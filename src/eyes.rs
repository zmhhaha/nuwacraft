//! A shallow, two-sided ocular surface bounded by the inner lid loops.
//! These 0-based indices refer to the pinned, ordered 13,380-vertex body.
//! Binding to the evaluated lids keeps every sample linear in the target deltas.
use crate::geometry::Mesh;

type Point = [f32; 3];
pub struct Eyes {
    pub points: Vec<Point>,
    pub normals: Vec<Point>,
    pub colors: Vec<Point>,
    pub triangles: Vec<[u32; 3]>,
}

// Stations from the tear duct to the outer corner.
const TOP: [usize; 10] = [7769, 7768, 7772, 7767, 7766, 7765, 7748, 7747, 7749, 7750];
const BOTTOM: [usize; 10] = [7770, 7771, 7771, 7764, 7763, 7762, 7761, 7760, 7759, 7758];
const COLS: usize = 72;
const ROWS: usize = 24;

fn color(x: f32, y: f32) -> Point {
    // A dark limbal ring around a green-grey iris, with a small studio catchlight.
    let r = x.hypot(y);
    let light = 1.0 - (y + 0.8).max(0.0) * 0.12;
    if (x + 0.29).hypot(y - 0.25) < 0.14 {
        return [0.95, 0.99, 0.96];
    }
    if r < 0.47 {
        return [0.07, 0.12, 0.12];
    }
    if r < 0.91 {
        return [0.23 - 0.06 * y, 0.39 - 0.10 * y, 0.34 - 0.08 * y];
    }
    if r < 1.03 {
        return [0.13, 0.22, 0.21];
    }
    [0.86 * light, 0.91 * light, 0.84 * light]
}
pub fn fit(mesh: &Mesh) -> Eyes {
    let mut e = Eyes {
        points: vec![],
        normals: vec![],
        colors: vec![],
        triangles: vec![],
    };
    // A narrow rim extends under the eyelids so the depth test clips the opening.
    let upper = [TOP.as_slice(), &[7751, 7752, 7753]].concat();
    let lower = [BOTTOM.as_slice(), &[7757, 7756, 7755]].concat();
    for (offset, sign) in [(0usize, 1.0f32), (6692, -1.)] {
        let start = e.points.len() as u32;
        for i in 0..=COLS {
            let q = i as f32 * 12. / COLS as f32;
            let k = (q as usize).min(11);
            let f = q - k as f32;
            let sample = |ids: &[usize]| -> Point {
                let a = mesh.positions[ids[k] - offset];
                let b = mesh.positions[ids[k + 1] - offset];
                std::array::from_fn(|j| a[j] + (b[j] - a[j]) * f)
            };
            let up = sample(&upper);
            let down = sample(&lower);
            // The stations are not evenly spaced. Use their neutral coordinates
            // for the iris, rather than assigning a uniform texture coordinate.
            let ref_x = [
                0.206, 0.210, 0.212, 0.219, 0.239, 0.274, 0.311, 0.350, 0.381, 0.404, 0.422, 0.431,
                0.434,
            ];
            let x = ref_x[k] + (ref_x[k + 1] - ref_x[k]) * f;
            for j in 0..=ROWS {
                let t = 1.09 * j as f32 / ROWS as f32 - 0.045;
                let mut p: Point = std::array::from_fn(|a| down[a] + t * (up[a] - down[a]));
                let bulge = (1. - ((x - 0.314_f32) / 0.118).powi(2)).max(0.);
                p[2] += (0.00024 + 0.00068 * bulge * (4. * t * (1. - t))) * mesh.scale as f32;
                e.points.push(p);
                let nx = sign * (x - 0.306) / 0.17;
                let ny = (t - 0.5) * 0.58;
                e.normals
                    .push([nx, ny, (1. - nx * nx - ny * ny).max(0.).sqrt()]);
                e.colors
                    .push(color(sign * (x - 0.309) / 0.06, (t - 0.63) * 1.48));
                if i < COLS && j < ROWS {
                    let a = start + (i * (ROWS + 1) + j) as u32;
                    let b = a + ROWS as u32 + 1;
                    for mut tri in [[a, b, b + 1], [a, b + 1, a + 1]] {
                        if offset != 0 {
                            tri.swap(1, 2);
                        }
                        e.triangles.push(tri);
                    }
                }
            }
        }
    }
    e
}

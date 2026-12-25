//! Original sculpted hair in a head-local millimetre frame. The template
//! includes a displacement for volume and one pigment weight per vertex.
//! Both the CLI and the offline editor fit these same guides to each head.
use crate::geometry::Mesh;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;
type V = [f32; 3];

fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: V, f: f32) -> V {
    a.map(|x| x * f)
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(v: V) -> V {
    mul(v, 1. / dot(v, v).sqrt().max(1e-10))
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn smooth(v: f32) -> f32 {
    let x = v.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
fn bell(x: f32) -> f32 {
    (-x * x).exp()
}

#[derive(Default)]
pub struct Template {
    // Local position, displacement, normal, pigment weight.
    pub samples: Vec<[f32; 10]>,
    pub triangles: Vec<[u32; 3]>,
}
#[derive(Default)]
pub struct Hair {
    pub positions: Vec<V>,
    pub normals: Vec<V>,
    pub colors: Vec<V>,
    pub triangles: Vec<[u32; 3]>,
}

struct Sample {
    p: V,
    d: V,
    n: V,
    s: f32,
}
impl Template {
    // Periodic cross sections. Use smooth guide normals to keep the finest
    // strand relief legible even when the whole head occupies only 200 pixels.
    fn sweep(&mut self, around: usize, along: usize, sample: impl Fn(f32, f32) -> Sample) {
        let start = self.samples.len() as u32;
        for j in 0..=along {
            for i in 0..around {
                let Sample { p, d, n, s } =
                    sample(TAU * i as f32 / around as f32, j as f32 / along as f32);
                self.samples
                    .push([p[0], p[1], p[2], d[0], d[1], d[2], n[0], n[1], n[2], s]);
            }
        }
        for j in 0..along {
            for i in 0..around {
                let a = start + (j * around + i) as u32;
                let b = start + (j * around + (i + 1) % around) as u32;
                let c = a + around as u32;
                let d = b + around as u32;
                for mut tri in [[a, c, b], [b, c, d]] {
                    let [p, q, r] = tri.map(|idx| self.samples[idx as usize]);
                    let pos = |v: [f32; 10]| [v[0], v[1], v[2]];
                    if dot(
                        cross(sub(pos(q), pos(p)), sub(pos(r), pos(p))),
                        [p[6], p[7], p[8]],
                    ) < 0.
                    {
                        tri.swap(1, 2);
                    }
                    self.triangles.push(tri);
                }
            }
        }
    }
    fn scalp(&mut self, style: u8) {
        // Angle from the forehead, distance below crown. Leave a recess behind
        // the temples to make room for the pinna and a lower line at the nape.
        const HAIRLINE: [(f32, f32); 15] = [
            (0., 50.),
            (0.26, 46.),
            (0.53, 50.),
            (0.76, 61.),
            (0.91, 81.),
            (1.04, 94.),
            (1.18, 124.),
            (1.29, 115.),
            (1.43, 100.),
            (1.57, 99.),
            (1.80, 110.),
            (2.01, 149.),
            (2.29, 166.),
            (2.68, 175.),
            (PI, 180.),
        ];
        self.sweep(192, 40, |a, t| {
            let (sn, cs) = a.sin_cos();
            let az = a.min(TAU - a);
            let pair = HAIRLINE
                .windows(2)
                .find(|v| az <= v[1].0)
                .unwrap_or(&HAIRLINE[13..]);
            let [(a0, h0), (a1, h1)] = [pair[0], pair[1]];
            let front = cs.max(0.);
            let lift = match style {
                1 => 17.,
                2 => 11.,
                _ => 10.,
            };
            let fringe = if style == 3 {
                4.0 * (a * 16. + 0.7).sin() + 1.7 * (a * 32.).sin()
            } else {
                0.65 * (a * 25.).sin() + 0.24 * (a * 53.).sin()
            };
            let line = h0
                + (h1 - h0) * smooth((az - a0) / (a1 - a0))
                + fringe * front
                + if style == 1 {
                    9. * front - 7. * sn * front
                } else {
                    0.
                };
            let phi = (1. - line / 100.).acos() * t.max(0.0005);
            let (r, c) = phi.sin_cos();
            let h = 100. * (1. - c);
            // The neutral cranium is flatter at the crown and has a longer nape
            // than a sphere. Fit independent lateral, frontal and back profiles.
            let x = sn * (75. + 8. * c + 4. * c * c) * r;
            let z = 53.
                + 16.6 * bell(h / 14.)
                + cs * r
                    * (if cs > 0. {
                        100. + 3. * c
                    } else {
                        99. + 15. * c - 14. * c * c
                    })
                - smooth((h - 125.) / 52.) * 14.;
            let up = unit([x / 72., c, (z - 53.) / 102.]);
            let wave = match style {
                1 => a - 0.60 * (1. - t),
                2 => a + 0.12 * (PI * t).sin() + 0.18 * (1. - t),
                _ => a + 0.24 * (1. - t),
            };
            let phase = wave * if style == 3 { 41. } else { 27. } + 0.6 * (wave * 7.).sin();
            let strand =
                phase.cos() * 0.58 + (phase * 2.0).cos() * 0.22 + (phase * 3.0).sin() * 0.2;
            let wavelet = (wave * 77. + 2.0 * (wave * 9.).cos()).sin();
            let fade = smooth(t / 0.22);
            let edge = smooth((1. - t) / 0.13);
            let swell = if style == 1 {
                4. * (-sn).max(0.) * front * smooth(t / 0.42)
            } else {
                0.
            };
            let relief = (strand * 1.6 + wavelet * 0.38) * fade;
            // Keep the grooves above the flatter occipital crown even with
            // minimal volume. Taper the extra clearance before the hairline.
            let crown = 3.6 * bell((h - 13.) / 18.) * smooth((-cs + 0.05) / 0.7) * smooth(h / 5.);
            let thickness = (lift * (0.61 + 0.39 * c.max(0.)) + swell + relief + crown) * edge
                - 3.1 * (1. - edge);
            let tangent = unit([cs, 0., -sn]);
            let n = unit(add(
                up,
                mul(tangent, (phase.sin() * 0.14 + 0.035 * wavelet) * fade),
            ));
            let p = add([x, -h, z], mul(up, thickness));
            let d = mul(up, edge * (2.0 + lift * 0.31) * (0.65 + 0.35 * c.max(0.)));
            let s = (0.95 + fade * (0.19 * strand + 0.135 * wavelet) + 0.055 * (wave * 13.).sin())
                * (0.8 + 0.2 * edge);
            Sample { p, d, n, s }
        });
    }
    // Tapered cubic locks. The wide axis follows the silhouette and the
    // narrow axis follows the outward guide, giving each lock a rounded ridge.
    fn lock(&mut self, g: [V; 4], out: V, width: f32, depth: f32, pigment: f32) {
        let curve = |t: f32| {
            let u = 1. - t;
            add(
                add(mul(g[0], u * u * u), mul(g[1], 3. * t * u * u)),
                add(mul(g[2], 3. * t * t * u), mul(g[3], t * t * t)),
            )
        };
        self.sweep(if width > 5. { 16 } else { 8 }, 22, |a, t| {
            let center = curve(t);
            let dir = unit(sub(curve(t + 0.001), curve(t - 0.001)));
            let side = unit(cross(dir, out));
            let normal = unit(cross(side, dir));
            let (sa, ca) = a.sin_cos();
            let size = (0.035 + 0.965 * (PI * (0.13 + t * 0.87)).sin().max(0.).powf(0.8))
                * (1. - t * 0.24);
            let radial = add(mul(side, sa * width), mul(normal, depth * ca));
            let p = add(center, mul(radial, size));
            let d = add(mul(normal, 3. * size), mul(radial, 0.25 * size));
            let n = unit(add(mul(side, sa * depth), mul(normal, ca * width)));
            let s = pigment
                * (0.87 + 0.10 * (a * 5. + 3. * t).sin() + 0.085 * (a * 3.).cos() + 0.21 * size);
            Sample { p, d, n, s }
        });
    }
    fn swept(&mut self) {
        // Layer the long side of the part across the forehead.
        for i in 0..8 {
            let f = i as f32 / 7.;
            self.lock(
                [
                    [26. - 9. * f, -42. + 39. * f, 129. - 51. * f],
                    [7. - 40. * f, -72. + 103. * f, 175. - 50. * f],
                    [-65. - 20. * f, -58. + 50. * f, 151. - 52. * f],
                    [-76. + 7. * f, -109. + 45. * f, 69. - 55. * f],
                ],
                [0., 0.16 + f, 1.],
                10. + 7. * f,
                6. + 2. * f,
                1.02 + 0.1 * (i as f32 * 2.7).cos(),
            );
        }
        for i in 0..5 {
            let f = i as f32 / 4.;
            self.lock(
                [
                    [17. + 7. * f, -38. + 33. * f, 123. - 40. * f],
                    [58. + 10. * f, -20. + 24. * f, 163. - 49. * f],
                    [76. + 8. * f, -68. + 38. * f, 105. - 29. * f],
                    [70., -114. + 33. * f, 62. - 48. * f],
                ],
                [0.45, 0.2 + f, 1.],
                11. + 3. * f,
                6.,
                0.98,
            );
        }
        self.lock(
            [
                [20., -47., 139.],
                [-10., -82., 169.],
                [-63., -65., 142.],
                [-68., -128., 102.],
            ],
            [0., 0., 1.],
            3.4,
            1.8,
            1.12,
        );
        for sign in [-1., 1.] {
            self.lock(
                [
                    [sign * 65., -67., 88.],
                    [sign * 86., -57., 73.],
                    [sign * 81., -132., 68.],
                    [sign * 65., -166., 86.],
                ],
                [sign, 0., 0.7],
                9.,
                5.,
                0.92,
            );
            self.lock(
                [
                    [sign * 56., -68., 104.],
                    [sign * 80., -85., 95.],
                    [sign * 64., -138., 95.],
                    [sign * 73., -151., 96.],
                ],
                [sign, 0., 0.6],
                2.3,
                1.6,
                1.,
            );
        }
    }
    fn chignon(&mut self) {
        // Twisted high knot, offset behind the crown. End caps are buried in
        // the gathered hair and the recessed spiral at the top.
        self.sweep(128, 32, |a, t| {
            let b = (t - 0.50) * PI * 0.998;
            let (sa, ca) = a.sin_cos();
            let (sb, cb) = b.sin_cos();
            let w = a * 12. + 8. * t + 0.7 * (3. * a).cos();
            let ridge = 1.7 * w.cos() + 0.47 * (w * 3.).sin();
            let p = [
                (40. + ridge) * cb * sa,
                13. + sb * 32. + 4. * sa * cb - 9. * bell(cb / 0.27),
                (36. + ridge) * cb * ca + 9. - 16. * sb,
            ];
            let n = unit([
                sa * cb + 0.14 * ca * w.sin(),
                sb + 0.34 * cb * ca,
                ca * cb - 0.14 * sa * w.sin(),
            ]);
            let d = [7. * cb * sa, 5. + 5. * sb, 7. * cb * ca];
            Sample {
                p,
                d,
                n,
                s: 0.98 + 0.15 * w.cos() + 0.12 * (w * 4.).sin(),
            }
        });
        for side in [-1., 1.] {
            for i in 0..3 {
                let j = i as f32;
                self.lock(
                    [
                        [side * (60. + j * 5.), -58. - 6. * j, 111. - 8. * j],
                        [side * (81. + j * 5.), -100., 99. - j * 7.],
                        [side * (69. + j * 4.), -133. - j * 7., 96. - j * 11.],
                        [side * (72. + j * 3.), -162. - j * 6., 94. - j * 13.],
                    ],
                    [side, 0., 0.7],
                    if i == 1 { 3.8 } else { 1.2 },
                    1.5,
                    1.,
                );
            }
        }
    }
    fn ponytail(&mut self) {
        // A gathered high tail first clears the occiput, then falls behind the
        // nape. The entire guide is head-bound, like the existing chignon.
        self.sweep(72, 48, |a, t| {
            let (sa, ca) = a.sin_cos();
            let curl = (t * PI * 1.35).sin();
            let center = [
                12. * curl * t,
                -36. - 265. * t,
                -35. - 57. * smooth(t / 0.30) + 17. * t * t,
            ];
            let size = (0.48 + 0.70 * (PI * t).sin().max(0.).powf(0.65))
                * (1. - 0.94 * smooth((t - 0.72) / 0.28));
            let phase = a * 19. + 4. * t + 0.5 * (a * 7.).sin();
            let ridge = 1.0 + 0.055 * phase.cos() + 0.018 * (phase * 3.).sin();
            let p = add(
                center,
                [
                    sa * 22. * size * ridge,
                    ca * 5. * size,
                    ca * 16. * size * ridge,
                ],
            );
            let n = unit([sa, -0.16 * ca, ca * 1.4]);
            let d = [sa * 4. * size, 0., ca * 3. * size];
            Sample {
                p,
                n,
                d,
                s: 0.94 + 0.11 * phase.cos() + 0.05 * (phase * 3.).sin(),
            }
        });
        // Fine face-framing locks keep the gathered outline from looking cut out.
        for side in [-1., 1.] {
            self.lock(
                [
                    [side * 61., -65., 104.],
                    [side * 82., -86., 106.],
                    [side * 73., -139., 101.],
                    [side * 67., -174., 99.],
                ],
                [side, 0., 0.6],
                2.4,
                1.5,
                1.05,
            );
        }
    }
    fn crop(&mut self) {
        for i in 0..15 {
            let k = i as f32 - 7.;
            let f = k / 7.;
            let x = 7.3 * k;
            let z = 132. - 17. * f * f;
            let sway = (k * 1.72).sin();
            self.lock(
                [
                    [x - 18., -7. - f * f * 30., 66. - 24. * f * f],
                    [x - 5., 12. - f * f * 37., 122. - 15. * f * f],
                    [x + 14. + sway * 7., -4. - f * f * 23., z + 28.],
                    [x + 8., -38. - sway * 6. - 10. * f * f, z + 9.],
                ],
                [f * 0.55, 0.60, 1.],
                8.,
                4.3,
                1. + 0.14 * sway,
            );
        }
    }
}
pub fn template(style: u8) -> &'static Template {
    static SET: [OnceLock<Template>; 5] = [const { OnceLock::new() }; 5];
    SET[style as usize].get_or_init(|| {
        let mut t = Template::default();
        if style != 0 {
            t.scalp(style);
        }
        match style {
            1 => t.swept(),
            2 => t.chignon(),
            3 => t.crop(),
            4 => t.ponytail(),
            _ => (),
        }
        t
    })
}

// Measure the head *after* evaluating all shape targets. Hair is never used
// to determine stature or the ground plane.
pub fn fit(mesh: &Mesh) -> Hair {
    let look = mesh.look;
    let source = template(look.hair_style);
    let mut h = Hair {
        triangles: source.triangles.clone(),
        ..Hair::default()
    };
    let scale = mesh.scale as f32 * 0.001;
    let width = mesh.positions[7702][0] / (75.21 * scale);
    let front = mesh.positions[251][2] / scale - 147.27;
    let back = mesh.positions[962][2] / scale + 39.1;
    let color = look.hair_color;
    let tint = if color < 0. {
        [
            0.205 + 0.125 * color,
            0.134 + 0.068 * color,
            0.101 + 0.027 * color,
        ]
    } else {
        [
            0.205 + 0.285 * color,
            0.134 + 0.137 * color,
            0.101 + 0.051 * color,
        ]
    };
    for v in &source.samples {
        let [x, y, z]: V = std::array::from_fn(|i| v[i] + look.hair_volume * v[i + 3]);
        let depth = z + front * smooth((z - 62.) / 70.) + back * smooth((49. - z) / 70.);
        h.positions.push([
            x * scale * width,
            mesh.positions[881][1] + y * scale,
            depth * scale,
        ]);
        h.normals.push(unit([v[6] / width, v[7], v[8]]));
        h.colors.push(mul(tint, v[9]));
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hair_preserves_reference_mesh_and_fits_the_crown() {
        let pack = crate::geometry::Pack::load().unwrap();
        let base = pack.evaluate(0., 0.).unwrap();
        assert!(fit(&base).positions.is_empty());
        for style in 1..=4 {
            let mut m = base.clone();
            m.look.hair_style = style;
            let h = fit(&m);
            assert!(h
                .triangles
                .iter()
                .flatten()
                .all(|&id| (id as usize) < h.positions.len()));
            assert!(h.normals.iter().all(|&n| (dot(n, n) - 1.).abs() < 1e-4));
            let crown = m.positions[881][1];
            assert!(h
                .positions
                .iter()
                .all(
                    |p| (crown - if style == 4 { 0.33 } else { 0.22 }..crown + 0.07)
                        .contains(&p[1])
                ));
            assert!(h.positions.iter().any(|p| p[1] > crown + 0.005));
            assert!(h.colors.iter().flatten().all(|c| (0.0..=1.0).contains(c)));
        }
    }
}

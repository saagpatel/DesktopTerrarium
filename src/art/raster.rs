//! A small software renderer for the terrarium's grown things.
//!
//! Meshes are drawn orthographically into a depth buffer at three times the
//! wanted size, lit by one soft key light, a sky fill and a little light
//! passing through thin leaves, then averaged down. Shadows come from a second
//! depth pass seen from the light. It runs only when a plant has visibly grown,
//! never once a frame.

use super::math::Vec3;

/// Supersampling factor per axis.
const SAMPLES: usize = 3;
const SHADOW_SIZE: usize = 512;

#[derive(Clone, Copy)]
pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    /// Linear-light surface color.
    pub color: Vec3,
    /// 0 = buried and dark, 1 = open to the sky.
    pub openness: f32,
}

#[derive(Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub triangles: Vec<[u32; 3]>,
}

impl Mesh {
    /// Adds a grid of `columns` by `rows` vertices, given row by row. Both have to be 2 or more.
    /// Normals are taken from the finished surface.
    pub fn add_grid(
        &mut self,
        columns: usize,
        rows: usize,
        mut point: impl FnMut(f32, f32) -> (Vec3, Vec3, f32),
    ) {
        assert!(columns > 1 && rows > 1, "a grid needs two rows and columns");
        let base = self.vertices.len() as u32;
        for row in 0..rows {
            for column in 0..columns {
                let u = column as f32 / (columns - 1) as f32;
                let v = row as f32 / (rows - 1) as f32;
                let (position, color, openness) = point(u, v);
                self.vertices.push(Vertex {
                    position,
                    normal: Vec3::ZERO,
                    color,
                    openness,
                });
            }
        }
        let at = |column: usize, row: usize| base + (row * columns + column) as u32;
        for row in 0..rows - 1 {
            for column in 0..columns - 1 {
                let (a, b) = (at(column, row), at(column + 1, row));
                let (c, d) = (at(column, row + 1), at(column + 1, row + 1));
                for triangle in [[a, b, d], [a, d, c]] {
                    let [p, q, r] = triangle.map(|i| self.vertices[i as usize].position);
                    let face = (q - p).cross(r - p);
                    for i in triangle {
                        self.vertices[i as usize].normal += face;
                    }
                    self.triangles.push(triangle);
                }
            }
        }
    }
}

/// Straight-alpha sRGB pixels, row by row from the top.
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

pub struct View {
    pub width: usize,
    pub height: usize,
    /// How far above the horizon the viewer looks from, in radians.
    pub elevation: f32,
    /// Pixels per world unit.
    pub scale: f32,
    /// Where the world origin lands, as fractions of width and height.
    pub origin: (f32, f32),
    /// How dark a shadow the mesh throws on the ground plane, 0 for none.
    pub ground_shadow: f32,
}

struct Axes {
    right: Vec3,
    up: Vec3,
    /// From the scene towards the viewer (or the light).
    towards: Vec3,
}

impl Axes {
    fn looking_from(towards: Vec3) -> Self {
        let towards = towards.normalize();
        // Seen from straight above there is no sideways to work out: then it is X, as for the viewer.
        let sideways = Vec3::Z.cross(towards);
        let right = if sideways.length() > 1e-4 {
            sideways.normalize()
        } else {
            Vec3::X
        };
        Self {
            right,
            up: towards.cross(right),
            towards,
        }
    }
    fn project(&self, p: Vec3) -> Vec3 {
        Vec3::new(p.dot(self.right), p.dot(self.up), p.dot(self.towards))
    }
}

/// Calls `pixel(index, depth, weights)` for every sample a triangle covers.
fn fill_triangle(
    points: [Vec3; 3],
    width: usize,
    height: usize,
    mut pixel: impl FnMut(usize, f32, [f32; 3]),
) {
    let [a, b, c] = points;
    let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    if area.abs() < 1e-9 {
        return;
    }
    let low = a.min(b).min(c);
    let high = a.max(b).max(c);
    if high.x < 0.0 || high.y < 0.0 {
        return;
    }
    let (x0, y0) = (low.x.max(0.0) as usize, low.y.max(0.0) as usize);
    let (x1, y1) = (
        (high.x as usize + 1).min(width),
        (high.y as usize + 1).min(height),
    );
    for y in y0..y1 {
        for x in x0..x1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let wa = ((b.x - px) * (c.y - py) - (b.y - py) * (c.x - px)) / area;
            let wb = ((c.x - px) * (a.y - py) - (c.y - py) * (a.x - px)) / area;
            let wc = 1.0 - wa - wb;
            // Rounding must not leave a sample on a shared edge out of both triangles.
            if wa >= -1e-5 && wb >= -1e-5 && wc >= -1e-5 {
                let depth = wa * a.z + wb * b.z + wc * c.z;
                pixel(y * width + x, depth, [wa, wb, wc]);
            }
        }
    }
}

struct ShadowMap {
    axes: Axes,
    depth: Vec<f32>,
    low: Vec3,
    scale: f32,
}

impl ShadowMap {
    fn new(mesh: &Mesh, light: Vec3) -> Self {
        let axes = Axes::looking_from(light);
        let points: Vec<Vec3> = mesh
            .vertices
            .iter()
            .map(|v| axes.project(v.position))
            .collect();
        let low = points.iter().copied().fold(Vec3::INFINITY, Vec3::min);
        let high = points.iter().copied().fold(Vec3::NEG_INFINITY, Vec3::max);
        let span = (high.x - low.x).max(high.y - low.y).max(1e-6);
        let scale = (SHADOW_SIZE - 1) as f32 / span;
        let mut depth = vec![f32::NEG_INFINITY; SHADOW_SIZE * SHADOW_SIZE];
        for triangle in &mesh.triangles {
            let corners = triangle.map(|i| {
                let p = points[i as usize];
                Vec3::new((p.x - low.x) * scale, (p.y - low.y) * scale, p.z)
            });
            fill_triangle(corners, SHADOW_SIZE, SHADOW_SIZE, |i, z, _| {
                depth[i] = depth[i].max(z);
            });
        }
        Self {
            axes,
            depth,
            low,
            scale,
        }
    }

    /// Share of light reaching `p`, softened over a neighbourhood.
    fn light_at(&self, p: Vec3, softness: f32) -> f32 {
        let q = self.axes.project(p);
        let (x, y) = (
            (q.x - self.low.x) * self.scale,
            (q.y - self.low.y) * self.scale,
        );
        let reach = softness * self.scale;
        let (mut lit, mut total) = (0.0, 0.0);
        for j in -2i32..=2 {
            for i in -2i32..=2 {
                let sx = x + i as f32 * reach * 0.5;
                let sy = y + j as f32 * reach * 0.5;
                total += 1.0;
                if sx < 0.0 || sy < 0.0 || sx >= SHADOW_SIZE as f32 || sy >= SHADOW_SIZE as f32 {
                    lit += 1.0;
                    continue;
                }
                let blocker = self.depth[sy as usize * SHADOW_SIZE + sx as usize];
                // A blocker counts fully only once it is clearly in front.
                let gap = blocker - q.z - softness * 0.35;
                lit += 1.0 - (gap / (softness * 1.2)).clamp(0.0, 1.0);
            }
        }
        lit / total
    }
}

pub fn to_srgb(linear: f32) -> f32 {
    let x = linear.clamp(0.0, 1.0);
    if x <= 0.003_130_8 {
        x * 12.92
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

/// Linear color from an sRGB hex value such as `0x7fa38a`.
pub fn hex(value: u32) -> Vec3 {
    let channel = |shift: u32| {
        let x = ((value >> shift) & 0xff) as f32 / 255.0;
        if x <= 0.040_45 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    Vec3::new(channel(16), channel(8), channel(0))
}

/// Takes up to a second and some hundred megabytes for a very large picture, so call it away from
/// the frame loop and make the picture no larger than the plant.
pub fn render(mesh: &Mesh, view: &View, waxiness: f32) -> Picture {
    let (width, height) = (view.width * SAMPLES, view.height * SAMPLES);
    let eye = Vec3::new(0.0, -view.elevation.cos(), view.elevation.sin());
    let light = Vec3::new(-0.55, -0.45, 1.0).normalize();
    let axes = Axes::looking_from(eye);
    let scale = view.scale * SAMPLES as f32;
    let origin = (view.origin.0 * width as f32, view.origin.1 * height as f32);

    let points: Vec<Vec3> = mesh
        .vertices
        .iter()
        .map(|v| {
            let p = axes.project(v.position);
            Vec3::new(origin.0 + p.x * scale, origin.1 - p.y * scale, p.z)
        })
        .collect();

    // Depth first, so the costly shading runs once per visible sample.
    let mut nearest = vec![(f32::NEG_INFINITY, u32::MAX, [0.0f32; 3]); width * height];
    for (index, triangle) in mesh.triangles.iter().enumerate() {
        let corners = triangle.map(|i| points[i as usize]);
        fill_triangle(corners, width, height, |i, depth, weights| {
            if depth > nearest[i].0 {
                nearest[i] = (depth, index as u32, weights);
            }
        });
    }

    let shadow = ShadowMap::new(mesh, light);
    let extent = SHADOW_SIZE as f32 / shadow.scale;
    let half = (light + axes.towards).normalize();
    let shade = |triangle: u32, weights: [f32; 3]| -> Vec3 {
        let corners = mesh.triangles[triangle as usize].map(|i| mesh.vertices[i as usize]);
        let mix = |f: fn(&Vertex) -> Vec3| {
            f(&corners[0]) * weights[0] + f(&corners[1]) * weights[1] + f(&corners[2]) * weights[2]
        };
        let position = mix(|v| v.position);
        let color = mix(|v| v.color);
        let openness = mix(|v| Vec3::splat(v.openness)).x;
        let mut normal = mix(|v| v.normal.normalize_or_zero()).normalize_or(axes.towards);
        if normal.dot(axes.towards) < 0.0 {
            normal = -normal;
        }
        let lit = shadow.light_at(position, extent * 0.018);
        let facing = normal.dot(light);
        let key = ((facing + 0.35) / 1.35).max(0.0) * lit;
        let sky = 0.5 + 0.5 * normal.z;
        // Light coming through the blade from behind, warmer than the surface.
        let through = (-facing).max(0.0) * 0.35 * (0.4 + 0.6 * lit);
        let glow = Vec3::new(1.05, 1.1, 0.7) * through;
        let sheen = normal.dot(half).max(0.0).powf(18.0) * waxiness * lit;
        let fresnel = (1.0 - normal.dot(axes.towards).clamp(0.0, 1.0)).powi(3) * waxiness * 0.6;
        let fill = Vec3::new(0.40, 0.46, 0.52) * sky * openness;
        let sun = Vec3::new(1.02, 0.95, 0.82) * key * (0.35 + 0.65 * openness);
        color * (fill + sun + glow * openness)
            + Vec3::splat(sheen * 0.22 + fresnel * 0.16 * openness)
    };

    let mut rgba = Vec::with_capacity(view.width * view.height * 4);
    for y in 0..view.height {
        for x in 0..view.width {
            let (mut sum, mut covered) = (Vec3::ZERO, 0.0f32);
            let mut open_ground = 0.0;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let (_, triangle, weights) =
                        nearest[(y * SAMPLES + sy) * width + x * SAMPLES + sx];
                    if triangle != u32::MAX {
                        sum += shade(triangle, weights);
                        covered += 1.0;
                    }
                }
            }
            let samples = (SAMPLES * SAMPLES) as f32;
            if covered < samples && view.ground_shadow > 0.0 && view.elevation.sin() > 1e-3 {
                // Where this pixel would touch the soil, and how shaded it is.
                let right = ((x * SAMPLES) as f32 - origin.0) / scale;
                let back = (origin.1 - (y * SAMPLES) as f32) / scale / view.elevation.sin();
                let ground = Vec3::new(right, back, 0.0);
                let blocked = 1.0 - shadow.light_at(ground, extent * 0.05);
                open_ground = (samples - covered) * blocked * view.ground_shadow;
            }
            // Shadow is black, so it adds cover without adding any light.
            covered += open_ground;
            let color = if covered > 0.0 {
                sum / covered
            } else {
                Vec3::ZERO
            };
            for channel in [color.x, color.y, color.z] {
                rgba.push((to_srgb(channel) * 255.0 + 0.5) as u8);
            }
            rgba.push((covered / samples * 255.0 + 0.5) as u8);
        }
    }
    Picture {
        width: view.width,
        height: view.height,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Vec3 = Vec3::new(0.8, 0.0, 0.0);
    const GREEN: Vec3 = Vec3::new(0.0, 0.8, 0.0);

    /// A square of one unit that faces the viewer, `back` units behind the middle.
    fn panel(mesh: &mut Mesh, back: f32, color: Vec3) {
        mesh.add_grid(2, 2, |u, v| (Vec3::new(u - 0.5, back, v - 0.5), color, 1.0));
    }

    fn view(elevation: f32, ground_shadow: f32) -> View {
        View {
            width: 40,
            height: 20,
            elevation,
            scale: 10.0,
            origin: (0.5, 0.5),
            ground_shadow,
        }
    }

    fn pixel(picture: &Picture, x: usize, y: usize) -> [u8; 4] {
        let at = (y * picture.width + x) * 4;
        picture.rgba[at..at + 4].try_into().unwrap()
    }

    #[test]
    fn a_shape_covers_its_own_pixels_and_no_others() {
        let mut mesh = Mesh::default();
        panel(&mut mesh, 0.0, RED);
        let picture = render(&mesh, &view(0.0, 0.0), 0.0);
        assert_eq!((picture.width, picture.height), (40, 20));
        assert_eq!(picture.rgba.len(), 40 * 20 * 4);
        for y in 0..20 {
            for x in 0..40 {
                let alpha = pixel(&picture, x, y)[3];
                if (16..24).contains(&x) && (6..14).contains(&y) {
                    assert_eq!(alpha, 255, "inside at {x}, {y}");
                } else if !(14..26).contains(&x) || !(4..16).contains(&y) {
                    assert_eq!(alpha, 0, "outside at {x}, {y}");
                }
            }
        }
    }

    #[test]
    fn what_stands_in_front_hides_what_is_behind_in_any_order() {
        for swap in [false, true] {
            let mut panels = [(-1.0, RED), (1.0, GREEN)];
            if swap {
                panels.reverse();
            }
            let mut mesh = Mesh::default();
            for (back, color) in panels {
                panel(&mut mesh, back, color);
            }
            let [red, green, _, _] = pixel(&render(&mesh, &view(0.0, 0.0), 0.0), 20, 10);
            assert!(red > 60 && green < 10, "red {red}, green {green}");
        }
    }

    #[test]
    fn a_shadow_falls_on_the_ground_only_when_asked_for() {
        let mut mesh = Mesh::default();
        // Flat, and half a unit above the ground.
        mesh.add_grid(2, 2, |u, v| (Vec3::new(u - 0.5, v - 0.5, 0.5), RED, 1.0));
        let dark = |picture: Picture| {
            let black = |p: &&[u8]| p[..3] == [0, 0, 0] && p[3] > 40;
            picture.rgba.chunks(4).filter(black).count()
        };
        assert_eq!(dark(render(&mesh, &view(0.8, 0.0), 0.0)), 0);
        assert!(dark(render(&mesh, &view(0.8, 0.6), 0.0)) > 10);
    }

    #[test]
    fn a_shape_throws_its_shadow_on_what_lies_below_it() {
        let brightness = |with_a_roof: bool| {
            let mut mesh = Mesh::default();
            mesh.add_grid(2, 2, |u, v| {
                (Vec3::new(u * 4.0 - 2.0, v * 4.0 - 2.0, 0.0), RED, 1.0)
            });
            if with_a_roof {
                // Between the middle of the floor and the light, out of the viewer's way.
                mesh.add_grid(2, 2, |u, v| {
                    (Vec3::new(u * 0.6 - 0.85, v * 0.6 - 0.75, 1.0), RED, 1.0)
                });
            }
            pixel(&render(&mesh, &view(0.8, 0.0), 0.0), 20, 10)[0]
        };
        let (open, covered) = (brightness(false), brightness(true));
        assert!(open > covered + 40, "open {open}, covered {covered}");
    }

    #[test]
    fn up_is_up_and_right_is_right_from_every_height() {
        let mut mesh = Mesh::default();
        // Behind and to the right of the origin, and higher than it.
        mesh.add_grid(2, 2, |u, v| {
            (Vec3::new(0.8 + u * 0.4, 0.4 + v * 0.4, 0.4), RED, 1.0)
        });
        for elevation in [0.3, 1.0, 1.5, std::f32::consts::FRAC_PI_2] {
            let picture = render(&mesh, &view(elevation, 0.0), 0.0);
            let seen: Vec<_> = (0..20 * 40)
                .filter(|at| picture.rgba[at * 4 + 3] > 0)
                .collect();
            assert!(!seen.is_empty());
            assert!(
                seen.iter().all(|at| at % 40 > 24 && at / 40 < 10),
                "{elevation}"
            );
        }
    }

    #[test]
    fn neighbouring_triangles_leave_no_gap() {
        let mut mesh = Mesh::default();
        mesh.add_grid(9, 9, |u, v| (Vec3::new(u - 0.5, 0.0, v - 0.5), RED, 1.0));
        for step in 0..60 {
            let scale = 14.0 + step as f32 * 0.07;
            let picture = render(
                &mesh,
                &View {
                    scale,
                    ..view(0.0, 0.0)
                },
                0.0,
            );
            for (x, y) in (15..25).flat_map(|x| (5..15).map(move |y| (x, y))) {
                assert_eq!(
                    pixel(&picture, x, y)[3],
                    255,
                    "scale {scale}, pixel {x},{y}"
                );
            }
        }
    }

    #[test]
    fn a_view_along_the_ground_loses_no_pixel() {
        let mut mesh = Mesh::default();
        mesh.add_grid(2, 2, |u, v| (Vec3::new(u - 0.45, 0.0, v - 0.45), RED, 1.0));
        let alphas = |shadow| {
            let picture = render(&mesh, &view(0.0, shadow), 0.0);
            picture.rgba.chunks(4).map(|p| p[3]).collect::<Vec<_>>()
        };
        assert_eq!(alphas(0.6), alphas(0.0));
    }

    #[test]
    fn nothing_makes_an_empty_picture() {
        let picture = render(&Mesh::default(), &view(0.8, 0.0), 0.5);
        assert!(picture.rgba.iter().all(|byte| *byte == 0));
    }

    #[test]
    fn a_color_comes_back_as_it_was_given() {
        let back = hex(0x7f_a3_8a)
            .to_array()
            .map(|channel| (to_srgb(channel) * 255.0 + 0.5) as u8);
        assert_eq!(back, [0x7f, 0xa3, 0x8a]);
    }
}

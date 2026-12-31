//! 伪装。青、朱两副脸谱从相反方向翻出，在人后错身，定睛后侧转散去。
//! 两副面具只演一次，地上的倒影和符灰则跟随每个被命中的格子。
use super::*;

const INK: u32 = 0x130e22;
const IVORY: u32 = 0xffefd1;
const GOLD_LEAF: u32 = 0xeab55f;
const BLUE: Palette = Palette(0x091736, 0x0d6198, 0x48d7eb);
const RED: Palette = Palette(0x3c0b20, 0xb91f26, 0xf36135);

fn tint(dark: u32, light: u32, k: f32) -> u32 {
    let [_, r, g, b] = dark.to_be_bytes();
    let [_, rr, gg, bb] = light.to_be_bytes();
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k) as u8;
    u32::from_be_bytes([0, mix(r, rr), mix(g, gg), mix(b, bb)])
}

// A brush mark between two quadratic curves. Project the width onto the
// stroke normal so even steep, narrow marks taper to fractional coverage.
// A small transparent strip along each edge suppresses crawling when rotated.
fn paint(
    b: &mut Brush,
    map: impl Fn(f32, f32) -> Vec2,
    edge: [(f32, f32); 4],
    pigment: u32,
    alpha: f32,
) {
    let [p, u, v, q] = edge.map(|(x, y)| map(x, y));
    let control = (u + v) * 0.5;
    let shade = tint(pigment, INK, 0.26);
    let tint = [pigment, pigment, shade, shade];
    let steps = if p.distance_squared(q) > 120. { 13 } else { 7 };
    let mut last = [p; 4];
    let mut opacity = 0.;
    for j in 1..=steps {
        let k = j as f32 / steps as f32;
        let [left, right] = [u, v].map(|c| p.lerp(c, k).lerp(c.lerp(q, k), k));
        let normal = (control - p)
            .lerp(q - control, k)
            .normalize_or_zero()
            .perp();
        let cross = right - left;
        let width = cross.dot(normal).abs();
        let half = (cross * (0.46 / width.max(1.))).clamp_length_max(1.1);
        let row = [left - half, left + half, right - half, right + half];
        let a = alpha * width.min(1.);
        for i in 0..3 {
            let l = if i == 0 { 0. } else { 1. };
            let h = if i == 2 { 0. } else { 1. };
            b.facet(
                [last[i], row[i], row[i + 1], last[i + 1]],
                [tint[i], tint[i], tint[i + 1], tint[i + 1]],
                [opacity * l, a * l, a * h, opacity * h],
            );
        }
        last = row;
        opacity = a;
    }
}

// Three cubic segments keep the forehead and chin horizontal at the join
// with the other half. Both temples share a vertical tangent.
fn outline(t: f32) -> Vec2 {
    let (k, c) = if t < 1. {
        (
            t,
            [(0., -0.96), (0.54, -0.96), (0.807, -0.74), (0.807, -0.285)],
        )
    } else if t < 2. {
        (
            t - 1.,
            [(0.807, -0.285), (0.807, 0.07), (0.68, 0.458), (0.493, 0.69)],
        )
    } else {
        (
            t - 2.,
            [(0.493, 0.69), (0.362, 0.853), (0.177, 0.97), (0., 0.97)],
        )
    };
    let [p, u, v, q] = c.map(|(x, y)| vec2(x, y));
    let mid = u.lerp(v, k);
    p.lerp(u, k).lerp(mid, k).lerp(mid.lerp(v.lerp(q, k), k), k)
}

struct Face {
    centre: Vec2,
    r: f32,
    roll: Vec2,
    yaw: f32,
    red: bool,
    alpha: f32,
}

impl Face {
    fn draw(&self, b: &mut Brush, dt: f32) {
        let (r, a) = (self.r, self.alpha);
        let col = if self.red { RED } else { BLUE };
        let metal = if self.red { GOLD_LEAF } else { 0xe5ce97 };
        let edge = if self.red { 0x73361d } else { 0x3f3853 };
        let eye = if self.red { 0xffe192 } else { 0x98f6ff };
        // Pull the ridge of the nose into the turn while the outside contour
        // folds edge-on. The cords trail the turn instead of rotating with it.
        let (turn, breadth) = self.yaw.sin_cos();
        let at = |x: f32, y: f32| {
            let curve = (1. - x * x - 0.58 * y * y).max(0.);
            let dx = turn * curve * 0.31;
            self.centre + self.roll.rotate(vec2((x + dx) * breadth, y)) * r
        };
        for side in [-1., 1.] {
            let p = |x: f32, y| at(x * side, y);
            let stroke = |b: &mut Brush, edge, color| paint(b, p, edge, color, a);
            let stone = |b: &mut Brush, x: f32, y: f32, w: f32, h: f32, c: Palette| {
                stroke(
                    b,
                    [(x, y - h), (x - 2. * w, y), (x + 2. * w, y), (x, y + h)],
                    c.1,
                );
                b.glow(
                    p(x, y - h * 0.22),
                    r * w * 0.84,
                    r * h * 0.56,
                    c.2,
                    a * 0.78,
                );
            };
            // Delayed silk strands hang from a brass-and-enamel clasp. Their
            // ends sweep out after the painted mask has already changed sides.
            let knot = p(0.79, -0.19);
            for j in 0..4 {
                let f = j as f32;
                let delay = f * 0.018 + side * 0.019;
                let phase = dt - delay;
                let cord = |k: f32| {
                    let lag = phase - k * 0.13;
                    let wave = (lag * 12. - k * 2.64 + f * 0.41).sin();
                    let trailing = pulse(lag, -0.36, -0.17, 0.12) * 0.31;
                    let x = side * (0.11 + f * 0.101 + (k * PI).sin() * 0.06 + wave * 0.104)
                        - self.roll.y * (trailing + 0.11);
                    let y = 1.02 - f * 0.102 - 0.07 * wave - trailing * 0.32;
                    knot + vec2(x, y) * r * k
                };
                let silk = a * (1. - ease((phase - 0.4) / 0.215));
                b.stroke(17, cord, r * (0.06 - f * 0.008), col.1, silk * 0.92);
                b.stroke(17, cord, r * 0.023, metal, silk * (0.76 - f * 0.078));
                if j < 2 {
                    b.glow(cord(0.97), r * 0.048, r * 0.062, metal, silk * 0.88);
                }
            }
            stone(b, 0.796, -0.19, 0.146, 0.214, GOLD);
            stone(b, 0.796, -0.19, 0.095, 0.149, col);

            // A continuous gilt bevel, dark lacquer return and soft outside
            // edge. Each sample shades both adjacent strips identically.
            let rim = |t: f32| {
                let d = outline(t);
                let curve = |k: f32| p(d.x * k, d.y * k);
                let specular = (0.5 + 0.5 * (t * 6.7 + self.yaw * 2.4 + side * 0.91).cos()).powi(4);
                let gold = tint(metal, IVORY, specular * 0.94);
                let rim = tint(edge, metal, 0.34 + 0.34 * specular);
                let base = tint(col.1, col.0, 0.1 + 0.22 * t);
                [
                    (curve(1.066), INK, 0.),
                    (curve(1.021), INK, a),
                    (curve(0.996), INK, a),
                    (curve(0.975), rim, a),
                    (curve(0.955), gold, a),
                    (curve(0.933), rim, a),
                    (curve(0.913), col.0, a),
                    (curve(0.687), base, a),
                    (curve(0.0), col.2, a),
                ]
            };
            let mut prev = rim(0.);
            for j in 1..=30 {
                let row = rim(j as f32 * 0.1);
                for i in 0..row.len() - 1 {
                    let strip = [prev[i], row[i], row[i + 1], prev[i + 1]];
                    b.facet(strip.map(|v| v.0), strip.map(|v| v.1), strip.map(|v| v.2));
                }
                prev = row;
            }
            for start in [0.08, 1.36] {
                let thread = |k: f32| {
                    let d = outline(start + k * 1.26) * (0.86 + 0.025 * (k * PI).sin());
                    p(d.x, d.y)
                };
                b.stroke(18, thread, r * 0.022, metal, a * 0.69);
            }
            // The two masks have different brows, cheeks, forehead and mouth.
            // Cinnabar flares upward. The blue one has descending water strokes.
            if self.red {
                stroke(
                    b,
                    [(0.04, -0.18), (0.19, -1.03), (0.24, -0.34), (0.68, -0.58)],
                    INK,
                );
                stroke(
                    b,
                    [(0.1, -0.33), (0.29, -0.85), (0.27, -0.45), (0.55, -0.64)],
                    GOLD_LEAF,
                );
                stroke(
                    b,
                    [(0.21, -0.38), (0.22, -0.64), (0.47, -0.4), (0.37, -0.77)],
                    IVORY,
                );
            } else {
                stroke(
                    b,
                    [(0., -0.17), (0.6, -1.08), (0.21, -0.05), (0.69, -0.46)],
                    INK,
                );
                stroke(
                    b,
                    [(0.12, -0.38), (0.37, -0.96), (0.36, -0.34), (0.65, -0.48)],
                    IVORY,
                );
                stroke(
                    b,
                    [(0.42, -0.59), (0.31, -0.36), (0.72, -0.27), (0.61, -0.44)],
                    col.1,
                );
            }
            // Swept white opera brows, deep sockets and a warm or cool iris.
            let lift = if self.red { -0.05 } else { 0.035 };
            stroke(
                b,
                [
                    (0.04, -0.03),
                    (0.14, -0.44),
                    (0.44, 0.24),
                    (0.76, -0.39 + lift),
                ],
                IVORY,
            );
            stroke(
                b,
                [
                    (0.04, 0.01),
                    (0.18, -0.33),
                    (0.37, 0.62),
                    (0.76, -0.31 + lift),
                ],
                INK,
            );
            stroke(
                b,
                [(0.015, -0.17), (0.26, 0.44), (0.39, 0.57), (0.68, 0.02)],
                INK,
            );
            stroke(
                b,
                [
                    (0.09, 0.026),
                    (0.34, -0.12),
                    (0.38, 0.205),
                    (0.61, -0.104 + lift),
                ],
                eye,
            );
            stone(b, 0.31, 0.016, 0.058, 0.079, Palette(INK, INK, col.0));
            b.glint(
                p(0.327, -0.014),
                self.roll * r * 0.176,
                IVORY,
                a * (0.35 + 0.63 * pulse(dt, -0.055, 0.04, 0.24)),
            );
            stroke(
                b,
                [(0.11, 0.14), (0.35, 0.25), (0.38, 0.38), (0.71, -0.01)],
                metal,
            );
            stroke(
                b,
                [(0.62, 0.1), (0.73, 0.21), (0.32, 0.32), (0.31, 0.69)],
                INK,
            );
            if self.red {
                stroke(
                    b,
                    [(0.14, 0.25), (0.41, 0.58), (0.43, 0.16), (0.64, 0.28)],
                    IVORY,
                );
            } else {
                stroke(
                    b,
                    [(0.18, 0.2), (0.3, 0.72), (0.42, 0.17), (0.62, 0.24)],
                    IVORY,
                );
                stone(b, 0.47, 0.43, 0.063, 0.14, GOLD);
            }
            // Nostril, upturned lip or furrowed mouth and a chin flourish.
            stroke(
                b,
                [(0.03, 0.06), (0.06, 0.44), (0.32, 0.21), (0.025, 0.36)],
                INK,
            );
            let lip = if self.red { 0.61 } else { 0.39 };
            stroke(
                b,
                [(0., 0.49), (0.13, 0.39), (0.13, 0.75), (0.35, lip)],
                INK,
            );
            stroke(
                b,
                [(0., 0.52), (0.14, 0.48), (0.17, 0.59), (0.29, lip)],
                IVORY,
            );
            stroke(
                b,
                [(0., 0.79), (0.21, 0.6), (0.14, 0.93), (0.27, 0.65)],
                metal,
            );
        }
        // The forehead ornament turns with the face. A flame and a crescent
        // remain legible even when the faces are close to native tile size.
        let diamond = |b: &mut Brush, y: f32, w: f32, h: f32, pal: Palette| {
            let top = (0., y - h);
            let base = (0., y + h);
            paint(b, at, [top, (-1.81 * w, y), (1.81 * w, y), base], pal.1, a);
            paint(b, at, [top, (-1.56 * w, y), (0., y), base], pal.2, a * 0.57);
            paint(b, at, [top, (0., y), (1.56 * w, y), base], pal.0, a * 0.43);
        };
        diamond(b, -0.55, 0.21, 0.37, GOLD);
        if self.red {
            diamond(b, -0.55, 0.136, 0.268, RED);
            diamond(b, -0.53, 0.062, 0.142, GOLD);
        } else {
            diamond(b, -0.55, 0.17, 0.31, BLUE);
            paint(
                b,
                at,
                [(-0.13, -0.58), (0., -0.18), (0., -0.47), (0.14, -0.6)],
                IVORY,
                a,
            );
        }
        diamond(b, 0.13, 0.052, 0.19, Palette(col.1, metal, IVORY));
        b.glint(
            at(0., -0.64),
            self.roll * r * 0.28,
            IVORY,
            a * pulse(dt, -0.12, 0.02, 0.28),
        );
    }
}

impl Cast<'_> {
    pub(super) fn disguise(&self, b: &mut Brush, ground: bool) {
        let dt = self.age - self.skill.contact();
        let reveal = ease((dt + 0.48) / 0.19);
        if reveal < 0.006 || dt >= 0.72 || !self.targets.iter().any(|h| h.landed) {
            return;
        }
        let tile = self.tile;
        let rank = self.rank.min(4) as f32;
        let swap = ease((dt + 0.36) / 0.31);
        let settle = (swap * PI).sin();
        let facing = if self.from.x > self.to.x { -1. } else { 1. };
        for s in [-1., 1.] {
            let side = s * facing;
            let vanish = ease((dt - 0.36 - 0.036 * s) / 0.31);
            let a = reveal * (1. - vanish);
            if a < 0.006 {
                continue;
            }
            let color = if s > 0. { RED } else { BLUE };
            let x = -1.06 + 2.42 * swap + 0.18 * vanish + rank * 0.018;
            let y = -0.43 - 0.76 * reveal + s * 0.32 * settle + 0.064 * (dt * 9. + s).sin()
                - vanish * 0.23;
            let centre = self.to + vec2(side * x, y) * tile;
            let r = tile * (0.47 + rank * 0.012) * (0.62 + 0.38 * reveal - 0.14 * vanish);
            if ground {
                b.bloom(centre, r * 1.96, r * 1.37, color.1, a * 0.53);
                // The reverse sweep joins the two colours behind the real units.
                let k = ease((dt + 0.34) / 0.39);
                for j in 0..3 {
                    let ribbon = |q: f32| {
                        let v = k * q;
                        self.to
                            + tile
                                * vec2(
                                    side * (-1.09 + 2.44 * v),
                                    -0.62 - v * 0.54
                                        + (v * TAU + s).sin() * 0.24
                                        + 0.076 * j as f32,
                                )
                    };
                    let strength = pulse(dt, -0.34, -0.11, 0.24) * a;
                    b.stroke(23, ribbon, tile * 0.071, color.1, strength * 0.68);
                    b.stroke(23, ribbon, tile * 0.015, color.2, strength);
                }
                for h in self.targets.iter().filter(|h| h.landed) {
                    let shadow = pulse(dt, -0.08, 0.12, 0.59);
                    let feet = h.pos + tile * vec2(0., 0.36);
                    let path = |v: f32| {
                        let t = s * PI * 0.5 + dt * 6. + v * PI;
                        feet + vec2(t.cos(), t.sin() * 0.37) * tile * (0.48 + v * 0.15)
                    };
                    b.stroke(16, path, tile * 0.046, color.2, shadow);
                }
            }
            // Switch depth only once both masks have cleared the upper enemy.
            if ground == (dt < -0.094) {
                Face {
                    centre,
                    r,
                    red: s > 0.,
                    roll: Vec2::from_angle(side * (0.19 + 0.27 * settle + 0.29 * vanish)),
                    yaw: side * (1.42 * (1. - reveal) + 1.19 * settle - 0.31 - 1.17 * vanish),
                    alpha: a,
                }
                .draw(b, dt);
            }
        }
    }
}

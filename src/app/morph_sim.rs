use std::mem;

use image::ImageBuffer;

use crate::app::{SeedColor, SeedPos, preset::Preset};

#[cfg(not(target_arch = "wasm32"))]
use crate::app::preset::UnprocessedPreset;

// const DST_FORCE: f32 = 0.2;
pub fn init_image(sidelen: u32, source: Preset) -> (u32, Vec<SeedPos>, Vec<SeedColor>, Sim) {
    let imgpath = image::ImageBuffer::from_vec(
        source.inner.width,
        source.inner.height,
        source.inner.source_img,
    )
    .unwrap();
    let assignments = source.assignments;

    let (seeds, colors, seeds_n) = init_colors(sidelen, imgpath);
    let mut sim = Sim::new(source.inner.name);
    sim.cells = vec![CellBody::new(0.0, 0.0, 0.0, 0.0, 0.0); seeds_n];

    sim.set_assignments(assignments, sidelen);
    for cell in &mut sim.cells {
        cell.dst_force = 0.13;
    }
    (seeds_n as u32, seeds, colors, sim)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn init_canvas(
    sidelen: u32,
    source: UnprocessedPreset,
) -> (u32, Vec<SeedPos>, Vec<SeedColor>, Sim) {
    use crate::app::calculate::drawing_process::DRAWING_CANVAS_SIZE;
    let imgpath =
        image::ImageBuffer::from_vec(source.width, source.height, source.source_img).unwrap();
    let assignments = (0..(DRAWING_CANVAS_SIZE * DRAWING_CANVAS_SIZE)).collect::<Vec<usize>>();

    let (seeds, colors, seeds_n) = init_colors(sidelen, imgpath);
    let mut sim = Sim::new(source.name);
    sim.cells = vec![CellBody::new(0.0, 0.0, 0.0, 0.0, 0.0); seeds_n];

    sim.set_assignments(assignments, sidelen);
    (seeds_n as u32, seeds, colors, sim)
}

fn init_colors(
    sidelen: u32,
    source: ImageBuffer<image::Rgb<u8>, Vec<u8>>,
) -> (Vec<SeedPos>, Vec<SeedColor>, usize) {
    let mut seeds = Vec::new();
    let mut colors = Vec::new();

    let width = source.width() as usize;
    let height = source.height() as usize;

    assert_eq!(width, height);

    let seeds_n = width * height;
    let pixelsize = sidelen as f32 / width as f32;

    for y in 0..width {
        for x in 0..width {
            let p = source.get_pixel(x as u32, y as u32);
            seeds.push(SeedPos {
                xy: [(x as f32 + 0.5) * pixelsize, (y as f32 + 0.5) * pixelsize],
            });
            colors.push(SeedColor {
                rgba: [
                    p[0] as f32 / 255.0,
                    p[1] as f32 / 255.0,
                    p[2] as f32 / 255.0,
                    1.0,
                ],
            });
        }
    }
    (seeds, colors, seeds_n)
}

#[derive(Clone, Copy)]
pub struct CellBody {
    srcx: f32,
    srcy: f32,
    dstx: f32,
    dsty: f32,

    velx: f32,
    vely: f32,

    accx: f32,
    accy: f32,

    dst_force: f32,
    age: u32,
    stroke_id: u32,
}

/// Far above anything normal tuning reaches; only stops runaway feedback.
const VELOCITY_SANITY_LIMIT: f32 = 1000.0;

/// Live-tunable physics for the morph animation. The defaults are the
/// original hard-coded values, so "classic" looks exactly like obamify.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SimParams {
    /// multiplier on how hard each pixel is pulled toward its destination
    pub pull: f32,
    /// velocity kept each step (closer to 1 = longer glide)
    pub damping: f32,
    /// top speed in screen pixels per step
    pub max_velocity: f32,
    /// how far apart pixels try to stay, in cell widths
    pub personal_space: f32,
    /// how strongly pixels match their neighbours' velocity (flocking)
    pub alignment: f32,
    /// random kick added to every pixel every step
    pub chaos: f32,
}

impl Default for SimParams {
    fn default() -> Self {
        Self {
            pull: 1.0,
            damping: 0.97,
            max_velocity: 6.0,
            personal_space: 0.95,
            alignment: 0.8,
            chaos: 0.0,
        }
    }
}

fn factor_curve(x: f32) -> f32 {
    (x * x * x).min(1000.0)
}

impl CellBody {
    fn new(srcx: f32, srcy: f32, dstx: f32, dsty: f32, dst_force: f32) -> Self {
        Self {
            srcx,
            srcy,
            dstx,
            dsty,
            dst_force,
            velx: 0.0,
            vely: 0.0,
            accx: 0.0,
            accy: 0.0,
            age: 0,
            stroke_id: 0,
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_age(&mut self, age: u32) {
        self.age = age;
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_dst_force(&mut self, force: f32) {
        self.dst_force = force;
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_stroke_id(&mut self, stroke_id: u32) {
        self.stroke_id = stroke_id;
    }

    fn update(&mut self, pos: &mut SeedPos, p: &SimParams) {
        self.velx += self.accx;
        self.vely += self.accy;

        self.accx = 0.0;
        self.accy = 0.0;

        self.velx *= p.damping;
        self.vely *= p.damping;

        // safety net: extreme tuning can blow the maths up; park the pixel
        // instead of letting NaN spread to its neighbours
        if !(self.velx.is_finite() && self.vely.is_finite()) {
            self.velx = 0.0;
            self.vely = 0.0;
        }
        self.velx = self.velx.clamp(-VELOCITY_SANITY_LIMIT, VELOCITY_SANITY_LIMIT);
        self.vely = self.vely.clamp(-VELOCITY_SANITY_LIMIT, VELOCITY_SANITY_LIMIT);

        // self.velx = self.velx.clamp(-MAX_VELOCITY, MAX_VELOCITY);
        // self.vely = self.vely.clamp(-MAX_VELOCITY, MAX_VELOCITY);

        // pos.xy[0] += self.velx;
        // pos.xy[1] += self.vely;

        pos.xy[0] += self.velx.clamp(-p.max_velocity, p.max_velocity);
        pos.xy[1] += self.vely.clamp(-p.max_velocity, p.max_velocity);

        if !(pos.xy[0].is_finite() && pos.xy[1].is_finite()) {
            pos.xy[0] = self.dstx;
            pos.xy[1] = self.dsty;
        }

        self.age += 1;
    }

    fn apply_dst_force(&mut self, pos: &SeedPos, sidelen: f32, pull: f32) {
        let elapsed = self.age as f32 / 60.0;
        let factor = if self.dst_force == 0.0 {
            0.1
        } else {
            factor_curve(elapsed * self.dst_force)
        } * pull;

        let dx = self.dstx - pos.xy[0];
        let dy = self.dsty - pos.xy[1];
        let dist = (dx * dx + dy * dy).sqrt();

        self.accx += (dx * dist * factor) / sidelen;
        self.accy += (dy * dist * factor) / sidelen;
    }

    fn apply_neighbour_force(
        &mut self,
        pos: &SeedPos,
        other: &SeedPos,
        pixel_size: f32,
        space: f32,
    ) -> f32 {
        let dx = other.xy[0] - pos.xy[0];
        let dy = other.xy[1] - pos.xy[1];
        let dist = (dx * dx + dy * dy).sqrt();
        let personal_space = pixel_size * space;

        let weight = (1.0 / dist) * (personal_space - dist) / personal_space;

        if dist > 0.0 && dist < personal_space {
            self.accx -= dx * weight;
            self.accy -= dy * weight;
        } else if dist.abs() < f32::EPSILON {
            // if they are exactly on top of each other, push in a random direction
            let seed = (pos.xy[0].to_bits() as u64) ^ ((pos.xy[1].to_bits() as u64) << 32);
            let mut rng = frand::Rand::with_seed(seed);

            let r1 = rng.gen_range(0.0..1.0);
            let r2 = rng.gen_range(0.0..1.0);

            self.accx += (r1 - 0.5) * 0.1;
            self.accy += (r2 - 0.5) * 0.1;
        }

        weight.max(0.0)
    }

    fn apply_wall_force(&mut self, pos: &SeedPos, sidelen: f32, pixel_size: f32, space: f32) {
        let personal_space = pixel_size * space * 0.5;

        if pos.xy[0] < personal_space {
            self.accx += (personal_space - pos.xy[0]) / personal_space;
        } else if pos.xy[0] > sidelen - personal_space {
            self.accx -= (pos.xy[0] - (sidelen - personal_space)) / personal_space;
        }

        if pos.xy[1] < personal_space {
            self.accy += (personal_space - pos.xy[1]) / personal_space;
        } else if pos.xy[1] > sidelen - personal_space {
            self.accy -= (pos.xy[1] - (sidelen - personal_space)) / personal_space;
        }
    }

    fn apply_stroke_attraction(&mut self, i: SeedPos, other_cell: SeedPos, weight: f32) {
        self.accx += (other_cell.xy[0] - i.xy[0]) * weight * 0.8;
        self.accy += (other_cell.xy[1] - i.xy[1]) * weight * 0.8;
    }
}

pub struct Sim {
    //elapsed_frames: u32,
    pub cells: Vec<CellBody>,
    name: String,
    reversed: bool,
    pub params: SimParams,
    rng: frand::Rand,
}

impl Sim {
    pub fn new(name: String) -> Self {
        Self {
            cells: Vec::new(),
            //elapsed_frames: 0,
            name,
            reversed: false,
            params: SimParams::default(),
            rng: frand::Rand::with_seed(0x5a35a7a),
        }
    }

    /// Frames since the current transformation started.
    pub fn age(&self) -> u32 {
        self.cells.first().map(|c| c.age).unwrap_or(0)
    }

    /// (average distance from destination, average speed), both measured in
    /// cell widths. Both near zero means the picture has finished forming.
    pub fn stats(&self, positions: &[SeedPos], sidelen: u32) -> (f32, f32) {
        if self.cells.is_empty() {
            return (0.0, 0.0);
        }
        let pixel_size = sidelen as f32 / (self.cells.len() as f32).sqrt();
        let mut dist = 0.0;
        let mut speed = 0.0;
        for (c, p) in self.cells.iter().zip(positions) {
            dist += ((c.dstx - p.xy[0]).powi(2) + (c.dsty - p.xy[1]).powi(2)).sqrt();
            speed += (c.velx * c.velx + c.vely * c.vely).sqrt();
        }
        let n = self.cells.len() as f32 * pixel_size;
        (dist / n, speed / n)
    }

    /// Blast every pixel outward from the centre, then let them find their
    /// way back. Pixels are scattered instantly (so it reads as a bang even
    /// with a low top speed) and keep some outward velocity.
    pub fn explode(&mut self, positions: &mut [SeedPos], sidelen: u32) {
        let side = sidelen as f32;
        let c = side / 2.0;
        for (cell, p) in self.cells.iter_mut().zip(positions.iter_mut()) {
            let dx = p.xy[0] - c + self.rng.gen_range(-1.0f32..1.0);
            let dy = p.xy[1] - c + self.rng.gen_range(-1.0f32..1.0);
            let len = (dx * dx + dy * dy).sqrt().max(1.0);
            let (ux, uy) = (dx / len, dy / len);
            let throw = side * self.rng.gen_range(0.05f32..0.35);
            p.xy[0] = (p.xy[0] + ux * throw).clamp(0.0, side);
            p.xy[1] = (p.xy[1] + uy * throw).clamp(0.0, side);
            cell.velx = ux * 8.0;
            cell.vely = uy * 8.0;
            cell.age = 0;
        }
    }

    pub fn name(&self) -> String {
        self.name.clone()
    }

    pub fn switch(&mut self) {
        for cell in &mut self.cells {
            mem::swap(&mut cell.srcx, &mut cell.dstx);
            mem::swap(&mut cell.srcy, &mut cell.dsty);
            cell.age = 0;
        }
        self.reversed = !self.reversed;
    }

    pub fn update(&mut self, positions: &mut [SeedPos], sidelen: u32) {
        let grid_size = (self.cells.len() as f32).sqrt();
        let pixel_size = sidelen as f32 / grid_size;
        //dbg!(grid_size, pixel_size);

        let mut grid = vec![vec![]; self.cells.len()];

        for (i, p) in positions.iter().enumerate() {
            let x = p.xy[0] / pixel_size;
            let y = p.xy[1] / pixel_size;

            let index = (y.floor().clamp(0.0, grid_size - 1.0) * grid_size) as usize
                + (x.floor().clamp(0.0, grid_size - 1.0) as usize);
            //
            grid[index].push(i);
        }

        let p = self.params;
        for (i, cell) in self.cells.iter_mut().enumerate() {
            cell.apply_wall_force(&positions[i], sidelen as f32, pixel_size, p.personal_space);
            cell.apply_dst_force(&positions[i], sidelen as f32, p.pull);
            if p.chaos > 0.0 {
                cell.accx += self.rng.gen_range(-1.0f32..1.0) * p.chaos;
                cell.accy += self.rng.gen_range(-1.0f32..1.0) * p.chaos;
            }
        }

        for i in 0..self.cells.len() {
            let pos = positions[i].xy;
            let col = (pos[0] / pixel_size) as usize;
            let row = (pos[1] / pixel_size) as usize;
            let mut avg_xvel = 0.0;
            let mut avg_yvel = 0.0;
            let mut count = 0.0;
            for dy in 0..=2 {
                for dx in 0..=2 {
                    if col + dx == 0
                        || row + dy == 0
                        || col + dx >= grid_size as usize
                        || row + dy >= grid_size as usize
                    {
                        continue;
                    }
                    let ncol = col + dx - 1;
                    let nrow = row + dy - 1;
                    let nindex = nrow * (grid_size as usize) + ncol;
                    for other in grid[nindex].iter() {
                        if other == &i {
                            continue;
                        }
                        let other_cell = positions[*other];
                        let weight = self.cells[i].apply_neighbour_force(
                            &positions[i],
                            &other_cell,
                            pixel_size,
                            p.personal_space,
                        );

                        if self.cells[i].stroke_id == self.cells[*other].stroke_id
                        // && self.cells[i].stroke_id != 0
                        {
                            // stronger attraction to same stroke
                            self.cells[i].apply_stroke_attraction(positions[i], other_cell, weight);
                        }

                        avg_xvel += self.cells[*other].velx * weight;
                        avg_yvel += self.cells[*other].vely * weight;
                        count += weight;
                    }
                }
            }

            if count > 0.0 {
                avg_xvel /= count;
                avg_yvel /= count;

                self.cells[i].accx += (avg_xvel - self.cells[i].velx) * p.alignment;
                self.cells[i].accy += (avg_yvel - self.cells[i].vely) * p.alignment;
            }
        }

        for (index, cell) in self.cells.iter_mut().enumerate() {
            cell.update(&mut positions[index], &p);
        }
    }

    pub fn set_assignments(&mut self, assignments: Vec<usize>, sidelen: u32) {
        let width = (self.cells.len() as f32).sqrt();
        let pixelsize = sidelen as f32 / width;

        for (dst_idx, src_idx) in assignments.iter().enumerate() {
            let src_x = (src_idx % width as usize) as f32;
            let src_y = (src_idx / width as usize) as f32;
            let dst_x = (dst_idx % width as usize) as f32;
            let dst_y = (dst_idx / width as usize) as f32;
            let prev = self.cells[*src_idx];

            self.cells[*src_idx] = CellBody::new(
                (src_x + 0.5) * pixelsize,
                (src_y + 0.5) * pixelsize,
                (dst_x + 0.5) * pixelsize,
                (dst_y + 0.5) * pixelsize,
                prev.dst_force,
            );

            self.cells[*src_idx].age = prev.age;
            self.cells[*src_idx].stroke_id = prev.stroke_id;
        }
    }

    pub(crate) fn prepare_play(&mut self, positions: &mut [SeedPos], reverse: bool) {
        if self.reversed == reverse {
            for (i, cell) in self.cells.iter_mut().enumerate() {
                positions[i].xy[0] = cell.srcx;
                positions[i].xy[1] = cell.srcy;
                cell.age = 0;
            }
        } else {
            for (i, cell) in self.cells.iter().enumerate() {
                positions[i].xy[0] = cell.dstx;
                positions[i].xy[1] = cell.dsty;
            }
            self.switch();
        }
    }
}

// pub fn preset_path_to_name(source_dir: &Path) -> String {
//     source_dir
//         .file_stem()
//         .unwrap()
//         .to_string_lossy()
//         .into_owned()
// }

/// A named bundle of tuning, picked from the "moods" row in the tuning panel.
pub struct Mood {
    pub name: &'static str,
    pub blurb: &'static str,
    /// physics steps per frame
    pub speed: f32,
    pub params: SimParams,
}

const D: SimParams = SimParams {
    pull: 1.0,
    damping: 0.97,
    max_velocity: 6.0,
    personal_space: 0.95,
    alignment: 0.8,
    chaos: 0.0,
};

pub const MOODS: &[Mood] = &[
    Mood { name: "classic", blurb: "the original obamify feel", speed: 1.0, params: D },
    Mood { name: "slow-mo", blurb: "same motion at half speed", speed: 0.45, params: D },
    Mood { name: "warp", blurb: "triple speed", speed: 3.0, params: D },
    Mood {
        name: "snap",
        blurb: "pixels yank straight into place",
        speed: 1.5,
        params: SimParams { pull: 2.5, damping: 0.9, max_velocity: 14.0, ..D },
    },
    Mood {
        name: "honey",
        blurb: "thick, slow, everything flows together",
        speed: 1.0,
        params: SimParams { damping: 0.88, max_velocity: 2.5, alignment: 1.0, ..D },
    },
    Mood {
        name: "swarm",
        blurb: "flocks of pixels that never quite sit still",
        speed: 1.0,
        params: SimParams { alignment: 1.0, personal_space: 1.4, pull: 0.6, chaos: 0.1, ..D },
    },
    Mood {
        name: "lazy",
        blurb: "pixels wander over when they feel like it",
        speed: 1.0,
        params: SimParams { pull: 0.25, ..D },
    },
    Mood {
        name: "chaos",
        blurb: "a face, vibrating with anxiety",
        speed: 1.0,
        params: SimParams { chaos: 0.8, alignment: 0.1, max_velocity: 12.0, ..D },
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Every mood, plus the most extreme slider values, must keep the
    /// animation finite; the calm moods must also actually finish forming.
    #[test]
    fn moods_stay_finite_and_settle() {
        let preset = crate::app::get_presets()[2].clone();
        let extreme = SimParams {
            pull: 4.0,
            damping: 0.999,
            max_velocity: 30.0,
            personal_space: 2.0,
            alignment: 2.0,
            chaos: 2.0,
        };
        let cases = MOODS
            .iter()
            .map(|m| (m.name, m.speed, m.params))
            .chain([("extreme", 1.0, extreme)]);
        for (name, speed, params) in cases {
            let (_, mut seeds, _, mut sim) = init_image(2048, preset.clone());
            sim.prepare_play(&mut seeds, false);
            sim.params = params;
            let mut acc = 0.0f32;
            for _ in 0..60 * 30 {
                acc += speed;
                while acc >= 1.0 {
                    sim.update(&mut seeds, 2048);
                    acc -= 1.0;
                }
            }
            let (d, v) = sim.stats(&seeds, 2048);
            assert!(d.is_finite() && v.is_finite(), "{name} went non-finite");
            if params.chaos == 0.0 && name != "extreme" {
                assert!(d < 0.15, "{name} didn't finish forming (avg dist {d})");
            }
        }
    }
}

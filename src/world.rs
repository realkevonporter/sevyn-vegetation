//! Round 2: terrain erosion + material blending, Gerstner water with
//! buoyancy, and an analytic sky/day cycle.
//!
//! These are the world systems around round-1 terrain/foliage: hydraulic
//! droplet erosion turns fBm hills into carved valleys (measured: total
//! sediment moved, slope reduction), material weights blend
//! sand/grass/rock/snow by height+slope+moisture, water is a sum of
//! Gerstner waves with a CPU buoyancy sampler gameplay can query, and the
//! sky is a Rayleigh-flavoured analytic model driven by sun position.

use crate::{Rng, Terrain, Vec3};

// ------------------------------------------------------------ heightfield + erosion
#[derive(Clone, Debug)]
pub struct Heightfield {
    pub resolution: usize,
    pub size_m: f32,
    pub heights: Vec<f32>,
}

impl Heightfield {
    pub fn from_terrain(terrain: &Terrain, resolution: usize) -> Self {
        let mut heights = Vec::with_capacity(resolution * resolution);
        for z in 0..resolution {
            for x in 0..resolution {
                let wx = x as f32 / (resolution - 1) as f32 * terrain.size_m;
                let wz = z as f32 / (resolution - 1) as f32 * terrain.size_m;
                heights.push(terrain.height(wx, wz));
            }
        }
        Heightfield {
            resolution,
            size_m: terrain.size_m,
            heights,
        }
    }
    pub fn height_at(&self, x: usize, z: usize) -> f32 {
        self.heights[z.min(self.resolution - 1) * self.resolution + x.min(self.resolution - 1)]
    }
    /// Bilinear sample in world coordinates.
    pub fn sample(&self, wx: f32, wz: f32) -> f32 {
        let fx = (wx / self.size_m).clamp(0.0, 1.0) * (self.resolution - 1) as f32;
        let fz = (wz / self.size_m).clamp(0.0, 1.0) * (self.resolution - 1) as f32;
        let (x0, z0) = (fx.floor() as usize, fz.floor() as usize);
        let (x1, z1) = (
            (x0 + 1).min(self.resolution - 1),
            (z0 + 1).min(self.resolution - 1),
        );
        let (tx, tz) = (fx - x0 as f32, fz - z0 as f32);
        let top = self.height_at(x0, z0) * (1.0 - tx) + self.height_at(x1, z0) * tx;
        let bot = self.height_at(x0, z1) * (1.0 - tx) + self.height_at(x1, z1) * tx;
        top * (1.0 - tz) + bot * tz
    }
    pub fn mean_slope(&self) -> f32 {
        let cell = self.size_m / (self.resolution - 1) as f32;
        let mut sum = 0.0;
        let mut n = 0usize;
        for z in 1..self.resolution - 1 {
            for x in 1..self.resolution - 1 {
                let dx = (self.height_at(x + 1, z) - self.height_at(x - 1, z)) / (2.0 * cell);
                let dz = (self.height_at(x, z + 1) - self.height_at(x, z - 1)) / (2.0 * cell);
                sum += (dx * dx + dz * dz).sqrt();
                n += 1;
            }
        }
        sum / n as f32
    }
    fn gradient(&self, fx: f32, fz: f32) -> (f32, f32, f32) {
        // Height + gradient at fractional grid coords (bilinear patch).
        let x0 = (fx.floor() as isize).clamp(0, self.resolution as isize - 2) as usize;
        let z0 = (fz.floor() as isize).clamp(0, self.resolution as isize - 2) as usize;
        let (tx, tz) = (fx - x0 as f32, fz - z0 as f32);
        let (h00, h10) = (self.height_at(x0, z0), self.height_at(x0 + 1, z0));
        let (h01, h11) = (self.height_at(x0, z0 + 1), self.height_at(x0 + 1, z0 + 1));
        let height = h00 * (1.0 - tx) * (1.0 - tz)
            + h10 * tx * (1.0 - tz)
            + h01 * (1.0 - tx) * tz
            + h11 * tx * tz;
        let gx = (h10 - h00) * (1.0 - tz) + (h11 - h01) * tz;
        let gz = (h01 - h00) * (1.0 - tx) + (h11 - h10) * tx;
        (height, gx, gz)
    }
    fn deposit(&mut self, fx: f32, fz: f32, amount: f32) {
        let x0 = (fx.floor() as isize).clamp(0, self.resolution as isize - 2) as usize;
        let z0 = (fz.floor() as isize).clamp(0, self.resolution as isize - 2) as usize;
        let (tx, tz) = (fx - x0 as f32, fz - z0 as f32);
        let r = self.resolution;
        self.heights[z0 * r + x0] += amount * (1.0 - tx) * (1.0 - tz);
        self.heights[z0 * r + x0 + 1] += amount * tx * (1.0 - tz);
        self.heights[(z0 + 1) * r + x0] += amount * (1.0 - tx) * tz;
        self.heights[(z0 + 1) * r + x0 + 1] += amount * tx * tz;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ErosionParams {
    pub droplets: usize,
    pub lifetime: usize,
    pub inertia: f32,
    pub sediment_capacity: f32,
    pub erode_speed: f32,
    pub deposit_speed: f32,
    pub evaporation: f32,
}

impl Default for ErosionParams {
    fn default() -> Self {
        ErosionParams {
            droplets: 20_000,
            lifetime: 30,
            inertia: 0.3,
            sediment_capacity: 4.0,
            erode_speed: 0.3,
            deposit_speed: 0.3,
            evaporation: 0.01,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ErosionReport {
    pub sediment_moved: f32,
    pub mean_slope_before: f32,
    pub mean_slope_after: f32,
}

/// Hydraulic droplet erosion (the standard particle model): droplets flow
/// downhill, pick up sediment on steep/fast stretches, deposit on flat.
pub fn erode(field: &mut Heightfield, params: &ErosionParams, seed: u64) -> ErosionReport {
    let slope_before = field.mean_slope();
    let mut rng = Rng::new(seed);
    let res = field.resolution as f32;
    let mut sediment_moved = 0.0f32;
    for _ in 0..params.droplets {
        let mut px = rng.range(1.0, res - 2.0);
        let mut pz = rng.range(1.0, res - 2.0);
        let (mut dir_x, mut dir_z) = (0.0f32, 0.0f32);
        let mut speed = 1.0f32;
        let mut water = 1.0f32;
        let mut sediment = 0.0f32;
        for _ in 0..params.lifetime {
            let (height, gx, gz) = field.gradient(px, pz);
            dir_x = dir_x * params.inertia - gx * (1.0 - params.inertia);
            dir_z = dir_z * params.inertia - gz * (1.0 - params.inertia);
            let len = (dir_x * dir_x + dir_z * dir_z).sqrt();
            if len < 1e-6 {
                break;
            }
            dir_x /= len;
            dir_z /= len;
            px += dir_x;
            pz += dir_z;
            if px < 1.0 || pz < 1.0 || px > res - 2.0 || pz > res - 2.0 {
                break;
            }
            let (new_height, _, _) = field.gradient(px, pz);
            let delta_h = new_height - height;
            let capacity = (-delta_h * speed * water * params.sediment_capacity).max(0.01);
            if sediment > capacity || delta_h > 0.0 {
                let amount = if delta_h > 0.0 {
                    delta_h.min(sediment)
                } else {
                    (sediment - capacity) * params.deposit_speed
                };
                sediment -= amount;
                sediment_moved += amount.abs();
                field.deposit(px - dir_x, pz - dir_z, amount);
            } else {
                let amount = ((capacity - sediment) * params.erode_speed).min(-delta_h);
                sediment += amount;
                sediment_moved += amount.abs();
                field.deposit(px - dir_x, pz - dir_z, -amount);
            }
            speed = (speed * speed + (-delta_h).max(0.0)).sqrt();
            water *= 1.0 - params.evaporation;
        }
    }
    ErosionReport {
        sediment_moved,
        mean_slope_before: slope_before,
        mean_slope_after: field.mean_slope(),
    }
}

// ------------------------------------------------------------ material blending
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MaterialWeights {
    pub sand: f32,
    pub grass: f32,
    pub rock: f32,
    pub snow: f32,
}

/// Blend weights from height (normalized -1..1), slope, moisture.
/// Weights always sum to 1.
pub fn material_weights(height_norm: f32, slope: f32, moisture: f32) -> MaterialWeights {
    let smooth = |edge0: f32, edge1: f32, x: f32| {
        let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let rock = smooth(0.55, 1.1, slope);
    let snow = smooth(0.55, 0.8, height_norm) * (1.0 - rock);
    let sand = (1.0 - smooth(-0.55, -0.3, height_norm)) * (1.0 - rock) * (1.0 - snow);
    let grass = ((1.0 - rock - snow - sand) * (0.4 + 0.6 * moisture.clamp(0.0, 1.0))).max(0.0);
    let dry = (1.0 - rock - snow - sand - grass).max(0.0);
    let w = MaterialWeights {
        sand: sand + dry,
        grass,
        rock,
        snow,
    };
    let total = w.sand + w.grass + w.rock + w.snow;
    MaterialWeights {
        sand: w.sand / total,
        grass: w.grass / total,
        rock: w.rock / total,
        snow: w.snow / total,
    }
}

// ------------------------------------------------------------ water
#[derive(Clone, Copy, Debug)]
pub struct GerstnerWave {
    pub direction: (f32, f32), // normalized xz
    pub wavelength_m: f32,
    pub amplitude_m: f32,
    pub steepness: f32, // 0..1
    pub speed: f32,
}

#[derive(Clone, Debug)]
pub struct Water {
    pub level_m: f32,
    pub waves: Vec<GerstnerWave>,
}

impl Water {
    pub fn calm_lake(level_m: f32) -> Self {
        Water {
            level_m,
            waves: vec![
                GerstnerWave {
                    direction: (1.0, 0.2),
                    wavelength_m: 18.0,
                    amplitude_m: 0.12,
                    steepness: 0.4,
                    speed: 1.0,
                },
                GerstnerWave {
                    direction: (0.6, -0.8),
                    wavelength_m: 7.0,
                    amplitude_m: 0.05,
                    steepness: 0.5,
                    speed: 1.3,
                },
                GerstnerWave {
                    direction: (-0.3, 1.0),
                    wavelength_m: 3.1,
                    amplitude_m: 0.02,
                    steepness: 0.6,
                    speed: 1.7,
                },
            ],
        }
    }
    /// Displaced surface point + normal at (x, z, t). Gerstner waves move
    /// points horizontally too (sharp crests), which is the visual
    /// difference from a sine heightfield.
    pub fn surface(&self, x: f32, z: f32, t: f32) -> (Vec3, Vec3) {
        let mut p = Vec3::new(x, self.level_m, z);
        let (mut nx, mut nz) = (0.0f32, 0.0f32);
        let mut ny = 1.0f32;
        for wave in &self.waves {
            let k = std::f32::consts::TAU / wave.wavelength_m;
            let (dx, dz) = wave.direction;
            let phase = k * (dx * x + dz * z) - wave.speed * (9.81 * k).sqrt() * t;
            let (sin, cos) = (phase.sin(), phase.cos());
            let qa = wave.steepness * wave.amplitude_m;
            p.x += qa * dx * cos;
            p.z += qa * dz * cos;
            p.y += wave.amplitude_m * sin;
            nx -= dx * k * wave.amplitude_m * cos;
            nz -= dz * k * wave.amplitude_m * cos;
            ny -= wave.steepness * k * wave.amplitude_m * sin;
        }
        let n = Vec3::new(nx, ny, nz);
        (p, n.scale(1.0 / n.length().max(1e-6)))
    }
    pub fn height(&self, x: f32, z: f32, t: f32) -> f32 {
        self.surface(x, z, t).0.y
    }
    /// Buoyancy force (N, upward) on a sphere of radius r centred at
    /// `centre`: displaced-water weight by submerged fraction estimate.
    pub fn buoyancy(&self, centre: Vec3, radius: f32, t: f32) -> f32 {
        let surface = self.height(centre.x, centre.z, t);
        let submerged_depth = (surface - (centre.y - radius)).clamp(0.0, 2.0 * radius);
        let fraction = submerged_depth / (2.0 * radius);
        // Smooth fraction approximates spherical-cap volume share.
        let volume_share = fraction * fraction * (3.0 - 2.0 * fraction);
        let volume = 4.0 / 3.0 * std::f32::consts::PI * radius.powi(3);
        1000.0 * 9.81 * volume * volume_share
    }
}

// ------------------------------------------------------------ sky
#[derive(Clone, Copy, Debug)]
pub struct SkyState {
    pub sun_direction: Vec3,
    pub sun_color: [f32; 3],
    pub zenith_color: [f32; 3],
    pub horizon_color: [f32; 3],
    pub ambient: f32,
    pub is_day: bool,
}

/// Analytic sky from time of day (hours 0..24) and latitude-ish tilt.
/// Rayleigh-flavoured: blue zenith, warm horizon near sunrise/sunset,
/// sun reddens as it approaches the horizon (longer air path).
pub fn sky_at(hour: f32) -> SkyState {
    let sun_angle = (hour - 6.0) / 12.0 * std::f32::consts::PI; // 6h rise, 18h set
    let elevation = sun_angle.sin(); // -1..1
    let azimuth = sun_angle.cos();
    let sun_direction = Vec3::new(azimuth, elevation, 0.35);
    let sun_direction = sun_direction.scale(1.0 / sun_direction.length());
    let day = elevation.clamp(0.0, 1.0);
    let dusk = (1.0 - elevation.abs() * 3.0).clamp(0.0, 1.0);
    let lerp3 = |a: [f32; 3], b: [f32; 3], t: f32| {
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ]
    };
    let zenith = lerp3([0.01, 0.02, 0.05], [0.2, 0.45, 0.9], day);
    let horizon_day = lerp3([0.75, 0.85, 0.95], [0.98, 0.55, 0.25], dusk);
    let horizon = lerp3([0.02, 0.03, 0.06], horizon_day, day.max(dusk * 0.8));
    let sun_color = lerp3([1.0, 0.45, 0.2], [1.0, 0.95, 0.88], day);
    SkyState {
        sun_direction,
        sun_color,
        zenith_color: zenith,
        horizon_color: horizon,
        ambient: 0.05 + 0.45 * day,
        is_day: elevation > 0.0,
    }
}

/// Sky colour in a view direction (gradient + sun disc glow).
pub fn sky_color(sky: &SkyState, view_dir: Vec3) -> [f32; 3] {
    let up = view_dir.y.clamp(0.0, 1.0);
    let t = up.powf(0.6);
    let mut color = [
        sky.horizon_color[0] + (sky.zenith_color[0] - sky.horizon_color[0]) * t,
        sky.horizon_color[1] + (sky.zenith_color[1] - sky.horizon_color[1]) * t,
        sky.horizon_color[2] + (sky.zenith_color[2] - sky.horizon_color[2]) * t,
    ];
    let cos_angle = view_dir.x * sky.sun_direction.x
        + view_dir.y * sky.sun_direction.y
        + view_dir.z * sky.sun_direction.z;
    let glow = cos_angle.max(0.0).powf(350.0) + 0.25 * cos_angle.max(0.0).powf(8.0);
    for c in 0..3 {
        color[c] += sky.sun_color[c] * glow * if sky.is_day { 1.0 } else { 0.0 };
    }
    color
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erosion_moves_sediment_and_softens_slopes() {
        let terrain = Terrain::new(7, 256.0, 30.0);
        let mut field = Heightfield::from_terrain(&terrain, 96);
        let report = erode(&mut field, &ErosionParams::default(), 42);
        eprintln!("erosion: {report:?}");
        assert!(report.sediment_moved > 0.0);
        assert!(report.mean_slope_after <= report.mean_slope_before * 1.02);
        // Deterministic: same seed, same field.
        let mut again = Heightfield::from_terrain(&terrain, 96);
        erode(&mut again, &ErosionParams::default(), 42);
        assert_eq!(field.heights, again.heights);
    }

    #[test]
    fn material_weights_sum_and_classify() {
        for &(h, s, m) in &[
            (-0.9, 0.1, 0.5),
            (0.0, 0.2, 0.9),
            (0.2, 1.5, 0.3),
            (0.9, 0.2, 0.4),
        ] {
            let w = material_weights(h, s, m);
            let total = w.sand + w.grass + w.rock + w.snow;
            assert!((total - 1.0).abs() < 1e-5, "{w:?}");
        }
        assert!(material_weights(-0.9, 0.1, 0.5).sand > 0.8);
        assert!(material_weights(0.0, 0.2, 0.9).grass > 0.6);
        assert!(material_weights(0.2, 1.5, 0.3).rock > 0.9);
        assert!(material_weights(0.9, 0.2, 0.4).snow > 0.8);
    }

    #[test]
    fn water_surface_and_buoyancy() {
        let water = Water::calm_lake(0.0);
        // Heights oscillate around level within total amplitude.
        let mut max_dev = 0.0f32;
        for i in 0..200 {
            let h = water.height(i as f32 * 0.7, 3.0, i as f32 * 0.1);
            max_dev = max_dev.max(h.abs());
            let (_, n) = water.surface(i as f32, 0.0, 0.0);
            assert!((n.length() - 1.0).abs() < 1e-4);
        }
        assert!(max_dev > 0.05 && max_dev < 0.25, "max dev {max_dev}");
        // Buoyancy: dry sphere 0, submerged sphere = full displacement.
        assert_eq!(water.buoyancy(Vec3::new(0.0, 5.0, 0.0), 0.5, 0.0), 0.0);
        let full = water.buoyancy(Vec3::new(0.0, -5.0, 0.0), 0.5, 0.0);
        let expected = 1000.0 * 9.81 * 4.0 / 3.0 * std::f32::consts::PI * 0.125;
        assert!((full - expected).abs() < 1.0);
        let half = water.buoyancy(Vec3::new(0.0, 0.0, 0.0), 0.5, 0.0);
        assert!(
            half > full * 0.3 && half < full * 0.7,
            "half {half} full {full}"
        );
    }

    #[test]
    fn sky_day_cycle() {
        let noon = sky_at(12.0);
        let midnight = sky_at(0.0);
        let sunset = sky_at(18.0);
        assert!(noon.is_day && !midnight.is_day);
        assert!(noon.ambient > midnight.ambient * 3.0);
        assert!(noon.sun_direction.y > 0.8);
        // Sunset horizon is warmer (red > blue) than noon horizon.
        assert!(sunset.horizon_color[0] > sunset.horizon_color[2]);
        assert!(noon.zenith_color[2] > noon.zenith_color[0], "blue zenith");
        // Looking at the sun is brighter than looking away.
        let toward = sky_color(&noon, noon.sun_direction);
        let away = sky_color(&noon, Vec3::new(0.0, 1.0, 0.0));
        assert!(toward[0] > away[0]);
        eprintln!(
            "noon ambient {:.2} midnight {:.2}",
            noon.ambient, midnight.ambient
        );
    }
}

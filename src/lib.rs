//! Sevyn Vegetation — first real increment.
//!
//! - [`Terrain`]: deterministic seeded heightfield (value-noise fBm) with
//!   height/slope/moisture sampling — the ground foliage placement reads.
//! - [`generate_tree`]: parametric L-system tree generator. Same seed ->
//!   identical tree on every platform (determinism hash in tests), emitted
//!   as branch segments + leaf cards with wind/LOD data in open form.
//!   Generated trees are redistributable open assets — the thing SpeedTree's
//!   license forbids.
//! - [`place_foliage`]: jittered-grid placement with slope/moisture/altitude
//!   rejection and minimum spacing, producing an instancing buffer
//!   (packed transforms) with per-instance wind phase.
//! - [`wind_displacement`]: CPU reference of the vertex-shader wind model
//!   (bend by height², gust noise, per-instance phase); WGSL mirror in
//!   shaders/wind.wgsl.
//! - [`lod_for_distance`]: LOD selection with published tier budgets.
//!
//! Honest limits: species-library breadth and artist tooling are the
//! trailing axis (docs/SPEC.md) — this ships a parametric generator and
//! placement system, not a curated library of species. No CC0 species pack
//! yet, no editor UI, leaf cards are quads (no alpha-tested art assets).

pub mod world;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Vec3 { x, y, z }
    }
    pub fn add(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
    pub fn scale(self, s: f32) -> Vec3 {
        Vec3::new(self.x * s, self.y * s, self.z * s)
    }
    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }
}

/// Deterministic RNG (splitmix64) — same seed, same forest, every platform.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.next_f32() * (hi - lo)
    }
}

// ------------------------------------------------------------------- terrain

/// Seeded value-noise fBm heightfield.
pub struct Terrain {
    pub seed: u64,
    pub size_m: f32, // world extent (square)
    pub amplitude_m: f32,
    pub octaves: u32,
}

impl Terrain {
    pub fn new(seed: u64, size_m: f32, amplitude_m: f32) -> Self {
        Terrain {
            seed,
            size_m,
            amplitude_m,
            octaves: 5,
        }
    }

    fn lattice(&self, ix: i64, iz: i64, octave: u32) -> f32 {
        let mut h = self.seed
            ^ (ix as u64).wrapping_mul(0x9e3779b97f4a7c15)
            ^ (iz as u64).wrapping_mul(0xbf58476d1ce4e5b9)
            ^ ((octave as u64) << 32);
        h = (h ^ (h >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94d049bb133111eb);
        h ^= h >> 31;
        (h >> 40) as f32 / (1u64 << 24) as f32
    }

    fn noise(&self, x: f32, z: f32, octave: u32) -> f32 {
        let ix = x.floor() as i64;
        let iz = z.floor() as i64;
        let fx = x - ix as f32;
        let fz = z - iz as f32;
        // Smoothstep interpolation.
        let sx = fx * fx * (3.0 - 2.0 * fx);
        let sz = fz * fz * (3.0 - 2.0 * fz);
        let a = self.lattice(ix, iz, octave);
        let b = self.lattice(ix + 1, iz, octave);
        let c = self.lattice(ix, iz + 1, octave);
        let d = self.lattice(ix + 1, iz + 1, octave);
        a + (b - a) * sx + (c - a) * sz + (a - b - c + d) * sx * sz
    }

    /// Height in metres at world (x, z) within [0, size_m].
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let mut amp = 1.0f32;
        let mut freq = 4.0 / self.size_m; // 4 base features across the map
        let mut sum = 0.0;
        let mut norm = 0.0;
        for octave in 0..self.octaves {
            sum += amp * self.noise(x * freq, z * freq, octave);
            norm += amp;
            amp *= 0.5;
            freq *= 2.0;
        }
        (sum / norm - 0.5) * 2.0 * self.amplitude_m
    }

    /// Slope magnitude (rise over run) via central differences.
    pub fn slope(&self, x: f32, z: f32) -> f32 {
        let e = 1.0;
        let dx = (self.height(x + e, z) - self.height(x - e, z)) / (2.0 * e);
        let dz = (self.height(x, z + e) - self.height(x, z - e)) / (2.0 * e);
        (dx * dx + dz * dz).sqrt()
    }

    /// Moisture 0..1: low, flat ground is wetter (simple, declared model —
    /// a real hydrology pass replaces this later).
    pub fn moisture(&self, x: f32, z: f32) -> f32 {
        let h = self.height(x, z) / self.amplitude_m.max(1e-6); // -1..1
        let s = self.slope(x, z);
        (0.65 - 0.45 * h - 0.5 * s).clamp(0.0, 1.0)
    }
}

// ---------------------------------------------------------------------- tree

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BranchSegment {
    pub start: Vec3,
    pub end: Vec3,
    pub radius: f32,
    pub depth: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafCard {
    pub center: Vec3,
    pub size: f32,
    pub yaw: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Tree {
    pub branches: Vec<BranchSegment>,
    pub leaves: Vec<LeafCard>,
    pub height_m: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct TreeParams {
    pub trunk_length_m: f32,
    pub trunk_radius_m: f32,
    pub branch_angle_deg: f32,
    pub length_falloff: f32, // child length / parent length
    pub radius_falloff: f32,
    pub max_depth: u32,
    pub branches_per_node: u32,
    pub leaf_size_m: f32,
    pub upward_bias: f32, // phototropism 0..1
}

impl Default for TreeParams {
    fn default() -> Self {
        TreeParams {
            trunk_length_m: 2.2,
            trunk_radius_m: 0.16,
            branch_angle_deg: 32.0,
            length_falloff: 0.78,
            radius_falloff: 0.68,
            max_depth: 5,
            branches_per_node: 3,
            leaf_size_m: 0.55,
            upward_bias: 0.25,
        }
    }
}

/// Generate a tree by recursive L-system-style branching. Deterministic in
/// `seed`: same seed + params -> bit-identical geometry.
pub fn generate_tree(seed: u64, params: &TreeParams) -> Tree {
    fn grow(
        rng: &mut Rng,
        tree: &mut Tree,
        params: &TreeParams,
        start: Vec3,
        direction: Vec3,
        length: f32,
        radius: f32,
        depth: u32,
    ) {
        let end = start.add(direction.scale(length));
        tree.branches.push(BranchSegment {
            start,
            end,
            radius,
            depth,
        });
        tree.height_m = tree.height_m.max(end.y);
        if depth >= params.max_depth || radius < 0.008 {
            // Leaf cluster at branch tips.
            let cards = 2 + (rng.next_f32() * 3.0) as usize;
            for _ in 0..cards {
                let offset = Vec3::new(
                    rng.range(-0.3, 0.3),
                    rng.range(-0.2, 0.35),
                    rng.range(-0.3, 0.3),
                );
                tree.leaves.push(LeafCard {
                    center: end.add(offset),
                    size: params.leaf_size_m * rng.range(0.7, 1.3),
                    yaw: rng.range(0.0, std::f32::consts::TAU),
                });
            }
            return;
        }
        for i in 0..params.branches_per_node {
            // Rotate direction away from parent axis by branch angle at a
            // golden-angle-distributed azimuth, with jitter.
            let azimuth = (i as f32) * 2.39996 + rng.range(-0.3, 0.3);
            let tilt = params.branch_angle_deg.to_radians() * rng.range(0.7, 1.25);
            let child_dir = rotate_direction(direction, azimuth, tilt);
            let child_dir = Vec3::new(child_dir.x, child_dir.y + params.upward_bias, child_dir.z);
            let child_dir = child_dir.scale(1.0 / child_dir.length().max(1e-6));
            let child_length = length * params.length_falloff * rng.range(0.85, 1.1);
            grow(
                rng,
                tree,
                params,
                end,
                child_dir,
                child_length,
                radius * params.radius_falloff,
                depth + 1,
            );
        }
    }

    let mut rng = Rng::new(seed);
    let mut tree = Tree::default();
    grow(
        &mut rng,
        &mut tree,
        params,
        Vec3::default(),
        Vec3::new(0.0, 1.0, 0.0),
        params.trunk_length_m,
        params.trunk_radius_m,
        0,
    );
    tree
}

/// Rotate `dir` by `tilt` around an axis perpendicular to it, chosen by
/// `azimuth` around `dir`.
fn rotate_direction(dir: Vec3, azimuth: f32, tilt: f32) -> Vec3 {
    // Build an orthonormal basis around dir.
    let helper = if dir.y.abs() < 0.9 {
        Vec3::new(0.0, 1.0, 0.0)
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let u = cross(dir, helper);
    let u = u.scale(1.0 / u.length().max(1e-6));
    let v = cross(dir, u);
    let radial = u.scale(azimuth.cos()).add(v.scale(azimuth.sin()));
    dir.scale(tilt.cos()).add(radial.scale(tilt.sin()))
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

impl Tree {
    /// Determinism hash over geometry (quantized to 0.1 mm).
    pub fn geometry_hash(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        let mut mix = |v: f32| {
            let q = (v * 10_000.0).round() as i64;
            for byte in q.to_le_bytes() {
                hash ^= byte as u64;
                hash = hash.wrapping_mul(0x100000001b3);
            }
        };
        for b in &self.branches {
            mix(b.start.x);
            mix(b.start.y);
            mix(b.start.z);
            mix(b.end.x);
            mix(b.end.y);
            mix(b.end.z);
            mix(b.radius);
        }
        for l in &self.leaves {
            mix(l.center.x);
            mix(l.center.y);
            mix(l.center.z);
            mix(l.size);
        }
        hash
    }
}

// ----------------------------------------------------------------- placement

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoliageInstance {
    pub position: Vec3,
    pub scale: f32,
    pub yaw: f32,
    pub wind_phase: f32,
    pub species: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct PlacementRules {
    pub max_slope: f32,
    pub min_moisture: f32,
    pub max_altitude_m: f32,
    pub min_spacing_m: f32,
    pub density: f32, // 0..1 acceptance probability after rejection rules
}

impl Default for PlacementRules {
    fn default() -> Self {
        PlacementRules {
            max_slope: 0.55,
            min_moisture: 0.25,
            max_altitude_m: 60.0,
            min_spacing_m: 3.5,
            density: 0.8,
        }
    }
}

/// Place foliage over terrain: jittered grid candidates, rejected by
/// slope/moisture/altitude, spaced by a grid hash. Deterministic in seed.
pub fn place_foliage(
    terrain: &Terrain,
    seed: u64,
    rules: &PlacementRules,
    species_count: u32,
) -> Vec<FoliageInstance> {
    let mut rng = Rng::new(seed);
    let cell = rules.min_spacing_m.max(0.5);
    let grid_n = (terrain.size_m / cell).ceil() as usize;
    let mut occupied: std::collections::HashSet<(i64, i64)> = std::collections::HashSet::new();
    let mut instances = Vec::new();
    for gz in 0..grid_n {
        for gx in 0..grid_n {
            let x = (gx as f32 + rng.next_f32()) * cell;
            let z = (gz as f32 + rng.next_f32()) * cell;
            if x > terrain.size_m || z > terrain.size_m {
                continue;
            }
            if rng.next_f32() > rules.density {
                continue;
            }
            let h = terrain.height(x, z);
            if h > rules.max_altitude_m {
                continue;
            }
            if terrain.slope(x, z) > rules.max_slope {
                continue;
            }
            if terrain.moisture(x, z) < rules.min_moisture {
                continue;
            }
            // Spacing: one instance per cell by construction; also check
            // the cell isn't already taken (jitter can't cross cells here,
            // but the guard keeps the invariant explicit).
            let key = (gx as i64, gz as i64);
            if !occupied.insert(key) {
                continue;
            }
            instances.push(FoliageInstance {
                position: Vec3::new(x, h, z),
                scale: rng.range(0.75, 1.35),
                yaw: rng.range(0.0, std::f32::consts::TAU),
                wind_phase: rng.range(0.0, std::f32::consts::TAU),
                species: (rng.next_u64() % species_count.max(1) as u64) as u32,
            });
        }
    }
    instances
}

/// Pack instances into a GPU instancing buffer: per instance
/// [x, y, z, scale, yaw, wind_phase, species, 0] f32s.
pub fn pack_instances(instances: &[FoliageInstance]) -> Vec<f32> {
    let mut out = Vec::with_capacity(instances.len() * 8);
    for i in instances {
        out.extend_from_slice(&[
            i.position.x,
            i.position.y,
            i.position.z,
            i.scale,
            i.yaw,
            i.wind_phase,
            i.species as f32,
            0.0,
        ]);
    }
    out
}

// ---------------------------------------------------------------------- wind

/// Wind displacement for a vertex at `height01` (0 = trunk base, 1 = crown
/// top). Bend grows with height²; gusts are a sum of sines; per-instance
/// phase stops the forest moving in lockstep. CPU reference for
/// shaders/wind.wgsl — the two must agree.
pub fn wind_displacement(
    time_s: f32,
    wind_dir: Vec3,
    wind_strength: f32,
    height01: f32,
    phase: f32,
) -> Vec3 {
    let gust = 0.6 + 0.4 * (time_s * 0.9 + phase).sin() + 0.25 * (time_s * 2.3 + phase * 1.7).sin();
    let sway = (time_s * 1.6 + phase).sin() * 0.35 + (time_s * 3.1 + phase * 2.3).sin() * 0.12;
    let bend = height01 * height01;
    wind_dir.scale(wind_strength * bend * (gust + sway) * 0.15)
}

// ----------------------------------------------------------------------- LOD

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lod {
    Full,    // branches + leaf cards
    Reduced, // fewer leaf cards, no small branches
    Billboard,
    Culled,
}

/// LOD by distance with published tier budgets (metres). Adaptive runtime
/// scales these by device tier; defaults target a mid-range GPU.
pub fn lod_for_distance(distance_m: f32) -> Lod {
    match distance_m {
        d if d < 60.0 => Lod::Full,
        d if d < 150.0 => Lod::Reduced,
        d if d < 400.0 => Lod::Billboard,
        _ => Lod::Culled,
    }
}

/// Branch/leaf counts a tree contributes at a LOD — the frame-cost input
/// for tier budgets.
pub fn lod_counts(tree: &Tree, lod: Lod) -> (usize, usize) {
    match lod {
        Lod::Full => (tree.branches.len(), tree.leaves.len()),
        Lod::Reduced => (
            tree.branches.iter().filter(|b| b.depth <= 3).count(),
            tree.leaves.len() / 3,
        ),
        Lod::Billboard => (0, 2),
        Lod::Culled => (0, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_is_deterministic_and_grows() {
        let params = TreeParams::default();
        let a = generate_tree(1234, &params);
        let b = generate_tree(1234, &params);
        assert_eq!(a.geometry_hash(), b.geometry_hash());
        let c = generate_tree(999, &params);
        assert_ne!(a.geometry_hash(), c.geometry_hash());
        // 3 branches/node, depth 5: 1+3+9+27+81+243 = 364 segments.
        assert_eq!(a.branches.len(), 364);
        assert!(!a.leaves.is_empty());
        assert!(
            a.height_m > 3.0 && a.height_m < 12.0,
            "height {}",
            a.height_m
        );
        // Deeper = more geometry.
        let shallow = generate_tree(
            1,
            &TreeParams {
                max_depth: 2,
                ..params
            },
        );
        assert!(shallow.branches.len() < a.branches.len());
    }

    #[test]
    fn terrain_is_deterministic_and_bounded() {
        let t = Terrain::new(7, 256.0, 30.0);
        assert_eq!(t.height(10.0, 20.0), t.height(10.0, 20.0));
        for x in (0..256).step_by(16) {
            for z in (0..256).step_by(16) {
                let h = t.height(x as f32, z as f32);
                assert!(h.abs() <= 30.0, "height {h}");
                assert!(t.slope(x as f32, z as f32) >= 0.0);
                let m = t.moisture(x as f32, z as f32);
                assert!((0.0..=1.0).contains(&m));
            }
        }
    }

    #[test]
    fn placement_respects_rules() {
        let terrain = Terrain::new(7, 256.0, 30.0);
        let rules = PlacementRules::default();
        let instances = place_foliage(&terrain, 42, &rules, 3);
        assert!(instances.len() > 100, "only {} placed", instances.len());
        for i in &instances {
            assert!(terrain.slope(i.position.x, i.position.z) <= rules.max_slope + 1e-6);
            assert!(terrain.moisture(i.position.x, i.position.z) >= rules.min_moisture - 1e-6);
            assert!((i.position.y - terrain.height(i.position.x, i.position.z)).abs() < 1e-4);
            assert!(i.species < 3);
        }
        // Deterministic.
        let again = place_foliage(&terrain, 42, &rules, 3);
        assert_eq!(instances, again);
        // Impossible rules -> empty, not a crash.
        let none = place_foliage(
            &terrain,
            42,
            &PlacementRules {
                min_moisture: 1.1,
                ..rules
            },
            1,
        );
        assert!(none.is_empty());
        // Packed buffer shape.
        assert_eq!(pack_instances(&instances).len(), instances.len() * 8);
    }

    #[test]
    fn wind_bends_crown_more_than_trunk_and_is_bounded() {
        let dir = Vec3::new(1.0, 0.0, 0.0);
        for t in [0.0, 0.7, 1.9, 4.2, 10.0] {
            let base = wind_displacement(t, dir, 1.0, 0.0, 0.5);
            assert_eq!(base.length(), 0.0);
            let mid = wind_displacement(t, dir, 1.0, 0.5, 0.5).length();
            let top = wind_displacement(t, dir, 1.0, 1.0, 0.5).length();
            assert!(top >= mid, "t={t} top {top} mid {mid}");
            assert!(top < 0.5, "wind displacement unbounded: {top}");
        }
        // Phase decorrelates instances.
        let a = wind_displacement(1.0, dir, 1.0, 1.0, 0.0);
        let b = wind_displacement(1.0, dir, 1.0, 1.0, 2.0);
        assert!((a.x - b.x).abs() > 0.001);
    }

    #[test]
    fn lod_tiers_are_monotonic() {
        let tree = generate_tree(5, &TreeParams::default());
        let (fb, fl) = lod_counts(&tree, Lod::Full);
        let (rb, rl) = lod_counts(&tree, Lod::Reduced);
        let (bb, bl) = lod_counts(&tree, Lod::Billboard);
        assert!(fb > rb && rb > bb);
        assert!(fl > rl && rl > bl);
        assert_eq!(lod_for_distance(10.0), Lod::Full);
        assert_eq!(lod_for_distance(100.0), Lod::Reduced);
        assert_eq!(lod_for_distance(300.0), Lod::Billboard);
        assert_eq!(lod_for_distance(1000.0), Lod::Culled);
    }
}

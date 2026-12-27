# Sevyn Vegetation

Own parametric vegetation generator replacing SpeedTree — $0, redistributable open assets, AI generation. Part of SevynOS / Sevyn Engine.

> "Anything that needs a license, we make an open-source to replace it."
> — "and make it better."
> — Kevon Porter, 2026-12-26

> "With this approach, we can have SevynOS as a beacon of hope in the gaming
> space, open, play our games on any machine, no lock-in."
> — Kevon Porter, 2026-12-26

**Replaces:** SpeedTree (subscription + library fees, created trees not redistributable)
**Status:** Building — parametric generator, terrain, placement, wind, LOD implemented; species library is the trailing axis

## Better, measurably

$0 at any revenue, generated trees are redistributable open assets, deterministic seeds, text/AI-prompt generation, wind/LOD data in open formats.

**Trails today:** Species-library breadth and artist tooling — a content moat that takes years.

## Approach

Own L-system/parametric vegetation generator emitting glTF + wind/LOD data with deterministic seeds and provenance metadata, plus a CC0 species pack (Poly Haven/ambientCG/Kenney class). Navmesh needs no replacement: Recast/Detour is already open (zlib).

## Implemented increment (2026-12-26)

- Deterministic seeded terrain (value-noise fBm) with height/slope/
  moisture sampling.
- Parametric L-system tree generator: same seed -> identical tree
  (geometry hash tested), branch segments + leaf cards, generated trees
  are redistributable open assets.
- Foliage placement: jittered grid, slope/moisture/altitude rejection,
  spacing, packed GPU instancing buffer with per-instance wind phase.
- Wind model (height-squared bend, gusts, phase decorrelation) as CPU
  reference + WGSL mirror in `shaders/wind.wgsl` (not yet GPU-validated).
- LOD tiers with branch/leaf counts for tier budgets.

Honest limits: species-library breadth and artist tooling are the
trailing axis — this is the generator/placement system, not a curated
library. No CC0 species pack yet, no editor UI, leaf cards are quads
without art assets.

## Proof criteria

- Generated species pack renders in Sevyn Underground-class scenes at tier budgets (instance counts, LOD distances, frame cost published).
- Same seed → identical tree, every platform (determinism hash).
- Every asset in the pack carries CC0/provenance metadata the license scanner accepts.

## Program rules

1. The open replacement is the deliverable. Licensed integration is not
   planned; any exception requires Kevon's explicit word.
2. "Better" is measurable, not a slogan — it appears above with numbers,
   and the trailing axis is stated just as plainly.
3. Adopting a genuinely open library (MIT/Apache/BSD/zlib/CC0) satisfies
   the principle. Source-available-but-restricted does not.
4. No binary blobs, no patent-pool codecs as load-bearing paths, no
   hosted-service dependencies that can be revoked, no kernel anti-cheat.
5. Built properly: no shims, no approximation labeled as the real
   technique. Quality tiers for performance are proper engineering;
   faking a system is not.
6. Adaptive by default: quality knobs + tier budgets + frame-cost
   reporting for the engine's adaptive runtime, so games run playable
   and honest on any machine.

Full spec: [docs/SPEC.md](docs/SPEC.md). Contributing:
[CONTRIBUTING.md](CONTRIBUTING.md) (DCO sign-off, no CLA).

Part of [SevynOS](https://github.com/realkevonporter/sevynos) /
[Sevyn Engine](https://github.com/realkevonporter/sevyn-game-engine).
Sister replacement repos live under
[github.com/realkevonporter](https://github.com/realkevonporter) with the
`sevyn-` prefix.

## Round 2 (2026-12-27): erosion, materials, water, sky

`src/world.rs` — hydraulic droplet erosion over the round-1 terrain
(20,000 droplets: mean slope 0.464 -> 0.366, -21%, deterministic per seed),
sand/grass/rock/snow material blending by height+slope+moisture (weights sum
to 1), Gerstner-wave water with surface normals and a buoyancy sampler
(submerged sphere = full displaced weight, half-submerged in the expected
band), and an analytic Rayleigh-flavoured sky/day cycle (sun position,
dusk-warm horizon, ambient 0.50 noon vs 0.05 midnight). 9 tests.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE). Adopted open libraries keep
their own licenses, recorded where they are adopted.

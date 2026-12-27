# Sevyn Vegetation — Specification

**Replaces:** SpeedTree (subscription + library fees, created trees not redistributable)
**Status:** Planned — with Sevyn Engine terrain/vegetation step
**Size:** M generator + L species library
**Sequence:** With Sevyn Engine terrain/vegetation/water/sky step.

## Principle

> "Anything that needs a license, we make an open-source to replace it."
> — "and make it better." — Kevon Porter, 2026-12-26

The open replacement is the deliverable, never the licensed integration.
"Better" means measurably better on named axes in the proof criteria,
with the trailing axis stated honestly and a plan to close it.

## Better axis

$0 at any revenue, generated trees are redistributable open assets, deterministic seeds, text/AI-prompt generation, wind/LOD data in open formats.

## Trailing axis

Species-library breadth and artist tooling — a content moat that takes years.

## Approach

Own L-system/parametric vegetation generator emitting glTF + wind/LOD data with deterministic seeds and provenance metadata, plus a CC0 species pack (Poly Haven/ambientCG/Kenney class). Navmesh needs no replacement: Recast/Detour is already open (zlib).

## Proof criteria

- Generated species pack renders in Sevyn Underground-class scenes at tier budgets (instance counts, LOD distances, frame cost published).
- Same seed → identical tree, every platform (determinism hash).
- Every asset in the pack carries CC0/provenance metadata the license scanner accepts.

## Refused shortcuts

- No licensed SDK, binary blob, or hosted service as a load-bearing path.
- No approximation labeled as the real technique; honest partials are
  labeled with their limits.
- No silent quality degradation: adaptive tiers are declared, measured,
  and published.
- No copied licensed code, assets, models, weights, or text. Original
  work and genuinely open libraries only, with provenance recorded.

## Relation to Sevyn Engine / SevynOS

This replacement serves the Sevyn Engine AAA roadmap (God of War /
GTA-class capability) and the adaptive-runtime commitment: same game
package, any machine, no lock-in, resolution and quality decided
automatically from measured device capability. A system is not done
until it exposes quality knobs to the adaptive layer and holds its tier
budgets on more than the reference machine.

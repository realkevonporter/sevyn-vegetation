// Sevyn Vegetation wind — WGSL mirror of wind_displacement in src/lib.rs.
// Status: written to match the CPU reference; not yet GPU-validated or
// integrated with Sevyn Engine's renderer.

fn wind_displacement(
    time_s: f32,
    wind_dir: vec3<f32>,
    wind_strength: f32,
    height01: f32,
    phase: f32,
) -> vec3<f32> {
    let gust = 0.6
        + 0.4 * sin(time_s * 0.9 + phase)
        + 0.25 * sin(time_s * 2.3 + phase * 1.7);
    let sway = sin(time_s * 1.6 + phase) * 0.35
        + sin(time_s * 3.1 + phase * 2.3) * 0.12;
    let bend = height01 * height01;
    return wind_dir * (wind_strength * bend * (gust + sway) * 0.15);
}

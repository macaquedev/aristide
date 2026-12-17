//! Offline room study. Four stereo pipe banks in a rectangular nave,
//! direct paths plus six first-order image sources and a shared late field.
//! Positions are illustrative, never inferred from an imported sample set.
use super::RATE;
use aristide_engine::reverb::{PreparedIr, Reverb};
use std::sync::Arc;

pub(super) const CHANNELS: usize = 8;
const SIZE: [f32; 3] = [16., 36., 13.];
const BANKS: [[f32; 3]; 4] = [[4., 3., 6.], [12., 3., 6.], [6.5, 4., 5.], [9.5, 4., 5.]];

fn path(source: [f32; 3], ear: usize) -> (usize, f32) {
    let listener = [if ear == 0 { 7.91 } else { 8.09 }, 14., 1.6];
    let dx = source[0] - listener[0];
    let distance =
        (dx * dx + (source[1] - listener[1]).powi(2) + (source[2] - listener[2]).powi(2)).sqrt();
    let side = if ear == 0 { -1. } else { 1. };
    let directivity = (1. + side * dx / distance).sqrt();
    (
        (distance / 343. * RATE as f32).round() as usize,
        directivity * 10. / distance,
    )
}

pub(super) fn mix(stems: &[f32]) -> anyhow::Result<Vec<f32>> {
    let frames = stems.len() / CHANNELS;
    let mut stereo = vec![0.; 2 * frames];
    for (bank, source) in BANKS.into_iter().enumerate() {
        for bounce in 0..=6 {
            let mut image = source;
            if bounce > 0 {
                let axis = (bounce - 1) / 2;
                let wall = if bounce % 2 == 1 { 0. } else { SIZE[axis] };
                image[axis] = 2. * wall - source[axis];
            }
            for ear in 0..2 {
                let (delay, gain) = path(image, ear);
                let mut filtered = 0.;
                for (frame, output) in stereo.chunks_exact_mut(2).skip(delay).enumerate() {
                    let x = stems[frame * CHANNELS + bank * 2 + ear];
                    filtered += 0.42 * (x - filtered);
                    output[ear] += gain * if bounce == 0 { x } else { 0.24 * filtered };
                }
            }
        }
    }
    // Decorrelated late reflections. Absorption shortens the high end.
    let mut ir = vec![0.; 2 * 3 * RATE];
    let mut seed = 932135u32;
    let mut low = [0.; 2];
    for (i, pair) in ir.chunks_exact_mut(2).enumerate().skip(RATE / 14) {
        let t = i as f32 / RATE as f32;
        let envelope = (-6.908 * t / 2.6).exp();
        for ear in 0..2 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = seed as i32 as f32 / i32::MAX as f32;
            low[ear] += 0.25 * (noise - low[ear]);
            pair[ear] = envelope * (low[ear] + (noise - low[ear]) * envelope * 0.4);
        }
    }
    let prepared =
        PreparedIr::prepare(&ir, 2, RATE as f32, RATE as f32).map_err(anyhow::Error::msg)?;
    Reverb::new(Arc::new(prepared), 0.23).process(&mut stereo, 2);
    Ok(stereo)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn near_ear_receives_the_direct_sound_first() {
        for source in BANKS {
            let (l, lg) = path(source, 0);
            let (r, rg) = path(source, 1);
            assert_eq!(l < r, source[0] < 8.);
            assert_eq!(lg > rg, l < r);
            assert!(l.abs_diff(r) < 27);
        }
    }
}

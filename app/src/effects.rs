//! Spatial previews only. Animation never changes the profile or sends HID reports.
use super::*;
use std::f32::consts::TAU;
pub(super) type Frame = [[u8; 3]; KEYS.len()];

fn center(i: usize) -> (f32, f32) {
    let [x, y, w, h] = keycaps::geometry(i);
    ((x + w / 2. - 22.) / 552., (y + h / 2. - 48.) / 134.)
}
fn wave(t: f32) -> f32 {
    0.5 + 0.5 * (TAU * t).cos()
}

pub(super) fn frame(p: &Profile, seconds: f32, (key, pressed): (usize, f32)) -> Frame {
    let mode = p.mode();
    if mode == 21 {
        return std::array::from_fn(|i| p.light(p.group(), i).unwrap_or_default());
    }
    let Ok(params) = p.params(mode) else {
        return [[0; 3]; KEYS.len()];
    };
    let palette: [[u8; 3]; 7] = std::array::from_fn(|i| p.color(mode, i as u8).unwrap_or_default());
    let rate = params.speed.clamp(1, 4) as f32 / 10.;
    let t = seconds * rate;
    let age = (seconds - pressed).max(0.) * rate;
    let (kx, ky) = center(key);
    std::array::from_fn(|i| {
        let (x, y) = center(i);
        let dx = x - 0.5;
        let dy = (y - 0.5) * 0.25;
        let radius = dx.hypot(dy);
        let angle = dy.atan2(dx) / TAU;
        let seed = (i as f32 * 0.618034).fract();
        let dist = (x - kx).hypot((y - ky) * 0.25);
        let mut hue = x * 6. / 7.;
        let intensity = match mode {
            2 => 0.05 + 0.95 * wave(t),
            3 => {
                hue -= t;
                1.
            }
            4 => wave(t * 1.5).powi(5),
            5 => wave(y * 0.64 - t * 1.8 + (x * 93.).sin()).powi(6),
            6 => {
                hue = angle - t;
                1.
            }
            7 => wave(dist * 1.8 - age * 1.5).powi(5),
            8 => wave(seed + t * (0.5 + seed)).powi(12),
            9 => {
                hue = t;
                wave(t * 0.5)
            }
            10 => {
                let row = (y * 5.).round();
                wave((row + if row as i32 % 2 == 0 { x } else { 1. - x }) / 6. - t).powi(18)
            }
            11 => {
                hue = t;
                0.78 + 0.22 * wave(t)
            }
            12 => {
                if i == key {
                    (-age * 7.).exp()
                } else {
                    0.
                }
            }
            13 => wave(y * 0.55 + 0.28 * (TAU * (x - t)).sin() - 0.25).powi(3),
            14 => wave((x - wave(t)) * 0.65).powi(10),
            15 => {
                hue = angle - t;
                wave((angle - t) * 3.).powi(2)
            }
            16 => {
                hue = y * 0.6 - t;
                wave(y * 0.6 - t).powi(2)
            }
            17 => {
                hue = radius - t;
                wave(radius * 1.6 - t).powi(2)
            }
            18 => wave(t * 1.7 + seed + x * 0.8).powi(8),
            19 => wave(dx.abs() - wave(t) * 0.5).powi(6),
            20 => {
                hue = x * 0.7 + y * 0.3 - t;
                0.35 + 0.65 * wave(hue * 2.)
            }
            _ => 1.,
        };
        let value = if params.color == 7 || matches!(mode, 3 | 6 | 15..=17) {
            let pos = hue.rem_euclid(1.) * 7.;
            let a = palette[pos as usize % 7];
            let b = palette[(pos as usize + 1) % 7];
            std::array::from_fn(|c| {
                (a[c] as f32 * (1. - pos.fract()) + b[c] as f32 * pos.fract()) as u8
            })
        } else {
            palette
                .get(params.color as usize)
                .copied()
                .unwrap_or_default()
        };
        value.map(|v| (v as f32 * params.brightness.min(9) as f32 * intensity / 9.) as u8)
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn light(p: &Profile, i: usize) -> [u8; 3] {
        frame(p, 0., (0, 0.))[i]
    }

    #[test]
    fn animation_and_static_modes() {
        let mut p = Profile::synthetic();
        for mode in 1..=22 {
            p.edit(Edit::Mode(mode)).unwrap();
            let first = frame(&p, 0., (1, 0.));
            let later = frame(&p, 0.87, (1, 0.));
            assert_eq!(first != later, matches!(mode, 2..=20), "mode {mode}");
        }
    }

    #[test]
    fn speed_scales_time_and_trigger_follows_the_clicked_key() {
        let mut p = Profile::synthetic();
        let slow = frame(&p, 1., (0, 0.));
        let mut params = p.params(3).unwrap();
        params.speed = 4;
        p.edit(Edit::Effect { mode: 3, params }).unwrap();
        assert_eq!(slow, frame(&p, 0.5, (0, 0.)));
        p.edit(Edit::Mode(12)).unwrap();
        let hit = frame(&p, 4., (6, 4.));
        assert_ne!(hit[6], [0; 3]);
        assert_eq!(hit[5], [0; 3]);
        assert_eq!(frame(&p, 12., (6, 4.))[6], [0; 3]);
    }

    #[test]
    fn custom_colors_survive_switching_lights_off() {
        let mut p = Profile::synthetic();
        p.edit(Edit::Group(2)).unwrap();
        p.edit(Edit::Mode(21)).unwrap();
        for (key, rgb) in [(0, [0, 0, 255]), (1, [235, 99, 10])] {
            p.edit(Edit::Led { group: 2, key, rgb }).unwrap();
            assert_eq!(light(&p, key), rgb);
        }
        p.edit(Edit::Mode(22)).unwrap();
        assert!((0..KEYS.len()).all(|i| light(&p, i) == [0; 3]));
        p.edit(Edit::Mode(21)).unwrap();
        assert_eq!(light(&p, 0), [0, 0, 255]);
    }

    #[test]
    fn single_color_tracks_brightness_across_the_board() {
        let mut p = Profile::synthetic();
        p.edit(Edit::Mode(1)).unwrap();
        p.edit(Edit::Palette {
            mode: 1,
            index: 2,
            rgb: [90, 180, 45],
        })
        .unwrap();
        for brightness in [0, 4, 9] {
            p.edit(Edit::Effect {
                mode: 1,
                params: k619_core::Params {
                    speed: 1,
                    brightness,
                    color: 2,
                },
            })
            .unwrap();
            assert!(
                (0..KEYS.len())
                    .all(|i| light(&p, i) == [10 * brightness, 20 * brightness, 5 * brightness])
            );
        }
    }
}

//! Keycap geometry is shared by the light spill, key faces and hit targets.
use super::*;
use nsh_core::element::ImageSrc;
use nsh_core::{
    canvas::CanvasGradient,
    geometry::{Percentage, point, size},
};

pub(super) fn geometry(i: usize) -> [f32; 4] {
    let k = KEYS[i];
    let pitch = 25.6;
    let origin = match k.x {
        491.. => 488.,
        407.. => 404.,
        _ => 12.,
    };
    let x = origin + ((k.x as f32 - 3. - origin) / 6.4).round() * 6.4;
    let y = if k.y == 40 {
        37.
    } else {
        67. + ((k.y as f32 - 69.) / pitch).round() * pitch
    };
    let units = ((k.w as f32 + 8.) / 6.4).round() / 4.;
    [
        x,
        y,
        units * pitch - 2.3,
        (if k.h > 20 { 2. * pitch } else { pitch }) - 2.3,
    ]
}

pub(super) fn legend(value: [u8; 3]) -> AdaptiveColor {
    // Keep dark and unlit legends readable against the matte key face.
    let floor = 162 - value.into_iter().max().unwrap_or(0) as u16 * 82 / 255;
    let [r, g, b] = value.map(|v| (floor + v as u16 * (255 - floor) / 255) as u8);
    rgb(u32::from_be_bytes([0, r, g, b])).into()
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Points> {
    Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
}

fn gradient(x: f32, y: f32, dx: f32, dy: f32, stops: &[(f32, u32)]) -> CanvasGradient {
    let mut g = CanvasGradient::linear(point(px(x), px(y)), point(px(x + dx), px(y + dy)));
    for &(offset, color) in stops {
        g = g.add_color_stop(Percentage(offset), rgb(color));
    }
    g
}

// The spill is intentionally soft. Sample it at half the layout resolution,
// then let the compositor interpolate. Only the RGB values change each tick.
const W: usize = 297;
const H: usize = 99;
const TOP: usize = 14;
const _: () = assert!(W * H <= u16::MAX as usize && KEYS.len() <= u8::MAX as usize);
struct Spill {
    pixel: u16,
    key: u8,
    alpha: u8,
}

fn mask(lighting: bool) -> Vec<Spill> {
    let mut samples = Vec::new();
    for i in 0..KEYS.len() {
        let [x, y, w, h] = geometry(i);
        let cx = x + w / 2.;
        let cy = y + h / 2. + 1.5;
        for row in (((y - 6.) / 2.) as usize).max(TOP)..(((y + h + 9.) / 2.) as usize).min(H) {
            for col in ((x - 7.) / 2.) as usize..(((x + w + 7.) / 2.) as usize).min(W) {
                let dx = (2. * col as f32 + 1. - cx).abs() - w / 2. + 3.;
                let dy = (2. * row as f32 + 1. - cy).abs() - h / 2. + 3.5;
                // Distance from the rounded skirt. Skip the opaque key face.
                let d = dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - 3.;
                if !(-3.5..6.).contains(&d) {
                    continue;
                }
                let intensity = if lighting { 185. } else { 145. };
                samples.push(Spill {
                    pixel: ((row - TOP) * W + col) as u16,
                    key: i as u8,
                    alpha: (intensity * (-0.55 * d.max(0.)).exp()) as u8,
                });
            }
        }
    }
    samples
}

fn illuminate(mask: &[Spill], colors: &effects::Frame) -> Vec<u8> {
    let mut pixels = vec![[34u8, 35, 39, 255]; W * (H - TOP)];
    for sample in mask {
        let color = colors[sample.key as usize];
        if color == [0; 3] {
            continue;
        }
        let pixel = &mut pixels[sample.pixel as usize];
        let a = sample.alpha as u16;
        for c in 0..3 {
            pixel[c] = ((pixel[c] as u16 * (255 - a) + color[c] as u16 * a) / 255) as u8;
        }
    }
    pixels.into_flattened()
}

pub(super) fn glow(frame: Memo<effects::Frame>, scale: f32, lighting: bool) -> impl IntoElement {
    let samples = mask(lighting);
    image(move || {
        ImageSrc::rgba(
            W as u32,
            (H - TOP) as u32,
            frame.with(|colors| illuminate(&samples, colors)),
        )
    })
    .absolute()
    .left(px(0.))
    .top(px((TOP * 2) as f32 * scale))
    .w(px(594. * scale))
    .h(px(((H - TOP) * 2) as f32 * scale))
}

pub(super) fn surface(scale: f32) -> impl IntoElement {
    let mut brush = Painter::new().scale(scale, scale);
    for i in 0..KEYS.len() {
        let [x, y, w, h] = geometry(i);

        // Light from above left, a near-black front wall and a slightly dished top.
        brush = brush
            .begin_path()
            .fill_style(gradient(
                x,
                y,
                w,
                0.,
                &[
                    (0., 0x101115),
                    (1.3 / w, 0x33343a),
                    (3. / w, 0x191a1e),
                    (1. - 3. / w, 0x16171a),
                    (1., 0x090a0d),
                ],
            ))
            .round_rect(rect(x, y, w, h), px(2.5))
            .fill()
            .begin_path()
            .fill_style(gradient(
                x,
                y + h - 4.,
                0.,
                4.,
                &[(0., 0x101114), (0.65, 0x17181c), (1., 0x222329)],
            ))
            .round_rect(rect(x + 1.3, y + h - 5., w - 2.6, 4.8), px(1.5))
            .fill()
            .begin_path()
            .fill_style(gradient(
                x,
                y,
                0.,
                h - 3.,
                &[
                    (0., 0x55565c),
                    (0.075, 0x33343a),
                    (0.62, 0x24252a),
                    (1., 0x303137),
                ],
            ))
            .round_rect(rect(x + 1.5, y + 0.4, w - 3., h - 3.8), px(2.2))
            .fill();
    }
    layer(brush, scale)
}

fn layer(brush: Painter, scale: f32) -> impl IntoElement {
    canvas(brush)
        .absolute()
        .left(px(0.))
        .top(px(0.))
        .w(px(594. * scale))
        .h(px(198. * scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_led_has_a_local_footprint_and_off_is_neutral() {
        let samples = mask(true);
        let mut colors = [[0; 3]; KEYS.len()];
        let off = illuminate(&samples, &colors);
        assert!(
            off.as_chunks::<4>()
                .0
                .iter()
                .all(|p| *p == [34, 35, 39, 255])
        );
        for i in 0..KEYS.len() {
            assert!(samples.iter().any(|s| s.key as usize == i && s.alpha > 100));
        }
        colors[0] = [255, 0, 0];
        let on = illuminate(&samples, &colors);
        assert_ne!(off, on);
        assert!(
            on.as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .all(|(i, p)| i % W < 24 || *p == [34, 35, 39, 255])
        );
    }
}

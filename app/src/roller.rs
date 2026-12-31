use super::*;
use nsh_core::{
    canvas::CanvasGradient,
    geometry::{Percentage, point, size},
};

pub(super) fn roller(s: f32, zh: bool) -> impl IntoElement {
    let angle = signal(0f32);
    let last = signal(0f32);
    let turn = move |dy: f32| {
        angle.set((angle.get_untracked() + dy / 8.).rem_euclid(std::f32::consts::TAU));
    };
    view()
        .absolute()
        .left(px(526. * s))
        .top(px(9. * s))
        .w(px(48. * s))
        .h(px(20. * s))
        .tooltip(text(if zh {
            "滚动或上下拖动预览滚轮，不改变系统音量"
        } else {
            "Scroll or drag vertically to preview. System volume stays unchanged."
        }))
        .on_wheel(move |e: &WheelEvent| turn(e.delta.points(px(4.)).y.0 / 2.))
        .claim_touches(TouchClaim::on_start())
        .on_responder_grant(move |e: &ResponderEvent| last.set(e.page.y.0))
        .on_responder_move(move |e: &ResponderEvent| {
            turn((e.page.y.0 - last.get_untracked()) / s);
            last.set(e.page.y.0);
        })
        .child(dynamic(move || drum(s, angle.get())))
}

fn drum(s: f32, angle: f32) -> impl IntoElement {
    let rect = |x, y, w, h| Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
    let metal = |stops: &[(f32, u32)]| {
        let mut g = CanvasGradient::linear(point(px(0.), px(1.)), point(px(0.), px(19.)));
        for &(offset, color) in stops {
            g = g.add_color_stop(Percentage(offset), rgb(color));
        }
        g
    };
    let mut p = Painter::new()
        .scale(s, s)
        .begin_path()
        .fill_style(metal(&[(0., 0x08090b), (0.8, 0x16171b), (1., 0x83858b)]))
        .round_rect(rect(0., 0., 48., 20.), px(2.))
        .fill()
        .begin_path()
        .fill_style(metal(&[
            (0., 0x111215),
            (0.14, 0x666970),
            (0.23, 0x35373d),
            (0.52, 0x101115),
            (0.68, 0x55575e),
            (0.88, 0x242529),
            (1., 0x08090b),
        ]))
        .round_rect(rect(1.5, 2., 45., 16.), px(1.))
        .fill()
        .begin_path()
        .fill_style(metal(&[
            (0., 0x0c0d10),
            (0.12, 0x303136),
            (0.32, 0x46474c),
            (0.55, 0x292a2f),
            (0.85, 0x131417),
            (1., 0x303136),
        ]))
        .round_rect(rect(9.5, 1., 29., 18.), px(1.))
        .fill();

    // Project the flutes onto the visible half of the cylinder.
    for i in 0..20 {
        let (sin, cos) = (angle + i as f32 * std::f32::consts::TAU / 20.).sin_cos();
        if cos <= 0. {
            continue;
        }
        let y = 10. + sin * 8.;
        let accent = if i % 5 == 0 { 0.33 } else { 0.14 };
        p = p
            .begin_path()
            .global_alpha(0.64 * cos)
            .fill_color(rgb(0x050609))
            .round_rect(rect(10., y, 28., 0.95 * cos), px(0.2))
            .fill()
            .begin_path()
            .global_alpha(accent * cos)
            .fill_color(rgb(0xe3e6ed))
            .round_rect(rect(10., y - 0.5 * cos, 28., 0.5 * cos), px(0.2))
            .fill();
    }
    for x in [9., 38.] {
        p = p
            .begin_path()
            .global_alpha(0.8)
            .fill_color(rgb(0x08090c))
            .round_rect(rect(x, 1., 1., 18.), px(0.4))
            .fill();
    }
    canvas(p).w(px(48. * s)).h(px(20. * s))
}

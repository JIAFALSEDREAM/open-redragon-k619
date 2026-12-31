use super::*;
fn tint([r, g, b]: [u8; 3]) -> AdaptiveColor {
    rgb(u32::from_be_bytes([0, r, g, b])).into()
}
impl Ui {
    fn deck(self, s: f32) -> impl IntoElement {
        let bank = self.draft.with(|p| p.bank().clamp(1, 4));
        let round = move |x: f32, y: f32| {
            button()
                .absolute()
                .left(px(x * s))
                .top(px(y * s))
                .w(px(20. * s))
                .h(px(20. * s))
                .rounded_full()
                .border_1()
                .border_color(rgb(0x505157))
                .bg(rgb(0x303136))
                .hover(|v| v.bg(rgb(0x60646d)))
                .items_center()
                .justify_center()
        };
        let legend = move |label: &'static str| {
            text(label)
                .text_size(px(7.5 * s))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(0xf3f4f6))
        };
        view()
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .w(px(594. * s))
            .h(px(60. * s))
            .children(
                ["G1", "G2", "G3", "G4", "G5", "M1", "M2", "M3", "M4"]
                    .into_iter()
                    .enumerate()
                    .map(move |(i, label)| {
                        let (x, m, g) = if i < 5 {
                            (37. + i as f32 * 25., bank, i as u8 + 1)
                        } else {
                            (341. + (i - 5) as f32 * 24., i as u8 - 4, 1)
                        };
                        round(x, 11.)
                            .child(legend(label))
                            .tooltip(text(format!(
                                "{} · M{m} / G{g}",
                                self.t("编辑板载宏", "Edit onboard macro")
                            )))
                            .on_press(move || {
                                if !self.target.get_untracked() {
                                    self.slot.set(Some((m, g)));
                                    self.mods.set(0);
                                    self.tab.set(3);
                                }
                            })
                    }),
            )
            .child(
                round(437., 11.)
                    .child(legend("MR"))
                    .tooltip(text(
                        self.t("打开板载宏录制面板", "Open onboard macro recorder"),
                    ))
                    .on_press(move || {
                        if !self.target.get_untracked() {
                            self.slot.set(Some((bank, 1)));
                            self.mods.set(0);
                            self.tab.set(3);
                        }
                    }),
            )
            .children(
                ["1", "A", "↓", "W"]
                    .into_iter()
                    .enumerate()
                    .map(move |(i, label)| {
                        view()
                            .absolute()
                            .left(px((469. + i as f32 * 13.) * s))
                            .top(px(11. * s))
                            .w(px(10. * s))
                            .items_center()
                            .child(text(label).text_size(px(6. * s)).text_color(rgb(0xb3b6bc)))
                            .child(
                                view()
                                    .w(px(3. * s))
                                    .h(px(3. * s))
                                    .rounded_full()
                                    .bg(rgb(0x121317)),
                            )
                    }),
            )
            .child(roller::roller(s, self.zh.get()))
            .children(
                [
                    ("M2 9h4l5-4v14l-5-4H2z M15 9l6 6m0-6-6 6", "静音", "Mute"),
                    ("M5 5v14 M19 5L8 12l11 7z", "上一首", "Previous"),
                    ("M19 5v14 M5 5l11 7-11 7z", "下一首", "Next"),
                    (
                        "M3 5l10 7-10 7z M16 5v14 M21 5v14",
                        "播放 / 暂停",
                        "Play / Pause",
                    ),
                ]
                .into_iter()
                .enumerate()
                .map(move |(i, (path, cn, en))| {
                    let info = format!(
                        "{} · {}",
                        self.t(cn, en),
                        self.t("硬件控制，无法改键", "Hardware control, fixed function")
                    );
                    round(490. + i as f32 * 24., 38.)
                        .child(
                            canvas(
                                Painter::new()
                                    .scale(s / 2., s / 2.)
                                    .stroke_color(rgb(0xe3e6ec))
                                    .line_width(2.)
                                    .stroke_path(&nsh_core::canvas::svg_path(path)),
                            )
                            .w(px(12. * s))
                            .h(px(12. * s)),
                        )
                        .tooltip(text(info.clone()))
                        .on_press(move || self.message.set(info.clone()))
                }),
            )
    }
    pub(super) fn mode_name(self, m: u8) -> &'static str {
        let names = if self.zh.get() {
            [
                "常亮",
                "呼吸",
                "彩虹",
                "闪烁",
                "雨滴",
                "彩虹轮",
                "涟漪",
                "星光",
                "渐隐",
                "贪吃蛇",
                "霓虹",
                "触发",
                "正弦波",
                "扫描",
                "风车",
                "瀑布",
                "绽放",
                "风暴",
                "碰撞",
                "完美",
                "自定义",
                "关闭",
            ]
        } else {
            MODES
        };
        names
            .get(usize::from(m.wrapping_sub(1)))
            .copied()
            .unwrap_or("?")
    }
    fn pick(self, i: usize) {
        if self.target.get_untracked() {
            let binding = match Binding::decode(KEYS[i].default) {
                Binding::Key { usage, .. } => Binding::Key {
                    usage,
                    modifiers: self.mods.get_untracked(),
                },
                b => b,
            };
            self.edit(Edit::Map {
                key: self.key.get_untracked(),
                binding,
            });
            self.target.set(false);
            self.mods.set(0);
        } else {
            self.key.set(i);
            self.mods.set(0);
        }
    }
    pub(super) fn workbench(self, lighting: bool) -> impl IntoElement {
        let width = signal(800.);
        let paused = signal(reduce_motion());
        let label = if lighting {
            self.t("灯光", "Lighting")
        } else {
            self.t("按键映射", "Key mapping")
        };
        view()
            .flex_1()
            .flex_row()
            .child(
                view()
                    .flex_1()
                    .p_4()
                    .gap_3()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .child(text(label).text_2xl().font_weight(FontWeight::SEMIBOLD))
                            .child(view().flex_1())
                            .child(dynamic(move || {
                                let stopped=paused.get();
                                matches!(self.draft.with(Profile::mode),2..=20).then(||chip(
                                    if stopped {self.t("播放预览","Play preview")} else {self.t("暂停预览","Pause preview")},
                                    false,move ||paused.set(!stopped)
                                ))
                            }))
                            .child((!lighting).then(|| {
                                chip(
                                    format!(
                                        "{}  ·  {}   →",
                                        self.t("灯光", "Lighting"),
                                        self.mode_name(self.draft.with(Profile::mode))
                                    ),
                                    false,
                                    move || {
                                        self.target.set(false);
                                        self.mods.set(0);
                                        self.tab.set(1)
                                    },
                                )
                            })),
                    )
                    .child(
                        text(move || {
                            if self.target.get() {
                                self.t(
                                    "选择目标键以完成映射",
                                    "Select a destination key to finish mapping",
                                )
                            } else if lighting {
                                self.t(
                                    "灯效模拟 · 点击键帽预览触发效果，选择自定义可逐键着色",
                                    "Effect preview · Click keys to trigger effects or choose Custom to paint them",
                                )
                            } else {
                                self.t(
                                    "点击键帽，设置按键功能或绑定本地宏。",
                                    "Select a key to remap it or assign a local macro.",
                                )
                            }
                        })
                        .text_sm()
                        .text_color(theme().muted_foreground),
                    )
                    .child(
                        view()
                            .flex_1()
                            .justify_center()
                            .gap_5()
                            .on_layout(move |b: &Bounds<Points>| {
                                width.set(
                                    b.size
                                        .width
                                        .0
                                        .min((b.size.height.0 - 46.).max(190.) * 2.95)
                                        .min(1440.),
                                )
                            })
                            .child(
                                view()
                                    .items_center()
                                    .child(dynamic(move || self.keyboard(width.get(), lighting,paused))),
                            )
                            .child(
                                view().flex_row().justify_center().gap_4().children(
                                    [
                                        (RED, self.t("已选中", "Selected")),
                                        (
                                            AdaptiveColor::rgb(0xa96000, 0xffbf71),
                                            self.t("已改键", "Remapped"),
                                        ),
                                        (
                                            AdaptiveColor::rgb(0x7350cb, 0xb49bff),
                                            self.t("本地宏", "Local macro"),
                                        ),
                                    ]
                                    .map(|(color, label)| {
                                        view()
                                            .flex_row()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                view().w(px(8.)).h(px(8.)).rounded_full().bg(color),
                                            )
                                            .child(note(label))
                                    }),
                                ),
                            ),
                    ),
            )
            .child(
                scroll()
                    .w(px(286.))
                    .bg(PANEL)
                    .border_l_1()
                    .border_color(LINE)
                    .child(view().p_5().gap_4().child(dynamic(move || {
                        if lighting {
                            self.lighting().into_element()
                        } else {
                            self.mapping().into_element()
                        }
                    }))),
            )
    }
    fn keyboard(self, width: f32, lighting: bool, paused: Signal<bool>) -> impl IntoElement {
        let scale = width / 596.;
        let trigger = signal((self.key.get_untracked(), 0.));
        let now = signal(0.);
        let frame = computed(move || {
            self.draft
                .with(|p| effects::frame(p, now.get(), trigger.get()))
        });
        // Reaction has no further work after the last lit legend fades out.
        let finished = computed(move || {
            self.draft.with(Profile::mode) == 12
                && frame.with(|colors| colors.iter().all(|c| *c == [0; 3]))
        });
        effect(move || {
            if paused.get()
                || finished.get()
                || lifecycle() == nsh_core::platform::Lifecycle::Background
                || !self.draft.with(|p| {
                    matches!(p.mode(), 2..=20) && p.params(p.mode()).is_ok_and(|v| v.brightness > 0)
                })
            {
                return;
            }
            let last = std::cell::Cell::new(std::time::Instant::now());
            // Keep the full preview cadence on Lighting. Key mapping only
            // needs ambient feedback. Elapsed time keeps motion at the same speed.
            let interval = if lighting { 50 } else { 100 };
            let timer = set_interval(std::time::Duration::from_millis(interval), move || {
                let tick = std::time::Instant::now();
                let elapsed = tick.duration_since(last.replace(tick)).as_secs_f32();
                now.set(now.get_untracked() + elapsed);
            });
            cleanup(move || timer.cancel());
        });
        view()
            .relative()
            .w(px(width))
            .h(px(202. * scale))
            .rounded_lg()
            .bg(rgb(0x222327))
            .border_1()
            .border_color(rgb(0x565961))
            .border_b(px(5.))
            .border_b_color(rgb(0x0a0b0d))
            .shadow_lg()
            .child(keycaps::glow(frame, scale, lighting))
            .child(keycaps::surface(scale))
            .child(self.deck(scale))
            .children(KEYS.into_iter().enumerate().map(move |(i, k)| {
                let cap = match k.name {
                    "ScrollLock" => "Scr",
                    "NumLock" => "Num",
                    "CapsLock" => "Caps",
                    "Backspace" => "←",
                    "Insert" => "Ins",
                    "Delete" => "Del",
                    "NumEnter" => "↵",
                    "Up" => "↑",
                    "Down" => "↓",
                    "Left" => "←",
                    "Right" => "→",
                    "PrtSc" => "Prt",
                    "Pause" => "Pau",
                    "Home" => "Home",
                    "PgUp" => "Pg↑",
                    "PgDn" => "Pg↓",
                    "LCtrl" | "RCtrl" => "Ctrl",
                    "LAlt" | "RAlt" => "Alt",
                    "LWin" => "Win",
                    "LShift" | "RShift" => "Shift",
                    "Space" => "━━━",
                    "Enter" => "Enter ↵",
                    s if s.starts_with("Num") => &s[3..],
                    s => s,
                };
                let [x, y, w, h] = keycaps::geometry(i);
                button()
                    .absolute()
                    .left(px(x * scale))
                    .top(px(y * scale))
                    .w(px(w * scale))
                    .h(px(h * scale))
                    .pb(px(3. * scale))
                    .rounded_md()
                    .border_2()
                    .border_color(move || {
                        if self.key.get() == i {
                            RED
                        } else {
                            AdaptiveColor::TRANSPARENT
                        }
                    })
                    .bg(AdaptiveColor::TRANSPARENT)
                    .hover(|s| s.bg(AdaptiveColor::rgb(0xffffff, 0xffffff).opacity(0.12)))
                    .tooltip(text(k.name))
                    .items_center()
                    .justify_center()
                    .on_press(move || {
                        trigger.set((i, now.get_untracked()));
                        self.pick(i)
                    })
                    .child(
                        text(cap)
                            .font_weight(FontWeight(600))
                            .text_size(px((scale
                                * if cap.chars().count() >= 4 { 7.2 } else { 9. })
                            .clamp(8., 17.)))
                            .text_color(move || frame.with(|colors| keycaps::legend(colors[i]))),
                    )
                    .child(
                        view()
                            .absolute()
                            .left(px(1.))
                            .top(px(1.))
                            .w(px(5.))
                            .h(px(5.))
                            .rounded_full()
                            .bg(move || {
                                if self
                                    .draft
                                    .with(|p| p.binding(i).ok() != Some(Binding::decode(k.default)))
                                {
                                    rgb(0xffbf71).into()
                                } else {
                                    AdaptiveColor::TRANSPARENT
                                }
                            }),
                    )
                    .child(
                        view()
                            .absolute()
                            .right(px(1.))
                            .top(px(1.))
                            .w(px(6.))
                            .h(px(6.))
                            .rounded_full()
                            .bg(move || {
                                if self.bound(i) {
                                    rgb(0xb49bff).into()
                                } else {
                                    AdaptiveColor::TRANSPARENT
                                }
                            }),
                    )
            }))
    }
    pub(super) fn mapping(self) -> impl IntoElement {
        let key = self.key.get();
        let current = self
            .draft
            .with(|p| p.binding(key).map(|b| b.to_string()).unwrap_or_else(|e| e));
        let mask = self.mods.get();
        let picking = self.target.get();
        if KEYS[key].name == "Fn" {
            return view()
                .gap_4()
                .child(text("Fn").text_xl())
                .child(note(self.t(
                    "固件保留键，无法重新映射。",
                    "Reserved by firmware. This key cannot be remapped.",
                )));
        }
        let action = self.action.get();
        let pane = view()
            .gap_5()
            .child(note(self.t("当前映射", "Current mapping")))
            .child(
                view()
                    .flex_row()
                    .gap_3()
                    .items_center()
                    .child(
                        view().p_3().rounded_lg().bg(RED.opacity(0.12)).child(
                            text(KEYS[key].name)
                                .text_xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(RED),
                        ),
                    )
                    .child(text("→").text_color(theme().muted_foreground))
                    .child(
                        text(current)
                            .flex_1()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD),
                    ),
            )
            .child(chip(
                self.t("恢复默认映射", "Reset mapping"),
                false,
                move || {
                    self.target.set(false);
                    self.mods.set(0);
                    self.edit(Edit::Map {
                        key,
                        binding: Binding::decode(KEYS[key].default),
                    })
                },
            ))
            .child(view().h(px(1.)).bg(LINE))
            .child(
                view().flex_row().flex_wrap().gap_2().children(
                    [
                        self.t("改键", "Remap"),
                        self.t("多媒体", "Media"),
                        self.t("本地宏", "Macro"),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(move |(i, name)| {
                        chip(name, i == action, move || {
                            self.target.set(false);
                            self.mods.set(0);
                            self.action.set(i);
                        })
                    }),
                ),
            );
        if action == 2 {
            return pane.child(self.bindings());
        }
        if action == 0 {
            return pane
                .child(note(self.t("修饰键（可选）", "Modifiers (optional)")))
                .child(
                    view().flex_row().flex_wrap().gap_2().children(
                        [
                            "LCtrl", "LShift", "LAlt", "LWin", "RCtrl", "RShift", "RAlt", "RWin",
                        ]
                        .into_iter()
                        .enumerate()
                        .map(move |(i, name)| {
                            chip(name, mask & (1 << i) != 0, move || {
                                self.mods.set(mask ^ (1 << i))
                            })
                        }),
                    ),
                )
                .child(chip(
                    if picking {
                        self.t("取消选择", "Cancel selection")
                    } else {
                        self.t("选择目标键", "Pick destination")
                    },
                    true,
                    move || self.target.set(!picking),
                ));
        }
        pane.child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .children(MEDIA.iter().enumerate().map(move |(i, &(id, name))| {
                    let cn = [
                        "播放器",
                        "播放 / 暂停",
                        "停止",
                        "上一首",
                        "下一首",
                        "音量 +",
                        "音量 −",
                        "静音",
                        "邮件",
                        "计算器",
                        "文件管理器",
                        "搜索",
                        "主页",
                        "后退",
                        "前进",
                        "停止加载",
                        "刷新",
                        "收藏",
                    ];
                    chip(self.t(cn[i], name), false, move || {
                        self.target.set(false);
                        self.edit(Edit::Map {
                            key,
                            binding: Binding::Media(id),
                        })
                    })
                })),
        )
    }
    pub(super) fn lighting(self) -> impl IntoElement {
        let p = self.draft.get();
        let mode = p.mode();
        let group = p.group();
        let key = self.key.get();
        let mut pane = view()
            .child(
                text(self.t("灯光效果", "Effects"))
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .gap_3()
            .child(
                view()
                    .flex_row()
                    .gap_1()
                    .flex_wrap()
                    .children((1..=22).map(move |i| {
                        chip(self.mode_name(i), mode == i, move || {
                            self.edit(Edit::Mode(i));
                            if let Ok(color) = self
                                .draft
                                .with_untracked(|p| p.color(i, self.swatch.get_untracked()))
                            {
                                self.ink.set(color)
                            }
                        })
                    })),
            );
        if let Ok(param) = p.params(mode) {
            for (label, start, end, value) in [
                (self.t("亮度", "Brightness"), 0, 9, param.brightness),
                (self.t("速度", "Speed"), 1, 4, param.speed),
            ] {
                pane =
                    pane.child(
                        view()
                            .gap_1()
                            .child(note(format!("{label}   {value}")))
                            .child(view().flex_row().gap_1().children((start..=end).map(
                                move |n| {
                                    button()
                                        .flex_1()
                                        .h(px(28.))
                                        .rounded_md()
                                        .items_center()
                                        .justify_center()
                                        .bg(if n == value {
                                            rgb(0xcf3046).into()
                                        } else {
                                            LINE
                                        })
                                        .hover(|s| s.bg(RED.opacity(0.5)))
                                        .child(text(n.to_string()).text_sm().text_color(
                                            if n == value {
                                                rgb(0xffffff).into()
                                            } else {
                                                theme().foreground
                                            },
                                        ))
                                        .on_press(move || {
                                            let mut params = param;
                                            if start == 0 {
                                                params.brightness = n;
                                            } else {
                                                params.speed = n;
                                            }
                                            self.edit(Edit::Effect { mode, params })
                                        })
                                },
                            ))),
                    );
            }
            if matches!(mode, 3 | 6 | 15..=17) {
                return pane;
            }
            pane = pane.child(note(self.t("调色板", "Palette"))).child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .children((0..7).map(move |index| {
                        let color = p.color(mode, index).unwrap_or_default();
                        button()
                            .w(px(26.))
                            .h(px(26.))
                            .rounded_md()
                            .bg(tint(color))
                            .border_2()
                            .border_color(if param.color == index {
                                theme().foreground
                            } else {
                                theme().border
                            })
                            .on_press(move || {
                                self.swatch.set(index);
                                self.ink.set(color);
                                self.edit(Edit::Effect {
                                    mode,
                                    params: k619_core::Params {
                                        color: index,
                                        ..param
                                    },
                                })
                            })
                    }))
                    .child(chip(
                        self.t("多色", "Multicolor"),
                        param.color == 7,
                        move || {
                            self.edit(Edit::Effect {
                                mode,
                                params: k619_core::Params { color: 7, ..param },
                            })
                        },
                    )),
            );
        } else if mode == 21 {
            pane = pane.child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .child(note(self.t("游戏键组", "Game group")))
                    .children((1..=5).map(move |i| {
                        chip(i.to_string(), group == i, move || self.edit(Edit::Group(i)))
                    }))
                    .child(text(KEYS[key].name)),
            );
        } else {
            return pane;
        }
        pane.child(self.paint(mode, group, key))
    }
    fn paint(self, mode: u8, group: u8, key: usize) -> impl IntoElement {
        let index = self.swatch.get();
        let invalid = signal(0u8);
        view()
            .flex_row()
            .flex_wrap()
            .gap_2()
            .items_center()
            .child(
                view()
                    .w(px(34.))
                    .h(px(32.))
                    .rounded_md()
                    .bg(move || tint(self.ink.get())),
            )
            .children(
                ["R", "G", "B"]
                    .into_iter()
                    .enumerate()
                    .map(move |(i, name)| {
                        view()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(note(name))
                            .child(
                                nsh_core::element::input()
                                    .w(px(48.))
                                    .h(px(32.))
                                    .px(px(8.))
                                    .bg(move || theme().muted)
                                    .rounded_md()
                                    .text_color(move || theme().foreground)
                                    .default_value(self.ink.get_untracked()[i].to_string())
                                    .on_change(move |s: &str| match s.parse::<u8>() {
                                        Ok(v) => {
                                            invalid.update(|n| *n &= !(1 << i));
                                            self.ink.update(|c| c[i] = v)
                                        }
                                        Err(_) => invalid.update(|n| *n |= 1 << i),
                                    }),
                            )
                    }),
            )
            .child(chip(
                if mode == 21 {
                    format!("{} {}", self.t("着色", "Paint"), KEYS[key].name)
                } else {
                    format!("{} {}", self.t("更新颜色", "Update color"), index + 1)
                },
                true,
                move || {
                    if invalid.get_untracked() != 0 {
                        self.message.set("RGB 0–255".into());
                        return;
                    }
                    let rgb = self.ink.get_untracked();
                    self.edit(if mode == 21 {
                        Edit::Led { group, key, rgb }
                    } else {
                        Edit::Palette { mode, index, rgb }
                    })
                },
            ))
    }
}

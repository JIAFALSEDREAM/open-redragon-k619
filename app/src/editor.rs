//! Offline editor. Only staging changes the profile. Capture is local to the record pad.
use super::chip as action;
use k619_core::{
    Edit, Profile,
    keys::KEYS,
    macros::{Event, Macro},
};
use nsh_base::theme;
use nsh_core::prelude::*;
use std::{fs, io::Read, path::Path};

fn tr(zh: bool, cn: &'static str, en: &'static str) -> &'static str {
    if zh { cn } else { en }
}

fn usage(code: &str) -> Option<u8> {
    // DOM physical codes in USB keyboard page order. 0x32 is Non-US #.
    const CODES: &str = "KeyA KeyB KeyC KeyD KeyE KeyF KeyG KeyH KeyI KeyJ KeyK KeyL KeyM
        KeyN KeyO KeyP KeyQ KeyR KeyS KeyT KeyU KeyV KeyW KeyX KeyY KeyZ
        Digit1 Digit2 Digit3 Digit4 Digit5 Digit6 Digit7 Digit8 Digit9 Digit0
        Enter Escape Backspace Tab Space Minus Equal BracketLeft BracketRight Backslash
        IntlHash Semicolon Quote Backquote Comma Period Slash CapsLock
        F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12 PrintScreen ScrollLock Pause
        Insert Home PageUp Delete End PageDown ArrowRight ArrowLeft ArrowDown ArrowUp
        NumLock NumpadDivide NumpadMultiply NumpadSubtract NumpadAdd NumpadEnter
        Numpad1 Numpad2 Numpad3 Numpad4 Numpad5 Numpad6 Numpad7 Numpad8 Numpad9
        Numpad0 NumpadDecimal IntlBackslash ContextMenu";
    const MODS: &str =
        "ControlLeft ShiftLeft AltLeft MetaLeft ControlRight ShiftRight AltRight MetaRight";
    [(4, CODES), (0xe0, MODS)]
        .into_iter()
        .find_map(|(start, names)| {
            names
                .split_whitespace()
                .position(|n| n == code)
                .map(|i| start + i as u8)
        })
}

fn key_name(id: u8) -> String {
    KEYS.iter()
        .find(|k| id != 0 && k.default as u8 == id)
        .map_or_else(|| format!("0x{id:02X}"), |k| k.name.into())
}

#[derive(Clone, Default, PartialEq)]
struct Capture {
    last: Option<f64>,
    held: Vec<u8>,
    // Keep a checkpoint before each chord in case focus is lost or the slot fills.
    checkpoint: Option<Macro>,
}

impl Capture {
    fn push(&mut self, value: &mut Macro, id: u8, down: bool, now: f64) -> bool {
        if self.held.contains(&id) == down {
            return true;
        }
        if self.held.is_empty() {
            self.checkpoint = Some(value.clone());
        }
        if let (Some(last), Some(event)) = (self.last, value.events.last_mut()) {
            event.delay_ms = ((now - last).round() as u32).max(1);
        }
        self.last = Some(now);
        value.events.push(Event {
            usage: id,
            down,
            delay_ms: 3,
        });
        if value.used() > 128 {
            self.rollback(value);
            return false;
        }
        if down {
            self.held.push(id);
        } else {
            self.held.retain(|&k| k != id);
        }
        if self.held.is_empty() {
            self.checkpoint = None;
        }
        true
    }

    fn rollback(&mut self, value: &mut Macro) {
        if let Some(saved) = self.checkpoint.take() {
            *value = saved;
        }
        *self = Self::default();
    }
}

fn load(path: &Path) -> Result<Macro, String> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(65537).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() > 65536 {
        return Err("File > 64 KiB".into());
    }
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mck"))
    {
        return Macro::from_mck(&bytes);
    }
    let value: Macro = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    value.encode()?;
    Ok(value)
}

fn number(value: impl ToString, change: impl Fn(&str) + 'static) -> impl IntoElement {
    nsh_core::element::input()
        .w(px(90.))
        .h(px(32.))
        .px(px(8.))
        .rounded_md()
        .bg(move || theme().muted)
        .text_color(move || theme().foreground)
        .default_value(value.to_string())
        .on_change(move |s: &str| change(s))
}

#[derive(Clone, Copy)]
struct Panel {
    value: Signal<Macro>,
    message: Signal<String>,
    zh: bool,
    // Remount numeric fields on structural edits only, preserving the typing caret.
    revision: Signal<u64>,
}

impl Panel {
    fn refresh(self) {
        self.revision.update(|v| *v += 1);
    }

    fn recorder(self) -> impl IntoElement {
        let Self {
            value, message, zh, ..
        } = self;
        let pad = element_ref();
        let active = signal(false);
        let capture = signal(Capture::default());
        let stop = move || {
            active.set(false);
            let mut state = capture.get_untracked();
            if state.checkpoint.is_some() {
                value.update(|v| state.rollback(v));
                self.refresh();
                message.set(tr(zh, "已撤销未松开的组合键", "Discarded incomplete chord").into());
            }
            capture.set(Capture::default());
        };
        // Some X11 sessions report Inactive even while a focused widget
        // receives key events. Stop on loss of activation or widget blur.
        let previous = std::cell::Cell::new(lifecycle());
        effect(move || {
            use nsh_core::platform::Lifecycle;
            let now = lifecycle();
            let lost = previous.replace(now) == Lifecycle::Active && now != Lifecycle::Active;
            if active.get() {
                if lost || now == Lifecycle::Background {
                    stop()
                } else {
                    nsh_core::element::suspend_shortcuts();
                }
            }
        });
        let record = move |e: &KeyEvent, down| {
            if !active.get_untracked() || e.repeat {
                return;
            }
            let Some(id) = usage(&e.code) else {
                message.set(format!(
                    "{} {}",
                    tr(zh, "无法录制", "Unsupported key"),
                    e.code
                ));
                return;
            };
            let mut state = capture.get_untracked();
            let mut next = value.get_untracked();
            if !state.push(&mut next, id, down, e.timestamp) {
                active.set(false);
                message.set(
                    tr(
                        zh,
                        "槽已满，最后一组按键未录入",
                        "Slot full. Last chord discarded.",
                    )
                    .into(),
                );
            }
            capture.set(state);
            value.set(next);
            self.refresh();
        };
        view()
            .element_ref(&pad)
            .focusable(true)
            .px(px(16.))
            .py(px(8.))
            .rounded_md()
            .capture_keys(move || {
                if active.get() {
                    KeyCapture::All
                } else {
                    KeyCapture::None
                }
            })
            .bg(move || {
                if active.get() {
                    theme().destructive
                } else {
                    theme().primary
                }
            })
            .on_press(move || {
                if active.get_untracked() {
                    stop();
                    pad.blur();
                } else {
                    pad.focus();
                    active.set(true);
                }
            })
            .on_blur(stop)
            .on_key_down(move |e: &KeyEvent| record(e, true))
            .on_key_up(move |e: &KeyEvent| record(e, false))
            .child(
                text(move || {
                    if active.get() {
                        tr(zh, "■ 停止录制", "■ Stop recording")
                    } else {
                        tr(zh, "● 追加录制", "● Record & append")
                    }
                })
                .text_color(move || theme().primary_foreground),
            )
    }

    fn files(self, slot: Option<(u8, u8)>, locked: bool) -> impl IntoElement {
        let Self {
            value, message, zh, ..
        } = self;
        let row = view().flex_row().gap_2().child(action(
            tr(zh, "导出 JSON", "Export JSON"),
            false,
            move || {
                let data = value.get_untracked();
                if let Err(e) = data.encode() {
                    message.set(e);
                    return;
                }
                spawn(async move {
                    match file_dialog()
                        .file_name(slot.map_or_else(
                            || "macro.json".into(),
                            |(m, g)| format!("M{m}-G{g}.json"),
                        ))
                        .filter(FileFilter::new("JSON", ["json"]))
                        .save_file()
                        .await
                    {
                        Ok(Some(path)) => {
                            let result = serde_json::to_vec_pretty(&data)
                                .map_err(|e| e.to_string())
                                .and_then(|bytes| {
                                    fs::write(path, bytes).map_err(|e| e.to_string())
                                });
                            message.set(result.map_or_else(
                                |e| e,
                                |_| tr(zh, "宏已导出", "Macro exported").into(),
                            ));
                        }
                        Err(e) => message.set(e),
                        Ok(None) => {}
                    }
                });
            },
        ));
        if locked {
            return row;
        }
        row.child(action(
            tr(zh, "导入 MCK / JSON", "Import MCK / JSON"),
            false,
            move || {
                spawn(async move {
                    let result = file_dialog()
                        .filter(FileFilter::new("Macro", ["mck", "json"]))
                        .open_file()
                        .await;
                    match result.and_then(|p| p.as_deref().map(load).transpose()) {
                        Ok(Some(data)) => {
                            value.set(data);
                            self.refresh();
                            message.set(
                                tr(zh, "已导入，尚未保存", "Imported. Changes are unsaved.").into(),
                            );
                        }
                        Err(e) => message.set(e),
                        Ok(None) => {}
                    }
                });
            },
        ))
    }

    fn controls(self, hint: &'static str) -> impl IntoElement {
        let Self {
            value, message, zh, ..
        } = self;
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(self.recorder())
            .children([true, false].map(move |down| {
                action(
                    if down {
                        tr(zh, "+ 按下", "+ Down")
                    } else {
                        tr(zh, "+ 抬起", "+ Up")
                    },
                    false,
                    move || {
                        value.update(|v| {
                            if v.events.len() < 62 {
                                let usage = v.events.last().map_or(4, |e| e.usage);
                                v.events.push(Event {
                                    usage,
                                    down,
                                    delay_ms: 3,
                                });
                            } else {
                                message.set(tr(zh, "最多 62 个事件", "Maximum 62 events").into());
                            }
                        });
                        self.refresh();
                    },
                )
            }))
            .child(text(hint).text_color(move || theme().muted_foreground))
    }

    fn events(self, locked: bool) -> impl IntoElement {
        let Self { value, zh, .. } = self;
        dynamic(move || {
            self.revision.get();
            let data = value.get_untracked();
            let n = data.events.len();
            let mut list = view().gap_2();
            if !locked {
                list = list.child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(text(tr(zh, "播放次数", "Repeats")))
                        .child(number(data.repeat, move |s| {
                            value.update(|v| v.repeat = s.parse().unwrap_or(0))
                        }))
                        .child(
                            text(tr(
                                zh,
                                "HID 为十进制键码，延时作用在该事件之后。",
                                "HID codes are decimal. Delays follow each event.",
                            ))
                            .text_color(move || theme().muted_foreground),
                        ),
                );
            }
            list.children(data.events.into_iter().enumerate().map(move |(i, e)| {
                let mut row = view().flex_row().items_center().gap_2().child(
                    text(format!("{:02}", i + 1))
                        .w(px(28.))
                        .text_color(move || theme().muted_foreground),
                );
                let direction = move |down| {
                    if down {
                        tr(zh, "↓ 按下", "↓ Down")
                    } else {
                        tr(zh, "↑ 抬起", "↑ Up")
                    }
                };
                if locked {
                    return row.child(text(format!(
                        "{}   {}   +{} ms",
                        key_name(e.usage),
                        direction(e.down),
                        e.delay_ms
                    )));
                }
                let edit = move |f: &dyn Fn(&mut Event)| {
                    value.update(|v| {
                        if let Some(event) = v.events.get_mut(i) {
                            f(event);
                        }
                    })
                };
                row = row
                    .child(
                        text(move || {
                            value.with(|v| {
                                v.events
                                    .get(i)
                                    .map_or_else(String::new, |e| key_name(e.usage))
                            })
                        })
                        .w(px(100.)),
                    )
                    .child(text("HID"))
                    .child(number(e.usage, move |s| {
                        edit(&|e| e.usage = s.parse().unwrap_or(0))
                    }))
                    .child(action(direction(e.down), e.down, move || {
                        edit(&|e| e.down = !e.down);
                        self.refresh();
                    }))
                    .child(text(tr(zh, "延时", "Delay")))
                    .child(number(e.delay_ms, move |s| {
                        edit(&|e| e.delay_ms = s.parse().unwrap_or(0))
                    }))
                    .child(text("ms"));
                for (label, j) in [("↑", i.saturating_sub(1)), ("↓", (i + 1).min(n - 1))] {
                    row = row.child(action(label, false, move || {
                        value.update(|v| v.events.swap(i, j));
                        self.refresh();
                    }));
                }
                row.child(action(tr(zh, "删除", "Delete"), false, move || {
                    value.update(|v| {
                        v.events.remove(i);
                    });
                    self.refresh();
                }))
            }))
        })
    }
}

pub(crate) fn local(value: Signal<Macro>, zh: bool, message: Signal<String>) -> impl IntoElement {
    let panel = Panel {
        value,
        zh,
        message,
        revision: signal(0),
    };
    view()
        .gap_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(panel.files(None, false))
                .child(action(tr(zh, "清空", "Clear"), false, move || {
                    value.set(Macro::default());
                    panel.refresh();
                }))
                .child(
                    text(move || {
                        value.with(|v| {
                            format!(
                                "{} {} · {} / 128 B",
                                v.events.len(),
                                tr(zh, "事件", "events"),
                                v.used()
                            )
                        })
                    })
                    .text_color(move || {
                        if value.with(|v| v.encode().is_err()) {
                            theme().destructive
                        } else {
                            theme().foreground
                        }
                    }),
                ),
        )
        .child(panel.controls(tr(
            zh,
            "失焦停止录制。切换前请保存。",
            "Recording stops on blur. Save before switching.",
        )))
        .child(panel.events(false))
}

pub fn editor(
    draft: Signal<Profile>,
    zh: bool,
    message: Signal<String>,
    initial: Option<(u8, u8)>,
) -> impl IntoElement {
    let (m, g) = initial.unwrap_or_else(|| (draft.with_untracked(|p| p.bank().clamp(1, 4)), 1));
    let bank = signal(m);
    let key = signal(g);
    let selected = computed(move || {
        let (m, g) = (bank.get(), key.get());
        (m, g, draft.with(|p| p.onboard(m, g)))
    });
    view()
        .gap_3()
        .child(dynamic(move || {
            let (m, g) = (bank.get(), key.get());
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .children(
                    (1..=4).map(move |i| action(format!("M{i}"), m == i, move || bank.set(i))),
                )
                .child(text("  /  "))
                .children((1..=5).map(move |i| {
                    let mark = draft.with(|p| match p.onboard(m, i) {
                        Ok(v) if v.events.is_empty() => "○",
                        Ok(_) => "●",
                        Err(_) => "?",
                    });
                    let lock = if m == 4 && i > 1 {
                        tr(zh, " 锁", " Lock")
                    } else {
                        ""
                    };
                    action(format!("{mark} G{i}{lock}"), g == i, move || key.set(i))
                }))
        }))
        .child(dynamic(move || {
            let (m, g, result) = selected.get();
            let locked = m == 4 && g > 1;
            let mut pane = view().gap_3();
            if locked {
                pane = pane.child(text(tr(
                    zh,
                    "与 PC 宏共用 E4 页，仅可查看和导出。",
                    "Shared E4 page with PC macros. Read and export only.",
                )));
            }
            let data = match result {
                Ok(v) => v,
                Err(e) => return pane.child(text(format!("M{m} G{g} · {e}"))),
            };
            let value = signal(data);
            let panel = Panel {
                value,
                zh,
                message,
                revision: signal(0),
            };
            let mut bar = view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(move || {
                        value.with(|v| {
                            format!(
                                "M{m} G{g}   ·   {} {}   ·   {} / 128 B   ·   ×{}",
                                v.events.len(),
                                tr(zh, "事件", "events"),
                                v.used(),
                                v.repeat
                            )
                        })
                    })
                    .text_color(move || {
                        if value.with(|v| v.encode().is_err()) {
                            theme().destructive
                        } else {
                            theme().foreground
                        }
                    }),
                )
                .child(panel.files(Some((m, g)), locked));
            if !locked {
                bar = bar
                    .child(action(tr(zh, "清空", "Clear"), false, move || {
                        value.set(Macro::default());
                        panel.refresh();
                    }))
                    .child(action(
                        tr(zh, "暂存到草稿", "Stage macro"),
                        true,
                        move || {
                            let mut result = Ok(());
                            draft.update(|p| {
                                result = p.edit(Edit::Slot {
                                    m,
                                    g,
                                    value: value.get_untracked(),
                                })
                            });
                            message.set(result.map_or_else(
                                |e| e,
                                |_| format!("M{m} G{g} · {}", tr(zh, "已暂存", "Staged")),
                            ));
                        },
                    ));
            }
            pane = pane.child(bar);
            if !locked {
                pane = pane.child(panel.controls(tr(
                    zh,
                    "失焦停止录制。切换槽位前请暂存。",
                    "Recording stops on blur. Stage before switching slots.",
                )));
            }
            pane.child(panel.events(locked))
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_codes_and_post_event_delay() {
        assert_eq!(usage("KeyA"), Some(4));
        assert_eq!(usage("NumpadEnter"), Some(0x58));
        assert_eq!(usage("ShiftRight"), Some(0xe5));
        let (mut c, mut v) = (Capture::default(), Macro::default());
        for (id, down, time) in [
            (4, false, 0.),
            (4, true, 5.),
            (4, true, 8.),
            (4, false, 25.),
            (5, true, 325.),
        ] {
            assert!(c.push(&mut v, id, down, time));
        }
        assert_eq!(
            v.events.iter().map(|e| e.delay_ms).collect::<Vec<_>>(),
            [20, 300, 3]
        );
        c.rollback(&mut v);
        assert_eq!(v.events.len(), 2);
        assert_eq!(v.events[1].delay_ms, 3);
    }

    #[test]
    fn full_slot_discards_entire_incomplete_chord() {
        let (mut c, mut v) = (Capture::default(), Macro::default());
        for i in 0..60 {
            assert!(c.push(&mut v, 4, i % 2 == 0, i as f64));
        }
        let before = v.clone();
        assert!(c.push(&mut v, 5, true, 60.));
        assert!(!c.push(&mut v, 5, false, 360.));
        assert_eq!(v, before);
    }
}

use k619_core::{
    Edit, MODES, Profile,
    keys::{Binding, KEYS, MEDIA},
};
use k619_hid::{Device, data_dir};
use nsh_base::{button, theme};
use nsh_core::{prelude::*, storage::Storage};
mod board;
mod editor;
mod effects;
mod files;
mod keycaps;
mod local;
mod roller;

const PANEL: AdaptiveColor = AdaptiveColor::rgb(0xffffff, 0x1b1c20);
const SURFACE: AdaptiveColor = AdaptiveColor::rgb(0xf4f5f7, 0x121316);
const LINE: AdaptiveColor = AdaptiveColor::rgb(0xe2e3e8, 0x2e3036);
const RED: AdaptiveColor = AdaptiveColor::rgb(0xc52339, 0xff6576);

fn icon(path: &str, active: bool) -> impl IntoElement {
    let stroke = if active { 0xff6576 } else { 0x9396a2 };
    canvas(
        Painter::new()
            .stroke_color(rgb(stroke))
            .line_width(1.7)
            .stroke_path(&nsh_core::canvas::svg_path(path)),
    )
    .w(px(24.))
    .h(px(24.))
}

#[native_module("app/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

#[derive(Clone, Copy)]
struct Ui {
    owner: Owner,
    local: local::Local,
    action: Signal<usize>,
    history: Signal<Vec<Profile>>,
    cursor: Signal<usize>,
    appearance: Signal<Appearance>,
    slot: Signal<Option<(u8, u8)>>,
    draft: Signal<Profile>,
    base: Signal<Profile>,
    message: Signal<String>,
    connected: Signal<bool>,
    busy: Signal<bool>,
    tab: Signal<usize>,
    zh: Signal<bool>,
    key: Signal<usize>,
    target: Signal<bool>,
    mods: Signal<u8>,
    ink: Signal<[u8; 3]>,
    swatch: Signal<u8>,
    confirm: Signal<bool>,
}
fn chip(label: impl Into<String>, active: bool, press: impl Fn() + 'static) -> impl IntoElement {
    button()
        .px(px(10.))
        .py(px(8.))
        .rounded_md()
        .bg(move || {
            if active {
                rgb(0xcf3046).into()
            } else {
                AdaptiveColor::rgb(0xe8e9ee, 0x2b2d33)
            }
        })
        .hover(|s| {
            s.bg(move || {
                if active {
                    rgb(0xe33950).into()
                } else {
                    theme().muted_foreground.opacity(0.32)
                }
            })
        })
        .on_press(press)
        .child(text(label.into()).text_sm().text_color(move || {
            if active {
                rgb(0xffffff).into()
            } else {
                theme().foreground
            }
        }))
}
fn note(s: impl Into<String>) -> impl IntoElement {
    text(s.into())
        .text_sm()
        .text_color(move || theme().muted_foreground)
}
impl Ui {
    fn t(self, cn: &'static str, en: &'static str) -> &'static str {
        if self.zh.get() { cn } else { en }
    }
    fn dirty(self) -> bool {
        self.draft.with(|p| self.base.with(|b| b != p))
    }
    fn edit(self, e: Edit) {
        if self.busy.get_untracked() {
            return;
        }
        self.draft.update(|p| {
            if let Err(e) = p.edit(e) {
                self.message.set(e)
            }
        });
    }
    fn sync(self, write: bool) {
        if self.busy.get_untracked() || write && !self.connected.get_untracked() {
            return;
        }
        self.busy.set(true);
        self.message.set(String::new());
        let base = self.base.get_untracked();
        let draft = self.draft.get_untracked();
        self.owner.run(|| {
            spawn(async move {
                let result = blocking(move || -> k619_hid::Result<_> {
                    let mut dev = Device::connect()?;
                    let backup = if write {
                        dev.apply(&base, &draft, &data_dir()?.join("backups"))?
                    } else {
                        None
                    };
                    Ok((dev.snapshot()?, backup))
                })
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| {
                    r.map_err(|e| match e {
                        k619_hid::Error::Disconnected
                            if !write && self.base.with_untracked(Profile::is_offline) =>
                        {
                            String::new()
                        }
                        _ => e.to_string(),
                    })
                });
                match result {
                    Ok((p, path)) => {
                        self.connected.set(true);
                        self.history.set(vec![p.clone()]);
                        self.cursor.set(0);
                        self.base.set(p.clone());
                        self.draft.set(p);
                        self.message.set(path.map_or_else(
                            || self.t("已同步", "Synchronized").into(),
                            |p| {
                                format!(
                                    "{}  {}",
                                    self.t("已校验 · 备份", "Verified · Backup"),
                                    p.display()
                                )
                            },
                        ));
                    }
                    Err(e) => {
                        self.confirm.set(false);
                        self.connected.set(false);
                        self.message.set(e)
                    }
                }
                self.busy.set(false);
            })
        });
    }
    fn backup_device(self) {
        if self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        self.owner.run(|| {
            spawn(async move {
                let saved = blocking(|| {
                    let live = Device::connect()?.snapshot()?;
                    k619_hid::archive(&live, &data_dir()?.join("backups"))
                })
                .await;
                self.message.set(match saved {
                    Ok(Ok(path)) => {
                        format!("{}  {}", self.t("已备份", "Backup saved"), path.display())
                    }
                    Ok(Err(e)) => e.to_string(),
                    Err(e) => e.to_string(),
                });
                self.busy.set(false);
            })
        });
    }
    fn toolbar(self) -> impl IntoElement {
        let online = self.connected.get();
        let busy = self.busy.get();
        let dirty = self.dirty();
        nsh_base::title_bar()
            .flex_row()
            .items_center()
            .gap_3()
            .bg(PANEL)
            .border_b_1()
            .border_color(LINE)
            .px_5()
            .h(px(60.))
            .child(image(include_str!("../icon.uri")).w(px(36.)).h(px(36.)))
            .child(text("Open Redragon").text_lg().font_weight(FontWeight(700)))
            .child(view().w(px(1.)).h(px(22.)).bg(LINE))
            .child(text("K619 RGB").font_weight(FontWeight::SEMIBOLD))
            .child(view().w(px(7.)).h(px(7.)).rounded_full().bg(if online {
                rgb(0x41c995)
            } else {
                rgb(0x999ca6)
            }))
            .child(note(if online {
                self.t("已连接", "Connected")
            } else {
                self.t("离线编辑", "Offline workspace")
            }))
            .child(view().flex_1())
            .child(note(if busy {
                self.t("通信中…", "Working…")
            } else if dirty {
                self.t("草稿已修改", "Draft changed")
            } else {
                ""
            }))
            .child((!busy && !self.confirm.get()).then(|| {
                let pos = self.cursor.get();
                view().flex_row().gap_1().children(
                    [
                        (pos.checked_sub(1), self.t("撤销", "Undo")),
                        (
                            (pos + 1 < self.history.with(Vec::len)).then_some(pos + 1),
                            self.t("重做", "Redo"),
                        ),
                    ]
                    .map(move |(dest, label)| {
                        button()
                            .disabled(dest.is_none())
                            .p_2()
                            .on_press(move || {
                                if let Some(i) = dest {
                                    self.cursor.set(i);
                                    self.draft
                                        .set(self.history.with_untracked(|h| h[i].clone()));
                                    self.target.set(false);
                                }
                            })
                            .child(text(label).text_sm().text_color(
                                theme().foreground.opacity(if dest.is_some() {
                                    0.85
                                } else {
                                    0.34
                                }),
                            ))
                    }),
                )
            }))
            .child((!busy && dirty).then(|| {
                chip(self.t("放弃修改", "Discard"), false, move || {
                    self.confirm.set(false);
                    self.target.set(false);
                    self.draft.set(self.base.get_untracked())
                })
            }))
            .child((online && !busy && !dirty).then(|| {
                chip(self.t("备份设备", "Back up device"), false, move || {
                    self.backup_device()
                })
            }))
            .child((!busy && !dirty).then(|| {
                chip(self.t("同步设备", "Sync device"), false, move || {
                    self.sync(false)
                })
            }))
            .child((online && dirty && !busy).then(|| {
                chip(
                    self.t("应用到键盘", "Apply to keyboard"),
                    true,
                    move || self.confirm.set(true),
                )
            }))
    }
    fn navigation(self) -> impl IntoElement {
        let tab = self.tab.get();
        view().bg(PANEL).w(px(96.)).border_r_1().border_color(LINE).p_3().gap_2()
            .children([
                (2,"按键","Keys","M3 5h18v14H3z M6 9h.5m3 0h.5m3 0h.5m3 0h.5M6 12h.5m3 0h.5m3 0h.5m3 0h.5M8 15h8"),
                (1,"灯光","Lighting","M16 15c0-3 3-3 3-7a7 7 0 0 0-14 0c0 4 3 4 3 7zM9 18h6m-5 3h4"),
                (6,"宏库","Library","M4 4h16v16H4z M10 8l6 4-6 4z"),
                (3,"板载宏","Onboard","M5 5h14v14H5z M9 9h6v6H9z M9 2v3m6-3v3M9 19v3m6-3v3M2 9h3m-3 6h3m14-6h3m-3 6h3"),
                (4,"配置","Profiles","M2 6a2 2 0 0 1 2-2h5l3 3h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2z"),
                (5,"设置","Settings","M3 7h4m4 0h10M3 17h10m4 0h4M11 7a2 2 0 1 1-4 0 2 2 0 1 1 4 0M17 17a2 2 0 1 1-4 0 2 2 0 1 1 4 0"),
            ].map(move |(i,cn,en,path)| {
                let active = i == tab;
                button().gap_1().py_3().rounded_lg().items_center()
                    .bg(if active { RED.opacity(0.12) } else { AdaptiveColor::TRANSPARENT })
                    .hover(|s| s.bg(LINE)).on_press(move || {
                        self.confirm.set(false); self.slot.set(None); self.tab.set(i); self.target.set(false); self.mods.set(0)
                    }).child(icon(path,active)).child(text(self.t(cn,en)).text_sm()
                    .text_color(if active { RED } else { theme().muted_foreground }))
            }))
    }
    fn content(self) -> AnyElement {
        let tab = self.tab.get();
        let zh = self.zh.get();
        let (title, body) = match tab {
            3 => (
                self.t("板载宏", "Onboard macros"),
                editor::editor(self.draft, zh, self.message, self.slot.get_untracked())
                    .into_element(),
            ),
            4 => (
                self.t("配置与备份", "Profiles & backups"),
                files::files(self.draft, zh, self.message).into_element(),
            ),
            5 => (self.t("设置", "Settings"), self.settings().into_element()),
            6 => (
                self.t("本地宏库", "Local macro library"),
                self.library().into_element(),
            ),
            _ => return self.workbench(tab == 1).into_element(),
        };
        scroll()
            .flex_1()
            .child(
                view()
                    .p_6()
                    .gap_5()
                    .child(text(title).text_2xl().font_weight(FontWeight::SEMIBOLD))
                    .child(body),
            )
            .into_element()
    }
    fn settings(self) -> impl IntoElement {
        let themes = [
            (Appearance::System, "跟随系统", "System"),
            (Appearance::Light, "浅色", "Light"),
            (Appearance::Dark, "深色", "Dark"),
        ];
        let choices = themes.map(|(a, cn, en)| {
            chip(self.t(cn, en), self.appearance.get() == a, move || {
                set_color_scheme(a);
                self.appearance.set(a);
                let _ = Storage::set_item("appearance", en);
            })
        });
        let languages = [(true, "简体中文"), (false, "English")].map(|(zh, label)| {
            chip(label, self.zh.get() == zh, move || {
                self.zh.set(zh);
                self.message.set(String::new());
                let _ = Storage::set_item("locale", if zh { "zh" } else { "en" });
            })
        });
        view().gap_4()
            .child(text(self.t("外观与语言","Appearance & language")).text_xl())
            .child(view().flex_row().gap_2().children(choices))
            .child(view().flex_row().gap_2().children(languages))
            .child(text(concat!("Open Redragon K619   /   ",env!("CARGO_PKG_VERSION"),"   /   Apache-2.0")).text_lg())
            .child(note("非官方独立项目，与 Redragon 无隶属、合作或赞助关系。商标归各自权利人所有。"))
            .child(note("Unofficial project. No affiliation, partnership or sponsorship with Redragon. Trademarks belong to their owners."))
    }
    fn main_panel(self) -> AnyElement {
        if self.busy.get() {
            return note(self.t("正在通信，请勿拔出设备…", "Keep the keyboard connected…"))
                .into_element();
        }
        if !self.confirm.get() {
            return self.content();
        }
        let warning = self.t(
            "写入会持久更改键盘。将先备份并逐页校验。",
            "Changes persist on the keyboard. The app will back up first and verify each page.",
        );
        let before = self.base.get();
        let after = self.draft.get();
        let changed = (0..KEYS.len())
            .filter(|&i| before.binding(i) != after.binding(i))
            .count();
        let slots = (1..=4)
            .flat_map(|m| (1..=5).map(move |g| (m, g)))
            .filter(|&(m, g)| before.onboard(m, g) != after.onboard(m, g))
            .map(|(m, g)| format!("M{m} G{g}"))
            .collect::<Vec<_>>();
        let summary = format!(
            "{} → {}    ·    {} {changed}    ·    {} {}  {}",
            self.mode_name(before.mode()),
            self.mode_name(after.mode()),
            self.t("改键", "Remaps"),
            self.t("宏", "Macros"),
            slots.len(),
            slots.join(", ")
        );
        view()
            .flex_1()
            .p_6()
            .gap_3()
            .child(text(warning))
            .child(note(summary))
            .child(chip(
                self.t("确认写入", "Confirm write"),
                true,
                move || {
                    self.confirm.set(false);
                    self.sync(true)
                },
            ))
            .child(chip(self.t("取消", "Cancel"), false, move || {
                self.confirm.set(false)
            }))
            .into_element()
    }
}
#[component]
pub fn App() -> impl IntoElement {
    nsh_core::element::desktop::window()
        .id("main")
        .attributes({
            let mut a = nsh_core::desktop::WindowAttributes::default();
            let mut bar = nsh_core::desktop::TitleBarOptions::default();
            bar.style = nsh_core::desktop::TitleBarStyle::Hidden;
            bar.height = Some(px(60.));
            a.title_bar = Some(bar);
            a.min_size = Some(Some(nsh_core::geometry::size(px(1080.), px(620.))));
            a
        })
        .title("Open Redragon K619".to_owned())
        .content(screen)
}
fn screen() -> impl IntoElement {
    let p = Profile::synthetic();
    let appearance = match Storage::get_item("appearance").as_deref() {
        Some("Light") => Appearance::Light,
        Some("System") => Appearance::System,
        _ => Appearance::Dark,
    };
    set_color_scheme(appearance);
    let ui = Ui {
        slot: signal(None),
        local: local::Local::new(),
        action: signal(0),
        history: signal(vec![p.clone()]),
        cursor: signal(0),
        appearance: signal(appearance),
        owner: Owner::current(),
        draft: signal(p.clone()),
        base: signal(p),
        message: signal(String::new()),
        busy: signal(false),
        connected: signal(false),
        zh: signal(
            Storage::get_item("locale").map_or_else(|| locale().language() == "zh", |s| s == "zh"),
        ),
        tab: signal(2),
        key: signal(KEYS.iter().position(|k| k.name == "E").unwrap()),
        target: signal(false),
        mods: signal(0),
        ink: signal([78, 205, 196]),
        swatch: signal(0),
        confirm: signal(false),
    };
    ui.sync(false);
    set_interval(std::time::Duration::from_secs(5), move || {
        if ui.busy.get_untracked() {
            return;
        }
        spawn(async move {
            if let Ok(Ok(list)) = blocking(k619_hid::enumerate).await
                && !ui.busy.get_untracked()
            {
                if list.is_empty() && ui.connected.get_untracked() {
                    ui.connected.set(false);
                    ui.confirm.set(false);
                    ui.message.set(ui.t("设备已断开", "Disconnected").into());
                } else if list.len() == 1
                    && !ui.connected.get_untracked()
                    && !ui.dirty()
                    && matches!(ui.tab.get_untracked(), 1 | 2)
                {
                    ui.sync(false);
                }
            }
        });
    });
    effect(move || {
        let draft = ui.draft.get();
        let pos = ui.cursor.get_untracked();
        if ui.history.with_untracked(|h| h[pos] != draft) {
            ui.history.update(|h| {
                h.truncate(pos + 1);
                h.push(draft);
                if h.len() > 51 {
                    h.remove(0);
                }
                ui.cursor.set(h.len() - 1);
            });
        }
    });
    view()
        .flex_1()
        .bg(SURFACE)
        .text_color(move || theme().foreground)
        .child(dynamic(move || ui.toolbar()))
        .child(
            view()
                .flex_row()
                .flex_1()
                .child(dynamic(move || ui.navigation()))
                .child(dynamic(move || ui.main_panel())),
        )
        .child(
            view()
                .px_5()
                .py_2()
                .flex_row()
                .items_center()
                .gap_3()
                .bg(PANEL)
                .border_t_1()
                .border_color(LINE)
                .child(
                    text(move || {
                        let msg = ui.message.get();
                        if msg.is_empty() && ui.base.with(Profile::is_offline) {
                            ui.t(
                                "离线编辑 · 可在「配置」中另存草稿。",
                                "Offline editing · Save a copy of your draft in Profiles.",
                            )
                            .to_owned()
                        } else if msg.is_empty() {
                            ui.t(
                                "修改先保存在草稿中，确认后才写入键盘。",
                                "Changes stay in the draft until you confirm a write.",
                            )
                            .to_owned()
                        } else {
                            msg
                        }
                    })
                    .text_sm()
                    .text_color(theme().muted_foreground)
                    .flex_1(),
                )
                .child(note("K619 RGB   /   ANSI 104"))
                .child(
                    text(move || {
                        format!(
                            "{} M{}",
                            ui.t("板载组", "Bank"),
                            ui.draft.with(|p| p.bank().clamp(1, 4))
                        )
                    })
                    .text_sm()
                    .text_color(theme().muted_foreground),
                ),
        )
}

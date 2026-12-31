//! Local, CLI-compatible macro drafts. Profile access is read-only, for planning.
use super::*;
use k619_core::library::{Entry, Library};
use std::{
    fs,
    io::{Read, Write},
    path::PathBuf,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const LIMIT: u64 = 1 << 20;

fn path() -> Result<PathBuf> {
    let dir = data_dir()?;
    fs::create_dir_all(&dir)?;
    if !fs::symlink_metadata(&dir)?.is_dir() {
        return Err("Unsafe data directory".into());
    }
    Ok(dir.join("macros.json"))
}

fn read() -> Result<Library> {
    let file = path()?;
    match fs::symlink_metadata(&file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Library {
                version: 1,
                entries: vec![],
            });
        }
        Err(e) => return Err(e.into()),
        Ok(m) if !m.is_file() => return Err("Expected a regular library file".into()),
        _ => {}
    }
    let mut bytes = Vec::new();
    fs::File::open(file)?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err("Library exceeds 1 MiB".into());
    }
    let lib: Library = serde_json::from_slice(&bytes)?;
    lib.validate()?;
    if serde_json::to_value(&lib)? != serde_json::from_slice::<serde_json::Value>(&bytes)? {
        return Err("Unsupported fields in macro library".into());
    }
    Ok(lib)
}

fn save(lib: &Library) -> Result<()> {
    lib.validate()?;
    let bytes = serde_json::to_vec_pretty(lib)?;
    if bytes.len() as u64 > LIMIT {
        return Err("Library exceeds 1 MiB".into());
    }
    let path = path()?;
    let tmp = path.with_added_extension(format!("{}.tmp", std::process::id()));
    let mut opts = fs::File::options();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(&tmp)?;
    let result = file.write_all(&bytes).and_then(|_| file.sync_all());
    drop(file);
    if let Err(e) = result.and_then(|_| fs::rename(&tmp, path)) {
        let _ = fs::remove_file(tmp);
        return Err(e.into());
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub(super) struct Local {
    lib: Signal<Result<Library>>,
    selected: Signal<Option<usize>>,
}

impl Local {
    pub(super) fn new() -> Self {
        Self {
            lib: signal_with(read(), SignalEquals::Never),
            selected: signal(None),
        }
    }
}

fn binding(lib: &Library, key: &str) -> Option<usize> {
    lib.entries
        .iter()
        .position(|e| e.keys.iter().any(|k| k == key))
}

impl Ui {
    fn change_library(self, edit: impl FnOnce(&mut Library) -> Result<()>) {
        let local = self.local;
        let result = (|| -> Result<()> {
            let mut lib = read()?;
            let old = local
                .lib
                .with_untracked(|r| r.as_ref().ok().map(serde_json::to_value));
            if old.transpose()? != Some(serde_json::to_value(&lib)?) {
                return Err(self
                    .t("宏库已改变，请重新加载", "Library changed. Reload first.")
                    .into());
            }
            let before = lib.entries.len();
            edit(&mut lib)?;
            save(&lib)?;
            match lib.entries.len().cmp(&before) {
                std::cmp::Ordering::Less => local.selected.set(None),
                std::cmp::Ordering::Greater => local.selected.set(Some(before)),
                _ => {}
            }
            local.lib.set(Ok(lib));
            Ok(())
        })();
        self.message.set(result.map_or_else(
            |e| e.to_string(),
            |_| self.t("已保存到本地宏库", "Saved to local library").into(),
        ));
    }

    pub(super) fn bound(self, key: usize) -> bool {
        self.local.lib.with(|r| {
            r.as_ref()
                .is_ok_and(|lib| binding(lib, KEYS[key].name).is_some())
        })
    }

    fn delete_button(self, i: usize) -> impl IntoElement {
        let confirm = signal(false);
        dynamic(move || {
            let label = if confirm.get() {
                self.t("确认删除", "Confirm delete")
            } else {
                self.t("删除", "Delete")
            };
            chip(label, false, move || {
                if confirm.get_untracked() {
                    self.change_library(|lib| {
                        lib.entries.remove(i);
                        Ok(())
                    });
                } else {
                    confirm.set(true)
                }
            })
        })
    }

    pub(super) fn bindings(self) -> impl IntoElement {
        let key = KEYS[self.key.get()].name;
        let mut row = view()
            .gap_2()
            .child(note(self.t(
                "本地宏草稿 · 不写入键盘",
                "Local macro draft · Offline only",
            )))
            .child(chip(
                self.t("管理宏库", "Manage macros"),
                false,
                move || self.tab.set(6),
            ));
        self.local.lib.with(|r| {
            let lib = match r {
                Ok(lib) => lib,
                Err(e) => return row.child(note(e.to_string())),
            };
            if let Some(i) = binding(lib, key) {
                row = row.child(text(lib.entries[i].name.clone())).child(chip(
                    self.t("解绑", "Unbind"),
                    false,
                    move || {
                        self.change_library(|lib| {
                            lib.entries[i].keys.retain(|k| k != key);
                            Ok(())
                        })
                    },
                ));
            } else if lib.entries.is_empty() {
                row = row.child(note(self.t(
                    "先在宏库中新建或导入宏。",
                    "Create or import a macro in the library first.",
                )));
            } else if key != "Fn" {
                for (i, e) in lib.entries.iter().enumerate() {
                    row = row.child(chip(format!("+ {}", e.name), false, move || {
                        self.change_library(|lib| {
                            lib.entries[i].keys.push(key.into());
                            self.draft.with_untracked(|p| lib.plan(p).map(|_| ()))?;
                            Ok(())
                        })
                    }));
                }
            }
            row
        })
    }

    pub(super) fn library(self) -> impl IntoElement {
        let Local { lib, selected } = self.local;
        let current = selected.get();
        let reload = chip(self.t("重新加载", "Reload"), false, move || {
            selected.set(None);
            lib.set(read());
        });
        let page = view().gap_3().child(note(self.t(
            "仅保存在本机。请在键盘上选键绑定，草稿不会写入设备。",
            "Saved locally. Select a key to bind a macro. Drafts never write to the device.",
        )));
        lib.with(|result| {
            let data = match result {
                Ok(data) => data,
                Err(e) => return page.child(note(e.to_string())).child(reload),
            };
            let mut list = view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .child(reload)
                .child(chip(
                    self.t("+ 新建", "+ New"),
                    current.is_none(),
                    move || selected.set(None),
                ));
            for (i, e) in data.entries.iter().enumerate() {
                let label = if e.keys.is_empty() {
                    e.name.clone()
                } else {
                    format!("{} · {}", e.name, e.keys.join(", "))
                };
                list = list.child(chip(label, current == Some(i), move || {
                    selected.set(Some(i))
                }));
            }
            let entry = current.map(|i| &data.entries[i]);
            let name = signal(entry.map(|e| e.name.clone()).unwrap_or_default());
            let value = signal(entry.map(|e| e.value.clone()).unwrap_or_default());
            let mut bar = view()
                .flex_row()
                .gap_2()
                .items_center()
                .child(text(self.t("宏名称", "Name")))
                .child(
                    nsh_core::element::input()
                        .w(px(240.))
                        .h(px(34.))
                        .px_2()
                        .rounded_md()
                        .bg(move || theme().muted)
                        .text_color(move || theme().foreground)
                        .default_value(name.get_untracked())
                        .on_change(move |s: &str| name.set(s.into())),
                )
                .child(chip(self.t("保存", "Save"), true, move || {
                    self.change_library(|lib| {
                        let mut entry = Entry {
                            name: name.get_untracked().trim().into(),
                            value: value.get_untracked(),
                            keys: vec![],
                        };
                        if let Some(i) = current {
                            entry.keys = std::mem::take(&mut lib.entries[i].keys);
                            lib.entries[i] = entry;
                        } else {
                            lib.entries.push(entry);
                        }
                        Ok(())
                    });
                }));
            if let Some(i) = current {
                if data.entries[i].keys.is_empty() {
                    bar = bar.child(self.delete_button(i));
                } else {
                    bar = bar.child(note(self.t("删除前请先解绑", "Unbind before deleting")));
                }
            }

            let preview = move || {
                lib.with(|r| {
                    let Ok(data) = r else { return String::new() };
                    let label = self.t(
                        "离线预览 · 已分配宏数",
                        "Offline preview · Allocated macros",
                    );
                    self.draft.with(|p| match data.plan(p) {
                        Ok(plan) => format!("{label} · {}", plan.len()),
                        Err(e) => e,
                    })
                })
            };
            page.child(list)
                .child(text(preview).text_sm())
                .child(
                    view()
                        .bg(PANEL)
                        .rounded_lg()
                        .p_5()
                        .gap_4()
                        .child(bar)
                        .child(editor::local(value, self.zh.get(), self.message)),
                )
                .child(path().ok().map(|p| note(p.display().to_string())))
        })
    }
}

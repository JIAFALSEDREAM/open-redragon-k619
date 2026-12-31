use k619_core::Profile;
use k619_hid::{backup, data_dir};
use nsh_base::{button, theme};
use nsh_core::prelude::*;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const LIMIT: u64 = 1024 * 1024;

fn tr(zh: bool, cn: &'static str, en: &'static str) -> &'static str {
    if zh { cn } else { en }
}

fn directory(history: bool) -> Result<PathBuf> {
    let root = data_dir()?;
    let path = root.join(if history { "backups" } else { "profiles" });
    for dir in [&root, &path] {
        fs::create_dir_all(dir)?;
        if !fs::symlink_metadata(dir)?.is_dir() {
            return Err("Unsafe data directory".into());
        }
    }
    Ok(path)
}

fn valid_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_uppercase();
    !name.is_empty()
        && name.len() <= 160
        && !name.starts_with('.')
        && !name.ends_with('.')
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || " _-.()".contains(c))
        && !matches!(stem.as_str(), "CON" | "AUX" | "PRN" | "NUL")
        && !["COM", "LPT"].iter().any(|prefix| {
            stem.strip_prefix(prefix)
                .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
        })
}

fn json(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
}

fn entries(history: bool) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(directory(history)?)? {
        let entry = entry?;
        if entry.file_type()?.is_file() && json(&entry.path()) {
            paths.push(entry.path());
        }
    }
    paths.sort();
    if history {
        paths.reverse();
    }
    Ok(paths)
}

fn read_profile(path: &Path, zh: bool) -> Result<Profile> {
    if !path.is_absolute() || !json(path) || !fs::symlink_metadata(path)?.is_file() {
        return Err(tr(zh, "请选择普通 JSON 文件", "Select a regular JSON file").into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(tr(zh, "配置文件超过 1 MiB", "Profile exceeds 1 MiB").into());
    }
    Ok(Profile::from_json(&bytes)?)
}

#[derive(Clone, Copy)]
struct Files {
    draft: Signal<Profile>,
    zh: bool,
    message: Signal<String>,
    refresh: Signal<u32>,
}

impl Files {
    fn report(self, result: Result<()>, success: &str) {
        self.message.set(match result {
            Ok(()) => success.to_owned(),
            Err(e) => format!(
                "{} · {e}",
                tr(self.zh, "文件操作失败", "File operation failed")
            ),
        });
    }

    fn load(self, path: &Path, history: Option<bool>) -> Result<()> {
        if let Some(kind) = history
            && path.parent() != Some(directory(kind)?.as_path())
        {
            return Err("Invalid profile path".into());
        }
        let imported = read_profile(path, self.zh)?;
        let next = self.draft.get_untracked().restore(&imported)?;
        self.draft.set(next);
        Ok(())
    }

    fn save(self, mut path: PathBuf) -> Result<()> {
        if path.extension().is_none() {
            path.set_extension("json");
        }
        if !path.is_absolute() || !json(&path) {
            return Err(tr(self.zh, "请使用 .json 扩展名", "Use a .json extension").into());
        }
        if path.try_exists()? {
            return Err(tr(
                self.zh,
                "文件已存在，请换个名称",
                "File exists. Choose another name",
            )
            .into());
        }
        backup(&self.draft.get_untracked(), &path)?;
        self.refresh.update(|v| *v += 1);
        Ok(())
    }

    fn save_as(self, name: &str) -> Result<()> {
        let name = name.trim();
        if !valid_name(name) {
            return Err(tr(
                self.zh,
                "请输入有效配置名，可用文字、数字、空格及 _-.()",
                "Use letters, numbers, spaces or _-.() in the profile name",
            )
            .into());
        }
        self.save(directory(false)?.join(format!("{name}.json")))
    }

    async fn dialog(self, export: bool) {
        let zh = self.zh;
        let dialog = file_dialog().filter(FileFilter::new("JSON", ["json"]));
        let selection = if export {
            dialog.file_name("K619.json").save_file().await
        } else {
            dialog.open_file().await
        };
        match selection {
            Ok(None) => (),
            Err(e) => self.report(Err(e.into()), ""),
            Ok(Some(path)) if export => {
                self.report(self.save(path), tr(zh, "已导出草稿", "Draft exported"))
            }
            Ok(Some(path)) => self.report(
                self.load(&path, None),
                tr(zh, "已导入草稿", "Imported into draft"),
            ),
        }
    }

    fn list(self, history: bool) -> impl IntoElement {
        let zh = self.zh;
        dynamic(move || {
            self.refresh.get();
            let mut rows = view().gap_1();
            let paths = match entries(history) {
                Ok(paths) => paths,
                Err(e) => {
                    self.report(Err(e), "");
                    return rows.child(hint(tr(zh, "无法读取目录", "Could not read directory")));
                }
            };
            if paths.is_empty() {
                return rows.child(hint(if history {
                    tr(zh, "暂无历史备份", "No backups yet")
                } else {
                    tr(zh, "暂无本地配置", "No saved profiles")
                }));
            }
            for path in paths {
                let name = path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                let label = if history {
                    tr(zh, "恢复至草稿", "Restore to draft")
                } else {
                    tr(zh, "加载至草稿", "Load into draft")
                };
                rows = rows.child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            text(name)
                                .flex_1()
                                .truncate()
                                .text_sm()
                                .text_color(|| theme().foreground),
                        )
                        .child(action(label, move || {
                            self.report(
                                self.load(&path, Some(history)),
                                tr(
                                    zh,
                                    "草稿已更新，尚未应用",
                                    "Draft updated. Changes have not been applied",
                                ),
                            )
                        })),
                );
            }
            rows
        })
    }
}

fn action(label: &'static str, on_press: impl Fn() + 'static) -> impl IntoElement {
    button()
        .px_3()
        .py_2()
        .rounded_md()
        .bg(|| theme().secondary)
        .hover(|s| s.bg(|| theme().accent))
        .on_press(on_press)
        .child(
            text(label)
                .text_sm()
                .text_color(|| theme().secondary_foreground),
        )
}

fn hint(label: &'static str) -> impl IntoElement {
    text(label)
        .text_sm()
        .text_color(|| theme().muted_foreground)
}

fn section(label: &'static str, body: impl IntoElement) -> impl IntoElement {
    view()
        .gap_2()
        .p_4()
        .rounded_md()
        .bg(|| theme().card)
        .border_1()
        .border_color(|| theme().border)
        .child(text(label).text_lg().text_color(|| theme().card_foreground))
        .child(body)
}

pub fn files(draft: Signal<Profile>, zh: bool, message: Signal<String>) -> impl IntoElement {
    let state = Files {
        draft,
        zh,
        message,
        refresh: signal(0),
    };
    let name = signal(String::new());
    let toolbar = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(hint(tr(
            zh,
            "加载或恢复会更新草稿，点击应用后才写入键盘。",
            "Only Apply writes the draft to the keyboard.",
        )))
        .child(view().flex_1())
        .child(action(tr(zh, "导入 JSON", "Import JSON"), move || {
            spawn(state.dialog(false));
        }))
        .child(action(tr(zh, "导出 JSON", "Export JSON"), move || {
            spawn(state.dialog(true));
        }))
        .child(action(tr(zh, "刷新", "Refresh"), move || {
            state.refresh.update(|v| *v += 1)
        }));
    let save = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            nsh_core::element::input()
                .flex_1()
                .px_3()
                .py_2()
                .rounded_md()
                .border_1()
                .border_color(|| theme().input)
                .text_color(|| theme().foreground)
                .placeholder(tr(zh, "新配置名称", "New profile name"))
                .value(name)
                .on_change(move |s: &str| name.set(s.to_owned())),
        )
        .child(action(tr(zh, "另存草稿", "Save draft as"), move || {
            let result = state.save_as(&name.get_untracked());
            if result.is_ok() {
                name.set(String::new());
            }
            state.report(result, tr(zh, "已保存本地配置", "Profile saved locally"));
        }));
    view()
        .gap_3()
        .child(toolbar)
        .child(section(
            tr(zh, "本地配置", "Local profiles"),
            view().gap_3().child(save).child(state.list(false)),
        ))
        .child(section(
            tr(zh, "历史备份", "Backup history"),
            state.list(true),
        ))
}

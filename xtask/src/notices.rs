use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::env::consts::OS;
use std::fs;
use std::path::Path;
use std::process::Command;

fn cargo(dir: &Path, args: &str, host: &str, features: &[String]) -> Result<String> {
    let output = Command::new("cargo")
        .current_dir(dir)
        .args(args.split_ascii_whitespace())
        .arg(host)
        .args(features)
        .output()?;
    ensure!(
        output.status.success(),
        "cargo {} failed in {}: {}",
        args,
        dir.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout)?)
}

fn field<'a>(pkg: &'a Value, key: &str) -> Result<&'a str> {
    pkg[key]
        .as_str()
        .with_context(|| format!("Missing Cargo field {key}"))
}

fn packages(host: &str, runner: Option<&Path>) -> Result<BTreeMap<String, Value>> {
    let mut packages = BTreeMap::new();
    for workspace in std::iter::once(None).chain(runner.map(Some)) {
        let dir = workspace.map_or_else(|| ".".into(), |root| root.join(format!("rust-{OS}")));
        let mut flags = Vec::new();
        let mut selected = BTreeSet::new();
        if workspace.is_some() {
            // Match NSH 0.12's desktop features and exclude unrelated generated hosts.
            let mut features = format!("nsh-platform-{OS}/editor,nsh-platform-{OS}/highlight");
            if OS != "macos" {
                features.push_str(&format!(",nsh-platform-{OS}/webp"));
            }
            flags.extend(["--features".into(), features]);
            let args = "tree --locked --prefix none --edges normal,build --format {p} --target";
            for line in cargo(&dir, args, host, &flags)?.lines() {
                let mut parts = line.split_whitespace();
                let name = parts.next().context("Missing cargo tree package")?;
                let version = parts.next().context("Missing cargo tree version")?;
                selected.insert(format!("{name} {version}"));
            }
        }
        let args = "metadata --format-version=1 --locked --filter-platform";
        let mut data: Value = serde_json::from_str(&cargo(&dir, args, host, &flags)?)?;
        let mut missing = selected.clone();
        let crates = data["packages"]
            .as_array_mut()
            .context("Missing Cargo packages")?;
        for pkg in crates {
            let label = format!("{} v{}", field(pkg, "name")?, field(pkg, "version")?);
            missing.remove(&label);
            if !pkg["source"].is_null() && (workspace.is_none() || selected.contains(&label)) {
                packages.insert(field(pkg, "id")?.to_owned(), pkg.take());
            }
        }
        ensure!(
            missing.is_empty(),
            "Missing runner package metadata: {missing:?}"
        );
    }
    Ok(packages)
}

fn copy_tree(root: &Path, dest: &Path) -> Result<()> {
    fs::create_dir(dest)?;
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let target = dest.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

// These .crate archives omit their repository-level license.
fn mit_notice(root: &Path, pkg: &Value, repo: &str) -> Result<Option<String>> {
    let info = root.join(".cargo_vcs_info.json");
    if !info.try_exists()? {
        return Ok(None);
    }
    let vcs: Value = serde_json::from_slice(&fs::read(info)?)?;
    let sha = field(&vcs["git"], "sha1")?;
    let mut filename = "LICENSE";
    let credit = match sha {
        _ if repo == "https://github.com/madsmtm/objc2" && !sha.is_empty() => {
            filename = "LICENSE.md";
            let authors = pkg["authors"]
                .as_array()
                .context("Missing authors")?
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            if authors.is_empty() {
                "objc2 contributors".into()
            } else {
                authors
            }
        }
        "c74da34971bf2dceb597dedb937e7dbbf83a96dc" => {
            "Copyright (c) 2018 Visly Inc.\nCopyright (c) 2026 Taffy Authors".into()
        }
        "0bb77cb3448100b8f560abf796014c8b85d75e23" => {
            "Copyright (c) 2013-2017 by the WOFF2 Authors.\nCopyright (c) 2025 by Nico Burns."
                .into()
        }
        "5f3ea5ba03395f2f2908e3587e01788cfdfd3555" => "Copyright (c) 2021 Longbridge".into(),
        _ => return Ok(None),
    };
    let text = include_str!("../MIT.txt");
    Ok(Some(format!(
        "{repo}/blob/{sha}/{filename}\n{credit}\n\n{text}"
    )))
}

pub fn notices(dest: &Path, host: &str, runner: Option<&Path>) -> Result<()> {
    fs::create_dir_all(dest)?;
    let mut index = String::from("Package\tDeclared license\tRepository\tLicense files\n");
    let mut review = Vec::new();
    for (key, pkg) in packages(host, runner)? {
        let name = field(&pkg, "name")?;
        let version = field(&pkg, "version")?;
        let root = Path::new(field(&pkg, "manifest_path")?)
            .parent()
            .context("Missing crate root")?;
        let folder = dest.join(format!("{name}-{version}"));
        fs::create_dir(&folder).with_context(|| folder.display().to_string())?;
        let license = pkg["license"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("UNKNOWN");
        let repo = pkg["repository"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(&key);
        let mut files = BTreeSet::new();
        for entry in fs::read_dir(root)? {
            let entry = entry?;
            let path = entry.path();
            let upper = entry.file_name().to_string_lossy().to_uppercase();
            if path.is_file()
                && ["LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT"]
                    .iter()
                    .any(|prefix| upper.starts_with(prefix))
            {
                files.insert(path);
            }
        }
        if let Some(file) = pkg["license_file"].as_str().filter(|s| !s.is_empty()) {
            files.insert(root.join(file));
        }
        for path in &files {
            fs::copy(
                path,
                folder.join(path.file_name().context("Invalid license path")?),
            )?;
        }
        if name == "hidapi" {
            fs::copy(
                root.join("etc/hidapi/LICENSE-bsd.txt"),
                folder.join("HIDAPI-BSD.txt"),
            )?;
        }
        if license == "MPL-2.0" {
            copy_tree(root, &folder.join("source"))?;
        }
        if files.is_empty() {
            if matches!(license, "Apache-2.0" | "MIT/Apache-2.0") {
                fs::copy("LICENSE", folder.join("Apache-2.0.txt"))?;
            } else if license.contains("MIT") {
                let Some(text) = mit_notice(root, &pkg, repo)? else {
                    review.push(format!("Missing MIT notice: {key}"));
                    continue;
                };
                fs::write(folder.join("MIT.txt"), text)?;
            } else {
                review.push(format!("Missing text: {key}"));
            }
        }
        let mut names = Vec::new();
        for entry in fs::read_dir(&folder)? {
            names.push(entry?.file_name().to_string_lossy().into_owned());
        }
        names.sort();
        index.push_str(&format!(
            "{name} {version}\t{license}\t{repo}\t{}\n",
            names.join(", ")
        ));
    }
    fs::write(dest.join("THIRD-PARTY.tsv"), index)?;
    ensure!(review.is_empty(), "{}", review.join("\n"));
    Ok(())
}

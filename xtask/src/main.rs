mod notices;
use anyhow::{Context, Result, bail, ensure};
use base64::prelude::*;
use notices::notices;
use std::{
    env::{self, consts::OS},
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const NAME: &str = "open-redragon-k619";
const WINDOWS: &str = if cfg!(all(windows, target_arch = "aarch64")) {
    "aarch64-pc-windows-msvc"
} else {
    "x86_64-pc-windows-msvc"
};

fn run(cmd: &mut Command) -> Result<()> {
    let status = cmd.status().with_context(|| format!("starting {cmd:?}"))?;
    ensure!(status.success(), "{cmd:?} failed: {status}");
    Ok(())
}
fn output(cmd: &mut Command) -> Result<Vec<u8>> {
    let out = cmd.output().with_context(|| format!("starting {cmd:?}"))?;
    ensure!(
        out.status.success(),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(out.stdout)
}
fn copy(src: impl AsRef<Path>, dst: impl AsRef<Path>) -> Result<()> {
    let (src, dst) = (src.as_ref(), dst.as_ref());
    fs::create_dir_all(dst.parent().unwrap())?;
    fs::copy(src, dst).with_context(|| format!("copying {}", src.display()))?;
    Ok(())
}
fn readmes(dir: &Path) -> Result<()> {
    for file in ["README.md", "README.en.md", "LICENSE", "app/icon.svg"] {
        copy(file, dir.join(file))?;
    }
    Ok(())
}
fn icon() -> Result<()> {
    let sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut pixels = Vec::new();
    let mut uri = String::new();
    for size in sizes {
        let dim = size.to_string();
        let png =
            output(Command::new("rsvg-convert").args(["-w", &dim, "-h", &dim, "app/icon.svg"]))?;
        if size == 128 {
            uri = format!("data:image/png;base64,{}", BASE64_STANDARD.encode(&png));
        }
        // ICO encodes a 256px dimension as zero.
        ico.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend(((6 + 16 * sizes.len() + pixels.len()) as u32).to_le_bytes());
        pixels.extend(png);
    }
    ico.extend(pixels);
    fs::write("app/icon.ico", ico)?;
    fs::write("app/icon.uri", uri)?;
    Ok(())
}
fn build(cmd: &str) -> Command {
    let mut cargo = Command::new("cargo");
    cargo
        .env(
            "CARGO_TARGET_DIR",
            env::current_dir().unwrap().join("target"),
        )
        .args([cmd, "--release", "--locked"]);
    cargo
}
fn portable(tmp: &Path, bundle: &Path) -> Result<()> {
    run(build("build").args(["--bin", "k619ctl", "--target", WINDOWS]))?;
    let res = tmp.join("icon.res");
    let mut rc = Command::new(env::var_os("K619_RC").unwrap_or_else(|| "llvm-rc".into()));
    if rc.get_program() == "llvm-rc" {
        rc.arg("/no-preprocess");
    }
    run(rc.current_dir("app").arg("/fo").arg(&res).arg("icon.rc"))?;
    // Limit the measured size optimizations to the Windows portable GUI.
    run(build("rustc")
        .env("CARGO_PROFILE_RELEASE_LTO", "fat")
        .env("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "1")
        .args(["--target", WINDOWS, "-p", NAME, "--bin", NAME, "--", "-C"])
        .arg(format!("link-arg={}", res.display())))?;
    for bin in ["open-redragon-k619.exe", "k619ctl.exe"] {
        copy(
            Path::new("target").join(WINDOWS).join("release").join(bin),
            bundle.join(bin),
        )?;
    }
    Ok(())
}
fn native(tmp: &Path, bundle: &Path, target: &str) -> Result<()> {
    let version = String::from_utf8(output(Command::new("nsh").arg("--version"))?)?;
    ensure!(
        version
            .split_whitespace()
            .any(|v| matches!(v, "0.12.0" | "v0.12.0")),
        "Install NSH v0.12.0"
    );
    let mut cli_build = build("build");
    cli_build.args(["--bin", "k619ctl"]);
    let mut cli_dir = PathBuf::from("target");
    let mut nsh = Command::new("nsh");
    nsh.current_dir("app")
        .env("CARGO_TARGET_DIR", env::current_dir()?.join("target"))
        .args(["package", "--target", OS]);
    if OS == "macos" && target == "x86_64-apple-darwin" {
        cli_build.args(["--target", target]);
        cli_dir.push(target);
        nsh.args(["--arch", "x86_64"]);
    }
    run(&mut cli_build)?;
    let out = tmp.join("native");
    run(nsh.arg("--out").arg(&out))?;
    let suffix = match OS {
        "windows" => ".zip",
        "macos" => ".app",
        "linux" => ".tar.gz",
        _ => bail!("Unsupported platform"),
    };
    let mut packages = Vec::new();
    for item in fs::read_dir(out)? {
        let name = item?.file_name();
        if name.to_string_lossy().ends_with(suffix) {
            packages.push(name);
        }
    }
    ensure!(
        packages.len() == 1,
        "Expected one {suffix} package, got {packages:?}"
    );
    fs::rename(
        tmp.join("native").join(&packages[0]),
        bundle.join(&packages[0]),
    )?;
    let cli = format!("k619ctl{}", env::consts::EXE_SUFFIX);
    copy(cli_dir.join("release").join(&cli), bundle.join(cli))?;
    copy("udev/70-k619.rules", bundle.join("udev/70-k619.rules"))?;
    copy(
        "app/.nsh/rust-describe/Cargo.lock",
        bundle.join("runner.lock"),
    )
}
fn archive(tmp: &Path, host: &str, windows: bool) -> Result<PathBuf> {
    let folder = if windows {
        "Open Redragon K619"
    } else {
        "k619"
    };
    let bundle = tmp.join(folder);
    readmes(&bundle)?;
    copy("Cargo.lock", bundle.join("Cargo.lock"))?;
    if windows {
        portable(tmp, &bundle)?;
    } else {
        native(tmp, &bundle, host)?;
    }
    notices(
        &bundle.join("licenses"),
        host,
        (!windows).then_some(Path::new("app/.nsh/rust-describe")),
    )?;
    let tag = if windows {
        if host == "aarch64-pc-windows-msvc" {
            "windows-arm64-portable"
        } else {
            "windows-x64-portable"
        }
    } else {
        host
    };
    let zip = windows || cfg!(windows);
    let ext = if zip { "zip" } else { "tar.gz" };
    let file = env::current_dir()?.join(format!("target/k619-{VERSION}-{tag}.{ext}"));
    // Windows ships bsdtar, which selects ZIP from the file extension.
    run(Command::new(if zip && !cfg!(windows) {
        "bsdtar"
    } else {
        "tar"
    })
    .current_dir(tmp)
    .arg(if zip { "-acf" } else { "-czf" })
    .arg(&file)
    .arg(folder))?;
    Ok(file)
}
fn main() -> Result<()> {
    env::set_current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap())?;
    let args: Vec<_> = env::args().skip(1).collect();
    let usage = "cargo xtask <package|macos-intel|linux|deb|windows|icon>";
    let task = match args.as_slice() {
        #[cfg(target_os = "macos")]
        [cmd] if cmd == "macos-intel" => cmd,
        [cmd] if cmd == "icon" => return icon(),
        [cmd] if matches!(cmd.as_str(), "package" | "linux" | "deb" | "windows") => cmd,
        [cmd] if matches!(cmd.as_str(), "--help" | "-h") => {
            println!("{usage}");
            return Ok(());
        }
        _ => bail!("{usage}"),
    };
    let rustc = String::from_utf8(output(Command::new("rustc").arg("-vV"))?)?;
    let host = rustc
        .lines()
        .find_map(|s| s.strip_prefix("host: "))
        .context("Missing rustc host")?;
    let target = env::current_dir()?.join("target");
    fs::create_dir_all(&target)?;
    let tmp = tempfile::tempdir_in(target)?;
    let path = match task.as_str() {
        #[cfg(target_os = "linux")]
        "linux" | "deb" => return linux(tmp.path(), host, task == "linux"),
        #[cfg(not(target_os = "linux"))]
        "linux" | "deb" => bail!("Linux packaging requires Linux"),
        #[cfg(target_os = "macos")]
        "macos-intel" => archive(tmp.path(), "x86_64-apple-darwin", false)?,
        "windows" => archive(tmp.path(), WINDOWS, true)?,
        _ => archive(tmp.path(), host, false)?,
    };
    println!("{}", path.display());
    Ok(())
}

#[cfg(target_os = "linux")]
fn linux(tmp: &Path, host: &str, all_formats: bool) -> Result<()> {
    if all_formats {
        ensure!(
            matches!(env::consts::ARCH, "x86_64" | "aarch64"),
            "Linux packages support native x86_64 and aarch64"
        );
    }
    let root = tmp.join("stage");
    stage(&root, host)?;
    println!("{}", deb(&root)?.display());
    if all_formats {
        println!("{}", rpm(tmp, &root)?.display());
        // Reuse the installed files once both package builders have finished.
        let bundle = tmp.join("k619");
        fs::rename(root.join("usr/share/doc").join(NAME), &bundle)?;
        for bin in ["k619ctl", NAME] {
            fs::rename(root.join("usr/bin").join(bin), bundle.join(bin))?;
        }
        copy("Cargo.lock", bundle.join("Cargo.lock"))?;
        copy("udev/70-k619.rules", bundle.join("udev/70-k619.rules"))?;
        let file = env::current_dir()?.join(format!("target/k619-{VERSION}-{host}.tar.gz"));
        run(Command::new("tar")
            .current_dir(tmp)
            .arg("-czf")
            .arg(&file)
            .arg("k619"))?;
        println!("{}", file.display());
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn stage(root: &Path, host: &str) -> Result<()> {
    run(build("build").args(["--workspace", "--exclude", "xtask"]))?;
    let doc = root.join("usr/share/doc").join(NAME);
    readmes(&doc)?;
    notices(&doc.join("licenses"), host, None)?;
    for bin in ["k619ctl", NAME] {
        copy(
            Path::new("target/release").join(bin),
            root.join("usr/bin").join(bin),
        )?;
    }
    copy(
        "app/icon.svg",
        root.join(format!("usr/share/icons/hicolor/scalable/apps/{NAME}.svg")),
    )?;
    copy(
        "udev/70-k619.rules",
        root.join("usr/lib/udev/rules.d/70-k619.rules"),
    )?;
    copy(
        "xtask/k619.desktop",
        root.join(format!("usr/share/applications/{NAME}.desktop")),
    )
}

#[cfg(target_os = "linux")]
fn deb(root: &Path) -> Result<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    fn permissions(path: &Path) -> Result<()> {
        let mode = if path.is_dir() || path.parent().is_some_and(|p| p.ends_with("usr/bin")) {
            0o755
        } else {
            0o644
        };
        fs::set_permissions(path, fs::Permissions::from_mode(mode))?;
        if path.is_dir() {
            for entry in fs::read_dir(path)? {
                permissions(&entry?.path())?;
            }
        }
        Ok(())
    }
    let arch = String::from_utf8(output(Command::new("dpkg").arg("--print-architecture"))?)?;
    let arch = arch.trim();
    fs::create_dir(root.join("DEBIAN"))?;
    fs::write(
        root.join("DEBIAN/control"),
        format!(include_str!("../control"), VERSION = VERSION, arch = arch),
    )?;
    permissions(root)?;
    let dest = PathBuf::from(format!("target/{NAME}_{VERSION}_{arch}.deb"));
    run(Command::new("dpkg-deb")
        .args(["--root-owner-group", "--build"])
        .arg(root)
        .arg(&dest))?;
    Ok(dest)
}

#[cfg(target_os = "linux")]
fn rpm(tmp: &Path, root: &Path) -> Result<PathBuf> {
    run(Command::new("rpmbuild")
        .env("K619_STAGE", root)
        .args(["-bb", "--define"])
        .arg(format!("_topdir {}", tmp.display()))
        .args(["--define", "_dbpath %{_topdir}/rpmdb"])
        .arg("--define")
        .arg(format!("k619_version {VERSION}"))
        .arg("xtask/k619.spec"))?;
    let arch = env::consts::ARCH;
    let file = format!("{NAME}-{VERSION}-1.{arch}.rpm");
    let dest = Path::new("target").join(&file);
    fs::rename(tmp.join("RPMS").join(arch).join(file), &dest)?;
    Ok(dest)
}

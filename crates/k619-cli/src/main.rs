mod library;
use clap::{Parser, Subcommand};
use k619_core::{
    Edit, MODES, Profile,
    keys::{Binding, KEYS},
    macros::Macro,
    report::ALL,
};
use k619_hid::{Device, backup, data_dir, enumerate};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::ExitCode,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Parser)]
#[command(
    name = "k619ctl",
    version,
    about = "Inspect and configure a Redragon K619-RGB"
)]
struct Cli {
    /// Use a simulated keyboard only. A missing file starts with synthetic data.
    #[arg(long, global = true, value_name = "FILE")]
    simulate: Option<PathBuf>,
    /// Back up, write and verify changes. Without this flag edits are previews.
    #[arg(long, global = true)]
    apply: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Manage local macros and preview draft bindings without USB access.
    Library {
        file: PathBuf,
        #[command(subcommand)]
        action: library::Action,
    },
    /// List detected K619 control interfaces.
    List,
    /// Check device identity and read all pages. Show active bank and lighting.
    #[command(visible_alias = "diagnose")]
    Status,
    /// Show zero-based physical key indices, names and current bindings.
    Keys,
    /// List lighting modes offline.
    Modes,
    /// Save all nine pages to a new JSON file.
    Backup { file: PathBuf },
    /// Restore supported settings from a JSON backup, preserving protected data.
    Restore { file: PathBuf },
    /// Load edits in order from a JSON array, for example [{"Mode":1}].
    #[command(name = "edit", visible_alias = "import")]
    Import { file: PathBuf },
    /// Select lighting mode 1–22 (see modes).
    Mode { mode: u8 },
    /// Assign the target key's factory function, e.g. remap A B.
    Remap { key: String, target: String },
    /// Load one onboard slot from JSON or a Windows .mck (M1–4, G1–5).
    MacroImport { m: u8, g: u8, file: PathBuf },
    /// Print one onboard slot as JSON (M1–4, G1–5).
    MacroExport { m: u8, g: u8 },
}

fn read_input(path: impl AsRef<Path>) -> Result<Vec<u8>> {
    let f = fs::File::open(path)?;
    if !f.metadata()?.is_file() {
        return Err("Expected a regular file".into());
    }
    let mut buf = Vec::new();
    f.take(1048577).read_to_end(&mut buf)?;
    if buf.len() > 1048576 {
        return Err("Input exceeds 1 MiB".into());
    }
    Ok(buf)
}

fn read_macro(file: &Path) -> Result<Macro> {
    let bytes = read_input(file)?;
    if file
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("mck"))
    {
        Ok(Macro::from_mck(&bytes)?)
    } else {
        Ok(serde_json::from_slice(&bytes)?)
    }
}

fn key_index(name: &str) -> Result<usize> {
    KEYS.iter()
        .position(|k| k.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| format!("Unknown key {name:?}. See k619ctl keys").into())
}

fn load_simulation(path: &Path) -> Result<Profile> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(Profile::from_json(&read_input(path)?)?),
        Ok(_) => Err("Simulation state must be a regular file".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Profile::synthetic()),
        Err(e) => Err(e.into()),
    }
}

fn save_simulation(path: &Path, profile: &Profile) -> Result<()> {
    // Stage beside the old state so an interrupted write leaves it intact.
    let tmp = path.with_added_extension(format!("{}.tmp", std::process::id()));
    backup(profile, &tmp)?;
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(tmp);
        return Err(e.into());
    }
    Ok(())
}

fn run(cli: Cli) -> Result<()> {
    use Command::*;
    let simulation = cli.simulate.as_deref();
    if matches!(cli.command, Modes) {
        for (i, name) in MODES.iter().enumerate() {
            println!("{}\t{name}", i + 1);
        }
        return Ok(());
    }
    if matches!(cli.command, List) {
        if let Some(path) = simulation {
            println!("Simulated K619: {}", path.display());
        } else {
            let paths = enumerate()?;
            if paths.is_empty() {
                println!("No K619 detected");
            }
            for path in paths {
                println!("{path}");
            }
        }
        return Ok(());
    }

    if let Library { file, action } = cli.command {
        if cli.apply {
            return Err("Library drafts cannot be applied".into());
        }
        return library::run(&file, action, simulation);
    }

    let mut device = match simulation {
        Some(path) => Device::simulated(&load_simulation(path)?),
        None => Device::connect()?,
    };
    let before = device.snapshot()?;
    let mut after = before.clone();
    match cli.command {
        List | Modes | Library { .. } => unreachable!(),
        Status => {
            let mode = before.mode();
            let name = mode
                .checked_sub(1)
                .and_then(|i| MODES.get(usize::from(i)))
                .unwrap_or(&"unknown");
            let source = if simulation.is_some() {
                "simulated"
            } else {
                "USB"
            };
            println!("K619-RGB ({source}), identity OK, {} pages read", ALL.len());
            println!(
                "M{} | mode {mode} ({name}) | group {}",
                before.bank(),
                before.group()
            );
            if let Ok(p) = before.params(mode) {
                println!(
                    "speed {} | brightness {} | color {}",
                    p.speed, p.brightness, p.color
                );
            }
            return Ok(());
        }
        Keys => {
            for (i, key) in KEYS.iter().enumerate() {
                println!("{i}\t{}\t{}", key.name, before.binding(i)?);
            }
            return Ok(());
        }
        Backup { file } => return Ok(backup(&before, &file)?),
        Restore { file } => after = before.restore(&Profile::from_json(&read_input(file)?)?)?,
        Import { file } => {
            let edits: Vec<Edit> = serde_json::from_slice(&read_input(file)?)?;
            for (i, edit) in edits.into_iter().enumerate() {
                after
                    .edit(edit)
                    .map_err(|e| format!("Edit #{}: {e}", i + 1))?;
            }
        }
        Mode { mode } => after.edit(Edit::Mode(mode))?,
        Remap { key, target } => after.edit(Edit::Map {
            key: key_index(&key)?,
            binding: Binding::decode(KEYS[key_index(&target)?].default),
        })?,
        MacroImport { m, g, file } => {
            let value = read_macro(&file)?;
            after.edit(Edit::Slot { m, g, value })?;
        }
        MacroExport { m, g } => {
            println!("{}", serde_json::to_string_pretty(&before.onboard(m, g)?)?);
            return Ok(());
        }
    }

    if before == after {
        println!("No changes");
        return Ok(());
    }
    if before.restore(&after)? != after {
        return Err("Protected fields changed".into());
    }
    for page in ALL {
        let count = before
            .page(page)
            .iter()
            .zip(after.page(page))
            .filter(|(a, b)| a != b)
            .count();
        if count > 0 {
            page.write_report(after.page(page))?;
            println!("{page:?} (0x{:02X}): {count} changed bytes", page as u8);
        }
    }
    if !cli.apply {
        println!("Dry run. Pass --apply to write and verify.");
        return Ok(());
    }
    if let Some(file) = device.apply(
        &before,
        &after,
        &data_dir()?.join(if simulation.is_some() {
            "simulator-backups"
        } else {
            "backups"
        }),
    )? {
        println!("Backup: {}", file.display());
        if let Some(path) = simulation {
            save_simulation(path, &device.snapshot()?)?;
            println!("Saved simulation: {}", path.display());
        } else {
            println!("Verified on device");
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("k619ctl: {e}");
            ExitCode::FAILURE
        }
    }
}

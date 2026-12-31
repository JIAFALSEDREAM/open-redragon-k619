use super::*;
use k619_core::{
    library::{Entry, Library, Type5, inventory},
    macros::Event,
    report::Page::Matrix,
};
use std::io::Write;

#[derive(Subcommand)]
pub enum Action {
    List,
    /// Create a sequence of key taps with a delay after each transition.
    Create {
        name: String,
        #[arg(required = true)]
        keys: Vec<String>,
        #[arg(long, default_value_t = 3)]
        delay: u32,
        #[arg(long, default_value_t = 1)]
        repeat: u16,
    },
    /// Add a new macro from JSON or counted .mck.
    Import {
        name: String,
        source: PathBuf,
    },
    /// Replace events and repeat count, retaining draft bindings.
    Replace {
        name: String,
        source: PathBuf,
    },
    /// Print macro JSON to stdout.
    Export {
        name: String,
    },
    Rename {
        name: String,
        new_name: String,
    },
    Delete {
        name: String,
    },
    Bind {
        key: String,
        name: String,
    },
    Unbind {
        key: String,
    },
    /// Inspect a --simulate snapshot or synthetic defaults. Never opens USB.
    Preview,
}

fn save(path: &Path, library: &Library) -> Result<()> {
    library.validate()?;
    let bytes = serde_json::to_vec_pretty(library)?;
    if bytes.len() > 1048576 {
        return Err("Library exceeds 1 MiB".into());
    }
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

pub fn run(path: &Path, action: Action, simulation: Option<&Path>) -> Result<()> {
    use Action::*;
    let mut lib: Library = match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => {
            let bytes = read_input(path)?;
            let library: Library = serde_json::from_slice(&bytes)?;
            // The shared Macro/Event importer accepts extra fields. Never erase
            // such fields when saving a library produced by a newer editor.
            if serde_json::to_value(&library)?
                != serde_json::from_slice::<serde_json::Value>(&bytes)?
            {
                return Err("Unsupported fields in macro library".into());
            }
            library
        }
        Err(e)
            if e.kind() == io::ErrorKind::NotFound
                && matches!(action, Create { .. } | Import { .. }) =>
        {
            Library {
                version: 1,
                entries: vec![],
            }
        }
        Err(e) => return Err(e.into()),
        _ => return Err("Expected a regular library file".into()),
    };
    lib.validate()?;
    let entries = &mut lib.entries;
    let find = |name: &str| {
        entries
            .iter()
            .position(|e| e.name == name)
            .ok_or_else(|| format!("Unknown macro {name:?}"))
    };
    match action {
        List => {
            for e in entries {
                println!(
                    "{}\t{} events, x{}, {}/128 B\t{}",
                    e.name,
                    e.value.events.len(),
                    e.value.repeat,
                    e.value.used(),
                    e.keys.join(", ")
                );
            }
            return Ok(());
        }
        Create {
            name,
            keys,
            delay,
            repeat,
        } => {
            let mut events = Vec::new();
            for key in keys {
                let usage = match Binding::decode(KEYS[key_index(&key)?].default) {
                    Binding::Key { usage, .. } | Binding::Modifier(usage) => usage,
                    _ => return Err(format!("Unsupported tap {key}").into()),
                };
                events.extend([true, false].map(|down| Event {
                    usage,
                    down,
                    delay_ms: delay,
                }));
            }
            entries.push(Entry {
                name,
                value: Macro { repeat, events },
                keys: vec![],
            });
        }
        Import { name, source } => entries.push(Entry {
            name,
            value: read_macro(&source)?,
            keys: vec![],
        }),
        Replace { name, source } => {
            let i = find(&name)?;
            entries[i].value = read_macro(&source)?;
        }
        Export { name } => {
            println!(
                "{}",
                serde_json::to_string_pretty(&entries[find(&name)?].value)?
            );
            return Ok(());
        }
        Rename { name, new_name } => {
            let i = find(&name)?;
            entries[i].name = new_name;
        }
        Delete { name } => {
            let i = find(&name)?;
            if !entries[i].keys.is_empty() {
                return Err("Unbind draft keys before deleting".into());
            }
            entries.remove(i);
        }
        Bind { key, name } => {
            let i = find(&name)?;
            entries[i].keys.push(KEYS[key_index(&key)?].name.into());
        }
        Unbind { key } => {
            let key = KEYS[key_index(&key)?].name;
            let e = entries
                .iter_mut()
                .find(|e| e.keys.iter().any(|k| k == key))
                .ok_or("No draft binding")?;
            e.keys.retain(|k| k != key);
        }
        Preview => {
            let p = if let Some(file) = simulation {
                Profile::from_json(&read_input(file)?)?
            } else {
                println!("Synthetic defaults");
                Profile::synthetic()
            };
            return preview(&lib, &p);
        }
    }
    save(path, &lib)
}

fn preview(lib: &Library, p: &Profile) -> Result<()> {
    println!("Offline hypothesis only. E4/E8 write protected. M4 G2-G5 reserved.");
    let matrix = p.page(Matrix);
    for slot in inventory(p) {
        print!("ID {:02X} @ {:04X}", slot.id, slot.address);
        if slot.id < 0x14 {
            print!(" M4 G{}", slot.id - 0x10 + 2);
        }
        if slot.occupied {
            print!(" nonzero");
        }
        for at in slot.references {
            let word = matrix[at..at + 4].try_into().unwrap();
            print!(" D8+{at:03X} {word:02X?} {:?}", Type5::decode(word));
        }
        println!();
    }
    for a in lib.plan(p)? {
        let used = Macro::decode(&a.data)?.used();
        println!(
            "{:?} @ {:04X} {used}/128 B {:02X?}",
            a.name,
            a.address,
            &a.data[..used]
        );
        for (key, at) in a.targets {
            println!(
                "{key} D8+{at:03X} {:02X?} -> {:02X?}",
                &matrix[at..at + 4],
                a.word
            );
        }
    }
    Ok(())
}

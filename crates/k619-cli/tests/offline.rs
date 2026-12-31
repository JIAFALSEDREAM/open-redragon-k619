use std::{fs, process::Command, time::SystemTime};

#[test]
fn simulated_workflow() {
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("k619-cli-{stamp}"));
    fs::create_dir(&dir).unwrap();
    let run = |args: &[&str], success: bool| {
        let output = Command::new(env!("CARGO_BIN_EXE_k619ctl"))
            .current_dir(&dir)
            .env("XDG_DATA_HOME", &dir)
            .env("HOME", &dir)
            .args(["--simulate", "sim.json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.success(), success, "{args:?} {output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let ok = |args: &[&str]| run(args, true);
    assert!(ok(&["list"]).contains("Simulated"));
    assert!(ok(&["diagnose"]).contains("9 pages"));
    ok(&["backup", "initial.json"]);
    run(&["backup", "initial.json"], false);
    fs::write(dir.join("batch.json"), r#"[{"Mode":1},{"Group":4}]"#).unwrap();
    assert!(ok(&["edit", "batch.json"]).contains("Dry run"));
    let state = dir.join("sim.json");
    assert!(!state.exists());
    let output = ok(&["edit", "batch.json", "--apply"]);
    let backup = output
        .lines()
        .find_map(|s| s.strip_prefix("Backup: "))
        .unwrap();
    let initial = fs::read(dir.join("initial.json")).unwrap();
    assert_eq!(fs::read(backup).unwrap(), initial);
    assert!(ok(&["status"]).contains("mode 1 (Steady) | group 4"));
    ok(&["--apply", "remap", "A", "B"]);
    assert!(ok(&["keys"]).contains("\tA\tB\n"));

    let mut mck = [0u8; 834];
    mck[..4].copy_from_slice(&0xfafb88a0u32.to_le_bytes());
    mck[0xc] = 1;
    mck[0x6a..0x7a].copy_from_slice(&[65, 0, 1, 0, 3, 0, 0, 0, 65, 0, 0, 0, 3, 0, 0, 0]);
    fs::write(dir.join("a.mck"), mck.map(|b| b.rotate_right(2))).unwrap();
    ok(&["macro-import", "1", "1", "a.mck", "--apply"]);
    let json = ok(&["macro-export", "1", "1"]);
    assert!(json.contains("\"usage\": 4"));
    fs::write(dir.join("a.json"), &json).unwrap();
    ok(&["macro-import", "2", "4", "a.json", "--apply"]);
    assert_eq!(ok(&["macro-export", "2", "4"]), json);
    let previous = fs::read(&state).unwrap();
    run(&["macro-import", "4", "2", "a.json", "--apply"], false);
    fs::write(dir.join("bad.json"), r#"[{"Mode":2},{"Group":6}]"#).unwrap();
    run(&["edit", "bad.json", "--apply"], false);
    ok(&["mode", "2"]);
    assert_eq!(fs::read(&state).unwrap(), previous);
    ok(&["restore", "initial.json", "--apply"]);
    assert_eq!(fs::read(&state).unwrap(), initial);
    fs::write(&state, "invalid").unwrap();
    run(&["mode", "1", "--apply"], false);
    assert_eq!(fs::read_to_string(&state).unwrap(), "invalid");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn local_library() {
    let dir = std::env::temp_dir().join(format!("k619-lib-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let run = |args: &[&str], success: bool| {
        let out = Command::new(env!("CARGO_BIN_EXE_k619ctl"))
            .current_dir(&dir)
            .args(["library", "lib.json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.success(), success, "{args:?} {out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    let ok = |args: &[&str]| run(args, true);
    ok(&["create", "测试", "A", "B", "--delay", "20"]);
    let json = ok(&["export", "测试"]);
    fs::write(dir.join("events.json"), &json).unwrap();
    ok(&["bind", "a", "测试"]);
    ok(&["rename", "测试", "demo"]);
    let path = dir.join("lib.json");
    let before = fs::read(&path).unwrap();
    for args in [
        &["bind", "A", "demo"][..],
        &["bind", "Fn", "demo"],
        &["delete", "demo"],
        &["create", "demo", "A"],
        &["preview", "--apply"],
        &["replace", "demo", "lib.json"],
    ] {
        run(args, false);
        assert_eq!(fs::read(&path).unwrap(), before);
    }
    assert!(ok(&["preview"]).contains("A D8+024"));
    ok(&["import", "second", "events.json"]);
    ok(&["replace", "demo", "events.json"]);
    assert_eq!(ok(&["export", "demo"]), json);
    let snapshot = dir.join("snapshot.json");
    let data = serde_json::to_vec(&k619_core::Profile::synthetic()).unwrap();
    fs::write(&snapshot, &data).unwrap();
    assert!(ok(&["preview", "--simulate", "snapshot.json"]).contains("[10, 00, 01, 14]"));
    assert_eq!(fs::read(snapshot).unwrap(), data);
    ok(&["unbind", "A"]);
    ok(&["delete", "demo"]);
    assert!(ok(&["list"]).starts_with("second"));
    let mut future: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    future["entries"][0]["value"]["events"][0]["future"] = true.into();
    let bytes = serde_json::to_vec(&future).unwrap();
    fs::write(&path, &bytes).unwrap();
    run(&["rename", "second", "new"], false);
    assert_eq!(fs::read(&path).unwrap(), bytes);
    fs::remove_dir_all(dir).unwrap();
}

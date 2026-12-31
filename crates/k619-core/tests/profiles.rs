use k619_core::{
    keys::{Binding, KEYS},
    macros::{Event, Macro},
    report::{ALL, Page::*},
    *,
};

#[test]
fn roundtrip_and_protected_ranges() {
    let p = Profile::synthetic();
    let mut d = p.clone();
    for m in 1..=22 {
        d.edit(Edit::Mode(m)).unwrap();
        assert_eq!(d.mode(), m)
    }
    for m in [0, 23, 255] {
        assert!(d.edit(Edit::Mode(m)).is_err())
    }
    for group in 1..=5 {
        for key in 0..104 {
            let rgb = [group, key as u8, 214];
            d.edit(Edit::Led { group, key, rgb }).unwrap();
            assert_eq!(d.light(group, key).unwrap(), rgb);
        }
    }
    for m in 1..=4 {
        for g in 1..=5 {
            let value = Macro {
                repeat: 2,
                events: vec![
                    Event {
                        usage: 4 + g,
                        down: true,
                        delay_ms: 1,
                    },
                    Event {
                        usage: 4 + g,
                        down: false,
                        delay_ms: 3,
                    },
                ],
            };
            let res = d.edit(Edit::Slot {
                m,
                g,
                value: value.clone(),
            });
            if m == 4 && g >= 2 {
                assert!(res.is_err())
            } else {
                res.unwrap();
                assert_eq!(d.onboard(m, g).unwrap(), value)
            }
        }
    }
    assert_eq!(p.page(Shared), d.page(Shared));
    assert_eq!(p.page(Config)[70..], d.page(Config)[70..]);
    assert_eq!(p.page(LedB)[866..], d.page(LedB)[866..]);
    let bytes = serde_json::to_vec(&d).unwrap();
    assert_eq!(Profile::from_json(&bytes).unwrap(), d);
    assert_eq!(p.restore(&d).unwrap(), d);
    assert_eq!(d.restore(&p).unwrap(), p);
    assert!(Profile::from_json(&bytes[..bytes.len() - 1]).is_err());
}
#[test]
fn imports_cannot_inject_reserved_bytes() {
    let p = Profile::synthetic();
    let mut json = serde_json::to_value(&p).unwrap();
    for (key, offset) in [
        ("Pc", 1),
        ("Shared", 0),
        ("Matrix", 1000),
        ("Config", 25),
        ("Config", 100),
        ("Palette", 0),
    ] {
        json["pages"][key][offset] = 2.into();
    }
    let other = Profile::from_json(&serde_json::to_vec(&json).unwrap()).unwrap();
    assert_eq!(p.restore(&other).unwrap(), p);
    json["pages"]["MacroA"] = serde_json::json!([]);
    assert!(Profile::from_json(&serde_json::to_vec(&json).unwrap()).is_err());
}
#[test]
fn invalid_edits_leave_profile_intact() {
    let p = Profile::synthetic();
    let mut d = p.clone();
    for edit in [
        Edit::Group(0),
        Edit::Group(6),
        Edit::Effect {
            mode: 21,
            params: Params {
                brightness: 9,
                color: 0,
                speed: 2,
            },
        },
        Edit::Palette {
            mode: 0,
            index: 7,
            rgb: [0; 3],
        },
        Edit::Led {
            group: 1,
            key: 104,
            rgb: [0; 3],
        },
        Edit::Map {
            key: 0,
            binding: Binding::Unknown(0),
        },
    ] {
        assert!(d.edit(edit).is_err());
        assert_eq!(p, d)
    }
}
#[test]
#[ignore = "requires an external, read-only reference directory"]
fn captures() {
    let root = std::path::PathBuf::from(std::env::var_os("K619_SAMPLES").unwrap());
    let mut pages = ALL
        .map(|p| (p, vec![0; p.size()]))
        .into_iter()
        .collect::<std::collections::BTreeMap<_, _>>();
    for (page, file) in [
        (Config, "c6_profile"),
        (Palette, "c8_rgb_page"),
        (LedA, "cc_led_page"),
        (LedB, "d0_led_page"),
        (Matrix, "d8_keymatrix"),
    ] {
        let raw = std::fs::read(root.join(format!("{}_report.bin", &file[..2]))).unwrap();
        let bytes = page.parse(&raw).unwrap();
        assert_eq!(
            bytes,
            std::fs::read(root.join(format!("{file}.bin"))).unwrap()
        );
        assert_eq!(&page.write_report(&bytes).unwrap()[8..], &raw[8..]);
        pages.insert(page, bytes);
    }
    let p = Profile::new(pages).unwrap();
    assert_eq!(p.mode(), 12);
    assert_eq!(
        p.params(12).unwrap(),
        Params {
            speed: 2,
            brightness: 9,
            color: 0
        }
    );
    for (key, k) in KEYS.iter().enumerate() {
        assert_eq!(p.binding(key).unwrap(), Binding::decode(k.default))
    }
    for (g, count) in [9, 27, 21, 15, 12].into_iter().enumerate() {
        assert_eq!(
            (0..104)
                .filter(|&key| p.light(g as u8 + 1, key).unwrap() == [255, 0, 0])
                .count(),
            count
        );
    }
}
#[test]
fn offline_defaults_never_clear_live_slots() {
    let fixture = Profile::synthetic();
    let mut live = Profile::new(ALL.map(|p| (p, fixture.page(p).to_vec())).into()).unwrap();
    live.edit(Edit::Mode(12)).unwrap();
    live.edit(Edit::Slot {
        m: 1,
        g: 2,
        value: Macro {
            repeat: 2,
            events: vec![
                Event {
                    usage: 4,
                    down: true,
                    delay_ms: 3,
                },
                Event {
                    usage: 4,
                    down: false,
                    delay_ms: 3,
                },
            ],
        },
    })
    .unwrap();
    let mut edited = fixture;
    edited.edit(Edit::Group(4)).unwrap();
    let imported = live.restore(&edited).unwrap();
    live.edit(Edit::Group(4)).unwrap();
    assert_eq!(imported, live);
}

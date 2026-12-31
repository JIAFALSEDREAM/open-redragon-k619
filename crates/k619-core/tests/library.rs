use k619_core::{
    Profile,
    keys::{Binding, KEYS},
    library::{Entry, Library, Type5, inventory},
    macros::{Event, Macro},
    report::{ALL, Page::*},
};

fn draft(count: usize) -> Library {
    let value = Macro {
        repeat: 2,
        events: [true, false]
            .map(|down| Event {
                down,
                usage: 4,
                delay_ms: 1,
            })
            .into(),
    };
    Library {
        version: 1,
        entries: KEYS[..count]
            .iter()
            .map(|k| Entry {
                name: k.name.into(),
                value: value.clone(),
                keys: vec![k.name.into()],
            })
            .collect(),
    }
}

#[test]
fn type5_is_not_a_writable_binding() {
    for (field, kind) in [(0, 1), (1, 5), (2, 4)] {
        for id in 0x10..=0x1b {
            let word = [0x10, 0, kind, id];
            let value = Type5 { field, id };
            assert_eq!(value.encode().unwrap(), word);
            assert_eq!(Type5::decode(word), Some(value));
            assert!(Binding::decode(u32::from_be_bytes(word)).encode().is_err());
        }
    }
    for bad in [
        [16, 1, 1, 16],
        [16, 0, 2, 16],
        [16, 0, 1, 15],
        [16, 0, 1, 28],
    ] {
        assert_eq!(Type5::decode(bad), None);
    }
    assert!(Type5 { field: 3, id: 16 }.encode().is_err());
    assert!(Type5 { field: 0, id: 0 }.encode().is_err());
    for page in [Shared, Pc] {
        assert!(page.write_report(&[0; 1024]).is_err());
    }
}

#[test]
fn simulate_both_pages_without_touching_g_slots() {
    let p = Profile::synthetic();
    let mut pages = ALL
        .map(|page| (page, p.page(page).to_vec()))
        .into_iter()
        .collect::<std::collections::BTreeMap<_, _>>();
    let lib = draft(8);
    let plan = lib.plan(&p).unwrap();
    assert_eq!(plan.len(), 8);
    for (i, a) in plan.iter().enumerate() {
        assert_eq!(a.address as usize, 0xe600 + i * 128);
        assert_eq!(a.word, [16, 0, 1, 20 + i as u8]);
        let page = if i < 4 { Shared } else { Pc };
        let at = usize::from(a.address & 1023);
        pages.get_mut(&page).unwrap()[at..at + 128].copy_from_slice(&a.data);
        let at = a.targets[0].1;
        pages.get_mut(&Matrix).unwrap()[at..at + 4].copy_from_slice(&a.word);
    }
    let simulated = Profile::new(pages).unwrap();
    assert_eq!(&simulated.page(Shared)[..512], &p.page(Shared)[..512]);
    assert_eq!(&simulated.page(Pc)[512..], &p.page(Pc)[512..]);
    assert!(
        inventory(&simulated)[4..]
            .iter()
            .all(|s| s.occupied && s.references.len() == 1)
    );
    assert!(p.restore(&simulated).is_err());
    assert!(draft(9).plan(&p).is_err());
}

#[test]
fn preserve_indirection_and_reserve_unknown_data() {
    let p = Profile::synthetic();
    let mut pages = std::collections::BTreeMap::from(ALL.map(|page| (page, p.page(page).to_vec())));
    pages.get_mut(&Shared).unwrap()[639] = 1;
    let m = pages.get_mut(&Matrix).unwrap();
    m[..4].copy_from_slice(&[2, 0, 0, 1]);
    m[0x214..0x218].copy_from_slice(&[0, 0, 0, 41]);
    m[0x38c..0x390].copy_from_slice(&[16, 0, 99, 21]);
    let mut lib = draft(1);
    lib.entries[0].keys.push("A".into());
    let profile = Profile::new(pages.clone()).unwrap();
    let plan = lib.plan(&profile).unwrap();
    assert_eq!(plan.len(), 1);
    assert_eq!(plan[0].targets, [("Esc", 0x214), ("A", 36)]);
    assert_eq!(plan[0].word, [16, 0, 1, 22]);
    assert_eq!(&plan[0].data[..8], &[0, 2, 3, 4, 131, 4, 0, 0]);
    assert_eq!(profile.page(Matrix), pages[&Matrix]);
    for word in [[2, 0, 0, 1], [16, 0, 1, 20], [255; 4], [2, 0, 0, 48]] {
        pages.get_mut(&Matrix).unwrap()[36..40].copy_from_slice(&word);
        assert!(lib.plan(&Profile::new(pages.clone()).unwrap()).is_err());
    }
}

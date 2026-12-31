//! Local counted macros. Planning returns no Profile or Edit usable by the HID layer.
use crate::{
    Profile, Result,
    keys::{self, KEYS},
    macros::Macro,
    report::Page::*,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub name: String,
    pub value: Macro,
    pub keys: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    pub version: u8,
    pub entries: Vec<Entry>,
}

impl Library {
    pub fn validate(&self) -> Result<()> {
        if self.version != 1 {
            return Err("Unsupported macro library version".into());
        }
        let mut names = BTreeSet::new();
        let mut keys = BTreeSet::new();
        for entry in &self.entries {
            let name = &entry.name;
            if name.trim().is_empty()
                || name.trim() != name
                || name.chars().any(char::is_control)
                || !names.insert(name)
            {
                return Err(format!("Invalid or duplicate name {name:?}"));
            }
            if entry.value.events.is_empty() {
                return Err(format!("{name}: empty macro"));
            }
            entry.value.encode().map_err(|e| format!("{name}: {e}"))?;
            for key in &entry.keys {
                if !KEYS.iter().any(|k| k.name == key) || key == "Fn" || !keys.insert(key) {
                    return Err(format!("Invalid or duplicate draft key {key:?}"));
                }
            }
        }
        Ok(())
    }
}

/// Recognized static type5 words only. Never accepted by Binding::encode.
#[derive(Debug, PartialEq, Eq)]
pub struct Type5 {
    pub field: u8,
    pub id: u8,
}

impl Type5 {
    pub fn decode([prefix, zero, kind, id]: [u8; 4]) -> Option<Self> {
        if (prefix, zero) != (0x10, 0) || !(0x10..=0x1b).contains(&id) {
            return None;
        }
        let field = [1, 5, 4].iter().position(|&k| k == kind)? as u8;
        Some(Self { field, id })
    }

    pub fn encode(&self) -> Result<[u8; 4]> {
        let kind = [1, 5, 4]
            .get(self.field as usize)
            .ok_or("Unknown type5 field")?;
        if !(0x10..=0x1b).contains(&self.id) {
            return Err("Outside PC buffer range".into());
        }
        Ok([0x10, 0, *kind, self.id])
    }
}

#[derive(Debug)]
pub struct Slot {
    pub id: u8,
    pub address: u16,
    pub occupied: bool,
    pub references: Vec<usize>,
}

impl Slot {
    pub fn available(&self) -> bool {
        self.id >= 0x14 && !self.occupied && self.references.is_empty()
    }
}

pub fn inventory(profile: &Profile) -> Vec<Slot> {
    (0x10u8..=0x1b)
        .map(|id| {
            // Hypothesis only: sequential buffer IDs correspond to consecutive 128 B slots.
            let address = 0xe400 + u16::from(id - 0x10) * 128;
            let page = profile.page(if id < 0x18 { Shared } else { Pc });
            let offset = usize::from(address & 0x3ff);
            let occupied = page[offset..offset + 128].iter().any(|&b| b != 0);
            // Include unmapped words, both Fn layers and unknown kinds.
            let references = profile.page(Matrix)[..0x390]
                .as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .filter(|(_, w)| w[0] == 0x10 && w[3] == id)
                .map(|(i, _)| 4 * i)
                .collect();
            Slot {
                id,
                address,
                occupied,
                references,
            }
        })
        .collect()
}

#[derive(Debug)]
pub struct Allocation<'a> {
    pub name: &'a str,
    pub address: u16,
    pub data: [u8; 128],
    pub word: [u8; 4],
    pub targets: Vec<(&'a str, usize)>,
}

impl Library {
    pub fn plan(&self, profile: &Profile) -> Result<Vec<Allocation<'_>>> {
        self.validate()?;
        let mut free = inventory(profile).into_iter().filter(Slot::available);
        let mut plan = Vec::new();
        for entry in self.entries.iter().filter(|e| !e.keys.is_empty()) {
            let mut targets = Vec::new();
            for key in &entry.keys {
                let index = KEYS
                    .iter()
                    .position(|k| k.name == key)
                    .ok_or("Invalid key")?;
                targets.push((
                    key.as_str(),
                    keys::writable_offset(profile.page(Matrix), index)?,
                ));
            }
            let slot = free
                .next()
                .ok_or_else(|| format!("No free PC slot for {:?}", entry.name))?;
            let mut value = entry.value.clone();
            for event in &mut value.events {
                event.delay_ms = event.delay_ms.max(3);
            }
            plan.push(Allocation {
                name: &entry.name,
                address: slot.address,
                data: value.encode()?,
                word: Type5 {
                    field: 0,
                    id: slot.id,
                }
                .encode()?,
                targets,
            });
        }
        Ok(plan)
    }
}

use crate::{
    Result,
    keys::{self, Binding, KEYS},
    macros::{Macro, address},
    report::{
        ALL,
        Page::{self, *},
    },
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Rgb = [u8; 3];
pub const MODES: [&str; 22] = [
    "Steady",
    "Breathing",
    "Rainbow",
    "Flash",
    "Rain",
    "Rainbow wheel",
    "Ripples",
    "Stars",
    "Fade",
    "Snake",
    "Neon",
    "Reaction",
    "Sine wave",
    "Scan",
    "Windmill",
    "Waterfall",
    "Bloom",
    "Storm",
    "Collision",
    "Perfect",
    "Custom",
    "Off",
];
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub speed: u8,
    pub brightness: u8,
    pub color: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Edit {
    Mode(u8),
    Group(u8),
    Effect { mode: u8, params: Params },
    Palette { mode: u8, index: u8, rgb: Rgb },
    Led { group: u8, key: usize, rgb: Rgb },
    Map { key: usize, binding: Binding },
    Slot { m: u8, g: u8, value: Macro },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Profile {
    schema: String,
    pages: BTreeMap<Page, Vec<u8>>,
}

const OFFLINE: &str = "K619-RGB/offline/1";
const SCHEMA: &str = "K619-RGB/1";
fn pair(mode: u8) -> Result<usize> {
    if !(1..=20).contains(&mode) {
        return Err("effect needs mode 1..20".into());
    }
    Ok(30 + 2 * usize::from(mode - 1))
}
fn palette(mode: u8, index: u8) -> Result<usize> {
    pair(mode)?;
    if index >= 7 {
        return Err("palette index must be 0..6".into());
    }
    Ok(21 * usize::from(mode) + 3 * usize::from(index))
}
fn led(group: u8, key: usize) -> Result<[(Page, usize); 3]> {
    if !(1..=5).contains(&group) {
        return Err("group must be 1..5".into());
    }
    let slot = KEYS.get(key).ok_or("invalid key")?.led as usize;
    Ok([0, 1, 2].map(|c| {
        let i = (usize::from(group - 1) * 3 + c) * 126 + slot;
        (if i < 1024 { LedA } else { LedB }, i % 1024)
    }))
}
fn slot(m: u8, g: u8) -> Result<(Page, usize)> {
    let a = address(m, g)? as usize;
    Ok((
        match (a & 0xfc00) >> 8 {
            0xdc => MacroA,
            0xe0 => MacroB,
            0xe4 => Shared,
            _ => return Err("invalid slot".into()),
        },
        a % 1024,
    ))
}
impl Profile {
    pub fn new(pages: BTreeMap<Page, Vec<u8>>) -> Result<Self> {
        for p in ALL {
            if pages.get(&p).map(Vec::len) != Some(p.size()) {
                return Err(format!("missing or invalid {p:?}"));
            }
        }
        let c = &pages[&Config];
        for i in [6, 70, 129] {
            if c[i..i + 2] != [90, 165] {
                return Err("invalid K619 profile signature".into());
            }
        }
        if !(1..=4).contains(&c[25]) {
            return Err("invalid M bank".into());
        }
        Ok(Self {
            schema: SCHEMA.into(),
            pages,
        })
    }
    pub fn is_offline(&self) -> bool {
        self.schema == OFFLINE
    }
    pub fn into_offline(mut self) -> Self {
        self.schema = OFFLINE.into();
        self
    }
    pub fn from_json(data: &[u8]) -> Result<Self> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Backup {
            schema: String,
            pages: BTreeMap<Page, Vec<u8>>,
        }
        let b: Backup = serde_json::from_slice(data).map_err(|e| e.to_string())?;
        if !matches!(b.schema.as_str(), SCHEMA | OFFLINE) {
            return Err("incompatible backup format".into());
        }
        let mut profile = Self::new(b.pages)?;
        profile.schema = b.schema;
        Ok(profile)
    }
    pub fn page(&self, p: Page) -> &[u8] {
        &self.pages[&p]
    }
    fn bytes(&mut self, p: Page) -> &mut [u8] {
        self.pages.get_mut(&p).expect("validated page set")
    }
    pub fn bank(&self) -> u8 {
        self.page(Config)[25]
    }
    pub fn mode(&self) -> u8 {
        self.page(Config)[13]
    }
    pub fn group(&self) -> u8 {
        self.page(Config)[14].saturating_sub(31)
    }
    pub fn params(&self, mode: u8) -> Result<Params> {
        let i = pair(mode)?;
        let c = self.page(Config);
        let v = c[i + 1];
        Ok(Params {
            speed: v >> 4,
            brightness: v & 15,
            color: c[i] & 15,
        })
    }
    pub fn color(&self, mode: u8, index: u8) -> Result<Rgb> {
        let i = palette(mode, index)?;
        Ok(self.page(Palette)[i..i + 3].try_into().unwrap())
    }
    pub fn light(&self, group: u8, key: usize) -> Result<Rgb> {
        Ok(led(group, key)?.map(|(p, i)| self.page(p)[i]))
    }
    pub fn binding(&self, key: usize) -> Result<Binding> {
        keys::read(self.page(Matrix), key)
    }
    pub fn onboard(&self, m: u8, g: u8) -> Result<Macro> {
        let (p, i) = slot(m, g)?;
        Macro::decode(&self.page(p)[i..i + 128])
    }
    pub fn edit(&mut self, edit: Edit) -> Result<()> {
        match edit {
            Edit::Mode(m) if (1..=22).contains(&m) => {
                self.bytes(Config)[12..14].copy_from_slice(&[u8::from(m == 21), m])
            }
            Edit::Group(g) if (1..=5).contains(&g) => self.bytes(Config)[14] = 31 + g,
            Edit::Effect {
                mode,
                params:
                    Params {
                        speed,
                        brightness,
                        color,
                    },
            } if (1..=4).contains(&speed) && brightness <= 9 && color <= 7 => {
                let i = pair(mode)?;
                let c = self.bytes(Config);
                c[i] = (c[i] & 0xf0) | color;
                c[i + 1] = speed << 4 | brightness;
            }
            Edit::Palette { mode, index, rgb } => {
                let i = palette(mode, index)?;
                self.bytes(Palette)[i..i + 3].copy_from_slice(&rgb)
            }
            Edit::Led { group, key, rgb } => {
                for ((p, i), v) in led(group, key)?.into_iter().zip(rgb) {
                    self.bytes(p)[i] = v
                }
            }
            Edit::Map { key, binding } => keys::write(self.bytes(Matrix), key, binding)?,
            Edit::Slot { m, g, value } => {
                let (p, i) = slot(m, g)?;
                if p == Shared {
                    return Err("M4 G2–G5 overlap PC macros (read-only)".into());
                }
                self.onboard(m, g)?;
                let encoded = value.encode()?;
                self.bytes(p)[i..i + 128].copy_from_slice(&encoded)
            }
            _ => return Err("invalid lighting parameters".into()),
        }
        Ok(())
    }
    /// Import through the same typed operations as the editor. Never copy raw
    /// pages, marker locations, the current hardware bank or reserved fields.
    pub fn restore(&self, other: &Self) -> Result<Self> {
        let mut out = self.clone();
        // A fixture is a sparse source on hardware. Unedited demonstration
        // values, especially erased G slots, are never restore instructions.
        let demo = (self.schema == SCHEMA && other.schema == OFFLINE).then(Self::synthetic);
        let source = demo.as_ref().unwrap_or(self);
        if source.mode() != other.mode() {
            out.edit(Edit::Mode(other.mode()))?
        }
        if source.group() != other.group() {
            out.edit(Edit::Group(other.group()))?
        }
        for mode in 1..=20 {
            let params = other.params(mode)?;
            if params != source.params(mode)? {
                out.edit(Edit::Effect { mode, params })?
            }
            for index in 0..7 {
                let rgb = other.color(mode, index)?;
                if rgb != source.color(mode, index)? {
                    out.edit(Edit::Palette { mode, index, rgb })?
                }
            }
        }
        for key in 0..KEYS.len() {
            let binding = other.binding(key)?;
            if binding != source.binding(key)? {
                out.edit(Edit::Map { key, binding })?
            }
            for group in 1..=5 {
                let rgb = other.light(group, key)?;
                if rgb != source.light(group, key)? {
                    out.edit(Edit::Led { group, key, rgb })?
                }
            }
        }
        for m in 1..=4 {
            for g in 1..=5 {
                let (p, i) = slot(m, g)?;
                if p != Shared && source.page(p)[i..i + 128] != other.page(p)[i..i + 128] {
                    out.edit(Edit::Slot {
                        m,
                        g,
                        value: other.onboard(m, g)?,
                    })?;
                }
            }
        }
        Ok(out)
    }
}
impl Profile {
    /// Construct an offline fixture. It is never used as a device baseline.
    pub fn synthetic() -> Self {
        let mut p = Self {
            schema: OFFLINE.into(),
            pages: ALL.map(|p| (p, vec![0; p.size()])).into(),
        };
        for i in [6, 70, 129] {
            p.bytes(Config)[i..i + 2].copy_from_slice(&[90, 165]);
        }
        p.bytes(Config)[25] = 1;
        p.edit(Edit::Mode(3)).unwrap();
        p.edit(Edit::Group(1)).unwrap();
        for mode in 1..=20 {
            p.edit(Edit::Effect {
                mode,
                params: Params {
                    speed: 2,
                    brightness: 8,
                    color: 7,
                },
            })
            .unwrap();
            for (i, rgb) in [
                [255, 77, 95],
                [255, 145, 37],
                [245, 211, 82],
                [58, 216, 145],
                [51, 190, 246],
                [128, 115, 255],
                [233, 94, 214],
            ]
            .into_iter()
            .enumerate()
            {
                p.edit(Edit::Palette {
                    mode,
                    index: i as u8,
                    rgb,
                })
                .unwrap();
            }
        }
        for k in KEYS {
            let i = k.matrix as usize * 4;
            p.bytes(Matrix)[i..i + 4].copy_from_slice(&k.default.to_be_bytes())
        }
        p
    }
}

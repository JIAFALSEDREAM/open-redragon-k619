//! K619 onboard G-key slots and offline import of the Windows editor's .mck format.
use crate::Result;
use serde::{Deserialize, Serialize};

const SLOT: usize = 128;
const MCK_SIZE: usize = 834;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Macro {
    pub repeat: u16,
    pub events: Vec<Event>,
}

impl Default for Macro {
    fn default() -> Self {
        Self {
            repeat: 1,
            events: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub usage: u8,
    pub down: bool,
    /// Delay after the transition. Long delays use 100 ms units plus a
    /// remainder that the Windows editor rounds up to at least 3 ms.
    pub delay_ms: u32,
}

/// Absolute slot address for one-based profile and G-key numbers.
pub fn address(m: u8, g: u8) -> Result<u16> {
    if !(1..=4).contains(&m) || !(1..=5).contains(&g) {
        return Err(format!(
            "Invalid macro slot M{m} G{g} (expected M1–4, G1–5)"
        ));
    }
    Ok(0xdc00 + u16::from(m - 1) * 0x280 + u16::from(g - 1) * 0x80)
}

fn check_usage(usage: u8) -> Result<()> {
    match usage {
        // Keyboard page, modifiers and the three special macro codes.
        0x04..=0xa4 | 0xb0..=0xdd | 0xe0..=0xe7 | 0xf0..=0xf2 => Ok(()),
        _ => Err(format!("Unsupported macro usage 0x{usage:02x}")),
    }
}

impl Macro {
    /// Includes both the repeat word and the required two-byte terminator.
    pub fn used(&self) -> usize {
        4 + self
            .events
            .iter()
            .map(|e| if e.delay_ms > 127 { 6 } else { 2 })
            .sum::<usize>()
    }

    pub fn encode(&self) -> Result<[u8; SLOT]> {
        if self.repeat == 0 {
            return Err("Macro repeat count must be positive".into());
        }
        let used = self.used();
        if used > SLOT {
            return Err(format!("Macro needs {used} bytes, slot holds {SLOT}"));
        }
        let mut slot = [0; SLOT];
        // Clearing a slot restores the erased representation seen on the device.
        if self.events.is_empty() && self.repeat == 1 {
            return Ok(slot);
        }
        slot[..2].copy_from_slice(&self.repeat.to_be_bytes());
        let mut pos = 2;
        for e in &self.events {
            check_usage(e.usage)?;
            let delay = match e.delay_ms {
                0 => return Err("Onboard macro delay must be at least 1 ms".into()),
                1..=127 => e.delay_ms as u8,
                ms => {
                    let q = u16::try_from(ms / 100)
                        .map_err(|_| format!("Macro delay too large ({ms} ms)"))?;
                    let [hi, lo] = q.to_be_bytes();
                    slot[pos + 2..pos + 6].copy_from_slice(&[0, 3, hi, lo]);
                    (ms % 100).max(3) as u8
                }
            };
            slot[pos] = delay | if e.down { 0 } else { 0x80 };
            slot[pos + 1] = e.usage;
            pos += if e.delay_ms > 127 { 6 } else { 2 };
        }
        Ok(slot)
    }

    pub fn decode(slot: &[u8]) -> Result<Self> {
        if slot.len() != SLOT {
            return Err("Expected a 128-byte macro slot".into());
        }
        if slot.iter().all(|&b| b == 0) {
            return Ok(Self::default());
        }
        let repeat = u16::from_be_bytes([slot[0], slot[1]]);
        if repeat == 0 {
            return Err("Unsupported zero repeat count".into());
        }
        let mut events = Vec::new();
        let mut rest = &slot[2..];
        while let &[prefix, usage, ref tail @ ..] = rest {
            if [prefix, usage] == [0, 0] {
                if tail.iter().any(|&b| b != 0) {
                    return Err("Data after macro terminator".into());
                }
                return Ok(Self { repeat, events });
            }
            check_usage(usage)?;
            let mut delay_ms = u32::from(prefix & 0x7f);
            if delay_ms == 0 {
                return Err("Zero delay or misplaced macro extension".into());
            }
            rest = tail;
            if let Some(extension) = rest.strip_prefix(&[0, 3]) {
                let &[hi, lo, ref next @ ..] = extension else {
                    return Err("Truncated macro delay".into());
                };
                let q = u16::from_be_bytes([hi, lo]);
                if q == 0 || !(3..100).contains(&delay_ms) || (q == 1 && delay_ms < 28) {
                    return Err("Invalid long macro delay".into());
                }
                delay_ms += u32::from(q) * 100;
                rest = next;
            }
            events.push(Event {
                usage,
                down: prefix & 0x80 == 0,
                delay_ms,
            });
        }
        Err("Missing macro terminator".into())
    }

    pub fn from_mck(bytes: &[u8]) -> Result<Self> {
        let raw: &[u8; MCK_SIZE] = bytes
            .try_into()
            .map_err(|_| "Expected an 834-byte .mck file")?;
        let data = raw.map(|b| b.rotate_left(2));
        if data[..4] != 0xfafb88a0u32.to_le_bytes() {
            return Err("Invalid .mck magic".into());
        }
        if data[0x10..0x14] != [0; 4] {
            return Err("Only counted .mck loops are supported".into());
        }
        let repeat = u16::from_le_bytes([data[0x68], data[0x69]]).max(1);
        let mut events = Vec::new();
        let mut rest = &data[0x6a..];
        while let &[a, b, c, d, m0, m1, m2, m3, ref tail @ ..] = rest {
            let vk = u16::from_le_bytes([a, b]);
            if vk == 0 {
                if rest.iter().any(|&byte| byte != 0) {
                    return Err("Invalid .mck terminator or padding".into());
                }
                let imported = Self { repeat, events };
                // Use the same capacity and delay checks as an onboard write.
                imported.encode()?;
                return Ok(imported);
            }
            events.push(Event {
                usage: vk_usage(vk)?,
                down: u16::from_le_bytes([c, d]) != 0,
                delay_ms: u32::from_le_bytes([m0, m1, m2, m3]).max(3),
            });
            rest = tail;
        }
        Err("Missing .mck terminator".into())
    }
}

// Windows virtual keys, including the editor's special codes. Match the
// full 16-bit value so unknown codes cannot alias supported keys.
fn vk_usage(vk: u16) -> Result<u8> {
    Ok(match vk {
        0x08 => 0x2a,
        0x09 => 0x2b,
        0x0d => 0x28,
        0x10 | 0xa0 => 0xe1,
        0x11 | 0xa2 => 0xe0,
        0x12 | 0xa4 => 0xe2,
        0x13 => 0x48,
        0x14 => 0x39,
        0x1b => 0x29,
        0x20 => 0x2c,
        0x21..=0x28 => [0x4b, 0x4e, 0x4d, 0x4a, 0x50, 0x52, 0x4f, 0x51][usize::from(vk - 0x21)],
        0x2c => 0x46,
        0x2d => 0x49,
        0x2e => 0x4c,
        0x30 => 0x27,
        0x31..=0x39 => vk as u8 - 0x31 + 0x1e,
        0x41..=0x5a => vk as u8 - 0x41 + 4,
        0x5b => 0xe3,
        0x5c => 0xe7,
        0x5d => 0x65,
        0x60 => 0x62,
        0x61..=0x69 => vk as u8 - 0x61 + 0x59,
        0x6a => 0x55,
        0x6b => 0x57,
        0x6d => 0x56,
        0x6e => 0x63,
        0x6f => 0x54,
        0x70..=0x7b => vk as u8 - 0x70 + 0x3a,
        0x90 => 0x53,
        0x91 => 0x47,
        0xa1 => 0xe5,
        0xa3 => 0xe4,
        0xa5 => 0xe6,
        0xba..=0xc3 => {
            [0x33, 0x2e, 0x36, 0x2d, 0x37, 0x38, 0x35, 0x87, 0x85, 0x89][usize::from(vk - 0xba)]
        }
        0xdb..=0xde => [0x2f, 0x31, 0x30, 0x34][usize::from(vk - 0xdb)],
        0xe2 => 0x64,
        0xf0..=0xf2 => vk as u8,
        0xfd => 0x58,
        _ => return Err(format!("Unsupported .mck virtual key 0x{vk:04x}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(delay_ms: u32) -> Event {
        Event {
            usage: 4,
            down: true,
            delay_ms,
        }
    }

    #[test]
    fn addresses_cross_pages() {
        for (m, start) in [(1, 0xdc00), (2, 0xde80), (3, 0xe100), (4, 0xe380)] {
            for g in 1..=5 {
                assert_eq!(address(m, g), Ok(start + u16::from(g - 1) * 128));
            }
        }
        for (m, g) in [(0, 1), (5, 1), (1, 0), (1, 6), (255, 255)] {
            assert!(address(m, g).is_err());
        }
    }

    #[test]
    fn erased_and_recorded_slots() {
        assert_eq!(Macro::default().used(), 4);
        assert_eq!(Macro::default().encode().unwrap(), [0; SLOT]);
        assert_eq!(Macro::decode(&[0; SLOT]).unwrap(), Macro::default());
        let mut slot = [0; SLOT];
        slot[..6].copy_from_slice(&[0, 2, 1, 4, 0x81, 4]);
        let recorded = Macro::decode(&slot).unwrap();
        assert_eq!(recorded.repeat, 2);
        assert_eq!(
            recorded.events,
            [
                event(1),
                Event {
                    down: false,
                    ..event(1)
                }
            ]
        );
        assert_eq!(recorded.encode().unwrap(), slot);
    }

    #[test]
    fn full_slot_reserves_terminator() {
        for (short, long) in [(62, 0), (59, 1), (2, 20)] {
            let mut value = Macro {
                repeat: 1,
                events: vec![event(127); short],
            };
            value.events.extend(vec![event(128); long]);
            assert_eq!(value.used(), SLOT);
            let slot = value.encode().unwrap();
            assert_eq!(&slot[126..], &[0, 0]);
            assert_eq!(Macro::decode(&slot).unwrap(), value);
            value.events.push(event(1));
            assert_eq!(value.used(), SLOT + 2);
            assert!(value.encode().is_err());
        }
    }

    #[test]
    fn long_delay_and_count_are_big_endian() {
        let mut value = Macro {
            repeat: 0x102,
            events: vec![
                Event {
                    down: false,
                    ..event(300)
                },
                event(6_553_599),
            ],
        };
        let slot = value.encode().unwrap();
        assert_eq!(
            &slot[..14],
            &[1, 2, 0x83, 4, 0, 3, 0, 3, 99, 4, 0, 3, 255, 255]
        );
        value.events[0].delay_ms = 303;
        assert_eq!(Macro::decode(&slot).unwrap(), value);
        for ms in [0, 6_553_600, u32::MAX] {
            value.events[0] = event(ms);
            assert!(value.encode().is_err());
        }
        value.events.clear();
        value.repeat = 0;
        assert!(value.encode().is_err());
    }

    #[test]
    fn malformed_slots_are_rejected() {
        assert!(Macro::decode(&[0; 127]).is_err());
        assert!(Macro::decode(&[0; 129]).is_err());
        for bytes in [
            &[0, 0, 1, 4][..],
            &[0, 1, 0, 0, 1, 4],
            &[0, 1, 0, 3],
            &[0, 1, 128, 4],
            &[0, 1, 1, 0],
            &[0, 1, 1, 255],
            &[0, 1, 3, 4, 0, 3, 0, 0],
            &[0, 1, 3, 4, 0, 3, 0, 1],
            &[0, 1, 100, 4, 0, 3, 0, 2],
        ] {
            let mut slot = [0; SLOT];
            slot[..bytes.len()].copy_from_slice(bytes);
            assert!(Macro::decode(&slot).is_err(), "{bytes:?}");
        }
        let mut full = [1, 4].repeat(64);
        assert!(Macro::decode(&full).is_err());
        full[126..].copy_from_slice(&[0, 3]);
        assert!(Macro::decode(&full).is_err());
    }

    fn mck() -> [u8; MCK_SIZE] {
        let mut file = [0; MCK_SIZE];
        file[..4].copy_from_slice(&0xfafb88a0u32.to_le_bytes());
        file[0xc] = 1;
        file
    }

    fn import(file: [u8; MCK_SIZE]) -> Result<Macro> {
        Macro::from_mck(&file.map(|b| b.rotate_right(2)))
    }

    #[test]
    fn imports_virtual_keys_and_official_timing() {
        let mut file = mck();
        file[0x6a..0x7a].copy_from_slice(&[0xbf, 0, 1, 0, 1, 0, 0, 0, 0xbf, 0, 0, 0, 0, 0, 0, 0]);
        let imported = import(file).unwrap();
        assert_eq!(
            &imported.encode().unwrap()[..6],
            &[0, 1, 3, 0x38, 0x83, 0x38]
        );
        file[0x68..0x6a].copy_from_slice(&[2, 1]);
        file[0x6e..0x72].copy_from_slice(&300u32.to_le_bytes());
        let imported = import(file).unwrap();
        assert_eq!(imported.repeat, 0x102);
        assert_eq!(imported.events[0].delay_ms, 300);
        for (vk, usage) in [
            (0x11, 0xe0),
            (0xa1, 0xe5),
            (0x5c, 0xe7),
            (0x41, 4),
            (0xf1, 0xf1),
            (0xfd, 0x58),
        ] {
            assert_eq!(vk_usage(vk), Ok(usage));
        }
    }

    #[test]
    fn invalid_import_never_returns_a_partial_macro() {
        assert!(Macro::from_mck(&[0; 833]).is_err());
        assert!(Macro::from_mck(&[0; 835]).is_err());
        for offset in [0, 0x10, 0x13, 0x6b, 0x72, MCK_SIZE - 1] {
            let mut file = mck();
            file[offset] ^= 1;
            assert!(import(file).is_err());
        }
        let mut file = mck();
        for entry in file[0x6a..].as_chunks_mut::<8>().0.iter_mut().take(62) {
            entry[0] = 0x41;
        }
        assert_eq!(import(file).unwrap().used(), SLOT);
        file[0x6a + 62 * 8] = 0x41;
        assert!(import(file).is_err());
        file[0x6a + 62 * 8] = 0;
        file[0x6e..0x72].fill(255);
        assert!(import(file).is_err());
    }
}

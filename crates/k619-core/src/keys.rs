//! K619 physical keys and big-endian D8 function words.
use crate::Result;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Clone, Copy, Debug)]
pub struct Key {
    pub name: &'static str,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub led: u8,
    pub default: u32,
    pub(crate) matrix: u8,
}

const FN: u32 = 0x2000_0000;
const SINGLE: usize = 0x210;

const fn key(name: &'static str, rect: [u16; 4], matrix: u8, led: u8, default: u32) -> Key {
    let [x, y, w, h] = rect;
    Key {
        name,
        x,
        y,
        w,
        h,
        matrix,
        led,
        default,
    }
}

// Physical order (key number minus one). Matrix and LED wiring are independent.
#[rustfmt::skip]
pub const KEYS: [Key; 104] = [
    key("Esc",        [ 15,  40,  17, 19],   0,   0, 0x29),
    key("F1",         [ 66,  40,  17, 19],  12,   2, 0x3a),
    key("F2",         [ 92,  40,  17, 19],  18,   3, 0x3b),
    key("F3",         [117,  40,  17, 19],  24,   4, 0x3c),
    key("F4",         [143,  40,  17, 19],  30,   5, 0x3d),
    key("F5",         [181,  40,  17, 19],  36,   6, 0x3e),
    key("F6",         [207,  40,  17, 19],  42,   7, 0x3f),
    key("F7",         [232,  40,  17, 19],  48,   8, 0x40),
    key("F8",         [259,  40,  17, 19],  54,   9, 0x41),
    key("F9",         [297,  40,  17, 19],  60,  10, 0x42),
    key("F10",        [323,  40,  17, 19],  66,  11, 0x43),
    key("F11",        [348,  40,  17, 19],  72,  12, 0x44),
    key("F12",        [374,  40,  17, 19],  78,  13, 0x45),
    key("PrtSc",      [407,  40,  17, 19],  84,  14, 0x46),
    key("ScrollLock", [432,  40,  17, 19],  90,  15, 0x47),
    key("Pause",      [458,  40,  17, 19],  96,  16, 0x48),

    key("`",          [ 15,  69,  17, 19],   1,  21, 0x35),
    key("1",          [ 41,  69,  17, 19],   7,  22, 0x1e),
    key("2",          [ 66,  69,  17, 19],  13,  23, 0x1f),
    key("3",          [ 91,  69,  17, 19],  19,  24, 0x20),
    key("4",          [117,  69,  17, 19],  25,  25, 0x21),
    key("5",          [143,  69,  17, 19],  31,  26, 0x22),
    key("6",          [169,  70,  17, 19],  37,  27, 0x23),
    key("7",          [195,  70,  17, 19],  43,  28, 0x24),
    key("8",          [220,  70,  17, 19],  49,  29, 0x25),
    key("9",          [246,  70,  17, 19],  55,  30, 0x26),
    key("0",          [272,  70,  17, 19],  61,  31, 0x27),
    key("-",          [297,  70,  17, 19],  67,  32, 0x2d),
    key("=",          [323,  70,  17, 19],  73,  33, 0x2e),
    key("Backspace",  [349,  69,  41, 19],  79,  34, 0x2a),
    key("Insert",     [407,  69,  17, 19],  85,  35, 0x49),
    key("Home",       [432,  70,  17, 19],  91,  36, 0x4a),
    key("PgUp",       [458,  70,  17, 19],  97,  37, 0x4b),
    key("NumLock",    [491,  70,  17, 19], 103,  38, 0x53),
    key("Num/",       [516,  70,  17, 19], 109,  39, 0x54),
    key("Num*",       [542,  70,  17, 19], 115,  40, 0x55),
    key("Num-",       [568,  70,  17, 19], 121,  41, 0x56),

    key("Tab",        [ 15,  95,  29, 19],   2,  42, 0x2b),
    key("Q",          [ 53,  95,  17, 19],   8,  43, 0x14),
    key("W",          [ 79,  95,  17, 19],  14,  44, 0x1a),
    key("E",          [105,  96,  17, 19],  20,  45, 0x08),
    key("R",          [130,  95,  17, 19],  26,  46, 0x15),
    key("T",          [156,  95,  17, 19],  32,  47, 0x17),
    key("Y",          [182,  95,  17, 19],  38,  48, 0x1c),
    key("U",          [207,  95,  17, 19],  44,  49, 0x18),
    key("I",          [234,  95,  17, 19],  50,  50, 0x0c),
    key("O",          [259,  95,  17, 19],  56,  51, 0x12),
    key("P",          [284,  95,  17, 19],  62,  52, 0x13),
    key("[",          [310,  95,  17, 19],  68,  53, 0x2f),
    key("]",          [335,  95,  17, 19],  74,  54, 0x30),
    key("\\",         [362,  95,  28, 19],  80,  55, 0x31),
    key("Delete",     [407,  95,  17, 19],  86,  56, 0x4c),
    key("End",        [432,  95,  17, 19],  92,  57, 0x4d),
    key("PgDn",       [458,  95,  17, 19],  98,  58, 0x4e),
    key("Num7",       [491,  95,  17, 19], 104,  59, 0x5f),
    key("Num8",       [517,  95,  17, 19], 110,  60, 0x60),
    key("Num9",       [542,  95,  17, 19], 116,  61, 0x61),
    key("Num+",       [568,  96,  17, 43], 122,  62, 0x57),

    key("CapsLock",   [ 15, 121,  35, 19],   3,  63, 0x39),
    key("A",          [ 59, 120,  17, 19],   9,  64, 0x04),
    key("S",          [ 85, 120,  17, 19],  15,  65, 0x16),
    key("D",          [111, 120,  17, 19],  21,  66, 0x07),
    key("F",          [136, 120,  17, 19],  27,  67, 0x09),
    key("G",          [162, 120,  17, 19],  33,  68, 0x0a),
    key("H",          [188, 120,  17, 19],  39,  69, 0x0b),
    key("J",          [214, 120,  17, 19],  45,  70, 0x0d),
    key("K",          [240, 120,  17, 19],  51,  71, 0x0e),
    key("L",          [265, 120,  17, 19],  57,  72, 0x0f),
    key(";",          [291, 120,  17, 19],  63,  73, 0x33),
    key("'",          [316, 120,  17, 19],  69,  74, 0x34),
    key("Enter",      [343, 120,  47, 19],  81,  76, 0x28),
    key("Num4",       [491, 121,  17, 19], 105,  80, 0x5c),
    key("Num5",       [516, 121,  17, 19], 111,  81, 0x5d),
    key("Num6",       [541, 121,  17, 19], 117,  82, 0x5e),

    key("LShift",     [ 15, 146,  48, 19],   4,  84, 0x0600_00e1),
    key("Z",          [ 72, 146,  17, 19],  10,  86, 0x1d),
    key("X",          [ 98, 146,  17, 19],  16,  87, 0x1b),
    key("C",          [124, 146,  17, 19],  22,  88, 0x06),
    key("V",          [150, 146,  17, 19],  28,  89, 0x19),
    key("B",          [175, 146,  17, 19],  34,  90, 0x05),
    key("N",          [202, 146,  17, 19],  40,  91, 0x11),
    key("M",          [227, 146,  17, 19],  46,  92, 0x10),
    key(",",          [252, 146,  17, 19],  52,  93, 0x36),
    key(".",          [278, 146,  17, 19],  58,  94, 0x37),
    key("/",          [304, 146,  17, 19],  64,  95, 0x38),
    key("RShift",     [330, 146,  60, 19],  82,  97, 0x0600_00e5),
    key("Up",         [433, 147,  17, 19],  94,  99, 0x52),
    key("Num1",       [491, 146,  17, 19], 106, 101, 0x59),
    key("Num2",       [516, 146,  17, 19], 112, 102, 0x5a),
    key("Num3",       [541, 146,  17, 19], 118, 103, 0x5b),

    key("LCtrl",      [ 15, 172,  22, 19],   5, 105, 0x0600_00e0),
    key("LWin",       [ 48, 172,  22, 19],  11, 106, 0x0600_00e3),
    key("LAlt",       [ 80, 172,  22, 19],  17, 107, 0x0600_00e2),
    key("Space",      [112, 172, 149, 19],  35, 110, 0x2c),
    key("RAlt",       [272, 172,  22, 19],  53, 113, 0x0600_00e6),
    key("Fn",         [304, 172,  22, 19],  59, 114, FN),
    key("App",        [336, 172,  22, 19],  65, 115, 0x65),
    key("RCtrl",      [368, 172,  22, 19],  83, 118, 0x0600_00e4),
    key("Left",       [407, 172,  17, 19],  89, 119, 0x50),
    key("Down",       [432, 172,  17, 19],  95, 120, 0x51),
    key("Right",      [458, 172,  17, 19], 101, 121, 0x4f),
    key("Num0",       [491, 172,  41, 19], 107, 122, 0x62),
    key("Num.",       [542, 172,  17, 19], 119, 124, 0x63),
    key("NumEnter",   [568, 147,  17, 43], 124, 104, 0x58),
];

pub const MEDIA: &[(u16, &str)] = &[
    (0x183, "Media Player"),
    (0x0cd, "Play/Pause"),
    (0x0b7, "Stop"),
    (0x0b6, "Previous"),
    (0x0b5, "Next"),
    (0x0e9, "Volume Up"),
    (0x0ea, "Volume Down"),
    (0x0e2, "Mute"),
    (0x18a, "Email"),
    (0x192, "Calculator"),
    (0x194, "File Browser"),
    (0x221, "Search"),
    (0x223, "Home Page"),
    (0x224, "Back"),
    (0x225, "Forward"),
    (0x226, "Browser Stop"),
    (0x227, "Refresh"),
    (0x22a, "Favorites"),
];

const MODIFIERS: [&str; 8] = [
    "LCtrl", "LShift", "LAlt", "LWin", "RCtrl", "RShift", "RAlt", "RWin",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Binding {
    /// Keyboard usage and the HID modifier bitmap (bit 0 LCtrl through bit 7 RWin).
    Key {
        usage: u8,
        modifiers: u8,
    },
    /// A standalone HID modifier usage (0xE0 through 0xE7).
    Modifier(u8),
    Media(u16),
    Unknown(u32),
}

impl Binding {
    pub fn decode(word: u32) -> Self {
        match word.to_be_bytes() {
            // Keyboard usages represented in the K619 VK-to-HID map.
            [
                0,
                0,
                modifiers,
                usage @ (0x04..=0x31 | 0x33..=0x65 | 0x85 | 0x87 | 0x89),
            ] => Self::Key { usage, modifiers },
            [6, 0, 0, usage @ 0xe0..=0xe7] => Self::Modifier(usage),
            [4, 0, _, _] if MEDIA.iter().any(|&(id, _)| id == word as u16) => {
                Self::Media(word as u16)
            }
            _ => Self::Unknown(word),
        }
    }

    pub fn encode(self) -> Result<u32> {
        let word = match self {
            Self::Key { usage, modifiers } => u32::from_be_bytes([0, 0, modifiers, usage]),
            Self::Modifier(usage) => 0x0600_0000 | u32::from(usage),
            Self::Media(id) => 0x0400_0000 | u32::from(id),
            Self::Unknown(_) => return Err("Unknown function words are read-only".into()),
        };
        if Self::decode(word) != self {
            return Err(format!("Unsupported key binding {self:?}"));
        }
        Ok(word)
    }
}

impl fmt::Display for Binding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Key { usage, modifiers } => {
                for (bit, name) in MODIFIERS.iter().enumerate() {
                    if modifiers & (1 << bit) != 0 {
                        write!(f, "{name}+")?;
                    }
                }
                if let Some(key) = KEYS.iter().find(|k| k.default == u32::from(usage)) {
                    return f.write_str(key.name);
                }
                write!(f, "HID 0x{usage:02X}")
            }
            Self::Modifier(id @ 0xe0..=0xe7) => f.write_str(MODIFIERS[usize::from(id - 0xe0)]),
            Self::Modifier(id) => write!(f, "Modifier 0x{id:02X}"),
            Self::Media(id) => match MEDIA.iter().find(|&&(usage, _)| id == usage) {
                Some((_, name)) => f.write_str(name),
                None => write!(f, "Consumer 0x{id:04X}"),
            },
            Self::Unknown(FN) => f.write_str("Fn"),
            Self::Unknown(word) => write!(f, "0x{word:08X}"),
        }
    }
}

fn resolve(page: &[u8], index: usize) -> Result<(usize, Binding)> {
    if page.len() != 1024 {
        return Err("D8 matrix must be exactly 1024 bytes".into());
    }
    let key = KEYS.get(index).ok_or("Key index out of range")?;
    let direct = usize::from(key.matrix) * 4;
    let word = |at: usize| u32::from_be_bytes(page[at..at + 4].try_into().unwrap());
    let (offset, value) = match word(direct).to_be_bytes() {
        [2, 0, 0, slot @ 0..=47] => {
            let at = SINGLE + usize::from(slot) * 4;
            let value = word(at);
            if value >> 24 == 2 {
                return Err("Nested D8 marker".into());
            }
            (at, value)
        }
        [2, ..] => return Err(format!("Invalid D8 marker for {}", key.name)),
        bytes => (direct, u32::from_be_bytes(bytes)),
    };
    Ok((offset, Binding::decode(value)))
}

/// Read a zero-based physical key, following at most one FnSingle marker.
pub fn read(page: &[u8], index: usize) -> Result<Binding> {
    resolve(page, index).map(|(_, binding)| binding)
}

/// Patch only the resolved word. Fn, unknown words and the combo layer are read-only.
pub fn write(page: &mut [u8], index: usize, binding: Binding) -> Result<()> {
    let offset = writable_offset(page, index)?;
    page[offset..offset + 4].copy_from_slice(&binding.encode()?.to_be_bytes());
    Ok(())
}

pub(crate) fn writable_offset(page: &[u8], index: usize) -> Result<usize> {
    let (offset, current) = resolve(page, index)?;
    if KEYS[index].default == FN || matches!(current, Binding::Unknown(_)) {
        return Err(format!("{} ({current}) is read-only", KEYS[index].name));
    }
    if offset >= SINGLE {
        let slot = ((offset - SINGLE) / 4) as u8;
        let aliases = page[..SINGLE]
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|w| **w == [2, 0, 0, slot])
            .count();
        if aliases != 1 {
            return Err("Shared FnSingle marker is read-only".into());
        }
    }
    Ok(offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_and_default_round_trip() {
        let mut matrix = [false; 132];
        let mut leds = [false; 126];
        let mut page = [0; 1024];
        for (i, k) in KEYS.iter().enumerate() {
            assert!(!std::mem::replace(&mut matrix[k.matrix as usize], true));
            assert!(!std::mem::replace(&mut leds[k.led as usize], true));
            assert!(k.x >= 15 && k.y >= 40 && k.x + k.w <= 585 && k.y + k.h <= 191);
            let at = usize::from(k.matrix) * 4;
            page[at..at + 4].copy_from_slice(&k.default.to_be_bytes());
            let default = Binding::decode(k.default);
            assert_eq!(read(&page, i).unwrap(), default);
            if i == 95 {
                assert_eq!(default, Binding::Unknown(FN));
                assert!(write(&mut page, i, Binding::Modifier(0xe0)).is_err());
            } else {
                write(&mut page, i, Binding::Media(0xcd)).unwrap();
                write(&mut page, i, default).unwrap();
                assert_eq!(page[at..at + 4], k.default.to_be_bytes());
            }
        }
    }

    #[test]
    fn function_words() {
        for &(usage, name) in MEDIA {
            let binding = Binding::Media(usage);
            assert_eq!(binding.encode().unwrap(), 0x0400_0000 | u32::from(usage));
            assert_eq!(binding.to_string(), name);
        }
        for id in 0xe0..=0xe7 {
            assert_eq!(
                Binding::Modifier(id).encode().unwrap(),
                0x0600_0000 | u32::from(id)
            );
        }
        assert_eq!(Binding::decode(0x8104).to_string(), "LCtrl+RWin+A");
        assert_eq!(Binding::decode(0xff35).encode().unwrap(), 0xff35);
        for bad in [
            Binding::Modifier(0xdf),
            Binding::Modifier(0xe8),
            Binding::Media(0xffff),
            Binding::Key {
                usage: 0xe0,
                modifiers: 1,
            },
            Binding::Unknown(4),
        ] {
            assert!(bad.encode().is_err());
        }
    }

    #[test]
    fn patch_only_resolved_word() {
        for (raw, at) in [(0x29u32, 0), (0x0200_0000, SINGLE), (0x0200_002f, 0x2cc)] {
            let mut page = [0xa5; 1024];
            page[..4].copy_from_slice(&raw.to_be_bytes());
            page[at..at + 4].copy_from_slice(&[0, 0, 0, 0x29]);
            assert_eq!(read(&page, 0).unwrap().to_string(), "Esc");
            let mut expected = page;
            expected[at..at + 4].copy_from_slice(&[0, 0, 1, 4]);
            write(
                &mut page,
                0,
                Binding::Key {
                    usage: 4,
                    modifiers: 1,
                },
            )
            .unwrap();
            assert_eq!(page, expected);
        }
    }

    #[test]
    fn reject_bad_pages_indices_and_markers() {
        let mut page = [0; 1025];
        for (len, index) in [
            (0, 0),
            (1023, 0),
            (1025, 0),
            (1024, 104),
            (1024, usize::MAX),
        ] {
            assert!(read(&page[..len], index).is_err());
            assert!(write(&mut page[..len], index, Binding::Media(0xcd)).is_err());
        }
        let mut page = [0; 1024];
        page[SINGLE..SINGLE + 4].copy_from_slice(&[2, 0, 0, 1]);
        for marker in [
            [2, 0, 0, 48],
            [2, 0, 0, 255],
            [2, 1, 0, 0],
            [2, 0, 1, 0],
            [2, 0, 0, 0],
        ] {
            page[..4].copy_from_slice(&marker);
            let before = page;
            assert!(read(&page, 0).is_err());
            assert!(write(&mut page, 0, Binding::Media(0xcd)).is_err());
            assert_eq!(page, before);
        }
    }

    #[test]
    fn refuse_shared_marker() {
        let mut page = [0u8; 1024];
        page[..8].copy_from_slice(&[2, 0, 0, 0, 2, 0, 0, 0]);
        page[SINGLE + 3] = 4;
        let before = page;
        assert!(write(&mut page, 0, Binding::Media(0xcd)).is_err());
        assert_eq!(page, before);
    }

    #[test]
    fn unknown_words_are_read_only() {
        for raw in [
            0u32,
            0xff,
            0x0001_0004,
            0x0400_ffff,
            0x0600_00e8,
            0x1000_0110,
            0xffff_ffff,
        ] {
            let mut page = [0; 1024];
            page[..4].copy_from_slice(&raw.to_be_bytes());
            let before = page;
            assert_eq!(read(&page, 0).unwrap(), Binding::Unknown(raw));
            assert!(Binding::Unknown(raw).encode().is_err());
            assert!(write(&mut page, 0, Binding::Media(0xcd)).is_err());
            assert_eq!(page, before);
        }
    }
}

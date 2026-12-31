use crate::Result;
use serde::{Deserialize, Serialize};

pub const DATA_SIZE: usize = 1032;
// Windows hidapi returns exactly 262 bytes for C6 despite a 1032-byte buffer.
const CONFIG_REPLY_SIZE: usize = 262;
pub const IDENTIFY: [u8; 6] = [5, 5, 0x81, 0, 0, 0];
pub const IDENTITY: [u8; 8] = [5, 1, 2, 0, 0, 0, 0, 12];

#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[repr(u8)]
pub enum Page {
    Config = 0xc6,
    Palette = 0xc8,
    LedA = 0xcc,
    LedB = 0xd0,
    Matrix = 0xd8,
    MacroA = 0xdc,
    MacroB = 0xe0,
    Shared = 0xe4,
    Pc = 0xe8,
}
use Page::*;
/// Data pages before the configuration that activates them.
pub const ALL: [Page; 9] = [
    Palette, LedA, LedB, MacroA, MacroB, Shared, Pc, Matrix, Config,
];
impl Page {
    pub fn size(self) -> usize {
        if self == Config { 136 } else { 1024 }
    }
    fn opcode(self) -> u8 {
        match self {
            Config => 3,
            Matrix => 4,
            Palette => 8,
            LedA | LedB => 9,
            _ => 5,
        }
    }
    pub fn request(self) -> [u8; 6] {
        [5, self.opcode() | 128, self as u8, 0, 0, 0]
    }
    pub fn header(self) -> [u8; 8] {
        match self {
            Config => [6, 0x83, 0xc6, 0, 0, 0, 0, 0],
            Matrix => [6, 0x84, 0xd8, 0, 0x84, 0, 0, 0],
            _ => [6, self.request()[1], 0, 0, 0, 0, 0, 0],
        }
    }
    pub fn parse(self, buf: &[u8]) -> Result<Vec<u8>> {
        let valid_size =
            buf.len() == DATA_SIZE || (self == Config && buf.len() == CONFIG_REPLY_SIZE);
        if !valid_size || buf[..8] != self.header() {
            return Err(format!("invalid {self:?} response ({} bytes)", buf.len()));
        }
        Ok(buf[8..8 + self.size()].to_vec())
    }
    pub fn write_report(self, data: &[u8]) -> Result<[u8; DATA_SIZE]> {
        if matches!(self, Shared | Pc) || data.len() != self.size() {
            return Err(format!("invalid or protected {self:?} write"));
        }
        if self == Palette && data[..21] != [0; 21] {
            return Err("unknown palette prefix".into());
        }
        let mut buf = [0; DATA_SIZE];
        buf[..5].copy_from_slice(&[
            6,
            self.opcode(),
            self as u8,
            0,
            if self == Config { 0 } else { 64 },
        ]);
        buf[8..8 + data.len()].copy_from_slice(data);
        Ok(buf)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_config_reply_only() {
        let mut b = [0x52; DATA_SIZE];
        for p in ALL {
            b[..8].copy_from_slice(&p.header());
            for n in 0..DATA_SIZE {
                assert_eq!(p.parse(&b[..n]).is_ok(), p == Config && n == 262);
            }
        }
        assert_eq!(Config.parse(&b[..262]).unwrap(), vec![0x52; 136]);
        b[2] ^= 1;
        assert!(Config.parse(&b[..262]).is_err());
    }
    #[test]
    fn frames() {
        for p in ALL {
            let mut b = [0; DATA_SIZE];
            b[..8].copy_from_slice(&p.header());
            let data = p.parse(&b).unwrap();
            assert!(p.parse(&b[1..]).is_err());
            b[1] ^= 1;
            assert!(p.parse(&b).is_err());
            assert!(p.write_report(&data[1..]).is_err());
            assert_eq!(p.write_report(&data).is_err(), matches!(p, Shared | Pc));
        }
        assert_eq!(Config.request(), [5, 131, 198, 0, 0, 0]);
        assert_eq!(
            &MacroB.write_report(&[1; 1024]).unwrap()[..8],
            &[6, 5, 224, 0, 64, 0, 0, 0]
        );
    }
}

use super::{Error, Result, Transport};
use hidapi::{HidApi, HidDevice, HidError};
use std::collections::HashSet;

pub struct Native {
    command: HidDevice,
    // Linux and macOS expose both reports through the same interface.
    data: Option<HidDevice>,
}

impl Native {
    fn channel(&self, report: &[u8]) -> Result<&HidDevice> {
        match report.first() {
            Some(5) => Ok(&self.command),
            Some(6) => Ok(self.data.as_ref().unwrap_or(&self.command)),
            _ => Err(Error::Protocol("unknown K619 feature report".into())),
        }
    }
}

impl Transport for Native {
    fn send(&mut self, data: &[u8]) -> Result<()> {
        self.channel(data)?
            .send_feature_report(data)
            .map_err(hid_error)
    }

    fn get(&mut self, data: &mut [u8]) -> Result<usize> {
        self.channel(data)?
            .get_feature_report(data)
            .map_err(hid_error)
    }
}

fn hid_error(err: HidError) -> Error {
    if let HidError::IoError { error } = &err {
        match error.kind() {
            std::io::ErrorKind::PermissionDenied => return Error::Permission,
            std::io::ErrorKind::NotFound | std::io::ErrorKind::NotConnected => {
                return Error::Disconnected;
            }
            _ => {}
        }
    }
    // The default C backends surface OS errors as strings.
    let message = err.to_string();
    let lower = message.to_ascii_lowercase();
    if [
        "permission denied",
        "access is denied",
        "operation not permitted",
        "0x00000005",
        "0xe00002c1",
    ]
    .iter()
    .any(|s| lower.contains(s))
    {
        Error::Permission
    } else if [
        "no such device",
        "no such file",
        "device not connected",
        "0x0000048f",
    ]
    .iter()
    .any(|s| lower.contains(s))
    {
        Error::Disconnected
    } else {
        Error::Io(message)
    }
}

pub fn enumerate() -> Result<Vec<String>> {
    Ok(scan()?.into_iter().map(|(path, _)| path).collect())
}

pub fn open() -> Result<Native> {
    let mut devices = scan()?;
    match devices.len() {
        0 => Err(Error::Disconnected),
        1 => Ok(devices.remove(0).1),
        _ => Err(Error::Protocol("multiple K619 devices connected".into())),
    }
}

fn scan() -> Result<Vec<(String, Native)>> {
    let api = HidApi::new().map_err(hid_error)?;
    #[cfg(target_os = "macos")]
    api.set_open_exclusive(false);

    let mut seen = HashSet::new();
    let mut devices = Vec::new();
    #[cfg(windows)]
    let mut pairs = std::collections::HashMap::new();

    for info in api.device_list() {
        if (info.vendor_id(), info.product_id()) != (0x258a, 0x0049)
            || (info.usage_page(), info.usage()) != (0xff00, 1)
            || !matches!(info.interface_number(), 1 | -1)
            || !seen.insert(info.path())
        {
            continue;
        }

        let device = api.open_path(info.path()).map_err(hid_error)?;
        // A hidraw path can be reused after a hot unplug. The opened handle
        // may report the first collection, so verify usages via the descriptor.
        let opened = device.get_device_info().map_err(hid_error)?;
        if (opened.vendor_id(), opened.product_id()) != (0x258a, 0x0049) {
            return Err(Error::Disconnected);
        }
        let mut descriptor = [0; 4096];
        let len = device
            .get_report_descriptor(&mut descriptor)
            .map_err(hid_error)?;
        let path = info.path().to_string_lossy().into_owned();
        match channels(&descriptor[..len]) {
            Some([true, true]) => devices.push((
                path,
                Native {
                    command: device,
                    data: None,
                },
            )),
            #[cfg(windows)]
            Some([command, data]) if command || data => {
                // Collection numbers are not stable. Pair by physical container.
                let id = device.get_container_id().map_err(hid_error)?;
                let key = (id.data1, id.data2, id.data3, id.data4);
                if key == Default::default() {
                    return Err(Error::Protocol("missing HID container ID".into()));
                }
                let pair = pairs.entry(key).or_insert((None, None));
                let duplicate = if command {
                    pair.0.replace((path, device)).is_some()
                } else {
                    pair.1.replace(device).is_some()
                };
                if duplicate {
                    return Err(Error::Protocol("ambiguous HID collections".into()));
                }
            }
            _ => {}
        }
    }
    #[cfg(windows)]
    for (command, data) in pairs.into_values() {
        if let (Some((path, command)), Some(data)) = (command, data) {
            devices.push((
                path,
                Native {
                    command,
                    data: Some(data),
                },
            ));
        }
    }
    Ok(devices)
}

#[derive(Clone, Copy, Default)]
struct Globals {
    page: u32,
    id: u32,
    size: u32,
    count: u32,
}

// Decode HID short items. Count all Feature fields (including padding), never
// Input/Output bits or IDs that merely appear in another item's payload.
fn channels(mut bytes: &[u8]) -> Option<[bool; 2]> {
    let mut globals = Globals::default();
    let mut stack = Vec::new();
    let mut usage = None;
    let mut depth = 0usize;
    let mut vendor = false;
    let mut bits = [0u32; 2];
    while let Some((&prefix, rest)) = bytes.split_first() {
        if prefix == 0xfe {
            return None; // Unsupported long item
        }
        let len = [0, 1, 2, 4][usize::from(prefix & 3)];
        let mut raw = [0; 4];
        raw[..len].copy_from_slice(rest.get(..len)?);
        bytes = &rest[len..];
        let value = u32::from_le_bytes(raw);
        match prefix & 0xfc {
            0x04 => globals.page = value,
            0x74 => globals.size = value,
            0x84 => globals.id = value,
            0x94 => globals.count = value,
            0xa4 => stack.push(globals),
            0xb4 => globals = stack.pop()?,
            0x08 if usage.is_none() => {
                usage = Some(if len == 4 {
                    (value >> 16, value & 0xffff)
                } else {
                    (globals.page, value)
                });
            }
            0xa0 => {
                if depth == 0 {
                    vendor = value == 1 && usage == Some((0xff00, 1));
                }
                depth += 1;
            }
            0xc0 => depth = depth.checked_sub(1)?,
            0xb0 if matches!(globals.id, 5 | 6) => {
                if depth == 0 || !vendor || globals.size == 0 || globals.count == 0 {
                    return None;
                }
                let field = &mut bits[(globals.id - 5) as usize];
                *field = field.checked_add(globals.size.checked_mul(globals.count)?)?;
            }
            _ => {}
        }
        if prefix & 0x0c == 0 {
            usage = None; // Local state expires after every Main item.
        }
    }
    (depth == 0 && stack.is_empty()).then_some([bits[0] == 5 * 8, bits[1] == 1031 * 8])
}

#[cfg(test)]
mod tests {
    use super::*;

    const CMD: &[u8] = &[
        0x06, 0x00, 0xff, 0x09, 1, 0xa1, 1, 0x85, 5, 0x75, 8, 0x95, 5, 0xb1, 2, 0xc0,
    ];
    const DATA: &[u8] = &[
        0x06, 0x00, 0xff, 0x09, 1, 0xa1, 1, 0x85, 6, 0x75, 8, 0x96, 7, 4, 0xb1, 2, 0xc0,
    ];

    #[test]
    fn merged_and_split_collections() {
        assert_eq!(channels(CMD), Some([true, false]));
        assert_eq!(channels(DATA), Some([false, true]));
        assert_eq!(channels(&[CMD, DATA].concat()), Some([true, true]));
    }

    #[test]
    fn rejects_unrelated_or_incomplete_reports() {
        for (index, replacement) in [(2, 1), (4, 2), (6, 0), (8, 3), (12, 4), (13, 0x81)] {
            let mut altered = CMD.to_vec();
            altered[index] = replacement;
            assert!(!matches!(channels(&altered), Some([true, _])));
        }
        for end in 0..DATA.len() {
            assert!(!matches!(channels(&DATA[..end]), Some([_, true])));
        }
        assert_eq!(channels(&[CMD, CMD].concat()), Some([false, false]));
    }
}

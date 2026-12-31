use super::*;
use std::collections::BTreeMap;

pub(super) struct Memory {
    pages: BTreeMap<Page, Vec<u8>>,
    reply: Vec<u8>,
    #[cfg(test)]
    corrupt: bool,
}
impl Memory {
    pub fn new(p: &Profile) -> Self {
        Self {
            pages: ALL.map(|k| (k, p.page(k).to_vec())).into(),
            reply: vec![],
            #[cfg(test)]
            corrupt: false,
        }
    }
}
impl Transport for Memory {
    fn send(&mut self, b: &[u8]) -> Result<()> {
        if b == IDENTIFY {
            self.reply = IDENTITY.to_vec()
        } else if let Some(p) = ALL.into_iter().find(|p| p.request() == b) {
            self.reply = p.header().to_vec();
            self.reply.extend(&self.pages[&p]);
            self.reply.resize(DATA_SIZE, 0)
        } else if b.len() == DATA_SIZE {
            let p = ALL
                .into_iter()
                .find(|p| *p as u8 == b[2])
                .ok_or(Error::Protocol("page".into()))?;
            let data = &b[8..8 + p.size()];
            if b != p.write_report(data).map_err(Error::Protocol)? {
                return Err(Error::Protocol("frame".into()));
            }
            self.pages.insert(p, data.to_vec());
            #[cfg(test)]
            if self.corrupt {
                self.pages.get_mut(&p).unwrap()[0] ^= 1;
            }
        } else {
            return Err(Error::Protocol("command".into()));
        }
        Ok(())
    }
    fn get(&mut self, b: &mut [u8]) -> Result<usize> {
        let n = self.reply.len().min(b.len());
        b[..n].copy_from_slice(&self.reply[..n]);
        self.reply.clear();
        Ok(n)
    }
    fn wait(&self, _: u64) {}
}
#[cfg(test)]
mod tests {
    use super::*;
    use k619_core::Edit;
    #[test]
    fn transaction() {
        let p = Profile::synthetic();
        let mut d = p.clone();
        d.edit(Edit::Mode(12)).unwrap();
        d.edit(Edit::Palette {
            mode: 12,
            index: 4,
            rgb: [17, 2, 6],
        })
        .unwrap();
        let dir = std::env::temp_dir().join(format!(
            "k619-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut dev = Device::simulated(&p);
        assert!(dev.apply(&p, &p, &dir).unwrap().is_none());
        assert!(!dir.exists());
        assert!(dev.apply(&d, &p, &dir).is_err());
        let backup = dev.apply(&p, &d, &dir).unwrap().unwrap();
        assert_eq!(dev.snapshot().unwrap(), d);
        let saved = Profile::from_json(&fs::read(&backup).unwrap()).unwrap();
        assert_eq!(saved, p);
        assert!(dev.apply(&d, &p, &backup).is_err());
        assert_eq!(dev.snapshot().unwrap(), d);
        dev.apply(&d, &saved, &dir).unwrap();
        assert_eq!(dev.snapshot().unwrap(), p);
        let mut mem = Memory::new(&p);
        mem.corrupt = true;
        dev.io = Box::new(mem);
        assert!(matches!(
            dev.apply(&p, &d, &dir),
            Err(Error::Interrupted { .. })
        ));
        assert_eq!(dev.snapshot().unwrap().mode(), p.mode());
        fs::remove_dir_all(dir).unwrap()
    }
}

#[cfg(test)]
mod invalid_responses {
    use super::*;

    struct Fault {
        reply: Option<Vec<u8>>,
    }
    impl Transport for Fault {
        fn send(&mut self, data: &[u8]) -> Result<()> {
            assert_eq!(data, IDENTIFY);
            Ok(())
        }
        fn get(&mut self, buf: &mut [u8]) -> Result<usize> {
            let data = self.reply.take().ok_or(Error::Disconnected)?;
            buf[..data.len()].copy_from_slice(&data);
            Ok(data.len())
        }
        fn wait(&self, _: u64) {}
    }

    #[test]
    fn reject_truncated_identity_and_disconnect_before_page_access() {
        for reply in [Some(IDENTITY[..6].to_vec()), Some(vec![0; 8]), None] {
            let unplugged = reply.is_none();
            let mut dev = Device {
                io: Box::new(Fault { reply }),
                offline: false,
                _lock: None,
            };
            let err = dev.snapshot().unwrap_err();
            if unplugged {
                assert!(matches!(err, Error::Disconnected))
            } else {
                assert!(matches!(err, Error::Protocol(_)))
            }
        }
    }
}

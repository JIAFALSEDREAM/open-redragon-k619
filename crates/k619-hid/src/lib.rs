//! The only public hardware write entry point is Device::apply.
use k619_core::{
    Profile,
    report::{ALL, DATA_SIZE, IDENTIFY, IDENTITY, Page},
};
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
mod mock;
mod native;
pub use native::enumerate;
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("K619 disconnected")]
    Disconnected,
    #[error("HID permission denied")]
    Permission,
    #[error("Protocol: {0}")]
    Protocol(String),
    #[error("I/O: {0}")]
    Io(String),
    #[error("Verification failed: {0}")]
    Verify(String),
    #[error("Write stopped. Check device before restoring {path}: {cause}")]
    Interrupted {
        path: PathBuf,
        #[source]
        cause: Box<Error>,
    },
}
pub type Result<T> = std::result::Result<T, Error>;
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}
trait Transport {
    fn send(&mut self, data: &[u8]) -> Result<()>;
    fn get(&mut self, data: &mut [u8]) -> Result<usize>;
    fn wait(&self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms))
    }
}
pub fn data_dir() -> Result<PathBuf> {
    directories::ProjectDirs::from("org", "Open Redragon", "K619")
        .map(|d| d.data_local_dir().to_owned())
        .ok_or(Error::Io("no user data directory".into()))
}
pub fn backup(profile: &Profile, path: &Path) -> Result<()> {
    let mut options = File::options();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let bytes = serde_json::to_vec(profile).map_err(|e| Error::Io(e.to_string()))?;
    let mut f = options.open(path)?;
    f.write_all(&bytes)?;
    f.sync_all()?;
    #[cfg(unix)]
    File::open(
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?
    .sync_all()?;
    if fs::read(path)? != bytes {
        return Err(Error::Verify("backup file".into()));
    }
    Ok(())
}
pub fn archive(profile: &Profile, dir: &Path) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| Error::Io(e.to_string()))?
        .as_nanos();
    let path = dir.join(format!("k619-{stamp}.json"));
    backup(profile, &path)?;
    Ok(path)
}

pub struct Device {
    io: Box<dyn Transport>,
    offline: bool,
    _lock: Option<File>,
}
impl Device {
    pub fn connect() -> Result<Self> {
        let dir = data_dir()?;
        fs::create_dir_all(&dir)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("device.lock"))?;
        lock.try_lock()
            .map_err(|e| Error::Io(format!("K619 busy: {e}")))?;
        Ok(Self {
            io: Box::new(native::open()?),
            offline: false,
            _lock: Some(lock),
        })
    }
    pub fn simulated(profile: &Profile) -> Self {
        Self {
            io: Box::new(mock::Memory::new(profile)),
            offline: profile.is_offline(),
            _lock: None,
        }
    }
    fn exchange<'a>(&mut self, cmd: &[u8], id: u8, buf: &'a mut [u8]) -> Result<&'a [u8]> {
        self.io.send(cmd)?;
        self.io.wait(20);
        buf[0] = id;
        let n = self.io.get(buf)?;
        buf.get(..n)
            .ok_or_else(|| Error::Protocol(format!("ID {id}: {n}/{} bytes", buf.len())))
    }
    fn read(&mut self, page: Page) -> Result<Vec<u8>> {
        let mut b = [0; DATA_SIZE];
        let reply = self.exchange(&page.request(), 6, &mut b)?;
        page.parse(reply).map_err(Error::Protocol)
    }
    pub fn snapshot(&mut self) -> Result<Profile> {
        let mut b = [0; 8];
        if self.exchange(&IDENTIFY, 5, &mut b)? != IDENTITY {
            return Err(Error::Protocol("unexpected PSD".into()));
        }
        let mut pages = std::collections::BTreeMap::new();
        for p in ALL {
            pages.insert(p, self.read(p)?);
        }
        let p = Profile::new(pages).map_err(Error::Protocol)?;
        Ok(if self.offline { p.into_offline() } else { p })
    }
    /// Re-read and compare the exact baseline, including reserved fields.
    pub fn apply(
        &mut self,
        baseline: &Profile,
        desired: &Profile,
        dir: &Path,
    ) -> Result<Option<PathBuf>> {
        let original = self.snapshot()?;
        if &original != baseline {
            return Err(Error::Verify("device changed; sync again".into()));
        }
        if &original.restore(desired).map_err(Error::Protocol)? != desired {
            return Err(Error::Protocol("protected fields changed".into()));
        }
        let mut writes = vec![];
        for p in ALL {
            if original.page(p) != desired.page(p) {
                writes.push((p, p.write_report(desired.page(p)).map_err(Error::Protocol)?));
            }
        }
        if writes.is_empty() {
            return Ok(None);
        }
        let path = archive(&original, dir)?;
        let commit = || -> Result<()> {
            for (page, buf) in writes {
                if self.read(page)? != original.page(page) {
                    return Err(Error::Verify(format!("{page:?} changed before write")));
                }
                self.io.send(&buf)?;
                self.io.wait(50);
                if self.read(page)? != desired.page(page) {
                    return Err(Error::Verify(format!("{page:?} readback")));
                }
            }
            Ok(())
        };
        commit().map_err(|cause| Error::Interrupted {
            path: path.clone(),
            cause: Box::new(cause),
        })?;
        Ok(Some(path))
    }
}

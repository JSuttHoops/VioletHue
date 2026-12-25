//! VioletOS commits /data on fsync. Keep the existing SDK journal paths and
//! format, but check each write, including errors reported only at commit.
use crate::profile::Profile;
use miniz_oxide::{deflate::compress_to_vec_zlib, inflate::decompress_to_vec_zlib_with_limit};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

const SLOTS: [&str; 2] = ["pr.a", "pr.b"]; // Journal truncated "violethue/prefs" to 12 bytes
const MAX_PROFILE: usize = 512 * 1024;
const MAX_ARTICLE: usize = 96 * 1024;
const MAX_RECORD: usize = 112 * 1024;

pub struct Library {
    root: PathBuf,
    seq: u64,
    next: usize,
    committed: Profile,
    repair: bool,
}

fn invalid() -> io::Error {
    ErrorKind::InvalidData.into()
}

fn removed_pin(old: &Profile, new: &Profile) -> bool {
    old.pins.iter().any(|p| !new.pins.contains(p))
}

// The file bridge can return EINTR when the current write-back allowance
// is exhausted. Give it a few passes without spinning indefinitely.
fn commit(file: &File) -> io::Result<()> {
    for retry in 0..4 {
        match file.sync_all() {
            Err(e) if e.kind() == ErrorKind::Interrupted => {
                std::thread::sleep(std::time::Duration::from_millis(4 << retry));
            }
            result => return result,
        }
    }
    file.sync_all()
}

fn read(path: &Path, max: usize) -> io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    File::open(path)?
        .take(max as u64 + 1)
        .read_to_end(&mut buf)?;
    if buf.len() > max {
        return Err(invalid());
    }
    Ok(buf)
}

fn parse(bytes: &[u8]) -> Option<(u64, Profile)> {
    let (head, body) = std::str::from_utf8(bytes).ok()?.split_once('\n')?;
    let seq = head.strip_prefix("V1:")?.parse().ok()?;
    Some((
        seq,
        Profile::decode(body.trim_end().strip_suffix("\nEND")?)?,
    ))
}

impl Library {
    pub fn open(root: impl Into<PathBuf>) -> io::Result<Self> {
        let root = root.into();
        fs::create_dir_all(&root)?;
        let mut best = None;
        let mut damaged = false;
        let mut older = None;
        for (i, name) in SLOTS.iter().enumerate() {
            let record = match read(&root.join(name), MAX_PROFILE + 32) {
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) if e.kind() == ErrorKind::InvalidData => None,
                Err(e) => return Err(e),
                Ok(bytes) => parse(&bytes),
            };
            if let Some((seq, prefs)) = record {
                if best.as_ref().is_none_or(|(n, _, _)| seq > *n) {
                    older = best.replace((seq, prefs, i));
                } else {
                    older = Some((seq, prefs, i));
                }
            } else {
                damaged = true;
            }
        }
        // Never replace an unreadable library with empty defaults.
        if damaged && best.is_none() {
            return Err(invalid());
        }
        let (seq, committed, active) = best.unwrap_or((0, Profile::default(), 1));
        let repair = damaged || older.is_some_and(|(_, old, _)| removed_pin(&old, &committed));
        Ok(Self {
            root,
            seq,
            next: 1 - active,
            committed,
            repair,
        })
    }

    pub fn profile(&self) -> &Profile {
        &self.committed
    }

    fn write(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let path = self.root.join(name);
        let mut file = File::create(&path)?;
        file.write_all(bytes)?;
        commit(&file)?;
        drop(file);
        // VioletOS commits the path with the file. A separate directory
        // commit is necessary for unlink, not for every resident write.
        #[cfg(all(unix, not(violet_guest)))]
        self.sync_dir()?;
        if read(&path, bytes.len())? != bytes {
            return Err(invalid());
        }
        Ok(())
    }

    fn sync_dir(&self) -> io::Result<()> {
        // Windows doesn't offer a directory handle through File::open.
        #[cfg(unix)]
        commit(&File::open(&self.root)?)?;
        Ok(())
    }

    fn journal(&mut self, prefs: &Profile) -> io::Result<()> {
        let raw = prefs.encode();
        if raw.len() > MAX_PROFILE {
            return Err(invalid());
        }
        let next = self.seq.checked_add(1).ok_or_else(invalid)?;
        if let Err(error) = self.write(
            SLOTS[self.next],
            format!("V1:{next}\n{raw}\nEND\n").as_bytes(),
        ) {
            // A late quota error can leave a rejected write in the resident
            // layer. Never allow it to become a successful save on retry.
            if fs::remove_file(self.root.join(SLOTS[self.next])).is_ok() {
                let _ = self.sync_dir();
            }
            return Err(error);
        }
        self.seq = next;
        self.next = 1 - self.next;
        Ok(())
    }

    pub fn save(&mut self, prefs: &Profile) -> io::Result<()> {
        // Appending a pin needs just one commit. Only removal needs a
        // second commit to scrub the fallback, plus article collection.
        let scrub = removed_pin(&self.committed, prefs);
        if let Err(e) = self.journal(prefs) {
            let _ = self.collect_articles();
            return Err(e);
        }
        self.committed = prefs.clone();
        self.repair |= scrub;
        if self.repair {
            self.recover()?;
        }
        Ok(())
    }

    // The newer slot wins even if a crash interrupted erasing a removed pin
    // from the fallback. Repair it before collecting unreferenced articles.
    pub fn recover(&mut self) -> io::Result<()> {
        if self.repair {
            self.journal(&self.committed.clone())?;
        }
        let result = self.collect_articles();
        self.repair = result.is_err();
        result
    }

    fn collect_articles(&self) -> io::Result<()> {
        let mut removed = false;
        for item in fs::read_dir(&self.root)? {
            let name = item?.file_name();
            let Some(id) = name
                .to_str()
                .and_then(|s| s.strip_suffix(".read"))
                .and_then(|s| s.parse::<u64>().ok())
            else {
                continue;
            };
            if !self.committed.pins.iter().any(|p| p.offline == Some(id)) {
                fs::remove_file(self.root.join(name))?;
                removed = true;
            }
        }
        if removed {
            self.sync_dir()?;
        }
        Ok(())
    }

    // Only the already extracted Reader body is saved. Tie it to the address
    // inside the checksummed stream so mixed-up files cannot impersonate a pin.
    pub fn download(&self, url: &str, source: &str) -> io::Result<u64> {
        if source.is_empty() || source.len() > MAX_ARTICLE || url.contains('\n') {
            return Err(invalid());
        }
        let id = self.seq.checked_add(1).ok_or_else(invalid)?;
        if self.committed.pins.iter().any(|p| p.offline == Some(id)) {
            return Err(invalid());
        }
        let data = format!("VH1\n{url}\n{source}");
        let bytes = compress_to_vec_zlib(data.as_bytes(), 3);
        if data.len() > MAX_RECORD || bytes.len() > MAX_RECORD {
            return Err(invalid());
        }
        let name = format!("{id}.read");
        if let Err(e) = self.write(&name, &bytes) {
            let _ = fs::remove_file(self.root.join(name));
            return Err(e);
        }
        Ok(id)
    }

    pub fn article(&self, id: u64, url: &str) -> io::Result<Box<str>> {
        if !self
            .committed
            .pins
            .iter()
            .any(|p| p.url == url && p.offline == Some(id))
        {
            return Err(invalid());
        }
        let bytes = read(&self.root.join(format!("{id}.read")), MAX_RECORD)?;
        let data = decompress_to_vec_zlib_with_limit(&bytes, MAX_RECORD).map_err(|_| invalid())?;
        let body = std::str::from_utf8(&data)
            .ok()
            .and_then(|s| s.strip_prefix("VH1\n"))
            .and_then(|s| s.strip_prefix(url))
            .and_then(|s| s.strip_prefix('\n'))
            .filter(|s| !s.is_empty() && s.len() <= MAX_ARTICLE)
            .ok_or_else(invalid)?;
        Ok(body.into())
    }
}

use std::fs;
use std::io;
use std::path::PathBuf;

use crate::paths;

#[derive(Clone)]
pub struct Entry {
    pub id: String,
    pub audio: PathBuf,
    pub transcript: Option<String>,
}

impl Entry {
    pub fn title(&self) -> String {
        match self.id.split_once('_') {
            Some((date, time)) => format!("{date} {}", time.replacen('-', ":", 2)),
            None => self.id.clone(),
        }
    }
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn open() -> io::Result<Store> {
        let dir = paths::data_dir();
        fs::create_dir_all(&dir)?;
        Ok(Store { dir })
    }

    pub fn create(&self) -> Entry {
        let stamp = now();
        let mut id = stamp.clone();
        let mut n = 1;
        while self.audio(&id).exists() {
            n += 1;
            id = format!("{stamp}-{n}");
        }
        self.entry(&id)
    }

    pub fn entry(&self, id: &str) -> Entry {
        Entry {
            id: id.to_owned(),
            audio: self.audio(id),
            transcript: fs::read_to_string(self.transcript(id)).ok(),
        }
    }

    pub fn entries(&self) -> Vec<Entry> {
        let mut ids: Vec<String> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|file| PathBuf::from(file.file_name()))
            .filter(|name| name.extension().is_some_and(|ext| ext == "flac"))
            .filter_map(|name| name.file_stem().map(|stem| stem.to_string_lossy().into_owned()))
            .collect();
        ids.sort_unstable_by(|a, b| b.cmp(a));
        ids.iter().map(|id| self.entry(id)).collect()
    }

    pub fn save_transcript(&self, id: &str, text: &str) -> io::Result<()> {
        if self.audio(id).exists() {
            fs::write(self.transcript(id), text)?;
        }
        Ok(())
    }

    pub fn delete(&self, id: &str) {
        let _ = fs::remove_file(self.audio(id));
        let _ = fs::remove_file(self.transcript(id));
    }

    fn audio(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.flac"))
    }

    fn transcript(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.txt"))
    }
}

fn now() -> String {
    // SAFETY: localtime_r only writes the tm it is given.
    let tm = unsafe {
        let time = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&time, &mut tm).is_null() {
            return "recording".to_owned();
        }
        tm
    };
    format!(
        "{}-{:02}-{:02}_{:02}-{:02}-{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    )
}

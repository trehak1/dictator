use std::fs;
use std::io;
use std::path::PathBuf;

use gtk4::glib;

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
        let dir = glib::user_data_dir().join("dictator");
        fs::create_dir_all(&dir)?;
        Ok(Store { dir })
    }

    pub fn create(&self) -> Entry {
        let stamp = glib::DateTime::now_local()
            .and_then(|now| now.format("%Y-%m-%d_%H-%M-%S"))
            .map_or_else(|_| "recording".to_owned(), String::from);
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

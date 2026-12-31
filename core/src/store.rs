//! The document as one JSON file, replaced as a whole so a crash cannot leave half of it.
use crate::{Document, Lang, model::VERSION};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

pub struct Store {
    path: PathBuf,
}

/// Why bytes are not a usable document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unusable {
    /// Not a document of this app.
    Unreadable,
    /// From a newer app: it may hold what this one would drop on saving.
    Newer,
}

pub struct Loaded {
    pub document: Document,
    /// The stored file could not be used; it was kept under another name.
    pub recovered: bool,
}

impl Store {
    pub fn new(dir: &Path) -> Self {
        Store { path: dir.join("tasks.json") }
    }

    /// Reads the document, or makes the first one. An error means a file exists that could be
    /// neither read nor set aside, so saving would destroy it.
    pub fn load(&self, lang: Lang) -> io::Result<Loaded> {
        match fs::read(&self.path) {
            Ok(bytes) => {
                if let Ok(document) = parse(&bytes) {
                    return Ok(Loaded { document, recovered: false });
                }
                fs::rename(&self.path, self.free_copy_name())?;
                Ok(Loaded { document: Document::sample(lang), recovered: true })
            }
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Loaded { document: Document::sample(lang), recovered: false }),
            Err(e) => Err(e),
        }
    }

    fn free_copy_name(&self) -> PathBuf {
        let mut n = 1;
        loop {
            let p = self.path.with_file_name(format!("tasks.unreadable-{n}.json"));
            if !p.exists() {
                return p;
            }
            n += 1;
        }
    }

    pub fn save(&self, document: &Document) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        let mut file = File::create(&tmp)?;
        file.write_all(&to_json(document)?)?;
        file.sync_all()?;
        fs::rename(&tmp, &self.path)
    }
}

/// The stored form, which is also what Export writes.
pub fn to_json(document: &Document) -> io::Result<Vec<u8>> {
    Ok(serde_json::to_vec_pretty(document)?)
}

/// Reads the stored form, from the app's own file or an exported one.
pub fn parse(bytes: &[u8]) -> Result<Document, Unusable> {
    // The version is read by itself first: the rest of a newer file may have another shape.
    #[derive(serde::Deserialize)]
    struct Header {
        version: u32,
    }
    let header: Header = serde_json::from_slice(bytes).map_err(|_| Unusable::Unreadable)?;
    if header.version > VERSION {
        return Err(Unusable::Newer);
    }
    let mut document: Document = serde_json::from_slice(bytes).map_err(|_| Unusable::Unreadable)?;
    document.version = VERSION;
    document.repair_ids();
    Ok(document)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Item, Status};

    struct Dir(PathBuf);
    impl Dir {
        fn new(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("luminal-organizer-test-{}-{name}", std::process::id()));
            fs::create_dir_all(&p).unwrap();
            Dir(p)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            for f in fs::read_dir(&self.0).unwrap().flatten() {
                let _ = fs::remove_file(f.path());
            }
            let _ = fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn a_saved_document_comes_back_the_same() {
        let dir = Dir::new("roundtrip");
        let store = Store::new(&dir.0);
        let mut d = store.load(Lang::Ru).unwrap().document;
        let g = d.groups[2].id;
        d.add_task(g, Status::Ideas, "Рисовать 🎨").unwrap();
        let gone = d.add_task(g, Status::Active, "Gone").unwrap();
        d.set_when(gone, Some("2027-01-07T14:00".parse().unwrap()));
        d.settings.time_format = crate::TimeFormat::H12;
        d.remove(Item::Task(gone));
        store.save(&d).unwrap();
        assert_eq!(store.load(Lang::En).unwrap().document, d);
    }

    #[test]
    fn an_unreadable_or_newer_file_is_kept_aside() {
        for (name, text) in [("bad", "{ nope"), ("newer", r#"{"version":999,"next_id":1,"groups":[]}"#)] {
            let dir = Dir::new(name);
            let store = Store::new(&dir.0);
            fs::write(dir.0.join("tasks.json"), text).unwrap();
            assert!(store.load(Lang::En).unwrap().recovered);
            assert_eq!(fs::read_to_string(dir.0.join("tasks.unreadable-1.json")).unwrap(), text);
        }
    }

    #[test]
    fn an_export_is_read_back_and_other_files_are_refused() {
        let mut d = Document::sample(Lang::Ru);
        d.settings.language = Some(Lang::Ru);
        assert_eq!(parse(&to_json(&d).unwrap()), Ok(d));
        for text in ["", "{}", "[1]", "\u{0}PNG", r#"{"version":1}"#] {
            assert_eq!(parse(text.as_bytes()), Err(Unusable::Unreadable), "{text}");
        }
        assert_eq!(parse(br#"{"version":2,"boards":[]}"#), Err(Unusable::Newer));
    }

    #[test]
    fn a_file_from_when_statuses_could_be_folded_and_rows_dimmed_is_read() {
        let text = r#"{"version":1,"next_id":3,"groups":[{"id":1,"name":"A","open":true,"dimmed":true,"ideas":{"open":false,"dimmed":true,"tasks":[{"id":2,"title":"x","dimmed":true}]}}]}"#;
        let d = parse(text.as_bytes()).unwrap();
        assert!(d.groups[0].open);
        assert_eq!(d.task(2).unwrap().title, "x");
    }

    #[test]
    fn the_date_of_a_task_is_read_and_may_be_missing() {
        let text = r#"{"version":1,"next_id":4,"groups":[{"id":1,"name":"A","ideas":{"tasks":[{"id":2,"title":"x"},{"id":3,"title":"y","when":"2027-01-07T14:00"}]}}],"settings":{"theme":"Dark","language":"En"}}"#;
        let d = parse(text.as_bytes()).unwrap();
        assert_eq!(d.task(2).unwrap().when, None);
        assert_eq!(d.task(3).unwrap().when, "2027-01-07T14:00".parse().ok());
        assert_eq!(d.settings.time_format, crate::TimeFormat::H24);
    }

    #[test]
    fn ids_stay_unique_when_the_file_has_a_low_counter() {
        let text = r#"{"version":1,"next_id":1,"groups":[{"id":4,"name":"A","ideas":{"tasks":[{"id":9,"title":"x"}]}}]}"#;
        let mut d = parse(text.as_bytes()).unwrap();
        // Written before there was a history.
        assert!(d.history.is_empty());
        assert!(d.add_task(4, Status::Ideas, "y").unwrap() > 9);
        let text = r#"{"version":1,"next_id":1,"groups":[],"history":[{"task":{"id":7,"title":"x"},"group":12,"group_name":"A","status":"Ideas"}]}"#;
        assert!(parse(text.as_bytes()).unwrap().add_group("B") > 12);
    }
}

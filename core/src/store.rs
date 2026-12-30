//! The document as one JSON file, replaced as a whole so a crash cannot leave half of it.
use crate::{Document, Lang, model::VERSION};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

pub struct Store {
    path: PathBuf,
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
                if let Some(document) = parse(&bytes) {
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
        file.write_all(&serde_json::to_vec_pretty(document)?)?;
        file.sync_all()?;
        fs::rename(&tmp, &self.path)
    }
}

fn parse(bytes: &[u8]) -> Option<Document> {
    let mut document: Document = serde_json::from_slice(bytes).ok()?;
    // A newer app's file may hold what this one would drop on saving.
    if document.version > VERSION {
        return None;
    }
    document.version = VERSION;
    document.repair_ids();
    Some(document)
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
        let t = d.add_task(g, Status::Ideas, "Рисовать 🎨").unwrap();
        d.toggle_dimmed(Item::Task(t));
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
    fn ids_stay_unique_when_the_file_has_a_low_counter() {
        let text = r#"{"version":1,"next_id":1,"groups":[{"id":4,"name":"A","ideas":{"tasks":[{"id":9,"title":"x"}]}}]}"#;
        let mut d = parse(text.as_bytes()).unwrap();
        assert!(d.add_task(4, Status::Ideas, "y").unwrap() > 9);
    }
}

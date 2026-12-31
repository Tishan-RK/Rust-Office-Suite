use serde::{Deserialize, Serialize};
use std::{fs, io, path::{Path, PathBuf}};

pub const LIMIT: usize = 99;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Module { Documents, Presentations, Spreadsheets, Pdf }
impl Module {
    pub const ALL: [Self; 4] = [Self::Documents, Self::Presentations, Self::Spreadsheets, Self::Pdf];
    pub fn title(self) -> &'static str { match self { Self::Documents => "Documents", Self::Presentations => "Presentations", Self::Spreadsheets => "Spreadsheets", Self::Pdf => "PDF" } }
    pub fn from_path(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "docx" | "doc" | "odt" | "rtf" | "txt" | "rosx" => Some(Self::Documents),
            "pptx" | "potx" | "ppsx" | "ppt" | "odp" => Some(Self::Presentations),
            "xlsx" | "xlsm" | "xltx" | "xltm" | "xls" | "ods" | "csv" | "tsv" => Some(Self::Spreadsheets),
            "pdf" => Some(Self::Pdf),
            _ => None,
        }
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct History { pub files: Vec<PathBuf> }
fn key(p: &Path) -> String { p.to_string_lossy().replace('/', "\\").to_lowercase() }
impl History {
    pub fn normalize(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.files.retain(|p| Module::from_path(p).is_some() && seen.insert(key(p)));
        self.files.truncate(LIMIT);
    }
    pub fn record(&mut self, path: PathBuf) -> bool {
        if Module::from_path(&path).is_none() { return false; }
        self.files.retain(|p| key(p) != key(&path));
        self.files.insert(0, path);
        self.files.truncate(LIMIT);
        true
    }
    pub fn load(path: &Path) -> io::Result<Self> {
        let mut h: Self = match fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::other)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        h.normalize(); Ok(h)
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
        let temp = path.with_extension("json.tmp");
        fs::write(&temp, serde_json::to_vec_pretty(self).map_err(io::Error::other)?)?;
        fs::rename(temp, path)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn cap_and_order() {
        let mut h = History::default();
        for n in 0..120 { assert!(h.record(format!("{n}.docx").into())); }
        assert_eq!(h.files.len(), 99);
        assert_eq!(h.files[0], PathBuf::from("119.docx"));
        assert_eq!(h.files[98], PathBuf::from("21.docx"));
    }
    #[test] fn dedup_and_move() {
        let mut h = History::default();
        h.record("C:/a.xlsx".into()); h.record("C:/b.pptx".into()); h.record("c:\\A.XLSX".into());
        assert_eq!(h.files.len(), 2); assert_eq!(h.files[0], PathBuf::from("c:\\A.XLSX"));
    }
    #[test] fn unsupported() { assert!(!History::default().record("evil.exe".into())); }
    #[test] fn persistence_and_replace() {
        let d = std::env::temp_dir().join(format!("office-suite-test-{}", std::process::id()));
        let p = d.join("recent.json");
        let mut h = History::default(); h.record("a.docx".into()); h.save(&p).unwrap();
        h.record("b.xlsx".into()); h.save(&p).unwrap();
        assert_eq!(History::load(&p).unwrap().files, h.files);
        fs::remove_file(&p).unwrap(); fs::remove_dir(&d).unwrap();
    }
    #[test] fn malformed_data_is_error() {
        let p = std::env::temp_dir().join(format!("office-bad-{}.json", std::process::id()));
        fs::write(&p, b"not json").unwrap();
        assert!(History::load(&p).is_err()); assert_eq!(fs::read(&p).unwrap(), b"not json");
        fs::remove_file(p).unwrap();
    }
    #[test] fn normalize_loaded_history() {
        let mut h = History { files: vec!["A.DOCX".into(), "a.docx".into(), "x.exe".into(), "b.csv".into()] };
        h.normalize(); assert_eq!(h.files.len(), 2);
    }
}



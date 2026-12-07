//! Minimal in-memory Typst world: one main source, a set of virtual files
//! (e.g. the one-line diagram SVG) and the fonts embedded in `typst-assets`.

use std::collections::HashMap;
use std::sync::OnceLock;

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};

struct Shared {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}

fn shared() -> &'static Shared {
    static SHARED: OnceLock<Shared> = OnceLock::new();
    SHARED.get_or_init(|| {
        let fonts: Vec<Font> = typst_assets::fonts()
            .flat_map(|data| Font::iter(Bytes::new(data)))
            .collect();
        let book = FontBook::from_fonts(&fonts);
        Shared {
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(book),
            fonts,
        }
    })
}

fn file_id(path: &str) -> FileId {
    let vpath = VirtualPath::new(path).expect("valid virtual path");
    RootedPath::new(VirtualRoot::Project, vpath).intern()
}

/// An in-memory world for compiling a single report document.
pub struct ReportWorld {
    main: FileId,
    source: Source,
    files: HashMap<FileId, Bytes>,
    today: Option<(i32, u8, u8)>,
}

impl ReportWorld {
    /// `main` is the Typst markup; `files` are extra virtual files addressed
    /// by path (e.g. `"oneline.svg"`); `today` is (year, month, day).
    pub fn new(main: String, files: Vec<(String, Vec<u8>)>, today: Option<(i32, u8, u8)>) -> Self {
        let id = file_id("/main.typ");
        let files = files
            .into_iter()
            .map(|(p, data)| (file_id(&format!("/{}", p.trim_start_matches('/'))), Bytes::new(data)))
            .collect();
        Self { main: id, source: Source::new(id, main), files, today }
    }
}

impl World for ReportWorld {
    fn library(&self) -> &LazyHash<Library> {
        &shared().library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &shared().book
    }
    fn main(&self) -> FileId {
        self.main
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main {
            Ok(self.source.clone())
        } else {
            Err(FileError::NotSource)
        }
    }
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.files
            .get(&id)
            .cloned()
            .ok_or_else(|| FileError::Other(Some("file not found in report bundle".into())))
    }
    fn font(&self, index: usize) -> Option<Font> {
        shared().fonts.get(index).cloned()
    }
    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        let (y, m, d) = self.today?;
        Datetime::from_ymd(y, m, d)
    }
}

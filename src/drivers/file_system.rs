use alloc::{
    collections::btree_map::BTreeMap,
    string::{String, ToString},
    sync::Arc,
    vec::Vec,
};
use ratatui::widgets::List;

use crate::system::null_lock::NullLock;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct FileName(Arc<String>);

#[derive(Clone)]
pub struct FileContents(Arc<String>);

impl FileName {
    pub fn new(name: &str) -> Self {
        Self(Arc::new(name.to_string()))
    }

    pub fn get(&self) -> &str {
        self.0.as_str()
    }
}

impl FileContents {
    pub fn new(contents: &str) -> Self {
        Self(Arc::new(contents.to_string()))
    }

    pub fn get(&self) -> &str {
        &self.0
    }
}

/// Stores files in order of their name.
static FILE_SYSTEM: NullLock<BTreeMap<FileName, FileContents>> = NullLock::new(BTreeMap::new());

/// Check if a file exists given its full path.
pub fn exists(name: &FileName) -> bool {
    FILE_SYSTEM.lock().contains_key(name)
}

/// Read a file given its full path.
pub fn read(name: &FileName) -> Option<FileContents> {
    FILE_SYSTEM.lock().get(name).cloned()
}

/// Get the nth file's name.
pub fn nth(n: usize) -> Option<FileName> {
    FILE_SYSTEM.lock().keys().nth(n).cloned()
}

/// Create a file or overwrite an existing one given its full path.
pub fn write(name: FileName, contents: FileContents) {
    FILE_SYSTEM.lock().insert(name, contents);
}

/// Delete a file if it exists given its full path.
pub fn delete(name: &FileName) {
    FILE_SYSTEM.lock().remove(name);
}

/// Returns a vector of available file names.
pub fn ls() -> Vec<String> {
    FILE_SYSTEM
        .lock()
        .keys()
        .map(FileName::get)
        .map(str::to_string)
        .collect()
}

/// Returns a list of available file names.
pub fn list<'a>() -> List<'a> {
    FILE_SYSTEM
        .lock()
        .keys()
        .map(FileName::get)
        .map(str::to_string)
        .collect()
}

/// Rename a file if it exists.
pub fn rename(from: FileName, to: FileName) {
    let mut fs = FILE_SYSTEM.lock();
    fs.remove(&from).and_then(|file| fs.insert(to, file));
}

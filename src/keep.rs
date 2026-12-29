//! Small things a game remembers from one day to the next, such as the best score.
//!
//! On a web page they are in the browser's storage for that site, otherwise in a file of the user's own. Where neither can
//! be had (a private window, a full disk) nothing is kept, and a game runs on without.

/// What was saved under this name, if anything.
pub fn load(name: &str) -> Option<String> {
    place::load(name)
}
/// Save something under a name made of letters, digits and dashes.
pub fn save(name: &str, what: &str) {
    place::save(name, what);
}

#[cfg(target_arch = "wasm32")]
mod place {
    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }
    pub fn load(name: &str) -> Option<String> {
        storage()?.get_item(name).ok()?
    }
    pub fn save(name: &str, what: &str) {
        if let Some(s) = storage() {
            let _ = s.set_item(name, what);
        }
    }
}
#[cfg(not(target_arch = "wasm32"))]
mod place {
    use std::path::PathBuf;
    fn file(name: &str) -> Option<PathBuf> {
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return None;
        }
        let var = |k| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        let home = if cfg!(windows) {
            var("LOCALAPPDATA")
        } else if cfg!(target_os = "macos") {
            var("HOME").map(|h| h.join("Library/Application Support"))
        } else {
            var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share")))
        };
        Some(home?.join("claymation").join(format!("{name}.txt")))
    }
    pub fn load(name: &str) -> Option<String> {
        std::fs::read_to_string(file(name)?).ok()
    }
    pub fn save(name: &str, what: &str) {
        if let Some(f) = file(name) {
            let _ = std::fs::create_dir_all(f.parent().expect("a file is in a folder"));
            let _ = std::fs::write(f, what);
        }
    }
}

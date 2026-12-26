//! What the player built, kept in small text files between launches.

use std::{fs, path::PathBuf, sync::Mutex};

struct Saves {
    /// Without one, builds last until the app closes.
    directory: Option<PathBuf>,
    /// Each by its name.
    texts: Vec<(String, String)>,
}

static SAVES: Mutex<Saves> = Mutex::new(Saves {
    directory: None,
    texts: Vec::new(),
});

/// Keeps builds in `directory` from now on.
pub fn open(directory: PathBuf) {
    if let Err(error) = fs::create_dir_all(&directory) {
        log::warn!("builds will not be kept: {error}");
        return;
    }
    if let Ok(mut saves) = SAVES.lock() {
        saves.directory = Some(directory);
    }
}

pub fn load(name: &str) -> Option<String> {
    let saves = SAVES.lock().ok()?;
    if let Some((_, text)) = saves.texts.iter().find(|(known, _)| known == name) {
        return Some(text.clone());
    }
    fs::read_to_string(saves.directory.as_ref()?.join(name)).ok()
}

pub fn keep(name: &str, text: String) {
    let Ok(mut saves) = SAVES.lock() else { return };
    if let Some(directory) = &saves.directory
        && let Err(error) = fs::write(directory.join(name), &text)
    {
        log::warn!("the build was not saved: {error}");
    }
    saves.texts.retain(|(known, _)| known != name);
    saves.texts.push((name.into(), text));
}

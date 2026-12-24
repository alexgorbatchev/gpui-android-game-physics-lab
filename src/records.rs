//! The best result of every level, kept in a small text file.

use std::{fs, path::PathBuf};

use crate::{games, scene::Scene};

#[derive(Default)]
pub struct Records {
    /// Without one, they last until the app closes.
    file: Option<PathBuf>,
    best: Vec<(Scene, usize, u32)>,
}

impl Records {
    /// Reads what an earlier run left in `file`, a line for each level: the game, the level's
    /// number from 0 and the score.
    pub fn open(file: PathBuf) -> Self {
        let text = fs::read_to_string(&file).unwrap_or_default();
        let best = text.lines().filter_map(|line| {
            let mut words = line.split_whitespace();
            let game = words.next()?;
            let game = Scene::ALL
                .into_iter()
                .find(|scene| scene.game() && scene.name() == game)?;
            Some((
                game,
                words.next()?.parse().ok()?,
                words.next()?.parse().ok()?,
            ))
        });
        Self {
            best: best.collect(),
            file: Some(file),
        }
    }

    pub fn best(&self, game: Scene, level: usize) -> Option<u32> {
        let mut all = self.best.iter();
        all.find(|(scene, at, _)| (*scene, *at) == (game, level))
            .map(|(.., score)| *score)
    }

    /// Keeps `score` if it is the best yet, and says whether it beat an older one or is the
    /// first.
    pub fn enter(&mut self, game: Scene, level: usize, score: u32) -> bool {
        match self.best(game, level) {
            Some(old) if !games::beats(game, score, old) => return false,
            Some(_) => self
                .best
                .retain(|(scene, at, _)| (*scene, *at) != (game, level)),
            None => {}
        }
        self.best.push((game, level, score));
        if let Some(file) = &self.file {
            let lines = self.best.iter();
            let text: String = lines
                .map(|(scene, level, score)| format!("{} {level} {score}\n", scene.name()))
                .collect();
            if let Err(error) = fs::write(file, text) {
                log::warn!("the record was not saved: {error}");
            }
        }
        true
    }
}

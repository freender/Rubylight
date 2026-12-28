//! The last played game on the Apple TV's Top Shelf, above Nightjar on the Home Screen, while the
//! player lets games show outside the app (`nightjar_policy::games_outside`).
//!
//! The app leaves the game in a folder it shares with its extension
//! (`packaging/tvos/NightjarTopShelf.swift`), which tvOS asks for it also while the app is closed.
//! Selecting it hands over the link to the game's page. Neither link nor name is ever logged.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use nightjar_core::console::pictures::ChosenPictures;
use nightjar_desktop_ui::hosts_model::{Art, Host};
use nightjar_policy::console::pictures::OWN_TILE;
use nightjar_policy::games_outside::allowed;

use crate::config::{Favourite, OpenGame, Recent, Store};
use crate::{console, ios_bridge, pictures, play_link};

/// How often the launcher looks for a change. The start of a stream does not wait for it.
const LOOK_EVERY: Duration = Duration::from_secs(2);

/// What the shelf holds, as far as this run told it.
#[derive(Default)]
pub struct TopShelf {
    /// The hash of the game, or none for an empty shelf.
    told: Option<Option<u64>>,
    looked: Option<Instant>,
    /// Counts what was told, so that a cover that took long to make does not follow a later game.
    turn: Arc<Mutex<u64>>,
}

impl TopShelf {
    fn look(&mut self, now: Instant) -> bool {
        let due = self.looked.is_none_or(|at| now - at >= LOOK_EVERY);
        if due {
            self.looked = Some(now);
        }
        due
    }

    /// Whether the shelf is to be told `game`, which it does not hold yet.
    fn tell(&mut self, game: Option<u64>) -> bool {
        self.told.replace(game) != Some(game)
    }

    fn clear(&mut self) {
        if self.tell(None) {
            let mut turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
            *turn += 1;
            ios_bridge::clear_top_shelf();
        }
    }

    fn show(&mut self, game: Game) {
        let mut hasher = DefaultHasher::new();
        game.hash(&mut hasher);
        if !self.tell(Some(hasher.finish())) {
            return;
        }
        let turn = Arc::clone(&self.turn);
        let mine = {
            let mut turn = turn.lock().unwrap_or_else(PoisonError::into_inner);
            *turn += 1;
            *turn
        };
        // The cover is read and sized off the main thread: a stream may be starting on it.
        let made = std::thread::Builder::new()
            .name("top-shelf".into())
            .spawn(move || {
                let Some((json, image, picture)) = game.entry() else {
                    return;
                };
                let turn = turn.lock().unwrap_or_else(PoisonError::into_inner);
                if *turn == mine && !ios_bridge::show_on_top_shelf(&json, &image, &picture) {
                    eprintln!("nightjar: the Top Shelf's folder cannot be written");
                }
            });
        if let Err(e) = made {
            eprintln!("nightjar: the Top Shelf was not told the game: {e}");
            self.told = None;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Game {
    title: String,
    link: String,
    /// The file of its cover, none for Nightjar's own tile.
    cover: Option<PathBuf>,
    /// Whether the launcher has the cover: one that arrives is a change.
    arrived: bool,
}

impl Game {
    fn of(host: &Host, game: &console::Recently, store: &Store) -> Option<Self> {
        let app = game.app_id as i32;
        let open = OpenGame {
            host: game.host_uid.clone(),
            install_id: game.install_id.clone(),
            app_id: game.app_id,
            title: game.title.clone(),
        };
        let cover = match host.chosen_art(app) {
            Some(OWN_TILE) => None,
            Some(chosen) => Some(ChosenPictures::open(store.dir()).path(chosen)),
            None => Some(store.art_path(&game.host_uid, app, host.cover_version(app))),
        };
        Some(Self {
            link: play_link::link_to(&host.apps, &open)?,
            title: open.title,
            cover,
            arrived: matches!(host.art.get(&app), Some(Art::Ready(_) | Art::Dropped)),
        })
    }

    /// What the extension reads: the game as JSON, and the name and bytes of its picture. Another
    /// picture has another name, or tvOS would go on showing the one it knows.
    fn entry(&self) -> Option<(String, String, Vec<u8>)> {
        let cover = self
            .cover
            .as_ref()
            .and_then(|file| std::fs::read(file).ok());
        let picture = cover
            .and_then(|file| pictures::poster(&file))
            .or_else(|| tile(&self.title))?;
        let mut hasher = DefaultHasher::new();
        picture.hash(&mut hasher);
        let image = format!("{:016x}.jpg", hasher.finish());
        let json = serde_json::json!({ "title": self.title, "link": self.link, "image": image });
        Some((json.to_string(), image, picture))
    }
}

/// Nightjar's own tile for a game without a cover. tvOS writes the name under it.
fn tile(title: &str) -> Option<Vec<u8>> {
    let (top, bottom) = nightjar_desktop_ui::ui::tile_ends(title);
    let (width, height) = pictures::POSTER;
    let tile = image::RgbImage::from_fn(width, height, |_, y| {
        let [r, g, b, _] = top
            .lerp_to_gamma(bottom, y as f32 / height as f32)
            .to_array();
        image::Rgb([r, g, b])
    });
    let mut out = Cursor::new(Vec::new());
    tile.write_to(&mut out, image::ImageFormat::Jpeg).ok()?;
    Some(out.into_inner())
}

/// The game played last, `Some(None)` when there is none to show. None while that is not known: a
/// PC with a game played later has no list here yet, as after tvOS cleared the app's caches.
fn last_played(
    hosts: &[Host],
    recents: &[Recent],
    hidden: &[Favourite],
    store: &Store,
) -> Option<Option<Game>> {
    let sources: Vec<_> = hosts.iter().map(console::Source::of).collect();
    let shown = console::recently_shown(&sources, recents, &[], hidden, 1).pop();
    let unread = recents
        .iter()
        .take_while(|recent| shown.as_ref().is_none_or(|game| recent.at > game.at))
        .any(|recent| {
            hosts.iter().any(|host| {
                host.record.unique_id == recent.host && host.paired() && host.library().is_none()
            })
        });
    if unread {
        return None;
    }
    Some(shown.and_then(|game| {
        let host = hosts.iter().find(|host| host.id == game.host)?;
        Game::of(host, &game, store)
    }))
}

impl crate::App {
    /// Keeps the shelf in step with the games, the switch and the PIN lock.
    pub(crate) fn top_shelf_step(&mut self) {
        if ios_bridge::has_top_shelf()
            && (!self.top_shelf_allowed() || self.top_shelf.look(Instant::now()))
        {
            self.tell_top_shelf();
        }
    }

    /// The same at once, for a stream that starts: the launcher does not run beside it, and the
    /// player may leave it for the Home Screen.
    pub(crate) fn tell_top_shelf(&mut self) {
        if !ios_bridge::has_top_shelf() {
            return;
        }
        if !self.top_shelf_allowed() {
            self.top_shelf.clear();
            return;
        }
        let hosts = self.hosts.ui_view();
        let (recents, hidden) = (&self.launcher.recents, &self.launcher.hidden_games);
        match last_played(&hosts.list, recents, hidden, &self.store) {
            None => {}
            Some(None) => self.top_shelf.clear(),
            Some(Some(game)) => self.top_shelf.show(game),
        }
    }

    fn top_shelf_allowed(&self) -> bool {
        let pin_lock = self.launcher.pin.as_ref().is_some_and(|pin| pin.lock_on());
        allowed(self.launcher.settings.games_outside, pin_lock)
    }
}

#[cfg(test)]
mod tests;

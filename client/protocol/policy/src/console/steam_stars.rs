//! Steam's own favourites beside the ones starred here. A PC sends them as a collection, by name. They are
//! only read: the list kept on this device never takes them in, and Steam never hears of a change.

use super::merge::Source;
use super::projections::{favourite_of, is_starred};
use super::{Favourite, toggle_favourite};
use crate::http::native_api::library::Game;
use std::borrow::Cow;

/// The collection Steam keeps its favourites in.
pub const FAVOURITES: &str = "Favorites";

/// Whether the PC says `game` is in Steam's favourites.
pub fn in_steam(source: &Source<'_>, game: &Game) -> bool {
    source
        .collections
        .and_then(|games| games.get(&game.install_id))
        .unwrap_or(&game.collections)
        .iter()
        .any(|name| name.trim().eq_ignore_ascii_case(FAVOURITES))
}

/// The `stars` of this device, then Steam's by title, without those in `off`.
pub fn with_steam<'a>(
    sources: &[Source<'_>],
    stars: &'a [Favourite],
    off: &[Favourite],
) -> Cow<'a, [Favourite]> {
    let mut steam: Vec<Favourite> = Vec::new();
    for source in sources.iter().filter(|source| source.paired) {
        let games = source.library.iter().flat_map(|library| &library.games);
        let games = games.filter(|game| {
            in_steam(source, game)
                && !is_starred(source, game, stars)
                && !is_starred(source, game, off)
        });
        steam.extend(games.filter_map(|game| favourite_of(source, game)));
    }
    if steam.is_empty() {
        return Cow::Borrowed(stars);
    }
    steam.sort_by_cached_key(|star| star.title.to_lowercase());
    Cow::Owned(stars.iter().cloned().chain(steam).collect())
}

/// Stars `entry` or takes its star. One of Steam's goes in `off` for that, and out of it to come back.
pub fn toggle(
    stars: &mut Vec<Favourite>,
    off: &mut Vec<Favourite>,
    entry: Favourite,
    in_steam: bool,
) {
    let is = |other: &Favourite| other.same_game(&entry);
    if in_steam {
        let starred = stars.iter().any(is) || !off.iter().any(is);
        stars.retain(|star| !is(star));
        off.retain(|star| !is(star));
        if starred {
            off.insert(0, entry);
        }
    } else {
        toggle_favourite(stars, entry);
    }
}

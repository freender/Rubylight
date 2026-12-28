use nightjar_policy::console::{ClassicApp, ClassicApps, classic_library};

use super::*;
use crate::config::HostRecord;

fn pc(id: &str, games: Option<&[i32]>) -> crate::hosts::Hosts {
    let record = HostRecord {
        unique_id: id.into(),
        server_certificate: Some("paired".into()),
        ..Default::default()
    };
    let mut hosts = crate::hosts::Hosts::without_discovery(vec![record], Arc::new(|| {}));
    hosts.list[0].classic = games.map(|games| {
        let apps = games.iter().map(|&id| ClassicApp {
            id,
            name: format!("Game {id}"),
            uuid: String::new(),
            art_version: "v1".into(),
        });
        let apps = ClassicApps {
            apps: apps.collect(),
            ..Default::default()
        };
        Arc::new(classic_library(&apps, None))
    });
    hosts
}

fn played(host: &str, app: u32, at: u64) -> Recent {
    Recent {
        host: host.into(),
        install_id: String::new(),
        app_id: app,
        title: format!("Game {app}"),
        at,
    }
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("nightjar-shelf-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn store(&self) -> Store {
        Store::at(self.0.clone()).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_last_played_games_that_are_not_hidden_show() {
    let folder = Folder::new("hidden");
    let hosts = pc("pc", Some(&[1, 2, 3, 4, 5, 6])).ui_view();
    let recents: Vec<_> = (1..=6)
        .map(|app| played("pc", app, 100 - u64::from(app)))
        .collect();
    let shown = |hidden: &[Favourite]| -> Vec<String> {
        last_played(&hosts.list, &recents, hidden, &folder.store())
            .expect("known")
            .into_iter()
            .map(|game| game.title)
            .collect()
    };
    let games =
        |apps: &[u32]| -> Vec<String> { apps.iter().map(|app| format!("Game {app}")).collect() };
    let hide = |app_id: u32| Favourite {
        host: "pc".into(),
        install_id: String::new(),
        app_id,
        title: format!("Game {app_id}"),
    };
    assert_eq!(shown(&[]), games(&[1, 2, 3, 4, 5]));
    assert_eq!(shown(&[hide(1)]), games(&[2, 3, 4, 5, 6]));
    let all: Vec<_> = (1..=6).map(hide).collect();
    assert_eq!(shown(&all[..4]), games(&[5, 6]));
    assert!(shown(&all).is_empty());
}

#[test]
fn a_pc_without_its_list_leaves_the_shelf_as_it_is() {
    let folder = Folder::new("unread");
    let mut hosts = pc("read", Some(&[9])).ui_view().list;
    hosts.extend(pc("unread", None).ui_view().list);
    hosts[1].id = hosts[0].id + 1;
    let known = |recents: &[Recent]| {
        last_played(&hosts, recents, &[], &folder.store())
            .map(|games| games.into_iter().map(|game| game.title).collect::<Vec<_>>())
    };
    let later = [played("unread", 7, 20), played("read", 9, 10)];
    assert_eq!(known(&later), None);
    let earlier = [played("read", 9, 20), played("unread", 7, 10)];
    assert_eq!(known(&earlier), Some(vec!["Game 9".to_owned()]));
    let removed = [played("gone", 7, 20)];
    assert_eq!(known(&removed), Some(Vec::new()), "its PC was removed");
}

#[test]
fn a_cover_becomes_a_poster_and_a_game_without_one_gets_its_tile() {
    let folder = Folder::new("cover");
    let store = folder.store();
    let hosts = pc("pc", Some(&[7])).ui_view();
    let game = last_played(&hosts.list, &[played("pc", 7, 1)], &[], &store)
        .and_then(|mut games| games.pop())
        .expect("a game");
    let (said, tile_name, tile) = game.entry().expect("a tile");
    assert_eq!(said["title"], "Game 7");
    assert_eq!(said["image"], tile_name.as_str());
    let link = said["link"].as_str().unwrap();
    assert!(rubylight_protocol::play_uri::PlayUri::is_link(link));

    let file = store.art_path("pc", 7, "v1");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    image::RgbImage::from_pixel(900, 900, image::Rgb([200, 30, 30]))
        .save_with_format(&file, image::ImageFormat::Png)
        .unwrap();
    let (_, cover_name, cover) = game.entry().expect("a cover");
    assert_ne!(cover_name, tile_name);
    for picture in [tile, cover] {
        let picture = image::load_from_memory(&picture).unwrap();
        assert_eq!((picture.width(), picture.height()), pictures::POSTER);
    }
}

#[test]
fn the_shelf_is_told_only_what_it_does_not_hold() {
    let mut shelf = TopShelf::default();
    // Also an empty one at a start: an earlier run may have left a game.
    assert!(shelf.tell(None));
    assert!(!shelf.tell(None));
    assert!(shelf.tell(Some(1)));
    assert!(!shelf.tell(Some(1)));
    assert!(shelf.tell(Some(2)));
    assert!(shelf.tell(None));
    let now = Instant::now();
    assert!(shelf.look(now));
    assert!(!shelf.look(now + Duration::from_millis(16)));
    assert!(shelf.look(now + LOOK_EVERY));
}

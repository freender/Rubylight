//! Showcase for a finger, a mouse and a keyboard, in windows of every form.

use super::*;
use crate::config::HomeLayout;

/// The windows it has to fit: a phone upright and sideways, and a Mac's.
const WINDOWS: [(&str, Vec2, bool); 6] = [
    ("phone", vec2(402.0, 874.0), true),
    ("phone-small", vec2(375.0, 667.0), true),
    ("phone-sideways", vec2(874.0, 402.0), true),
    ("mac", vec2(1280.0, 800.0), false),
    ("mac-small", vec2(720.0, 600.0), false),
    ("mac-large", vec2(1920.0, 1080.0), false),
];

fn showcase(size: Vec2, phone: bool) -> Frames {
    let mut f = demo_frames(size);
    f.l.ios = phone;
    f.l.settings.home_layout = HomeLayout::Showcase;
    if phone {
        let upright = size.y > size.x;
        let safe = if upright {
            safe_area::SafeAreaInsets {
                top: 59.0,
                bottom: 34.0,
                ..Default::default()
            }
        } else {
            safe_area::SafeAreaInsets {
                bottom: 21.0,
                left: 59.0,
                right: 59.0,
                ..Default::default()
            }
        };
        let mobile = safe_area::MobileContext {
            form: safe_area::classify_form_factor(true, false, size.x, size.y),
            touch_device: true,
            finger: true,
            safe,
            ..Default::default()
        };
        safe_area::set_mobile_context(&f.ctx, mobile);
        let touch = |phase| egui::Event::Touch {
            device_id: egui::TouchDeviceId(0),
            id: egui::TouchId(0),
            phase,
            pos: Pos2::ZERO,
            force: None,
        };
        f.frame(vec![
            touch(egui::TouchPhase::Start),
            touch(egui::TouchPhase::End),
        ]);
    }
    rest(&mut f);
    f
}

fn rest(f: &mut Frames) {
    (0..16).for_each(|_| drop(f.settle()));
}

fn shoot(f: &mut Frames, name: &str) {
    if let Some(dir) = std::env::var_os("NIGHTJAR_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&dir).expect("the folder for the screenshots");
        f.shoot(&dir, name);
    }
}

fn rect(f: &Frames, id: &str) -> Rect {
    f.ctx
        .read_response(Id::unique(id))
        .unwrap_or_else(|| panic!("no {id}"))
        .rect
}

fn wheel(f: &mut Frames, by: f32) {
    let at = f.size.to_pos2() / 2.0;
    f.frame(vec![
        egui::Event::PointerMoved(at),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -by),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    rest(f);
}

/// Play, the buttons beside it and View are whole in the window, over what is fixed at its foot, and View
/// opens there.
#[test]
fn its_first_screen_fits_every_window() {
    for (name, size, phone) in WINDOWS {
        let mut f = showcase(size, phone);
        shoot(&mut f, &format!("showcase-{name}-home"));
        assert!(f.l.slides_row > 0.0, "{name}");
        let page = frame::page_rect(&f.ctx);
        for id in ["hero-play", "hero-star", "hero-options", "top-view"] {
            assert!(page.contains_rect(rect(&f, id)), "{name}: {id}");
        }
        let view = rect(&f, "top-view").center();
        f.click_at(view, egui::PointerButton::Primary);
        rest(&mut f);
        assert!(matches!(f.l.dialog, Dialog::HomeView), "{name}");
        assert!(!shows(&f, "Top Shelf"), "{name}");
        shoot(&mut f, &format!("showcase-{name}-view"));
    }
}

/// The mark of one of Steam's favourites stands where the star's button is for others, in every window.
#[test]
fn a_steam_favourite_has_its_mark_beside_play() {
    for (name, size, phone) in WINDOWS {
        let mut f = showcase(size, phone);
        let star = rect(&f, "hero-star");
        super::hero_stage_tests::steam_favourite(&mut f, 0);
        super::hero_stage_tests::steam_favourite(&mut f, 1);
        rest(&mut f);
        assert_eq!(rect(&f, "hero-steam-star"), star, "{name}");
        assert!(f.ctx.read_response(Id::unique("hero-star")).is_none());
        shoot(&mut f, &format!("steam-{name}"));
    }
}

/// A wheel or a finger goes on to the games and back to Play.
#[test]
fn it_scrolls_without_the_focus() {
    for (name, size, phone) in WINDOWS {
        let mut f = showcase(size, phone);
        let row = f.l.slides_row;
        wheel(&mut f, row);
        shoot(&mut f, &format!("showcase-{name}-row"));
        assert!(
            (f.l.page_scrolled - row).abs() < 1.0,
            "{name}: {} of {row}, play {:?}",
            f.l.page_scrolled,
            f.ctx
                .read_response(Id::unique("hero-play"))
                .map(|r| r.sense)
        );
        assert!(rect(&f, "hero-play").bottom() < 0.0, "{name}: it is gone");
        wheel(&mut f, size.y);
        shoot(&mut f, &format!("showcase-{name}-all"));
        assert!(shows(&f, "All games"), "{name}");
        wheel(&mut f, -3.0 * size.y);
        assert_eq!(f.l.page_scrolled, 0.0, "{name}");
        assert!(rect(&f, "hero-play").height() > 1.0, "{name}");
    }
}

/// A game's page has a way back that a pointer can press.
#[test]
fn a_games_page_leads_back() {
    for (name, size, phone) in WINDOWS {
        let mut f = showcase(size, phone);
        let hero = f.l.hero.clone().expect("a game");
        f.l.open(Screen::Game {
            host: hero.host,
            app: hero.app,
        });
        rest(&mut f);
        shoot(&mut f, &format!("showcase-{name}-game"));
        assert!(
            frame::page_rect(&f.ctx).contains_rect(rect(&f, "hero-play")),
            "{name}"
        );
        wheel(&mut f, size.y);
        shoot(&mut f, &format!("showcase-{name}-game-more"));
        wheel(&mut f, -3.0 * size.y);
        let back = rect(&f, "back").center();
        f.click_at(back, egui::PointerButton::Primary);
        rest(&mut f);
        assert_eq!(f.l.screen, Screen::Home, "{name}");
    }
}

/// Whether a press starts a game, holds it until its PC's list is here, or asks about the one that runs.
fn starts(f: &Frames, commands: &[Command]) -> bool {
    commands.iter().any(|c| matches!(c, Command::Launch { .. }))
        || f.l.pending_play.is_some()
        || matches!(f.l.dialog, Dialog::ConfirmQuit { .. })
}

/// With keys the game in focus is on top, a press goes on to its Play, and Down goes back to the card.
#[test]
fn a_key_goes_from_a_game_to_its_play_and_back() {
    let mut f = showcase(vec2(1280.0, 800.0), false);
    f.l.input_source = crate::input_source::InputSource::Keyboard;
    let go = |f: &mut Frames, key: Key| {
        f.press(key);
        rest(f);
        f.l.focused_key.clone().unwrap_or_default()
    };
    // It starts on the games, which Right goes through at once.
    f.ctx.memory_mut(|m| m.stop_text_input());
    (f.l.focused_key, f.l.restore_key, f.l.focus_screen) = (None, None, true);
    rest(&mut f);
    let first = f.l.focused_key.clone().unwrap_or_default();
    assert!(first.starts_with("mine:"), "{first}");
    assert_eq!(f.l.page_scrolled, 0.0, "the row was there already");
    let second = go(&mut f, Key::ArrowRight);
    let on_top = f.l.hero.clone();
    assert_eq!(go(&mut f, Key::Enter), "hero-play");
    assert_eq!((f.l.screen, &f.l.hero), (Screen::Home, &on_top));
    assert_eq!(go(&mut f, Key::ArrowDown), second);
    let all = go(&mut f, Key::ArrowDown);
    assert!(all.starts_with("all:game:"), "{all}");
    // There Play comes on the cover, goes again with the focus or with Back, and starts with the next press.
    let deep = go(&mut f, Key::ArrowDown);
    let at = f.l.page_scrolled;
    assert_eq!(go(&mut f, Key::Enter), deep);
    assert!(f.l.cover_play.is_some());
    shoot(&mut f, "cover-play-keys");
    assert_eq!(go(&mut f, Key::Escape), deep);
    assert!(f.l.cover_play.is_none());
    go(&mut f, Key::Enter);
    go(&mut f, Key::ArrowRight);
    assert!(f.l.cover_play.is_none());
    assert_eq!(go(&mut f, Key::ArrowLeft), deep);
    let commands = f.press(Key::Enter);
    assert!(!starts(&f, &commands));
    rest(&mut f);
    let commands = f.press(Key::Enter);
    assert!(starts(&f, &commands));
    rest(&mut f);
    assert_eq!((f.l.screen, f.l.page_scrolled), (Screen::Home, at));
    f.l.pending_play = None;
    if !matches!(f.l.dialog, Dialog::None) {
        go(&mut f, Key::Escape);
    }
    f.l.cover_play = None;
    assert_eq!(go(&mut f, Key::ArrowUp), all);
    assert!(go(&mut f, Key::Escape).starts_with("mine:"));
    assert_eq!(go(&mut f, Key::Escape), first);
    assert_eq!(f.l.page_scrolled, 0.0);
    // Esc on Play comes back to the games too, and from the first one it asks to close.
    assert_eq!(go(&mut f, Key::ArrowUp), "hero-play");
    assert_eq!(go(&mut f, Key::Escape), first);
    assert_eq!(go(&mut f, Key::ArrowRight), second);
    assert_eq!(go(&mut f, Key::Escape), first);
    go(&mut f, Key::Escape);
    assert!(matches!(f.l.dialog, Dialog::ConfirmExit));
}

/// A start has a Cancel to press, and names no key of a remote.
#[test]
fn a_start_is_cancelled_with_a_press() {
    for (name, size, phone) in WINDOWS {
        let mut f = showcase(size, phone);
        let hero = f.l.hero.clone().expect("a game");
        f.connecting = Some(ConnectingView {
            app: hero.title.clone(),
            host: f.hosts.list[0].display_name().to_owned(),
            stage: "Starting the stream".into(),
            host_id: hero.host,
            app_id: hero.app as i32,
            notice: None,
            hint: None,
        });
        rest(&mut f);
        shoot(&mut f, &format!("showcase-{name}-start"));
        assert!(!shows(&f, "Back"), "{name}");
        let cancel = rect(&f, "launch-cancel");
        assert!(cancel.height() >= 44.0, "{name}: {cancel:?}");
        assert!(
            Rect::from_min_size(Pos2::ZERO, size).contains_rect(cancel),
            "{name}: {cancel:?}"
        );
        let commands = f.click_at(cancel.center(), egui::PointerButton::Primary);
        assert!(
            commands.iter().any(|c| matches!(c, Command::CancelConnect)),
            "{name}"
        );
    }
}

/// The names of games drawn whole under `y` and over what is fixed at the foot, from the top down.
fn names_under(f: &Frames, y: f32) -> Vec<Rect> {
    let games = &f.hosts.list[0].library().expect("a library").games;
    let room = y..=frame::page_rect(&f.ctx).bottom();
    let named = f.placed.iter().filter(|(text, at, _)| {
        games.iter().any(|game| game.title == *text)
            && room.contains(&at.top())
            && room.contains(&at.bottom())
    });
    named.map(|(_, at, _)| *at).collect()
}

/// The whole row stands in the window with Play over it. A touch on a game puts it on top, there and
/// in all games it brings Play onto its cover, which the next touch starts.
#[test]
fn a_pressed_game_goes_on_top() {
    for (name, size, phone) in &WINDOWS {
        for wide in [true, false] {
            let name = format!("{name}-{}", if wide { "wide" } else { "covers" });
            let mut f = showcase(*size, *phone);
            f.l.settings.home_wide_cards = wide;
            rest(&mut f);
            shoot(&mut f, &format!("pinned-{name}"));
            let page = frame::page_rect(&f.ctx);
            let was = f.l.hero.clone();
            let play = rect(&f, "hero-play");
            assert!(page.contains_rect(play), "{name}: {play:?}");
            // A cover's name is under it, a wide card's on it.
            let names = names_under(&f, play.bottom() + 40.0);
            assert!(names.len() >= 2, "{name}: {names:?}");

            f.click_at(
                names[1].left_center() + vec2(6.0, -30.0),
                egui::PointerButton::Primary,
            );
            rest(&mut f);
            shoot(&mut f, &format!("pinned-{name}-touched"));
            assert_eq!(f.l.screen, Screen::Home, "{name}");
            let on_top = f.l.hero.clone();
            assert!(on_top != was, "{name}");
            assert_eq!(f.l.page_scrolled, 0.0, "{name}");

            let row = f.l.slides_row;
            wheel(&mut f, row / 2.0);
            shoot(&mut f, &format!("pinned-{name}-half"));
            wheel(&mut f, row / 2.0 + size.y / 3.0);
            let names = names_under(&f, page.top() + 160.0);
            let at = names.last().expect("a game").left_center() + vec2(6.0, -30.0);
            let commands = f.click_at(at, egui::PointerButton::Primary);
            assert!(!starts(&f, &commands), "{name}");
            rest(&mut f);
            shoot(&mut f, &format!("pinned-{name}-cover"));
            assert_eq!(f.l.screen, Screen::Home, "{name}");
            assert!(f.l.hero != on_top, "{name}");
            let play = f.l.cover_play.as_ref().expect("Play on the cover");
            assert!(play.image.contains(at), "{name}");
            assert_eq!(
                f.ctx.read_response(Id::unique("cover-options")).is_some(),
                *phone
            );

            if *phone {
                let options = rect(&f, "cover-options").center();
                f.click_at(options, egui::PointerButton::Primary);
                rest(&mut f);
                assert!(matches!(f.l.dialog, Dialog::GameMenu { .. }), "{name}");
                f.press(Key::Escape);
                rest(&mut f);
                assert!(matches!(f.l.dialog, Dialog::None), "{name}");
            }
            let commands = f.click_at(at, egui::PointerButton::Primary);
            // One that is not on its PC goes to its page, which says so.
            let page = matches!(f.l.screen, Screen::Game { .. });
            assert!(starts(&f, &commands) || page, "{name}");
        }
    }
}

/// A finger on the art scrolls the page to the games.
#[test]
fn a_finger_scrolls_from_the_art() {
    let mut f = showcase(vec2(402.0, 874.0), true);
    let from = pos2(200.0, 250.0);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    f.frame(vec![egui::Event::PointerMoved(from), button(from, true)]);
    for up in [20.0, 60.0, 120.0] {
        f.frame(vec![egui::Event::PointerMoved(from - vec2(0.0, up))]);
    }
    assert!(f.l.page_scrolled > 60.0, "{}", f.l.page_scrolled);
    f.frame(vec![
        button(from - vec2(0.0, 120.0), false),
        egui::Event::PointerGone,
    ]);
}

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

/// A wheel or a finger goes on to the games, and Play takes no press once it is out of sight.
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
        let play = f.ctx.read_response(Id::unique("hero-play"));
        assert!(play.is_none_or(|play| !play.sense.senses_click()), "{name}");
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

/// The keys of a Mac go the same way as a TV's remote, with the bar there all the time.
#[test]
fn keys_go_through_its_screens_and_back() {
    let mut f = showcase(vec2(1280.0, 800.0), false);
    f.l.input_source = crate::input_source::InputSource::Keyboard;
    let mut go = |key: Key| {
        f.press(key);
        rest(&mut f);
        assert_eq!(f.l.bar_shown(&f.ctx), 1.0);
        (
            f.l.focused_key.clone().unwrap_or_default(),
            f.l.page_scrolled,
        )
    };
    let (mine, row) = go(Key::ArrowDown);
    assert!(mine.starts_with("mine:") && row > 0.0, "{mine}, {row}");
    go(Key::ArrowRight);
    let (all, at) = go(Key::ArrowDown);
    assert!(all.starts_with("all:game:") && at > row, "{all}, {at}");
    assert_eq!(go(Key::Escape).1, row);
    assert_eq!(go(Key::ArrowUp), ("hero-play".to_owned(), 0.0));
    assert_eq!(go(Key::ArrowUp).0, "top-Games");
    assert_eq!(go(Key::ArrowDown).0, "hero-play");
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

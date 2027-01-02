//! Showcase's Home on an upright phone: one swipe goes from the stage and its row to all games, and one back.
use super::walking::{at, focus, go, keys, rest};
use super::*;
use crate::config::{HomeGroup, Profile};
use crate::input_source::InputSource;
use crate::ui::safe_area::{Duo, SafeAreaInsets, mobile_context, set_mobile_context};
use nightjar_policy::viewport_scale::FormFactor;

const PHONES: [[f32; 2]; 4] = [[375., 812.], [402., 874.], [412., 915.], [440., 956.]];

fn phone(size: [f32; 2]) -> Frames {
    let mut f = keys("phone", size, "showcase", "en", false);
    touched(&f);
    f.l.favourites.clear();
    // egui scrolls under a finger once it has seen one.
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
    f.settle();
    rest(&mut f);
    assert_eq!(f.l.page_scrolled, 0.0);
    f
}

/// The launcher on an iPhone, last used with a finger.
fn touched(f: &Frames) {
    let mut context = mobile_context(&f.ctx);
    (context.touch_device, context.finger) = (true, true);
    context.form = FormFactor::Phone;
    set_mobile_context(&f.ctx, context);
}

fn finger(pos: Pos2, pressed: bool) -> Vec<egui::Event> {
    let button = egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let mut events = vec![egui::Event::PointerMoved(pos), button];
    if !pressed {
        events.push(egui::Event::PointerGone);
    }
    events
}

/// A finger that moves `by` in `steps`, each as long as a phone's frame, and lifts. Where the page was after each.
fn swipe(f: &mut Frames, by: f32, steps: usize) -> Vec<f32> {
    // Over the page and not on the bar at its foot.
    let from = pos2(
        f.size.x / 2.0,
        if by < 0.0 { 0.75 } else { 0.25 } * f.size.y,
    );
    let mut way = Vec::new();
    f.frame(finger(from, true));
    for n in 1..=steps {
        f.time -= 0.034;
        let to = from + vec2(0.0, by * n as f32 / steps as f32);
        f.frame(vec![egui::Event::PointerMoved(to)]);
        way.push(f.l.page_scrolled);
    }
    f.time -= 0.034;
    f.frame(finger(from + vec2(0.0, by), false));
    way
}

/// Lets the page come to rest. Where it was on the way.
fn rests(f: &mut Frames) -> Vec<f32> {
    let way = (0..200)
        .map(|_| {
            f.time -= 0.034;
            f.frame(Vec::new());
            f.l.page_scrolled
        })
        .collect();
    rest(f);
    way
}

fn heading(f: &Frames) -> Option<f32> {
    let bottom = frame::page_rect(&f.ctx).bottom();
    f.placed
        .iter()
        .filter(|(text, ..)| text == "All games")
        .map(|(_, rect, _)| rect.center().y)
        .find(|y| (0.0..bottom).contains(y))
}

/// The second screen: how far down the page it is.
fn second(f: &mut Frames) -> f32 {
    swipe(f, -250.0, 6);
    rests(f);
    f.l.page_scrolled
}

#[test]
fn plugin_one_swipe_goes_to_all_games_and_one_back() {
    for size in PHONES {
        let mut f = phone(size);
        let down = second(&mut f);
        let page = frame::page_rect(&f.ctx).height();
        assert!((down - page).abs() < 1.0, "{size:?}: {down} of {page}");
        let y = heading(&f).expect("the heading");
        assert!(y < 0.25 * page, "{size:?}: the heading stands at {y}");
        swipe(&mut f, 250.0, 6);
        rests(&mut f);
        assert_eq!(f.l.page_scrolled, 0.0, "{size:?}");
    }
}

/// However far or fast the finger goes, the first swipe ends at the top of the games.
#[test]
fn plugin_a_long_swipe_stops_at_the_top_of_all_games() {
    let mut f = phone(PHONES[1]);
    let down = second(&mut f);
    swipe(&mut f, 250.0, 6);
    rests(&mut f);
    for steps in [3, 12] {
        let mut way = swipe(&mut f, -860.0, steps);
        way.extend(rests(&mut f));
        let most = way.iter().copied().fold(0.0, f32::max);
        assert!(most <= down + 0.5, "{steps} steps: {most} past {down}");
        assert!((f.l.page_scrolled - down).abs() < 0.5);
        swipe(&mut f, 250.0, 6);
        rests(&mut f);
    }
}

#[test]
fn plugin_a_small_slow_move_goes_back_where_it_came_from() {
    let mut f = phone(PHONES[1]);
    let slow = |f: &mut Frames, by: f32| {
        swipe(f, by, 40);
        rests(f);
        f.l.page_scrolled
    };
    assert_eq!(slow(&mut f, -60.0), 0.0);
    let down = second(&mut f);
    assert!((slow(&mut f, 60.0) - down).abs() < 0.5);
}

/// A flick up through the games stops at their top. The next one goes back.
#[test]
fn plugin_a_flick_through_all_games_does_not_leave_them() {
    let mut f = phone(PHONES[1]);
    let down = second(&mut f);
    swipe(&mut f, -300.0, 8);
    rests(&mut f);
    let deep = f.l.page_scrolled;
    assert!(deep > down + 200.0, "the games scroll on: {deep}");
    for by in [200.0, 800.0] {
        let mut way = Vec::new();
        while f.l.page_scrolled > down + 0.5 {
            way.extend(swipe(&mut f, by, 3));
            way.extend(rests(&mut f));
            assert!(way.len() < 5000, "it comes to the top");
        }
        let least = way.iter().copied().fold(f32::MAX, f32::min);
        assert!(least >= down - 0.5, "{by}: {least} over {down}");
        assert!((f.l.page_scrolled - down).abs() < 0.5);
        swipe(&mut f, -300.0, 8);
        rests(&mut f);
    }
}

#[test]
fn plugin_the_lines_between_the_screens_take_a_tap() {
    for size in PHONES {
        let mut f = phone(size);
        let mut tap = |name: &str| {
            let id = Id::unique(("home-screen", name));
            let place = f.ctx.read_response(id).expect("the line").rect;
            assert!(frame::page_rect(&f.ctx).contains_rect(place), "{size:?}");
            f.click_at(place.center(), egui::PointerButton::Primary);
            rests(&mut f);
            f.l.page_scrolled
        };
        assert!(tap("All games") > 0.5 * size[1], "{size:?}");
        assert_eq!(tap("Your games"), 0.0, "{size:?}");
    }
}

/// A controller on a phone: down into the games, whose screen comes whole, and up again.
#[test]
fn plugin_keys_take_the_screen_along() {
    let mut f = phone(PHONES[1]);
    let down = second(&mut f);
    swipe(&mut f, 250.0, 6);
    rests(&mut f);
    focus(&mut f, "hero-play");
    let grid = |key: &str| key.starts_with("row:library:game:");
    go(&mut f, Key::ArrowDown, 3, grid);
    rests(&mut f);
    assert!(grid(&at(&f)));
    assert!(
        (f.l.page_scrolled - down).abs() < 0.5,
        "{}",
        f.l.page_scrolled
    );
    go(&mut f, Key::ArrowUp, 3, |key| key == "hero-play");
    rests(&mut f);
    assert_eq!(f.l.page_scrolled, 0.0);
}

/// Only a finger on an upright phone gets them, only in Showcase's grid.
#[test]
fn plugin_everything_else_stays_one_page() {
    let upright = PHONES[1];
    for (form, size, look, touch, layout) in [
        ("tv", [960., 540.], "showcase", false, HomeLayout::Grid),
        (
            "desktop",
            [1280., 800.],
            "showcase",
            false,
            HomeLayout::Grid,
        ),
        ("phone", upright, "showcase", false, HomeLayout::Grid),
        (
            "phone-side",
            [874., 402.],
            "showcase",
            true,
            HomeLayout::Grid,
        ),
        ("phone", upright, "showcase", true, HomeLayout::Rows),
        ("phone", upright, "showcase", true, HomeLayout::List),
        ("phone", upright, "pebble", true, HomeLayout::Grid),
        ("phone", upright, "panorama", true, HomeLayout::Grid),
    ] {
        let mut f = keys(form, size, look, "en", false);
        if touch {
            touched(&f);
        }
        let mut view = f.l.home_view();
        view.layout = layout;
        f.l.change_view(view, &mut Vec::new());
        f.settle();
        rest(&mut f);
        assert_eq!(f.l.home_layout(), layout);
        let line = Id::unique(("home-screen", "All games"));
        let what = format!("{form} {look} {touch} {layout:?}");
        assert!(f.ctx.read_response(line).is_none(), "{what}");
    }
}

/// The focus a page gives a controller to start from is not the finger's: Play keeps its word, whatever button has it.
#[test]
fn plugin_under_a_finger_only_play_has_its_word() {
    let mut f = phone(PHONES[3]);
    f.l.restore_key = Some("hero-options".into());
    f.settle();
    rest(&mut f);
    assert_eq!(at(&f), "hero-options");
    assert!(!says(&f, "Options"));
    assert!(says(&f, "Play") || says(&f, "Resume"));
}

/// The row stands over the line to all games, and that over the destinations, on a phone of any size.
#[test]
fn plugin_the_line_to_all_games_has_its_room() {
    for size in PHONES {
        let f = phone(size);
        let line = Id::unique(("home-screen", "All games"));
        let line = f.ctx.read_response(line).expect("the line").rect;
        assert!(line.height() >= 28.0, "{size:?}: {line:?}");
    }
}

fn says(f: &Frames, word: &str) -> bool {
    f.drawn.iter().any(|text| text == word)
}

fn tap(f: &mut Frames, pos: Pos2) {
    f.frame(finger(pos, true));
    f.frame(finger(pos, false));
    rests(f);
}

fn place(f: &Frames, id: &str) -> Rect {
    let found = f.ctx.read_response(Id::unique(id));
    found.unwrap_or_else(|| panic!("no {id}")).rect
}

fn line(f: &Frames, name: &str) -> Option<Rect> {
    let id = Id::unique(("home-screen", name));
    f.ctx.read_response(id).map(|line| line.rect)
}

/// Narrow and upright is not enough: an iPad's window beside another one is that too, and so is an iPhone Duo's inner screen with
/// large text. A small phone on its side can be narrow.
#[test]
fn plugin_only_an_iphone_held_upright_has_two_screens() {
    let duo = |zoom| {
        Some(Duo {
            zoom,
            ..Default::default()
        })
    };
    for (size, form, duo, two) in [
        (PHONES[1], FormFactor::Phone, None, true),
        (PHONES[1], FormFactor::Desktop, None, false),
        ([513., 288.], FormFactor::Phone, None, false),
        ([466., 900.], FormFactor::Phone, duo(1.), true),
        ([514., 900.], FormFactor::Phone, duo(1.3), false),
    ] {
        let mut f = phone(PHONES[1]);
        f.size = size.into();
        let mut context = mobile_context(&f.ctx);
        (context.form, context.duo) = (form, duo);
        set_mobile_context(&f.ctx, context);
        rests(&mut f);
        let found = line(&f, "All games").is_some();
        assert_eq!(found, two, "{size:?} {form:?} {duo:?}");
    }
}

/// Play on a cover of all games stays behind with them, and the stage has that game.
#[test]
fn plugin_play_on_a_cover_does_not_come_along_to_the_other_screen() {
    for size in PHONES {
        let mut f = phone(size);
        f.l.input_source = InputSource::None;
        let down = second(&mut f);
        // In the first line, which is drawn while it is right under the window.
        let cover = pos2(0.5 * f.size.x, 0.28 * f.size.y);
        for back in ["swipe", "tap"] {
            tap(&mut f, cover);
            assert_eq!(f.l.page_scrolled, down, "{size:?}");
            let image = f.l.pressed.cover.as_ref().expect("Play").image();
            assert!(image.contains(cover), "{size:?}: {image:?}");
            let game = f.l.hero.clone();
            // A move that ends where it began leaves it.
            swipe(&mut f, 40., 40);
            rests(&mut f);
            assert_eq!(f.l.page_scrolled, down, "{size:?}");
            assert!(f.l.pressed.cover.is_some(), "{size:?}");
            if back == "swipe" {
                swipe(&mut f, 250., 6);
                rests(&mut f);
            } else {
                let line = line(&f, "Your games").unwrap();
                tap(&mut f, line.center());
            }
            assert_eq!(f.l.page_scrolled, 0., "{size:?} {back}");
            assert!(f.l.pressed.cover.is_none(), "{size:?} {back}");
            assert_eq!(f.l.hero, game, "{size:?} {back}");
            assert_eq!(second(&mut f), down, "{size:?}");
            assert!(f.l.pressed.cover.is_none(), "{size:?} {back}");
        }
    }
}

/// A controller's press on a cover counts while the page is still on its way there.
#[test]
fn plugin_a_quick_press_in_all_games_keeps_its_play() {
    let mut f = phone(PHONES[1]);
    focus(&mut f, "hero-play");
    f.press(Key::ArrowDown);
    f.frame(tap_key(Key::ArrowDown).to_vec());
    f.frame(Vec::new());
    assert!(at(&f).contains(":game:"), "{}", at(&f));
    f.frame(tap_key(Key::Enter).to_vec());
    rests(&mut f);
    assert!(f.l.pressed.cover.is_some());
}

/// Down through every group of all games and up again, and from their first line to a card of Your games also without one to go
/// back to.
#[test]
fn plugin_keys_walk_the_groups_of_the_second_screen() {
    for size in PHONES {
        let mut f = phone(size);
        let mut view = f.l.home_view();
        view.group = HomeGroup::Installation;
        let library = Arc::make_mut(f.hosts.list[0].native.library.as_mut().unwrap());
        for (n, game) in library.games.iter_mut().enumerate() {
            game.installed = Some(n % 3 != 0);
        }
        let all = library.games.len();
        f.l.change_view(view, &mut Vec::new());
        rest(&mut f);
        // The line names all of them, not the first group.
        assert!(says(&f, &format!("All games  {all}")), "{:?}", f.drawn);
        let down = second(&mut f);
        swipe(&mut f, 250., 6);
        rests(&mut f);
        focus(&mut f, "hero-play");
        let in_grid = |key: &str| key.contains(":game:");
        go(&mut f, Key::ArrowDown, 3, in_grid);
        rests(&mut f);
        assert_eq!(f.l.page_scrolled, down, "{size:?}");
        let mut groups = vec![at(&f)];
        groups.extend(go(&mut f, Key::ArrowDown, 40, |key| !in_grid(key)));
        groups.retain(|key| in_grid(key));
        let last = groups.last().unwrap().clone();
        let group = |key: &String| key.split(":game:").next().unwrap().to_owned();
        let mut names: Vec<_> = groups.iter().map(group).collect();
        names.dedup();
        assert_eq!(names.len(), 2, "{size:?}: {groups:?}");
        focus(&mut f, &last);
        rests(&mut f);
        assert!(f.l.page_scrolled > down, "{size:?}");
        f.l.walk.forget(None);
        let in_row = |key: &str| key.starts_with("continue:") || key.starts_with("recent:");
        let up = go(&mut f, Key::ArrowUp, 40, in_row);
        rests(&mut f);
        assert!(in_row(&at(&f)), "{size:?}: {up:?}");
        assert_eq!(f.l.page_scrolled, 0., "{size:?}");
    }
}

/// Name, Play, the profile, the row with View and the line under it are whole on the first screen, whatever the game is called.
#[test]
fn plugin_the_profile_and_view_have_their_place_on_the_first_screen() {
    // iPhones with what their notch or island takes.
    for (size, top) in [
        ([375., 812.], 50.),
        ([390., 844.], 47.),
        ([393., 852.], 59.),
        ([402., 874.], 62.),
        ([414., 896.], 48.),
        ([420., 912.], 68.),
        ([440., 956.], 62.),
    ] {
        let mut f = phone(size);
        f.l.profiles.entries = vec![
            Profile::new(1, "Living room, 120 fps", Default::default()),
            Profile::new(2, "Desk", Default::default()),
        ];
        let mut context = mobile_context(&f.ctx);
        context.safe = SafeAreaInsets {
            top,
            bottom: 34.,
            ..Default::default()
        };
        set_mobile_context(&f.ctx, context);
        rest(&mut f);
        let before = line(&f, "All games");
        let library = Arc::make_mut(f.hosts.list[0].native.library.as_mut().unwrap());
        for game in &mut library.games {
            game.title =
                "The Lantern Keepers of the Long Northern Winter and the Lighthouse".into();
        }
        rest(&mut f);
        assert_eq!(line(&f, "All games"), before, "{size:?}");
        let parts = ["hero-play", "hero-profile", "home-view"].map(|id| place(&f, id));
        let line = before.expect("the line");
        let mut over = frame::bar_end(&f.ctx);
        for part in parts.into_iter().chain([line]) {
            assert!(part.top() >= over, "{size:?}: {part:?} over {over}");
            over = part.bottom();
        }
        assert!(over <= frame::page_rect(&f.ctx).bottom(), "{size:?}");
        // The heading of the second screen has no View of its own.
        second(&mut f);
        assert!(place(&f, "home-view").bottom() < 0., "{size:?}");
        swipe(&mut f, 250., 6);
        rests(&mut f);
        focus(&mut f, "hero-play");
        pad_press(&mut f, Key::ArrowDown);
        assert_eq!(at(&f), "hero-profile", "{size:?}");
        pad_press(&mut f, Key::ArrowDown);
        assert!(at(&f).starts_with("continue:"), "{size:?}: {}", at(&f));
    }
}

/// From the cover of a game as from the stage, name and Play of the start are where the first screen has them.
#[test]
fn plugin_a_start_from_either_screen_has_the_stage_of_the_first() {
    for size in PHONES {
        let mut f = phone(size);
        f.l.input_source = InputSource::None;
        let play = place(&f, "hero-play").center();
        let down = second(&mut f);
        for armed in [true, false] {
            if armed {
                let cover = f.size.to_pos2() * 0.5;
                tap(&mut f, cover);
                assert!(f.l.pressed.cover.is_some());
            } else {
                swipe(&mut f, 250., 6);
                rests(&mut f);
            }
            let scrolled = f.l.page_scrolled;
            assert_eq!(scrolled, if armed { down } else { 0. }, "{size:?}");
            f.connecting = Some(super::starting::start(&f));
            rest(&mut f);
            assert_eq!(place(&f, "launch-play").center(), play, "{size:?} {armed}");
            // It ends where it began.
            f.connecting = None;
            rests(&mut f);
            assert_eq!(f.l.page_scrolled, scrolled, "{size:?} {armed}");
            assert_eq!(f.l.pressed.cover.is_some(), armed, "{size:?}");
        }
    }
}

/// Where the row does not stand whole over the destinations, Home is one page: on a small phone, and with text at 130%.
#[test]
fn plugin_a_phone_without_room_for_two_screens_has_one_page() {
    let larger = PHONES.map(|size| size.map(|points| points / 1.3));
    for size in [[320., 568.], [375., 667.]].into_iter().chain(larger) {
        let mut f = phone(size);
        assert!(line(&f, "All games").is_none(), "{size:?}");
        let end = swipe(&mut f, -120., 6);
        let way = rests(&mut f);
        // It stays where the finger left it.
        assert!(f.l.page_scrolled >= *end.last().unwrap(), "{size:?}");
        assert!(way.windows(2).all(|at| at[0] <= at[1]), "{size:?}");
        swipe(&mut f, 250., 6);
        rests(&mut f);
        focus(&mut f, "hero-play");
        let grid = |key: &str| key.starts_with("row:library:game:");
        go(&mut f, Key::ArrowDown, 3, grid);
        rests(&mut f);
        assert!(grid(&at(&f)), "{size:?}: {}", at(&f));
        go(&mut f, Key::ArrowUp, 4, |key| key == "hero-play");
        rests(&mut f);
        assert_eq!(at(&f), "hero-play", "{size:?}");
    }
}

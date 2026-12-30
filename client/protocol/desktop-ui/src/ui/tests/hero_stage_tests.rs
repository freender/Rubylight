//! Home's stage and the shelves under it: their place in every window, the one ruby control, the focus
//! order, the states without art and without games, and screenshots:
//! `NIGHTJAR_SHOTS=<dir> cargo test -p nightjar-desktop-ui --lib hero_stage_ -- --ignored`.

use super::*;
use crate::config::Theme;
use crate::theme::Look;

/// The demo's hero (its running game) and its app id.
const HERO_APP: i32 = 1001;

fn focused(f: &Frames) -> Option<Id> {
    f.ctx.memory(|m| m.focused())
}

fn rect_of(f: &Frames, id: Id) -> Rect {
    f.ctx
        .read_response(id)
        .unwrap_or_else(|| panic!("{id:?} was laid out"))
        .rect
}

fn placed(f: &Frames) -> stage::Placed {
    home::placed(&f.ctx).expect("Home drew its stage")
}

/// The meshes filled with Play's ruby: each is one primary action.
fn primary_controls(f: &Frames) -> usize {
    meshes_holding(&f.shapes, *MOON).len()
}

fn text_rect(f: &Frames, text: &str) -> Rect {
    f.placed
        .iter()
        .find(|(t, ..)| t == text)
        .unwrap_or_else(|| panic!("{text:?} in {:?}", f.drawn))
        .1
}

/// In every window the stage starts at the window's top, its words and buttons clear of the bar, and the
/// first shelf's covers are in sight without scrolling.
#[test]
fn the_stage_leaves_the_first_shelf_in_sight() {
    for (width, height, tv) in [
        (1280.0, 720.0, false),
        (1280.0, 800.0, false),
        (1920.0, 1080.0, false),
        (3840.0, 2160.0, false),
        (720.0, 600.0, false),
        (960.0, 540.0, false),
        (960.0, 540.0, true),
        (852.0, 393.0, false),
        (834.0, 1194.0, false),
        (393.0, 852.0, false),
    ] {
        let what = format!("{width}x{height}, tv {tv}");
        let mut f = demo_frames(vec2(width, height));
        f.l.tv = tv;
        f.settle();
        let at = placed(&f);
        assert_eq!(at.stage.left_top(), Pos2::ZERO, "{what}: {at:?}");
        assert_eq!(at.stage.width(), width, "{what}: edge to edge");
        let band = frame::bar_band(&f.ctx);
        assert!(at.title.top() > band.max, "{what}: under the bar, {at:?}");
        let play = rect_of(&f, Id::unique("hero-play"));
        assert!(
            at.title.bottom() < play.top() && play.bottom() <= at.stage.bottom() + 0.5,
            "{what}: {play:?} {at:?}"
        );
        assert!(play.height() >= 48.0, "{what}");
        let head = text_rect(&f, "Recently played");
        assert!(
            head.top() >= at.stage.bottom() - 0.5,
            "{what}: {head:?} under {at:?}"
        );
        let foot = height - frame::foot(&f.ctx);
        assert!(
            head.bottom() + 60.0 < foot,
            "{what}: covers show under {head:?}, over {foot}"
        );
    }
}

/// A phone's main action takes the width that More leaves it.
#[test]
fn on_a_phone_play_fills_the_row_beside_more() {
    let f = demo_frames(vec2(393.0, 852.0));
    let play = rect_of(&f, Id::unique("hero-play"));
    let more = rect_of(&f, Id::unique("hero-options"));
    assert_eq!(play.left(), 16.0);
    assert_eq!(more.right(), 377.0);
    assert_eq!(more.left() - play.right(), stage::ACTION_GAP);
    assert!(placed(&f).upright);
}

/// The stage says a game runs only while its PC says so: never from an old running flag, nor when the game
/// is another device's.
#[test]
fn running_is_said_only_while_the_pc_says_so() {
    let mut f = demo_frames(vec2(1280.0, 800.0));
    let words = trf("Running on {}", &[&f.hosts.list[0].display_name()]);
    assert!(shows(&f, &words), "{:?}", f.drawn);
    let pc = &mut f.hosts.list[0];
    let current = pc.info.as_ref().unwrap().current_game;
    pc.info.as_mut().unwrap().current_game = 0;
    pc.native.library_live = false;
    f.settle();
    assert!(!shows(&f, &words));
    f.hosts.list[0].native.library_live = true;
    f.settle();
    assert!(!shows(&f, &words));
    f.hosts.list[0].info.as_mut().unwrap().current_game = current;
    f.settle();
    assert!(shows(&f, &words));
    f.hosts.list[0].reach = Reach::Offline;
    f.settle();
    assert!(!shows(&f, &words));
}

/// The PC with a live session on a different device, selecting a game other than the first.
fn another_player() -> Frames {
    let mut f = home_with_games(2);
    let pc = &mut f.hosts.list[0];
    let native = files::tests::native("\"session.continue_here\"", false, false);
    let mut info = files::tests::native_answer();
    crate::hosts::merge_native(&mut info, Some(&native));
    pc.info = Some(info);
    pc.native.capabilities = Some(native);
    pc.native.session = Some(serde_json::from_str(
        r#"{"revision":7,"state":"streaming","owner":"other_device","app":null,"game_running":true,"actions":[],
        "playing_on":{"device":"Phone","app":{"install_id":"INSTALL-1","app_id":1001,"title":"Game 01"}}}"#,
    ).unwrap());
    pc.apps = Apps::Loaded(Arc::new(vec![nightjar_policy::http::App {
        uuid: "install-1".into(),
        ..game(1001)
    }]));
    f.settle();
    f
}

#[test]
fn home_offers_the_other_players_game_through_the_checked_resume() {
    for size in [vec2(1280.0, 720.0), vec2(393.0, 852.0)] {
        let mut f = another_player();
        f.size = size;
        f.settle();
        assert!(shows(&f, "Playing on Phone"), "{:?}", f.drawn);
        assert!(shows(&f, "Continue here"));
        let at = rect_of(&f, Id::unique("hero-play")).center();
        let commands = f.click_at(at, egui::PointerButton::Primary);
        assert!(matches!(
            commands.as_slice(),
            [Command::Launch {
                app: 1001,
                resume: true,
                ..
            }]
        ));
    }
}

#[test]
fn an_old_or_unavailable_offer_never_names_the_other_device() {
    for changed in 0..5 {
        let mut f = another_player();
        let pc = &mut f.hosts.list[0];
        match changed {
            0 => pc.reach = Reach::Offline,
            1 => pc.native.error = Some("unreachable".into()),
            2 => pc.info = Some(files::tests::native_answer()),
            3 => {
                pc.native
                    .session
                    .as_mut()
                    .unwrap()
                    .playing_on
                    .as_mut()
                    .unwrap()
                    .app
                    .install_id = "reassigned".into()
            }
            _ => {
                pc.apps = Apps::Loaded(Arc::new(vec![nightjar_policy::http::App {
                    uuid: "different".into(),
                    ..game(1001)
                }]))
            }
        }
        f.settle();
        assert!(!shows(&f, "Playing on Phone"), "{changed}: {:?}", f.drawn);
        assert!(!shows(&f, "Continue here"));
    }
}

/// Half open, iPhone Duo has the stage above its fold and the shelves below it.
#[test]
fn duo_keeps_the_stages_buttons_clear_of_the_fold() {
    use super::super::safe_area::{Duo, MobileContext, set_mobile_context};

    let mut f = demo_frames(vec2(669.0, 951.0));
    for y in [455.5, 395.5, 344.5] {
        let fold = Rect::from_min_size(pos2(0.0, y), vec2(f.size.x, 40.0));
        let mobile = MobileContext {
            touch_device: true,
            duo: Some(Duo {
                fold: Some(fold),
                ..Default::default()
            }),
            ..Default::default()
        };
        set_mobile_context(&f.ctx, mobile.with_rail_room(f.size, false));
        f.settle();
        let play = rect_of(&f, Id::unique("hero-play"));
        let more = rect_of(&f, Id::unique("hero-options"));
        assert!(play.right() < more.left());
        for rect in [play, more] {
            let ring = rect.expand(design_tokens::FOCUS_RING_WIDTH + design_tokens::FOCUS_GAP);
            assert!(ring.bottom() <= fold.top(), "{ring:?} {fold:?}");
        }
        let shelf = text_rect(&f, "Recently played");
        assert!(shelf.top() > fold.bottom(), "{shelf:?} {fold:?}");
    }
}

/// A closed menu gives the focus back to its button, and no ring shows it to a finger or a mouse. The
/// first press of a controller or a key brings the ring.
#[test]
fn a_menu_closed_with_a_finger_or_a_mouse_leaves_no_ring_on_its_button() {
    use super::super::safe_area::{MobileContext, set_mobile_context};
    use nightjar_policy::viewport_scale::FormFactor;

    let phone = MobileContext {
        touch_device: true,
        form: FormFactor::Phone,
        ..Default::default()
    };
    let finger = MobileContext {
        finger: true,
        ..phone
    };
    let mouse = MobileContext {
        clicked: true,
        ..Default::default()
    };
    for (size, pointer, keys) in [
        (vec2(430.0, 932.0), finger, phone),
        (vec2(1280.0, 800.0), mouse, MobileContext::default()),
    ] {
        let mut f = demo_frames(size);
        set_mobile_context(&f.ctx, pointer);
        let id = Id::unique("home-view");
        // The focus brings the button into view.
        f.ctx.memory_mut(|m| m.request_focus(id));
        (0..8).for_each(|_| drop(f.settle()));
        let at = rect_of(&f, id);
        f.click_at(at.center(), egui::PointerButton::Primary);
        assert!(matches!(f.l.dialog, Dialog::HomeView));
        f.click_at(pos2(8.0, 8.0), egui::PointerButton::Primary);
        f.settle();
        assert!(matches!(f.l.dialog, Dialog::None));
        assert_eq!(focused(&f), Some(id));
        let rings = |f: &Frames| meshes_holding(&f.shapes, shade::FOCUS_RING_COLOR.get()).len();
        assert_eq!(rings(&f), 0);
        set_mobile_context(&f.ctx, keys);
        f.settle();
        assert!(rings(&f) > 0);
    }
}

/// A text field clicked with the mouse shows that the keys go to it.
#[test]
fn a_clicked_text_field_keeps_its_ring() {
    use super::super::safe_area::{MobileContext, set_mobile_context, shows_ring};

    let ctx = egui::Context::default();
    set_mobile_context(
        &ctx,
        MobileContext {
            clicked: true,
            ..Default::default()
        },
    );
    let mut words = String::new();
    let mut out = ctx.run_ui(Default::default(), |ui| {
        assert!(!shows_ring(ui.ctx()));
        ui.text_edit_singleline(&mut words).request_focus();
        assert!(shows_ring(ui.ctx()));
    });
    out.textures_delta.clear();
}

/// An app's own picture stays whole on its PC's card, label and all.
#[test]
fn a_pcs_own_app_picture_stays_whole() {
    let mut f = home_with_games(1);
    f.size = vec2(1280.0, 720.0);
    let mut image = egui::ColorImage::filled([60, 80], Color32::DARK_GRAY);
    for row in 14..58 {
        image.pixels[row * 60 + 15..row * 60 + 45].fill(Color32::WHITE);
    }
    let texture = f
        .ctx
        .load_texture("desktop", image.clone(), egui::TextureOptions::LINEAR);
    crate::ambient::register_cover(&f.ctx, texture.id(), &image);
    let pc = &mut f.hosts.list[0];
    let lib = Arc::make_mut(pc.native.library.as_mut().unwrap());
    lib.revision = "desktop".into();
    lib.games[0].artwork.cover = Some("cover".into());
    lib.games[0].running = true;
    pc.info.as_mut().unwrap().current_game = 1000;
    Arc::make_mut(&mut pc.art).insert(1000, Art::Ready(texture.clone()));
    f.l.go(Screen::Hosts);
    f.settle();
    let meshes = meshes_drawn(&f);
    let (picture, clip) = meshes
        .iter()
        .filter(|(m, _)| m.texture_id == texture.id())
        .find(|(m, _)| {
            m.vertices.iter().any(|v| v.uv.x < 0.1) && m.vertices.iter().any(|v| v.uv.x > 0.9)
        })
        .expect("app cover");
    let uv = Rect::from_points(&picture.vertices.iter().map(|v| v.uv).collect::<Vec<_>>());
    // Desktop, Steam and Virtual Desktop occupy rows 142 through 575 of 800.
    assert!(uv.top() < 0.16 && uv.bottom() > 0.74, "{uv:?}");
    assert!(clip.expand(1.0).contains_rect(picture.calc_bounds()));
}

/// Wide art fills the stage; with only a cover the cover stands sharp at the end side; a game without any
/// has its tile there. "Artwork on Home" off leaves the words alone.
#[test]
fn the_stage_shows_the_best_art_there_is() {
    let mut f = demo_frames(vec2(1280.0, 800.0));
    let art = |f: &Frames, wide: bool| {
        let host = &f.hosts.list[0];
        let map = if wide { &host.hero_art } else { &host.art };
        match map.get(&HERO_APP) {
            Some(Art::Ready(texture)) => Some(texture.id()),
            _ => None,
        }
    };
    let on_stage = |f: &Frames, texture: Option<egui::TextureId>| {
        let Some(texture) = texture else { return false };
        let stage = placed(f).stage;
        meshes_drawn(f)
            .iter()
            .any(|(m, _)| m.texture_id == texture && stage.contains(m.calc_bounds().center()))
    };
    // The stage fades from one picture to the next.
    let faded = |f: &mut Frames| (0..6).for_each(|_| drop(f.settle()));
    let (wide, cover) = (art(&f, true), art(&f, false));
    assert!(on_stage(&f, wide) && !on_stage(&f, cover));
    assert_eq!(placed(&f).cover, None, "wide art needs no cover beside it");

    Arc::make_mut(&mut f.hosts.list[0].hero_art).insert(HERO_APP, Art::Missing);
    faded(&mut f);
    let at = placed(&f);
    let sharp = at.cover.expect("the cover stands on the stage");
    assert!(on_stage(&f, cover), "{at:?}");
    assert!(
        sharp.right() == 1240.0 && at.title.right() < sharp.left(),
        "at the end side, clear of the words: {at:?}"
    );

    Arc::make_mut(&mut f.hosts.list[0].art).insert(HERO_APP, Art::Missing);
    faded(&mut f);
    assert!(!on_stage(&f, cover) && placed(&f).cover.is_some(), "a tile");

    let mut f = demo_frames(vec2(1280.0, 800.0));
    let with_art = placed(&f).stage.height();
    f.l.settings.home_artwork = false;
    faded(&mut f);
    assert!(!on_stage(&f, wide) && placed(&f).cover.is_none());
    assert!(placed(&f).stage.height() < with_art, "as high as its words");
}

/// A demo Home whose first game has a cover and no wide art.
fn demo_with_a_cover(size: Vec2) -> Frames {
    let mut f = demo_frames(size);
    Arc::make_mut(&mut f.hosts.list[0].hero_art).insert(HERO_APP, Art::Missing);
    f.settle();
    f
}

/// The same without any art.
fn demo_without_art(size: Vec2) -> Frames {
    let mut f = demo_with_a_cover(size);
    Arc::make_mut(&mut f.hosts.list[0].art).insert(HERO_APP, Art::Missing);
    f.settle();
    f
}

/// On an ultrawide window the art goes from edge to edge and the words stay with the page in its middle.
#[test]
fn on_an_ultrawide_the_words_stay_with_the_page() {
    let f = demo_frames(vec2(2560.0, 1080.0));
    let at = placed(&f);
    let margin = (2560.0 - design_tokens::LAYOUT_STAGE_MAX_WIDTH) / 2.0;
    assert_eq!(at.stage.width(), 2560.0);
    assert_eq!(at.title.left(), margin);
    assert_eq!(text_rect(&f, "Recently played").left(), margin);
}

/// One ruby per screen: Resume, Play, or none when nothing can be started.
#[test]
fn home_has_one_primary_control_whatever_the_state() {
    let mut f = demo_frames(vec2(1280.0, 800.0));
    assert!(
        shows(&f, "Resume")
            && !shows(&f, "Quit game")
            && f.ctx.read_response(Id::unique("hero-options")).is_some(),
        "{:?}",
        f.drawn
    );
    assert_eq!(primary_controls(&f), 1, "running");
    f.l.settings.theme = Theme::Light;
    f.settle();
    assert_eq!(primary_controls(&f), 1, "by day");
    let f = home_with_games(3);
    assert!(shows(&f, "Play"), "{:?}", f.drawn);
    assert_eq!(primary_controls(&f), 1, "idle");
    // Something stops Play: Try again is the quiet way on, never a second ruby.
    let mut f = home_with_games(1);
    f.hosts.list[0].apps = Apps::Failed("The PC did not answer".into());
    f.l.refocus();
    f.settle();
    assert!(shows(&f, "Try again"), "{:?}", f.drawn);
    assert!(primary_controls(&f) <= 1, "with a problem");
}

/// The keyboard starts on Play, then goes to More, the title and the first shelf.
#[test]
fn play_has_the_focus_first_then_tab_goes_on_to_the_shelf() {
    let mut f = demo_frames(vec2(1280.0, 800.0));
    f.l.input_source = crate::input_source::InputSource::Keyboard;
    f.settle();
    for id in ["hero-play", "hero-options", "hero-cover", "heading:recent"] {
        assert_eq!(focused(&f), Some(Id::unique(id)));
        f.press(Key::Tab);
    }
    let at = focused(&f)
        .and_then(|id| f.ctx.read_response(id))
        .expect("focus")
        .rect;
    assert!(
        at.top() > text_rect(&f, "Recently played").bottom(),
        "then the shelf's covers: {at:?}"
    );
}

/// Four games on one PC, all played before.
fn recent_games() -> Frames {
    let mut f = home_with_games(4);
    let pc = &mut f.hosts.list[0];
    pc.apps = Apps::Loaded(Arc::new((1000..1004).map(game).collect()));
    f.l.recents = (0..4)
        .map(|i| crate::config::Recent {
            host: pc.record.unique_id.clone(),
            install_id: format!("install-{i}"),
            app_id: 1000 + i,
            title: String::new(),
            at: 100 - u64::from(i),
        })
        .collect();
    f.settle();
    f
}

/// Down from the stage goes to the first cover of the shelf, sideways to the next, Enter opens its page
/// and Back comes back to it.
#[test]
fn a_pad_goes_from_the_stage_along_the_shelf_and_back() {
    let mut f = recent_games();
    f.l.input_source = crate::input_source::InputSource::Pad(crate::glyphs::Style::Xbox);
    f.ctx
        .memory_mut(|m| m.request_focus(Id::unique("hero-play")));
    f.settle();
    let pc = f.hosts.list[0].id;
    pad_press(&mut f, Key::ArrowDown);
    f.settle();
    assert_eq!(f.l.focused_key, Some(format!("recent:{pc}:1000")));
    pad_press(&mut f, Key::ArrowRight);
    assert_eq!(f.l.focused_key, Some(format!("recent:{pc}:1001")));
    let was = focused(&f);
    pad_press(&mut f, Key::Enter);
    let page = Screen::Game {
        host: pc,
        app: 1001,
    };
    assert_eq!(f.l.screen, page);
    pad_press(&mut f, Key::Escape);
    assert_eq!(f.l.screen, Screen::Home);
    assert_eq!(focused(&f), was);
}

/// A recent game opens on the PC it was played on, even when another PC has the same one.
#[test]
fn a_recent_cover_opens_the_game_on_its_own_pc() {
    let mut f = home_with_games(1);
    let mut hosts = Hosts::without_discovery(
        vec![record("Desk", true, true), record("Den", true, false)],
        Arc::new(|| {}),
    );
    for (n, pc) in hosts.list.iter_mut().enumerate() {
        pc.reach = Reach::Online;
        pc.info = Some(answer(true, 1000));
        pc.native.library = f.hosts.list[0].native.library.clone();
        Arc::make_mut(pc.native.library.as_mut().unwrap()).games[0].running = true;
        pc.apps = Apps::Loaded(Arc::new(vec![game(1000)]));
        pc.record.unique_id = format!("pc-{n}");
    }
    f.hosts = hosts;
    f.settle();
    let second = f.hosts.list[1].id;
    f.l.restore_key = Some(format!("continue:{second}:1000"));
    f.settle();
    let commands = f.press(Key::Enter);
    assert!(!commands.iter().any(|c| matches!(c, Command::Launch { .. })));
    let page = Screen::Game {
        host: second,
        app: 1000,
    };
    assert_eq!(f.l.screen, page);
}

/// A game opened while its PC is away starts only when the player asks for it: not when the PC comes
/// back, and not for the press that was meant for what the button said before.
#[test]
fn a_recent_game_opened_offline_never_starts_when_its_pc_comes_back() {
    let starts = |commands: &[Command]| {
        commands
            .iter()
            .any(|c| matches!(c, Command::Launch { .. } | Command::Wake(_)))
    };
    let mut f = recent_games();
    let pc = f.hosts.list[0].id;
    f.hosts.list[0].reach = Reach::Offline;
    f.l.restore_key = Some(format!("recent:{pc}:1001"));
    f.settle();
    assert!(!starts(&f.press(Key::Enter)));
    let page = Screen::Game {
        host: pc,
        app: 1001,
    };
    assert_eq!(f.l.screen, page, "a cover opens its game's page");
    f.settle();
    let play = Id::unique("game-play");
    f.ctx.memory_mut(|m| m.request_focus(play));
    f.settle();
    assert_eq!(focused(&f), Some(play));

    f.hosts.list[0].reach = Reach::Online;
    let commands = f.press(Key::Enter);
    assert!(!starts(&commands), "meant for the PC that was away");
    for _ in 0..30 {
        assert!(!starts(&f.settle()), "nothing starts by itself");
    }
    let commands = f.press(Key::Enter);
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, Command::Launch { host, app: 1001, .. } if *host == pc)),
        "the player's own press does"
    );
}

/// The menu of a cover opens for the right button and for the pad's key, and starts nothing.
#[test]
fn a_covers_menu_opens_from_the_shelf() {
    let mut f = recent_games();
    let pc = f.hosts.list[0].id;
    f.l.restore_key = Some(format!("recent:{pc}:1001"));
    f.settle();
    let cover = rect_of(&f, focused(&f).expect("the cover"));
    for by_key in [false, true] {
        let commands = if by_key {
            f.press(Key::F2)
        } else {
            f.click_at(cover.center(), egui::PointerButton::Secondary)
        };
        assert!(
            matches!(
                f.l.dialog,
                Dialog::GameMenu {
                    game: GameTarget::Library { app: 1001, .. },
                    ..
                }
            ),
            "by key {by_key}"
        );
        assert_eq!(f.l.screen, Screen::Home);
        assert!(!commands.iter().any(|c| matches!(c, Command::Launch { .. })));
        f.press(Key::Escape);
        assert!(f.no_dialog());
    }
}

#[test]
fn store_heading_opens_just_its_games_and_back_restores_focus() {
    let mut f = store_mix();
    let id = Id::unique("heading:row:store:steam");
    let rect = rect_of(&f, id);
    assert!(rect.height() >= 48.0);
    f.ctx.memory_mut(|m| m.request_focus(id));
    f.settle();
    pad_press(&mut f, Key::Enter);
    assert_eq!(f.l.screen, Screen::AllGames);
    assert_eq!(
        f.l.library_filter,
        console::LibraryFilter::Store("steam".into())
    );
    pad_press(&mut f, Key::Escape);
    assert_eq!(f.l.screen, Screen::Home);
    assert_eq!(focused(&f), Some(id));
}

/// Every word of the stage stays inside the window and its own clip, in the languages with long words.
#[test]
fn nothing_on_the_stage_is_cut_off() {
    use crate::config::Language;
    for language in [Language::English, Language::German] {
        for size in [vec2(960.0, 600.0), vec2(720.0, 600.0), vec2(393.0, 852.0)] {
            let mut f = demo_frames(size);
            f.l.settings.language = language;
            f.settle();
            f.settle();
            let what = format!("{size:?} in {language:?}");
            let window = Rect::from_min_size(Pos2::ZERO, f.size);
            let stage = placed(&f).stage;
            let mut seen = 0;
            for (text, rect, clip) in f
                .placed
                .iter()
                .filter(|(t, r, _)| !t.trim().is_empty() && stage.contains(r.center()))
            {
                seen += 1;
                assert!(
                    window.expand(1.0).contains_rect(*rect),
                    "{what}: {text:?} leaves the window: {rect:?}"
                );
                assert!(
                    rect.left() >= clip.left() - 1.0 && rect.right() <= clip.right() + 1.0,
                    "{what}: {text:?} runs past its clip: {rect:?} {clip:?}"
                );
            }
            assert!(seen >= 4, "{what}: its words: {:?}", f.placed);
        }
    }
}

/// A long title gets smaller, then takes more rows, and the stage grows with it: it never meets the bar,
/// the buttons or the cover.
#[test]
fn a_long_title_stays_between_the_bar_and_the_buttons() {
    for (size, tv) in [
        (vec2(1280.0, 720.0), false),
        (vec2(960.0, 540.0), true),
        (vec2(960.0, 540.0), false),
        (vec2(720.0, 600.0), false),
        (vec2(393.0, 852.0), false),
    ] {
        let mut f = demo_with_a_cover(size);
        f.l.tv = tv;
        let pc = &mut f.hosts.list[0];
        let library = Arc::make_mut(pc.native.library.as_mut().unwrap());
        library.revision = "long".into();
        let game = library
            .games
            .iter_mut()
            .find(|g| g.app_id == HERO_APP as u32)
            .unwrap();
        game.title = "The Long Road Beyond the Northern Mountains: Anniversary Edition".into();
        f.settle();
        let at = placed(&f);
        let play = rect_of(&f, Id::unique("hero-play"));
        let cover = at.cover.expect("the cover");
        assert!(
            at.title.top() > frame::bar_band(&f.ctx).max && at.title.bottom() < play.top(),
            "{size:?}, tv {tv}: {at:?} {play:?}"
        );
        assert!(
            !at.title.intersects(cover),
            "{size:?}, tv {tv}: {at:?} meets its cover"
        );
        assert!(at.title.left() >= 16.0 && at.title.right() <= size.x - 16.0);
    }
}

/// No games: the PC's name, one sentence and the one way on, at the start side under the bar.
#[test]
fn with_no_games_home_says_so_and_what_to_do() {
    let line = "No games here yet. Add them on the PC, then refresh.";
    let f = home_with_stores(&[]);
    let at = placed(&f);
    assert!(at.cover.is_none() && f.ctx.read_response(Id::unique("hero-play")).is_none());
    assert_eq!(
        f.drawn.iter().filter(|t| *t == line).count(),
        1,
        "said once: {:?}",
        f.drawn
    );
    let (words, way) = (text_rect(&f, line), text_rect(&f, "Refresh"));
    assert_eq!(words.left(), 40.0);
    assert!(at.title.bottom() < words.top() && words.bottom() < way.top());
    assert!(at.stage.height() < 400.0, "as high as its words: {at:?}");
}

/// The words over art read at 4.5:1 whatever the art is: white behind them at night, black by day. High
/// contrast keeps 7:1.
#[test]
fn the_scrim_makes_the_words_readable_over_any_art() {
    let mix = |canvas: Color32, art: u8, alpha: f32| {
        let one = |c: u8| (f32::from(c) * alpha + f32::from(art) * (1.0 - alpha)).round() as u8;
        Color32::from_rgb(one(canvas.r()), one(canvas.g()), one(canvas.b()))
    };
    let contrast = |a: Color32, b: Color32| {
        let (a, b) = (cards::tile_luminance(a), cards::tile_luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    };
    for look in [Look::Night, Look::Day, Look::Oled, Look::HighContrast] {
        crate::theme::own_look(look);
        let worst = if look == Look::Day { 0 } else { 255 };
        let ground = mix(*NIGHT, worst, stage::words_scrim());
        let least = if look == Look::HighContrast { 7.0 } else { 4.5 };
        for ink in [*ON_SURFACE, *ON_SURFACE_VARIANT] {
            let ratio = contrast(ink, ground);
            assert!(ratio >= least, "{look:?}: {ink:?} is {ratio:.2}:1");
        }
    }
    crate::theme::own_palette();
}

// One test for each look: together they took 147 to 180 s on GitHub's Macs, three minutes at most are allowed.
#[test]
#[ignore = "writes PNGs; set NIGHTJAR_SHOTS"]
fn hero_stage_night_screenshots() {
    hero_stage_shots("night", Theme::Dark, false);
}

#[test]
#[ignore = "writes PNGs; set NIGHTJAR_SHOTS"]
fn hero_stage_day_screenshots() {
    hero_stage_shots("day", Theme::Light, false);
}

#[test]
#[ignore = "writes PNGs; set NIGHTJAR_SHOTS"]
fn hero_stage_oled_screenshots() {
    hero_stage_shots("oled", Theme::Oled, false);
}

#[test]
#[ignore = "writes PNGs; set NIGHTJAR_SHOTS"]
fn hero_stage_high_contrast_screenshots() {
    hero_stage_shots("high-contrast", Theme::Dark, true);
}

/// Home in one look and each window, with wide art, with a cover, without art, and with no games at all.
fn hero_stage_shots(look_name: &str, theme: Theme, high: bool) {
    const WINDOWS: [(&str, [f32; 2], f32, bool); 8] = [
        ("1280x800", [1280.0, 800.0], 1.5, false),
        ("1920x1080", [1920.0, 1080.0], 1.0, false),
        ("2560x1080", [2560.0, 1080.0], 1.0, false),
        ("720x600", [720.0, 600.0], 1.5, false),
        ("tv", [960.0, 540.0], 2.0, true),
        ("handheld", [960.0, 540.0], 2.0, false),
        ("tablet", [834.0, 1194.0], 1.0, false),
        ("phone", [393.0, 852.0], 2.0, false),
    ];
    let Some(dir) = std::env::var_os("NIGHTJAR_SHOTS").map(std::path::PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).expect("the folder for the screenshots");
    let only = std::env::var("NIGHTJAR_SHOTS_ONLY").unwrap_or_default();
    for (window_name, size, ppp, tv) in WINDOWS {
        for state in ["art", "cover", "no-art", "no-games"] {
            let name = format!("hero-{state}-{look_name}-{window_name}");
            if !(only.is_empty() || only.split(',').any(|p| name.contains(p))) {
                continue;
            }
            let size = Vec2::from(size);
            let mut f = match state {
                "art" => demo_frames(size),
                "cover" => demo_with_a_cover(size),
                "no-art" => demo_without_art(size),
                _ => home_with_stores(&[]),
            };
            f.size = size;
            f.native_ppp = ppp;
            f.l.tv = tv;
            if tv {
                f.l.input_source = crate::input_source::InputSource::Remote;
            }
            f.l.settings.theme = theme;
            f.l.settings.high_contrast = high;
            // Past every fade and spring: what the page looks like at rest.
            for _ in 0..6 {
                f.settle();
            }
            f.shoot(&dir, &name);
        }
    }
}

/// The demo on an Apple TV, whose overscan takes from the page.
fn on_an_apple_tv() -> Frames {
    use crate::ui::safe_area::{MobileContext, SafeAreaInsets, set_mobile_context};
    let mut f = demo_frames(vec2(960.0, 540.0));
    f.native_ppp = 2.0;
    f.l.tv = true;
    f.l.input_source = crate::input_source::InputSource::Remote;
    let safe = SafeAreaInsets {
        top: 30.0,
        bottom: 30.0,
        left: 40.0,
        right: 40.0,
    };
    set_mobile_context(
        &f.ctx,
        MobileContext {
            safe,
            keyboard_bottom: 0.0,
            form: nightjar_policy::viewport_scale::FormFactor::Tv,
            ..MobileContext::default()
        },
    );
    f
}

/// Past every scroll and fade.
fn rest(f: &mut Frames) {
    (0..8).for_each(|_| drop(f.settle()));
}

/// On an Apple TV, whose overscan takes from the page, the focused cover stands whole in the middle of the
/// room under the bar in every layout, and Up at the end brings the whole stage back.
#[test]
fn a_tv_keeps_the_focused_row_in_the_middle() {
    use crate::config::HomeLayout;
    for layout in [HomeLayout::Rows, HomeLayout::Grid, HomeLayout::List] {
        let mut f = on_an_apple_tv();
        f.l.settings.home_layout = layout;
        rest(&mut f);
        let stage = placed(&f).stage;
        let mut covers = 0;
        for step in 0..8 {
            f.press(Key::ArrowDown);
            rest(&mut f);
            let room = frame::page_rect(&f.ctx).with_min_y(frame::room_top(&f.ctx));
            let at = rect_of(&f, focused(&f).expect("a focus"));
            let what = format!("{layout:?}, step {step}: {:?} {at:?}", f.l.focused_key);
            assert!(
                at.top() >= room.top() && at.bottom() <= room.bottom(),
                "{what} is cut by {room:?}"
            );
            let key = f.l.focused_key.clone().unwrap_or_default();
            if key.contains(":game:") {
                covers += 1;
                // A shelf's or a first line's heading is centred with it.
                let off = (at.center().y - room.center().y).abs();
                assert!(off <= 25.0, "{what} is {off} off the middle of {room:?}");
            }
        }
        assert!(covers >= 3, "{layout:?}");
        let on_stage = |f: &Frames| {
            let key = f.l.focused_key.as_deref();
            key.is_some_and(|key| key.starts_with("hero-"))
        };
        for _ in 0..20 {
            if on_stage(&f) {
                break;
            }
            f.press(Key::ArrowUp);
            rest(&mut f);
        }
        assert!(on_stage(&f), "{layout:?}: {:?}", f.l.focused_key);
        assert_eq!(
            placed(&f).stage,
            stage,
            "{layout:?}: the stage is whole again"
        );
    }
}

/// All games with its search field does as Home: the lines between the first and the last stand in the middle,
/// and at the first the page is back at its top.
#[test]
fn a_tv_keeps_the_focused_line_of_all_games_in_the_middle() {
    let mut f = on_an_apple_tv();
    f.l.search_open = true;
    f.l.go(Screen::AllGames);
    rest(&mut f);
    let mut tops = Vec::new();
    for step in 0..12 {
        let on_game =
            f.l.focused_key
                .as_deref()
                .is_some_and(|key| key.starts_with("game:"));
        if on_game {
            let at = rect_of(&f, focused(&f).expect("a focus"));
            let room = frame::page_rect(&f.ctx).with_min_y(frame::room_top(&f.ctx));
            assert!(
                at.top() >= room.top() && at.bottom() <= room.bottom(),
                "{step}: {at:?} {room:?}"
            );
            tops.push((
                f.l.focused_key.clone(),
                at.center().y - room.center().y,
                f.l.page_scrolled,
            ));
        }
        f.press(Key::ArrowDown);
        rest(&mut f);
    }
    tops.dedup();
    assert!(tops.len() >= 4, "{tops:?}");
    for (key, off, _) in &tops[1..tops.len() - 1] {
        assert!(off.abs() <= 1.0, "{key:?} is {off} off the middle");
    }
    let first = tops[0].clone();
    for _ in 0..tops.len() - 1 {
        f.press(Key::ArrowUp);
        rest(&mut f);
    }
    assert_eq!(f.l.focused_key, first.0);
    assert!(
        f.l.page_scrolled < 1.0,
        "the field shows again: {}",
        f.l.page_scrolled
    );
}

/// The page goes on beneath the button hints to the screen's bottom, and the focus still rests over them.
#[test]
fn a_tv_draws_the_next_row_down_to_the_screens_bottom() {
    use crate::config::HomeLayout;
    let mut f = on_an_apple_tv();
    f.l.settings.home_layout = HomeLayout::Grid;
    rest(&mut f);
    for _ in 0..3 {
        f.press(Key::ArrowDown);
        rest(&mut f);
    }
    let page = frame::page_rect(&f.ctx);
    assert!(page.bottom() < f.size.y, "the hints have their room");
    let at = rect_of(&f, focused(&f).expect("a focus"));
    assert!(at.bottom() <= page.bottom(), "{at:?} {page:?}");
    let under = f
        .shapes
        .iter()
        .find_map(|clipped| {
            let seen = clipped.shape.visual_bounding_rect();
            (clipped.clip_rect.bottom() >= f.size.y
                && seen.top() > at.bottom()
                && seen.top() < page.bottom()
                && seen.bottom() > f.size.y
                && seen.width() < at.width() * 1.5
                && seen.width() > at.width() * 0.8)
                .then_some(seen)
        })
        .expect("a cover reaches the screen's bottom");
    let edge = pos2(under.center().x, page.bottom() - 3.0);
    assert!(under.contains(edge), "{edge:?} over {under:?}");
    let plate = rect_of(&f, Id::unique("hint-plate"));
    assert!(plate.contains(edge), "{edge:?} in {plate:?}");
    f.click_at(edge, egui::PointerButton::Primary);
    assert_eq!(
        f.l.screen,
        Screen::Home,
        "the top of the hint plate blocks clicks"
    );
    let pointer = pos2(
        under.center().x,
        f.size.y - frame::hints_at(&f.ctx).unwrap(),
    );
    assert!(under.contains(pointer));
    f.click_at(pointer, egui::PointerButton::Primary);
    assert_eq!(
        f.l.screen,
        Screen::Home,
        "a click in the hints opens nothing"
    );
    f.click_at(pointer, egui::PointerButton::Secondary);
    assert!(
        matches!(f.l.dialog, Dialog::None),
        "no menu under the hints"
    );
}

fn shoot_page(f: &mut Frames, name: &str) {
    if let Some(dir) = std::env::var_os("NIGHTJAR_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&dir).expect("the folder for the screenshots");
        f.shoot(&dir, name);
    }
}

/// A TV's Home gives its first shelf some of the stage. The stage's cover gets smaller with it and stays under
/// the bar.
#[test]
fn a_tvs_cover_stays_under_the_bar() {
    for size in [vec2(960.0, 540.0), vec2(1280.0, 720.0)] {
        let mut f = demo_with_a_cover(size);
        f.l.tv = true;
        f.l.input_source = crate::input_source::InputSource::Remote;
        rest(&mut f);
        let at = placed(&f);
        let cover = at.cover.expect("the cover");
        assert!(
            cover.top() >= frame::bar_end(&f.ctx),
            "{size:?}: {cover:?} is under the bar"
        );
        assert!(
            (cover.bottom() - at.actions.bottom()).abs() <= 1.0,
            "{size:?}: {at:?}"
        );
    }
}

/// Covers go on beneath a TV's button hints and past its top. Headings, names and the stage's words are whole
/// or not there.
#[test]
fn a_tv_cuts_no_words_at_its_edges() {
    let mut f = on_an_apple_tv();
    rest(&mut f);
    let headings = ["Recently played", "Steam", "Epic Games"];
    let (mut kept_back, mut gone) = (0, 0);
    for step in 0..6 {
        let page = frame::page_rect(&f.ctx);
        let stage = placed(&f);
        for (text, rect, _) in &f.placed {
            let said = headings.contains(&text.as_str());
            assert!(
                !said || rect.bottom() <= page.bottom() + 1.0,
                "step {step}: {text:?} at {rect:?} meets the hints under {page:?}"
            );
            if text.starts_with("Running on") {
                assert!(rect.top() > page.top(), "step {step}: {text:?} at {rect:?}");
            }
        }
        let status = f.placed.iter().any(|(t, ..)| t.starts_with("Running on"));
        gone += usize::from(!status && stage.title.top() <= page.bottom());
        kept_back += f
            .ctx
            .read_response(Id::unique("home-view"))
            .filter(|view| view.rect.center().y > page.bottom())
            .map_or(0, |_| 1);
        f.press(Key::ArrowDown);
        rest(&mut f);
    }
    assert!(kept_back > 0, "a heading was under the hints");
    assert!(gone > 0, "the stage's first line went over the top");
}

/// With button hints a pad's focus brings its row up past the fade over them, so its names read in full.
#[test]
fn the_focused_rows_names_stand_over_the_fade() {
    for size in [
        vec2(1280.0, 800.0),
        vec2(1280.0, 720.0),
        vec2(960.0, 540.0),
        vec2(1920.0, 1080.0),
    ] {
        let mut f = demo_frames(size);
        f.l.input_source = crate::input_source::InputSource::Pad(crate::glyphs::Style::Xbox);
        rest(&mut f);
        assert!(frame::hints_at(&f.ctx).is_some(), "{size:?}: no hints");
        let end = frame::page_rect(&f.ctx).bottom() - frame::FOOT_FADE;
        for step in 0..5 {
            f.press(Key::ArrowDown);
            rest(&mut f);
            let at = rect_of(&f, focused(&f).expect("a focus"));
            assert!(
                at.bottom() <= end + 0.5,
                "{size:?}, step {step}: {:?} at {at:?} goes into the fade from {end}",
                f.l.focused_key
            );
        }
    }
}

/// A handheld's first shelf stands over the fade as it is, so going down to it leaves the page where it was and
/// the stage's first line whole under the bar.
#[test]
fn a_handhelds_first_shelf_leaves_the_stage_in_place() {
    for size in [
        vec2(853.0, 533.0),
        vec2(960.0, 540.0),
        vec2(1024.0, 576.0),
        vec2(1024.0, 579.0),
    ] {
        let mut f = demo_frames(size);
        f.l.input_source = crate::input_source::InputSource::Pad(crate::glyphs::Style::Xbox);
        rest(&mut f);
        assert_eq!(frame::Form::of(&f.ctx), frame::Form::Handheld);
        let status = "Running on Living Room PC";
        let at_first = text_rect(&f, status);
        assert!(at_first.top() >= frame::bar_end(&f.ctx), "{size:?}");
        f.press(Key::ArrowDown);
        rest(&mut f);
        let key = f.l.focused_key.clone().unwrap_or_default();
        assert!(key.starts_with("continue:"), "{size:?}: {key}");
        let cover = rect_of(&f, focused(&f).expect("a cover"));
        assert!(
            cover.bottom() <= frame::over_hints(&f.ctx) + 0.5,
            "{size:?}: {cover:?}"
        );
        assert!(cover.width() >= 90.0, "{size:?}: {cover:?}");
        assert_eq!(f.l.page_scrolled, 0.0, "{size:?}: nothing to scroll for");
        assert_eq!(text_rect(&f, status), at_first, "{size:?}");
    }
}

/// Texts as drawn, each with where its letters start: a line's own height is air over them.
fn letters(f: &Frames) -> Vec<(String, Pos2)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(String, Pos2)>) {
        match shape {
            egui::Shape::Text(text) => out.push((
                text.galley.text().to_owned(),
                text.pos + text.galley.mesh_bounds.min.to_vec2(),
            )),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &f.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// Wherever a remote or a pad leaves a page with a stage, a line of the stage's words is there as long as its
/// letters are clear of the bar's ground and its fade, and gone once they are not. All are back with the
/// page's top. A mouse moves them on beneath the bar.
#[test]
fn a_fixed_bar_cuts_none_of_the_stages_words() {
    use crate::strings::{Lang, with_lang};
    for (size, tv, lang) in [
        (vec2(960.0, 540.0), true, Lang::En),
        (vec2(960.0, 540.0), true, Lang::De),
        (vec2(960.0, 540.0), false, Lang::De),
        (vec2(720.0, 600.0), false, Lang::En),
    ] {
        with_lang(lang, || {
            let what = format!("{size:?}, tv {tv}, {lang:?}");
            let mut f = demo_frames(size);
            f.l.tv = tv;
            f.l.input_source = crate::input_source::InputSource::Remote;
            let pc = f.hosts.list[0].id;
            let games = &f.hosts.list[0].library().expect("a library").games;
            let game = games.iter().find(|g| g.title == "Open World");
            let app = game.expect("the demo's game").app_id;
            f.l.go(Screen::Game { host: pc, app });
            rest(&mut f);
            assert!(!frame::bar_slides(&f.ctx), "{what}: the bar stays");
            let clear = frame::bar_end(&f.ctx) + 16.0;
            let title = rect_of(&f, Id::unique("game-title"));
            let play = rect_of(&f, Id::unique("game-play"));
            let stage: Vec<_> = letters(&f)
                .into_iter()
                .filter(|(_, at)| {
                    (at.x - title.left()).abs() < 20.0
                        && (title.top() - 30.0..play.top()).contains(&at.y)
                })
                .collect();
            assert!(stage.len() >= 3, "{what}: {stage:?}");
            let mut gone = 0;
            for _ in 0..30 {
                wheel(&mut f, (size / 2.0).to_pos2(), -6.0);
                rest(&mut f);
                let down = f.l.page_scrolled;
                if down <= chrome::GROUND_FROM {
                    continue;
                }
                let drawn = letters(&f);
                for (text, at) in &stage {
                    let top = at.y - down;
                    let there = drawn
                        .iter()
                        .any(|(t, at)| t == text && (at.y - top).abs() < 1.0);
                    if (top - clear).abs() > 1.0 {
                        assert_eq!(there, top > clear, "{what}, {down} down: {text:?} at {top}");
                    }
                    gone += usize::from(!there);
                }
            }
            assert!(gone > 0, "{what}: some went beneath the bar");
            if !tv {
                f.l.input_source = crate::input_source::InputSource::None;
                rest(&mut f);
                let (drawn, down) = (letters(&f), f.l.page_scrolled);
                for (text, at) in &stage {
                    let passes =
                        |(t, to): &(String, Pos2)| t == text && (at.y - down - to.y).abs() < 1.0;
                    assert!(drawn.iter().any(passes), "{what}: {text:?} with a mouse");
                }
            }
            wheel(&mut f, (size / 2.0).to_pos2(), 2_000.0);
            rest(&mut f);
            let drawn = letters(&f);
            for line in &stage {
                let back = |(t, at): &(String, Pos2)| *t == line.0 && at.distance(line.1) < 1.0;
                assert!(drawn.iter().any(back), "{what}: {line:?} is back");
            }
        });
    }
}

/// A heading that a TV's button hints would cut is not drawn, and a click where it would be opens nothing. The
/// focus still goes there and draws it, and OK opens it, even right behind the arrow.
#[test]
fn a_heading_that_is_not_drawn_takes_no_click() {
    let on_a_tv = || {
        let mut f = demo_frames(vec2(960.0, 540.0));
        f.l.tv = true;
        f.l.input_source = crate::input_source::InputSource::Remote;
        rest(&mut f);
        f
    };
    let view = Id::unique("home-view");
    let mut clicked = 0;
    for down in (0..48).step_by(4) {
        for button in ["view", "heading"] {
            let mut f = on_a_tv();
            wheel(&mut f, pos2(480.0, 300.0), -(down as f32));
            rest(&mut f);
            let page = frame::page_rect(&f.ctx);
            let Some(at) = f.ctx.read_response(view).map(|view| view.rect) else {
                continue;
            };
            if shows(&f, "Steam") || at.top() + 4.0 >= page.bottom() {
                continue;
            }
            let x = if button == "view" {
                at.center().x
            } else {
                frame::margins(&f.ctx).0 + 20.0
            };
            let blank = pos2(x, (at.top() + page.bottom()) / 2.0);
            f.click_at(blank, egui::PointerButton::Primary);
            rest(&mut f);
            assert!(
                f.l.screen == Screen::Home && f.no_dialog(),
                "{down} down: a click on nothing at {blank:?} opened the {button}"
            );
            clicked += 1;
        }
    }
    assert!(clicked >= 2, "no heading was cut by the hints");

    // The focus goes where the pointer cannot, and what it is on is drawn.
    let mut f = on_a_tv();
    assert!(!shows(&f, "Steam"));
    let heading = |f: &Frames| {
        let key = f.l.focused_key.as_deref().unwrap_or_default();
        key.starts_with("heading:") && !key.contains("recent")
    };
    for _ in 0..8 {
        if heading(&f) {
            break;
        }
        f.press(Key::ArrowDown);
        rest(&mut f);
    }
    assert!(heading(&f) && shows(&f, "Steam"), "{:?}", f.l.focused_key);
    f.press(Key::ArrowUp);
    rest(&mut f);
    f.frame(tap_key(Key::ArrowDown).to_vec());
    f.frame(tap_key(Key::Enter).to_vec());
    f.settle();
    assert!(f.l.screen == Screen::AllGames, "OK right behind the arrow");
}

/// The pointer puts a line around a cover, which art of any brightness shows the same, and no tint on it.
#[test]
fn a_cover_the_pointer_is_on_has_a_line_around_it() {
    let mut f = demo_frames(vec2(1280.0, 800.0));
    rest(&mut f);
    f.press(Key::ArrowDown);
    rest(&mut f);
    let first = rect_of(&f, focused(&f).expect("a cover"));
    let next = first.translate(vec2(first.width() + covers::POSTER_GAP, 0.0));
    let cover = next.with_max_y(next.top() + cover_height(next.width()));
    let around = |f: &Frames, ink: Color32, grown: f32| {
        let place = cover.expand(grown);
        let near = |at: &Rect| (at.min - place.min).length() + (at.max - place.max).length() < 2.0;
        meshes_holding(&f.shapes, ink).iter().any(near)
    };
    assert!(!around(&f, *OUTLINE, 2.0));
    f.frame(vec![egui::Event::PointerMoved(cover.center())]);
    rest(&mut f);
    assert!(around(&f, *OUTLINE, 2.0), "a line right outside the cover");
    assert!(!around(&f, shade::HOVER_FILL_LIFT.get(), 0.0));
}

/// A line that takes two rows breaks near its middle: no last word on a row of its own, in any language.
#[test]
fn a_note_in_two_rows_leaves_no_word_alone() {
    let f = demo_frames(vec2(1280.0, 800.0));
    let mut out = f.ctx.run_ui(egui::RawInput::default(), |ui| {
        for words in [
            "Racing Game is running. Playing this game quits it.",
            "Racing Game läuft und wird beendet, wenn du dieses Spiel startest.",
        ] {
            let line = stage::Line::new(words.to_owned(), *ON_SURFACE).rows(2);
            let one = stage::line_galley(ui, &line, 2_000.0);
            assert_eq!(one.rows.len(), 1);
            for share in [0.62, 0.75, 0.87, 0.97] {
                let width = one.size().x * share;
                // What it was found for is kept: the second time says the same.
                for _ in 0..2 {
                    let set = stage::line_galley(ui, &line, width);
                    assert!(set.rows.len() == 2 && !set.elided && set.size().x <= width + 0.5);
                    let (first, last) = (set.rows[0].size.x, set.rows[1].size.x);
                    assert!(
                        last >= first * 0.6,
                        "{words:?} in {width}: {first} over {last}"
                    );
                }
            }
        }
    });
    out.textures_delta.clear();
}

/// A TV's Home that slides, on an Apple TV with its own way of moving the focus.
fn sliding_home(wide: bool) -> Frames {
    let mut f = on_an_apple_tv();
    f.l.settings.home_wide_cards = wide;
    in_showcase(&mut f);
    settled(&mut f);
    f
}

fn in_showcase(f: &mut Frames) {
    f.l.apple_tv = true;
    f.l.settings.home_layout = crate::config::HomeLayout::Showcase;
}

fn settled(f: &mut Frames) {
    (0..4).for_each(|_| rest(f));
}

/// Opens the page of the game on top, as Open in its options does.
fn opens_page(f: &mut Frames) {
    let hero = f.l.hero.clone().expect("a game");
    f.l.open(Screen::Game {
        host: hero.host,
        app: hero.app,
    });
    settled(f);
    assert!(matches!(f.l.screen, Screen::Game { .. }));
}

fn go(f: &mut Frames, key: Key) -> String {
    f.press(key);
    settled(f);
    f.l.focused_key.clone().unwrap_or_default()
}

/// Down goes from Play to the row of games and on to all of them; Up and Back go the same way back, to the
/// game each was left from.
#[test]
fn a_tvs_home_slides_from_play_to_the_row_to_all_games() {
    for wide in [true, false] {
        slides_down_and_back(wide);
    }
}

fn slides_down_and_back(wide: bool) {
    let mut f = sliding_home(wide);
    let shot = |name: &str| format!("slides-{}{name}", if wide { "wide-" } else { "" });
    let play = "hero-play";
    assert_eq!(f.l.focused_key.as_deref(), Some(play));
    assert_eq!(f.l.page_scrolled, 0.0);
    let last_played = f.l.hero.clone().expect("a game");
    shoot_page(&mut f, &shot("home"));
    // The bar is over Play, the buttons beside it.
    assert_eq!(go(&mut f, Key::ArrowUp), "top-Games");
    assert_eq!(go(&mut f, Key::ArrowDown), play);
    assert_eq!(go(&mut f, Key::ArrowLeft), "hero-star");
    shoot_page(&mut f, &shot("star"));
    assert_eq!(go(&mut f, Key::ArrowRight), play);
    assert_eq!(go(&mut f, Key::ArrowRight), "hero-options");

    let first = go(&mut f, Key::ArrowDown);
    assert!(first.starts_with("mine:"), "{first}");
    let row = f.l.page_scrolled;
    assert_eq!(row, 0.0, "it stands under Play from the start");
    assert_eq!(
        f.l.hero.as_ref(),
        Some(&last_played),
        "the row starts with it"
    );
    shoot_page(&mut f, &shot("row"));
    go(&mut f, Key::ArrowRight);
    let left = go(&mut f, Key::ArrowRight);
    assert!(left.starts_with("mine:") && left != first, "{left}");
    assert_eq!(f.l.page_scrolled, row);
    assert_ne!(f.l.hero.as_ref(), Some(&last_played), "the art follows");
    let in_row = rect_of(&f, focused(&f).expect("a focus")).width();
    shoot_page(&mut f, &shot("row-3"));

    let all = go(&mut f, Key::ArrowDown);
    assert!(all.starts_with("all:game:"), "{all}");
    let width = rect_of(&f, focused(&f).expect("a focus")).width();
    if wide {
        assert!(
            in_row * 4.0 < f.size.x && in_row * 5.0 > f.size.x,
            "{in_row}"
        );
    } else {
        assert!((width - in_row).abs() < 1.0, "{width}, {in_row} in the row");
    }
    let second = f.l.page_scrolled;
    assert!(second >= f.l.slides_row, "{second}");
    go(&mut f, Key::Enter);
    assert!(f.l.cover_play.is_some());
    shoot_page(&mut f, &shot("cover-play"));
    shoot_page(&mut f, &shot("all"));
    go(&mut f, Key::ArrowDown);
    assert!(f.l.page_scrolled > second);
    go(&mut f, Key::ArrowUp);
    assert!((f.l.page_scrolled - second).abs() < 1.0);

    assert_eq!(go(&mut f, Key::ArrowUp), left);
    assert_eq!(f.l.page_scrolled, row);
    let chosen = f.l.hero.clone();
    assert_ne!(chosen.as_ref(), Some(&last_played));
    assert_eq!(go(&mut f, Key::ArrowUp), play);
    assert_eq!(f.l.page_scrolled, 0.0);
    assert_eq!(f.l.hero, chosen, "Play is for the game Up came from");
    shoot_page(&mut f, &shot("home-3"));
    assert_eq!(go(&mut f, Key::ArrowDown), left);
    // Back goes to the game to go on with.
    assert_eq!(go(&mut f, Key::Escape), play);
    assert_eq!(f.l.hero.as_ref(), Some(&last_played));
    assert_eq!(go(&mut f, Key::ArrowDown), first);

    // Back from all games takes the same two steps, and only then leaves.
    go(&mut f, Key::ArrowDown);
    assert!(!f.l.on_first_page());
    assert!(go(&mut f, Key::Escape).starts_with("mine:"));
    assert!(!f.l.on_first_page());
    assert_eq!(go(&mut f, Key::Escape), play);
    assert_eq!(f.l.page_scrolled, 0.0);
    assert!(f.l.on_first_page());
}

/// A wide card shows the small copy of its game's wide art and asks for one that is not here. Its cover stands
/// in only once the game is known to have none.
#[test]
fn a_wide_card_asks_for_its_art_and_falls_back_to_the_cover() {
    let mut f = sliding_home(true);
    let first = go(&mut f, Key::ArrowDown);
    assert!(first.starts_with("mine:"), "{first}");
    let app = HERO_APP;
    let cover = match f.hosts.list[0].art.get(&app) {
        Some(Art::Ready(texture)) => texture.id(),
        _ => panic!("a cover"),
    };
    let row = rect_of(&f, focused(&f).expect("a focus"));
    let shows = |f: &Frames, texture: egui::TextureId| {
        f.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Mesh(mesh) => {
                mesh.texture_id == texture && row.expand(8.0).contains_rect(mesh.calc_bounds())
            }
            _ => false,
        })
    };
    let asks = |commands: &[Command]| {
        let of = |c: &&Command| matches!(c, Command::RequestCardArt { app: a, .. } if *a == app);
        commands.iter().filter(of).count()
    };
    assert!(!shows(&f, cover));

    Arc::make_mut(&mut f.hosts.list[0].card_art.art).remove(&app);
    assert_eq!(asks(&f.frame(Vec::new())), 1);
    assert!(!shows(&f, cover), "its wide art may still come");
    let version = f.hosts.list[0].card_request(app, true).expect("wanted");
    f.hosts.list[0].card_art.begin(app, &version, true);
    assert_eq!(asks(&f.frame(Vec::new())), 0, "asked once");
    Arc::make_mut(&mut f.hosts.list[0].card_art.art).insert(app, Art::Missing);
    assert_eq!(asks(&f.frame(Vec::new())), 0);
    assert!(shows(&f, cover));
    shoot_page(&mut f, "slides-wide-cover");
}

/// Presses `key` and does with a star what the app does before the next frame.
fn press_star(f: &mut Frames, key: Key) {
    let commands = f.frame(crate::ui::tests::tap_key(key).to_vec());
    let stars = commands.into_iter().filter_map(|c| match c {
        Command::ToggleFavourite(star) => Some(star),
        _ => None,
    });
    let stars: Vec<_> = stars.collect();
    assert_eq!(stars.len(), 1, "{key:?}");
    for star in stars {
        f.l.toggle_star(star, &f.hosts.list);
    }
    settled(f);
}

/// The second line of a game's menu, its star.
fn star_from_menu(f: &mut Frames) {
    f.press(Key::F2);
    settled(f);
    f.press(Key::ArrowDown);
    press_star(f, Key::Enter);
}

/// The focused card stands whole in the window and has the focus egui knows of.
fn holds_focus(f: &Frames, key: &str) {
    assert_eq!(f.l.focused_key.as_deref(), Some(key));
    let at = rect_of(f, focused(f).expect("a focus"));
    assert!(at.left() >= 0.0 && at.right() <= f.size.x, "{at:?}");
}

/// A star moves its game up to the last played one at once, and the focus goes along. A game that is in the
/// row only for its star leaves with it, and the focus goes to the next one.
#[test]
fn a_star_moves_a_game_in_the_row_and_the_focus_with_it() {
    for wide in [true, false] {
        let mut f = sliding_home(wide);
        let shot = |name: &str| format!("stars-{}{name}", if wide { "wide-" } else { "" });
        go(&mut f, Key::ArrowDown);
        let plain = f.l.slides_order.clone();
        let row = f.l.page_scrolled;
        assert!(plain.len() > 5, "{plain:?}");
        for _ in 0..4 {
            go(&mut f, Key::ArrowRight);
        }
        holds_focus(&f, &plain[4]);
        star_from_menu(&mut f);
        assert_eq!(f.l.slides_order[..2], [plain[0].clone(), plain[4].clone()]);
        holds_focus(&f, &plain[4]);
        assert_eq!(f.l.page_scrolled, row);
        shoot_page(&mut f, &shot("added"));
        // Delete is the same star's, and sends the game back to where it was.
        press_star(&mut f, Key::Delete);
        assert_eq!(f.l.slides_order, plain);
        holds_focus(&f, &plain[4]);
        assert_eq!(f.l.page_scrolled, row);

        // A game that was never played, from all games.
        let mut in_grid = go(&mut f, Key::ArrowDown);
        let played = |key: &str| plain.contains(&key.replace("all:game:", "mine:"));
        for _ in 0..40 {
            if !played(&in_grid) {
                break;
            }
            let was = in_grid;
            in_grid = go(&mut f, Key::ArrowRight);
            if in_grid == was {
                in_grid = go(&mut f, Key::ArrowDown);
            }
        }
        assert!(!played(&in_grid), "{in_grid}");
        let grid = f.l.page_scrolled;
        star_from_menu(&mut f);
        holds_focus(&f, &in_grid);
        assert_eq!(f.l.page_scrolled, grid);
        shoot_page(&mut f, &shot("grid"));
        let new = in_grid.replace("all:game:", "mine:");
        assert_eq!(f.l.slides_order[1], new);
        while f
            .l
            .focused_key
            .as_deref()
            .is_some_and(|k| k.starts_with("all:game:"))
        {
            go(&mut f, Key::ArrowUp);
        }
        while f.l.focused_key.as_deref() != Some(&plain[0]) {
            go(&mut f, Key::ArrowLeft);
        }
        assert_eq!(go(&mut f, Key::ArrowRight), new);
        shoot_page(&mut f, &shot("row"));
        star_from_menu(&mut f);
        assert_eq!(f.l.slides_order, plain);
        holds_focus(&f, &plain[1]);
        assert_eq!(f.l.page_scrolled, row);
    }
}

/// Back on a Home whose row lost the game it was left from, by its page's star, the next one has the focus.
#[test]
fn a_row_left_from_a_game_that_is_gone_focuses_the_next_one() {
    let mut f = sliding_home(true);
    go(&mut f, Key::ArrowDown);
    let row = f.l.slides_order.clone();
    f.l.slides_order.insert(1, "mine:gone".into());
    f.l.slides_left = Some("mine:gone".into());
    f.l.restore_key = Some("mine:gone".into());
    settled(&mut f);
    holds_focus(&f, &row[1]);
    go(&mut f, Key::ArrowDown);
    assert_eq!(go(&mut f, Key::Escape), row[1]);
}

/// The round Play does what Home's Play does, and the star beside it keeps the game.
#[test]
fn a_sliding_homes_buttons_play_and_star_the_game() {
    let mut f = sliding_home(true);
    go(&mut f, Key::ArrowLeft);
    let starred = f.press(Key::Enter);
    let star =
        |c: &Command| matches!(c, Command::ToggleFavourite(star) if star.app_id == HERO_APP as u32);
    assert!(starred.iter().any(star));
    settled(&mut f);
    go(&mut f, Key::ArrowRight);
    let played = f.press(Key::Enter);
    assert!(played.iter().any(|c| matches!(c, Command::Launch { .. })));
}

/// A game's page of a sliding Home: Play first, what else there is a screen further down, and Back up to Play
/// and then to the game it was opened from.
#[test]
fn a_sliding_homes_game_page_goes_down_to_its_rows_and_back() {
    let mut f = sliding_home(true);
    let play = "hero-play";
    go(&mut f, Key::ArrowDown);
    let from_row = go(&mut f, Key::ArrowRight);
    let row = f.l.page_scrolled;
    shoot_page(&mut f, "page-from-row");
    opens_page(&mut f);
    assert_eq!(f.l.focused_key.as_deref(), Some(play));
    assert_eq!(f.l.page_scrolled, 0.0);
    shoot_page(&mut f, "page-ready");
    assert_eq!(go(&mut f, Key::ArrowUp), "top-Games");
    assert_eq!(go(&mut f, Key::ArrowDown), play);
    assert_eq!(go(&mut f, Key::ArrowLeft), "hero-star");
    assert_eq!(go(&mut f, Key::ArrowRight), play);
    assert_eq!(go(&mut f, Key::ArrowRight), "hero-options");

    // The menu has the arrow keys while it is open.
    go(&mut f, Key::Enter);
    assert!(matches!(f.l.dialog, Dialog::GameMenu { .. }));
    go(&mut f, Key::ArrowDown);
    assert!(matches!(f.l.dialog, Dialog::GameMenu { .. }));
    assert_eq!(f.l.page_scrolled, 0.0);
    shoot_page(&mut f, "page-menu");
    assert_eq!(go(&mut f, Key::Escape), "hero-options");
    assert_eq!(f.l.page_scrolled, 0.0);

    assert_eq!(go(&mut f, Key::ArrowDown), "stream");
    let second = f.l.page_scrolled;
    assert!((second - f.size.y).abs() < 1.0, "{second}");
    for said in ["About", "Genres", "Time to beat", "Everything"] {
        assert!(shows(&f, said), "{said}: {:?}", f.drawn);
    }
    shoot_page(&mut f, "page-rows");
    go(&mut f, Key::Enter);
    assert_eq!(go(&mut f, Key::ArrowDown), "settings");
    shoot_page(&mut f, "page-rows-open");
    let mut was = String::new();
    loop {
        let now = go(&mut f, Key::ArrowDown);
        let at = rect_of(&f, focused(&f).expect("a focus"));
        assert!(frame::page_rect(&f.ctx).contains_rect(at), "{now}: {at:?}");
        if now == was {
            break;
        }
        was = now;
    }
    for _ in 0..12 {
        if f.l.focused_key.as_deref() == Some("stream") {
            break;
        }
        go(&mut f, Key::ArrowUp);
    }
    assert_eq!(f.l.focused_key.as_deref(), Some("stream"));
    assert_eq!(f.l.page_scrolled, second, "the page is whole again");
    assert_eq!(go(&mut f, Key::ArrowUp), play);
    assert_eq!(f.l.page_scrolled, 0.0);

    go(&mut f, Key::ArrowDown);
    assert_eq!(go(&mut f, Key::Escape), play);
    assert_eq!(f.l.page_scrolled, 0.0);
    assert_eq!(go(&mut f, Key::Escape), from_row);
    assert_eq!(f.l.screen, Screen::Home);
    assert_eq!(f.l.page_scrolled, row);

    // The same from all games.
    go(&mut f, Key::ArrowDown);
    go(&mut f, Key::ArrowDown);
    let from_grid = go(&mut f, Key::ArrowRight);
    assert!(from_grid.starts_with("all:game:"), "{from_grid}");
    let grid = f.l.page_scrolled;
    opens_page(&mut f);
    assert_eq!(f.l.focused_key.as_deref(), Some(play));
    shoot_page(&mut f, "page-from-grid");
    assert_eq!(go(&mut f, Key::Escape), from_grid);
    assert!((f.l.page_scrolled - grid).abs() < 1.0);
}

/// Down in a menu that Home's buttons opened stays in the menu.
#[test]
fn a_menu_over_a_sliding_homes_buttons_keeps_the_arrow_keys() {
    let mut f = sliding_home(true);
    go(&mut f, Key::ArrowRight);
    go(&mut f, Key::Enter);
    assert!(matches!(f.l.dialog, Dialog::GameMenu { .. }));
    go(&mut f, Key::ArrowDown);
    assert_eq!(f.l.page_scrolled, 0.0);
    assert_eq!(go(&mut f, Key::Escape), "hero-options");
}

/// The day it was last played, and the monitors of a PC with two beside the star.
#[test]
fn a_sliding_homes_game_page_has_the_monitors_and_the_day() {
    let mut f = sliding_home(true);
    offer_monitors(&mut f, &["LG ULTRAGEAR+", ""]);
    let host = f.hosts.list[0].id;
    let app = HERO_APP as u32;
    let library = f.hosts.list[0].native.library.as_mut().expect("a library");
    for game in &mut Arc::make_mut(library).games {
        game.last_played = Some(home::unix_now() - 40 * 86_400);
    }
    f.l.open(Screen::Game { host, app });
    settled(&mut f);
    assert!(
        shows(&f, "Last played") && shows(&f, "40 days ago"),
        "{:?}",
        f.drawn
    );
    assert_eq!(go(&mut f, Key::ArrowLeft), "hero-star");
    assert_eq!(go(&mut f, Key::ArrowLeft), "hero-monitor");
    shoot_page(&mut f, "page-monitor");
    go(&mut f, Key::Enter);
    assert!(matches!(f.l.dialog, Dialog::MonitorMenu { .. }));
    assert_eq!(go(&mut f, Key::Escape), "hero-monitor");
}

/// The page says what is known of its game and nothing else, resumes one that runs, and has the focus beside
/// Play for one that is not installed.
#[test]
fn a_sliding_homes_game_page_fits_the_state_of_its_game() {
    let mut f = sliding_home(true);
    let host = f.hosts.list[0].id;
    let app = HERO_APP as u32;
    f.l.open(Screen::Game { host, app });
    settled(&mut f);
    assert_eq!(f.l.focused_key.as_deref(), Some("hero-play"));
    for said in [
        "Resume",
        "Play time",
        "Time to beat",
        "Critic rating",
        "Released",
    ] {
        assert!(shows(&f, said), "{said}: {:?}", f.drawn);
    }
    shoot_page(&mut f, "page-running");

    Arc::make_mut(&mut f.hosts.facts).clear();
    settled(&mut f);
    assert!(shows(&f, "Play time"));
    for said in ["Time to beat", "Critic rating"] {
        assert!(!shows(&f, said), "{said}: {:?}", f.drawn);
    }
    shoot_page(&mut f, "page-few-facts");

    f.l.go(Screen::Home);
    settled(&mut f);
    let library = f.hosts.list[0].native.library.as_mut().expect("a library");
    let game = Arc::make_mut(library)
        .games
        .iter_mut()
        .find(|game| game.app_id != app)
        .expect("another game");
    game.installed = Some(false);
    let other = game.app_id;
    f.l.open(Screen::Game { host, app: other });
    settled(&mut f);
    let line = format!("Not installed \u{b7} {}", f.hosts.list[0].display_name());
    assert!(shows(&f, &line), "{:?}", f.drawn);
    assert_eq!(f.l.focused_key.as_deref(), Some("hero-options"));
    shoot_page(&mut f, "page-not-installed");
    assert_eq!(go(&mut f, Key::ArrowDown), "stream");
    assert_eq!(go(&mut f, Key::ArrowUp), "hero-options");
}

/// The start of `app` that the launcher shows, as far as `stage`.
fn start_of(f: &Frames, app: i32, stage: &str) -> ConnectingView {
    ConnectingView {
        app: "Racing Game".into(),
        host: f.hosts.list[0].display_name().to_owned(),
        stage: stage.into(),
        host_id: f.hosts.list[0].id,
        app_id: app,
        notice: None,
        hint: None,
    }
}

/// Where the title and Play's disc stand.
fn title_and_play(f: &Frames, title: &str) -> (Rect, Rect) {
    let named = f
        .shapes
        .iter()
        .rev()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.text() == title => {
                Some(text.visual_bounding_rect()).filter(|rect| rect.height() > 24.0)
            }
            _ => None,
        });
    let discs = meshes_holding(&f.shapes, *MOON);
    (named.expect("a title"), *discs.last().expect("Play"))
}

/// A start leaves the name and Play where they were, OK does nothing more, and Back ends it.
#[test]
fn a_sliding_homes_start_keeps_play_in_place_until_back() {
    for from_page in [false, true] {
        let mut f = sliding_home(true);
        let name = if from_page { "start-page" } else { "start" };
        let host = f.hosts.list[0].id;
        if from_page {
            let app = HERO_APP as u32;
            f.l.open(Screen::Game { host, app });
            settled(&mut f);
        }
        let title = f.l.hero.clone().expect("a game").title;
        let before = title_and_play(&f, &title);
        let played = f.press(Key::Enter);
        assert!(played.iter().any(|c| matches!(c, Command::Launch { .. })));
        let mut launch = start_of(&f, HERO_APP, "Setting up the stream");
        launch.app.clone_from(&title);
        f.connecting = Some(launch.clone());
        f.frame(Vec::new());
        f.frame(Vec::new());
        shoot_page(&mut f, &format!("{name}-turns"));
        settled(&mut f);
        shoot_page(&mut f, name);
        let after = title_and_play(&f, &title);
        assert!((before.0.center() - after.0.center()).length() < 1.0);
        assert!((before.1.center() - after.1.center()).length() < 1.0);
        for said in ["Starting game", "Setting up the stream", "Cancel"] {
            assert!(shows(&f, said), "{said}: {:?}", f.drawn);
        }
        assert!(!shows(&f, "PCs"), "the bar is gone");
        assert!(f.press(Key::Enter).is_empty(), "OK is no Cancel");
        assert!(matches!(
            f.press(Key::Escape).as_slice(),
            [Command::CancelConnect]
        ));
        f.connecting = None;
        settled(&mut f);
        assert_eq!(f.l.focused_key.as_deref(), Some("hero-play"));
        assert!(shows(&f, "PCs"));

        launch.hint = Some(
            "Hold BACK on the remote, or Start + Back on the controller, opens the Control Center."
                .into(),
        );
        f.connecting = Some(launch.clone());
        settled(&mut f);
        shoot_page(&mut f, &format!("{name}-hint"));
        let notice = "Steam Performance Overlay is off; set it to level 1 or higher for smooth VRR under Gamescope.";
        launch.notice = Some(notice.into());
        f.connecting = Some(launch.clone());
        settled(&mut f);
        assert!(shows(&f, notice));
        shoot_page(&mut f, &format!("{name}-notice"));
        f.l.reconnecting = true;
        launch.notice = None;
        launch.stage = "Reconnecting \u{b7} attempt 2 of 5".into();
        f.connecting = Some(launch);
        settled(&mut f);
        for said in ["Connection interrupted", "Stop reconnecting"] {
            assert!(shows(&f, said), "{said}: {:?}", f.drawn);
        }
        shoot_page(&mut f, &format!("{name}-again"));
    }
}

/// A game started from all games gives the focus back to its cover, in the same place on the screen: after
/// the stream, a start that was cancelled and one that failed.
#[test]
fn a_game_started_from_all_games_comes_back_to_its_cover() {
    for end in ["stream", "cancelled", "failed"] {
        let mut f = sliding_home(true);
        go(&mut f, Key::ArrowDown);
        go(&mut f, Key::ArrowDown);
        go(&mut f, Key::ArrowDown);
        let cover = go(&mut f, Key::ArrowRight);
        assert!(cover.starts_with("all:game:"), "{cover}");
        go(&mut f, Key::Enter);
        assert!(f.l.cover_play.is_some());
        let at = f.l.page_scrolled;
        assert!(at > f.l.slides_row);

        let launch = start_of(&f, HERO_APP, "Setting up the stream");
        f.connecting = Some(launch.clone());
        settled(&mut f);
        if end == "cancelled" {
            f.press(Key::Escape);
        }
        f.connecting = None;
        match end {
            "stream" => f.l.refocus(),
            "failed" => {
                f.l.start_failed(launch, "No answer", None);
                settled(&mut f);
                f.press(Key::Escape);
            }
            _ => {}
        }
        settled(&mut f);
        if end == "cancelled" && focused(&f).is_none() {
            f.l.refocus();
            settled(&mut f);
        }
        assert_eq!(f.l.focused_key.as_ref(), Some(&cover), "{end}");
        assert!(focused(&f).is_some(), "{end}");
        let now = f.l.page_scrolled;
        assert!((now - at).abs() < 1.0, "{end}: {now}, was {at}");
        shoot_page(&mut f, &format!("cover-back-{end}"));
        // Play is still on it, so one press goes on with the game, and the remote goes on from there.
        assert!(f.l.cover_play.is_some(), "{end}");
        let next = go(&mut f, Key::ArrowLeft);
        assert!(next.starts_with("all:game:") && next != cover, "{next}");
    }
}

/// A game that has gone from the list meanwhile leaves the focus to Play.
#[test]
fn a_started_game_that_is_gone_leaves_the_focus_to_play() {
    let mut f = sliding_home(true);
    go(&mut f, Key::ArrowDown);
    go(&mut f, Key::ArrowDown);
    f.l.focused_key = Some("all:game:gone".into());
    f.l.refocus();
    settled(&mut f);
    assert_eq!(f.l.focused_key.as_deref(), Some("hero-play"));
    assert_eq!(f.l.page_scrolled, 0.0);
}

/// Without motion the ring stands still, asks for no more frames, and is drawn as far as the start has come.
#[test]
fn a_sliding_homes_start_stands_still_without_motion() {
    let mut f = sliding_home(true);
    f.l.settings.reduce_motion = ReduceMotion::Reduce;
    settled(&mut f);
    f.press(Key::Enter);
    f.connecting = Some(start_of(&f, HERO_APP, "Starting the stream"));
    f.frame(Vec::new());
    f.frame(Vec::new());
    let first = f.shapes.clone();
    settled(&mut f);
    assert_eq!(first.len(), f.shapes.len());
    assert!(first == f.shapes, "nothing moves");
    shoot_page(&mut f, "start-still");
}

/// A start that failed has the way on where Play was, what else there is under it, and Back goes back to Play.
#[test]
fn a_sliding_homes_failed_start_has_the_way_on_in_plays_place() {
    let mut f = sliding_home(true);
    let host = f.hosts.list[0].id;
    let app = HERO_APP as u32;
    f.l.open(Screen::Game { host, app });
    settled(&mut f);
    let launch = start_of(&f, HERO_APP, "");
    let settings = Some(settings_line((3840, 2160, 60, 80_000)));
    let fail = |f: &mut Frames, body: &str| {
        f.l.start_failed(launch.clone(), body, settings.clone());
        settled(f);
    };
    let focus = |f: &Frames| f.ctx.memory(|m| m.focused());
    fail(&mut f, "The PC did not answer in time.");
    for said in [
        "The stream could not start",
        "The PC did not answer in time.",
        "Try again",
        "Details",
    ] {
        assert!(shows(&f, said), "{said}: {:?}", f.drawn);
    }
    assert_eq!(focus(&f), Some(Id::unique("launch-retry")));
    shoot_page(&mut f, "failed");
    f.press(Key::ArrowDown);
    settled(&mut f);
    assert_eq!(focus(&f), Some(Id::unique("launch-details")));
    f.press(Key::Enter);
    settled(&mut f);
    for id in ["launch-settings", "launch-test"] {
        f.press(Key::ArrowDown);
        settled(&mut f);
        assert_eq!(focus(&f), Some(Id::unique(id)));
        let at = rect_of(&f, Id::unique(id));
        assert!(f.ctx.content_rect().contains_rect(at), "{id}: {at:?}");
    }
    shoot_page(&mut f, "failed-details");
    for _ in 0..3 {
        f.press(Key::ArrowUp);
        settled(&mut f);
    }
    assert_eq!(focus(&f), Some(Id::unique("launch-retry")));
    shoot_page(&mut f, "failed-back-up");
    let again = f.press(Key::Enter);
    assert!(again.iter().any(|c| matches!(c, Command::RetryLaunch)));

    fail(
        &mut f,
        &"The PC answered but the stream could not connect to it ".repeat(6),
    );
    shoot_page(&mut f, "failed-long");
    f.press(Key::Escape);
    settled(&mut f);
    assert!(f.no_dialog());
    assert_eq!(f.l.focused_key.as_deref(), Some("hero-play"));
}

/// The name of whichever game has the focus stands in the middle of its art, also without wide art.
#[test]
fn a_tvs_first_screen_names_its_game_in_the_middle() {
    let mut f = on_an_apple_tv();
    in_showcase(&mut f);
    // All but the first have no wide art, and every other one of those no cover either.
    let pc = &mut f.hosts.list[0];
    let apps: Vec<i32> = pc.hero_art.keys().copied().collect();
    for (n, app) in apps.into_iter().filter(|&app| app != HERO_APP).enumerate() {
        Arc::make_mut(&mut pc.hero_art).insert(app, Art::Missing);
        if n % 2 == 0 {
            Arc::make_mut(&mut pc.art).insert(app, Art::Missing);
        }
    }
    rest(&mut f);
    f.press(Key::ArrowDown);
    for n in 0..7 {
        (0..4).for_each(|_| rest(&mut f));
        let name =
            f.l.follow
                .shown
                .clone()
                .or(f.l.hero.clone())
                .expect("a game")
                .title;
        let middles: Vec<f32> = f
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == name => {
                    Some(text.visual_bounding_rect())
                }
                _ => None,
            })
            .filter(|rect| rect.height() > 24.0)
            .map(|rect| rect.center().x)
            .collect();
        // The tile of a game without a cover says its name too.
        let middle = f.size.x / 2.0;
        assert!(
            middles.iter().any(|x| (x - middle).abs() < 4.0),
            "{name}: {middles:?}"
        );
        shoot_page(&mut f, &format!("middle-{n}"));
        f.press(Key::ArrowRight);
    }
}

/// The button hints appear with the first press, and the row already stands over their room.
#[test]
fn a_tvs_row_of_games_stays_put_on_the_first_press() {
    use crate::input_source::InputSource;
    let mut f = on_an_apple_tv();
    in_showcase(&mut f);
    f.l.input_source = InputSource::None;
    (0..4).for_each(|_| rest(&mut f));
    let key = |f: &Frames| f.l.focused_key.clone().unwrap_or_default();
    let first = key(&f);
    assert_eq!(first, "hero-play");
    let before = rect_of(&f, focused(&f).expect("a focus"));
    f.l.input_source = InputSource::Remote;
    f.press(Key::ArrowDown);
    (0..4).for_each(|_| rest(&mut f));
    f.press(Key::ArrowUp);
    (0..4).for_each(|_| rest(&mut f));
    assert_eq!(key(&f), first);
    let after = rect_of(&f, focused(&f).expect("a focus"));
    assert_eq!(before.y_range(), after.y_range());
}

/// At the end of a grid the last two rows show whole, with no empty strip over the button hints.
#[test]
fn a_tv_shows_the_last_two_rows_whole() {
    use crate::config::HomeLayout;
    for (all_games, search) in [(false, false), (true, false), (true, true)] {
        let mut f = on_an_apple_tv();
        let library = Arc::make_mut(f.hosts.list[0].native.library.as_mut().unwrap());
        library.revision = "end".into();
        // One section of installed games.
        let store = library.games.iter().find_map(|game| game.store.clone());
        for (n, game) in library.games.iter_mut().enumerate() {
            game.installed = Some(true);
            game.store = store.clone().map(|store| {
                let id = n.to_string();
                rubylight_native_api::library::Store { id, ..store }
            });
            game.game_id = Some(format!("steam:{n}"));
        }
        f.l.settings.home_layout = HomeLayout::Grid;
        if all_games {
            f.l.search_open = search;
            f.l.go(Screen::AllGames);
        }
        rest(&mut f);
        let mut last = None;
        let mut above = None;
        for _ in 0..20 {
            f.press(Key::ArrowDown);
            rest(&mut f);
            let on = focused(&f);
            if on == last {
                break;
            }
            above = std::mem::replace(&mut last, on);
        }
        let page = frame::page_rect(&f.ctx);
        let (above, last) = (
            rect_of(&f, above.expect("a row")),
            rect_of(&f, last.expect("a row")),
        );
        shoot_page(&mut f, &format!("list-end-{all_games}-{search}"));
        let what = format!("all games {all_games}, search {search}: {above:?} {last:?} {page:?}");
        assert!(above.bottom() < last.top(), "{what}");
        assert!(
            last.height() >= cover_height(last.width()) + Caption::NAME.height() - 1.0,
            "the last cover still has its name after the heading scrolls away: {what}"
        );
        assert!(above.top() >= frame::room_top(&f.ctx), "{what}");
        let air = page.bottom() - last.bottom();
        assert!((air - frame::NAMES_AIR).abs() <= 1.0, "{what}");
        assert_eq!(frame::under_hints(&f.ctx), 0.0, "{what}");
    }
}

/// On a TV the bar goes up with the games and is back at their top.
#[test]
fn a_tvs_bar_scrolls_away_with_the_games() {
    use crate::config::HomeLayout;
    let bar = Id::unique(("nav", "Games"));
    for screen in [Screen::Home, Screen::AllGames] {
        let mut f = on_an_apple_tv();
        f.l.settings.home_layout = HomeLayout::Grid;
        if screen == Screen::AllGames {
            f.l.open(Screen::AllGames);
        }
        rest(&mut f);
        let shown = rect_of(&f, bar);
        assert_eq!(shown.top(), frame::bar_band(&f.ctx).min, "{screen:?}");
        for _ in 0..4 {
            f.press(Key::ArrowDown);
            rest(&mut f);
        }
        shoot_page(&mut f, &format!("bar-gone-{}", screen == Screen::Home));
        assert!(
            rect_of(&f, bar).bottom() < 0.0,
            "{screen:?}: the bar is gone"
        );
        let key = f.l.focused_key.clone();
        f.press(Key::ArrowUp);
        rest(&mut f);
        assert_ne!(f.l.focused_key, key, "{screen:?}");
        assert_ne!(f.l.focused_key.as_deref(), Some("top-Games"), "{screen:?}");
        f.press(Key::ArrowDown);
        rest(&mut f);
        for _ in 0..12 {
            if f.l.focused_key.as_deref() == Some("top-Games") {
                break;
            }
            f.press(Key::ArrowUp);
            rest(&mut f);
        }
        (0..8).for_each(|_| rest(&mut f));
        assert_eq!(f.l.focused_key.as_deref(), Some("top-Games"), "{screen:?}");
        assert!(f.l.page_scrolled < 1.0, "{screen:?}: {}", f.l.page_scrolled);
        assert_eq!(rect_of(&f, bar), shown, "{screen:?}");
    }
}

/// The ring round a heading keeps clear of the covers under it and of what is over it.
#[test]
fn a_headings_focus_ring_touches_nothing() {
    let mut f = on_an_apple_tv();
    rest(&mut f);
    let on_heading = |f: &Frames| {
        let key = f.l.focused_key.as_deref();
        key.is_some_and(|key| key.starts_with("heading:"))
    };
    for _ in 0..8 {
        if on_heading(&f) {
            break;
        }
        f.press(Key::ArrowDown);
        rest(&mut f);
    }
    assert!(on_heading(&f), "{:?}", f.l.focused_key);
    shoot_page(&mut f, "heading-ring");
    let row = rect_of(&f, focused(&f).expect("a focus"));
    let rings = meshes_holding(&f.shapes, shade::FOCUS_RING_COLOR.get());
    let ring = rings
        .iter()
        .find(|ring| ring.contains(row.center()) && ring.height() < row.height() * 1.5)
        .expect("a ring round the heading");
    assert!(
        ring.top() >= row.top() + 4.0 && ring.bottom() <= row.bottom() - 4.0,
        "{ring:?} in {row:?}"
    );
}

/// The focus ring round `id`, once the focus is on it.
fn ring_round(f: &mut Frames, id: Id) -> Rect {
    f.ctx.memory_mut(|m| m.request_focus(id));
    rest(f);
    assert_eq!(focused(f), Some(id));
    let at = rect_of(f, id);
    meshes_holding(&f.shapes, shade::FOCUS_RING_COLOR.get())
        .into_iter()
        .find(|ring| ring.contains(at.center()) && ring.height() < at.height() * 1.5)
        .expect("a ring")
}

/// The ring round the stage's title keeps clear of the words over and under it and of Play.
#[test]
fn the_titles_focus_ring_touches_nothing() {
    for title in ["Hades", "The Witcher 3: Wild Hunt \u{2014} Remastered"] {
        let mut f = on_an_apple_tv();
        let library = Arc::make_mut(f.hosts.list[0].native.library.as_mut().unwrap());
        library.revision = "ring".into();
        let game = library
            .games
            .iter_mut()
            .find(|g| g.app_id == HERO_APP as u32);
        game.unwrap().title = title.into();
        rest(&mut f);
        let ring = ring_round(&mut f, Id::unique("hero-cover"));
        shoot_page(&mut f, &format!("title-ring-{}", title.len()));
        let at = placed(&f);
        assert!(ring.bottom() < at.actions.top(), "{ring:?} {at:?}");
        assert!(ring.top() > frame::bar_band(&f.ctx).max, "{ring:?}");
        let stage = Id::unique("home-stage");
        let mut lines = 0;
        for id in [stage.with("status"), stage.with(("line", 0_usize))] {
            if let Some(line) = f.ctx.read_response(id) {
                lines += 1;
                assert!(!ring.intersects(line.rect), "{ring:?} {:?}", line.rect);
            }
        }
        assert!(lines > 0, "no line by the title");
    }
}

/// The ring round the button that sets how Home looks keeps clear of the covers under it.
#[test]
fn the_view_buttons_focus_ring_touches_nothing() {
    use crate::config::HomeLayout;
    for layout in [HomeLayout::Rows, HomeLayout::Grid, HomeLayout::List] {
        let mut f = on_an_apple_tv();
        f.l.settings.home_layout = layout;
        rest(&mut f);
        for _ in 0..8 {
            if f.ctx.read_response(Id::unique("home-view")).is_some() {
                break;
            }
            f.press(Key::ArrowDown);
            rest(&mut f);
        }
        let id = Id::unique("home-view");
        let ring = ring_round(&mut f, id);
        shoot_page(&mut f, &format!("view-ring-{layout:?}"));
        let row = rect_of(&f, id);
        assert!(
            ring.top() >= row.top() + 4.0 && ring.bottom() <= row.bottom() - 4.0,
            "{layout:?}: {ring:?} in {row:?}"
        );
    }
}

/// On a TV, Back far down the games goes to their top and to Games in the bar. The next one leaves.
#[test]
fn back_on_a_tv_goes_to_the_top_before_it_leaves() {
    for (screen, tv) in [
        (Screen::Home, true),
        (Screen::AllGames, true),
        (Screen::Home, false),
        (Screen::AllGames, false),
    ] {
        let what = format!("{screen:?}, tv {tv}");
        let mut f = home_with_games(80);
        // A TV's Home has a shelf for each store.
        let library = Arc::make_mut(f.hosts.list[0].native.library.as_mut().unwrap());
        library.revision = "r2".into();
        for (n, game) in library.games.iter_mut().enumerate() {
            let store = ["steam", "epic", "gog", "xbox"][n % 4];
            game.store = Some(rubylight_native_api::library::Store {
                source: store.into(),
                id: n.to_string(),
                name: String::new(),
            });
            game.game_id = Some(format!("{store}:{n}"));
        }
        f.size = vec2(960.0, 540.0);
        f.l.tv = tv;
        f.l.settings.home_layout = crate::config::HomeLayout::Grid;
        f.settle();
        if screen == Screen::AllGames {
            f.l.open(Screen::AllGames);
            f.settle();
        }
        for _ in 0..6 {
            pad_press(&mut f, Key::ArrowDown);
            f.settle();
        }
        assert!(f.l.page_scrolled > 100.0, "{what}: {}", f.l.page_scrolled);
        let left = |f: &Frames| match screen {
            Screen::Home => matches!(f.l.dialog, Dialog::ConfirmExit),
            _ => f.l.screen == Screen::Home,
        };
        let back = f.l.controller_key(&f.ctx, Key::Escape);
        f.frame(back);
        if tv {
            assert!(!left(&f), "{what}: the first press stays");
            assert_eq!(f.l.screen, screen, "{what}");
            assert!(f.l.page_scrolled < 1.0, "{what}: {}", f.l.page_scrolled);
            assert_eq!(focused(&f), Some(Id::unique(("nav", "Games"))), "{what}");
            let back = f.l.controller_key(&f.ctx, Key::Escape);
            f.frame(back);
        }
        assert!(left(&f), "{what}: at the top it leaves");
    }
}

/// Artwork itself may have no text. Both grids keep the focused game's name on screen.
#[test]
fn a_tv_names_a_cover_after_the_heading_has_scrolled_away() {
    for pc in [false, true] {
        let mut f = if pc {
            app_grid(80, 0)
        } else {
            home_with_games(80)
        };
        f.size = vec2(960.0, 540.0);
        f.l.tv = true;
        f.l.input_source = crate::input_source::InputSource::Remote;
        let art = demo_art(&f.ctx, 0);
        let Art::Ready(texture) = &art else {
            unreachable!()
        };
        let host = &mut f.hosts.list[0];
        let covers = Arc::make_mut(&mut host.art);
        if pc {
            covers.extend((1..=80).map(|id| (id, art.clone())));
        } else {
            let library = Arc::make_mut(host.native.library.as_mut().unwrap());
            library.revision = "covers".into();
            for entry in &mut library.games {
                entry.artwork.cover = Some("cover".into());
                covers.insert(entry.app_id as i32, art.clone());
            }
            f.l.open(Screen::AllGames);
        }
        rest(&mut f);
        for _ in 0..4 {
            pad_press(&mut f, Key::ArrowDown);
            rest(&mut f);
        }
        let slot = focused_rect(&f);
        assert!(f.l.page_scrolled > 200.0, "pc {pc}: {}", f.l.page_scrolled);
        assert!(
            meshes_drawn(&f).iter().any(|(m, _)| {
                m.texture_id == texture.id() && slot.contains(m.calc_bounds().center())
            }),
            "pc {pc}: the focused cover has art"
        );
        let prefix = if pc { "App " } else { "Game " };
        assert!(
            visible(&f).iter().any(|(name, at)| {
                name.starts_with(prefix)
                    && slot.contains(at.center())
                    && at.top() >= slot.top() + cover_height(slot.width())
                    && at.bottom() <= frame::page_rect(&f.ctx).bottom()
            }),
            "pc {pc}: {slot:?} {:?}",
            visible(&f)
        );
    }
}

/// A PC's list opens at its top while its first line fits there. Under the card of a first pairing it goes down
/// only until that line shows whole, and Up brings it back to the same place.
#[test]
fn a_tv_opens_a_pcs_list_at_its_top() {
    use crate::config::CardSize;
    for size in [CardSize::Small, CardSize::Medium, CardSize::Large] {
        for card in [false, true] {
            let mut f = on_an_apple_tv();
            f.l.settings.home_card_size = size;
            let id = f.hosts.list[0].id;
            f.l.settings.setup_card_host = card.then_some(id);
            f.l.open(Screen::Apps(id));
            rest(&mut f);
            let page = frame::page_rect(&f.ctx);
            let room = page.with_min_y(frame::bar_end(&f.ctx));
            let key = f.l.focused_key.clone();
            let at = rect_of(&f, focused(&f).expect("a focus"));
            let scrolled = f.l.page_scrolled;
            let what = format!("{size:?}, card {card}: {key:?} {at:?} {room:?}, {scrolled}");
            assert!(
                key.as_deref().is_some_and(|key| key.starts_with("app:")),
                "{what}"
            );
            assert!(
                at.top() >= room.top() && at.bottom() <= room.bottom(),
                "{what}"
            );
            let least = (at.bottom() + scrolled - page.bottom()).max(0.0);
            assert!(scrolled <= least + 10.0, "{what}");
            if !card {
                assert!(scrolled < 1.0, "{what}");
            }
            // From a second line of large covers egui's own Up finds the bar first.
            if size == CardSize::Large {
                continue;
            }
            f.press(Key::ArrowDown);
            rest(&mut f);
            assert_ne!(f.l.focused_key, key, "{what}");
            f.press(Key::ArrowUp);
            rest(&mut f);
            assert_eq!(f.l.focused_key, key, "{what}");
            assert!((f.l.page_scrolled - scrolled).abs() < 1.0, "{what}");
        }
    }
}

/// With a controller and Nightjar's own keys under the search, the first line of All games shows whole at every
/// cover size, though the head, the keys and the line are together taller than the room.
#[test]
fn a_tvs_first_line_shows_whole_under_the_on_screen_keys() {
    use crate::config::CardSize;
    for size in [CardSize::Small, CardSize::Medium, CardSize::Large] {
        let mut f = on_an_apple_tv();
        f.l.settings.home_card_size = size;
        f.l.input_source = crate::input_source::InputSource::Pad(crate::glyphs::Style::Xbox);
        f.l.screen_keyboard = false;
        f.l.search_open = true;
        f.l.go(Screen::AllGames);
        rest(&mut f);
        assert_eq!(f.l.focused_key.as_deref(), Some("search-pad"), "{size:?}");
        let on_game = |f: &Frames| {
            let key = f.l.focused_key.as_deref();
            key.is_some_and(|key| key.starts_with("game:"))
        };
        for _ in 0..12 {
            if on_game(&f) {
                break;
            }
            f.press(Key::ArrowDown);
            rest(&mut f);
        }
        assert!(on_game(&f), "{size:?}: {:?}", f.l.focused_key);
        let at = rect_of(&f, focused(&f).expect("a focus"));
        let room = frame::page_rect(&f.ctx).with_min_y(frame::room_top(&f.ctx));
        assert!(
            at.top() >= room.top() && at.bottom() <= room.bottom(),
            "{size:?}: {at:?} is cut by {room:?}"
        );
    }
}

/// Presses the View menu's row that says `label`.
fn choose(f: &mut Frames, label: &str) -> Vec<Command> {
    let row = f.placed.iter().rev().find(|(t, ..)| t == label);
    let at = row.map(|p| p.1.center()).expect(label);
    let commands = f.click_at(at, egui::PointerButton::Primary);
    settled(f);
    commands
}

/// Showcase is chosen in View like any layout, and left the same way: its own View button is in the bar. The
/// focus stays on the button either way.
#[test]
fn showcase_is_chosen_and_left_in_view() {
    use crate::config::HomeLayout;
    let mut f = on_an_apple_tv();
    f.l.apple_tv = true;
    settled(&mut f);
    assert_eq!(f.l.settings.home_layout, HomeLayout::Rows);
    let bar_view = Id::unique("top-view");
    assert!(f.ctx.read_response(bar_view).is_none());
    f.l.restore_key = Some("home-view".into());
    settled(&mut f);
    f.press(Key::Enter);
    settled(&mut f);
    let commands = choose(&mut f, "Layout");
    assert!(commands.iter().any(|c| matches!(c, Command::SaveSettings)));
    assert_eq!(f.l.settings.home_layout, HomeLayout::Showcase);
    assert_eq!(f.l.page_scrolled, 0.0);
    assert!(f.l.slides_row > 0.0);
    assert!(shows(&f, "Wide cards") && !shows(&f, "Group by"));
    shoot_page(&mut f, "showcase-view");
    choose(&mut f, "Your games");
    assert!(!f.l.settings.home_wide_cards && shows(&f, "Covers"));
    assert_eq!(go(&mut f, Key::Escape), "top-view");
    shoot_page(&mut f, "showcase-bar");

    // From the bar down to Play and back.
    assert!(go(&mut f, Key::ArrowDown).starts_with("hero-"));
    f.ctx.memory_mut(|m| m.request_focus(bar_view));
    settled(&mut f);
    f.press(Key::Enter);
    settled(&mut f);
    choose(&mut f, "Layout");
    assert_eq!(f.l.settings.home_layout, HomeLayout::Grid);
    assert_eq!(f.l.slides_row, 0.0);
    assert!(shows(&f, "Group by"));
    assert_eq!(go(&mut f, Key::Escape), "home-view");
    assert!(f.ctx.read_response(bar_view).is_none());
}

/// Settings that come from another device leave an LG TV with Rows.
#[test]
fn an_lg_tv_has_no_showcase() {
    use crate::config::HomeLayout;
    let mut f = on_an_apple_tv();
    in_showcase(&mut f);
    f.l.apple_tv = false;
    settled(&mut f);
    assert_eq!(f.l.home_layout(), HomeLayout::Rows);
    assert_eq!(f.l.slides_row, 0.0);
    assert!(!HomeLayout::offered(false).contains(&HomeLayout::Showcase));
    assert!(HomeLayout::offered(true).contains(&HomeLayout::Showcase));
}

/// All games of Showcase are in the order View says.
#[test]
fn showcase_sorts_all_games_as_view_says() {
    use crate::config::HomeOrder;
    let mut f = sliding_home(true);
    let mut first = |order| {
        f.l.settings.home_order = order;
        go(&mut f, Key::ArrowDown);
        let game = go(&mut f, Key::ArrowDown);
        go(&mut f, Key::ArrowUp);
        go(&mut f, Key::ArrowUp);
        assert!(game.starts_with("all:game:"), "{game}");
        game
    };
    assert_ne!(first(HomeOrder::Ascending), first(HomeOrder::Descending));
}

fn showcase_tip() -> crate::ui::home::tip::TipView {
    use crate::ui::home::tip::{TipSays, TipView};
    use rubylight_native_api::advice::{Change, Codec};
    let (from, to) = (Codec::Av1, Codec::Hevc);
    TipView::new("Desk".into(), TipSays::Done(Change::Codec { from, to }))
}

fn asks_to_pair(f: &mut Frames) {
    use crate::ui::tests::harness::{approving_frames, tv_request};
    let native = &mut f.hosts.list[0].native;
    native.pairing_requests = vec![tv_request("a1")];
    native.capabilities = approving_frames(true).hosts.list[0]
        .native
        .capabilities
        .clone();
    assert!(!f.hosts.list[0].waiting_to_pair().is_empty());
}

/// The longest tip still leaves the name under the bar and its own words over the window's end.
#[test]
fn showcase_has_room_for_a_long_tip() {
    use crate::ui::home::tip::{TipSays, TipView};
    use rubylight_native_api::advice::{Change, Kind};
    let mut finding = crate::ui::tests::tip_tests::finding();
    (finding.kind, finding.change) = (Kind::Router, Change::Router);
    let mut f = sliding_home(true);
    f.l.tip = Some(TipView::new(
        "Desk".into(),
        TipSays::Finding(Box::new(finding)),
    ));
    settled(&mut f);
    shoot_page(&mut f, "showcase-tip-long");
    let line = |f: &Frames, text: &str| f.placed.iter().find(|(t, ..)| t == text).map(|p| p.1);
    let status = line(&f, "Running on Living Room PC").expect("the line over the name");
    assert!(status.top() >= 24.0, "{status:?}");
    assert_eq!(go(&mut f, Key::ArrowDown), "tip-main");
    let at = rect_of(&f, focused(&f).expect("a focus"));
    assert!(at.bottom() <= f.size.y - 30.0, "{at:?}");
}

/// What a PC has to say stands under Play on Showcase's first screen: Down stops there on the way to the
/// games, and answering brings the row back.
#[test]
fn showcase_has_its_notes_between_play_and_the_games() {
    let play = "hero-play";
    for (name, key) in [
        ("tip", "tip-main"),
        ("setup", "setup-card-dismiss"),
        ("pairing", "pairing-banner"),
    ] {
        let mut f = sliding_home(true);
        let without = f.l.slides_row;
        let id = f.l.hero.as_ref().expect("a game").host;
        match name {
            "tip" => f.l.tip = Some(showcase_tip()),
            "setup" => f.l.settings.setup_card_host = Some(id),
            _ => {
                asks_to_pair(&mut f);
            }
        }
        settled(&mut f);
        assert_eq!(f.l.focused_key.as_deref(), Some(play), "{name}");
        shoot_page(&mut f, &format!("showcase-{name}"));
        let foot = rect_of(&f, Id::unique(play)).bottom();

        assert_eq!(go(&mut f, Key::ArrowDown), key);
        assert_eq!(f.l.page_scrolled, 0.0, "{name}");
        let at = rect_of(&f, focused(&f).expect("a focus"));
        assert!(
            at.top() > foot && at.bottom() <= f.size.y - 30.0,
            "{name}: {at:?}"
        );
        assert_eq!(go(&mut f, Key::ArrowUp), play, "{name}");
        go(&mut f, Key::ArrowDown);
        assert!(go(&mut f, Key::ArrowDown).starts_with("mine:"), "{name}");
        let row = f.l.page_scrolled;
        assert!(row > 0.0 && row <= f.l.slides_row, "{name}: {row}");
        shoot_page(&mut f, &format!("showcase-{name}-row"));
        assert_eq!(go(&mut f, Key::ArrowUp), play, "{name}");
        assert_eq!(f.l.page_scrolled, 0.0, "{name}");

        if name == "setup" {
            go(&mut f, Key::ArrowDown);
            assert_eq!(go(&mut f, Key::Enter), play);
            assert_eq!(f.l.slides_row, without);
        }
    }
}

/// High contrast has plain ground under the hints, where nothing of the page shows: the notes end over it.
#[test]
fn showcase_keeps_its_notes_whole_in_high_contrast() {
    let mut f = sliding_home(true);
    f.l.settings.high_contrast = true;
    f.l.tip = Some(showcase_tip());
    settled(&mut f);
    assert_eq!(go(&mut f, Key::ArrowDown), "tip-main");
    assert_eq!(f.l.page_scrolled, 0.0);
    shoot_page(&mut f, "showcase-tip-high-contrast");
}

/// A device that asks to pair while the player is at the games moves nothing there.
#[test]
fn a_note_that_comes_while_at_the_games_waits_for_the_first_screen() {
    let mut f = sliding_home(true);
    go(&mut f, Key::ArrowDown);
    let (row, scrolled) = (f.l.slides_row, f.l.page_scrolled);
    asks_to_pair(&mut f);
    settled(&mut f);
    assert_eq!((f.l.slides_row, f.l.page_scrolled), (row, scrolled));
    assert!(!shows(&f, "TV wants to pair"));
    assert_eq!(go(&mut f, Key::ArrowUp), "hero-play");
    assert!(shows(&f, "TV wants to pair"), "{:?}", f.drawn);
}

/// Showcase's bar is over the window's top until Up from Play brings it, on Home and on a game's page. Down and
/// Back send it off again; a menu opened there keeps it.
#[test]
fn showcases_bar_comes_when_the_focus_goes_up_to_it() {
    let bar = Id::unique(("nav", "Games"));
    let play = "hero-play";
    for page in [false, true] {
        let mut f = sliding_home(true);
        let hidden = |f: &Frames| rect_of(f, bar).bottom() < 0.0;
        if page {
            go(&mut f, Key::ArrowDown);
            opens_page(&mut f);
        }
        assert_eq!(f.l.focused_key.as_deref(), Some(play));
        assert!(hidden(&f), "{page}");
        shoot_page(&mut f, &format!("bar-hidden-{page}"));

        assert_eq!(go(&mut f, Key::ArrowUp), "top-Games");
        assert_eq!(rect_of(&f, bar).top(), frame::bar_band(&f.ctx).min);
        shoot_page(&mut f, &format!("bar-shown-{page}"));
        assert!(go(&mut f, Key::ArrowRight).starts_with("top-"));
        assert!(!hidden(&f));
        assert_eq!(go(&mut f, Key::ArrowDown), play);
        assert!(hidden(&f), "{page}: Down");

        go(&mut f, Key::ArrowUp);
        assert!(!f.l.on_first_page(), "{page}: Back stays in the app");
        assert_eq!(go(&mut f, Key::Escape), play);
        assert!(hidden(&f), "{page}: Back");
        assert_eq!(f.l.on_first_page(), !page);

        f.l.restore_key = Some("top-pc".into());
        settled(&mut f);
        go(&mut f, Key::Enter);
        assert!(!matches!(f.l.dialog, Dialog::None));
        assert!(!hidden(&f), "{page}: a menu");
        assert_eq!(go(&mut f, Key::Escape), "top-pc");
        go(&mut f, Key::ArrowDown);
        for _ in 0..2 {
            go(&mut f, Key::ArrowDown);
            assert!(hidden(&f), "{page}: further down");
        }
        shoot_page(&mut f, &format!("bar-hidden-down-{page}"));
    }
}

/// Every other page keeps its bar.
#[test]
fn the_bar_stays_on_pages_beside_showcase() {
    let mut f = sliding_home(true);
    for screen in [Screen::Hosts, Screen::Settings] {
        f.l.open(screen);
        settled(&mut f);
        let bar = rect_of(&f, Id::unique(("nav", "Games")));
        assert_eq!(bar.top(), frame::bar_band(&f.ctx).min);
    }
}

/// Puts what stands at `n` of the row in Steam's favourites, as its PC says it. Its name in the row.
pub(super) fn steam_favourite(f: &mut Frames, n: usize) -> String {
    let key = f.l.slides_order[n].clone();
    let sources: Vec<_> = f.hosts.list.iter().map(console::Source::of).collect();
    let library = f.l.library.get(&sources, &[]);
    let entry = library
        .shown()
        .iter()
        .find(|e| key == format!("mine:{}", e.key));
    let (host, app) = entry.map(|e| (e.best().host, e.best().app_id)).expect("it");
    let pc = f.hosts.list.iter_mut().find(|h| h.id == host);
    let pc = pc.expect("a PC");
    let games = &pc.library().expect("games").games;
    let id = games
        .iter()
        .find(|g| g.app_id == app)
        .map(|g| &g.install_id);
    let id = id.expect("the game").clone();
    let names = vec!["Co-op".to_owned(), "Favorites".to_owned()];
    Arc::make_mut(&mut pc.native.collections).insert(id, names);
    settled(f);
    key
}

fn no_steam_favourites(f: &mut Frames) {
    for host in &mut f.hosts.list {
        host.native.collections = Arc::default();
    }
    settled(f);
}

/// Steam's favourites follow the last played game like the ones starred here, come and go as the PC says, and
/// are never in the list this device keeps.
#[test]
fn steams_favourites_stand_with_the_starred_games() {
    let mut f = sliding_home(true);
    go(&mut f, Key::ArrowDown);
    let plain = f.l.slides_order.clone();
    let steam = steam_favourite(&mut f, 4);
    assert_eq!(f.l.slides_order[..2], [plain[0].clone(), steam.clone()]);
    assert!(f.l.favourites.is_empty());
    shoot_page(&mut f, "steam-favourite");

    // The PC cannot read them for a while.
    no_steam_favourites(&mut f);
    assert_eq!(f.l.slides_order, plain);
    steam_favourite(&mut f, 4);
    assert_eq!(f.l.slides_order[1], steam);

    // The switch.
    f.l.settings.steam_favourites = false;
    settled(&mut f);
    assert_eq!(f.l.slides_order, plain);
}

/// One of Steam's favourites changes in Steam alone: its menu says so, and neither that nor Delete does a thing.
#[test]
fn a_steam_favourite_is_changed_in_steam_only() {
    let mut f = sliding_home(true);
    go(&mut f, Key::ArrowDown);
    let steam = steam_favourite(&mut f, 4);
    let order = f.l.slides_order.clone();
    while f.l.focused_key.as_deref() != Some(&steam) {
        assert_ne!(go(&mut f, Key::ArrowRight), *order.last().unwrap());
    }
    holds_focus(&f, &steam);
    // Beside its Play stands no button for it.
    assert_eq!(go(&mut f, Key::ArrowUp), "hero-play");
    assert_eq!(go(&mut f, Key::ArrowLeft), "hero-play");
    assert!(f.ctx.read_response(Id::unique("hero-star")).is_none());
    shoot_page(&mut f, "steam-favourite-top");
    assert_eq!(go(&mut f, Key::ArrowDown), steam);
    press_star(&mut f, Key::Delete);
    assert!(f.l.toast.take().is_some());
    f.press(Key::F2);
    settled(&mut f);
    assert!(shows(&f, "Favourite in Steam"), "{:?}", f.drawn);
    assert!(!shows(&f, "Remove from favourites") && !shows(&f, "Add to favourites"));
    shoot_page(&mut f, "steam-favourite-menu");
    f.press(Key::ArrowDown);
    press_star(&mut f, Key::Enter);
    let said = f.l.toast.as_ref().expect("a word on it");
    assert!(said.0.contains("in Steam on your PC"), "{}", said.0);
    shoot_page(&mut f, "steam-favourite-said");
    assert_eq!(f.l.slides_order, order);
    assert!(f.l.favourites.is_empty());

    // With the switch off a star is this device's own, as ever.
    f.l.settings.steam_favourites = false;
    settled(&mut f);
    star_from_menu(&mut f);
    assert_eq!(f.l.favourites.len(), 1);
    assert_eq!(f.l.slides_order[1], steam);
}

/// Every other layout and device has the favourites starred on it, and no more.
#[test]
fn only_showcase_takes_steams_favourites() {
    let mut f = sliding_home(true);
    steam_favourite(&mut f, 4);
    let stars = |f: &Frames| {
        let sources: Vec<_> = f.hosts.list.iter().map(console::Source::of).collect();
        f.l.stars(&sources).len()
    };
    assert_eq!(stars(&f), 1);
    f.l.apple_tv = false;
    assert_eq!(stars(&f), 0);
    f.l.apple_tv = true;
    for layout in crate::config::HomeLayout::offered(false) {
        f.l.settings.home_layout = *layout;
        assert_eq!(stars(&f), 0, "{layout:?}");
    }
}

#[test]
fn showcases_view_switches_steams_favourites() {
    let mut f = sliding_home(true);
    f.l.restore_key = Some("top-view".into());
    settled(&mut f);
    f.press(Key::Enter);
    settled(&mut f);
    shoot_page(&mut f, "steam-favourites-view");
    let commands = choose(&mut f, "Steam favourites");
    assert!(commands.iter().any(|c| matches!(c, Command::SaveSettings)));
    assert!(!f.l.settings.steam_favourites);
    choose(&mut f, "Card size");
    assert!(!f.l.settings.steam_favourites);
}

/// Up from a game starts that one, also before the art has turned to it.
#[test]
fn up_from_a_game_of_the_row_plays_that_one() {
    let mut f = sliding_home(true);
    go(&mut f, Key::ArrowDown);
    let last_played = f.l.hero.clone();
    f.press(Key::ArrowRight);
    f.press(Key::ArrowUp);
    settled(&mut f);
    assert_eq!(f.l.focused_key.as_deref(), Some("hero-play"));
    let chosen = f.l.hero.clone().expect("a game");
    assert_ne!(Some(&chosen), last_played.as_ref());
    assert!(shows(&f, &chosen.title));
    // The bar and its way back leave it there.
    go(&mut f, Key::ArrowUp);
    go(&mut f, Key::ArrowDown);
    assert_eq!(f.l.hero.as_ref(), Some(&chosen));
    f.press(Key::ArrowLeft);
    settled(&mut f);
    let commands = f.press(Key::Enter);
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, Command::ToggleFavourite(star) if star.app_id == chosen.app))
    );
}

/// Nightjar's mark is at the top left of the first screen without the bar, and at the same place with it.
#[test]
fn the_logo_stays_while_the_bar_comes_and_goes() {
    let mut f = sliding_home(true);
    let mark = |f: &Frames| {
        let logo = f.l.logo.as_ref().expect("the logo").id();
        f.shapes.iter().find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(r) => (r.brush.as_ref()?.fill_texture_id == logo
                && r.fill != egui::Color32::TRANSPARENT)
                .then_some(r.rect),
            egui::Shape::Mesh(m) => (m.texture_id == logo
                && m.vertices.iter().any(|v| v.color.a() > 0))
            .then(|| m.calc_bounds()),
            _ => None,
        })
    };
    let alone = mark(&f).expect("the logo");
    assert!(alone.top() > 0.0 && alone.right() < f.size.x / 4.0);
    go(&mut f, Key::ArrowUp);
    assert_eq!(mark(&f), Some(alone));
    go(&mut f, Key::ArrowDown);
    go(&mut f, Key::ArrowDown);
    assert_eq!(mark(&f), Some(alone), "the row stands under it");
    go(&mut f, Key::ArrowDown);
    assert_eq!(mark(&f), None, "it went with the page");
}

/// Play for another game than the one that runs asks before that one is quit.
#[test]
fn play_on_home_asks_before_it_quits_another_game() {
    let mut f = sliding_home(true);
    let runs = f.l.hero.clone().expect("a game");
    let pc = f.hosts.list.iter_mut().find(|h| h.id == runs.host);
    let pc = pc.expect("its PC");
    pc.info = Some(answer(true, runs.app as i32));
    assert!(!pc.confirms_replacement(), "this device asks");
    settled(&mut f);
    go(&mut f, Key::ArrowDown);
    go(&mut f, Key::ArrowRight);
    assert_eq!(go(&mut f, Key::ArrowUp), "hero-play");
    let chosen = f.l.hero.clone().expect("a game");
    assert!(chosen.host == runs.host && chosen.app != runs.app);
    let commands = f.press(Key::Enter);
    assert!(!commands.iter().any(|c| matches!(c, Command::Launch { .. })));
    assert!(matches!(
        &f.l.dialog,
        Dialog::ConfirmQuit { start: Some((_, title)), .. } if *title == chosen.title
    ));
}

/// Quit game is on the page of the game that runs, asks first, and leaves the focus to Play when it goes.
#[test]
fn quit_game_beside_play_asks_first() {
    let mut f = sliding_home(true);
    let there = |f: &Frames| f.ctx.read_response(Id::unique("hero-quit")).is_some();
    assert!(!there(&f), "not on Home");
    let host = f.hosts.list[0].id;
    let app = HERO_APP as u32;
    f.l.open(Screen::Game { host, app });
    settled(&mut f);
    assert_eq!(f.l.focused_key.as_deref(), Some("hero-play"));
    assert_eq!(go(&mut f, Key::ArrowRight), "hero-options");
    assert_eq!(go(&mut f, Key::ArrowRight), "hero-quit");
    assert!(shows(&f, "Quit game"));
    shoot_page(&mut f, "page-quit");
    let commands = f.press(Key::Enter);
    settled(&mut f);
    // The page may still ask for the game's facts.
    let ends = |c: &Command| {
        matches!(
            c,
            Command::QuitApp { .. }
                | Command::CloseGame(_)
                | Command::ControlAction { .. }
                | Command::QuitAndLaunch { .. }
        )
    };
    assert!(!commands.iter().any(ends), "nothing before the answer");
    assert!(matches!(
        f.l.dialog,
        Dialog::ConfirmQuit { start: None, .. } | Dialog::ConfirmClose { .. }
    ));
    shoot_page(&mut f, "page-quit-asks");
    assert_eq!(go(&mut f, Key::Escape), "hero-quit");
    assert!(matches!(f.l.dialog, Dialog::None));

    // Yes quits it, and there is nothing to quit any more.
    f.press(Key::Enter);
    settled(&mut f);
    let commands = choose(&mut f, "Quit game");
    assert!(commands.iter().any(ends));
    f.hosts.list[0].native.acting = true;
    settled(&mut f);
    assert!(!there(&f));
    assert_eq!(f.l.focused_key.as_deref(), Some("hero-play"));
    f.hosts.list[0].native.acting = false;

    let library = f.hosts.list[0].library().expect("games");
    let other = library.games.iter().find(|game| game.app_id != app);
    let other = other.expect("another game").app_id;
    f.l.go(Screen::Home);
    settled(&mut f);
    f.l.open(Screen::Game { host, app: other });
    settled(&mut f);
    assert!(!there(&f), "it does not run");
}

/// The Top Shelf has Your games when the player says so, in their order and without the hidden ones, and
/// only from Showcase.
#[test]
fn the_top_shelf_can_have_your_games() {
    let mut f = sliding_home(true);
    go(&mut f, Key::ArrowDown);
    steam_favourite(&mut f, 4);
    assert_eq!(f.l.shelf_row(&f.hosts.list), None, "the last played ones");
    f.l.settings.top_shelf_your_games = true;
    let names = |f: &Frames| -> Vec<String> {
        let sources: Vec<_> = f.hosts.list.iter().map(console::Source::of).collect();
        let library = f.l.library.get(&sources, &f.l.hidden_games);
        let row = f.l.shelf_row(&f.hosts.list).expect("Your games");
        let entries = row.iter().map(|&(host, app)| {
            let entry = library.shown_entry_for(host, app).expect("a shown game");
            format!("mine:{}", entry.key)
        });
        entries.collect()
    };
    assert_eq!(names(&f), f.l.slides_order);
    assert!(f.l.slides_order.len() > 4);

    let (host, app) = f.l.shelf_row(&f.hosts.list).expect("Your games")[1];
    let sources: Vec<_> = f.hosts.list.iter().map(console::Source::of).collect();
    let hide = console::favourite_for(&sources, host, app).expect("the game");
    f.l.hidden_games.push(hide);
    let row = f.l.shelf_row(&f.hosts.list).expect("Your games");
    assert!(!row.contains(&(host, app)));
    settled(&mut f);
    assert_eq!(names(&f), f.l.slides_order);

    f.l.settings.home_layout = crate::config::HomeLayout::Rows;
    assert_eq!(f.l.shelf_row(&f.hosts.list), None);
}

#[test]
fn showcases_view_picks_the_top_shelfs_games() {
    let mut f = sliding_home(true);
    let open = |f: &mut Frames| {
        f.l.restore_key = Some("top-view".into());
        settled(f);
        f.press(Key::Enter);
        settled(f);
    };
    f.l.settings.games_outside = false;
    open(&mut f);
    assert!(!shows(&f, "Top Shelf"), "nothing shows outside Nightjar");
    f.l.settings.games_outside = true;
    settled(&mut f);
    shoot_page(&mut f, "top-shelf-view");
    let commands = choose(&mut f, "Top Shelf");
    assert!(commands.iter().any(|c| matches!(c, Command::SaveSettings)));
    assert!(f.l.settings.top_shelf_your_games && f.l.settings.steam_favourites);
}

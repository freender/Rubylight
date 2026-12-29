//! Showcase but on a TV: the game to play stays on top with its art, name and Play while the games scroll under
//! it. A press on a game puts that one on top. The top shrinks to a slim bar on the way down, and is one from
//! the start in a low window.

use super::slides::{self, Lead, PLAY_OVER, PLAY_SIZE, Seats, WORD_GAP};
use super::*;

/// Play, and the buttons beside it, in the slim bar.
const SLIM_PLAY: f32 = 52.0;
const SLIM_SIDE: f32 = 44.0;
const SLIM_GAP: f32 = 8.0;
/// What the slim bar has under the row with the PC and Search.
const SLIM_H: f32 = 68.0;
/// Between the word under Play and the end of the top.
const FOOT: f32 = 6.0;
/// Under the row, and how much of the next heading shows that there is more.
const ROW_FOOT: f32 = 14.0;
const PEEK: f32 = 40.0;
/// The room for the name over Play, and for the line under it, which a low window goes without.
const NAME_ROOM: f32 = 74.0;
const LINE_ROOM: f32 = 28.0;

impl Launcher {
    /// Whether Home keeps its game on top.
    pub(in crate::ui) fn pins_game(&self, ctx: &egui::Context) -> bool {
        !self.tv
            && self.showcase()
            && self.screen == Screen::Home
            && self.work_host.is_none()
            && safe_area::duo(ctx).is_none()
    }

    /// A press on a game of such a Home puts it on top; one with a key goes on to Play. False where it opens the
    /// game's page.
    pub(super) fn puts_on_top(&mut self, ctx: &egui::Context, item: &CoverItem<'_>) -> bool {
        let puts = self.on_top.is_some() && self.pins_game(ctx);
        if puts {
            self.follow = Follow::on(Hero {
                host: item.host,
                app: item.app,
                title: item.title.to_owned(),
            });
            if self.input_source != crate::input_source::InputSource::None {
                self.pinned_from = Some(item.key.clone());
                self.slides_play = true;
                self.slides_buttons();
            }
            ctx.request_repaint();
        }
        puts
    }

    pub(super) fn pinned_home(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        sources: &[Source<'_>],
        data: &HomeData,
        commands: &mut Vec<Command>,
    ) {
        let ctx = ui.ctx().clone();
        let window = ctx.content_rect();
        let top = ui.cursor().top();
        let scrolled = (window.top() - top).max(0.0);
        let hero = data.hero.as_ref().expect("home_slides saw one");
        let mut lead = self.lead(ui, view, sources, data, commands);

        let entries = data.library.shown();
        let sorted = cached_home_rows(
            &ctx,
            &data.library,
            sources,
            &self.settings,
            HomeGroup::None,
            &self.recents,
        );
        let sorted = sorted.rows.iter().flat_map(|row| &row.game_indices);
        let sorted: Vec<&console::Entry> = sorted.map(|&n| &entries[n]).collect();
        let stars = slides::starred_games(data);
        let mine = slides::my_games(data, &stars);
        self.keep_row_focus(ui, &mine);
        let caption = Caption::for_row(mine.iter().map(|item| item.badge));
        let wide = self.settings.home_wide_cards;
        let size = if wide {
            let width = slides::wide_width(&ctx, ui.available_width());
            vec2(width, wide_height(width))
        } else {
            let width = CoverGrid::on(ui, self.grid_cover(&ctx)).width;
            vec2(width, cover_height(width) + caption.height())
        };

        // The top takes what the row leaves of the window.
        let slim = frame::bar_end(&ctx) + SLIM_H;
        let row = shelves::HEAD_H + size.y + ROW_FOOT;
        let room = frame::page_rect(&ctx).height() - row - PEEK;
        let under = PLAY_OVER + PLAY_SIZE + WORD_GAP + t::TYPE_BODY_LINE + FOOT;
        let least = frame::bar_end(&ctx) + NAME_ROOM + under;
        if room < least + LINE_ROOM
            && let Some(lead) = lead.as_mut().filter(|lead| !lead.problem)
        {
            lead.lines.clear();
        }
        // A window held sideways is too low for it.
        let low = frame::Form::of(&ctx) == frame::Form::Handheld;
        let whole = if low { slim } else { room.max(least) };
        self.slides_row = (whole - slim).max(1.0);
        let shut = if low {
            1.0
        } else {
            (scrolled / self.slides_row).clamp(0.0, 1.0)
        };
        let shown = slides::game_key(data, hero.host, hero.app);
        self.on_top = Some(shown.clone());

        let before = self.focused_key.clone();
        let on = |key: &Option<String>, part: &str| {
            key.as_deref().is_some_and(|key| key.starts_with(part))
        };
        let below = mine.iter().find(|item| item.game == shown);
        let below = below.or(mine.first()).map(|item| item.key.clone());
        // Down goes back to the game that was put on top, also one of all games.
        let from = self.pinned_from.take_if(|_| on(&before, slides::HERO));
        let below = from.clone().or(below);
        self.bar_moves(ui);
        if on(&before, slides::HERO) && self.slides_go(ui, Key::ArrowDown) {
            self.restore_key = below;
        } else if on(&before, slides::HERO) {
            self.pinned_from = from;
        } else if on(&before, slides::MINE) && self.slides_go(ui, Key::ArrowUp) {
            self.follow.turn();
            self.slides_buttons();
        }

        ui.add_space(whole);
        self.home_notes(ui, view, commands);
        slides::heading(ui, tr("Your games"), None);
        let mut pinned = vec![0];
        for key in [&self.restore_key, &self.focused_key, &self.slides_left] {
            let at = key
                .as_ref()
                .and_then(|key| mine.iter().position(|i| i.key == *key));
            push_pinned_row(&mut pinned, at);
        }
        let id = Id::unique("home-slides-row");
        shelves::row_of_covers(ui, id, mine.len(), size, &pinned, |ui, n| {
            if wide {
                self.game_card(ui, view, &mine[n], size.x, false, commands);
            } else {
                self.game_cover(ui, view, &mine[n], caption, size.x, false, commands);
            }
        });
        if on(&self.focused_key, slides::MINE) {
            self.slides_left = self.focused_key.clone();
            // Keys bring the start of the page back with the row. A finger has it where it wants it.
            let keys = self.input_source != crate::input_source::InputSource::None;
            if keys && (self.focused_key != before || self.slides_settles) {
                slides::slide(ui, top);
            }
        }
        ui.add_space(ROW_FOOT);
        let second = ui.cursor().top() - slim;
        self.all_games_slide(ui, view, &sorted, &stars, second, commands);

        // Drawn last: it lies over the games.
        let height = (whole - scrolled).max(slim);
        let place = Rect::from_min_size(window.min, vec2(window.width(), height));
        let page = ui.max_rect();
        let mut over = ui.new_child(
            UiBuilder::new()
                .id_salt("home-pinned")
                .max_rect(place.with_min_x(page.left()).with_max_x(page.right()))
                .layout(Layout::top_down(Align::Min)),
        );
        over.set_clip_rect(place);
        // No touch goes through to a game under it, but a finger scrolls the page from here too.
        over.interact(place, Id::unique("home-pinned-ground"), Sense::CLICK);
        self.pinned_game(
            &mut over,
            view,
            sources,
            hero,
            lead.as_ref(),
            (whole, shut),
            commands,
        );
        self.phone_row(&mut over, view, window.top());
    }

    /// The game on top, `whole` high at the page's start and `shut` as far as the page has scrolled.
    #[allow(clippy::too_many_arguments)]
    fn pinned_game(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        sources: &[Source<'_>],
        hero: &Hero,
        lead: Option<&Lead>,
        (whole, shut): (f32, f32),
        commands: &mut Vec<Command>,
    ) {
        let ctx = ui.ctx().clone();
        let window = ctx.content_rect();
        let place = ui.clip_rect();
        let page = ui.max_rect();
        let picture = lead.map_or(Picture::Plain, |lead| lead.picture.clone());
        let game = Id::unique(("stage", hero.host, hero.app));
        slides::art_on_top(ui, game, picture, whole, shut);
        if shut >= 1.0 {
            let line = Stroke::new(1.0, ON_SURFACE_VARIANT.gamma_multiply(0.2));
            ui.painter()
                .hline(place.x_range(), place.bottom() - 0.5, line);
        }
        let Some(lead) = lead else { return };

        // Play goes all the way from the middle to the slim bar's end. What stands beside it changes places
        // while it is on its way.
        let big = pos2(
            window.center().x,
            window.top() + whole - FOOT - t::TYPE_BODY_LINE - WORD_GAP - PLAY_SIZE / 2.0,
        );
        let line = window.top() + frame::bar_end(&ctx) + SLIM_H / 2.0 - 4.0;
        let small = pos2(page.right() - SLIM_PLAY / 2.0, line);
        let at = big + (small - big) * shut;
        let size = egui::lerp(PLAY_SIZE..=SLIM_PLAY, shut);
        let (early, late) = ((1.0 - 2.5 * shut).max(0.0), (2.5 * shut - 1.5).max(0.0));
        let seats = if shut < 0.5 {
            Seats {
                sides: early,
                word: early,
                ..Seats::round(at)
            }
            .play(size)
        } else {
            let first = page.right() - SLIM_PLAY - SLIM_GAP - SLIM_SIDE / 2.0;
            let side = |n: f32| {
                let x = first - n * (SLIM_SIDE + SLIM_GAP);
                Rect::from_center_size(pos2(x, at.y), Vec2::splat(SLIM_SIDE))
            };
            Seats {
                play: Rect::from_center_size(at, Vec2::splat(size)),
                star: side(1.0),
                options: side(0.0),
                sides: late,
                word: 0.0,
            }
        };
        if early > 0.0 {
            ui.scope(|ui| {
                ui.multiply_opacity(early);
                let foot = at.y - size / 2.0 - PLAY_OVER;
                let name = slides::name_over(ui, &hero.title, lead, foot);
                if shut <= 0.0 {
                    slides::Place {
                        name: name.bottom() - window.top(),
                        play: at.y - window.top(),
                    }
                    .keep(&ctx);
                }
            });
        }
        if late > 0.0 {
            let room = seats.star.left() - SLIM_GAP - page.left();
            let ink = |color: Color32| color.gamma_multiply(late);
            let set = |words: &str, font, color| {
                let mut job =
                    egui::text::LayoutJob::simple_singleline(words.to_owned(), font, ink(color));
                job.wrap = egui::text::TextWrapping::truncate_at_width(room);
                ui.painter().layout_job(job)
            };
            let title = set(&hero.title, bold(t::TYPE_SECTION_SIZE), *ON_SURFACE);
            let words = lead.status.as_ref().or(lead.lines.first());
            let words = words.map(|line| {
                let font = regular(t::TYPE_CAPTION_SIZE);
                set(&line.words, font, *ON_SURFACE_VARIANT)
            });
            let height = title.size().y + words.as_ref().map_or(0.0, |words| words.size().y);
            let mut y = line - height / 2.0;
            if let Some(words) = words {
                let h = words.size().y;
                ui.painter()
                    .galley(pos2(page.left(), y), words, *ON_SURFACE);
                y += h;
            }
            ui.painter()
                .galley(pos2(page.left(), y), title, *ON_SURFACE);
        }
        self.slide_actions(
            ui,
            view,
            sources,
            hero,
            lead.problem,
            &seats,
            1.0,
            false,
            commands,
        );
    }
}

/// The ring around the game that is on top.
pub(super) fn mark_on_top(ui: &Ui, image: Rect) {
    let ring = Stroke::new(2.5, *ON_SURFACE);
    let round = t::RADIUS_COVER + 4.0;
    ui.painter()
        .rect_stroke(image.expand(3.0), round, ring, egui::StrokeKind::Outside);
}

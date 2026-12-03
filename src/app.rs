//! The window: the start screen where a game is chosen, the game itself
//! (question, answer box, the painted scene), and the results. The rules
//! live in `game.rs`, the drawing of the scene in `scene.rs`, listening in
//! `speech.rs`. The footer with the auto-update toggle and version is
//! required on every factory app.

use eframe::egui::{self, Key, Rect, vec2};

use crate::game::{self, Game, Mood, Play, QState, Way, World};
use crate::i18n::{self, Lang, fill, t};
use crate::rng::Rng;
use crate::scene::{self, View};
use crate::settings::best_key;
use crate::shots::Shots;
use crate::speech::{self, Event, Transcript, Voice, VoiceState};
use crate::theme::{self, Icon};

const WIDTH: f32 = 1000.0;
const HEIGHT: f32 = 800.0;
/// How many scenes screenshot mode captures (see `show_scene`).
const SHOT_SCENES: usize = 4;

/// The app's own icon for the title bar and taskbar, drawn by
/// `assets/make-icon.ps1`. Without it the window shows egui's logo.
fn window_icon() -> egui::IconData {
    egui::IconData {
        rgba: include_bytes!("../assets/icon-64.rgba").to_vec(),
        width: 64,
        height: 64,
    }
}

pub fn run(args: Vec<String>) -> eframe::Result<()> {
    let viewport = egui::ViewportBuilder::default()
        .with_title("Times Tables Hop")
        .with_inner_size([WIDTH, HEIGHT])
        .with_min_inner_size([900.0, 700.0])
        .with_icon(window_icon());
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Times Tables Hop",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(&args, &cc.egui_ctx)))),
    )
}

/// The end of a game, for the results card.
struct Results {
    score: u32,
    best: u32,
    new_best: bool,
}

pub struct App {
    settings: crate::settings::Settings,
    version: String,
    shots: Option<Shots>,
    /// "What would make this better?", behind a grown-ups' gate.
    feedback: crate::feedback::Feedback,
    voice: Box<dyn Voice>,
    voice_state: VoiceState,
    /// Some word back from the recogniser yet (from the check at start).
    voice_checked: bool,
    transcript: Transcript,
    /// The play's speech epoch already acted on.
    seen_epoch: u64,
    /// What the recogniser heard last, shown under the answer box.
    heard: String,
    play: Option<Play>,
    results: Option<Results>,
    traffic: game::Traffic,
    typed: String,
    /// Listening was stopped because the window was minimised.
    paused: bool,
    /// Nothing moves (screenshot mode).
    frozen: bool,
    /// The language shown, from the settings or else Windows' own.
    lang: Lang,
}

impl App {
    fn new(args: &[String], ctx: &egui::Context) -> Self {
        theme::apply(ctx);
        let settings = crate::settings::load();
        let lang = crate::shots::lang_from_args(args).unwrap_or_else(|| settings.language.unwrap_or_else(Lang::system));
        i18n::set(lang);
        theme::install_fonts(ctx, &[lang, Lang::system()]);
        // For checking both looks without changing Windows' setting.
        if let Some(theme) = crate::shots::theme_from_args(args) {
            ctx.set_theme(theme);
        }
        let shots = Shots::from_args(args);
        let voice: Box<dyn Voice> = if shots.is_some() {
            Box::new(speech::Silent)
        } else {
            let repaint = ctx.clone();
            Box::new(speech::WindowsVoice::new(move || repaint.request_repaint()))
        };
        let mut app = Self {
            settings,
            version: crate::update::current_version(),
            shots,
            feedback: {
                let mut f = crate::feedback::Feedback::grown_ups_only();
                f.set_texts(lang.feedback_texts());
                f
            },
            voice,
            voice_state: VoiceState::Off,
            voice_checked: false,
            transcript: Transcript::default(),
            seen_epoch: 0,
            heard: String::new(),
            play: None,
            results: None,
            traffic: game::Traffic::new(Rng::from_time()),
            typed: String::new(),
            paused: false,
            frozen: false,
            lang,
        };
        app.settings.way = app.settings.game.valid_way(app.settings.way);
        if app.shots.is_some() {
            // Screenshots show the app as a new user first sees it.
            ctx.set_pixels_per_point(1.0);
            app.settings = crate::settings::Settings::default();
            app.version = env!("CARGO_PKG_VERSION").to_owned();
            app.frozen = true;
        } else {
            app.voice.check();
        }
        app
    }

    fn set_language(&mut self, lang: Lang, ctx: &egui::Context) {
        self.lang = lang;
        i18n::set(lang);
        self.feedback.set_texts(lang.feedback_texts());
        theme::install_fonts(ctx, &[lang, Lang::system()]);
        self.settings.language = Some(lang);
        self.save();
    }

    /// Saves settings, except in screenshot mode.
    fn save(&self) {
        if self.shots.is_none() {
            crate::settings::save(&self.settings);
        }
    }

    // ------------------------------------------------------------- flow

    fn start_game(&mut self) {
        let s = &self.settings;
        let way = s.game.valid_way(s.way);
        let voice_ok = !matches!(self.voice_state, VoiceState::Unavailable(_));
        let play = Play::new(s.game, way, s.speed, &s.tables, voice_ok, Rng::from_time());
        self.voice.start(game::vocabulary(s.game, way, &play.tables));
        self.seen_epoch = play.epoch;
        self.transcript.consume();
        self.play = Some(play);
        self.results = None;
        self.heard.clear();
        self.typed.clear();
        self.save();
    }

    fn to_menu(&mut self) {
        self.voice.stop();
        self.play = None;
        self.results = None;
        self.heard.clear();
        self.typed.clear();
    }

    /// The game has just ended: keep the best score and stop listening.
    fn finish(&mut self) {
        let Some(play) = &self.play else { return };
        let key = best_key(play.game, play.way);
        let before = self.settings.best.get(&key).copied().unwrap_or(0);
        let new_best = play.score > before;
        if new_best {
            self.settings.best.insert(key, play.score);
            self.save();
        }
        self.results = Some(Results { score: play.score, best: before.max(play.score), new_best });
        self.voice.stop();
    }

    fn poll_voice(&mut self) {
        for event in self.voice.poll() {
            match event {
                Event::State(state) => {
                    self.voice_checked = true;
                    self.voice_state = state;
                }
                Event::Heard { turn, text, alternates, is_final } => {
                    let Some(play) = self.play.as_mut().filter(|p| !p.over) else { continue };
                    let texts = self.transcript.take(turn, &text, &alternates);
                    if texts.iter().all(|t| t.trim().is_empty()) {
                        continue;
                    }
                    self.heard = texts[0].clone();
                    play.hear(texts, is_final);
                }
            }
            self.sync_epoch();
        }
    }

    /// When the game moves on to something new, speech so far is used up.
    fn sync_epoch(&mut self) {
        if let Some(play) = &self.play
            && play.epoch != self.seen_epoch
        {
            self.seen_epoch = play.epoch;
            self.transcript.consume();
        }
    }

    fn tick(&mut self, ctx: &egui::Context) {
        let (dt, minimised) = ctx.input(|i| (i.stable_dt.min(0.05), i.viewport().minimized.unwrap_or(false)));
        // No game on screen, no listening; and none while minimised.
        let in_game = self.play.as_ref().is_some_and(|p| !p.over);
        if minimised && in_game && !self.paused {
            self.paused = true;
            self.voice.stop();
        } else if !minimised && self.paused {
            self.paused = false;
            if let Some(play) = &self.play
                && !play.over
            {
                self.voice.start(game::vocabulary(play.game, play.way, &play.tables));
            }
        }
        self.poll_voice();
        if self.frozen || minimised {
            return;
        }
        self.traffic.update(dt);
        let mut ended = false;
        if let Some(play) = self.play.as_mut() {
            let was_over = play.over;
            play.update(dt);
            ended = play.over && !was_over;
        }
        self.sync_epoch();
        if ended {
            self.finish();
        }
        ctx.request_repaint();
    }

    fn submit_typed(&mut self) {
        let typed = std::mem::take(&mut self.typed);
        if let Some(play) = self.play.as_mut() {
            play.type_answer(&typed);
        }
        self.sync_epoch();
    }

    /// Puts the app into made-up state number `scene` (0-based) for a Store
    /// screenshot. Fill the window with believable content; start nothing
    /// real.
    fn show_scene(&mut self, scene: usize) {
        self.voice_checked = true;
        self.voice_state = VoiceState::Listening;
        self.results = None;
        self.heard.clear();
        self.typed.clear();
        self.settings.tables = vec![2, 3, 5, 7, 10];
        match scene {
            0 => {
                self.play = None;
                self.voice_state = VoiceState::Off;
                self.settings.game = Game::Tables;
                self.settings.way = Way::Road;
                self.settings.best.insert(best_key(Game::Tables, Way::Road), 340);
                let mut traffic = game::Traffic::new(Rng::new(11));
                for _ in 0..40 {
                    traffic.update(0.05);
                }
                self.traffic = traffic;
            }
            1 => {
                let mut play = Play::new(Game::Tables, Way::Road, game::Speed::Normal, &self.settings.tables, true, Rng::new(5));
                // Hop onto the second lane, then a car comes for 7 x 8.
                for _ in 0..2 {
                    let answer = play.q.as_ref().map(|q| q.answer_text()).unwrap_or_default();
                    play.type_answer(&answer);
                    for _ in 0..15 {
                        play.update(0.02);
                    }
                }
                let q = game::Question { id: 999, prompt: game::Prompt::Times { a: 7, b: 8, flip: false } };
                play.q = Some(q.clone());
                play.shown = Some((q, QState::Ask));
                play.particles.clear();
                for _ in 0..60 {
                    play.update(0.05);
                }
                // Traffic that has gone past in the other lanes.
                if let World::Road(road) = &mut play.world {
                    let mut rand = Rng::new(21);
                    for (row, x) in [(4, 260.0), (5, 700.0), (1, 120.0)] {
                        let mut car = game::new_car(row, 4.0, &mut rand);
                        car.threat = false;
                        car.x = x;
                        road.cars.push(car);
                    }
                }
                play.score = 120;
                play.message = format!("{} {}", fill(t().heard_wrong, &[("heard", "54")]), t().try_again);
                self.heard = "um fifty".to_owned();
                self.play = Some(play);
            }
            2 => {
                let mut play = Play::new(Game::Tables, Way::Blocks, game::Speed::Normal, &self.settings.tables, true, Rng::new(8));
                for _ in 0..3 {
                    let answer = match &play.world {
                        World::Blocks(b) => b.live().first().map(|&i| b.tray[i].q.answer_text()),
                        _ => None,
                    };
                    if let Some(a) = answer {
                        play.type_answer(&a);
                    }
                    for _ in 0..40 {
                        play.update(0.02);
                    }
                }
                if let World::Blocks(b) = &mut play.world {
                    let colours = [[0x3A, 0x86, 0xFF], [0xFF, 0x70, 0xA6], [0x2A, 0x9D, 0x8F], [0xFF, 0xBE, 0x0B]];
                    for (i, (y, x)) in [(7, 0), (7, 1), (7, 2), (6, 0), (7, 5), (7, 6), (6, 6), (5, 0), (7, 4)].iter().enumerate() {
                        b.board[*y][*x] = Some(colours[i % colours.len()]);
                    }
                    b.flashes.clear();
                }
                play.particles.clear();
                play.score = 186;
                play.message = t().line_cleared.to_owned();
                play.banner = Some(t().pick_block.to_owned());
                self.heard = "forty two".to_owned();
                self.play = Some(play);
            }
            _ => {
                let mut play = Play::new(Game::Spelling, Way::Bridge, game::Speed::Normal, &[], true, Rng::new(3));
                for _ in 0..200 {
                    play.update(0.02);
                }
                let answer = play.q.as_ref().map(|q| q.answer_text()).unwrap_or_default();
                play.type_answer(&answer);
                for _ in 0..45 {
                    play.update(0.02);
                }
                play.particles.clear();
                play.lives = 0;
                self.voice_state = VoiceState::Off;
                play.score = 412;
                play.level = 4;
                play.over = true;
                play.banner = Some(t().game_over.to_owned());
                self.settings.game = Game::Spelling;
                self.settings.way = Way::Bridge;
                self.results = Some(Results { score: 412, best: 412, new_best: true });
                self.play = Some(play);
            }
        }
    }

    // ------------------------------------------------------- start screen

    fn start_ui(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        let full = ui.available_rect_before_wrap();
        let left_w = 440.0;
        let left = Rect::from_min_size(full.min, vec2(left_w, full.height()));
        let right = Rect::from_min_max(egui::pos2(left.right() + 16.0, full.top()), full.max);
        let mut start = false;

        ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
            theme::card(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                theme::section_label(ui, t().section_game, p);
                let w = (ui.available_width() - 16.0) / 3.0;
                for row in Game::ALL.chunks(3) {
                    ui.horizontal(|ui| {
                        for &g in row {
                            if theme::toggle_tile(ui, g.label(), self.settings.game == g, true, vec2(w, 38.0), p).clicked() {
                                self.settings.game = g;
                                self.settings.way = g.valid_way(self.settings.way);
                            }
                        }
                    });
                }
                ui.add_space(6.0);
                theme::section_label(ui, t().section_how, p);
                ui.horizontal(|ui| {
                    for way in Way::ALL {
                        let allowed = self.settings.game.ways().contains(&way);
                        let r = theme::toggle_tile(ui, way.label(), self.settings.way == way, allowed, vec2(w, 38.0), p);
                        if r.clicked() {
                            self.settings.way = way;
                        }
                        if !allowed {
                            r.on_hover_text(t().blocks_need_short);
                        }
                    }
                });
            });
            ui.add_space(4.0);
            theme::card(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if self.settings.game == Game::Tables {
                    theme::section_label(ui, t().section_tables, p);
                    let w = (ui.available_width() - 5.0 * 8.0) / 6.0;
                    for row in [1u32..=6, 7..=12] {
                        ui.horizontal(|ui| {
                            for t in row {
                                let on = self.settings.tables.contains(&t);
                                if theme::toggle_tile(ui, &t.to_string(), on, true, vec2(w, 34.0), p).clicked() {
                                    if on {
                                        self.settings.tables.retain(|x| *x != t);
                                    } else {
                                        self.settings.tables.push(t);
                                        self.settings.tables.sort_unstable();
                                    }
                                }
                            }
                        });
                    }
                    ui.add_space(6.0);
                }
                theme::section_label(ui, t().section_speed, p);
                let labels: Vec<&str> = game::Speed::ALL.iter().map(|s| s.label()).collect();
                let at = game::Speed::ALL.iter().position(|s| *s == self.settings.speed).unwrap_or(1);
                if let Some(i) = theme::segmented(ui, egui::Id::new("speed"), &labels, at, p) {
                    self.settings.speed = game::Speed::ALL[i];
                }
                let note = match self.settings.way {
                    Way::Road => t().note_road,
                    Way::Bridge => t().note_bridge,
                    Way::Blocks => t().note_blocks,
                };
                ui.label(egui::RichText::new(note).size(theme::SMALL_SIZE).color(p.muted));
            });
            ui.add_space(4.0);
            let can_start = self.can_start();
            let label = match self.settings.way {
                Way::Road => t().start_road,
                Way::Bridge => t().start_bridge,
                Way::Blocks => t().start_blocks,
            };
            let w = ui.available_width();
            ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                if ui.add_enabled(can_start, theme::primary_button(p, label, can_start, w)).clicked() {
                    start = true;
                }
            });
            if !can_start {
                ui.label(egui::RichText::new(t().pick_table).color(p.warn));
            }
            ui.add_space(2.0);
            self.voice_note(ui, p);
        });

        // The road with traffic going by, and the best score so far.
        let v = View::cover(right, game::FROG_X);
        let painter = ui.painter_at(right);
        scene::road(&painter, &v, None, &self.traffic.cars, &[], 0.0);
        let key = best_key(self.settings.game, self.settings.game.valid_way(self.settings.way));
        let game = self.settings.game.label();
        let way = self.settings.game.valid_way(self.settings.way).label();
        let caption = match self.settings.best.get(&key) {
            Some(best) => fill(t().best_for, &[("game", game), ("way", way), ("n", &best.to_string())]),
            None => fill(t().no_score, &[("game", game), ("way", way)]),
        };
        let galley = painter.layout_no_wrap(caption, egui::FontId::new(14.0, theme::semibold()), p.text);
        let pill = Rect::from_min_size(right.left_top() + vec2(12.0, 12.0), galley.size() + vec2(24.0, 14.0));
        painter.rect_filled(pill, 14, p.surface);
        painter.galley(pill.min + vec2(12.0, 7.0), galley, p.text);

        if start || (ui.input(|i| i.key_pressed(Key::Enter)) && self.can_start()) {
            self.start_game();
        }
    }

    fn can_start(&self) -> bool {
        self.settings.game != Game::Tables || !self.settings.tables.is_empty()
    }

    /// What to say in this game, and whether voice will work and why not.
    fn voice_note(&self, ui: &mut egui::Ui, p: theme::Palette) {
        let (icon, text, color) = match &self.voice_state {
            VoiceState::Unavailable(problem) => (Icon::Keyboard, problem.message(), p.warn),
            _ if !self.voice_checked => (Icon::Mic, t().checking_mic.to_owned(), p.muted),
            _ => (
                Icon::Mic,
                format!("{} {}", self.settings.game.what_to_say(), t().mic_note),
                p.muted,
            ),
        };
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
            theme::paint_icon(ui.painter(), rect.center(), icon, color);
            ui.add(egui::Label::new(egui::RichText::new(text).color(color)).wrap());
        });
    }

    // --------------------------------------------------------------- game

    fn play_ui(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        let time = ui.input(|i| i.time);
        let mut go_menu = false;
        let mut again = false;
        let mut hint = false;
        let mut swap = false;
        let mut submit = false;
        let Some(play) = self.play.as_ref() else { return };

        // Header: back, what is being played, score, lives, microphone.
        ui.horizontal(|ui| {
            if theme::icon_text_button(ui, Icon::Back, t().menu, p, true).on_hover_text(t().menu_hint).clicked() {
                go_menu = true;
            }
            ui.add_space(4.0);
            let what = format!("{} · {}", play.game.label(), play.way.label());
            ui.label(egui::RichText::new(what).family(theme::semibold()).size(15.0).color(p.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                mic_indicator(&self.voice_state, ui, p, time);
                ui.add_space(16.0);
                // Right to left: added from the microphone outwards.
                ui.spacing_mut().item_spacing.x = 20.0;
                let (swaps, n) = play.lives_or_swaps();
                if swaps {
                    theme::counters(ui, t().swaps, Icon::Swap, n, p.accent_text, p);
                } else {
                    theme::counters(ui, t().lives, Icon::Heart, n, p.error, p);
                }
                theme::stat(ui, t().level, &play.level.to_string(), p);
                theme::stat(ui, t().score, &play.score.to_string(), p);
            });
        });
        ui.add_space(4.0);

        // The question, what happened, and the answer box; or the results.
        let answer_w = 300.0;
        theme::card(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if let Some(results) = &self.results {
                ui.horizontal(|ui| {
                    ui.set_min_height(118.0);
                    ui.vertical(|ui| {
                        let title = if play.way == Way::Blocks { t().no_more_room } else { t().game_over };
                        ui.label(egui::RichText::new(title).font(theme::title()).color(p.text));
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(results.score.to_string()).family(theme::semibold()).size(44.0).color(p.text));
                            ui.label(egui::RichText::new(t().points).size(16.0).color(p.muted));
                            if results.new_best {
                                theme::pill(ui, t().new_best, p.success, p.success_soft);
                            }
                        });
                        let (level, game) = (play.level.to_string(), play.game.label());
                        let best = if results.new_best {
                            fill(t().level_new_best, &[("n", &level), ("game", game)])
                        } else {
                            fill(t().level_best, &[("n", &level), ("game", game), ("best", &results.best.to_string())])
                        };
                        ui.label(egui::RichText::new(best).color(p.muted));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(theme::secondary_button(p, t().change_game).min_size(vec2(0.0, theme::PRIMARY_HEIGHT))).clicked() {
                            go_menu = true;
                        }
                        if ui.add(theme::primary_button(p, t().play_again, true, 160.0)).clicked() {
                            again = true;
                        }
                    });
                });
                return;
            }
            ui.horizontal_top(|ui| {
                let left_w = ui.available_width() - answer_w - 24.0;
                ui.vertical(|ui| {
                    ui.set_width(left_w);
                    let (rect, _) = ui.allocate_exact_size(vec2(left_w, 70.0), egui::Sense::hover());
                    let shake = (play.shake * 60.0).sin() * play.shake * 30.0;
                    let rect = rect.translate(vec2(shake, 0.0));
                    let ink = scene::Ink { text: p.text, good: p.success, bad: p.error, ring: p.border };
                    let color = match play.mood {
                        Mood::Good => p.success,
                        Mood::Bad => p.error,
                        Mood::Neutral => p.text,
                    };
                    if let Some(banner) = &play.banner {
                        let d = game::Display::Text(banner.clone());
                        let c = if play.over { p.error } else { color };
                        scene::question_line(ui.painter(), rect, &d, &ink, c, theme::QUESTION_SIZE * 0.85);
                    } else if let Some((q, state)) = &play.shown {
                        let display = if play.way == Way::Bridge { game::bridge_display(q, *state) } else { q.display(*state) };
                        let c = if *state == QState::Revealed { p.error } else { color };
                        scene::question_line(ui.painter(), rect, &display, &ink, c, theme::QUESTION_SIZE);
                    }
                    let message = if play.message.is_empty() { " ".to_owned() } else { play.message.clone() };
                    let msg_color = if play.mood == Mood::Bad { p.error } else { p.text };
                    ui.label(egui::RichText::new(message).size(16.0).color(msg_color));
                    if let Some(h) = &play.hint {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(16.0, 18.0), egui::Sense::hover());
                            theme::paint_icon(ui.painter(), r.center(), Icon::Hint, p.accent_text);
                            ui.label(egui::RichText::new(&h.text).size(15.0).color(p.accent_text));
                            if h.dots > 0 {
                                let (r, _) = ui.allocate_exact_size(vec2(h.dots as f32 * 18.0, 18.0), egui::Sense::hover());
                                scene::dots(ui.painter(), r.left_center(), h.dots, p.accent_text);
                            }
                        });
                    }
                });
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.set_width(answer_w);
                    let accepting = !play.over;
                    // Read before the box, which takes the key for itself.
                    let enter_down = ui.input(|i| i.key_pressed(Key::Enter));
                    let edit = egui::TextEdit::singleline(&mut self.typed)
                        .hint_text(t().type_hint)
                        .font(egui::FontId::new(20.0, egui::FontFamily::Proportional))
                        .desired_width(answer_w)
                        .char_limit(24)
                        .margin(vec2(10.0, 7.0));
                    let response = ui.add_enabled(accepting, edit);
                    if accepting && !response.has_focus() {
                        response.request_focus();
                    }
                    let entered = enter_down && !self.typed.trim().is_empty();
                    // One key is a whole answer for numbers and letters on the road and bridge.
                    let one_key = matches!(play.game, Game::Numbers | Game::Letters) && play.way != Way::Blocks;
                    if entered || (one_key && self.typed.trim().chars().count() == 1 && response.changed()) {
                        submit = true;
                    }
                    ui.horizontal(|ui| {
                        if play.way == Way::Blocks {
                            ui.add(egui::Label::new(egui::RichText::new(t().say_swap_type).size(theme::SMALL_SIZE).color(p.muted)).wrap());
                        } else {
                            let enabled = play.hints_left();
                            if theme::icon_text_button(ui, Icon::Hint, t().hint, p, enabled).on_hover_text(t().hint_hover).clicked() {
                                hint = true;
                            }
                        }
                    });
                    answer_mode_line(&self.voice_state, &self.heard, ui, p);
                });
            });
            // Time left before the car arrives (or the bridge bonus runs out).
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), egui::Sense::hover());
            match play.timer() {
                Some((left, low)) => theme::meter(ui.painter(), rect, left, if low { p.error } else { p.accent }, p),
                None => theme::meter(ui.painter(), rect, 0.0, p.accent, p),
            }
        });
        ui.add_space(4.0);

        // The scene.
        let stage = ui.available_rect_before_wrap();
        let v = View::fit(stage);
        let painter = ui.painter_at(stage);
        match &play.world {
            World::Road(road) => scene::road(&painter, &v, Some(road), &road.cars, &play.particles, time),
            World::Bridge(b) => scene::bridge(&painter, &v, b, &play.particles),
            World::Blocks(b) => {
                scene::blocks_scene(&painter, &v, b, &play.particles);
                if !play.over {
                    let (_, swaps) = play.lives_or_swaps();
                    let enabled = swaps > 0 && b.ready();
                    let label = if swaps > 0 { fill(t().swap_blocks, &[("n", &swaps.to_string())]) } else { t().no_swaps_button.to_owned() };
                    let button = egui::Button::new(egui::RichText::new(label).family(theme::semibold()).size(16.0).color(p.text))
                        .fill(p.surface)
                        .corner_radius(theme::CONTROL_RADIUS);
                    if ui.put(scene::swap_rect(&v), button).on_hover_text(t().or_say_swap).clicked() && enabled {
                        swap = true;
                    }
                }
            }
        }

        let (esc, enter, f1) = ui.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::Enter), i.key_pressed(Key::F1)));
        if esc {
            go_menu = true;
        }
        if self.results.is_some() && enter {
            again = true;
        }
        if submit {
            self.submit_typed();
        }
        if let Some(play) = self.play.as_mut() {
            if hint || f1 {
                play.show_hint();
            }
            if swap {
                play.swap();
            }
        }
        self.sync_epoch();
        if again {
            self.start_game();
        } else if go_menu {
            self.to_menu();
        }
    }

    fn main_ui(&mut self, ui: &mut egui::Ui) {
        if self.play.is_some() {
            self.play_ui(ui);
        } else {
            self.start_ui(ui);
        }
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        ui.horizontal(|ui| {
            if !crate::update::is_packaged() {
                let mut auto_update = self.settings.auto_update;
                let label = egui::RichText::new(t().auto_update).font(theme::small()).color(p.muted);
                if theme::checkbox(ui, &mut auto_update, label)
                    .on_hover_text(t().auto_update_hint)
                    .changed()
                {
                    self.settings.auto_update = auto_update;
                    self.save();
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("v{}", self.version))
                        .font(theme::small())
                        .color(p.muted),
                );
                // Not during a game, so a child at play isn't tempted by it,
                // nor can the language change under a question.
                if self.play.is_none() {
                    ui.add_space(8.0);
                    self.feedback.link(ui);
                    ui.add_space(8.0);
                    let mut chosen = self.lang;
                    egui::ComboBox::from_id_salt("language")
                        .selected_text(egui::RichText::new(self.lang.name()).font(theme::small()))
                        .show_ui(ui, |ui| {
                            for lang in Lang::ALL {
                                ui.selectable_value(&mut chosen, lang, lang.name());
                            }
                        })
                        .response
                        .on_hover_text(t().language);
                    if chosen != self.lang {
                        self.set_language(chosen, ui.ctx());
                    }
                }
            });
        });
    }
}

/// The microphone pill in the header.
fn mic_indicator(state: &VoiceState, ui: &mut egui::Ui, p: theme::Palette, time: f64) {
    let pulse = ((time * 3.0).sin() * 0.5 + 0.5) as f32;
    match state {
        VoiceState::Listening => theme::mic_pill(ui, t().mic_listening, p.success, p.success_soft, p.success, pulse),
        VoiceState::Starting => theme::mic_pill(ui, t().mic_starting, p.warn, p.warn_soft, p.warn, 0.0),
        VoiceState::Off => theme::mic_pill(ui, t().mic_off, p.muted, p.track, p.muted, 0.0),
        VoiceState::Unavailable(_) => theme::mic_pill(ui, t().mic_typing, p.warn, p.warn_soft, p.warn, 0.0),
    }
    .on_hover_text(t().mic_hover);
}

/// Under the answer box: what was heard, or why answers are typed.
fn answer_mode_line(state: &VoiceState, heard: &str, ui: &mut egui::Ui, p: theme::Palette) {
    let (icon, text, color) = match state {
        VoiceState::Unavailable(problem) => (Icon::Keyboard, problem.message(), p.warn),
        VoiceState::Listening if !heard.is_empty() => (Icon::Mic, fill(t().heard, &[("heard", heard)]), p.text),
        VoiceState::Listening => (Icon::Mic, t().say_or_type.to_owned(), p.muted),
        VoiceState::Starting => (Icon::Mic, t().getting_mic.to_owned(), p.muted),
        VoiceState::Off => (Icon::Keyboard, t().type_answer.to_owned(), p.muted),
    };
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(16.0, 18.0), egui::Sense::hover());
        theme::paint_icon(ui.painter(), rect.center(), icon, color);
        ui.add(egui::Label::new(egui::RichText::new(text).size(theme::SMALL_SIZE + 0.5).color(color)).wrap());
    });
}

impl eframe::App for App {
    fn ui(&mut self, ui_root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui_root.ctx().clone();
        if let Some(scene) = self.shots.as_mut().and_then(|shots| shots.drive(&ctx, SHOT_SCENES)) {
            self.show_scene(scene);
        }
        self.tick(&ctx);
        let p = theme::palette(&ctx);
        egui::Panel::bottom("footer")
            .frame(egui::Frame::new().fill(p.bg).inner_margin(egui::Margin::symmetric(16, 8)))
            .show(ui_root, |ui| self.footer(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg).inner_margin(egui::Margin::same(16)))
            .show(ui_root, |ui| self.main_ui(ui));
        self.feedback.show(&ctx, &self.version, self.shots.is_some());
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.voice.stop();
    }
}

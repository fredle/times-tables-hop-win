//! The game rules, with no drawing and no microphone: the six games, the
//! three ways to play them (cross the road, mend the bridge, block puzzle),
//! how answers are judged, missed questions coming back, timing and score.
//! Ported from the web game's `game.js`, `bridge.js` and `blockscene.js`.
//! Positions are in a fixed world of `W` x `H` units that `scene.rs` scales
//! to the window.

use serde::{Deserialize, Serialize};

use crate::blocks::{self, Board, SHAPES};
use crate::hints::{self, Hint};
use crate::next::{self, Sequence};
use crate::numbers;
use crate::reading::{self, Kind};
use crate::rng::Rng;
use crate::spelling::{self, Sentence};

pub const W: f32 = 960.0;
pub const H: f32 = 520.0;

// ---------------------------------------------------------------- choices

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Game {
    Numbers,
    Letters,
    Words,
    Next,
    #[default]
    Tables,
    Spelling,
}

impl Game {
    pub const ALL: [Game; 6] = [Game::Numbers, Game::Letters, Game::Words, Game::Next, Game::Tables, Game::Spelling];

    pub fn label(self) -> &'static str {
        match self {
            Game::Numbers => "Numbers 1-9",
            Game::Letters => "Letters",
            Game::Words => "Words",
            Game::Next => "What comes next?",
            Game::Tables => "Times tables",
            Game::Spelling => "Spelling",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Game::Numbers => "numbers",
            Game::Letters => "letters",
            Game::Words => "words",
            Game::Next => "next",
            Game::Tables => "tables",
            Game::Spelling => "spelling",
        }
    }

    /// The ways this game can be played. The block puzzle needs short
    /// questions that fit on a block.
    pub fn ways(self) -> &'static [Way] {
        match self {
            Game::Next | Game::Spelling => &[Way::Road, Way::Bridge],
            _ => &[Way::Road, Way::Bridge, Way::Blocks],
        }
    }

    /// `way` if this game can be played that way, otherwise the road.
    pub fn valid_way(self, way: Way) -> Way {
        if self.ways().contains(&way) { way } else { Way::Road }
    }

    /// What to say in this game, for the line under the start button.
    pub fn what_to_say(self) -> &'static str {
        match self {
            Game::Numbers => "Say the number you see.",
            Game::Letters => "Say the name of the letter.",
            Game::Words => "Read the word out loud.",
            Game::Next => "Say the colour or number that comes next.",
            Game::Tables => "Say the answer to the sum.",
            Game::Spelling => "For ages 8 and up. Find the misspelt word and spell it out letter by letter, or type it.",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Way {
    #[default]
    Road,
    Bridge,
    Blocks,
}

impl Way {
    pub const ALL: [Way; 3] = [Way::Road, Way::Bridge, Way::Blocks];

    pub fn label(self) -> &'static str {
        match self {
            Way::Road => "Cross the road",
            Way::Bridge => "Mend the bridge",
            Way::Blocks => "Block puzzle",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Way::Road => "road",
            Way::Bridge => "bridge",
            Way::Blocks => "blocks",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Speed {
    Relaxed,
    #[default]
    Normal,
    Speedy,
}

impl Speed {
    pub const ALL: [Speed; 3] = [Speed::Relaxed, Speed::Normal, Speed::Speedy];

    pub fn label(self) -> &'static str {
        match self {
            Speed::Relaxed => "Relaxed",
            Speed::Normal => "Normal",
            Speed::Speedy => "Speedy",
        }
    }

    /// How much longer (or shorter) than normal the cars take.
    pub fn factor(self) -> f32 {
        match self {
            Speed::Relaxed => 1.5,
            Speed::Normal => 1.0,
            Speed::Speedy => 0.7,
        }
    }
}

/// Seconds a car takes to reach the frog.
pub fn time_limit(game: Game, level: u32, speed: Speed) -> f32 {
    let l = level.max(1) as f32 - 1.0;
    let base = match game {
        Game::Spelling => (26.0 - l * 2.0).max(12.0),
        // Little ones get longer, and it speeds up more gently.
        Game::Tables => (9.0 - l * 0.6).max(3.5),
        _ => (10.0 - l * 0.5).max(5.0),
    };
    base * speed.factor()
}

/// Words the speech recogniser should listen for in a game.
pub fn vocabulary(game: Game, way: Way, tables: &[u32]) -> Vec<String> {
    let mut words: Vec<String> = match game {
        Game::Numbers => (0..=20).map(numbers::words).collect(),
        Game::Letters => reading::vocabulary(Kind::Letters),
        Game::Words => reading::vocabulary(Kind::Words),
        Game::Next => next::vocabulary(),
        Game::Spelling => reading::vocabulary(Kind::Letters),
        Game::Tables => {
            let top = tables.iter().copied().max().unwrap_or(12).max(1) * 12;
            let mut w: Vec<String> = (0..=top.max(20)).flat_map(numbers::spoken_forms).collect();
            w.extend(["times", "is", "equals", "no"].map(str::to_owned));
            w
        }
    };
    if matches!(game, Game::Numbers | Game::Next) {
        words.push("no".to_owned());
    }
    if way == Way::Blocks {
        words.extend(SWAP_WORDS.iter().map(|s| (*s).to_owned()));
    }
    let mut seen = std::collections::HashSet::new();
    words.retain(|w| seen.insert(w.clone()));
    words
}

pub const SWAP_WORDS: [&str; 4] = ["swap", "swop", "new blocks", "change"];
const NUMBER_WORDS: [&str; 10] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];

// ------------------------------------------------------------- questions

#[derive(Clone, Debug, PartialEq)]
pub enum Prompt {
    /// Numbers 1-9: say the number shown.
    Number(u32),
    /// A letter or a three-letter word to read aloud.
    Reading(Kind, &'static str),
    /// A pattern or number sequence to continue.
    Next(Sequence),
    /// `a` x `b`, shown the other way round when `flip`.
    Times { a: u32, b: u32, flip: bool },
    /// A sentence with one misspelt word.
    Spelling(Sentence),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub id: u64,
    pub prompt: Prompt,
}

/// How a question is shown: still to answer, answered, or given away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QState {
    Ask,
    Right,
    Revealed,
}

/// One item of a "what comes next" row.
#[derive(Clone, Debug, PartialEq)]
pub enum SeqItem {
    Text(String),
    Colour([u8; 3]),
}

/// What the question bar shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Display {
    Text(String),
    Sequence { items: Vec<SeqItem>, answer: SeqItem },
    Sentence { words: Vec<String>, broken: usize, mended: bool },
}

/// What was made of something said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Right,
    /// The answer may still be growing ("forty" -> "forty two"): look again
    /// in a moment.
    Wait,
    Wrong(String),
    /// Several numbers in one go.
    Guess,
    Nothing,
}

fn seq_item(seq: &Sequence, value: &str) -> SeqItem {
    match seq {
        Sequence::Colour { .. } => SeqItem::Colour(next::colour_rgb(value)),
        Sequence::Number { .. } => SeqItem::Text(value.to_owned()),
    }
}

impl Question {
    /// The answer as a number, for the games answered with one.
    pub fn number_answer(&self) -> Option<u64> {
        match &self.prompt {
            Prompt::Number(n) => Some(*n as u64),
            Prompt::Times { a, b, .. } => Some((*a * *b) as u64),
            Prompt::Next(Sequence::Number { answer, .. }) => Some((*answer).max(0) as u64),
            _ => None,
        }
    }

    /// Spoken forms that count, for the games answered with a word.
    pub fn accept(&self) -> Option<Vec<String>> {
        match &self.prompt {
            Prompt::Reading(kind, item) => Some(reading::accepted(*kind, item)),
            Prompt::Next(seq @ Sequence::Colour { .. }) => Some(seq.accept()),
            _ => None,
        }
    }

    /// The answer, written down.
    pub fn answer_text(&self) -> String {
        match &self.prompt {
            Prompt::Number(n) => n.to_string(),
            Prompt::Reading(_, item) => (*item).to_owned(),
            Prompt::Next(seq) => seq.answer_text(),
            Prompt::Times { a, b, .. } => (a * b).to_string(),
            Prompt::Spelling(s) => s.right.clone(),
        }
    }

    /// The question in a few characters, for a block: "7", "b", "3 × 4".
    pub fn short_text(&self) -> String {
        match &self.prompt {
            Prompt::Number(n) => n.to_string(),
            Prompt::Reading(_, item) => (*item).to_owned(),
            Prompt::Times { a, b, flip } => {
                let (x, y) = if *flip { (b, a) } else { (a, b) };
                format!("{x} × {y}")
            }
            Prompt::Next(seq) => format!("{}, ?", seq.shown_text().join(", ")),
            Prompt::Spelling(s) => s.wrong.clone(),
        }
    }

    /// Numbers on screen as part of the question, which a child may read
    /// out before answering ("three times four is twelve").
    pub fn shown_numbers(&self) -> Vec<u64> {
        match &self.prompt {
            Prompt::Times { a, b, .. } => vec![*a as u64, *b as u64],
            Prompt::Next(Sequence::Number { shown, .. }) => shown.iter().map(|v| (*v).max(0) as u64).collect(),
            _ => Vec::new(),
        }
    }

    /// The question bar, on the road (and the bridge, except for numbers).
    pub fn display(&self, state: QState) -> Display {
        let solved = state != QState::Ask;
        match &self.prompt {
            Prompt::Number(n) => Display::Text(if solved {
                format!("{n} is {}", NUMBER_WORDS[(*n as usize).min(9)])
            } else {
                n.to_string()
            }),
            Prompt::Reading(_, item) => Display::Text((*item).to_owned()),
            Prompt::Times { .. } => {
                let end = if solved { self.answer_text() } else { "?".to_owned() };
                Display::Text(format!("{} = {end}", self.short_text()))
            }
            Prompt::Next(seq) => Display::Sequence {
                items: seq.shown_text().iter().map(|v| seq_item(seq, v)).collect(),
                answer: if solved { seq_item(seq, &seq.answer_text()) } else { SeqItem::Text("?".to_owned()) },
            },
            Prompt::Spelling(s) => Display::Sentence {
                words: s.words.iter().map(|w| w.show(solved)).collect(),
                broken: s.broken_index,
                mended: solved,
            },
        }
    }

    /// Judges what was heard: `texts` is the transcript and the
    /// recogniser's other readings of it; `is_final` when the child has
    /// stopped speaking; `settled` when a short wait for more has passed.
    pub fn hear(&self, texts: &[String], is_final: bool, settled: bool) -> Verdict {
        let texts: Vec<&String> = texts.iter().filter(|t| !t.trim().is_empty()).collect();
        let Some(first) = texts.first() else { return Verdict::Nothing };
        let last_word = || reading::normalise(first).rsplit(' ').next().unwrap_or("").to_owned();
        if let Prompt::Spelling(s) = &self.prompt {
            if texts.iter().any(|t| reading::spelled_out(t, &s.right)) {
                return Verdict::Right;
            }
            if !is_final {
                return Verdict::Nothing;
            }
            let letters = reading::heard_letters(first);
            let heard = if letters.is_empty() { last_word() } else { letters };
            return if heard.is_empty() { Verdict::Nothing } else { Verdict::Wrong(heard) };
        }
        if let Some(accept) = self.accept() {
            if texts.iter().any(|t| reading::matches_spoken(t, &accept)) {
                return Verdict::Right;
            }
            let heard = last_word();
            return if is_final && !heard.is_empty() { Verdict::Wrong(heard) } else { Verdict::Nothing };
        }
        let Some(answer) = self.number_answer() else { return Verdict::Nothing };
        let j = numbers::judge_numbers(&texts, answer, &self.shown_numbers(), numbers::MAX_DIFFERENT);
        if let Some(hit) = j.hit {
            if hit.open && !is_final && !settled {
                return Verdict::Wait;
            }
            return Verdict::Right;
        }
        if is_final && j.guess {
            return Verdict::Guess;
        }
        match j.last {
            Some(last) if is_final => Verdict::Wrong(last.to_string()),
            _ => Verdict::Nothing,
        }
    }

    /// Is a typed answer right?
    pub fn typed(&self, typed: &str) -> bool {
        match &self.prompt {
            Prompt::Spelling(s) => spelling::tidy(typed) == s.right.to_lowercase(),
            Prompt::Reading(..) | Prompt::Next(Sequence::Colour { .. }) => reading::normalise(typed) == self.answer_text(),
            _ => typed.trim().parse::<u64>().ok() == self.number_answer(),
        }
    }

    /// All the hints for the question, gentlest first.
    pub fn hints(&self, on_bridge: bool) -> Vec<Hint> {
        match &self.prompt {
            Prompt::Number(n) => hints::numbers(*n, on_bridge),
            Prompt::Reading(_, item) => hints::reading(item),
            Prompt::Next(seq) => hints::next(seq),
            Prompt::Times { a, b, flip } => {
                let (x, y) = if *flip { (*b, *a) } else { (*a, *b) };
                hints::tables(x, y)
            }
            Prompt::Spelling(s) => hints::spelling(&s.right),
        }
    }
}

fn prompt_key(prompt: &Prompt) -> String {
    match prompt {
        Prompt::Number(n) => n.to_string(),
        Prompt::Reading(_, item) => (*item).to_owned(),
        Prompt::Next(seq) => seq.key(),
        Prompt::Times { a, b, .. } => format!("{}x{}", a.min(b), a.max(b)),
        Prompt::Spelling(s) => s.source.to_owned(),
    }
}

/// Hands out questions. A question that was missed comes back two
/// questions later; the same one is not asked twice in a row.
#[derive(Clone, Debug, Default)]
pub struct Picker {
    pub asked: u32,
    last_key: String,
    retry: Vec<(Prompt, u32)>,
    next_id: u64,
    spelling: spelling::Puzzles,
}

impl Picker {
    pub fn pick(&mut self, game: Game, tables: &[u32], level: u32, rand: &mut Rng) -> Question {
        self.asked += 1;
        let due = self.retry.iter().position(|(_, due)| *due <= self.asked);
        let prompt = if let Some(i) = due {
            let mut prompt = self.retry.remove(i).0;
            if let Prompt::Times { flip, .. } = &mut prompt {
                *flip = rand.next_f64() < 0.5;
            }
            prompt
        } else {
            self.fresh(game, tables, level, rand)
        };
        self.last_key = prompt_key(&prompt);
        self.next_id += 1;
        Question { id: self.next_id, prompt }
    }

    fn fresh(&mut self, game: Game, tables: &[u32], level: u32, rand: &mut Rng) -> Prompt {
        let mut tries = 0;
        loop {
            tries += 1;
            let prompt = match game {
                Game::Numbers => Prompt::Number(1 + rand.below(9) as u32),
                Game::Letters => Prompt::Reading(Kind::Letters, *rand.pick(&reading::items(Kind::Letters))),
                Game::Words => Prompt::Reading(Kind::Words, *rand.pick(&reading::items(Kind::Words))),
                Game::Next => Prompt::Next(next::make_sequence(level, rand)),
                Game::Spelling => Prompt::Spelling(self.spelling.next(level, rand)),
                Game::Tables => {
                    let tables: &[u32] = if tables.is_empty() { &[2, 5, 10] } else { tables };
                    Prompt::Times { a: *rand.pick(tables), b: 1 + rand.below(12) as u32, flip: rand.next_f64() < 0.5 }
                }
            };
            if prompt_key(&prompt) != self.last_key || tries >= 12 {
                return prompt;
            }
        }
    }

    /// The question was missed: ask it again a couple of questions later.
    pub fn retry_later(&mut self, prompt: Prompt) {
        self.retry.push((prompt, self.asked + 2));
    }

    /// A spelling sentence that was given away can come round again.
    pub fn forget_sentence(&mut self, source: &str) {
        self.spelling.forget(source);
    }
}

// --------------------------------------------------------------- the play

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Neutral,
    Good,
    Bad,
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub colour: [u8; 3],
}

pub const WHITE: [u8; 3] = [255, 255, 255];
pub const GOLD: [u8; 3] = [0xFF, 0xE0, 0x66];
pub const MINT: [u8; 3] = [0x7C, 0xF2, 0x9C];
pub const CAR_COLOURS: [[u8; 3]; 7] = [
    [0xE6, 0x39, 0x46],
    [0xF4, 0xA2, 0x61],
    [0x2A, 0x9D, 0x8F],
    [0x83, 0x38, 0xEC],
    [0xFF, 0xBE, 0x0B],
    [0x3A, 0x86, 0xFF],
    [0xFF, 0x70, 0xA6],
];

/// A game in progress.
pub struct Play {
    pub game: Game,
    pub way: Way,
    pub speed: Speed,
    pub tables: Vec<u32>,
    pub score: u32,
    pub lives: u32,
    pub level: u32,
    pub streak: u32,
    /// Hints shown for the question on screen.
    pub hints_used: usize,
    pub hint: Option<Hint>,
    /// The line under the question: what was heard, what to do.
    pub message: String,
    pub mood: Mood,
    /// Seconds left of the question's shake after a wrong answer.
    pub shake: f32,
    /// Shown in the question bar instead of a question ("You made it across").
    pub banner: Option<String>,
    /// The question being answered, when an answer can be given.
    pub q: Option<Question>,
    /// What the question bar shows.
    pub shown: Option<(Question, QState)>,
    pub over: bool,
    /// Goes up whenever speech heard so far must not count any more (a new
    /// question, a new tray).
    pub epoch: u64,
    /// Answers are being taken by voice, for the wording of prompts.
    pub voice: bool,
    pub particles: Vec<Particle>,
    pub world: World,
    picker: Picker,
    rand: Rng,
    latest: Vec<String>,
    /// Seconds until a waiting answer is judged again.
    settle: Option<f32>,
}

pub enum World {
    Road(Road),
    Bridge(Bridge),
    Blocks(BlockGame),
}

impl Play {
    pub fn new(game: Game, way: Way, speed: Speed, tables: &[u32], voice: bool, rand: Rng) -> Self {
        let way = game.valid_way(way);
        let world = match way {
            Way::Road => World::Road(Road::new()),
            Way::Bridge => World::Bridge(Bridge::new()),
            Way::Blocks => World::Blocks(BlockGame::new()),
        };
        let mut tables: Vec<u32> = tables.iter().copied().filter(|t| (1..=12).contains(t)).collect();
        tables.sort_unstable();
        tables.dedup();
        if tables.is_empty() {
            tables = vec![2, 5, 10];
        }
        let mut play = Self {
            game,
            way,
            speed,
            tables,
            score: 0,
            lives: 3,
            level: 1,
            streak: 0,
            hints_used: 0,
            hint: None,
            message: String::new(),
            mood: Mood::Neutral,
            shake: 0.0,
            banner: None,
            q: None,
            shown: None,
            over: false,
            epoch: 0,
            voice,
            particles: Vec::new(),
            world,
            picker: Picker::default(),
            rand,
            latest: Vec::new(),
            settle: None,
        };
        match play.way {
            Way::Road => play.ask(),
            Way::Bridge => play.next_plank_puzzle(),
            Way::Blocks => play.blocks_start(),
        }
        play
    }

    fn pick(&mut self) -> Question {
        self.picker.pick(self.game, &self.tables, self.level, &mut self.rand)
    }

    /// Drops what has been heard so far, so speech meant for an old
    /// question does not count for a new one.
    pub fn consume_speech(&mut self) {
        self.epoch += 1;
        self.latest.clear();
        self.settle = None;
    }

    fn clear_hint(&mut self) {
        self.hints_used = 0;
        self.hint = None;
    }

    fn wrong_shake(&mut self) {
        self.shake = 0.3;
    }

    fn burst(&mut self, x: f32, y: f32, n: usize, colours: &[[u8; 3]], speed: f32) {
        for i in 0..n {
            let a = self.rand.f32() * std::f32::consts::TAU;
            let s = 60.0 + self.rand.f32() * speed;
            self.particles.push(Particle {
                x,
                y,
                vx: a.cos() * s,
                vy: a.sin() * s - 70.0,
                life: 0.5 + self.rand.f32() * 0.6,
                colour: colours[i % colours.len()],
            });
        }
    }

    /// Something was heard. `texts` is the transcript of the current turn
    /// (already trimmed of what was used) and the recogniser's other readings.
    pub fn hear(&mut self, texts: Vec<String>, is_final: bool) {
        self.latest = texts.clone();
        self.judge(&texts, is_final, false);
    }

    fn judge(&mut self, texts: &[String], is_final: bool, settled: bool) {
        if self.over || texts.iter().all(|t| t.trim().is_empty()) {
            return;
        }
        if matches!(self.world, World::Blocks(_)) {
            self.blocks_judge(texts, is_final, settled);
            return;
        }
        if !self.can_answer() {
            return;
        }
        let Some(q) = self.q.clone() else { return };
        match q.hear(texts, is_final, settled) {
            Verdict::Right => self.right(),
            Verdict::Wait => self.settle = Some(0.45),
            Verdict::Wrong(heard) => {
                self.wrong(format!("I heard {heard}."));
                self.consume_speech();
            }
            Verdict::Guess => {
                self.wrong("One answer at a time.".to_owned());
                self.consume_speech();
            }
            Verdict::Nothing => {}
        }
    }

    /// Can an answer be given right now? (Not mid-hop, or while the frog is
    /// swimming back.)
    pub fn can_answer(&self) -> bool {
        if self.over || self.q.is_none() {
            return false;
        }
        match &self.world {
            World::Road(r) => r.phase == RoadPhase::Playing && r.frog.hop.is_none(),
            World::Bridge(b) => b.ready(),
            World::Blocks(b) => b.ready(),
        }
    }

    /// A typed answer, sent with Enter.
    pub fn type_answer(&mut self, typed: &str) {
        let typed = typed.trim();
        if typed.is_empty() || self.over {
            return;
        }
        if matches!(self.world, World::Blocks(_)) {
            self.blocks_typed(typed);
            return;
        }
        if !self.can_answer() {
            return;
        }
        let Some(q) = self.q.clone() else { return };
        if q.typed(typed) {
            self.right();
        } else if let Prompt::Spelling(s) = &q.prompt {
            let tidy = spelling::tidy(typed);
            let msg = if tidy == s.wrong.to_lowercase() { "That is how the broken word is spelt now." } else { "Not quite." };
            self.wrong(msg.to_owned());
        } else {
            self.wrong(format!("Not {typed}."));
        }
    }

    /// Shows the next hint for the question on screen.
    pub fn show_hint(&mut self) {
        if !self.can_answer() || matches!(self.world, World::Blocks(_)) {
            return;
        }
        let Some(q) = &self.q else { return };
        let hints = q.hints(self.way == Way::Bridge);
        if hints.is_empty() {
            return;
        }
        self.hints_used = (self.hints_used + 1).min(hints.len());
        self.hint = Some(hints[self.hints_used - 1].clone());
    }

    pub fn hints_left(&self) -> bool {
        if matches!(self.world, World::Blocks(_)) || !self.can_answer() {
            return false;
        }
        self.q.as_ref().is_some_and(|q| self.hints_used < q.hints(self.way == Way::Bridge).len())
    }

    fn right(&mut self) {
        match self.way {
            Way::Road => self.road_right(),
            Way::Bridge => self.bridge_right(),
            Way::Blocks => {}
        }
    }

    fn wrong(&mut self, message: String) {
        self.streak = 0;
        match self.way {
            Way::Road => {
                self.message = format!("{message} Try again.");
                self.wrong_shake();
            }
            Way::Bridge => self.bridge_wrong(message),
            Way::Blocks => {}
        }
    }

    /// The bar under the question: share of time left and whether it is
    /// running low. `None` when there is no clock.
    pub fn timer(&self) -> Option<(f32, bool)> {
        match &self.world {
            World::Road(r) => r.cars.iter().find(|c| c.threat).map(|c| {
                let left = (1.0 - c.t / c.limit).max(0.0);
                (left, left < 0.35)
            }),
            World::Bridge(b) => {
                (b.phase != BridgePhase::Idle).then(|| (b.bonus / BONUS_SECONDS, b.bonus < BONUS_SECONDS * 0.25))
            }
            World::Blocks(_) => None,
        }
    }

    /// Lives (road, bridge) or swaps left (blocks), for the header.
    pub fn lives_or_swaps(&self) -> (bool, u32) {
        match &self.world {
            World::Blocks(b) => (true, b.swaps),
            _ => (false, self.lives),
        }
    }

    /// Moves time on by `dt` seconds.
    pub fn update(&mut self, dt: f32) {
        self.shake = (self.shake - dt).max(0.0);
        for p in &mut self.particles {
            p.life -= dt;
            p.vy += 500.0 * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
        }
        self.particles.retain(|p| p.life > 0.0);
        if let Some(t) = self.settle.as_mut() {
            *t -= dt;
            if *t <= 0.0 {
                self.settle = None;
                let latest = self.latest.clone();
                self.judge(&latest, false, true);
            }
        }
        if self.over {
            return;
        }
        match self.way {
            Way::Road => self.road_update(dt),
            Way::Bridge => self.bridge_update(dt),
            Way::Blocks => self.blocks_update(dt),
        }
    }

    fn game_over(&mut self) {
        self.over = true;
        self.q = None;
        self.clear_hint();
        self.settle = None;
    }
}

// ------------------------------------------------------------------- road

pub const LANES: u32 = 5;
pub const ROW_H: f32 = H / (LANES as f32 + 2.0);
pub const FROG_X: f32 = W / 2.0;
pub const GOAL_ROW: u32 = LANES + 1;

pub fn row_y(row: u32) -> f32 {
    H - (row as f32 + 0.5) * ROW_H
}

#[derive(Clone, Debug)]
pub struct Car {
    pub row: u32,
    /// 1 drives right, -1 left.
    pub dir: f32,
    pub w: f32,
    pub truck: bool,
    /// Centre.
    pub x: f32,
    pub speed: f32,
    pub colour: [u8; 3],
    hit_front: f32,
    pub limit: f32,
    pub t: f32,
    /// The car driving at the frog.
    pub threat: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Hop {
    pub from: f32,
    pub to: f32,
    pub t: f32,
}

#[derive(Clone, Debug)]
pub struct Frog {
    pub row: u32,
    pub y: f32,
    pub hop: Option<Hop>,
    pub flat: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoadPhase {
    Playing,
    Hit,
    Win,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RoadNext {
    NextCrossing,
    AfterSplat,
}

pub struct Road {
    pub frog: Frog,
    pub cars: Vec<Car>,
    pub phase: RoadPhase,
    after: Option<(f32, RoadNext)>,
}

impl Road {
    fn new() -> Self {
        Self {
            frog: Frog { row: 0, y: row_y(0), hop: None, flat: false },
            cars: Vec::new(),
            phase: RoadPhase::Playing,
            after: None,
        }
    }

    pub fn threat(&self) -> Option<&Car> {
        self.cars.iter().find(|c| c.threat)
    }

    fn release_threat(&mut self) {
        for car in self.cars.iter_mut().filter(|c| c.threat) {
            car.speed = car.speed.max(460.0);
            car.threat = false;
        }
    }
}

/// A car for a lane, starting off screen.
pub fn new_car(row: u32, limit: f32, rand: &mut Rng) -> Car {
    let dir = if row % 2 == 1 { 1.0 } else { -1.0 };
    let truck = rand.next_f64() < 0.3;
    let w = if truck { 150.0 } else { 104.0 };
    let start_front = if dir > 0.0 { -10.0 } else { W + 10.0 };
    let hit_front = FROG_X - dir * 22.0;
    Car {
        row,
        dir,
        w,
        truck,
        x: start_front - dir * w / 2.0,
        speed: (hit_front - start_front).abs() / limit,
        colour: *rand.pick(&CAR_COLOURS),
        hit_front,
        limit,
        t: 0.0,
        threat: true,
    }
}

impl Play {
    fn road(&mut self) -> Option<&mut Road> {
        match &mut self.world {
            World::Road(r) => Some(r),
            _ => None,
        }
    }

    fn ask(&mut self) {
        self.clear_hint();
        let q = self.pick();
        self.shown = Some((q.clone(), QState::Ask));
        self.q = Some(q);
        self.mood = Mood::Neutral;
        self.banner = None;
        self.message.clear();
        self.consume_speech();
        let limit = time_limit(self.game, self.level, self.speed);
        let mut car = None;
        if let World::Road(road) = &self.world
            && (1..=LANES).contains(&road.frog.row)
        {
            car = Some(new_car(road.frog.row, limit, &mut self.rand));
        }
        if let (Some(car), Some(road)) = (car, self.road()) {
            road.cars.push(car);
        }
    }

    fn road_right(&mut self) {
        let Some(q) = self.q.take() else { return };
        self.settle = None;
        self.streak += 1;
        let hints = self.hints_used as i32;
        let streak = self.streak;
        let Some(road) = self.road() else { return };
        let left = road.threat().map(|c| (1.0 - c.t / c.limit).max(0.0)).unwrap_or(0.5);
        road.release_threat();
        let y = road.frog.y;
        road.frog.hop = Some(Hop { from: y, to: row_y(road.frog.row + 1), t: 0.0 });
        let gain = 10 + (left * 10.0).round() as i32 + (streak as i32 - 1).min(5) * 2 - (hints * 4).min(8);
        self.score += gain.max(0) as u32;
        self.mood = Mood::Good;
        self.shown = Some((q, QState::Right));
        self.message.clear();
        self.burst(FROG_X, y, 10, &[WHITE, GOLD], 220.0);
    }

    fn road_land(&mut self) {
        let Some(road) = self.road() else { return };
        road.frog.row += 1;
        road.frog.y = row_y(road.frog.row);
        road.frog.hop = None;
        if road.frog.row == GOAL_ROW {
            road.phase = RoadPhase::Win;
            road.after = Some((1.6, RoadNext::NextCrossing));
            let y = road.frog.y;
            self.score += 50;
            self.mood = Mood::Good;
            self.banner = Some("You made it across".to_owned());
            self.message = "50 bonus points. The next crossing is a little faster.".to_owned();
            self.burst(FROG_X, y, 60, &CAR_COLOURS, 220.0);
        } else {
            self.ask();
        }
    }

    fn run_over(&mut self) {
        let Some(q) = self.q.take() else { return };
        self.settle = None;
        self.lives = self.lives.saturating_sub(1);
        self.streak = 0;
        self.picker.retry_later(q.prompt.clone());
        self.shown = Some((q, QState::Revealed));
        self.mood = Mood::Bad;
        self.message = "Splat. Remember that one, it will come back.".to_owned();
        self.clear_hint();
        if let Some(road) = self.road() {
            road.phase = RoadPhase::Hit;
            road.frog.flat = true;
            road.release_threat();
            road.after = Some((2.6, RoadNext::AfterSplat));
        }
    }

    fn road_update(&mut self, dt: f32) {
        let mut todo = None;
        let mut land = false;
        let mut hit = false;
        if let Some(road) = self.road() {
            if let Some((t, next)) = road.after.as_mut() {
                *t -= dt;
                if *t <= 0.0 {
                    todo = Some(*next);
                    road.after = None;
                }
            }
            if let Some(hop) = road.frog.hop.as_mut() {
                hop.t += dt / 0.22;
                if hop.t >= 1.0 {
                    land = true;
                } else {
                    road.frog.y = hop.from + (hop.to - hop.from) * hop.t;
                }
            }
            let playing = road.phase == RoadPhase::Playing && road.frog.hop.is_none();
            for car in &mut road.cars {
                car.x += car.dir * car.speed * dt;
                if car.threat && playing {
                    car.t += dt;
                    let front = car.x + car.dir * car.w / 2.0;
                    if car.dir * (front - car.hit_front) >= 0.0 {
                        hit = true;
                    }
                }
            }
            road.cars.retain(|c| c.x > -300.0 && c.x < W + 300.0);
        }
        if land {
            self.road_land();
        }
        if hit {
            self.run_over();
        }
        match todo {
            Some(RoadNext::NextCrossing) => {
                self.level += 1;
                if let Some(road) = self.road() {
                    road.frog.row = 0;
                    road.frog.y = row_y(0);
                    road.phase = RoadPhase::Playing;
                }
                self.ask();
            }
            Some(RoadNext::AfterSplat) => {
                if let Some(road) = self.road() {
                    road.frog.flat = false;
                }
                if self.lives == 0 {
                    self.banner = Some("Game over".to_owned());
                    self.game_over();
                } else {
                    if let Some(road) = self.road() {
                        road.phase = RoadPhase::Playing;
                    }
                    self.ask();
                }
            }
            None => {}
        }
    }
}

// ----------------------------------------------------------------- bridge

/// Wrong answers before the answer is shown and a life is lost.
pub const TRIES: u32 = 3;
/// Quicker answers score more; running out costs nothing.
pub const BONUS_SECONDS: f32 = 30.0;
pub const BANK: f32 = H * 0.15;
pub const BRIDGE_CX: f32 = W / 2.0;
pub const PLANK_W: f32 = 520.0;
pub const HOME_X: f32 = BRIDGE_CX - PLANK_W / 2.0 + 36.0;

#[derive(Clone, Debug, PartialEq)]
pub enum PlankItem {
    Text(String),
    Colour([u8; 3]),
}

#[derive(Clone, Debug)]
pub struct Plank {
    pub y: f32,
    pub h: f32,
    pub item: PlankItem,
    pub broken: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BridgePhase {
    Walk,
    Wait,
    HopOn,
    Fall,
    Fix,
    Cross,
    Done,
    Idle,
}

#[derive(Clone, Copy, Debug)]
pub struct BridgeHop {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub t: f32,
    index: i32,
}

pub struct Bridge {
    pub phase: BridgePhase,
    pub planks: Vec<Plank>,
    pub broken_index: usize,
    mended: PlankItem,
    /// Plank the frog is on: -1 the top bank, planks.len() the bottom bank.
    pub at: i32,
    pub frog: (f32, f32),
    pub hop: Option<BridgeHop>,
    pub tries: u32,
    /// 0 broken, 1 mended.
    pub fix: f32,
    pub revealed: bool,
    /// Seconds since the frog hit the water.
    pub fall: f32,
    pub bonus: f32,
    pause: f32,
    solved: u32,
    pub ripples: Vec<(f32, f32, f32)>,
    pub time: f32,
    reveal: String,
}

impl Bridge {
    fn new() -> Self {
        Self {
            phase: BridgePhase::Idle,
            planks: Vec::new(),
            broken_index: 0,
            mended: PlankItem::Text(String::new()),
            at: -1,
            frog: (HOME_X, BANK / 2.0),
            hop: None,
            tries: 0,
            fix: 0.0,
            revealed: false,
            fall: 0.0,
            bonus: BONUS_SECONDS,
            pause: 0.0,
            solved: 0,
            ripples: Vec::new(),
            time: 0.0,
            reveal: String::new(),
        }
    }

    pub fn ready(&self) -> bool {
        matches!(self.phase, BridgePhase::Walk | BridgePhase::Wait)
    }

    pub fn plank_y(&self, i: i32) -> f32 {
        if i < 0 {
            BANK / 2.0
        } else if i as usize >= self.planks.len() {
            H - BANK / 2.0
        } else {
            let p = &self.planks[i as usize];
            p.y + p.h / 2.0
        }
    }

    fn hop_to(&mut self, index: i32) {
        self.hop = Some(BridgeHop { from: self.frog, to: (HOME_X, self.plank_y(index)), t: 0.0, index });
    }
}

/// Lays a question out as planks with one broken: (planks, broken index,
/// what the broken plank shows, what it shows mended, what the bar shows
/// for numbers).
pub fn bridge_layout(q: &Question) -> (Vec<PlankItem>, usize, PlankItem, PlankItem) {
    let text = |t: &str| PlankItem::Text(t.to_owned());
    match &q.prompt {
        Prompt::Next(seq) => {
            let item = |v: &str| match seq {
                Sequence::Colour { .. } => PlankItem::Colour(next::colour_rgb(v)),
                Sequence::Number { .. } => text(v),
            };
            let mut items: Vec<PlankItem> = seq.shown_text().iter().map(|v| item(v)).collect();
            items.push(text("?"));
            let broken = items.len() - 1;
            (items, broken, text("?"), item(&seq.answer_text()))
        }
        Prompt::Reading(_, item) => (vec![text(""), text(item), text("")], 1, text(item), text(item)),
        Prompt::Number(n) => {
            let start = (*n as i32 - 2).clamp(1, 6) as u32;
            let items = (0..5).map(|k| text(&(start + k).to_string())).collect();
            (items, (n - start) as usize, text("?"), text(&n.to_string()))
        }
        Prompt::Times { a, b, flip } => {
            let (x, y) = if *flip { (b, a) } else { (a, b) };
            let items = vec![text(&x.to_string()), text("×"), text(&y.to_string()), text("="), text("?")];
            (items, 4, text("?"), text(&(a * b).to_string()))
        }
        Prompt::Spelling(s) => {
            let items = s.words.iter().map(|w| text(&w.show(false))).collect();
            let broken = &s.words[s.broken_index];
            (items, s.broken_index, text(&broken.show(false)), text(&broken.show(true)))
        }
    }
}

/// The question bar on the bridge: numbers show their row with a gap.
pub fn bridge_display(q: &Question, state: QState) -> Display {
    if let Prompt::Number(n) = q.prompt {
        let start = (n as i32 - 2).clamp(1, 6) as u32;
        let row: Vec<String> = (start..start + 5)
            .map(|v| if v == n && state == QState::Ask { "?".to_owned() } else { v.to_string() })
            .collect();
        return Display::Text(row.join(", "));
    }
    q.display(state)
}

impl Play {
    fn bridge(&mut self) -> Option<&mut Bridge> {
        match &mut self.world {
            World::Bridge(b) => Some(b),
            _ => None,
        }
    }

    fn next_plank_puzzle(&mut self) {
        self.clear_hint();
        let q = self.pick();
        let (items, broken_index, broken, mended) = bridge_layout(&q);
        let prompt = match &q.prompt {
            Prompt::Spelling(_) if self.voice => "Spell the broken word out loud, or type it.",
            Prompt::Spelling(_) => "Type the broken word with the correct spelling.",
            Prompt::Reading(..) => "Say what is on the broken plank to mend the bridge.",
            _ if self.voice => "Say what is missing to mend the bridge.",
            _ => "Type what is missing to mend the bridge.",
        };
        let reveal = match &q.prompt {
            Prompt::Spelling(s) => format!("It is spelt “{}”. Look closely, it will come back.", s.right),
            _ => format!("It was {}. That one will come back.", q.answer_text()),
        };
        let n = items.len() as f32;
        let gap = 7.0;
        let span = H - 2.0 * BANK - 24.0;
        let h = (60.0f32).min((span - (n - 1.0) * gap) / n);
        let top = BANK + 12.0 + (span - (n * h + (n - 1.0) * gap)) / 2.0;
        let Some(b) = self.bridge() else { return };
        b.planks = items
            .into_iter()
            .enumerate()
            .map(|(i, item)| {
                let is_broken = i == broken_index;
                Plank { y: top + i as f32 * (h + gap), h, item: if is_broken { broken.clone() } else { item }, broken: is_broken }
            })
            .collect();
        b.broken_index = broken_index;
        b.mended = mended;
        b.reveal = reveal;
        b.phase = BridgePhase::Walk;
        b.at = -1;
        b.frog = (HOME_X, b.plank_y(-1));
        b.hop = None;
        b.tries = 0;
        b.fix = 0.0;
        b.revealed = false;
        b.fall = 0.0;
        b.bonus = BONUS_SECONDS;
        b.pause = 0.0;
        self.shown = Some((q.clone(), QState::Ask));
        self.q = Some(q);
        self.mood = Mood::Neutral;
        self.banner = None;
        self.message = prompt.to_owned();
        self.consume_speech();
    }

    fn bridge_mend(&mut self, revealed: bool) {
        let Some(b) = self.bridge() else { return };
        b.revealed = revealed;
        b.phase = BridgePhase::Fix;
        b.hop = None;
        b.frog = (HOME_X, b.plank_y(b.at));
        let mended = b.mended.clone();
        let broken = b.broken_index;
        b.planks[broken].item = mended;
        let plank_mid = b.planks[broken].y + b.planks[broken].h / 2.0;
        if let Some((q, _)) = self.shown.take() {
            self.shown = Some((q, if revealed { QState::Revealed } else { QState::Right }));
        }
        self.mood = if revealed { Mood::Bad } else { Mood::Good };
        self.q = None;
        self.settle = None;
        self.clear_hint();
        if !revealed {
            self.burst(BRIDGE_CX, plank_mid, 26, &[WHITE, GOLD, MINT], 200.0);
        }
    }

    fn bridge_right(&mut self) {
        let hints = self.hints_used as i32;
        let Some(b) = self.bridge() else { return };
        if !b.ready() {
            return;
        }
        let (bonus, tries) = (b.bonus, b.tries);
        self.streak += 1;
        let gain = 20 + ((bonus / BONUS_SECONDS) * 20.0).round() as i32 - tries as i32 * 5 - (hints * 5).min(10)
            + (self.streak as i32 - 1).min(5) * 2;
        self.score += gain.max(0) as u32;
        self.message = if tries > 0 { "Got it.".to_owned() } else { "Spot on.".to_owned() };
        self.bridge_mend(false);
    }

    fn bridge_wrong(&mut self, message: String) {
        let Some(b) = self.bridge() else { return };
        if !b.ready() {
            return;
        }
        b.tries += 1;
        let last = b.tries >= TRIES;
        let msg = if last {
            b.reveal.clone()
        } else if b.tries == TRIES - 1 {
            format!("{message} One more try.")
        } else {
            format!("{message} Try again.")
        };
        // Step out onto the middle of the broken plank...
        b.phase = BridgePhase::HopOn;
        b.frog.1 = b.plank_y(b.at);
        let to = (BRIDGE_CX, b.plank_y(b.broken_index as i32));
        b.hop = Some(BridgeHop { from: b.frog, to, t: 0.0, index: b.at });
        self.message = msg;
        self.wrong_shake();
    }

    fn bridge_update(&mut self, dt: f32) {
        enum Then {
            None,
            Splash(f32, f32),
            Reveal,
            Resume,
            Sparkle(f32, f32),
            Next,
            Over,
        }
        let mut then = Then::None;
        let level_up;
        {
            let Some(b) = self.bridge() else { return };
            b.time += dt;
            for r in &mut b.ripples {
                r.2 += dt;
            }
            b.ripples.retain(|r| r.2 < 1.0);
            if b.phase == BridgePhase::Idle {
                return;
            }
            if let Some(hop) = b.hop.as_mut() {
                hop.t += dt / 0.24;
                let t = hop.t.min(1.0);
                b.frog = (hop.from.0 + (hop.to.0 - hop.from.0) * t, hop.from.1 + (hop.to.1 - hop.from.1) * t);
                if hop.t >= 1.0 {
                    b.at = hop.index;
                    b.hop = None;
                }
            }
            if b.ready() {
                b.bonus = (b.bonus - dt).max(0.0);
            }
            let mut solved_now = false;
            match b.phase {
                BridgePhase::Walk if b.hop.is_none() => {
                    // Hop along the good planks and stop just before the broken one.
                    if b.at < b.broken_index as i32 - 1 {
                        let next = b.at + 1;
                        b.hop_to(next);
                    } else {
                        b.phase = BridgePhase::Wait;
                    }
                }
                BridgePhase::HopOn if b.hop.is_none() => {
                    // ...which gives way.
                    b.phase = BridgePhase::Fall;
                    b.fall = 0.0;
                    b.ripples.push((b.frog.0, b.frog.1 + 6.0, 0.0));
                    then = Then::Splash(b.frog.0, b.frog.1);
                }
                BridgePhase::Fall => {
                    b.fall += dt;
                    if b.fall >= 1.1 {
                        // Climb out where it started.
                        b.frog = (HOME_X, b.plank_y(b.at));
                        if b.tries >= TRIES {
                            then = Then::Reveal;
                        } else {
                            b.phase = BridgePhase::Wait;
                            then = Then::Resume;
                        }
                    }
                }
                BridgePhase::Fix => {
                    b.fix = (b.fix + dt / 0.7).min(1.0);
                    if b.fix >= 1.0 {
                        b.phase = BridgePhase::Cross;
                    }
                }
                BridgePhase::Cross if b.hop.is_none() => {
                    if b.at < b.planks.len() as i32 {
                        let next = b.at + 1;
                        b.hop_to(next);
                    } else {
                        b.phase = BridgePhase::Done;
                        b.pause = if b.revealed { 1.6 } else { 1.1 };
                        if !b.revealed {
                            then = Then::Sparkle(b.frog.0, b.frog.1);
                        }
                    }
                }
                BridgePhase::Done => {
                    b.pause -= dt;
                    if b.pause <= 0.0 {
                        then = Then::Next;
                        if !b.revealed {
                            b.solved += 1;
                            solved_now = true;
                        }
                    }
                }
                _ => {}
            }
            level_up = solved_now && b.solved % 4 == 0;
        }
        match then {
            Then::Splash(x, y) => self.burst(x, y, 22, &[WHITE, [0xBF, 0xE6, 0xFF], [0x8F, 0xC7, 0xF0]], 160.0),
            Then::Reveal => {
                self.lives = self.lives.saturating_sub(1);
                if let Some(q) = self.q.clone() {
                    match &q.prompt {
                        Prompt::Spelling(s) => self.picker.forget_sentence(s.source),
                        p => self.picker.retry_later(p.clone()),
                    }
                }
                self.bridge_mend(true);
            }
            Then::Resume => self.consume_speech(),
            Then::Sparkle(x, y) => self.burst(x, y, 40, &[WHITE, GOLD, MINT], 200.0),
            Then::Next if self.lives == 0 => then = Then::Over,
            Then::Next => {
                if level_up {
                    self.level += 1;
                }
                self.next_plank_puzzle();
            }
            _ => {}
        }
        if let Then::Over = then {
            if let Some(b) = self.bridge() {
                b.phase = BridgePhase::Idle;
            }
            self.banner = Some("Game over".to_owned());
            self.game_over();
        }
    }
}

// ----------------------------------------------------------------- blocks

pub const TRAY: usize = 3;
pub const SWAPS: u32 = 3;
/// Seconds for a block to fly from the tray to the board.
pub const FLY: f32 = 0.32;
/// Seconds a cleared line takes to fade.
pub const FLASH: f32 = 0.4;
const PRAISE: [&str; 5] = ["Nice.", "Good one.", "Great.", "Well done.", "Yes."];

pub const CELL: f32 = 60.0;
pub const BOARD_X: f32 = 20.0;
pub const BOARD_Y: f32 = (H - CELL * blocks::SIZE as f32) / 2.0;
pub const TRAY_X: f32 = BOARD_X + CELL * blocks::SIZE as f32 + 24.0;
pub const TRAY_W: f32 = W - 12.0 - TRAY_X;
pub const SWAP_H: f32 = 44.0;
pub const SWAP_Y: f32 = BOARD_Y + CELL * blocks::SIZE as f32 - SWAP_H;
/// Width of the part of a tray slot that shows the block's shape.
pub const SHAPE_AREA: f32 = 170.0;

/// A tray slot: x, y, w, h.
pub fn tray_slot(i: usize) -> (f32, f32, f32, f32) {
    let gap = 10.0;
    let h = (SWAP_Y - 12.0 - BOARD_Y - gap * (TRAY as f32 - 1.0)) / TRAY as f32;
    (TRAY_X, BOARD_Y + i as f32 * (h + gap), TRAY_W, h)
}

/// Where a tray block is drawn: top-left corner and cell size.
pub fn tray_shape_at(i: usize, shape: usize) -> (f32, f32, f32) {
    let (x, y, _, h) = tray_slot(i);
    let s = &SHAPES[shape];
    let size = (34.0f32).min((SHAPE_AREA - 24.0) / 4.0).min((h - 16.0) / 4.0);
    (x + (SHAPE_AREA - s.cols() as f32 * size) / 2.0, y + (h - s.rows() as f32 * size) / 2.0, size)
}

#[derive(Clone, Debug)]
pub struct Piece {
    pub shape: usize,
    pub q: Question,
    pub used: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Fly {
    pub piece: usize,
    pub from: (f32, f32, f32),
    pub to: blocks::Spot,
    pub t: f32,
}

#[derive(Clone, Debug)]
pub struct Flash {
    pub y: usize,
    pub x: usize,
    pub t: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockPhase {
    Play,
    Busy,
    Idle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BlockNext {
    NewTray,
    Over,
}

pub struct BlockGame {
    pub phase: BlockPhase,
    pub board: Board,
    pub tray: Vec<Piece>,
    pub swaps: u32,
    pub answered: u32,
    pub fly: Option<Fly>,
    pub flashes: Vec<Flash>,
    after: Option<(f32, BlockNext)>,
}

impl BlockGame {
    fn new() -> Self {
        Self {
            phase: BlockPhase::Idle,
            board: blocks::empty_board(),
            tray: Vec::new(),
            swaps: SWAPS,
            answered: 0,
            fly: None,
            flashes: Vec::new(),
            after: None,
        }
    }

    pub fn ready(&self) -> bool {
        self.phase == BlockPhase::Play
    }

    /// Blocks still in the tray.
    pub fn live(&self) -> Vec<usize> {
        (0..self.tray.len()).filter(|&i| !self.tray[i].used).collect()
    }

    pub fn fits(&self, piece: usize) -> bool {
        blocks::fits_somewhere(&self.board, &SHAPES[self.tray[piece].shape])
    }
}

impl Play {
    fn blocks(&mut self) -> Option<&mut BlockGame> {
        match &mut self.world {
            World::Blocks(b) => Some(b),
            _ => None,
        }
    }

    fn blocks_ref(&self) -> Option<&BlockGame> {
        match &self.world {
            World::Blocks(b) => Some(b),
            _ => None,
        }
    }

    fn blocks_start(&mut self) {
        if let Some(b) = self.blocks() {
            b.phase = BlockPhase::Play;
        }
        self.deal();
        self.banner = Some("Pick a block".to_owned());
        self.message = "Say the answer on a block to place it.".to_owned();
    }

    /// A new tray: each block's question has an answer no other block has.
    fn deal(&mut self) {
        let board = match self.blocks_ref() {
            Some(b) => b.board,
            None => return,
        };
        let shapes = blocks::pick_shapes(&board, TRAY, &mut self.rand);
        let mut taken: Vec<String> = Vec::new();
        let mut tray = Vec::new();
        for shape in shapes {
            let mut q = self.pick();
            for _ in 0..25 {
                if !taken.contains(&q.answer_text()) {
                    break;
                }
                q = self.pick();
            }
            taken.push(q.answer_text());
            tray.push(Piece { shape, q, used: false });
        }
        // A placeholder question keeps `can_answer` true while blocks are live.
        self.q = tray.first().map(|p| p.q.clone());
        if let Some(b) = self.blocks() {
            b.tray = tray;
        }
        self.consume_speech();
    }

    /// The child gave this block's answer: it flies to the board, or the
    /// child is told it cannot fit.
    pub fn answer_block(&mut self, piece: usize) {
        let Some(b) = self.blocks() else { return };
        if !b.ready() || piece >= b.tray.len() || b.tray[piece].used {
            return;
        }
        let Some(spot) = blocks::best_placement(&b.board, &SHAPES[b.tray[piece].shape]) else {
            self.message = "Right, but that block will not fit. Try another one.".to_owned();
            self.consume_speech();
            return;
        };
        let from = tray_shape_at(piece, b.tray[piece].shape);
        b.tray[piece].used = true;
        b.phase = BlockPhase::Busy;
        b.fly = Some(Fly { piece, from, to: spot, t: 0.0 });
        self.banner = None;
        self.consume_speech();
    }

    fn blocks_land(&mut self) {
        let Some(b) = self.blocks() else { return };
        let Some(fly) = b.fly.take() else { return };
        let shape = &SHAPES[b.tray[fly.piece].shape];
        let Some(placed) = blocks::place(&mut b.board, shape, fly.to.row, fly.to.col) else { return };
        let lines = placed.rows.len() + placed.cols.len();
        for &y in &placed.rows {
            for x in 0..blocks::SIZE {
                b.flashes.push(Flash { y, x, t: 0.0 });
            }
        }
        for &x in &placed.cols {
            for y in 0..blocks::SIZE {
                b.flashes.push(Flash { y, x, t: 0.0 });
            }
        }
        b.answered += 1;
        let answered = b.answered;
        let all_used = b.tray.iter().all(|p| p.used);
        let cells = shape.cells.len();
        let colour = shape.colour;
        let flashes: Vec<(usize, usize)> = b.flashes.iter().map(|f| (f.x, f.y)).collect();
        self.streak += 1;
        self.level = 1 + answered / 10;
        self.score += 10 + blocks::points(cells, lines) + (self.streak - 1).min(5) * 2;
        if lines == 0 {
            self.message = PRAISE[answered as usize % PRAISE.len()].to_owned();
        } else {
            self.message = if lines > 1 { format!("{lines} lines. Brilliant.") } else { "Line cleared.".to_owned() };
            for (x, y) in flashes {
                self.burst(BOARD_X + (x as f32 + 0.5) * CELL, BOARD_Y + (y as f32 + 0.5) * CELL, 2, &[colour, WHITE], 200.0);
            }
        }
        if all_used {
            self.deal();
        }
        self.after_move();
    }

    /// Carry on, deal a new tray when nothing fits, or end the game.
    fn after_move(&mut self) {
        let Some(b) = self.blocks() else { return };
        if b.live().iter().any(|&p| b.fits(p)) {
            b.phase = BlockPhase::Play;
            self.consume_speech();
            return;
        }
        b.phase = BlockPhase::Busy;
        if b.swaps > 0 {
            b.after = Some((1.2, BlockNext::NewTray));
            self.message = "No room for those. Here are new blocks.".to_owned();
        } else {
            b.after = Some((1.6, BlockNext::Over));
            self.banner = Some("No more room".to_owned());
            self.mood = Mood::Bad;
        }
    }

    /// Deals a new tray if a swap is left.
    pub fn swap(&mut self) {
        let Some(b) = self.blocks() else { return };
        if !b.ready() {
            return;
        }
        if b.swaps == 0 {
            self.message = "No swaps left.".to_owned();
            return;
        }
        b.swaps -= 1;
        self.streak = 0;
        self.message = "New blocks.".to_owned();
        self.deal();
        self.after_move();
    }

    fn blocks_update(&mut self, dt: f32) {
        let mut land = false;
        let mut todo = None;
        if let Some(b) = self.blocks() {
            if let Some(fly) = b.fly.as_mut() {
                fly.t += dt;
                land = fly.t >= FLY;
            }
            for f in &mut b.flashes {
                f.t += dt;
            }
            b.flashes.retain(|f| f.t < FLASH);
            if let Some((t, next)) = b.after.as_mut() {
                *t -= dt;
                if *t <= 0.0 {
                    todo = Some(*next);
                    b.after = None;
                }
            }
        }
        if land {
            self.blocks_land();
        }
        match todo {
            Some(BlockNext::NewTray) => {
                if let Some(b) = self.blocks() {
                    b.swaps = b.swaps.saturating_sub(1);
                }
                self.deal();
                self.after_move();
            }
            Some(BlockNext::Over) => {
                if let Some(b) = self.blocks() {
                    b.phase = BlockPhase::Idle;
                }
                self.game_over();
            }
            None => {}
        }
    }

    /// The block puzzle: the answer can belong to any block in the tray.
    fn blocks_judge(&mut self, texts: &[String], is_final: bool, settled: bool) {
        let Some(b) = self.blocks_ref() else { return };
        if !b.ready() {
            return;
        }
        if texts.iter().any(|t| reading::matches_spoken(t, &SWAP_WORDS)) {
            self.swap();
            self.consume_speech();
            return;
        }
        let pieces: Vec<(usize, Question)> = b.live().into_iter().map(|i| (i, b.tray[i].q.clone())).collect();
        let Some((_, first)) = pieces.first() else { return };
        let mut found = None;
        let mut wait = false;
        let mut guess = false;
        let mut last: Option<String> = None;
        if first.accept().is_some() {
            found = pieces
                .iter()
                .find(|(_, q)| texts.iter().any(|t| reading::matches_spoken(t, &q.accept().unwrap_or_default())))
                .map(|(i, _)| *i);
            last = texts.first().map(|t| reading::normalise(t).rsplit(' ').next().unwrap_or("").to_owned());
        } else {
            let shown: Vec<u64> = pieces.iter().flat_map(|(_, q)| q.shown_numbers()).collect();
            // An exact answer on any block wins over a sound-alike (40 for
            // 14) on another, so try every block exactly first.
            for near in [false, true] {
                for (i, q) in &pieces {
                    let Some(answer) = q.number_answer() else { continue };
                    let r = numbers::judge_numbers_near(texts, answer, &shown, numbers::MAX_DIFFERENT, near);
                    guess |= r.guess;
                    last = r.last.map(|v| v.to_string());
                    let Some(hit) = r.hit else { continue };
                    if near && !hit.near {
                        continue;
                    }
                    // "forty" might be about to become "forty-two", another block's answer.
                    if hit.open && !is_final && !settled {
                        wait = true;
                    } else {
                        found = Some(*i);
                        break;
                    }
                }
                if found.is_some() || wait {
                    break;
                }
            }
        }
        if let Some(piece) = found {
            self.answer_block(piece);
            return;
        }
        if wait {
            self.settle = Some(0.45);
            return;
        }
        let last = last.filter(|l| !l.is_empty());
        if !is_final || (!guess && last.is_none()) {
            return;
        }
        self.streak = 0;
        self.message = if guess {
            "One answer at a time.".to_owned()
        } else {
            format!("I heard {}. No block has that answer.", last.unwrap_or_default())
        };
        self.consume_speech();
    }

    fn blocks_typed(&mut self, typed: &str) {
        let Some(b) = self.blocks_ref() else { return };
        if !b.ready() {
            return;
        }
        if typed.eq_ignore_ascii_case("swap") {
            self.swap();
            return;
        }
        match b.live().into_iter().find(|&i| b.tray[i].q.typed(typed)) {
            Some(piece) => self.answer_block(piece),
            None => self.message = format!("No block has {typed}."),
        }
    }
}

// ------------------------------------------------- traffic on the start page

/// Cars driving by on the start screen while a game is chosen.
pub struct Traffic {
    pub cars: Vec<Car>,
    rand: Rng,
}

impl Traffic {
    pub fn new(mut rand: Rng) -> Self {
        let mut cars = Vec::new();
        for row in 1..=LANES {
            let mut car = new_car(row, 3.0 + rand.f32() * 4.0, &mut rand);
            car.threat = false;
            car.x = 80.0 + rand.f32() * (W - 160.0);
            cars.push(car);
        }
        Self { cars, rand }
    }

    pub fn update(&mut self, dt: f32) {
        for car in &mut self.cars {
            car.x += car.dir * car.speed * dt;
        }
        for i in 0..self.cars.len() {
            let car = &self.cars[i];
            if car.x < -200.0 || car.x > W + 200.0 {
                let row = car.row;
                let mut fresh = new_car(row, 3.0 + self.rand.f32() * 4.0, &mut self.rand);
                fresh.threat = false;
                self.cars[i] = fresh;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(game: Game, way: Way) -> Play {
        Play::new(game, way, Speed::Normal, &[3], true, Rng::new(42))
    }

    fn step(p: &mut Play, seconds: f32) {
        let mut t = 0.0;
        while t < seconds {
            p.update(0.02);
            t += 0.02;
        }
    }

    fn say(p: &mut Play, text: &str) {
        p.hear(vec![text.to_owned()], true);
    }

    #[test]
    fn combinations_follow_the_web_version() {
        assert_eq!(Game::Spelling.valid_way(Way::Blocks), Way::Road);
        assert_eq!(Game::Next.valid_way(Way::Bridge), Way::Bridge);
        assert_eq!(Game::Tables.valid_way(Way::Blocks), Way::Blocks);
        for g in Game::ALL {
            assert!(g.ways().contains(&Way::Road) && g.ways().contains(&Way::Bridge));
        }
    }

    #[test]
    fn time_limits_shrink_with_level_and_stretch_with_speed() {
        assert_eq!(time_limit(Game::Tables, 1, Speed::Normal), 9.0);
        assert_eq!(time_limit(Game::Tables, 50, Speed::Normal), 3.5);
        assert_eq!(time_limit(Game::Letters, 1, Speed::Relaxed), 15.0);
        assert!(time_limit(Game::Spelling, 1, Speed::Speedy) > 18.0);
    }

    #[test]
    fn missed_questions_come_back_two_questions_later() {
        let mut picker = Picker::default();
        let mut r = Rng::new(9);
        let first = picker.pick(Game::Tables, &[7], 1, &mut r);
        picker.retry_later(first.prompt.clone());
        let _ = picker.pick(Game::Tables, &[7], 1, &mut r);
        let again = picker.pick(Game::Tables, &[7], 1, &mut r);
        assert_eq!(prompt_key(&again.prompt), prompt_key(&first.prompt));
    }

    #[test]
    fn the_same_question_is_not_asked_twice_in_a_row() {
        let mut picker = Picker::default();
        let mut r = Rng::new(1);
        let mut last = String::new();
        for _ in 0..200 {
            let q = picker.pick(Game::Numbers, &[], 1, &mut r);
            let key = prompt_key(&q.prompt);
            assert_ne!(key, last);
            last = key;
        }
    }

    #[test]
    fn tables_questions_use_the_chosen_tables() {
        let mut picker = Picker::default();
        let mut r = Rng::new(4);
        for _ in 0..100 {
            let q = picker.pick(Game::Tables, &[3, 4], 1, &mut r);
            let Prompt::Times { a, b, .. } = q.prompt else { panic!() };
            assert!(a == 3 || a == 4);
            assert!((1..=12).contains(&b));
        }
    }

    #[test]
    fn judging_numbers_letters_colours_and_spelling() {
        let times = Question { id: 1, prompt: Prompt::Times { a: 6, b: 7, flip: false } };
        assert_eq!(times.hear(&["six times seven is forty two".into()], true, false), Verdict::Right);
        assert_eq!(times.hear(&["forty".into()], false, false), Verdict::Nothing);
        assert_eq!(times.hear(&["forty".into()], true, false), Verdict::Wrong("40".into()));
        assert_eq!(times.hear(&["one two three four five".into()], true, false), Verdict::Guess);
        let tens = Question { id: 1, prompt: Prompt::Times { a: 4, b: 10, flip: false } };
        assert_eq!(tens.hear(&["forty".into()], false, false), Verdict::Wait);
        assert_eq!(tens.hear(&["forty".into()], false, true), Verdict::Right);
        let letter = Question { id: 1, prompt: Prompt::Reading(Kind::Letters, "b") };
        assert_eq!(letter.hear(&["um bee".into()], false, false), Verdict::Right);
        assert_eq!(letter.hear(&["dee".into()], true, false), Verdict::Wrong("dee".into()));
        let colour = Question {
            id: 1,
            prompt: Prompt::Next(Sequence::Colour { shown: vec!["red", "blue", "red"], answer: "blue" }),
        };
        assert_eq!(colour.hear(&["blew".into()], false, false), Verdict::Right);
        assert!(colour.typed("Blue"));
        let seq = Question { id: 1, prompt: Prompt::Next(Sequence::Number { shown: vec![2, 4, 6], answer: 8 }) };
        assert_eq!(seq.hear(&["two four six eight".into()], true, false), Verdict::Right);
        assert!(seq.typed("8"));
        let spell = Question { id: 1, prompt: Prompt::Spelling(spelling::parse_sentence("The [yaht|yacht] sailed.")) };
        assert_eq!(spell.hear(&["why ay see aitch tee".into()], true, false), Verdict::Right);
        assert_eq!(spell.hear(&["why ay aitch tee".into()], true, false), Verdict::Wrong("y a h t".into()));
        assert!(spell.typed("Yacht."));
        assert!(!spell.typed("yaht"));
    }

    #[test]
    fn road_a_right_answer_hops_and_scores() {
        let mut p = play(Game::Tables, Way::Road);
        let answer = p.q.as_ref().unwrap().answer_text();
        say(&mut p, &answer);
        assert!(p.score >= 15, "score {}", p.score);
        step(&mut p, 0.3);
        let World::Road(road) = &p.world else { panic!() };
        assert_eq!(road.frog.row, 1);
        // On the road now, so a car comes for the next question.
        assert!(road.threat().is_some());
        assert!(p.q.is_some());
    }

    #[test]
    fn road_a_wrong_answer_says_what_was_heard() {
        let mut p = play(Game::Numbers, Way::Road);
        let answer: u32 = p.q.as_ref().unwrap().answer_text().parse().unwrap();
        let wrong = if answer == 3 { 4 } else { 3 };
        p.type_answer(&wrong.to_string());
        assert!(p.message.contains(&format!("Not {wrong}")));
        assert!(p.shake > 0.0);
    }

    #[test]
    fn road_three_cars_end_the_game_and_the_missed_question_comes_back() {
        let mut p = play(Game::Tables, Way::Road);
        let answer = p.q.as_ref().unwrap().answer_text();
        p.type_answer(&answer);
        step(&mut p, 0.3);
        let missed = p.q.clone().unwrap();
        step(&mut p, 10.0); // the car arrives
        assert_eq!(p.lives, 2);
        assert_eq!(p.shown.as_ref().unwrap().1, QState::Revealed);
        step(&mut p, 3.0);
        // two questions later the missed one is back
        let mut seen = false;
        for _ in 0..3 {
            if p.q.as_ref().map(|q| prompt_key(&q.prompt)) == Some(prompt_key(&missed.prompt)) {
                seen = true;
            }
            let a = p.q.as_ref().unwrap().answer_text();
            p.type_answer(&a);
            step(&mut p, 0.3);
        }
        assert!(seen);
        for _ in 0..40 {
            step(&mut p, 1.0);
        }
        assert!(p.over);
        assert_eq!(p.lives, 0);
    }

    #[test]
    fn road_reaching_the_far_side_scores_a_bonus_and_levels_up() {
        let mut p = play(Game::Numbers, Way::Road);
        for _ in 0..GOAL_ROW {
            let a = p.q.as_ref().unwrap().answer_text();
            p.type_answer(&a);
            step(&mut p, 0.3);
        }
        assert_eq!(p.banner.as_deref(), Some("You made it across"));
        step(&mut p, 2.0);
        assert_eq!(p.level, 2);
        assert!(p.score >= 50 + 6 * 15);
    }

    #[test]
    fn bridge_right_answer_crosses_and_three_wrong_answers_cost_a_life() {
        let mut p = play(Game::Tables, Way::Bridge);
        step(&mut p, 2.0);
        assert!(p.can_answer());
        let a = p.q.as_ref().unwrap().answer_text();
        p.type_answer(&a);
        assert!(p.score > 20);
        step(&mut p, 5.0);
        assert!(p.can_answer(), "next puzzle is ready");
        for _ in 0..TRIES {
            p.type_answer("1000");
            step(&mut p, 1.6);
        }
        assert_eq!(p.lives, 2);
        assert_eq!(p.shown.as_ref().unwrap().1, QState::Revealed);
    }

    #[test]
    fn bridge_layouts() {
        let q = Question { id: 1, prompt: Prompt::Number(1) };
        let (items, broken, _, mended) = bridge_layout(&q);
        assert_eq!(items.len(), 5);
        assert_eq!(broken, 0);
        assert_eq!(mended, PlankItem::Text("1".into()));
        assert_eq!(bridge_display(&q, QState::Ask), Display::Text("?, 2, 3, 4, 5".into()));
        let t = Question { id: 1, prompt: Prompt::Times { a: 3, b: 4, flip: true } };
        let (items, broken, _, _) = bridge_layout(&t);
        assert_eq!(items[0], PlankItem::Text("4".into()));
        assert_eq!(broken, 4);
    }

    #[test]
    fn blocks_answer_places_a_block_and_swaps_deal_a_new_tray() {
        let mut p = play(Game::Tables, Way::Blocks);
        let World::Blocks(b) = &p.world else { panic!() };
        let answer = b.tray[1].q.answer_text();
        let mut answers: Vec<String> = b.tray.iter().map(|x| x.q.answer_text()).collect();
        answers.dedup();
        assert_eq!(answers.len(), 3, "answers differ");
        say(&mut p, &answer);
        step(&mut p, 0.5);
        let World::Blocks(b) = &p.world else { panic!() };
        assert!(b.tray[1].used);
        assert!(b.board.iter().flatten().any(Option::is_some));
        assert!(p.score >= 11);
        say(&mut p, "swap");
        let World::Blocks(b) = &p.world else { panic!() };
        assert_eq!(b.swaps, SWAPS - 1);
        assert!(b.tray.iter().all(|x| !x.used));
    }

    #[test]
    fn blocks_a_run_of_numbers_is_a_guess() {
        let mut p = play(Game::Numbers, Way::Blocks);
        say(&mut p, "one two three four five six seven eight nine");
        assert_eq!(p.message, "One answer at a time.");
    }

    #[test]
    fn hints_step_through_and_stop_at_the_last() {
        let mut p = play(Game::Spelling, Way::Road);
        assert!(p.hints_left());
        p.show_hint();
        p.show_hint();
        p.show_hint();
        assert_eq!(p.hints_used, 2);
        assert!(!p.hints_left());
    }

    #[test]
    fn vocabulary_covers_the_answers() {
        let v = vocabulary(Game::Tables, Way::Blocks, &[12]);
        assert!(v.contains(&"one hundred and forty four".to_owned()));
        assert!(v.contains(&"swap".to_owned()));
        let spelling = vocabulary(Game::Spelling, Way::Road, &[]);
        assert!(spelling.contains(&"bee".to_owned()) && spelling.contains(&"z".to_owned()));
    }
}

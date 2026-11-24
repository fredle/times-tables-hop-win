//! "What comes next?": colour patterns (red, blue, red, blue, ?) and number
//! sequences (2, 4, 6, ?) that get harder with the level. Ported from the web
//! game's `next.js`.

use crate::rng::Rng;

/// The colours a pattern can use: name, the drawn colour, sound-alikes.
pub const COLOURS: [(&str, [u8; 3], &[&str]); 6] = [
    ("red", [0xE6, 0x39, 0x46], &["read"]),
    ("blue", [0x3A, 0x86, 0xFF], &["blew"]),
    ("green", [0x2F, 0xB4, 0x57], &[]),
    ("yellow", [0xFF, 0xD6, 0x0A], &["yello"]),
    ("orange", [0xF7, 0x7F, 0x00], &[]),
    ("purple", [0x9B, 0x5D, 0xE5], &[]),
];

pub fn colour_rgb(name: &str) -> [u8; 3] {
    COLOURS.iter().find(|(n, _, _)| *n == name).map(|c| c.1).unwrap_or([128, 128, 128])
}

#[derive(Clone, Debug, PartialEq)]
pub enum Sequence {
    Colour { shown: Vec<&'static str>, answer: &'static str },
    Number { shown: Vec<i64>, answer: i64 },
}

impl Sequence {
    /// One key per puzzle, so the same one is not asked twice in a row.
    pub fn key(&self) -> String {
        match self {
            Sequence::Colour { shown, .. } => shown.join(","),
            Sequence::Number { shown, .. } => shown.iter().map(i64::to_string).collect::<Vec<_>>().join(","),
        }
    }

    /// What is on screen: "2, 4, 6, ?" or the colour names.
    pub fn shown_text(&self) -> Vec<String> {
        match self {
            Sequence::Colour { shown, .. } => shown.iter().map(|s| (*s).to_owned()).collect(),
            Sequence::Number { shown, .. } => shown.iter().map(i64::to_string).collect(),
        }
    }

    pub fn answer_text(&self) -> String {
        match self {
            Sequence::Colour { answer, .. } => (*answer).to_owned(),
            Sequence::Number { answer, .. } => answer.to_string(),
        }
    }

    /// Spoken forms that count for a colour answer.
    pub fn accept(&self) -> Vec<String> {
        match self {
            Sequence::Colour { answer, .. } => {
                let mut out = vec![(*answer).to_owned()];
                if let Some((_, _, also)) = COLOURS.iter().find(|(n, _, _)| n == answer) {
                    out.extend(also.iter().map(|s| (*s).to_owned()));
                }
                out
            }
            Sequence::Number { .. } => Vec::new(),
        }
    }
}

fn colour_pattern(level: u32, rand: &mut Rng) -> Sequence {
    let count = if level >= 3 { 6 } else { 4 };
    let mut names: Vec<(f64, &'static str)> = COLOURS[..count].iter().map(|c| (rand.next_f64(), c.0)).collect();
    names.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (a, b, c) = (names[0].1, names[1].1, names[2].1);
    // The repeating unit. Level 1 only alternates two colours.
    let units: Vec<Vec<&'static str>> = if level == 1 {
        vec![vec![a, b]]
    } else {
        vec![vec![a, b], vec![a, b, b], vec![a, a, b], vec![a, b, c]]
    };
    let unit = rand.pick(&units).clone();
    // Two full repeats plus a bit, so the answer is not always the first colour.
    let shown_count = unit.len() * 2 + rand.below(unit.len());
    let shown = (0..shown_count).map(|i| unit[i % unit.len()]).collect();
    Sequence::Colour { shown, answer: unit[shown_count % unit.len()] }
}

fn number_sequence(level: u32, rand: &mut Rng) -> Sequence {
    // (step, lowest start, highest start); the start is kept on the step's
    // own counting pattern (2, 4, 6... not 3, 5, 7) to match skip counting.
    let mut rules: Vec<(i64, i64, i64)> = vec![(1, 1, 6)];
    if level >= 2 {
        rules.extend([(1, 5, 16), (-1, 5, 10)]);
    }
    if level >= 3 {
        rules.extend([(2, 2, 12), (10, 10, 60)]);
    }
    if level >= 4 {
        rules.extend([(5, 5, 35), (-2, 10, 20), (-10, 50, 100)]);
    }
    let (step, low, high) = *rand.pick(&rules);
    let size = step.abs();
    let slots = (high - low) / size + 1;
    let start = low + size * rand.below(slots as usize) as i64;
    let mut shown = vec![start, start + step, start + 2 * step];
    if level >= 2 && rand.next_f64() < 0.5 {
        shown.push(start + 3 * step);
    }
    let answer = shown[shown.len() - 1] + step;
    Sequence::Number { shown, answer }
}

/// A new puzzle for a level.
pub fn make_sequence(level: u32, rand: &mut Rng) -> Sequence {
    let colour_share = if level <= 2 { 0.5 } else { 0.3 };
    if rand.next_f64() < colour_share {
        colour_pattern(level, rand)
    } else {
        number_sequence(level, rand)
    }
}

/// Words the speech recogniser should expect in this game.
pub fn vocabulary() -> Vec<String> {
    let mut out: Vec<String> = COLOURS.iter().flat_map(|c| std::iter::once(c.0).chain(c.2.iter().copied())).map(str::to_owned).collect();
    out.extend((0..=110).map(crate::numbers::words));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_sequences_continue_by_a_constant_step_and_stay_sensible() {
        for level in 1..=6 {
            let mut rand = Rng::new(level as u64 * 97);
            for _ in 0..400 {
                let Sequence::Number { shown, answer } = make_sequence(level, &mut rand) else { continue };
                let step = shown[1] - shown[0];
                for (k, v) in shown.iter().enumerate() {
                    assert_eq!(*v, shown[0] + k as i64 * step);
                }
                assert_eq!(answer, shown[shown.len() - 1] + step);
                assert!((0..=150).contains(&answer), "answer {answer} out of range");
                assert!(shown.iter().all(|v| *v >= 0));
                if level == 1 {
                    assert_eq!(step, 1);
                }
            }
        }
    }

    #[test]
    fn colour_patterns_repeat_a_unit_and_the_answer_follows_it() {
        for level in 1..=5 {
            let mut rand = Rng::new(level as u64 * 31 + 7);
            for _ in 0..400 {
                let q = make_sequence(level, &mut rand);
                let accept = q.accept();
                let Sequence::Colour { shown, answer } = q else { continue };
                let mut full = shown.clone();
                full.push(answer);
                let unit = [2, 3].into_iter().find(|&n| full.iter().enumerate().all(|(k, c)| *c == full[k % n]));
                let unit = unit.unwrap_or_else(|| panic!("no repeating unit in {full:?}"));
                assert!(shown.len() >= unit * 2, "shows at least two repeats");
                assert!(full.iter().all(|c| COLOURS.iter().any(|x| x.0 == *c)));
                assert!(accept.contains(&answer.to_owned()));
                if level == 1 {
                    let mut distinct = full.clone();
                    distinct.sort();
                    distinct.dedup();
                    assert_eq!(distinct.len(), 2);
                }
            }
        }
    }

    #[test]
    fn both_kinds_appear_at_every_level() {
        for level in 1..=4 {
            let mut rand = Rng::new(level as u64);
            let kinds: Vec<bool> = (0..200).map(|_| matches!(make_sequence(level, &mut rand), Sequence::Colour { .. })).collect();
            assert!(kinds.contains(&true) && kinds.contains(&false));
        }
    }
}

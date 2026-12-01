//! Hints for every game. Each question has one or two, from a gentle nudge
//! to a stronger one; pressing Hint again moves on to the next. Ported from
//! the web game's `hints.js`.

use crate::i18n::{fill, t};
use crate::next::Sequence;

/// A hint line. `dots` is a row of dots to count, drawn after the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    pub text: String,
    pub dots: u32,
}

impl Hint {
    fn text(text: impl Into<String>) -> Self {
        Self { text: text.into(), dots: 0 }
    }
}

/// A word that starts with each letter's sound (x is heard at the end of fox).
const LETTER_WORDS: [(&str, &str); 26] = [
    ("a", "apple"), ("b", "bat"), ("c", "cat"), ("d", "dog"), ("e", "egg"), ("f", "fish"), ("g", "goat"),
    ("h", "hat"), ("i", "insect"), ("j", "jam"), ("k", "kite"), ("l", "leg"), ("m", "man"), ("n", "net"),
    ("o", "orange"), ("p", "pig"), ("q", "queen"), ("r", "rat"), ("s", "sun"), ("t", "tap"),
    ("u", "umbrella"), ("v", "van"), ("w", "web"), ("x", "fox"), ("y", "yes"), ("z", "zip"),
];

pub fn tables(x: u32, y: u32) -> Vec<Hint> {
    let first = if x == 1 || y == 1 {
        t().hint_times_one.to_owned()
    } else if x == 10 || y == 10 {
        fill(t().hint_times_ten, &[("n", &(if x == 10 { y } else { x }).to_string())])
    } else if x == 2 || y == 2 {
        fill(t().hint_times_two, &[("n", &(if x == 2 { y } else { x }).to_string())])
    } else {
        fill(t().hint_times_other, &[("x", &x.to_string()), ("a", &(y - 1).to_string()), ("b", &(x * (y - 1)).to_string())])
    };
    let counting: Vec<String> = (1..=y).map(|i| if i == y { "?".to_owned() } else { (x * i).to_string() }).collect();
    let count = fill(t().hint_count_steps, &[("x", &x.to_string()), ("y", &y.to_string()), ("list", &counting.join(", "))]);
    vec![Hint::text(first), Hint::text(count)]
}

pub fn numbers(n: u32, on_bridge: bool) -> Vec<Hint> {
    let neighbour = Hint::text(if n > 1 {
        fill(t().hint_after, &[("n", &(n - 1).to_string())])
    } else {
        t().hint_first.to_owned()
    });
    let count = Hint { text: t().hint_dots.to_owned(), dots: n };
    if on_bridge { vec![neighbour, count] } else { vec![count, neighbour] }
}

pub fn reading(item: &str) -> Vec<Hint> {
    if item.chars().count() == 1 {
        let word = LETTER_WORDS.iter().find(|(l, _)| *l == item).map(|(_, w)| *w).unwrap_or("apple");
        let template = if item == "x" { t().hint_sound_end } else { t().hint_sound_start };
        return vec![Hint::text(fill(template, &[("word", word)]))];
    }
    let letters: Vec<String> = item.chars().map(String::from).collect();
    vec![Hint::text(fill(t().hint_sound_out, &[("letters", &letters.join(" – "))]))]
}

/// The shortest run that the whole pattern repeats, e.g. [red, blue].
pub fn repeating_unit<T: PartialEq + Clone>(pattern: &[T]) -> Vec<T> {
    for n in 1..=pattern.len() {
        if pattern.iter().enumerate().all(|(i, v)| *v == pattern[i % n]) {
            return pattern[..n].to_vec();
        }
    }
    pattern.to_vec()
}

pub fn next(seq: &Sequence) -> Vec<Hint> {
    match seq {
        Sequence::Colour { shown, .. } => {
            let unit = repeating_unit(shown);
            vec![
                Hint::text(t().hint_repeat),
                Hint::text(fill(t().hint_pattern, &[("unit", &unit.join(", "))])),
            ]
        }
        Sequence::Number { shown, .. } => {
            let step = shown[1] - shown[0];
            let size = step.abs();
            let by = size.to_string();
            vec![
                Hint::text(if step > 0 { t().hint_bigger } else { t().hint_smaller }),
                Hint::text(match (step > 0, size == 1) {
                    (true, true) => t().hint_up_one.to_owned(),
                    (false, true) => t().hint_down_one.to_owned(),
                    (true, false) => fill(t().hint_up_n, &[("n", &by)]),
                    (false, false) => fill(t().hint_down_n, &[("n", &by)]),
                }),
            ]
        }
    }
}

/// First letter and length, then every other letter.
pub fn spelling(right: &str) -> Vec<Hint> {
    let letters: Vec<char> = right.to_lowercase().chars().collect();
    let first = letters.first().copied().unwrap_or('a');
    let every_other: Vec<String> = letters
        .iter()
        .enumerate()
        .map(|(i, c)| if i % 2 == 0 { c.to_string() } else { "_".to_owned() })
        .collect();
    vec![
        Hint::text(fill(t().hint_spell, &[("first", &first.to_string()), ("n", &letters.len().to_string())])),
        Hint::text(every_other.join(" ")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn times_tables_hints_never_give_the_answer_away() {
        for x in 1..=12 {
            for y in 1..=12 {
                let h = tables(x, y);
                assert_eq!(h.len(), 2);
                assert!(h[1].text.ends_with('?'));
                let counted: Vec<&str> = h[1].text.split(": ").nth(1).unwrap().split(", ").collect();
                assert_eq!(counted.len(), y as usize);
                if x > 2 && y > 2 && x != 10 && y != 10 {
                    assert!(h[0].text.contains(&(x * (y - 1)).to_string()));
                }
            }
        }
        assert!(tables(7, 10)[0].text.contains("7 with a 0"));
        assert!(tables(2, 9)[0].text.contains("double 9"));
        assert!(tables(1, 6)[0].text.contains("times 1"));
    }

    #[test]
    fn numbers_dots_to_count_and_the_number_before() {
        let h = numbers(5, false);
        assert_eq!(h[0], Hint { text: "Count the dots:".into(), dots: 5 });
        assert_eq!(h[1].text, "It is the number after 4.");
        assert_eq!(numbers(5, true)[0].text, "It is the number after 4.");
        assert!(numbers(1, false)[1].text.contains("first number"));
    }

    #[test]
    fn letters_and_words() {
        assert_eq!(reading("s")[0].text, "It is the sound at the start of “sun”.");
        assert!(reading("x")[0].text.contains("end of “fox”"));
        assert_eq!(reading("cat")[0].text, "Sound it out: c – a – t");
    }

    #[test]
    fn what_comes_next_describes_the_rule_without_the_answer() {
        assert_eq!(repeating_unit(&["red", "blue", "red", "blue", "red"]), ["red", "blue"]);
        assert_eq!(repeating_unit(&["a", "b", "b", "a", "b", "b", "a"]), ["a", "b", "b"]);
        let up = next(&Sequence::Number { shown: vec![2, 4, 6], answer: 8 });
        assert!(up[0].text.contains("bigger"));
        assert_eq!(up[1].text, "It goes up in steps of 2.");
        let down = next(&Sequence::Number { shown: vec![10, 9, 8], answer: 7 });
        assert_eq!(down[1].text, "It goes down by 1 each time.");
        let mut rand = Rng::new(5);
        for level in 1..=5 {
            for _ in 0..100 {
                let seq = crate::next::make_sequence(level, &mut rand);
                let hints = next(&seq);
                assert_eq!(hints.len(), 2);
                if let Sequence::Number { shown, answer } = &seq {
                    let step = (shown[1] - shown[0]).abs();
                    if *answer != step {
                        for h in &hints {
                            let words: Vec<&str> = h.text.split(|c: char| !c.is_ascii_digit()).collect();
                            assert!(!words.contains(&answer.to_string().as_str()), "{} gives away {answer}", h.text);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn spelling_first_letter_and_length_then_every_other_letter() {
        let h = spelling("library");
        assert_eq!(h[0].text, "It starts with “l”. Number of letters: 7.");
        assert_eq!(h[1].text, "l _ b _ a _ y");
        assert_eq!(spelling("Lightning")[1].text, "l _ g _ t _ i _ g");
    }
}

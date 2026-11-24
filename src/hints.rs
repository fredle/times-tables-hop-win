//! Hints for every game. Each question has one or two, from a gentle nudge
//! to a stronger one; pressing Hint again moves on to the next. Ported from
//! the web game's `hints.js`.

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
        "Anything times 1 stays the same.".to_owned()
    } else if x == 10 || y == 10 {
        format!("Times 10: write {} with a 0 on the end.", if x == 10 { y } else { x })
    } else if x == 2 || y == 2 {
        format!("Times 2 means double. What is double {}?", if x == 2 { y } else { x })
    } else {
        format!("{x} × {} = {}. Now add one more {x}.", y - 1, x * (y - 1))
    };
    let counting: Vec<String> = (1..=y).map(|i| if i == y { "?".to_owned() } else { (x * i).to_string() }).collect();
    let times = if y == 1 { "time" } else { "times" };
    vec![Hint::text(first), Hint::text(format!("Count in {x}s, {y} {times}: {}", counting.join(", ")))]
}

pub fn numbers(n: u32, on_bridge: bool) -> Vec<Hint> {
    let neighbour = Hint::text(if n > 1 {
        format!("It is the number after {}.", n - 1)
    } else {
        "It is the very first number you count.".to_owned()
    });
    let count = Hint { text: "Count the dots:".to_owned(), dots: n };
    if on_bridge { vec![neighbour, count] } else { vec![count, neighbour] }
}

pub fn reading(item: &str) -> Vec<Hint> {
    if item.chars().count() == 1 {
        let word = LETTER_WORDS.iter().find(|(l, _)| *l == item).map(|(_, w)| *w).unwrap_or("apple");
        let place = if item == "x" { "end" } else { "start" };
        return vec![Hint::text(format!("It is the sound at the {place} of “{word}”."))];
    }
    let letters: Vec<String> = item.chars().map(String::from).collect();
    vec![Hint::text(format!("Sound it out: {}", letters.join(" – ")))]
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
                Hint::text("Find the part that repeats. Say the colours out loud as you go."),
                Hint::text(format!("The pattern is {}, over and over.", unit.join(", "))),
            ]
        }
        Sequence::Number { shown, .. } => {
            let step = shown[1] - shown[0];
            let size = step.abs();
            let way = if step > 0 { "up" } else { "down" };
            vec![
                Hint::text(if step > 0 {
                    "The numbers get bigger. How much bigger each time?"
                } else {
                    "The numbers get smaller. How much smaller each time?"
                }),
                Hint::text(if size == 1 { format!("It goes {way} by 1 each time.") } else { format!("It goes {way} in {size}s.") }),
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
        Hint::text(format!("It starts with “{first}” and has {} letters.", letters.len())),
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
        assert_eq!(up[1].text, "It goes up in 2s.");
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
        assert_eq!(h[0].text, "It starts with “l” and has 7 letters.");
        assert_eq!(h[1].text, "l _ b _ a _ y");
        assert_eq!(spelling("Lightning")[1].text, "l _ g _ t _ i _ g");
    }
}

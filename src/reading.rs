//! Letters and simple three-letter words for the reading games, with the
//! things speech-to-text tends to write when a child says them. Ported from
//! the web game's `reading.js`.

/// Letter names, their sound-alikes ("see" for c), and rough spellings of
/// the phonics sounds ("buh" for b). Entries may be more than one word.
pub const LETTERS: [(&str, &[&str]); 26] = [
    ("a", &["ay", "eh", "hey", "ah"]),
    ("b", &["be", "bee", "buh"]),
    ("c", &["see", "sea", "cee", "kuh", "cuh"]),
    ("d", &["dee", "de", "duh"]),
    ("e", &["ee", "eh"]),
    ("f", &["ef", "eff", "fuh", "ff"]),
    ("g", &["gee", "jee", "guh"]),
    ("h", &["aitch", "haitch", "age", "huh"]),
    ("i", &["eye", "aye", "ih"]),
    ("j", &["jay", "juh"]),
    ("k", &["kay", "cay", "kuh"]),
    ("l", &["el", "ell", "elle", "luh"]),
    ("m", &["em", "mm", "mmm", "muh"]),
    ("n", &["en", "nn", "nuh"]),
    ("o", &["oh", "owe", "aw"]),
    ("p", &["pee", "pea", "puh"]),
    ("q", &["cue", "queue", "kew", "kyu"]),
    ("r", &["are", "ar", "ruh"]),
    ("s", &["es", "ess", "ss", "sss"]),
    ("t", &["tee", "tea", "tuh"]),
    ("u", &["you", "ewe", "yew", "uh"]),
    ("v", &["vee", "ve", "vuh"]),
    ("w", &["double u", "double you", "doubleu", "wuh"]),
    ("x", &["ex", "ecks", "eks"]),
    ("y", &["why", "wye", "yuh"]),
    ("z", &["zed", "zee", "zz", "zzz"]),
];

/// Word -> other spellings that sound the same.
pub const WORDS: [(&str, &[&str]); 56] = [
    ("cat", &["kat"]),
    ("dog", &[]),
    ("sun", &["son"]),
    ("hat", &[]),
    ("pig", &[]),
    ("bed", &[]),
    ("cup", &[]),
    ("red", &["read"]),
    ("bus", &[]),
    ("hen", &[]),
    ("fox", &[]),
    ("map", &[]),
    ("pen", &[]),
    ("pot", &[]),
    ("jam", &[]),
    ("net", &[]),
    ("zip", &[]),
    ("web", &[]),
    ("mum", &["mom", "mam"]),
    ("dad", &[]),
    ("run", &[]),
    ("sit", &[]),
    ("hop", &[]),
    ("big", &[]),
    ("top", &[]),
    ("leg", &[]),
    ("bag", &[]),
    ("van", &[]),
    ("six", &["6"]),
    ("ten", &["10"]),
    ("box", &[]),
    ("bug", &[]),
    ("mud", &[]),
    ("nut", &[]),
    ("pin", &[]),
    ("pan", &[]),
    ("log", &[]),
    ("jug", &[]),
    ("hug", &[]),
    ("wet", &[]),
    ("yes", &[]),
    ("bat", &[]),
    ("rat", &[]),
    ("mat", &[]),
    ("man", &[]),
    ("fan", &[]),
    ("jet", &[]),
    ("pet", &[]),
    ("vet", &[]),
    ("lip", &[]),
    ("hot", &[]),
    ("dot", &[]),
    ("cut", &[]),
    ("fun", &[]),
    ("bin", &["been"]),
    ("tap", &[]),
];

/// The two reading games.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Letters,
    Words,
}

fn table(kind: Kind) -> &'static [(&'static str, &'static [&'static str])] {
    match kind {
        Kind::Letters => &LETTERS,
        Kind::Words => &WORDS,
    }
}

/// Everything on screen in a game: ["a", "b", ...] or ["cat", "dog", ...].
pub fn items(kind: Kind) -> Vec<&'static str> {
    table(kind).iter().map(|(item, _)| *item).collect()
}

/// All the spoken forms that count as reading `item` correctly.
pub fn accepted(kind: Kind, item: &str) -> Vec<String> {
    let mut out = vec![item.to_owned()];
    if let Some((_, also)) = table(kind).iter().find(|(i, _)| *i == item) {
        out.extend(also.iter().map(|s| (*s).to_owned()));
    }
    out
}

/// The whole vocabulary of a game, for the speech recogniser.
pub fn vocabulary(kind: Kind) -> Vec<String> {
    match kind {
        Kind::Letters => LETTERS
            .iter()
            .flat_map(|(l, also)| std::iter::once(*l).chain(also.iter().copied()))
            .map(str::to_owned)
            .collect(),
        Kind::Words => items(Kind::Words).into_iter().map(str::to_owned).collect(),
    }
}

/// Lower case, letters and digits only, single spaces.
pub fn normalise(text: &str) -> String {
    crate::numbers::tokens(text).join(" ")
}

/// True when the transcript contains one of the accepted forms as whole words.
pub fn matches_spoken<S: AsRef<str>>(text: &str, accept: &[S]) -> bool {
    let said = format!(" {} ", normalise(text));
    accept.iter().any(|form| said.contains(&format!(" {} ", form.as_ref())))
}

/// The letters a spoken word could be: "bee" -> [b], "eh" -> [a, e].
pub fn letters_for(word: &str) -> Vec<char> {
    let mut out = Vec::new();
    for (letter, also) in LETTERS {
        if word == letter || also.contains(&word) {
            out.push(letter.chars().next().unwrap_or('a'));
        }
    }
    out
}

/// Did a child spell `word` out loud, letter by letter ("el eye bee are ay
/// are why")? Letter names, their sound-alikes and plain letters all count,
/// and a child who starts again partway still passes: the word only has to
/// appear somewhere in the run of letters said.
pub fn spelled_out(text: &str, word: &str) -> bool {
    let target: Vec<char> = word.to_lowercase().chars().filter(char::is_ascii_lowercase).collect();
    if target.is_empty() {
        return false;
    }
    let said = spoken_letters(text);
    said.windows(target.len())
        .any(|run| run.iter().zip(&target).all(|(options, want)| options.contains(want)))
}

/// Each spoken letter in a transcript, as the letters it could be. Words
/// that are not letters are skipped, so "um" or "no" do not break a run.
pub fn spoken_letters(text: &str) -> Vec<Vec<char>> {
    let norm = normalise(text).replace("double u", "doubleu").replace("double you", "doubleu");
    norm.split(' ')
        .filter(|w| !w.is_empty())
        .filter_map(|w| {
            let options = letters_for(w);
            (!options.is_empty()).then_some(options)
        })
        .collect()
}

/// The letters heard, for "I heard l i b r a r y": the first reading of each.
pub fn heard_letters(text: &str) -> String {
    spoken_letters(text)
        .iter()
        .map(|options| options[0].to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_names_sound_alikes_and_punctuation() {
        assert!(matches_spoken("B.", &accepted(Kind::Letters, "b")));
        assert!(matches_spoken("Bee", &accepted(Kind::Letters, "b")));
        assert!(matches_spoken("um, see", &accepted(Kind::Letters, "c")));
        assert!(matches_spoken("Double U.", &accepted(Kind::Letters, "w")));
        assert!(matches_spoken("zed", &accepted(Kind::Letters, "z")));
        assert!(!matches_spoken("bee", &accepted(Kind::Letters, "d")));
        assert!(!matches_spoken("because", &accepted(Kind::Letters, "b")));
    }

    #[test]
    fn words_whole_words_only_plus_sound_alikes() {
        assert!(matches_spoken("Cat.", &accepted(Kind::Words, "cat")));
        assert!(matches_spoken("is it son", &accepted(Kind::Words, "sun")));
        assert!(matches_spoken("6", &accepted(Kind::Words, "six")));
        assert!(!matches_spoken("bat", &accepted(Kind::Words, "cat")));
        assert!(!matches_spoken("catch", &accepted(Kind::Words, "cat")));
    }

    #[test]
    fn vocabulary() {
        assert_eq!(items(Kind::Letters).len(), 26);
        assert!(items(Kind::Words).iter().all(|w| w.len() == 3));
        assert!(super::vocabulary(Kind::Words).contains(&"dog".to_owned()));
        assert!(super::vocabulary(Kind::Letters).contains(&"bee".to_owned()));
    }

    #[test]
    fn spelling_out_loud() {
        assert!(spelled_out("el eye bee are ay are why", "library"));
        assert!(spelled_out("L I B R A R Y", "library"));
        assert!(spelled_out("l i b um l i b r a r y", "library"));
        assert!(spelled_out("double u e b", "web"));
        assert!(!spelled_out("l i b a r y", "library"));
        assert!(!spelled_out("library", "library"));
        assert_eq!(heard_letters("el eye bee"), "l i b");
    }
}

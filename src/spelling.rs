//! Spelling puzzles: a sentence with one misspelt word, to be spelt
//! correctly. Ported from the web game's `spelling.js` and
//! `spelling-words.js`.

use crate::rng::Rng;

/// One word in each is misspelt, written as [wrong|right]. Three bands,
/// roughly Year 4, Year 5 and Year 6 (ages 8 to 11).
pub const SENTENCES: [&[&str]; 3] = [
    &[
        "We borrowed three books from the [libary|library].",
        "My [favrite|favourite] fruit is mango.",
        "I [beleive|believe] the frog can jump that far.",
        "She rode her [bycicle|bicycle] to the park.",
        "It was a [suprise|surprise] party for Dad.",
        "My birthday is in [Febuary|February].",
        "He gave the wrong [anser|answer] by mistake.",
        "The two brothers look very [diffrent|different].",
        "I cannot [rember|remember] where I put my coat.",
        "The train will [arive|arrive] at noon.",
        "We live on the [oposite|opposite] side of the river.",
        "Please write your [adress|address] on the envelope.",
        "It will [probly|probably] rain this afternoon.",
        "She [cort|caught] the ball with one hand.",
        "The path goes [strait|straight] through the woods.",
        "We had [enuff|enough] cake for everyone.",
        "The old woman was [famus|famous] for her pies.",
        "The castle stood on a small [iland|island].",
        "Take your [medcine|medicine] after breakfast.",
        "The answer is [certan|certain] to be seven.",
        "Can you [discribe|describe] what you saw?",
        "The knight had the [strenth|strength] of ten men.",
    ],
    &[
        "It is [neccessary|necessary] to wear a helmet.",
        "Our [nieghbour|neighbour] has a noisy parrot.",
        "The [goverment|government] built a new bridge.",
        "That was an [excelent|excellent] goal.",
        "We ate at an Italian [restarant|restaurant].",
        "The [temprature|temperature] dropped below zero.",
        "I would [recomend|recommend] this book to anyone.",
        "She is [definately|definitely] coming to the party.",
        "He looked up the word in a [dictionery|dictionary].",
        "[Lightening|Lightning] flashed across the sky.",
        "We need the right [equiptment|equipment] to go climbing.",
        "The team won the [compitition|competition].",
        "There was a long [que|queue] outside the shop.",
        "Carrots are my least favourite [vegtable|vegetable].",
        "Please reply [imediately|immediately].",
        "The drums kept a steady [rythm|rhythm].",
        "My [stomache|stomach] was rumbling all morning.",
        "French is a beautiful [langauge|language].",
        "The [soldger|soldier] marched across the square.",
        "He has [fourty|forty] marbles in a jar.",
        "The ruins are from an [anchent|ancient] city.",
        "I pulled a [mussle|muscle] in my leg.",
    ],
    &[
        "The hotel can [accomodate|accommodate] sixty guests.",
        "I was too [embarassed|embarrassed] to speak.",
        "The puppy is very [mischievious|mischievous].",
        "It was a [priviledge|privilege] to meet the author.",
        "Her [pronounciation|pronunciation] of French is perfect.",
        "My [conscence|conscience] told me to own up.",
        "The storm had [disasterous|disastrous] results.",
        "We must protect the [enviroment|environment].",
        "Members of [parliment|parliament] voted last night.",
        "That noise is a real [nusance|nuisance].",
        "Please do not [exagerate|exaggerate] the size of the fish.",
        "The school [commitee|committee] meets on Mondays.",
        "She gave a [thurough|thorough] explanation.",
        "He came [twelth|twelfth] in the race.",
        "They can [garantee|guarantee] delivery by Friday.",
        "The shop sells a wide [vareity|variety] of cheese.",
        "It snows here [occassionally|occasionally] in winter.",
        "We sailed around the bay in a [yaht|yacht].",
        "The new rule caused a [controvesy|controversy].",
        "He seemed [desparate|desperate] to win.",
        "Their [existance|existence] was kept secret.",
        "There was [sufficent|sufficient] food for the journey.",
    ],
];

/// A word of a sentence: plain, or the misspelt one with what surrounds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Word {
    Plain(String),
    Broken { before: String, wrong: String, right: String, after: String },
}

impl Word {
    /// The word as shown: misspelt, or mended.
    pub fn show(&self, mended: bool) -> String {
        match self {
            Word::Plain(t) => t.clone(),
            Word::Broken { before, wrong, right, after } => {
                format!("{before}{}{after}", if mended { right } else { wrong })
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sentence {
    pub source: &'static str,
    pub words: Vec<Word>,
    pub broken_index: usize,
    pub wrong: String,
    pub right: String,
}

impl Sentence {
    #[cfg(test)]
    pub fn text(&self, mended: bool) -> String {
        self.words.iter().map(|w| w.show(mended)).collect::<Vec<_>>().join(" ")
    }
}

fn parse_word(token: &str) -> Word {
    let (Some(open), Some(bar), Some(close)) = (token.find('['), token.find('|'), token.find(']')) else {
        return Word::Plain(token.to_owned());
    };
    if !(open < bar && bar < close) {
        return Word::Plain(token.to_owned());
    }
    Word::Broken {
        before: token[..open].to_owned(),
        wrong: token[open + 1..bar].to_owned(),
        right: token[bar + 1..close].to_owned(),
        after: token[close + 1..].to_owned(),
    }
}

/// "We [beleive|believe] it." -> words with the misspelt one marked.
pub fn parse_sentence(source: &'static str) -> Sentence {
    let words: Vec<Word> = source.split_whitespace().map(parse_word).collect();
    let broken_index = words.iter().position(|w| matches!(w, Word::Broken { .. })).unwrap_or(0);
    let (wrong, right) = match &words.get(broken_index) {
        Some(Word::Broken { wrong, right, .. }) => (wrong.clone(), right.clone()),
        _ => (String::new(), String::new()),
    };
    Sentence { source, words, broken_index, wrong, right }
}

/// What the child typed, tidied for comparing: case and stray punctuation
/// do not matter.
pub fn tidy(typed: &str) -> String {
    typed
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || *c == '\'' || *c == '-')
        .collect()
}

/// Band of sentences (0, 1, 2) for a level: two levels on each, then the hardest.
pub fn band_for(level: u32) -> usize {
    ((level.max(1) - 1) / 2).min(SENTENCES.len() as u32 - 1) as usize
}

/// Hands out sentences for a game: none repeats until its band is used up,
/// and one that had to be given away comes round again.
#[derive(Default, Clone, Debug)]
pub struct Puzzles {
    used: Vec<&'static str>,
}

impl Puzzles {
    pub fn next(&mut self, level: u32, rand: &mut Rng) -> Sentence {
        let band = SENTENCES[band_for(level)];
        let mut unused: Vec<&'static str> = band.iter().copied().filter(|s| !self.used.contains(s)).collect();
        if unused.is_empty() {
            self.used.retain(|s| !band.contains(s));
            unused = band.to_vec();
        }
        let text = *rand.pick(&unused);
        self.used.push(text);
        parse_sentence(text)
    }

    pub fn forget(&mut self, source: &str) {
        self.used.retain(|s| *s != source);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sentence_has_exactly_one_misspelt_word_that_differs_from_the_right_one() {
        let mut seen = Vec::new();
        for band in SENTENCES {
            assert!(band.len() >= 20, "at least 20 sentences per band");
            for text in band {
                assert_eq!(text.matches('[').count(), 1, "{text}");
                let s = parse_sentence(text);
                assert!(matches!(s.words[s.broken_index], Word::Broken { .. }), "{text}");
                assert_ne!(s.wrong.to_lowercase(), s.right.to_lowercase(), "{text}");
                assert!(s.wrong.chars().all(|c| c.is_ascii_alphabetic()), "{text}");
                assert!(s.right.chars().all(|c| c.is_ascii_alphabetic()), "{text}");
                assert!(s.words.len() <= 9, "too long for the bridge: {text}");
                assert!(!seen.contains(&s.right), "repeated word: {}", s.right);
                seen.push(s.right.clone());
            }
        }
    }

    #[test]
    fn parsing_keeps_punctuation_and_capital_letters_with_the_word() {
        let s = parse_sentence("[Lightening|Lightning] flashed, then the sky.");
        assert_eq!(s.broken_index, 0);
        assert_eq!(s.right, "Lightning");
        let end = parse_sentence("We went to the [libary|library].");
        assert_eq!(
            end.words.last().unwrap(),
            &Word::Broken { before: String::new(), wrong: "libary".into(), right: "library".into(), after: ".".into() }
        );
        assert_eq!(end.words[0], Word::Plain("We".into()));
        assert_eq!(end.text(true), "We went to the library.");
    }

    #[test]
    fn typed_answers_ignore_case_spaces_and_stray_punctuation() {
        assert_eq!(tidy("  Library. "), "library");
        assert_eq!(tidy("LIGHTNING"), "lightning");
        assert_eq!(tidy("libary"), "libary");
    }

    #[test]
    fn levels_move_through_the_bands_and_stay_on_the_hardest() {
        let bands: Vec<usize> = [1, 2, 3, 4, 5, 6, 9].into_iter().map(band_for).collect();
        assert_eq!(bands, [0, 0, 1, 1, 2, 2, 2]);
    }

    #[test]
    fn no_sentence_repeats_until_the_band_is_used_up() {
        let mut p = Puzzles::default();
        let mut r = Rng::new(3);
        let band = SENTENCES[0].len();
        let mut got: Vec<&str> = (0..band).map(|_| p.next(1, &mut r).source).collect();
        got.sort();
        got.dedup();
        assert_eq!(got.len(), band);
        // The band starts over once used up.
        let _ = p.next(1, &mut r);
    }
}

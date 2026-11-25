//! Turns a speech transcript ("um fifty six", "56.", "one hundred and eight")
//! into the numbers it contains, and judges what a child said against a
//! number answer. Ported from the web game's `numbers.js`.

/// A number heard in a transcript.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heard {
    pub value: u64,
    /// The number is the last thing said and could still grow ("fifty" ->
    /// "fifty six"), so callers can wait a beat before trusting it.
    pub open: bool,
    /// A second reading of the number before it ("66" may be "six, six"),
    /// not something else that was said.
    pub repeat: bool,
    /// Not the answer itself but a number that sounds like it (40 for 14).
    pub near: bool,
}

fn unit(word: &str) -> Option<u64> {
    Some(match word {
        "zero" | "oh" => 0,
        // Things speech-to-text commonly hears instead of a lone number. In a
        // number game nobody is saying "sex", so a word that sounds like a
        // number is read as that number.
        "one" | "won" | "wan" => 1,
        "two" | "to" | "too" | "tu" => 2,
        "three" | "tree" | "free" => 3,
        "four" | "for" | "fore" | "far" => 4,
        "five" | "fife" | "fiver" => 5,
        "six" | "sex" | "sax" | "sick" | "sicks" | "sics" | "seks" => 6,
        "seven" | "sevin" => 7,
        "eight" | "ate" | "ape" => 8,
        "nine" | "nein" | "nan" => 9,
        "ten" | "tin" | "tan" => 10,
        "eleven" => 11,
        "twelve" => 12,
        "thirteen" => 13,
        "fourteen" => 14,
        "fifteen" => 15,
        "sixteen" | "sexteen" | "sixtine" => 16,
        "seventeen" => 17,
        "eighteen" => 18,
        "nineteen" => 19,
        _ => return None,
    })
}

fn tens(word: &str) -> Option<u64> {
    Some(match word {
        "twenty" | "twendy" => 20,
        "thirty" | "dirty" => 30,
        "forty" | "fourty" => 40,
        "fifty" => 50,
        "sixty" | "sexty" | "sexy" => 60,
        "seventy" => 70,
        "eighty" => 80,
        "ninety" => 90,
        _ => return None,
    })
}

/// The words of a transcript: lower case, digits kept, "1,000" joined up,
/// everything else a separator.
pub fn tokens(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    let mut cleaned = String::with_capacity(chars.len());
    for (i, &c) in chars.iter().enumerate() {
        // "1,000" -> "1000"
        if c == ','
            && i > 0
            && chars[i - 1].is_ascii_digit()
            && chars.get(i + 1).is_some_and(|n| n.is_ascii_digit())
        {
            continue;
        }
        cleaned.push(if c.is_ascii_lowercase() || c.is_ascii_digit() { c } else { ' ' });
    }
    cleaned.split_whitespace().map(str::to_owned).collect()
}

/// "66" -> 6, "4242" -> 42, "121212" -> 12: the number a child repeated, when
/// speech-to-text has run the repeats together into one string of digits.
fn repeated_part(digits: &str) -> Option<u64> {
    let n = digits.len();
    for len in 1..=n / 2 {
        if n % len != 0 {
            continue;
        }
        let part = &digits[..len];
        if !part.starts_with('0') && part.repeat(n / len) == digits {
            return part.parse().ok();
        }
    }
    None
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Last {
    None,
    Unit,
    Teen,
    Tens,
    Hundred,
    UnitDone,
}

/// The numbers in a transcript, in spoken order.
pub fn extract_numbers(text: &str) -> Vec<Heard> {
    let tokens = tokens(text);
    let mut out: Vec<Heard> = Vec::new();
    let mut cur: u64 = 0;
    let mut last = Last::None;
    fn flush(out: &mut Vec<Heard>, cur: &mut u64, last: &mut Last) {
        if *last != Last::None {
            out.push(Heard { value: *cur, open: false, repeat: false, near: false });
        }
        *cur = 0;
        *last = Last::None;
    }

    for (i, tok) in tokens.iter().enumerate() {
        let is_last_token = i + 1 == tokens.len();
        if tok.bytes().all(|b| b.is_ascii_digit()) {
            flush(&mut out, &mut cur, &mut last);
            // Live transcripts can show "50" for a moment before it becomes "56".
            let v: u64 = tok.parse().unwrap_or(u64::MAX);
            out.push(Heard { value: v, open: is_last_token && v >= 20 && v % 10 == 0, repeat: false, near: false });
            if let Some(part) = repeated_part(tok) {
                out.push(Heard { value: part, open: false, repeat: true, near: false });
            }
        } else if let Some(v) = unit(tok) {
            if v > 0 && v < 10 && last == Last::Tens {
                cur += v;
                last = Last::UnitDone;
            } else if v > 0 && last == Last::Hundred {
                cur += v;
                last = if v < 10 { Last::UnitDone } else { Last::Teen };
            } else {
                flush(&mut out, &mut cur, &mut last);
                cur = v;
                last = if v < 10 { Last::Unit } else { Last::Teen };
            }
        } else if let Some(v) = tens(tok) {
            if last == Last::Hundred {
                cur += v;
            } else if last == Last::Unit && (1..=9).contains(&cur) {
                cur = cur * 100 + v; // "one forty four"
            } else {
                flush(&mut out, &mut cur, &mut last);
                cur = v;
            }
            last = Last::Tens;
        } else if tok == "hundred" {
            if last == Last::Unit && (1..=9).contains(&cur) {
                cur *= 100;
            } else {
                flush(&mut out, &mut cur, &mut last);
                cur = 100; // "a hundred"
            }
            last = Last::Hundred;
        } else if tok == "teen" && last == Last::Unit && (3..=9).contains(&cur) {
            // "six teen" / "sex teen": the recogniser split "sixteen" in two.
            cur += 10;
            last = Last::Teen;
        } else if tok == "and" && last == Last::Hundred && !is_last_token {
            // "one hundred and eight": keep going
        } else {
            flush(&mut out, &mut cur, &mut last);
        }
    }

    let ended_open = last == Last::Tens || last == Last::Hundred;
    flush(&mut out, &mut cur, &mut last);
    if ended_open && let Some(end) = out.last_mut() {
        end.open = true;
    }
    out
}

/// Numbers a recogniser easily hears in place of `n`: "fourteen" and
/// "forty" sound alike, so 14 <-> 40, 15 <-> 50 and so on (also 114 <-> 140).
pub fn sounds_like(n: u64) -> Option<u64> {
    let (hundreds, rest) = (n - n % 100, n % 100);
    match rest {
        13..=19 => Some(hundreds + (rest - 10) * 10),
        30..=90 if rest % 10 == 0 => Some(hundreds + rest / 10 + 10),
        _ => None,
    }
}

/// What a child said, judged against a number answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Judgement {
    pub hit: Option<Heard>,
    /// Several different numbers in one go: a guess, not an answer.
    pub guess: bool,
    /// The last number heard in the main transcript, for "I heard ...".
    pub last: Option<u64>,
}

/// Most different numbers that still count as an answer (a try and a
/// correction).
pub const MAX_DIFFERENT: usize = 2;

/// `texts` is the transcript followed by any other readings the recogniser
/// offered; the answer counts if any of them contains it, so a repeat
/// ("forty, forty-two") or a correction ("twelve, no, eighteen") still
/// passes. Reeling off several numbers in one go ("six, seven, eight, nine")
/// is a guess and does not count. Numbers that are part of the question
/// (`shown`, the 3 and 4 of "3 x 4") are allowed, so reading the question
/// aloud is not a guess.
///
/// When no reading holds the answer exactly, a number that sounds like it
/// (40 for 14, see `sounds_like`) counts too; the hit then has `near` set.
pub fn judge_numbers<S: AsRef<str>>(texts: &[S], answer: u64, shown: &[u64], max_different: usize) -> Judgement {
    judge_numbers_near(texts, answer, shown, max_different, true)
}

/// `judge_numbers`, with sound-alikes counted only when `near` is true.
pub fn judge_numbers_near<S: AsRef<str>>(
    texts: &[S],
    answer: u64,
    shown: &[u64],
    max_different: usize,
    near: bool,
) -> Judgement {
    let mut guessed = false;
    let mut readings: Vec<Vec<Heard>> = Vec::new();
    let mut last = None;
    let list = texts.iter().map(AsRef::as_ref).filter(|t| !t.trim().is_empty());
    for (i, text) in list.enumerate() {
        let nums = extract_numbers(text);
        let mut different: Vec<u64> = nums
            .iter()
            .filter(|n| !n.repeat && !shown.contains(&n.value))
            .map(|n| n.value)
            .collect();
        different.sort_unstable();
        different.dedup();
        let guess = different.len() > max_different;
        if i == 0 {
            guessed = guess;
            last = nums.iter().filter(|n| !n.repeat).next_back().map(|n| n.value);
        }
        if guess {
            continue;
        }
        if let Some(hit) = nums.iter().find(|n| n.value == answer) {
            return Judgement { hit: Some(*hit), guess: false, last };
        }
        readings.push(nums);
    }
    if near && let Some(alike) = sounds_like(answer) {
        for nums in &readings {
            if let Some(hit) = nums.iter().find(|n| n.value == alike) {
                return Judgement { hit: Some(Heard { near: true, ..*hit }), guess: false, last };
            }
        }
    }
    Judgement { hit: None, guess: guessed, last }
}

const SMALL: [&str; 20] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
    "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

/// A number up to 999 in words, as a recogniser would expect it said:
/// "forty two", "one hundred and eight".
pub fn words(n: u32) -> String {
    match n {
        0..=19 => SMALL[n as usize].to_owned(),
        20..=99 => {
            let (t, u) = (n / 10, n % 10);
            if u == 0 { TENS[t as usize].to_owned() } else { format!("{} {}", TENS[t as usize], SMALL[u as usize]) }
        }
        _ => {
            let (h, rest) = (n / 100, n % 100);
            if rest == 0 {
                format!("{} hundred", SMALL[h as usize % 20])
            } else {
                format!("{} hundred and {}", SMALL[h as usize % 20], words(rest))
            }
        }
    }
}

/// Every way a child is likely to say `n`, for the speech grammar:
/// "one hundred and eight", "a hundred and eight", "one hundred eight",
/// "one oh eight" style forms are left out; "one forty four" is kept.
pub fn spoken_forms(n: u32) -> Vec<String> {
    let mut out = vec![words(n)];
    if (100..200).contains(&n) {
        let rest = n % 100;
        if rest == 0 {
            out.push("a hundred".to_owned());
        } else {
            out.push(format!("a hundred and {}", words(rest)));
            out.push(format!("one hundred {}", words(rest)));
            if rest >= 20 {
                out.push(format!("one {}", words(rest)));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(t: &str) -> Vec<u64> {
        extract_numbers(t).iter().map(|n| n.value).collect()
    }

    fn last_open(t: &str) -> bool {
        extract_numbers(t).last().unwrap().open
    }

    fn hit(texts: &[&str], answer: u64, shown: &[u64]) -> Option<u64> {
        judge_numbers(texts, answer, shown, MAX_DIFFERENT).hit.map(|h| h.value)
    }

    #[test]
    fn digits_and_words() {
        assert_eq!(values("56"), [56]);
        assert_eq!(values("56."), [56]);
        assert_eq!(values("fifty six"), [56]);
        assert_eq!(values("Fifty-six!"), [56]);
        assert_eq!(values("um is it twelve"), [12]);
        assert_eq!(values("seven"), [7]);
        assert_eq!(values("1,000"), [1000]);
    }

    #[test]
    fn hundreds() {
        assert_eq!(values("one hundred and forty four"), [144]);
        assert_eq!(values("a hundred and eight"), [108]);
        assert_eq!(values("one hundred"), [100]);
        assert_eq!(values("one forty four"), [144]);
        assert_eq!(values("one hundred twenty"), [120]);
        assert_eq!(values("one hundred and ten"), [110]);
    }

    #[test]
    fn several_numbers_and_corrections() {
        assert_eq!(values("fifty four no fifty six"), [54, 56]);
        assert_eq!(values("six seven"), [6, 7]);
        assert_eq!(values("twenty thirty"), [20, 30]);
    }

    #[test]
    fn homophones() {
        assert_eq!(values("ate"), [8]);
        assert_eq!(values("for"), [4]);
        assert_eq!(values("to"), [2]);
    }

    #[test]
    fn open_ended_tails() {
        assert!(last_open("fifty"));
        assert!(!last_open("fifty six"));
        assert!(last_open("one hundred"));
        assert!(!last_open("twelve"));
        assert!(last_open("Um, is it 100?"));
        assert!(!last_open("Um, is it 144?"));
        assert!(!last_open("56."));
    }

    #[test]
    fn no_numbers() {
        assert!(values("hello there").is_empty());
        assert!(values("").is_empty());
    }

    #[test]
    fn repeats_run_together_into_one_string_of_digits() {
        assert_eq!(values("66"), [66, 6]);
        assert_eq!(values("4242"), [4242, 42]);
        assert_eq!(values("777"), [777, 7]);
        assert_eq!(values("56"), [56]);
        assert_eq!(values("100"), [100]);
        assert_eq!(values("1010"), [1010, 10]);
        assert!(extract_numbers("66").iter().find(|n| n.value == 6).unwrap().repeat);
    }

    #[test]
    fn repeats_and_self_corrections_pass() {
        assert_eq!(hit(&["forty forty two"], 42, &[]), Some(42));
        assert_eq!(hit(&["forty 42"], 42, &[]), Some(42));
        assert_eq!(hit(&["twelve no eighteen"], 18, &[]), Some(18));
        assert_eq!(hit(&["six six"], 6, &[]), Some(6));
        assert_eq!(hit(&["66"], 6, &[]), Some(6));
        assert_eq!(hit(&["4242"], 42, &[]), Some(42));
        assert_eq!(hit(&["66"], 66, &[]), Some(66));
    }

    #[test]
    fn any_reading_from_the_recogniser_can_hold_the_answer() {
        assert_eq!(hit(&["forty to", "forty two"], 42, &[]), Some(42));
        assert_eq!(hit(&["for tea", "forty"], 40, &[]), Some(40));
        assert_eq!(hit(&["for tea", "thirty"], 40, &[]), None);
    }

    #[test]
    fn a_run_of_numbers_is_a_guess() {
        let r = judge_numbers(&["six seven eight nine"], 8, &[], MAX_DIFFERENT);
        assert_eq!(r.hit, None);
        assert!(r.guess);
        // A guess in one reading does not stop a clean reading from counting.
        assert_eq!(hit(&["six seven eight nine", "eight"], 8, &[]), Some(8));
        // Two tries in one breath is not a guess.
        assert_eq!(hit(&["twelve no fourteen"], 14, &[]), Some(14));
    }

    #[test]
    fn reading_the_question_aloud_is_not_a_guess() {
        assert_eq!(hit(&["three times four is twelve"], 12, &[3, 4]), Some(12));
        assert_eq!(hit(&["three times four is twelve"], 12, &[]), None);
    }

    #[test]
    fn words_that_only_sound_like_numbers_are_read_as_numbers() {
        assert_eq!(values("sex"), [6]);
        assert_eq!(values("forty sex"), [46]);
        assert_eq!(values("sexy"), [60]);
        assert_eq!(values("sexty three"), [63]);
        assert_eq!(values("sex teen"), [16]);
        assert_eq!(values("six teen"), [16]);
        assert_eq!(values("sexteen"), [16]);
        assert_eq!(hit(&["sex"], 6, &[]), Some(6));
    }

    #[test]
    fn sound_alike_teens_and_tens_count_as_the_answer() {
        assert_eq!(sounds_like(14), Some(40));
        assert_eq!(sounds_like(40), Some(14));
        assert_eq!(sounds_like(114), Some(140));
        assert_eq!(sounds_like(12), None);
        assert_eq!(sounds_like(20), None);
        assert_eq!(sounds_like(42), None);
        assert_eq!(hit(&["forty"], 14, &[]), Some(40));
        assert!(judge_numbers(&["forty"], 14, &[], MAX_DIFFERENT).hit.unwrap().near);
        assert_eq!(hit(&["fourteen"], 40, &[]), Some(14));
        assert_eq!(hit(&["sixty"], 16, &[]), Some(60));
        assert_eq!(hit(&["one hundred and forty"], 114, &[]), Some(140));
        // Only those pairs: 41 is not 14, 42 is not 24.
        assert_eq!(hit(&["forty one"], 14, &[]), None);
        assert_eq!(hit(&["forty two"], 24, &[]), None);
        // An exact answer in any reading beats a sound-alike in the first.
        assert!(!judge_numbers(&["forty", "fourteen"], 14, &[], MAX_DIFFERENT).hit.unwrap().near);
        // "forty" may still be growing into "forty four", so it stays open.
        assert!(judge_numbers(&["forty"], 14, &[], MAX_DIFFERENT).hit.unwrap().open);
        assert_eq!(judge_numbers_near(&["forty"], 14, &[], MAX_DIFFERENT, false).hit, None);
        // A run of numbers is still a guess.
        assert_eq!(hit(&["thirty forty fifty"], 14, &[]), None);
    }

    #[test]
    fn last_number_heard_for_the_wrong_answer_message() {
        assert_eq!(judge_numbers(&["forty no forty four"], 42, &[], 2).last, Some(44));
        assert_eq!(judge_numbers(&["66"], 7, &[], 2).last, Some(66));
        assert_eq!(judge_numbers(&["hello"], 7, &[], 2).last, None);
        assert_eq!(judge_numbers(&[""], 7, &[], 2).last, None);
    }

    #[test]
    fn number_words_read_back_as_the_same_number() {
        for n in 0..=144 {
            for form in spoken_forms(n) {
                assert_eq!(values(&form), [n as u64], "{form}");
            }
        }
        assert_eq!(words(42), "forty two");
        assert_eq!(words(108), "one hundred and eight");
    }
}

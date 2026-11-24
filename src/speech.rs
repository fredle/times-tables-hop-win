//! Listening. Speech is recognised on the PC by Windows' own recogniser
//! (Windows.Media.SpeechRecognition) with a grammar built from the words of
//! the game being played, which works offline; no audio leaves the PC.
//! Recognition runs on its own thread and sends what it hears to the app
//! over a channel. The game only sees the `Voice` trait, so it can be played
//! and tested with no microphone.

use std::sync::mpsc::{Receiver, Sender, channel};

/// Why voice answers are not available, each with what to do about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    NoMicrophone,
    MicrophoneBlocked,
    NoSpeechLanguage,
    Failed(String),
}

impl Problem {
    /// One short sentence: what is wrong and what to do.
    pub fn message(&self) -> String {
        match self {
            Problem::NoMicrophone => "No microphone found. Plug one in and start again, or type the answers.".to_owned(),
            Problem::MicrophoneBlocked => {
                "Windows is blocking the microphone. Allow desktop apps in Settings, Privacy and security, Microphone, or type the answers."
                    .to_owned()
            }
            Problem::NoSpeechLanguage => {
                "English speech recognition is not installed. Add it in Settings, Time and language, Speech, or type the answers."
                    .to_owned()
            }
            Problem::Failed(code) => format!("Speech recognition did not start ({code}). Type the answers for now."),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VoiceState {
    Off,
    Starting,
    Listening,
    Unavailable(Problem),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    State(VoiceState),
    /// Words heard in one turn (a stretch of speech between pauses). Partial
    /// results come with `is_final` false and may still change.
    Heard { turn: u64, text: String, alternates: Vec<String>, is_final: bool },
}

/// Something that listens.
pub trait Voice {
    /// Starts listening for these words and phrases.
    fn start(&mut self, phrases: Vec<String>);
    fn stop(&mut self);
    /// Finds out, without opening the microphone, whether listening can
    /// work: answers with `Off` or `Unavailable`.
    fn check(&mut self);
    /// What has happened since the last call.
    fn poll(&mut self) -> Vec<Event>;
}

/// Hears nothing: screenshot mode, and other systems.
pub struct Silent;

impl Voice for Silent {
    fn start(&mut self, _phrases: Vec<String>) {}
    fn stop(&mut self) {}
    fn check(&mut self) {}
    fn poll(&mut self) -> Vec<Event> {
        Vec::new()
    }
}

/// Keeps track of what in a turn has already been used. A turn can still
/// be going on when the next question appears, so the words already judged
/// are skipped and only the rest counts.
#[derive(Default, Debug)]
pub struct Transcript {
    last_turn: Option<u64>,
    last_words: usize,
    stale_turn: Option<u64>,
    stale_words: usize,
}

impl Transcript {
    /// Everything heard so far is used up.
    pub fn consume(&mut self) {
        self.stale_turn = self.last_turn;
        self.stale_words = self.last_words;
    }

    /// The transcript of a turn without its used-up words, followed by the
    /// recogniser's other readings (only for a turn not yet judged).
    pub fn take(&mut self, turn: u64, text: &str, alternates: &[String]) -> Vec<String> {
        let words: Vec<&str> = text.split_whitespace().collect();
        self.last_turn = Some(turn);
        self.last_words = words.len();
        let stale = self.stale_turn == Some(turn);
        let fresh = if stale { words.iter().skip(self.stale_words).copied().collect::<Vec<_>>().join(" ") } else { words.join(" ") };
        let mut out = vec![fresh.clone()];
        if !stale {
            out.extend(alternates.iter().filter(|a| !a.trim().is_empty() && **a != fresh).cloned());
        }
        out
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Phrases a grammar can hold: words only, no digits or bare consonant
/// runs like "sss" that have no pronunciation.
pub fn speakable(phrases: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in phrases {
        let p = p.trim().to_lowercase();
        if p.is_empty() || p.chars().any(|c| c.is_ascii_digit()) {
            continue;
        }
        let letters: Vec<char> = p.chars().filter(char::is_ascii_alphabetic).collect();
        let one_repeated = letters.len() > 1 && letters.iter().all(|c| *c == letters[0]);
        if one_repeated || out.contains(&p) {
            continue;
        }
        out.push(p);
    }
    out
}

/// An SRGS grammar: one or more of the phrases in a row, with anything else
/// ("um", a name) soaked up as filler, so "forty, no, forty two" and
/// "el eye bee" are heard as a whole.
pub fn grammar_xml(language: &str, phrases: &[String]) -> String {
    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    xml.push_str(&format!(
        "<grammar version=\"1.0\" xml:lang=\"{}\" root=\"answer\" xmlns=\"http://www.w3.org/2001/06/grammar\">\n",
        xml_escape(language)
    ));
    xml.push_str("  <rule id=\"answer\" scope=\"public\">\n    <item repeat=\"1-12\">\n      <one-of>\n");
    for p in speakable(phrases) {
        xml.push_str(&format!("        <item>{}</item>\n", xml_escape(&p)));
    }
    xml.push_str("        <item><ruleref special=\"GARBAGE\"/></item>\n");
    xml.push_str("      </one-of>\n    </item>\n  </rule>\n</grammar>\n");
    xml
}

/// The best language to listen in: the system's if it is English, else any
/// installed English. `None` when no English recogniser is installed.
pub fn choose_language(system: &str, installed: &[String]) -> Option<String> {
    let english = |tag: &str| tag.to_lowercase().starts_with("en");
    if english(system) && installed.iter().any(|t| t.eq_ignore_ascii_case(system)) {
        return Some(system.to_owned());
    }
    for preferred in ["en-GB", "en-US"] {
        if let Some(t) = installed.iter().find(|t| t.eq_ignore_ascii_case(preferred)) {
            return Some(t.clone());
        }
    }
    installed.iter().find(|t| english(t)).cloned()
}

enum Command {
    Check,
    Start(Vec<String>),
    Stop,
    /// The session ended by itself (long silence, audio trouble): open it
    /// again if it is still the current one.
    Restart(u64),
}

/// Windows speech recognition on a thread of its own.
pub struct WindowsVoice {
    commands: Sender<Command>,
    events: Receiver<Event>,
}

impl WindowsVoice {
    pub fn new(repaint: impl Fn() + Send + Sync + 'static) -> Self {
        let (commands, command_rx) = channel();
        let (event_tx, events) = channel();
        let restart = commands.clone();
        let _ = std::thread::Builder::new()
            .name("speech".into())
            .spawn(move || win::worker(command_rx, restart, event_tx, std::sync::Arc::new(repaint)));
        Self { commands, events }
    }
}

impl Voice for WindowsVoice {
    fn start(&mut self, phrases: Vec<String>) {
        let _ = self.commands.send(Command::Start(phrases));
    }

    fn stop(&mut self) {
        let _ = self.commands.send(Command::Stop);
    }

    fn check(&mut self) {
        let _ = self.commands.send(Command::Check);
    }

    fn poll(&mut self) -> Vec<Event> {
        self.events.try_iter().collect()
    }
}

#[cfg(windows)]
mod win {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::mpsc::{Receiver, Sender};

    use windows::Devices::Enumeration::{DeviceClass, DeviceInformation};
    use windows::Foundation::{TimeSpan, TypedEventHandler};
    use windows::Globalization::Language;
    use windows::Media::SpeechRecognition::{
        ISpeechRecognitionConstraint, SpeechContinuousRecognitionCompletedEventArgs,
        SpeechContinuousRecognitionResultGeneratedEventArgs, SpeechContinuousRecognitionSession,
        SpeechRecognitionConfidence, SpeechRecognitionGrammarFileConstraint,
        SpeechRecognitionHypothesisGeneratedEventArgs, SpeechRecognitionListConstraint, SpeechRecognitionResultStatus,
        SpeechRecognizer,
    };
    use windows::Storage::StorageFile;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    use windows_collections::IIterable;
    use windows_core::{HSTRING, Interface, PCWSTR};

    use super::{Command, Event, Problem, VoiceState};

    type Repaint = Arc<dyn Fn() + Send + Sync>;

    /// Sends an event to the app and wakes its window up.
    #[derive(Clone)]
    struct Notify {
        tx: Sender<Event>,
        repaint: Repaint,
    }

    impl Notify {
        fn send(&self, e: Event) {
            let _ = self.tx.send(e);
            (self.repaint)();
        }
    }

    struct Session {
        recognizer: SpeechRecognizer,
        session: SpeechContinuousRecognitionSession,
        phrases: Vec<String>,
        id: u64,
    }

    impl Session {
        fn close(self) {
            if let Ok(op) = self.session.CancelAsync() {
                let _ = op.join();
            }
            let _ = self.recognizer.Close();
        }
    }

    pub(super) fn worker(commands: Receiver<Command>, restart: Sender<Command>, events: Sender<Event>, repaint: Repaint) {
        // SAFETY: called once on this thread before any other COM use.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let notify = Notify { tx: events, repaint };
        let send = |e: Event| notify.send(e);
        let turn = Arc::new(AtomicU64::new(0));
        let mut current: Option<Session> = None;
        let mut next_id = 0u64;
        while let Ok(command) = commands.recv() {
            let phrases = match command {
                Command::Check => {
                    if current.is_none() {
                        send(Event::State(match precheck() {
                            Ok(_) => VoiceState::Off,
                            Err(problem) => VoiceState::Unavailable(problem),
                        }));
                    }
                    continue;
                }
                Command::Start(phrases) => phrases,
                Command::Stop => {
                    if let Some(s) = current.take() {
                        s.close();
                    }
                    send(Event::State(VoiceState::Off));
                    continue;
                }
                Command::Restart(id) => match current.take() {
                    Some(s) if s.id == id => {
                        let phrases = s.phrases.clone();
                        s.close();
                        phrases
                    }
                    other => {
                        current = other;
                        continue;
                    }
                },
            };
            if let Some(s) = current.take() {
                s.close();
            }
            send(Event::State(VoiceState::Starting));
            next_id += 1;
            match open(&phrases, next_id, &turn, &notify, &restart) {
                Ok(session) => {
                    current = Some(session);
                    send(Event::State(VoiceState::Listening));
                }
                Err(problem) => send(Event::State(VoiceState::Unavailable(problem))),
            }
        }
        if let Some(s) = current.take() {
            s.close();
        }
    }

    fn installed_languages() -> Vec<String> {
        let Ok(list) = SpeechRecognizer::SupportedGrammarLanguages() else { return Vec::new() };
        let mut out = Vec::new();
        for i in 0..list.Size().unwrap_or(0) {
            if let Ok(lang) = list.GetAt(i)
                && let Ok(tag) = lang.LanguageTag()
            {
                out.push(tag.to_string());
            }
        }
        out
    }

    fn has_microphone() -> bool {
        DeviceInformation::FindAllAsyncDeviceClass(DeviceClass::AudioCapture)
            .and_then(|op| op.join())
            .and_then(|list| list.Size())
            .map(|n| n > 0)
            // If Windows cannot say, try anyway and let starting tell.
            .unwrap_or(true)
    }

    fn registry_says_deny(root: HKEY, key: &str) -> bool {
        let key = HSTRING::from(key);
        let value = HSTRING::from("Value");
        let mut buf = [0u16; 32];
        let mut size = std::mem::size_of_val(&buf) as u32;
        // SAFETY: the buffer and its size are valid for the call.
        let status = unsafe {
            RegGetValueW(
                root,
                PCWSTR(key.as_ptr()),
                PCWSTR(value.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if status.is_err() {
            return false;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len]).eq_ignore_ascii_case("deny")
    }

    /// Windows' privacy switches for the microphone: all apps, and desktop
    /// apps like this one.
    fn microphone_blocked() -> bool {
        const STORE: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
        registry_says_deny(HKEY_LOCAL_MACHINE, &STORE.replace("Software", "SOFTWARE"))
            || registry_says_deny(HKEY_CURRENT_USER, STORE)
            || registry_says_deny(HKEY_CURRENT_USER, &format!(r"{STORE}\NonPackaged"))
    }

    /// The language to listen in, or why listening cannot work.
    fn precheck() -> Result<String, Problem> {
        let system = SpeechRecognizer::SystemSpeechLanguage()
            .and_then(|l| l.LanguageTag())
            .map(|t| t.to_string())
            .unwrap_or_default();
        let Some(tag) = super::choose_language(&system, &installed_languages()) else {
            return Err(Problem::NoSpeechLanguage);
        };
        if !has_microphone() {
            return Err(Problem::NoMicrophone);
        }
        if microphone_blocked() {
            return Err(Problem::MicrophoneBlocked);
        }
        Ok(tag)
    }

    fn failed(e: windows_core::Error) -> Problem {
        // 0x80070005 is "access denied": the privacy switch, or a policy.
        if e.code().0 as u32 == 0x8007_0005 {
            Problem::MicrophoneBlocked
        } else {
            Problem::Failed(format!("0x{:08X}", e.code().0 as u32))
        }
    }

    fn compile_grammar(recognizer: &SpeechRecognizer, language: &str, phrases: &[String]) -> windows_core::Result<bool> {
        let path = std::env::temp_dir().join(format!("times-tables-hop-{}.grxml", std::process::id()));
        std::fs::write(&path, super::grammar_xml(language, phrases)).map_err(|_| windows_core::Error::from_hresult(windows_core::HRESULT(0x8007_0002u32 as i32)))?;
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()?;
        let constraint = SpeechRecognitionGrammarFileConstraint::Create(&file)?;
        recognizer.Constraints()?.Append(&constraint.cast::<ISpeechRecognitionConstraint>()?)?;
        let result = recognizer.CompileConstraintsAsync()?.join()?;
        Ok(result.Status()? == SpeechRecognitionResultStatus::Success)
    }

    /// For the hand-run test: does each game's grammar compile here?
    #[cfg(test)]
    pub(super) fn grammar_compiles(phrases: &[String]) -> Result<(String, bool), String> {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let system = SpeechRecognizer::SystemSpeechLanguage().and_then(|l| l.LanguageTag()).map(|t| t.to_string()).unwrap_or_default();
        let tag = super::choose_language(&system, &installed_languages()).ok_or("no English recogniser")?;
        let language = Language::CreateLanguage(&HSTRING::from(tag.as_str())).map_err(|e| e.to_string())?;
        let recognizer = SpeechRecognizer::Create(&language).map_err(|e| e.to_string())?;
        let ok = compile_grammar(&recognizer, &tag, phrases).map_err(|e| e.to_string())?;
        let _ = recognizer.Close();
        Ok((tag, ok))
    }

    fn compile_list(recognizer: &SpeechRecognizer, phrases: &[String]) -> windows_core::Result<SpeechRecognitionResultStatus> {
        let constraints = recognizer.Constraints()?;
        constraints.Clear()?;
        let words: Vec<HSTRING> = super::speakable(phrases).iter().map(HSTRING::from).collect();
        let list = SpeechRecognitionListConstraint::Create(&IIterable::<HSTRING>::from(words))?;
        constraints.Append(&list.cast::<ISpeechRecognitionConstraint>()?)?;
        recognizer.CompileConstraintsAsync()?.join()?.Status()
    }

    fn open(
        phrases: &[String],
        id: u64,
        turn: &Arc<AtomicU64>,
        events: &Notify,
        restart: &Sender<Command>,
    ) -> Result<Session, Problem> {
        let tag = precheck()?;
        let language = Language::CreateLanguage(&HSTRING::from(tag.as_str())).map_err(failed)?;
        let recognizer = SpeechRecognizer::Create(&language).map_err(failed)?;
        // A grammar hears several words in a row; a plain list is the fallback.
        if !compile_grammar(&recognizer, &tag, phrases).unwrap_or(false) {
            let status = compile_list(&recognizer, phrases).map_err(failed)?;
            if status != SpeechRecognitionResultStatus::Success {
                let _ = recognizer.Close();
                return Err(if status == SpeechRecognitionResultStatus::GrammarLanguageMismatch {
                    Problem::NoSpeechLanguage
                } else {
                    Problem::Failed(format!("grammar status {}", status.0))
                });
            }
        }
        let session = recognizer.ContinuousRecognitionSession().map_err(failed)?;
        // Keep listening through long quiet stretches.
        let _ = session.SetAutoStopSilenceTimeout(TimeSpan { Duration: 10_000_000 * 60 * 60 });

        let (tx, t) = (events.clone(), turn.clone());
        recognizer
            .HypothesisGenerated(&TypedEventHandler::<SpeechRecognizer, SpeechRecognitionHypothesisGeneratedEventArgs>::new(
                move |_, args| {
                    let text = args.ok()?.Hypothesis()?.Text()?.to_string();
                    let turn = t.load(Ordering::SeqCst);
                    tx.send(Event::Heard { turn, text, alternates: Vec::new(), is_final: false });
                    Ok(())
                },
            ))
            .map_err(failed)?;

        let (tx, t) = (events.clone(), turn.clone());
        session
            .ResultGenerated(&TypedEventHandler::<
                SpeechContinuousRecognitionSession,
                SpeechContinuousRecognitionResultGeneratedEventArgs,
            >::new(move |_, args| {
                let result = args.ok()?.Result()?;
                let turn = t.fetch_add(1, Ordering::SeqCst);
                let rejected = result.Confidence()? == SpeechRecognitionConfidence::Rejected;
                let text = if rejected { String::new() } else { result.Text()?.to_string() };
                let mut alternates = Vec::new();
                if !rejected && let Ok(list) = result.GetAlternates(3) {
                    for i in 0..list.Size().unwrap_or(0) {
                        if let Ok(alt) = list.GetAt(i)
                            && alt.Confidence().is_ok_and(|c| c != SpeechRecognitionConfidence::Rejected)
                            && let Ok(t) = alt.Text()
                        {
                            alternates.push(t.to_string());
                        }
                    }
                }
                tx.send(Event::Heard { turn, text, alternates, is_final: true });
                Ok(())
            }))
            .map_err(failed)?;

        let (tx, again) = (events.clone(), restart.clone());
        session
            .Completed(&TypedEventHandler::<SpeechContinuousRecognitionSession, SpeechContinuousRecognitionCompletedEventArgs>::new(
                move |_, args| {
                    let status = args.ok()?.Status()?;
                    if status == SpeechRecognitionResultStatus::MicrophoneUnavailable {
                        let problem = if microphone_blocked() { Problem::MicrophoneBlocked } else { Problem::NoMicrophone };
                        tx.send(Event::State(VoiceState::Unavailable(problem)));
                    } else if status != SpeechRecognitionResultStatus::UserCanceled {
                        // Timed out or lost the audio for a moment: carry on.
                        let _ = again.send(Command::Restart(id));
                    }
                    Ok(())
                },
            ))
            .map_err(failed)?;

        if let Err(e) = session.StartAsync().and_then(|op| op.join()) {
            let _ = recognizer.Close();
            return Err(failed(e));
        }
        Ok(Session { recognizer, session, phrases: phrases.to_vec(), id })
    }
}

#[cfg(not(windows))]
mod win {
    use std::sync::mpsc::{Receiver, Sender};

    use super::{Command, Event, Problem, VoiceState};

    pub(super) fn worker(commands: Receiver<Command>, _restart: Sender<Command>, events: Sender<Event>, repaint: std::sync::Arc<dyn Fn() + Send + Sync>) {
        while let Ok(command) = commands.recv() {
            let state = match command {
                Command::Start(_) => VoiceState::Unavailable(Problem::Failed("not Windows".into())),
                _ => VoiceState::Off,
            };
            let _ = events.send(Event::State(state));
            repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_question_skips_the_words_already_used_in_a_turn() {
        let mut t = Transcript::default();
        assert_eq!(t.take(1, "forty", &[]), ["forty"]);
        assert_eq!(t.take(1, "forty two", &["forty to".into()]), ["forty two", "forty to"]);
        t.consume();
        // The same turn goes on: only the new words count.
        assert_eq!(t.take(1, "forty two seven", &["x".into()]), ["seven"]);
        // A new turn starts clean.
        assert_eq!(t.take(2, "nine", &[]), ["nine"]);
    }

    #[test]
    fn grammar_lists_speakable_phrases_and_escapes() {
        let phrases: Vec<String> = ["bee", "sss", "6", "forty two", "a&b", "bee"].iter().map(|s| s.to_string()).collect();
        assert_eq!(speakable(&phrases), ["bee", "forty two", "a&b"]);
        let xml = grammar_xml("en-GB", &phrases);
        assert!(xml.contains("xml:lang=\"en-GB\""));
        assert!(xml.contains("<item>forty two</item>"));
        assert!(xml.contains("a&amp;b"));
        assert!(!xml.contains("<item>sss</item>"));
        assert!(xml.contains("GARBAGE"));
    }

    #[test]
    fn english_is_chosen_when_installed() {
        let installed: Vec<String> = ["de-DE", "en-US", "en-GB"].iter().map(|s| s.to_string()).collect();
        assert_eq!(choose_language("en-US", &installed).as_deref(), Some("en-US"));
        assert_eq!(choose_language("de-DE", &installed).as_deref(), Some("en-GB"));
        assert_eq!(choose_language("de-DE", &["de-DE".to_owned()]), None);
        assert_eq!(choose_language("en-AU", &["en-IN".to_owned()]).as_deref(), Some("en-IN"));
    }

    /// Talks to the real Windows recogniser: checks, compiles the times
    /// tables grammar and opens the microphone for a few seconds. Run by hand
    /// with `cargo test --release -- --ignored --nocapture real_recogniser`.
    #[test]
    #[ignore]
    fn real_recogniser_starts_or_says_why_not() {
        let mut voice = WindowsVoice::new(|| {});
        voice.check();
        std::thread::sleep(std::time::Duration::from_secs(3));
        for e in voice.poll() {
            println!("check: {e:?}");
        }
        voice.start(crate::game::vocabulary(crate::game::Game::Tables, crate::game::Way::Blocks, &[2, 5, 10]));
        std::thread::sleep(std::time::Duration::from_secs(6));
        let events = voice.poll();
        for e in &events {
            println!("start: {e:?}");
        }
        voice.stop();
        std::thread::sleep(std::time::Duration::from_secs(2));
        for e in voice.poll() {
            println!("stop: {e:?}");
        }
        assert!(events.iter().any(|e| matches!(e, Event::State(VoiceState::Listening | VoiceState::Unavailable(_)))));
    }

    /// Compiles every game's grammar with the installed recogniser (no
    /// microphone needed). Run by hand like the test above.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn real_grammars_compile() {
        use crate::game::{Game, Way, vocabulary};
        for game in Game::ALL {
            let result = win::grammar_compiles(&vocabulary(game, Way::Blocks, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]));
            println!("{}: {result:?}", game.label());
            assert_eq!(result.map(|r| r.1), Ok(true));
        }
    }

    #[test]
    fn every_problem_says_what_to_do() {
        for p in [Problem::NoMicrophone, Problem::MicrophoneBlocked, Problem::NoSpeechLanguage, Problem::Failed("x".into())] {
            let m = p.message();
            assert!(m.contains("type the answers") || m.contains("Type the answers"), "{m}");
            assert!(!m.contains('!'));
        }
    }
}

//! "What would make this better?" - a link in the footer that opens a small
//! box for a note to the developer, sent anonymously to the factory's
//! feedback server. Factory-owned: keep this file as-is.
//!
//! The server URL is baked in at scaffold time from app-factory's
//! `config.json` `feedbackUrl`. When that was empty the link is not shown.
//!
//! Apps for children use `Feedback::grown_ups_only()`: the link then reads
//! "For grown-ups" and the box opens behind a sum a child can't do (two
//! two-digit numbers multiplied), as app stores expect of a parental gate.

use std::sync::mpsc;
use std::time::Duration;

use eframe::egui;

use crate::theme;

const URL: &str = "https://feedback.leatham.net/v1/feedback";
const APP: &str = "times-tables-hop-win";
const MAX_CHARS: usize = 2000;

pub fn enabled() -> bool {
    URL.starts_with("http")
}

#[derive(Default)]
enum State {
    #[default]
    Closed,
    Gate { a: u32, b: u32, answer: String, wrong: bool },
    Editing { error: Option<String> },
    Sending(mpsc::Receiver<Result<(), String>>),
    Sent,
}

#[derive(Default)]
pub struct Feedback {
    state: State,
    text: String,
    gated: bool,
}

/// Two numbers from 13 to 29, different each time the gate opens.
fn gate_numbers() -> (u32, u32) {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() ^ d.as_secs() as u32)
        .unwrap_or(7);
    (13 + n % 17, 13 + (n / 17) % 17)
}

/// Whether `answer` is `a` times `b`, allowing spaces and thousands commas.
pub fn gate_passes(a: u32, b: u32, answer: &str) -> bool {
    let digits: String = answer.chars().filter(|c| !c.is_whitespace() && *c != ',').collect();
    digits.parse::<u32>().is_ok_and(|n| n == a * b)
}

impl Feedback {
    /// For apps used by children: a grown-ups' link and a gate before the box.
    pub fn grown_ups_only() -> Self {
        Self { gated: true, ..Default::default() }
    }

    /// The footer link. Draws nothing when no server was configured.
    pub fn link(&mut self, ui: &mut egui::Ui) {
        if !enabled() {
            return;
        }
        let p = theme::palette(ui.ctx());
        let label = if self.gated { "For grown-ups: what would make this better?" } else { "What would make this better?" };
        let text = egui::RichText::new(label)
            .font(theme::small())
            .color(p.accent_text);
        if ui
            .add(egui::Label::new(text).sense(egui::Sense::click()))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            self.open();
        }
    }

    pub fn open(&mut self) {
        if matches!(self.state, State::Closed | State::Sent) {
            if matches!(self.state, State::Sent) {
                self.text.clear();
            }
            self.state = if self.gated {
                let (a, b) = gate_numbers();
                State::Gate { a, b, answer: String::new(), wrong: false }
            } else {
                State::Editing { error: None }
            };
        }
    }

    /// The box itself, as a modal over the window. Call every frame.
    /// `offline` (screenshot mode) never sends anything.
    pub fn show(&mut self, ctx: &egui::Context, version: &str, offline: bool) {
        if let State::Sending(rx) = &self.state {
            match rx.try_recv() {
                Ok(Ok(())) => self.state = State::Sent,
                Ok(Err(_)) | Err(mpsc::TryRecvError::Disconnected) => {
                    self.state = State::Editing {
                        error: Some("Couldn't send it. Check your connection and try again.".into()),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if matches!(self.state, State::Closed) {
            return;
        }

        let p = theme::palette(ctx);
        let mut close = false;
        let mut send = false;
        let mut gate_try = false;
        let modal = egui::Modal::new(egui::Id::new("feedback"))
            .frame(theme::card(p).inner_margin(egui::Margin::same(20)))
            .show(ctx, |ui| {
                // Fits the window down to its minimum width.
                ui.set_width((ui.ctx().content_rect().width() - 80.0).clamp(240.0, 380.0));
                ui.label(
                    egui::RichText::new("What would make this better?")
                        .font(theme::title())
                        .color(p.text),
                );
                ui.add_space(4.0);
                if let State::Gate { a, b, answer, wrong } = &mut self.state {
                    ui.label(egui::RichText::new("This is for grown-ups. Answer this first.").color(p.muted));
                    ui.add_space(12.0);
                    ui.label(egui::RichText::new(format!("What is {a} × {b}?")).color(p.text));
                    ui.add_space(6.0);
                    let field = ui.add(
                        egui::TextEdit::singleline(answer)
                            .hint_text("Answer")
                            .char_limit(6)
                            .desired_width(120.0),
                    );
                    if answer.is_empty() && !field.has_focus() {
                        field.request_focus();
                    }
                    let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if *wrong {
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new("That's not it. Here's another one.")
                                .font(theme::small())
                                .color(p.error),
                        );
                    }
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        let ready = !answer.trim().is_empty();
                        if ui.add(theme::primary_button(p, "Continue", ready, 120.0)).clicked() || (enter && ready) {
                            gate_try = true;
                        }
                        if ui.add(theme::secondary_button(p, "Cancel")).clicked() {
                            close = true;
                        }
                    });
                    return;
                }
                if let State::Sent = self.state {
                    ui.label(egui::RichText::new("Thank you. Every note is read.").color(p.muted));
                    ui.add_space(16.0);
                    if ui.add(theme::primary_button(p, "Close", true, ui.available_width())).clicked() {
                        close = true;
                    }
                    return;
                }

                ui.label(
                    egui::RichText::new(
                        "Something missing, confusing or annoying? Tell the developer. \
                         Only your note and the app version are sent, never your name or email.",
                    )
                    .color(p.muted),
                );
                ui.add_space(12.0);
                let sending = matches!(self.state, State::Sending(_));
                let note = ui.add_enabled(
                    !sending,
                    egui::TextEdit::multiline(&mut self.text)
                        .hint_text("It would be better if...")
                        .char_limit(MAX_CHARS)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                );
                if self.text.is_empty() && !sending && !note.has_focus() {
                    note.request_focus();
                }
                if let State::Editing { error: Some(e) } = &self.state {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(e).font(theme::small()).color(p.error));
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let ready = !sending && !self.text.trim().is_empty();
                    let label = if sending { "Sending..." } else { "Send" };
                    if ui.add(theme::primary_button(p, label, ready, 120.0)).clicked() {
                        send = true;
                    }
                    if ui.add_enabled(!sending, theme::secondary_button(p, "Cancel")).clicked() {
                        close = true;
                    }
                });
            });
        if modal.should_close() && !matches!(self.state, State::Sending(_)) {
            close = true;
        }

        if gate_try && let State::Gate { a, b, answer, wrong } = &mut self.state {
            if gate_passes(*a, *b, answer) {
                self.state = State::Editing { error: None };
            } else {
                (*a, *b) = gate_numbers();
                answer.clear();
                *wrong = true;
            }
        }
        if send {
            if offline {
                self.state = State::Sent;
            } else {
                self.state = State::Sending(spawn_send(ctx.clone(), version, self.text.trim()));
            }
        }
        if close {
            if matches!(self.state, State::Sent) {
                self.text.clear();
            }
            self.state = State::Closed;
        }
    }
}

fn spawn_send(ctx: egui::Context, version: &str, text: &str) -> mpsc::Receiver<Result<(), String>> {
    let body = serde_json::json!({
        "app": APP,
        "version": version,
        "platform": "windows",
        "text": text,
    })
    .to_string();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(post(URL, &body));
        ctx.request_repaint();
    });
    rx
}

fn post(url: &str, body: &str) -> Result<(), String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into();
    agent
        .post(url)
        .header("Content-Type", "application/json")
        .send(body)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn gate_needs_the_product() {
        assert!(super::gate_passes(17, 24, "408"));
        assert!(super::gate_passes(17, 24, " 408 "));
        assert!(!super::gate_passes(17, 24, "407"));
        assert!(!super::gate_passes(17, 24, ""));
        assert!(!super::gate_passes(17, 24, "four hundred"));
    }

    #[test]
    fn gate_numbers_are_two_digit() {
        for _ in 0..50 {
            let (a, b) = super::gate_numbers();
            assert!((13..=29).contains(&a) && (13..=29).contains(&b));
        }
    }

    /// Sends a real note. Run against a local feedback server with
    /// `FEEDBACK_TEST_URL=http://127.0.0.1:8080/v1/feedback cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn sends_a_note() {
        let url = std::env::var("FEEDBACK_TEST_URL").expect("set FEEDBACK_TEST_URL");
        let body = serde_json::json!({
            "app": "template-test", "version": "0.0.0", "platform": "windows", "text": "test note",
        });
        super::post(&url, &body.to_string()).unwrap();
    }
}

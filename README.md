# Times Tables Hop

Say the answer out loud to hop the frog across the road before the traffic arrives.

A Windows game for young children who can say an answer long before they can type one. A question appears, a car drives at the frog, and the right answer, said or typed, hops the frog to safety. It is the Windows version of the Times Tables Hop iPhone app, with the same rules, drawn natively.

## Games

- **Numbers 1-9**: say the number shown.
- **Letters**: say the name of the letter ("bee" for b counts).
- **Words**: read a three-letter word out loud.
- **What comes next?**: continue a colour pattern or a number sequence.
- **Times tables**: choose any of the 1 to 12 times tables.
- **Spelling**: find the misspelt word in a sentence and spell it correctly, out loud letter by letter or by typing. For ages 8 and up.

Each game can be played three ways:

- **Cross the road**: a car comes for the frog; answer before it arrives. Speed: relaxed, normal or speedy.
- **Mend the bridge**: one plank is broken; the right answer mends it. Three wrong answers and the answer is shown. No traffic.
- **Block puzzle** (numbers, letters, words, times tables): three blocks each carry a question; saying a block's answer drops it on an 8 x 8 board; full rows and columns clear. No timer, three swaps a game.

Questions that were missed come back a couple of questions later. Repeats and self-corrections count ("forty... forty-two", "twelve, no, eighteen"), but reeling off a run of numbers ("six, seven, eight, nine") is treated as a guess. Hints are one click (or F1) away.

## Keys

- Enter: start the game, send a typed answer, play again
- Esc: back to the start screen
- F1: a hint
- In Numbers and Letters, one key is the whole answer

## Install

- Microsoft Store: search for "Times Tables Hop".
- GitHub Releases: download the `Setup.exe` from the [releases page](https://github.com/fredle/times-tables-hop-win/releases). It installs for the current user without admin rights and keeps itself up to date (this can be turned off at the bottom of the window).

## Voice answers

Speech is recognised by Windows' own speech recogniser on the PC. It listens only for the words of the game being played, which works offline, and it does not need the "Online speech recognition" setting. The microphone is only on while a game is being played; the pill at the top right shows when it is listening.

If voice cannot work, the game says why and carries on with typed answers:

- no microphone: plug one in and start the game again;
- microphone blocked: allow it in Settings, Privacy and security, Microphone, "Let desktop apps access your microphone";
- no English speech recogniser: add English in Settings, Time and language, Speech.

## Where data lives

`%LOCALAPPDATA%\TimesTablesHop\settings.json`: the chosen game, way to play, speed and tables, the best score for each game, and the update setting. Nothing else is stored. While listening, a small grammar file of the game's words is written to the temporary folder.

## Privacy

- No accounts, no telemetry, no analytics, no ads.
- Audio never leaves the PC: recognition runs locally.
- The only automatic network use is the update check, about once a day, which can be switched off. Version 0.1.0 asks GitHub Releases; later versions ask our download server, dl.highbough.org, which may log your IP address. A feedback note is sent only when a grown-up chooses to send one.

## Building

Rust 2024 with eframe/egui 0.36.

    cargo build --release
    cargo test --release
    cargo run --release -- --shots target/shots [--theme dark]

Two hand-run tests talk to the real Windows recogniser: `cargo test --release -- --ignored --nocapture real_`.

//! Times Tables Hop - Say the answer out loud to hop the frog across the road before the traffic arrives.
//!
//!   times_tables_hop.exe                 open the app
//!   times_tables_hop.exe --auto-update   internal: background update check/download
//!   times_tables_hop.exe --shots <dir>   write screenshots of made-up scenes, then exit
//!                                 (add --theme dark for the dark look)

#![windows_subsystem = "windows"]

mod app;
mod blocks;
mod feedback;
mod game;
mod hints;
mod i18n;
mod next;
mod numbers;
mod reading;
mod rng;
mod scene;
mod speech;
mod spelling;
mod settings;
mod shots;
mod theme;
mod update;

fn main() {
    // First thing, always: Velopack may need to run an install/uninstall/
    // update hook and exit before any of our own argument handling runs.
    update::run_app_hooks();

    let args: Vec<String> = std::env::args().skip(1).collect();

    // The detached child spawned below; must not spawn another.
    if args.first().map(String::as_str) == Some("--auto-update") {
        update::run_background_update();
        return;
    }
    if !args.iter().any(|a| a == "--shots") {
        update::maybe_spawn_background_update();
    }

    if let Err(e) = app::run(args) {
        eprintln!("{e}");
    }
}

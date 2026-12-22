#![cfg_attr(
    all(target_os = "windows", not(debug_assertions), not(test)),
    windows_subsystem = "windows"
)]

mod app;
mod ipc;
mod backend;
mod player;
mod probe;
mod ui;

fn main() {
    app::run();
}

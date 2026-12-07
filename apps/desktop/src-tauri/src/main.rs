// Release builds on Windows open no extra console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if !learnshell_desktop_lib::serve_engine() {
        learnshell_desktop_lib::run();
    }
}

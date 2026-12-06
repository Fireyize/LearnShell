// Release builds on Windows open no extra console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    learnshell_desktop_lib::run();
}

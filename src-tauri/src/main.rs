// Prevents an extra console window on Windows in release (kept for tooling parity).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    rew13_lib::run();
}

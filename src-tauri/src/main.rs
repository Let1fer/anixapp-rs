// Не даёт открыться лишнему консольному окну на Windows в релизе.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    anixapp_lib::run();
}

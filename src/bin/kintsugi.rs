//! `cargo kintsugi`: labels, trains and checks the function of this project.

use sito::guess::is_secret;

fn main() -> std::process::ExitCode {
    compiler::cli::run([is_secret::unfreeze().task()])
}

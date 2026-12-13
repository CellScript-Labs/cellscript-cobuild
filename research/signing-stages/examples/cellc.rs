// SPDX-License-Identifier: MIT
// Use the existing locked compiler dependency for SDK generation.
fn main() {
    if let Err(error) = cellscript::cli::run() {
        for item in &error.related {
            eprintln!("{item}");
        }
        eprintln!("{error}");
        std::process::exit(1);
    }
}

#![allow(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "CLI build tool requires console output"
)]

mod diagnostic;
mod lint;
mod loc_report;

fn main() {
    let subcommand = std::env::args().nth(1);

    let result = match subcommand.as_deref() {
        Some("lint-prod") => lint::run_lint_production(),
        Some("loc-report") => loc_report::run_loc_report(),
        _ => {
            print_help();
            Ok(())
        }
    };

    if let Err(e) = result {
        eprintln!("[FAIL] {e}");
        std::process::exit(1);
    }
}

fn print_help() {
    println!(
        "Usage: cargo xtask <COMMAND>

Commands:
  lint-prod    Clippy with the CI arguments: --workspace --all-targets --locked -- -D warnings
  loc-report   File size report. Warns at >500 LOC, strong-warns at >800.
               Symlinks are not followed; unreadable entries are skipped.

Run from the workspace root."
    );
}

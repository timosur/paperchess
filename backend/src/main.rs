use std::process::ExitCode;

fn main() -> ExitCode {
    paperchess::run(std::env::args().nth(1))
}

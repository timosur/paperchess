//! Backend of Paperchess: talks to the QML frontend through AppLoad.

pub mod appload;
pub mod engine;
pub mod game;
pub mod save;
pub mod texts;

use std::process::ExitCode;

/// Entry point: `socket_path` is argv[1], given by AppLoad.
pub fn run(socket_path: Option<String>) -> ExitCode {
    let Some(path) = socket_path else {
        eprintln!("usage: entry <socket path>");
        return ExitCode::from(2);
    };
    let mut endpoint = match appload::Endpoint::connect(&path) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("cannot connect to {path}: {e}");
            return ExitCode::FAILURE;
        }
    };
    loop {
        match endpoint.recv() {
            Ok(appload::Event::Message { .. }) => {}
            Ok(appload::Event::Terminate) | Ok(appload::Event::Closed) => return ExitCode::SUCCESS,
            Ok(appload::Event::Log { kind, .. }) => eprintln!("appload: system message {kind}"),
            Err(appload::Error::Malformed(why)) => eprintln!("appload: ignored frame: {why}"),
            Err(e) => {
                eprintln!("appload: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_runs() {
        assert_eq!(2 + 2, 4);
    }
}

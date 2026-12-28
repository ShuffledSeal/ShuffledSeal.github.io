use retro_next_core::evaluation::{evaluate, markdown, parity_fixture, stable_json};
use retro_next_core::Result;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn write(path: PathBuf, content: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| retro_next_core::CoreError::new(error.to_string()))?;
    }
    std::fs::write(&path, content)
        .map_err(|error| retro_next_core::CoreError::new(format!("{}: {error}", path.display())))
}

fn check(path: &Path, expected: &str) -> Result<()> {
    let actual = std::fs::read_to_string(path).map_err(|error| {
        retro_next_core::CoreError::new(format!(
            "cannot read {}; run cargo run --example evaluation -- --write ({error})",
            path.display()
        ))
    })?;
    if actual == expected {
        println!("unchanged: {}", path.display());
        Ok(())
    } else {
        Err(retro_next_core::CoreError::new(format!(
            "stale generated output: {}; run cargo run --example evaluation -- --write",
            path.display()
        )))
    }
}

fn run() -> Result<()> {
    let report = evaluate()?;
    let json = stable_json(&report)?;
    let markdown = markdown(&report);
    let parity = stable_json(&parity_fixture()?)?;
    let root = root();
    let outputs = [
        (root.join("evaluation/results.json"), json.clone()),
        (root.join("EVALUATION.md"), markdown),
        (root.join("tests/fixtures/native-wasm-parity.json"), parity),
    ];
    match std::env::args().nth(1).as_deref() {
        Some("--check") => {
            for (path, content) in &outputs {
                check(path, content)?;
            }
        }
        Some("--write") => {
            for (path, content) in outputs {
                write(path.clone(), &content)?;
                println!("wrote: {}", path.display());
            }
        }
        None => print!("{json}"),
        Some(flag) => {
            return Err(retro_next_core::CoreError::new(format!(
                "unknown flag {flag}; use --check or --write"
            )));
        }
    }
    Ok(())
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("evaluation failed: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

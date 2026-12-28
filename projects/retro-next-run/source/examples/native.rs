use retro_next_core::ui::{PlayRequest, PlayScope};
use retro_next_core::{CoreError, Engine, Result};

fn read(path: &str) -> Result<String> {
    std::fs::read_to_string(path)
        .map_err(|error| CoreError::new(format!("cannot read {path}: {error}")))
}

/// Native API example. Only the two public assets are embedded. Personal files,
/// when explicitly named on the command line, are read at runtime and never
/// become part of the binary or evaluation fixtures.
fn run() -> Result<()> {
    let mut engine = Engine::from_catalogue_json(include_str!("../data/retro-catalogue.json"))?;
    engine.load_preference_baseline_json(include_str!("../data/preference-baseline.json"))?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut index = 0;
    while index < args.len() {
        let flag = args[index].as_str();
        let path = args
            .get(index + 1)
            .ok_or_else(|| CoreError::new(format!("{flag} requires a path")))?;
        match flag {
            "--scanner" => {
                let json = read(path)?;
                let preview = engine.preview_device_import(&json);
                if preview.status != retro_next_core::ui::ImportStatus::Ready {
                    return Err(CoreError::new(preview.errors.join("; ")));
                }
                engine.commit_import(&preview.preview_id)?;
            }
            "--device-resolution" => {
                engine.commit_device_json(&read(path)?)?;
            }
            "--steam-json" => {
                engine.replace_steam_library_json(&read(path)?)?;
            }
            "--steam-hours" => {
                let rich_flag = args.get(index + 2).map(String::as_str);
                let rich_path = args.get(index + 3);
                if rich_flag != Some("--steam-rich") {
                    return Err(CoreError::new(
                        "--steam-hours must be followed by --steam-rich <path>",
                    ));
                }
                let hours = read(path)?;
                let rich = read(rich_path.expect("checked"))?;
                engine.commit_steam_csv(&hours, &rich)?;
                index += 2;
            }
            _ => {
                return Err(CoreError::new(format!(
                    "unknown argument {flag}; use --scanner, --device-resolution, --steam-json, or --steam-hours/--steam-rich"
                )));
            }
        }
        index += 2;
    }
    let scope = if engine.device().is_some() {
        PlayScope::Device
    } else {
        PlayScope::Discover
    };
    let response = engine.get_recommendations(&PlayRequest {
        scope,
        ..PlayRequest::default()
    })?;
    print!("{}", retro_next_core::evaluation::stable_json(&response)?);
    Ok(())
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("native example failed: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

//! Strict, offline handheld-library input decoding.
//!
//! CSV is only a transport for filename evidence. It is converted to the same
//! `DeviceSnapshot` as scanner JSON before `scanner::resolve_snapshot` performs
//! any exact-title/alias or explicit-work-ID resolution.

use crate::error::{CoreError, Result};
use crate::model::{DeviceResolution, DeviceSnapshot, DeviceSystem, DeviceTitle};
use crate::scanner::normalize_title;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_DEVICE_IMPORT_BYTES: usize = 25 * 1024 * 1024;
pub const MAX_DEVICE_ROWS: usize = 50_000;
const REQUIRED_HEADERS: [&str; 4] = ["title", "platform", "filename", "relative_path"];
const OPTIONAL_HEADER: &str = "work_id";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeviceFormat {
    Json,
    Csv,
}

#[derive(Debug, Clone)]
pub enum DeviceInput {
    Snapshot(DeviceSnapshot),
    Resolution(DeviceResolution),
}

fn check_file_size(input: &[u8]) -> Result<()> {
    if input.is_empty() {
        return Err(CoreError::new(
            "Device import is empty; choose scanner JSON or handheld CSV",
        ));
    }
    if input.len() > MAX_DEVICE_IMPORT_BYTES {
        return Err(CoreError::new(format!(
            "Device import is {} bytes; the limit is {MAX_DEVICE_IMPORT_BYTES} bytes (25 MB)",
            input.len()
        )));
    }
    Ok(())
}

fn format_for(input: &str, filename: Option<&str>) -> DeviceFormat {
    let extension = filename
        .and_then(|name| name.rsplit_once('.').map(|(_, extension)| extension))
        .map(str::to_ascii_lowercase);
    match extension.as_deref() {
        Some("json") => DeviceFormat::Json,
        Some("csv") => DeviceFormat::Csv,
        _ => {
            let first = input.trim_start().chars().next();
            if matches!(first, Some('{' | '[')) {
                DeviceFormat::Json
            } else {
                DeviceFormat::Csv
            }
        }
    }
}

fn decode_json(input: &str) -> Result<DeviceInput> {
    let value: serde_json::Value = serde_json::from_str(input)?;
    if value.get("titles").is_some() {
        let snapshot: DeviceSnapshot = serde_json::from_value(value).map_err(|error| {
            CoreError::new(format!("Invalid scanner device-library.json: {error}"))
        })?;
        if snapshot.titles.len() > MAX_DEVICE_ROWS {
            return Err(CoreError::new(format!(
                "Device JSON has {} files; the limit is {MAX_DEVICE_ROWS}",
                snapshot.titles.len()
            )));
        }
        return Ok(DeviceInput::Snapshot(snapshot));
    }

    // Native/offline resolutions and the device member of a local backup are
    // already resolved evidence. They bypass title parsing but receive exactly
    // the same catalogue and evidence validation before a preview can commit.
    let resolution_value = if value.get("entries").is_some() {
        Some(&value)
    } else if let Some(device) = value.get("device") {
        if device.is_null() {
            return Err(CoreError::new(
                "The selected backup has no device inventory. Choose a backup made after a device import, scanner device-library.json, or retro-library.csv",
            ));
        }
        Some(device)
    } else {
        value
            .get("resolution")
            .filter(|resolution| !resolution.is_null())
    };
    if let Some(value) = resolution_value {
        let resolution: DeviceResolution = serde_json::from_value(value.clone())
            .map_err(|error| CoreError::new(format!("Invalid device-resolution.json: {error}")))?;
        if resolution.entries.len() > MAX_DEVICE_ROWS {
            return Err(CoreError::new(format!(
                "Device resolution has {} files; the limit is {MAX_DEVICE_ROWS}",
                resolution.entries.len()
            )));
        }
        return Ok(DeviceInput::Resolution(resolution));
    }

    let document_kind = if value.get("works").is_some() {
        "a catalogue"
    } else if value.get("taste_anchor_evidence").is_some() {
        "the synthetic demo"
    } else {
        "an unsupported JSON document"
    };
    Err(CoreError::new(format!(
        "Selected JSON is {document_kind}, not a handheld inventory. Choose scanner device-library.json (titles[]), device-resolution.json (entries[]), or retro-library.csv"
    )))
}

/// Decode scanner JSON, an existing resolved device export, or handheld CSV by
/// filename extension, falling back to content for unknown extensions. UTF-8
/// and size validation happen before parsing, including in WASM.
pub fn device_input_from_bytes(input: &[u8], filename: Option<&str>) -> Result<DeviceInput> {
    check_file_size(input)?;
    let input = std::str::from_utf8(input).map_err(|error| {
        CoreError::new(format!(
            "Device import is not valid UTF-8 (byte {}); save the file as UTF-8",
            error.valid_up_to()
        ))
    })?;
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    if input.trim().is_empty() {
        return Err(CoreError::new("Device import contains no data"));
    }
    match format_for(input, filename) {
        DeviceFormat::Json => decode_json(input),
        DeviceFormat::Csv => snapshot_from_csv(input).map(DeviceInput::Snapshot),
    }
}

/// Compatibility entry point for native callers that already have UTF-8 text.
pub fn device_input_from_str(input: &str, filename: Option<&str>) -> Result<DeviceInput> {
    device_input_from_bytes(input.as_bytes(), filename)
}

fn reject_blank_physical_records(input: &str) -> Result<()> {
    // The csv crate intentionally skips blank lines. For an inventory, silently
    // skipping one can hide a bad export, so reject blank physical records while
    // still allowing newlines and blank lines inside RFC4180 quoted fields.
    let bytes = input.as_bytes();
    let mut quoted = false;
    let mut record_has_bytes = false;
    let mut record = 1usize;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'"' {
            record_has_bytes = true;
            if quoted && bytes.get(index + 1) == Some(&b'"') {
                index += 2;
                continue;
            }
            quoted = !quoted;
            index += 1;
            continue;
        }
        if !quoted && matches!(byte, b'\r' | b'\n') {
            if !record_has_bytes {
                return Err(CoreError::new(format!(
                    "Device CSV record {record} is empty"
                )));
            }
            if byte == b'\r' && bytes.get(index + 1) == Some(&b'\n') {
                index += 1;
            }
            record += 1;
            record_has_bytes = false;
        } else {
            record_has_bytes = true;
        }
        index += 1;
    }
    Ok(())
}

fn relative_path(path: &str, line: u64) -> Result<()> {
    let windows_drive = path.as_bytes().get(1).is_some_and(|byte| *byte == b':')
        && path.as_bytes().first().is_some_and(u8::is_ascii_alphabetic);
    if path.starts_with(['/', '\\']) || windows_drive {
        return Err(CoreError::new(format!(
            "Device CSV row {line} relative_path must be relative, not absolute"
        )));
    }
    if path.contains('\\') || path.contains('\0') {
        return Err(CoreError::new(format!(
            "Device CSV row {line} relative_path must use forward slashes and contain no NUL"
        )));
    }
    if path
        .split('/')
        .any(|component| component.is_empty() || component == "." || component == "..")
    {
        return Err(CoreError::new(format!(
            "Device CSV row {line} relative_path must not contain empty, '.' or '..' components"
        )));
    }
    Ok(())
}

fn stable_id(system: &str, path: &str) -> String {
    // Keep the scanner's stable-ID contract exactly:
    // system + first 20 hex characters of SHA-256(system + NUL + relative_path).
    let mut hasher = Sha256::new();
    hasher.update(system.as_bytes());
    hasher.update([0]);
    hasher.update(path.as_bytes());
    let digest = hasher.finalize();
    let suffix: String = digest[..10]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{system}-{suffix}")
}

fn extension_of(filename: &str) -> String {
    filename
        .rsplit_once('.')
        .filter(|(stem, extension)| !stem.is_empty() && !extension.is_empty())
        .map(|(_, extension)| format!(".{}", extension.to_lowercase()))
        .unwrap_or_default()
}

/// Parse the four required handheld columns plus optional `work_id`.
/// Header order is flexible; unknown or duplicate headers are rejected. All
/// paths stay exactly as supplied (apart from validation) and must be relative.
pub fn snapshot_from_csv(input: &str) -> Result<DeviceSnapshot> {
    check_file_size(input.as_bytes())?;
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    reject_blank_physical_records(input)?;

    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(false)
        .from_reader(input.as_bytes());
    let headers = reader
        .headers()
        .map_err(|error| CoreError::new(format!("Invalid device CSV header: {error}")))?
        .iter()
        .map(str::trim)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if headers.is_empty() || headers.iter().all(|header| header.is_empty()) {
        return Err(CoreError::new(
            "Device CSV requires headers title,platform,filename,relative_path and optional work_id",
        ));
    }
    let mut positions = BTreeMap::new();
    for (index, header) in headers.iter().enumerate() {
        if !REQUIRED_HEADERS.contains(&header.as_str()) && header != OPTIONAL_HEADER {
            return Err(CoreError::new(format!(
                "Device CSV has unsupported header {header:?}; allowed headers are title,platform,filename,relative_path,work_id"
            )));
        }
        if positions.insert(header.clone(), index).is_some() {
            return Err(CoreError::new(format!(
                "Device CSV has duplicate header {header:?}"
            )));
        }
    }
    for required in REQUIRED_HEADERS {
        if !positions.contains_key(required) {
            return Err(CoreError::new(format!(
                "Device CSV is missing required header {required:?}; expected title,platform,filename,relative_path and optional work_id"
            )));
        }
    }

    let mut titles = Vec::new();
    let mut paths = BTreeSet::new();
    let mut per_system: BTreeMap<String, usize> = BTreeMap::new();
    let mut extensions: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        if titles.len() >= MAX_DEVICE_ROWS {
            return Err(CoreError::new(format!(
                "Device CSV exceeds the {MAX_DEVICE_ROWS}-file limit"
            )));
        }
        let record =
            record.map_err(|error| CoreError::new(format!("Invalid device CSV: {error}")))?;
        let line = record.position().map_or(index + 2, |position| {
            usize::try_from(position.line()).unwrap_or(index + 2)
        });
        if record.iter().all(|field| field.trim().is_empty()) {
            return Err(CoreError::new(format!("Device CSV row {line} is empty")));
        }
        let field = |name: &str| -> &str {
            record
                .get(positions[name])
                .expect("csv enforces the header width")
        };
        let title = field("title");
        let platform = field("platform");
        let filename = field("filename");
        let path = field("relative_path");
        for (name, value) in [
            ("title", title),
            ("platform", platform),
            ("filename", filename),
            ("relative_path", path),
        ] {
            if value.trim().is_empty() {
                return Err(CoreError::new(format!(
                    "Device CSV row {line} has an empty {name} field"
                )));
            }
        }
        relative_path(path, line as u64)?;
        if !paths.insert(path.to_owned()) {
            return Err(CoreError::new(format!(
                "Device CSV row {line} duplicates relative_path {path:?}"
            )));
        }

        let work_id = positions
            .get(OPTIONAL_HEADER)
            .and_then(|index| record.get(*index))
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let mut metadata = json!({"title_key": normalize_title(title)});
        if let Some(work_id) = work_id {
            metadata["work_id"] = json!(work_id);
        }
        titles.push(DeviceTitle {
            id: stable_id(platform, path),
            title: title.to_owned(),
            original_filename: filename.to_owned(),
            system: platform.to_owned(),
            extension: extension_of(filename),
            relative_path: path.to_owned(),
            title_source: "csv-title".into(),
            metadata,
        });
        *per_system.entry(platform.to_owned()).or_default() += 1;
        let extension = extension_of(filename);
        if !extension.is_empty() {
            *extensions
                .entry(platform.to_owned())
                .or_default()
                .entry(extension)
                .or_default() += 1;
        }
    }

    let systems = per_system
        .iter()
        .map(|(platform, files)| {
            (
                platform.clone(),
                DeviceSystem {
                    name: platform.clone(),
                    source_root: format!("csv:{platform}"),
                    files: *files,
                    extensions: extensions.remove(platform).unwrap_or_default(),
                },
            )
        })
        .collect();
    Ok(DeviceSnapshot {
        schema_version: "1.0".into(),
        generated_at: "csv-import-no-wall-clock".into(),
        source: json!({"format": "retro-handheld-csv", "content_verified": false}),
        id_scheme: "system + first 20 hex characters of SHA-256(system + NUL + case-sensitive relative_path)".into(),
        summary: json!({
            "total_titles": titles.len(),
            "total_rom_files": titles.len(),
            "counting_rule": "One row per supplied game file; blank rows are rejected.",
            "per_system": per_system,
        }),
        systems,
        titles,
    })
}

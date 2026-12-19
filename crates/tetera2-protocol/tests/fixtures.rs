//! The fixtures' harness: every fixture under `fixtures/` decodes as its description says
//! (`fixtures/README.md`). The TypeScript package's harness, `ts/test/fixtures.test.ts`, reads the
//! same files by the same rules.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Map, Value};
use tetera2_protocol::{DecodeError, EntityId, Frame, Handle, Version};

/// The decoder for each message a fixture can name, its result as JSON. `None` for a message this
/// side can't decode, which fails the fixture.
fn decode(message: &str, bytes: &[u8]) -> Option<Result<Value, DecodeError>> {
    fn json(decoded: impl Serialize) -> Value {
        serde_json::to_value(decoded).expect("a decoded message serializes")
    }
    Some(match message {
        "frame" => Frame::decode(bytes).map(json),
        "handle" => Handle::decode(bytes).map(json),
        "handle-text" => Handle::from_hex(bytes).map(json),
        "entity-id" => EntityId::decode(bytes).map(json),
        "version" => Version::decode(bytes).map(json),
        _ => return None,
    })
}

/// What a fixture's bytes must do.
#[derive(Debug)]
enum Expected {
    /// Decode to this.
    Value(Value),
    /// Be refused with this error's code.
    Error(String),
}

#[derive(Debug)]
struct Fixture {
    /// Its path under `fixtures/`, without the extension.
    name: String,
    message: String,
    expected: Expected,
    bytes: Vec<u8>,
}

/// Whether `bytes` do what `fixture` expects of its own.
fn check(fixture: &Fixture, bytes: &[u8]) -> Result<(), String> {
    let Some(decoded) = decode(&fixture.message, bytes) else {
        return Err(format!("no decoder for the message `{}`", fixture.message));
    };
    match (&fixture.expected, decoded) {
        (Expected::Value(expected), Ok(value)) if value == *expected => Ok(()),
        (Expected::Error(expected), Err(error)) if error.code() == expected => Ok(()),
        (Expected::Value(expected), Ok(value)) => {
            Err(format!("decoded to {value}, not {expected}"))
        }
        (Expected::Value(_), Err(error)) => Err(format!("refused: {error}")),
        (Expected::Error(expected), Ok(value)) => {
            Err(format!("decoded to {value}, not refused as `{expected}`"))
        }
        (Expected::Error(expected), Err(error)) => Err(format!(
            "refused as `{}` ({error}), not `{expected}`",
            error.code()
        )),
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// Every fixture, by name, and the problems that make a file under `fixtures/` no fixture.
fn fixtures() -> (Vec<Fixture>, Vec<String>) {
    let root = root();
    let mut files = Vec::new();
    walk(&root, &mut files);
    let names: Vec<String> = files
        .iter()
        .map(|file| {
            let relative = file.strip_prefix(&root).expect("under the root");
            let parts: Vec<_> = relative.iter().map(|part| part.to_string_lossy()).collect();
            parts.join("/")
        })
        .collect();

    let mut fixtures = Vec::new();
    let mut problems = Vec::new();
    for name in &names {
        if name == "README.md" || name.ends_with("/README.md") {
            continue;
        }
        if let Some(stem) = name.strip_suffix(".json") {
            if !names.contains(&format!("{stem}.bin")) {
                problems.push(format!("{name}: no {stem}.bin"));
                continue;
            }
            match load(&root, stem) {
                Ok(fixture) => fixtures.push(fixture),
                Err(problem) => problems.push(format!("{name}: {problem}")),
            }
        } else if let Some(stem) = name.strip_suffix(".bin") {
            if !names.contains(&format!("{stem}.json")) {
                problems.push(format!("{name}: no {stem}.json"));
            }
        } else {
            problems.push(format!(
                "{name}: neither a fixture's .bin or .json, nor a README.md"
            ));
        }
    }
    fixtures.sort_by(|a, b| a.name.cmp(&b.name));
    (fixtures, problems)
}

fn walk(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("the fixtures' folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            walk(&path, files);
        } else {
            files.push(path);
        }
    }
}

/// The fixture `name`, from its two files.
fn load(root: &Path, name: &str) -> Result<Fixture, String> {
    let bytes = fs::read(root.join(format!("{name}.bin"))).map_err(|e| e.to_string())?;
    let text = fs::read_to_string(root.join(format!("{name}.json"))).map_err(|e| e.to_string())?;
    let Value::Object(mut description) =
        serde_json::from_str(&text).map_err(|e| format!("not JSON: {e}"))?
    else {
        return Err("not a JSON object".into());
    };
    let message = string(&mut description, "message")?;
    string(&mut description, "about")?;
    let expected = match (description.remove("value"), description.remove("error")) {
        (Some(value), None) => Expected::Value(value),
        (None, Some(Value::String(code))) => Expected::Error(code),
        (None, Some(_)) => return Err("`error` isn't a string".into()),
        (None, None) => return Err("neither `value` nor `error`".into()),
        (Some(_), Some(_)) => return Err("both `value` and `error`".into()),
    };
    if let Some(field) = description.keys().next() {
        return Err(format!("the field `{field}` isn't a description's"));
    }
    Ok(Fixture {
        name: name.to_owned(),
        message,
        expected,
        bytes,
    })
}

fn string(description: &mut Map<String, Value>, field: &str) -> Result<String, String> {
    match description.remove(field) {
        Some(Value::String(text)) => Ok(text),
        Some(_) => Err(format!("`{field}` isn't a string")),
        None => Err(format!("no `{field}`")),
    }
}

#[test]
fn every_file_is_part_of_a_fixture() {
    let (fixtures, problems) = fixtures();
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    assert!(!fixtures.is_empty(), "no fixtures in {}", root().display());
}

#[test]
fn every_fixture_does_what_its_description_says() {
    let failures: Vec<String> = fixtures()
        .0
        .iter()
        .filter_map(|fixture| {
            let failure = check(fixture, &fixture.bytes).err()?;
            Some(format!("{}: {failure}", fixture.name))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_byte_of_a_fixture_with_a_value_counts() {
    let mut failures = Vec::new();
    for fixture in fixtures().0 {
        if !matches!(fixture.expected, Expected::Value(_)) {
            continue;
        }
        for at in 0..fixture.bytes.len() {
            let mut changed = fixture.bytes.clone();
            changed[at] ^= 0xff;
            if check(&fixture, &changed).is_ok() {
                failures.push(format!(
                    "{}: byte {at} changed, and it still passes",
                    fixture.name
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

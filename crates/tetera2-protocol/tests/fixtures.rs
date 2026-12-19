//! The fixtures' harness: every fixture under `fixtures/` decodes as its description says
//! (`fixtures/README.md`). The TypeScript package's harness, `ts/test/fixtures.test.ts`, reads the
//! same files by the same rules.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::error::Category;
use serde_json::{Map, Value};
use tetera2_protocol::data::{Cancel, Request, Response};
use tetera2_protocol::mesh::{Cluster, Mesh};
use tetera2_protocol::scene::Change;
use tetera2_protocol::subscription::{ClientMessage, ServerMessage, Snapshot};
use tetera2_protocol::{DecodeError, EntityId, Frame, Handle, Version};

/// Why bytes were refused: an error's code, and what it says.
#[derive(Debug)]
struct Refusal {
    code: &'static str,
    detail: String,
}

impl From<DecodeError> for Refusal {
    fn from(error: DecodeError) -> Self {
        Refusal {
            code: error.code(),
            detail: error.to_string(),
        }
    }
}

/// The decoder for each message a fixture can name, its result as JSON. `None` for a message this
/// side can't decode, which fails the fixture.
fn decode(message: &str, bytes: &[u8]) -> Option<Result<Value, Refusal>> {
    fn binary(decoded: Result<impl Serialize, DecodeError>) -> Result<Value, Refusal> {
        Ok(serde_json::to_value(decoded?).expect("a decoded message serializes"))
    }
    Some(match message {
        "frame" => binary(Frame::decode(bytes)),
        "handle" => binary(Handle::decode(bytes)),
        "handle-text" => binary(Handle::from_hex(bytes)),
        "entity-id" => binary(EntityId::decode(bytes)),
        "version" => binary(Version::decode(bytes)),
        "request" => binary(Request::decode(bytes)),
        "cancel" => binary(Cancel::decode(bytes)),
        "response" => binary(Response::decode(bytes)),
        "mesh" => binary(Mesh::decode(bytes)),
        "cluster" => binary(Cluster::decode(bytes)),
        "client-message" => json::<ClientMessage>(bytes),
        "server-message" => json::<ServerMessage>(bytes),
        "change" => json::<Change>(bytes),
        "snapshot" => json::<Snapshot>(bytes),
        _ => return None,
    })
}

/// A JSON message, read by serde_json and written back: its errors' codes as
/// `docs/protocol.md` gives them. From text, since `from_slice` passes over a byte that isn't
/// UTF-8 in a field it skips.
fn json<T: DeserializeOwned + Serialize>(bytes: &[u8]) -> Result<Value, Refusal> {
    let text = std::str::from_utf8(bytes).map_err(|error| Refusal {
        code: "invalid-json",
        detail: error.to_string(),
    })?;
    match serde_json::from_str::<T>(text) {
        Ok(message) => Ok(serde_json::to_value(message).expect("a message serializes")),
        Err(error) => Err(Refusal {
            code: match error.classify() {
                Category::Syntax | Category::Eof => "invalid-json",
                Category::Data => "invalid-message",
                Category::Io => unreachable!("no I/O from a slice"),
            },
            detail: error.to_string(),
        }),
    }
}

/// Whether two JSON values are the same, as JavaScript sees them: numbers by value, so `1` and
/// `1.0` are one number.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| same(a, b)))
        }
        (a, b) => a == b,
    }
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
        (Expected::Value(expected), Ok(value)) if same(&value, expected) => Ok(()),
        (Expected::Error(expected), Err(refusal)) if refusal.code == expected => Ok(()),
        (Expected::Value(expected), Ok(value)) => {
            Err(format!("decoded to {value}, not {expected}"))
        }
        (Expected::Value(_), Err(refusal)) => Err(format!("refused: {}", refusal.detail)),
        (Expected::Error(expected), Ok(value)) => {
            Err(format!("decoded to {value}, not refused as `{expected}`"))
        }
        (Expected::Error(expected), Err(refusal)) => Err(format!(
            "refused as `{}` ({}), not `{expected}`",
            refusal.code, refusal.detail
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

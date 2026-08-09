use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fs;
use std::process;

#[derive(Debug, Default)]
struct Entry {
    file: Option<String>,
    title: Option<String>,
    length: Option<i64>,
}

#[derive(Debug)]
struct Playlist {
    entries: BTreeMap<usize, Entry>,
    number_of_entries: usize,
    version: u32,
}

fn fail(line: usize, message: impl AsRef<str>) -> ! {
    if line == 0 {
        eprintln!("error: {}", message.as_ref());
    } else {
        eprintln!("error on line {}: {}", line, message.as_ref());
    }
    process::exit(1);
}

fn parse_numbered_key(key: &str) -> Option<(&str, usize)> {
    for prefix in ["File", "Title", "Length"] {
        if let Some(rest) = key.strip_prefix(prefix) {
            if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }

            let index = rest.parse::<usize>().ok()?;

            if index == 0 {
                return None;
            }

            return Some((prefix, index));
        }
    }

    None
}

fn parse_pls(input: &str) -> Playlist {
    if input.contains('\0') {
        fail(0, "NUL bytes are not permitted");
    }

    let mut section_seen = false;
    let mut data_seen = false;
    let mut number_of_entries = None;
    let mut version = None;
    let mut entries = BTreeMap::<usize, Entry>::new();
    let mut seen_keys = HashSet::<String>::new();

    for (line_index, raw_line) in input.lines().enumerate() {
        let line_number = line_index + 1;
        let line = raw_line.trim();

        if line.is_empty() {
            continue;
        }

        if line.starts_with(';') {
            continue;
        }

        if line.starts_with('[') || line.ends_with(']') {
            if line != "[playlist]" {
                fail(line_number, "expected exactly [playlist]");
            }

            if section_seen {
                fail(line_number, "duplicate [playlist] section");
            }

            if data_seen {
                fail(line_number, "[playlist] must appear before playlist fields");
            }

            section_seen = true;
            continue;
        }

        if !section_seen {
            fail(line_number, "playlist field appears before [playlist]");
        }

        data_seen = true;

        let Some((raw_key, raw_value)) = line.split_once('=') else {
            fail(line_number, "expected key=value syntax");
        };

        let key = raw_key.trim();
        let value = raw_value.trim();

        if key.is_empty() {
            fail(line_number, "empty key");
        }

        if value.is_empty() {
            fail(line_number, format!("empty value for {key}"));
        }

        if !seen_keys.insert(key.to_string()) {
            fail(line_number, format!("duplicate field {key}"));
        }

        match key {
            "NumberOfEntries" => {
                let count = value
                    .parse::<usize>()
                    .unwrap_or_else(|_| fail(line_number, "NumberOfEntries must be an integer"));

                number_of_entries = Some(count);
            }
            "Version" => {
                let parsed = value
                    .parse::<u32>()
                    .unwrap_or_else(|_| fail(line_number, "Version must be an integer"));

                if parsed != 2 {
                    fail(line_number, "only PLS version 2 is supported");
                }

                version = Some(parsed);
            }
            _ => {
                let Some((kind, index)) = parse_numbered_key(key) else {
                    fail(line_number, format!("unknown field {key}"));
                };

                let entry = entries.entry(index).or_default();

                match kind {
                    "File" => entry.file = Some(value.to_string()),
                    "Title" => entry.title = Some(value.to_string()),
                    "Length" => {
                        let length = value
                            .parse::<i64>()
                            .unwrap_or_else(|_| fail(line_number, "LengthN must be an integer"));

                        if length < -1 {
                            fail(line_number, "LengthN must be -1 or a non-negative integer");
                        }

                        entry.length = Some(length);
                    }
                    _ => unreachable!(),
                }
            }
        }
    }

    if !section_seen {
        fail(0, "missing [playlist] section");
    }

    let number_of_entries =
        number_of_entries.unwrap_or_else(|| fail(0, "missing NumberOfEntries"));

    let version = version.unwrap_or_else(|| fail(0, "missing Version"));

    if entries.len() != number_of_entries {
        fail(
            0,
            format!(
                "NumberOfEntries is {}, but {} entries were found",
                number_of_entries,
                entries.len()
            ),
        );
    }

    for index in 1..=number_of_entries {
        let Some(entry) = entries.get(&index) else {
            fail(0, format!("missing entry {index}; numbering must be contiguous"));
        };

        if entry.file.is_none() {
            fail(0, format!("entry {index} is missing File{index}"));
        }
    }

    if entries.keys().any(|&index| index > number_of_entries) {
        fail(0, "entry number exceeds NumberOfEntries");
    }

    Playlist {
        entries,
        number_of_entries,
        version,
    }
}

fn main() {
    let path = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("usage: parse-pls <playlist.pls>");
        process::exit(2);
    });

    let bytes = fs::read(&path).unwrap_or_else(|error| {
        eprintln!("error: failed to read {path}: {error}");
        process::exit(1);
    });

    let input = String::from_utf8(bytes).unwrap_or_else(|_| {
        eprintln!("error: input is not valid UTF-8");
        process::exit(1);
    });

    let playlist = parse_pls(&input);

    println!(
        "valid PLS: {} entries, version {}",
        playlist.number_of_entries, playlist.version
    );

    for (index, entry) in &playlist.entries {
        println!(
            "{}: {}{}{}",
            index,
            entry.file.as_deref().unwrap(),
            entry
                .title
                .as_deref()
                .map(|title| format!(" | {title}"))
                .unwrap_or_default(),
            entry
                .length
                .map(|length| format!(" | {length}s"))
                .unwrap_or_default()
        );
    }
}

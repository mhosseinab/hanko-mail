//! The engine's contract with the interface, held as snapshots: the command names in
//! `generate_handler!`, the event names passed to `emit`, and the setting keys the engine reads
//! or writes. The refactor moves code between files; these tests read every source file, so a
//! move keeps them green while an added, removed or renamed name turns them red.
//!
//! A snapshot changes only when a sync with the redesign brought the new name
//! (docs/plans/engine-refactor-plan.md, section 4.3).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Every `.rs` file under `src/`, with its unit tests cut off: test code may emit or set
/// anything, and only what the app itself does is the contract.
fn sources() -> Vec<(PathBuf, String)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).expect("read src") {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    files.sort();
    files
        .into_iter()
        .map(|path| {
            let text = fs::read_to_string(&path).expect("read source");
            (path, without_tests(&text))
        })
        .collect()
}

/// The text without the `#[cfg(test)] mod tests { ... }` block. lib.rs keeps `run()` and the
/// handler list after its tests, so the block is cut out, not the file cut short. rustfmt (in
/// the fast check) closes a top-level module with `}` alone at the start of a line.
fn without_tests(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let Some(start) = (0..lines.len())
        .find(|&i| lines[i] == "#[cfg(test)]" && lines.get(i + 1) == Some(&"mod tests {"))
    else {
        return text.to_string();
    };
    let end = (start + 2..lines.len())
        .find(|&i| lines[i] == "}")
        .unwrap_or(lines.len() - 1);
    [&lines[..start], &lines[end + 1..]].concat().join("\n")
}

/// The text between the `(` or `[` at `open` and its matching closer.
fn group(text: &str, open: usize) -> &str {
    let bytes = text.as_bytes();
    let mut depth = 0;
    let mut in_str = false;
    let mut i = open;
    while i < bytes.len() {
        let c = bytes[i];
        if in_str {
            if c == b'\\' {
                i += 1;
            } else if c == b'"' {
                in_str = false;
            }
        } else {
            match c {
                b'"' => in_str = true,
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &text[open + 1..i];
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    &text[open + 1..]
}

/// Splits an argument list at its top-level commas.
fn args(list: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut depth = 0;
    let mut in_str = false;
    let mut escaped = false;
    for c in list.chars() {
        if in_str {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_str = false;
            }
        } else {
            match c {
                '"' => in_str = true,
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                ',' if depth == 0 => {
                    out.push(String::new());
                    continue;
                }
                _ => {}
            }
        }
        out.last_mut().unwrap().push(c);
    }
    out.into_iter().map(|a| a.trim().to_string()).collect()
}

/// The literal in `"name"`, `&"name"` or `&format!("name_{x}")`, if the argument is one.
fn literal(arg: &str) -> Option<String> {
    let arg = arg.trim_start_matches('&').trim();
    let arg = arg
        .strip_prefix("format!(")
        .map(|rest| args(rest.trim_end_matches(')'))[0].clone())
        .unwrap_or_else(|| arg.to_string());
    let inner = arg.strip_prefix('"')?.strip_suffix('"')?;
    (!inner.contains('"')).then(|| inner.to_string())
}

/// Every call of `name(` (not its definition, not a longer name ending in it) with its arguments.
fn calls(text: &str, name: &str) -> Vec<Vec<String>> {
    let needle = format!("{name}(");
    let mut found = Vec::new();
    for (at, _) in text.match_indices(&needle) {
        let before = text[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        if text[..at].trim_end().ends_with("fn") {
            continue;
        }
        found.push(args(group(text, at + needle.len() - 1)));
    }
    found
}

fn commands() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for (_, text) in sources() {
        let needle = "generate_handler![";
        for (at, _) in text.match_indices(needle) {
            for arg in args(group(&text, at + needle.len() - 1)) {
                // Tauri names a command by its function, whatever module path leads to it.
                if let Some(name) = arg.rsplit("::").next().filter(|n| !n.is_empty()) {
                    names.insert(name.to_string());
                }
            }
        }
    }
    names
}

/// Every `const NAME: &str = "value";` in the sources, so an event named through a constant
/// resolves to its value.
fn string_consts() -> std::collections::BTreeMap<String, String> {
    let mut map = std::collections::BTreeMap::new();
    for (_, text) in sources() {
        for line in text.lines() {
            let line = line
                .trim()
                .trim_start_matches("pub ")
                .trim_start_matches("pub(crate) ");
            let Some(rest) = line.strip_prefix("const ") else {
                continue;
            };
            let Some((name, rest)) = rest.split_once(':') else {
                continue;
            };
            let Some((ty, value)) = rest.split_once('=') else {
                continue;
            };
            if ty.trim() != "&str" && ty.trim() != "&'static str" {
                continue;
            }
            if let Some(v) = literal(value.trim().trim_end_matches(';')) {
                map.insert(name.trim().to_string(), v);
            }
        }
    }
    map
}

/// The emitting methods of tauri's `Emitter`, with the position of the event-name argument.
/// `emit_to` and `emit_str_to` name the target first and the event second.
const EMITTERS: [(&str, usize); 6] = [
    ("emit", 0),
    ("emit_str", 0),
    ("emit_filter", 0),
    ("emit_str_filter", 0),
    ("emit_to", 1),
    ("emit_str_to", 1),
];

fn events() -> BTreeSet<String> {
    let consts = string_consts();
    let mut names = BTreeSet::new();
    for (path, text) in sources() {
        for (method, index) in EMITTERS {
            let needle = format!("{method}(");
            for (at, _) in text.match_indices(&needle) {
                let before = &text[..at];
                if before
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_')
                    || before.trim_end().ends_with("fn")
                {
                    continue;
                }
                // UFCS (`Emitter::emit(&app, "name", ..)`) passes the receiver first.
                let ufcs = before.ends_with("::");
                let call = args(group(&text, at + needle.len() - 1));
                let arg = call
                    .get(index + usize::from(ufcs))
                    .map(String::as_str)
                    .unwrap_or("");
                let name = literal(arg).or_else(|| {
                    let ident = arg.trim_start_matches('&').trim();
                    let ident = ident.rsplit("::").next().unwrap_or(ident);
                    consts.get(ident).cloned()
                });
                match name {
                    Some(n) => {
                        names.insert(n);
                    }
                    None => panic!(
                        "{}: `{method}` with an event name this test cannot resolve: {arg:?}; \
                         name the event with a literal or a `const NAME: &str`",
                        path.display()
                    ),
                }
            }
        }
    }
    names
}

fn settings() -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    let key_like = |k: &String| {
        k.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_{}".contains(c))
            && !k.is_empty()
    };
    // Keys the engine names outside these calls: the fixed-choice settings checked by
    // `db::setting_allowed` (the interface writes them through `set_setting`). The key
    // 'secret' in store.rs's SQL is a test fixture, not a setting, so it is not listed.
    keys.extend(["list_density", "reading_pane"].map(String::from));
    for (_, text) in sources() {
        // The store's own functions take (connection, key, ...).
        for name in ["get_setting", "set_setting"] {
            for call in calls(&text, name) {
                keys.extend(call.get(1).and_then(|a| literal(a)).filter(key_like));
            }
        }
        // Local readers that close over the connection take the key alone.
        for name in ["setting", "last"] {
            for call in calls(&text, name) {
                if call.len() == 1 {
                    keys.extend(literal(&call[0]).filter(key_like));
                }
            }
        }
    }
    keys
}

/// Compares the names found in the code with the snapshot and names every difference.
fn check(file: &str, found: BTreeSet<String>) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/contract")
        .join(file);
    let text = fs::read_to_string(&path).unwrap_or_default();
    let recorded: BTreeSet<String> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();
    if std::env::var_os("CONTRACT_WRITE").is_some() {
        let body: Vec<&str> = found.iter().map(String::as_str).collect();
        let body = body.join("\n") + "\n";
        fs::write(&path, &body).expect("write snapshot");
        assert!(text == body, "snapshot rewritten; review and rerun");
        return;
    }
    let added: Vec<_> = found.difference(&recorded).collect();
    let removed: Vec<_> = recorded.difference(&found).collect();
    assert!(
        added.is_empty() && removed.is_empty(),
        "tests/contract/{file} no longer matches the code.\n  in the code, not in the snapshot: {added:?}\n  in the snapshot, not in the code: {removed:?}"
    );
}

#[test]
fn commands_match_snapshot() {
    check("commands.txt", commands());
}

#[test]
fn events_match_snapshot() {
    check("events.txt", events());
}

#[test]
fn settings_match_snapshot() {
    check("settings.txt", settings());
}

/// Every Tauri command in a source: its attribute, its signature and its body.
fn command_functions(text: &str) -> Vec<(&str, &str, &str)> {
    let needle = "#[tauri::command";
    text.match_indices(needle)
        .map(|(at, _)| {
            let rest = &text[at..];
            let (attribute, rest) = rest.split_once('\n').expect("a command has a function");
            let open = rest.find("{\n").expect("a command has a body");
            (attribute, &rest[..open], group(rest, open))
        })
        .collect()
}

/// The window's own thread runs every plain command, and a worker shared with the syncs runs
/// `command(async)`: neither may wait for the database.
#[test]
fn a_command_that_uses_the_database_never_runs_on_the_window_thread() {
    let mut wrong = Vec::new();
    for (path, text) in sources() {
        for (attribute, signature, body) in command_functions(&text) {
            let uses = ["state.conn()", "state.db", "state.reader", "db::lock", "oauth_config"]
                .iter()
                .any(|name| body.contains(name));
            if attribute.contains("async") || (uses && !signature.contains("async fn")) {
                let name = signature.lines().last().unwrap_or_default();
                wrong.push(format!("{}: {attribute} {name}", path.display()));
            }
        }
    }
    assert!(wrong.is_empty(), "these wait for the database:\n{}", wrong.join("\n"));
}

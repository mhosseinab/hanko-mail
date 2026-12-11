#!/usr/bin/env bash
# The engine's rules (docs/plans/engine-refactor-plan.md, section 3) as counts against ratchet
# ceilings read from docs/progress/engine-refactor/baselines.json. Prints `rule: current/ceiling`
# per rule and exits 1 when any current exceeds its ceiling. A step may only lower a ceiling.
#
#   scripts/engine-rules.sh            check against the ceilings
#   scripts/engine-rules.sh --json     print today's counts as JSON (used to write baselines)
#
# The counts are greps over the code before each file's `#[cfg(test)]` modules: they catch
# drift, not intent; reviewers are the second net.
set -euo pipefail
cd "$(dirname "$0")/.."
exec python3 -I - "$@" <<'PY'
import json, os, re, sys

SRC = "src-tauri/src"
BASELINES = "docs/progress/engine-refactor/baselines.json"
# Where `tauri` may appear (plan section 3, dependency inversion).
TAURI_ALLOWED = ("lib.rs", "app.rs", "events.rs", "state.rs", "autostart.rs", "outbox.rs",
                 "sync_loop.rs", "ai/commands.rs")


def sources():
    for root, _, files in os.walk(SRC):
        for name in sorted(files):
            if name.endswith(".rs"):
                path = os.path.join(root, name)
                rel = os.path.relpath(path, SRC).replace(os.sep, "/")
                yield rel, strip_tests(open(path, encoding="utf-8").read().split("\n"))


def strip_tests(lines):
    """The file without every `#[cfg(test)] mod <name> { ... }` block, whatever the module is
    called. lib.rs keeps `run()` and the handler list after its tests, so blocks are cut out,
    not the file cut short. rustfmt (in the fast check) closes a top-level module with `}`
    alone at the start of a line. A `#[cfg(test)]` on a `use` or `fn` is real code and stays."""
    out, i = [], 0
    while i < len(lines):
        if (lines[i] == "#[cfg(test)]" and i + 1 < len(lines)
                and re.match(r"^(pub(\([^)]*\))? )?mod \w+ \{$", lines[i + 1])):
            k = i + 2
            while k < len(lines) and lines[k] != "}":
                k += 1
            i = k + 1
            continue
        out.append(lines[i])
        i += 1
    return out


def code_only(line, state):
    """The line with comments, strings and char literals blanked; `state` carries open
    block comments and strings across lines."""
    out, i = [], 0
    while i < len(line):
        c, nxt = line[i], line[i:i + 2]
        if state["block"]:
            if nxt == "*/":
                state["block"] -= 1; i += 2; continue
            if nxt == "/*":
                state["block"] += 1; i += 2; continue
            i += 1; continue
        if state["raw"] is not None:
            end = '"' + "#" * state["raw"]
            if line.startswith(end, i):
                state["raw"] = None; i += len(end); continue
            i += 1; continue
        if state["str"]:
            if c == "\\":
                i += 2; continue
            if c == '"':
                state["str"] = False
            i += 1; continue
        if nxt == "//":
            break
        if nxt == "/*":
            state["block"] += 1; i += 2; continue
        m = re.match(r'b?r(#*)"', line[i:])
        if m and (i == 0 or not (line[i - 1].isalnum() or line[i - 1] == "_")):
            state["raw"] = len(m.group(1)); i += len(m.group(0)); continue
        if c == '"':
            state["str"] = True; i += 1; continue
        m = re.match(r"'(\\.[^']*|[^'\\])'", line[i:])
        if m:
            i += len(m.group(0)); continue
        out.append(c); i += 1
    return "".join(out)


FN = re.compile(r"^\s*(pub(\([^)]*\))?\s+)?(const\s+)?(async\s+)?(unsafe\s+)?(extern\s+\"[^\"]*\"\s+)?fn\s+(\w+)")


def functions(lines):
    """(name, first line, line of `{`, line of `}`, is a command) for every fn with a body."""
    state = {"block": 0, "str": False, "raw": None}
    code = [code_only(l, state) for l in lines]
    found = []
    for i, line in enumerate(code):
        m = FN.match(line)
        if not m:
            continue
        # A command is a fn whose attributes, directly above it, include #[tauri::command].
        j, command = i - 1, False
        while j >= 0 and (lines[j].strip().startswith("#[") or lines[j].strip().startswith("///")
                          or lines[j].strip().startswith("//")):
            command = command or "tauri::command" in lines[j]
            j -= 1
        depth, open_line, k = 0, None, i
        while k < len(code):
            segment = code[k] if k != i else code[k][m.end():]
            for ch in segment:
                if open_line is None and ch == ";" and depth == 0:
                    k = len(code)  # a declaration without a body
                    break
                if ch == "{":
                    if open_line is None:
                        open_line = k
                    depth += 1
                elif ch == "}" and open_line is not None:
                    depth -= 1
                    if depth == 0:
                        found.append((m.group(7), i, open_line, k, command))
                        break
            else:
                k += 1
                continue
            break
    return found


def dependencies():
    names, inside = [], False
    for line in open("src-tauri/Cargo.toml", encoding="utf-8"):
        s = line.strip()
        if s.startswith("["):
            inside = s == "[dependencies]"
            continue
        m = re.match(r"^([A-Za-z0-9_-]+)\s*=", s)
        if inside and m:
            names.append(s)
    return sorted(names)


def measure():
    counts = {k: 0 for k in ("emit_outside_events", "db_lock_outside_state", "get_setting_outside_settings",
                             "files_over_400", "fns_over_60", "command_bodies_over_25",
                             "tauri_files_outside_allowed", "lib_rs_lines")}
    detail = {k: [] for k in counts}
    for rel, lines in sources():
        text = "\n".join(lines)
        top = rel.split("/")[0]
        in_db = top == "db.rs" or top == "db"
        if rel != "events.rs":
            # Every Emitter method (emit, emit_to, emit_filter, emit_str*), called as a method or UFCS.
            n = len(re.findall(r"(?:\.|\bEmitter::)emit(?:_str)?(?:_to|_filter)?\s*\(", text))
            counts["emit_outside_events"] += n
            if n: detail["emit_outside_events"].append(f"{rel}:{n}")
        if rel != "state.rs" and not in_db:
            n = text.count("db::lock(")
            counts["db_lock_outside_state"] += n
            if n: detail["db_lock_outside_state"].append(f"{rel}:{n}")
        if rel != "settings.rs" and not in_db:
            # Only the generic `get_setting` command's own definition is not a read (R18).
            body = re.sub(r"\bfn get_setting\(", "", text) if rel == "commands/settings.rs" else text
            n = len(re.findall(r"\bget_setting\(", body))
            counts["get_setting_outside_settings"] += n
            if n: detail["get_setting_outside_settings"].append(f"{rel}:{n}")
        if len(lines) > 400:
            counts["files_over_400"] += 1
            detail["files_over_400"].append(f"{rel}:{len(lines)}")
        for name, first, open_line, close, command in functions(lines):
            if close - first + 1 > 60:
                counts["fns_over_60"] += 1
                detail["fns_over_60"].append(f"{rel}:{first + 1}:{name}:{close - first + 1}")
            # The body is the lines between the opening and the closing brace.
            if command and close - open_line - 1 > 25:
                counts["command_bodies_over_25"] += 1
                detail["command_bodies_over_25"].append(f"{rel}:{first + 1}:{name}:{close - open_line - 1}")
        allowed = rel in TAURI_ALLOWED or top == "commands"
        # Comments and strings blanked: a doc comment or a file name that says "tauri" is not use.
        state = {"block": 0, "str": False, "raw": None}
        code = "\n".join(code_only(l, state) for l in lines)
        if not allowed and re.search(r"\btauri\b", code):
            counts["tauri_files_outside_allowed"] += 1
            detail["tauri_files_outside_allowed"].append(rel)
        if rel == "lib.rs":
            counts["lib_rs_lines"] = len(lines)
    return counts, detail


counts, detail = measure()
deps = dependencies()
if "--json" in sys.argv:
    print(json.dumps({"counts": counts, "dependencies": deps, "detail": detail}, indent=2))
    sys.exit(0)
if "--detail" in sys.argv:
    for k, v in detail.items():
        print(f"{k}: {' '.join(v)}")
    sys.exit(0)

base = json.load(open(BASELINES, encoding="utf-8"))
failed = False
for rule, current in counts.items():
    ceiling = base["rules"][rule]["ceiling"]
    mark = "" if current <= ceiling else "  OVER"
    failed |= current > ceiling
    print(f"{rule}: {current}/{ceiling}{mark}")
recorded = base["dependencies"]
diff = sorted(set(deps) ^ set(recorded))
print(f"dependencies_changed: {len(diff)}/0" + ("  OVER " + "; ".join(diff) if diff else ""))
failed |= bool(diff)
sys.exit(1 if failed else 0)
PY

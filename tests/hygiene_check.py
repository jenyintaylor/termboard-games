#!/usr/bin/env python3
"""Repository hygiene gate enforcing file-size, zero-comment, portability, and layering rules."""

import io
from pathlib import Path
import re
import subprocess
import sys
import tokenize

MAX_LINES = 475
SKIP_FILES = {"Cargo.lock"}
BINARY_SUFFIXES = {".png", ".jpg", ".jpeg", ".gif", ".ico", ".ttf", ".otf", ".woff"}
HOME_PATH_RE = re.compile(r"(/home/[A-Za-z0-9._-]+|~/[A-Za-z0-9._-]+)")
FORBIDDEN_LAYER_RE = re.compile(r"\bcrate::(chess|engine|go|shogi)\b")


def audited_files() -> list[Path]:
    """Return all git-tracked and untracked non-ignored files in the repository."""
    tracked = subprocess.check_output(["git", "ls-files"], text=True).splitlines()
    untracked = subprocess.check_output(
        ["git", "ls-files", "--others", "--exclude-standard"], text=True
    ).splitlines()
    seen: set[str] = set()
    result: list[Path] = []
    for line in tracked + untracked:
        item = line.strip()
        if item and item not in seen:
            seen.add(item)
            result.append(Path(item))
    return result


def find_rust_inline_comments(text: str) -> list[int]:
    """Return 1-based line numbers containing non-doc `//` or `/* */` Rust comments."""
    bad_lines: list[int] = []
    i = 0
    n = len(text)
    line = 1
    in_string = False
    raw_hashes: int | None = None

    while i < n:
        ch = text[i]
        if ch == "\n":
            line += 1
            i += 1
            continue

        if raw_hashes is not None:
            if ch == '"' and text[i + 1 : i + 1 + raw_hashes] == "#" * raw_hashes:
                i += 1 + raw_hashes
                raw_hashes = None
            else:
                i += 1
            continue

        if in_string:
            if ch == "\\" and i + 1 < n:
                if text[i + 1] == "\n":
                    line += 1
                i += 2
            elif ch == '"':
                in_string = False
                i += 1
            else:
                i += 1
            continue

        if ch in ("r", "b"):
            j = i + 1
            if ch == "b" and j < n and text[j] == "r":
                j += 1
            if ch == "r" or (j > i + 1):
                h = 0
                while j + h < n and text[j + h] == "#":
                    h += 1
                if j + h < n and text[j + h] == '"':
                    raw_hashes = h
                    i = j + h + 1
                    continue

        if ch == '"':
            in_string = True
            i += 1
            continue

        if ch == "'":
            if i + 2 < n and text[i + 1] == "\\" and i + 3 < n:
                end_q = text.find("'", i + 2)
                if end_q != -1 and end_q - i <= 10:
                    i = end_q + 1
                    continue
            elif i + 2 < n and text[i + 2] == "'":
                i += 3
                continue
            i += 1
            continue

        if ch == "/" and i + 1 < n and text[i + 1] == "/":
            third = text[i + 2] if i + 2 < n else "\n"
            is_doc = third in ("/", "!") and not (third == "/" and i + 3 < n and text[i + 3] == "/")
            if not is_doc:
                bad_lines.append(line)
            nl = text.find("\n", i)
            if nl == -1:
                break
            i = nl
            continue

        if ch == "/" and i + 1 < n and text[i + 1] == "*":
            third = text[i + 2] if i + 2 < n else ""
            is_doc = third in ("*", "!")
            if not is_doc:
                bad_lines.append(line)
            depth = 1
            i += 2
            while i < n and depth > 0:
                if text[i] == "\n":
                    line += 1
                    i += 1
                elif text[i : i + 2] == "/*":
                    depth += 1
                    i += 2
                elif text[i : i + 2] == "*/":
                    depth -= 1
                    i += 2
                else:
                    i += 1
            continue

        i += 1

    return bad_lines


def find_python_inline_comments(text: str) -> list[int]:
    """Return 1-based line numbers containing Python `#` comments (excluding line-1 shebang)."""
    bad_lines: list[int] = []
    reader = io.StringIO(text).readline
    for tok in tokenize.generate_tokens(reader):
        if tok.type == tokenize.COMMENT:
            lineno = tok.start[0]
            if lineno == 1 and tok.string.startswith("#!"):
                continue
            bad_lines.append(lineno)
    return bad_lines


def find_shell_hash_comments(lines: list[str]) -> list[int]:
    """Return 1-based line numbers containing standalone or trailing `#` comments."""
    bad_lines: list[int] = []
    for lineno, line in enumerate(lines, 1):
        if lineno == 1 and line.startswith("#!"):
            continue
        in_sq = False
        in_dq = False
        escaped = False
        for idx, ch in enumerate(line):
            if escaped:
                escaped = False
                continue
            if ch == "\\" and not in_sq:
                escaped = True
                continue
            if ch == "'" and not in_dq:
                in_sq = not in_sq
            elif ch == '"' and not in_sq:
                in_dq = not in_dq
            elif ch == "#" and not in_sq and not in_dq:
                if idx == 0 or line[idx - 1].isspace():
                    bad_lines.append(lineno)
                    break
    return bad_lines


def check_cargo_zero_deps(errors: list[str]) -> None:
    """Verify Cargo.toml declares zero external dependencies."""
    text = Path("Cargo.toml").read_text(encoding="utf-8")
    in_deps = False
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("["):
            in_deps = stripped in ("[dependencies]", "[dev-dependencies]", "[build-dependencies]")
            continue
        if in_deps and stripped and not stripped.startswith("#"):
            errors.append(f"Cargo.toml external dependency forbidden: {stripped}")


def main() -> int:
    """Run all standing hygiene audits and report every violation."""
    errors: list[str] = []
    files = audited_files()

    for path in files:
        if path.name in SKIP_FILES or path.suffix.lower() in BINARY_SUFFIXES or not path.exists():
            continue
        raw = path.read_text(encoding="utf-8", errors="replace")
        lines = raw.splitlines()
        if len(lines) > MAX_LINES:
            errors.append(f"{path}: {len(lines)} lines exceeds ceiling {MAX_LINES}")

        if path.suffix == ".rs":
            for lineno in find_rust_inline_comments(raw):
                errors.append(f"{path}:{lineno}: inline Rust comment forbidden")

        if path.suffix == ".py":
            for lineno in find_python_inline_comments(raw):
                errors.append(f"{path}:{lineno}: inline Python comment forbidden")

        if path.name == "Makefile" or path.name.startswith("Dockerfile"):
            for lineno in find_shell_hash_comments(lines):
                errors.append(f"{path}:{lineno}: inline '#' comment forbidden")

        if path.name != "AGENTS.md" and path.name != "hygiene_check.py":
            for lineno, line in enumerate(lines, 1):
                if HOME_PATH_RE.search(line):
                    errors.append(f"{path}:{lineno}: machine-specific home path forbidden")

        if path.suffix == ".rs" and path.parts and path.parts[0] == "src" and len(path.parts) >= 2:
            if path.parts[1] in ("core", "tui"):
                for lineno, line in enumerate(lines, 1):
                    if FORBIDDEN_LAYER_RE.search(line):
                        errors.append(
                            f"{path}:{lineno}: forbidden dependency on chess/engine/go/shogi"
                        )

    check_cargo_zero_deps(errors)

    if errors:
        for err in errors:
            print(f"HYGIENE FAIL: {err}", file=sys.stderr)
        return 1

    print(
        f"HYGIENE PASS: audited {len(files)} tracked files "
        f"(<= {MAX_LINES} lines, 0 inline comments, 0 deps)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

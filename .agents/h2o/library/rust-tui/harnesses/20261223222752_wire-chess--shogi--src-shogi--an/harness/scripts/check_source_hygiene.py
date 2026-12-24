#!/usr/bin/env python3
from __future__ import annotations

import argparse
import io
import os
import re
import subprocess
import sys
import tokenize

SKIP_DIRS = {".git", "target", "node_modules", "__pycache__"}


def _is_ident_char(ch: str) -> bool:
    return ch.isalnum() or ch == "_"


def _match_raw_string_start(text: str, i: int) -> tuple[int, int] | None:
    if i > 0 and _is_ident_char(text[i - 1]):
        return None
    n = len(text)
    j = i
    if text[j] in ("b", "c"):
        if j + 1 < n and text[j + 1] == "r":
            j += 2
        else:
            return None
    elif text[j] == "r":
        j += 1
    else:
        return None
    hashes = 0
    while j < n and text[j] == "#":
        hashes += 1
        j += 1
    if j < n and text[j] == '"':
        return j + 1, hashes
    return None


def find_rust_inline_comments(text: str) -> list[tuple[int, str]]:
    violations: list[tuple[int, str]] = []
    n = len(text)
    i = 0
    line = 1
    while i < n:
        ch = text[i]
        if ch == "\n":
            line += 1
            i += 1
            continue

        raw = _match_raw_string_start(text, i)
        if raw is not None:
            start, hashes = raw
            close = '"' + ("#" * hashes)
            end = text.find(close, start)
            if end == -1:
                line += text.count("\n", start)
                break
            line += text.count("\n", start, end + len(close))
            i = end + len(close)
            continue

        is_prefixed_str = (
            ch in ("b", "c")
            and i + 1 < n
            and text[i + 1] == '"'
            and (i == 0 or not _is_ident_char(text[i - 1]))
        )
        if ch == '"' or is_prefixed_str:
            j = i + (2 if is_prefixed_str else 1)
            while j < n:
                sc = text[j]
                if sc == "\\":
                    if j + 1 < n and text[j + 1] == "\n":
                        line += 1
                    j += 2
                elif sc == '"':
                    j += 1
                    break
                elif sc == "\n":
                    line += 1
                    j += 1
                else:
                    j += 1
            i = j
            continue

        is_prefixed_char = (
            ch == "b"
            and i + 1 < n
            and text[i + 1] == "'"
            and (i == 0 or not _is_ident_char(text[i - 1]))
        )
        if ch == "'" or is_prefixed_char:
            start = i + (2 if is_prefixed_char else 1)
            if start < n and text[start] == "\\":
                k = start + 2
                limit = min(n, start + 12)
                matched = False
                while k < limit and text[k] != "\n":
                    if text[k] == "'":
                        i = k + 1
                        matched = True
                        break
                    k += 1
                if matched:
                    continue
            elif start + 1 < n and text[start] != "\n" and text[start + 1] == "'":
                i = start + 2
                continue
            i += 1
            continue

        if ch == "/" and i + 1 < n and text[i + 1] == "/":
            end_of_line = text.find("\n", i)
            if end_of_line == -1:
                end_of_line = n
            third = text[i + 2] if i + 2 < n else ""
            fourth = text[i + 3] if i + 3 < n else ""
            is_doc = (third == "!") or (third == "/" and fourth != "/")
            if not is_doc:
                snippet = text[i:end_of_line].strip()[:80]
                violations.append((line, snippet))
            i = end_of_line
            continue

        if ch == "/" and i + 1 < n and text[i + 1] == "*":
            end_of_line = text.find("\n", i)
            if end_of_line == -1:
                end_of_line = n
            snippet = text[i:end_of_line].strip()[:80]
            violations.append((line, snippet))
            depth = 1
            j = i + 2
            while j < n and depth > 0:
                if text[j] == "/" and j + 1 < n and text[j + 1] == "*":
                    depth += 1
                    j += 2
                elif text[j] == "*" and j + 1 < n and text[j + 1] == "/":
                    depth -= 1
                    j += 2
                elif text[j] == "\n":
                    line += 1
                    j += 1
                else:
                    j += 1
            i = j
            continue

        i += 1
    return violations


def find_python_inline_comments(text: str) -> list[tuple[int, str]]:
    violations: list[tuple[int, str]] = []
    reader = io.StringIO(text).readline
    try:
        for tok in tokenize.generate_tokens(reader):
            if tok.type == tokenize.COMMENT:
                line_no, col = tok.start
                if line_no == 1 and col == 0 and tok.string.startswith("#!"):
                    continue
                violations.append((line_no, tok.string.strip()[:80]))
    except tokenize.TokenError as exc:
        loc = exc.args[1] if len(exc.args) > 1 else None
        line_no = loc[0] if isinstance(loc, tuple) and loc else 1
        violations.append((line_no, f"tokenize error: {exc.args[0]}"))
    return violations


def _normalize_path(path: str) -> str:
    norm = os.path.normpath(path).replace("\\", "/")
    if norm.startswith("./"):
        norm = norm[2:]
    return norm


def _parse_forbid_patterns(raw_specs: list[str]) -> list[tuple[str, re.Pattern[str]]]:
    rules: list[tuple[str, re.Pattern[str]]] = []
    for spec in raw_specs:
        if "=" not in spec:
            raise ValueError(f"--forbid-pattern must be PREFIX=REGEX, got: {spec!r}")
        prefix, regex = spec.split("=", 1)
        clean_prefix = prefix.replace("\\", "/")
        while clean_prefix.startswith("./"):
            clean_prefix = clean_prefix[2:]
        rules.append((clean_prefix, re.compile(regex)))
    return rules


def _normalize_exts(raw_exts: list[str]) -> set[str]:
    exts: set[str] = set()
    for item in raw_exts:
        for part in item.split(","):
            cleaned = part.strip().lower()
            if not cleaned:
                continue
            if not cleaned.startswith("."):
                cleaned = "." + cleaned
            exts.add(cleaned)
    return exts or {".rs"}


def _collect_files(paths: list[str], untracked_only: bool) -> list[str]:
    if paths:
        collected: list[str] = []
        for p in paths:
            if os.path.isdir(p):
                for root, dirs, files in os.walk(p):
                    dirs[:] = [d for d in dirs if d not in SKIP_DIRS]
                    for name in files:
                        collected.append(os.path.join(root, name))
            else:
                collected.append(p)
        return sorted(set(collected))

    cmd = ["git", "ls-files", "-z", "--others", "--exclude-standard"]
    if not untracked_only:
        cmd.append("--cached")
    res = subprocess.run(cmd, capture_output=True, text=True, check=False)
    if res.returncode == 0:
        return sorted({p for p in res.stdout.split("\0") if p})

    if untracked_only:
        return []
    fallback: list[str] = []
    for root, dirs, files in os.walk("."):
        dirs[:] = [d for d in dirs if d not in SKIP_DIRS]
        for name in files:
            fallback.append(os.path.normpath(os.path.join(root, name)))
    return sorted(set(fallback))


def main() -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Check tracked and untracked source files for line limits, "
            "non-doc Rust/Python comments, near-ceiling warnings, and forbidden patterns."
        )
    )
    parser.add_argument(
        "--ext",
        action="append",
        default=[],
        help="File extension(s) to check (repeatable or comma-separated; default: .rs).",
    )
    parser.add_argument(
        "--max-lines",
        type=int,
        default=0,
        help="Fail files exceeding this line count (0 disables the line-count check).",
    )
    parser.add_argument(
        "--warn-within",
        type=int,
        default=15,
        help="Warn on files within N lines of --max-lines (0 disables warnings; default: 15).",
    )
    parser.add_argument(
        "--no-inline-comments",
        action="store_true",
        help="Fail .rs files with non-doc // or /* */ comments and .py files with non-shebang # comments.",
    )
    parser.add_argument(
        "--forbid-pattern",
        action="append",
        default=[],
        help="Repeatable PREFIX=REGEX rule forbidding matching lines in files under PREFIX.",
    )
    parser.add_argument(
        "--untracked-only",
        action="store_true",
        help="Only check untracked non-ignored files from git ls-files.",
    )
    parser.add_argument(
        "paths",
        nargs="*",
        help="Optional explicit files or directories to scan.",
    )
    args = parser.parse_args()

    try:
        forbid_rules = _parse_forbid_patterns(args.forbid_pattern)
    except (ValueError, re.error) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2

    exts = _normalize_exts(args.ext)
    candidates = _collect_files(args.paths, args.untracked_only)
    checked = 0
    violations = 0
    near_limit: list[tuple[int, str]] = []
    warned_other_ext = False

    for path in candidates:
        if not os.path.isfile(path):
            continue
        _, ext = os.path.splitext(path)
        ext_low = ext.lower()
        if ext_low not in exts:
            continue
        checked += 1
        with open(path, "r", encoding="utf-8", errors="replace") as fh:
            text = fh.read()
        text = text.replace("\r\n", "\n").replace("\r", "\n")
        lines = text.splitlines()

        if args.max_lines > 0:
            line_count = len(lines)
            if line_count > args.max_lines:
                print(f"{path}: line count {line_count} > {args.max_lines}")
                violations += 1
            elif args.warn_within > 0 and line_count >= max(1, args.max_lines - args.warn_within):
                near_limit.append((line_count, path))

        if args.no_inline_comments:
            if ext_low == ".rs":
                for line_no, snippet in find_rust_inline_comments(text):
                    print(f"{path}:{line_no}: inline comment: {snippet}")
                    violations += 1
            elif ext_low == ".py":
                for line_no, snippet in find_python_inline_comments(text):
                    print(f"{path}:{line_no}: inline comment: {snippet}")
                    violations += 1
            elif not warned_other_ext:
                print(
                    "note: --no-inline-comments supports .rs and .py files",
                    file=sys.stderr,
                )
                warned_other_ext = True

        if forbid_rules:
            norm_path = _normalize_path(path)
            for prefix, regex in forbid_rules:
                if norm_path.startswith(prefix):
                    for idx, line_text in enumerate(lines, start=1):
                        if regex.search(line_text):
                            print(f"{path}:{idx}: forbidden pattern ({regex.pattern}): {line_text.strip()[:80]}")
                            violations += 1

    for line_count, path in sorted(near_limit, reverse=True):
        print(f"WARN: {path}: {line_count}/{args.max_lines} lines (close to cap; re-check after formatting)")

    status = "OK" if violations == 0 else "FAIL"
    print(f"{status}: checked {checked} file(s), {violations} violation(s).")
    return 0 if violations == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())

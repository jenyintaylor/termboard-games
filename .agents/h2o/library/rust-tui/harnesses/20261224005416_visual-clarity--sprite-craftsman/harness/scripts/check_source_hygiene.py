#!/usr/bin/env python3
"""Audit tracked and untracked source files for line caps, inline comments, and forbidden patterns."""

from __future__ import annotations

import argparse
import io
import os
import re
import subprocess
import sys
import tokenize

SKIP_DIRS = {".git", ".agents", "target", "node_modules", "__pycache__", ".venv", "venv"}


def _is_ident_char(ch: str) -> bool:
    return ch.isalnum() or ch == "_"


def _match_raw_string_start(text: str, i: int) -> tuple[int, int] | None:
    n = len(text)
    if text[i] == "r":
        if i > 0 and _is_ident_char(text[i - 1]):
            return None
        j = i + 1
    elif text[i] in ("b", "c") and i + 1 < n and text[i + 1] == "r":
        if i > 0 and _is_ident_char(text[i - 1]):
            return None
        j = i + 2
    else:
        return None
    hashes = 0
    while j < n and text[j] == "#":
        hashes += 1
        j += 1
    if j < n and text[j] == '"':
        return j + 1, hashes
    return None


def _skip_rust_char_literal(text: str, i: int) -> int | None:
    n = len(text)
    if i + 2 >= n or text[i] != "'":
        return None
    if text[i + 1] == "\\":
        j = i + 2
        limit = min(n, i + 16)
        while j < limit and text[j] != "\n":
            if text[j] == "'":
                return j + 1
            j += 1
        return None
    if text[i + 1] != "\n" and text[i + 1] != "'" and text[i + 2] == "'":
        return i + 3
    return None


def find_rust_inline_comments(text: str) -> list[tuple[int, str]]:
    """Return (line_number, snippet) for non-doc // and /* */ comments in Rust source."""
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
            i, hashes = raw
            closing = '"' + ("#" * hashes)
            end = text.find(closing, i)
            if end == -1:
                break
            line += text.count("\n", i, end)
            i = end + len(closing)
            continue
        if ch == '"':
            i += 1
            while i < n:
                c = text[i]
                if c == "\\":
                    if i + 1 < n and text[i + 1] == "\n":
                        line += 1
                    i += 2
                    continue
                if c == "\n":
                    line += 1
                elif c == '"':
                    i += 1
                    break
                i += 1
            continue
        if ch == "'":
            nxt = _skip_rust_char_literal(text, i)
            if nxt is not None:
                i = nxt
                continue
            i += 1
            continue
        if ch == "/" and i + 1 < n and text[i + 1] == "/":
            end = text.find("\n", i)
            if end == -1:
                end = n
            is_inner_doc = text.startswith("//!", i)
            is_outer_doc = text.startswith("///", i) and not text.startswith("////", i)
            if not (is_inner_doc or is_outer_doc):
                violations.append((line, text[i:end].strip()[:80]))
            i = end
            continue
        if ch == "/" and i + 1 < n and text[i + 1] == "*":
            start_line = line
            is_inner_doc = text.startswith("/*!", i)
            is_outer_doc = (
                text.startswith("/**", i)
                and not text.startswith("/***", i)
                and not text.startswith("/**/", i)
            )
            depth = 1
            j = i + 2
            while j < n and depth > 0:
                if text[j] == "\n":
                    line += 1
                    j += 1
                elif j + 1 < n and text[j] == "/" and text[j + 1] == "*":
                    depth += 1
                    j += 2
                elif j + 1 < n and text[j] == "*" and text[j + 1] == "/":
                    depth -= 1
                    j += 2
                else:
                    j += 1
            if not (is_inner_doc or is_outer_doc):
                snippet = text[i : min(j, i + 80)].splitlines()[0].strip()
                violations.append((start_line, snippet))
            i = j
            continue
        i += 1
    return violations


def find_python_inline_comments(text: str) -> list[tuple[int, str]]:
    """Return (line_number, snippet) for non-shebang # comments in Python source."""
    violations: list[tuple[int, str]] = []
    try:
        tokens = tokenize.generate_tokens(io.StringIO(text).readline)
        for tok in tokens:
            if tok.type == tokenize.COMMENT:
                if tok.start == (1, 0) and tok.string.startswith("#!"):
                    continue
                violations.append((tok.start[0], tok.string.strip()[:80]))
    except tokenize.TokenError:
        pass
    return violations


def _normalize_path(path: str) -> str:
    norm = path.replace("\\", "/")
    while norm.startswith("./"):
        norm = norm[2:]
    return norm


def _is_skipped_path(path: str) -> bool:
    parts = _normalize_path(path).split("/")
    return any(part in SKIP_DIRS for part in parts[:-1])


def _parse_forbid_patterns(raw_specs: list[str]) -> list[tuple[str, re.Pattern[str]]]:
    rules: list[tuple[str, re.Pattern[str]]] = []
    for spec in raw_specs:
        if "=" not in spec:
            raise ValueError(f"--forbid-pattern must be PREFIX=REGEX, got: {spec!r}")
        prefix, pattern = spec.split("=", 1)
        rules.append((_normalize_path(prefix), re.compile(pattern)))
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


def _infer_policy_from_script(script_path: str) -> tuple[int, bool]:
    """Infer optional (max_lines, no_inline_comments) policy from a repo hygiene script."""
    if not script_path or not os.path.isfile(script_path):
        return 0, False
    with open(script_path, "r", encoding="utf-8", errors="replace") as fh:
        content = fh.read()
    max_lines = 0
    const_match = re.search(
        r"\b(?:MAX_LINES|MAX_FILE_LINES|LINE_LIMIT|LINE_CEILING|CEILING)\s*(?::\s*int\s*)?=\s*(\d{2,4})\b",
        content,
    )
    if const_match:
        max_lines = int(const_match.group(1))
    else:
        cmp_match = re.search(r"\blen\([^)]+\)\s*>\s*(\d{2,4})\b", content)
        if cmp_match:
            max_lines = int(cmp_match.group(1))
    no_inline = "inline comment" in content.lower()
    return max_lines, no_inline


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
        return sorted({p for p in res.stdout.split("\0") if p and not _is_skipped_path(p)})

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
        "--infer-from",
        default="",
        help="Optional repo hygiene script path from which to infer max-lines and inline-comment rules.",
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

    max_lines = args.max_lines
    no_inline_comments = args.no_inline_comments
    if args.infer_from:
        inferred_cap, inferred_inline = _infer_policy_from_script(args.infer_from)
        if max_lines == 0:
            max_lines = inferred_cap
        if not no_inline_comments:
            no_inline_comments = inferred_inline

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

        if max_lines > 0:
            line_count = len(lines)
            if line_count > max_lines:
                print(f"{path}: line count {line_count} > {max_lines}")
                violations += 1
            elif args.warn_within > 0 and line_count >= max(1, max_lines - args.warn_within):
                near_limit.append((line_count, path))

        if no_inline_comments:
            if ext_low == ".rs":
                for line_no, snippet in find_rust_inline_comments(text):
                    print(f"{path}:{line_no}: inline comment: {snippet}")
                    violations += 1
            elif ext_low == ".py":
                for line_no, snippet in find_python_inline_comments(text):
                    print(f"{path}:{line_no}: inline comment: {snippet}")
                    violations += 1
            elif not warned_other_ext:
                print("note: --no-inline-comments supports .rs and .py files", file=sys.stderr)
                warned_other_ext = True

        if forbid_rules:
            norm_path = _normalize_path(path)
            for prefix, regex in forbid_rules:
                if norm_path.startswith(prefix):
                    for idx, line_text in enumerate(lines, start=1):
                        if regex.search(line_text):
                            print(
                                f"{path}:{idx}: forbidden pattern ({regex.pattern}): {line_text.strip()[:80]}"
                            )
                            violations += 1

    for line_count, path in sorted(near_limit, reverse=True):
        print(f"WARN: {path}: {line_count}/{max_lines} lines (close to cap; re-check after formatting)")

    status = "OK" if violations == 0 else "FAIL"
    print(f"{status}: checked {checked} file(s), {violations} violation(s).")
    return 0 if violations == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())

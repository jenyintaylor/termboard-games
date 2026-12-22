#!/usr/bin/env python3
"""Repository hygiene gate enforcing file-size, zero-comment, portability, and layering rules."""

from pathlib import Path
import re
import subprocess
import sys

MAX_LINES = 475
SKIP_FILES = {"Cargo.lock"}
RUST_INLINE_RE = re.compile(r"^\s*//($|[^/!])")
HASH_INLINE_RE = re.compile(r"^\s*#(?!\!)")
HOME_PATH_RE = re.compile(r"(/home/[A-Za-z0-9._-]+|~/[A-Za-z0-9._-]+)")
FORBIDDEN_LAYER_RE = re.compile(r"\bcrate::(chess|engine)\b")


def tracked_files() -> list[Path]:
    """Return all git-tracked files in the repository."""
    out = subprocess.check_output(["git", "ls-files"], text=True)
    return [Path(line) for line in out.splitlines() if line.strip()]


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
    files = tracked_files()

    for path in files:
        if path.name in SKIP_FILES or not path.exists():
            continue
        raw = path.read_text(encoding="utf-8", errors="replace")
        lines = raw.splitlines()
        if len(lines) > MAX_LINES:
            errors.append(f"{path}: {len(lines)} lines exceeds ceiling {MAX_LINES}")

        if path.suffix == ".rs":
            for lineno, line in enumerate(lines, 1):
                if RUST_INLINE_RE.match(line):
                    errors.append(f"{path}:{lineno}: inline Rust comment forbidden")

        if path.suffix == ".py" or path.name == "Makefile" or path.name.startswith("Dockerfile"):
            for lineno, line in enumerate(lines, 1):
                if HASH_INLINE_RE.match(line):
                    errors.append(f"{path}:{lineno}: inline '#' comment forbidden")

        if path.name != "AGENTS.md" and path.name != "hygiene_check.py":
            for lineno, line in enumerate(lines, 1):
                if HOME_PATH_RE.search(line):
                    errors.append(f"{path}:{lineno}: machine-specific home path forbidden")

        if path.parts and path.parts[0] == "src" and len(path.parts) >= 2:
            if path.parts[1] in ("core", "tui"):
                for lineno, line in enumerate(lines, 1):
                    if FORBIDDEN_LAYER_RE.search(line):
                        errors.append(f"{path}:{lineno}: forbidden dependency on chess/engine")

    check_cargo_zero_deps(errors)

    if errors:
        for err in errors:
            print(f"HYGIENE FAIL: {err}", file=sys.stderr)
        return 1

    print(f"HYGIENE PASS: audited {len(files)} tracked files (<= {MAX_LINES} lines, 0 inline comments, 0 deps)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

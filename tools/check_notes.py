#!/usr/bin/env python3
"""check_notes.py -- lint the roadmap IDs and the release notes.

The scheme is described in ROADMAP.md ("ID scheme") and CLAUDE.md. Three files
share one ID namespace: ROADMAP.md (planned), docs/ROADMAP-ABANDONED.md
(decided against; an abandoned ID stays spent) and docs/release-notes/
(shipped). This tool checks that namespace and the running accumulator,
docs/release-notes/unreleased.md, and allocates new IDs.

Released notes (`v*.md`) are immutable history: they are checked only for their
title and Keep a Changelog headings, never for the per-entry rules.

Usage:
    python tools/check_notes.py                 # lint; exit 1 on any error
    python tools/check_notes.py --next-id F     # print the next free ID
    python tools/check_notes.py --derive-bump   # print the bump the notes need
    python tools/check_notes.py --repo DIR      # operate on another tree (tests)
"""
from __future__ import annotations

import argparse
import re
import sys
from collections import Counter
from dataclasses import dataclass
from pathlib import Path

from _semver_vocab import BUMP_ORDER

REPO = Path(__file__).resolve().parent.parent

ACCUMULATOR = "docs/release-notes/unreleased.md"

_ID_RE = re.compile(r"(\d+\.\d+\.\d+)-([A-Z]+)(\d+)")
# A ROADMAP entry: a bullet whose first token is a bold code-span holding an ID.
# Anchoring here skips the prose examples in ROADMAP.md's "ID scheme" section.
_ROADMAP_ENTRY_RE = re.compile(r"^- \*\*`(\d+\.\d+\.\d+-[A-Z]+\d+)`")
# HTML comments carry instructions whose IDs are examples, not entries.
_HTML_COMMENT_RE = re.compile(r"<!--.*?-->", re.DOTALL)
# An accumulator entry's lead, the same shape ROADMAP.md entries use:
# - **`<ID>` — <title>.** or, for one of several entries with the same ID in a
# section, - **`<ID>` (n/N) — <title>.**
_RN_ENTRY_RE = re.compile(
    r"^- \*\*`(\d+\.\d+\.\d+-[A-Z]+\d+)`(?:\s+\((\d+)/(\d+)\))?\s*—\s")

_KAC_HEADINGS = {"Added", "Changed", "Deprecated", "Removed", "Fixed", "Security"}
_BEFORE_LABEL = "**Before:**"
_NOW_LABEL = "**Now:**"

# Keep a Changelog section -> the bump it implies.
_SECTION_BUMP = {
    "Added": "minor",
    "Changed": "patch",      # a breaking Changed entry must say **Breaking:**
    "Deprecated": "minor",
    "Removed": "major",
    "Fixed": "patch",
    "Security": "patch",
}

#: The two roadmap files and the state a bare bullet in each one carries.
_ROADMAP_FILES: tuple[tuple[str, str], ...] = (
    ("ROADMAP.md", "planned"),
    ("docs/ROADMAP-ABANDONED.md", "abandoned"),
)


@dataclass
class Finding:
    group: str
    severity: str  # "error" or "warn"
    location: str
    message: str


# ===========================================================================
# IDs
# ===========================================================================

def _blank_comments(text: str) -> str:
    """Drop HTML comments but keep their newlines, so line numbers stay true."""
    return _HTML_COMMENT_RE.sub(lambda m: "\n" * m.group(0).count("\n"), text)


def _parse_id(s: str) -> tuple[str, str, int] | None:
    m = _ID_RE.fullmatch(s)
    if not m:
        return None
    return m.group(1), m.group(2), int(m.group(3))


def project_version(repo: Path) -> str:
    """The `[package]` version in the root Cargo.toml, or "" if unreadable."""
    cargo = repo / "Cargo.toml"
    if not cargo.is_file():
        return ""
    section = ""
    for line in cargo.read_text(encoding="utf-8").splitlines():
        header = re.match(r"\s*\[([^\]]+)\]", line)
        if header:
            section = header.group(1).strip()
            continue
        m = re.match(r'\s*version\s*=\s*"(\d+\.\d+\.\d+)"', line)
        if m and section == "package":
            return m.group(1)
    return ""


def roadmap_ids_from_text(text: str, default_state: str = "planned") -> dict[str, str]:
    """Map each bold-bullet entry ID to 'planned' or 'abandoned'.

    A stray `## Abandoned` section in ROADMAP.md still counts its IDs as spent,
    so they never return to the `next-id` pool; `check_roadmap_ids` reports the
    heading as misfiled.
    """
    state = default_state
    out: dict[str, str] = {}
    for line in text.splitlines():
        if re.match(r"^##\s+Abandoned", line):
            state = "abandoned"
            continue
        if re.match(r"^##\s+", line):
            state = default_state
            continue
        m = _ROADMAP_ENTRY_RE.match(line)
        if m:
            out[m.group(1)] = state
    return out


def shipped_ids_from_text(text: str) -> set[str]:
    """Every ID in release-notes text, outside HTML comments.

    `promoted from <ID>` names the old, unshipped ID of a promoted question, so
    it is not a shipped one.
    """
    stripped = _HTML_COMMENT_RE.sub("", text)
    stripped = re.sub(r"promoted from\s+`?" + _ID_RE.pattern, "", stripped)
    return {m.group(0) for m in _ID_RE.finditer(stripped)}


def _notes_files(repo: Path) -> list[Path]:
    notes_dir = repo / "docs" / "release-notes"
    if not notes_dir.is_dir():
        return []
    files = sorted(notes_dir.glob("v*.md"))
    unreleased = repo / ACCUMULATOR
    if unreleased.is_file():
        files.append(unreleased)
    return files


def _gather_ids(repo: Path) -> tuple[dict[str, str], set[str]]:
    roadmap: dict[str, str] = {}
    for rel, default_state in _ROADMAP_FILES:
        md = repo / rel
        if md.is_file():
            roadmap.update(roadmap_ids_from_text(md.read_text(encoding="utf-8"),
                                                 default_state))
    shipped: set[str] = set()
    for md in _notes_files(repo):
        shipped |= shipped_ids_from_text(md.read_text(encoding="utf-8"))
    return roadmap, shipped


def next_id(repo: Path, prefix: str) -> str:
    """Next free ID for a bare TYPE (current cycle) or a VERSION-TYPE prefix.

    Reads planned, abandoned and shipped IDs alike: an abandoned number is
    never reissued.
    """
    if "-" in prefix:
        version, _, typ = prefix.partition("-")
    else:
        version, typ = project_version(repo), prefix
        if not version:
            raise ValueError(
                "--next-id: could not read the [package] version from "
                "Cargo.toml; pass an explicit <version>-<TYPE> instead")
    if not re.fullmatch(r"\d+\.\d+\.\d+", version) or not re.fullmatch(r"[A-Z]+", typ):
        raise ValueError(
            f"--next-id expects <TYPE> (e.g. F) or <version>-<TYPE> "
            f"(e.g. 0.1.0-F); got {prefix!r}")
    roadmap, shipped = _gather_ids(repo)
    nums = [
        p[2] for i in (set(roadmap) | shipped)
        if (p := _parse_id(i)) and p[0] == version and p[1] == typ
    ]
    return f"{version}-{typ}{(max(nums) + 1) if nums else 1}"


def check_roadmap_ids(repo: Path) -> list[Finding]:
    findings: list[Finding] = []
    roadmap, shipped = _gather_ids(repo)
    planned = {i for i, s in roadmap.items() if s == "planned"}
    abandoned = {i for i, s in roadmap.items() if s == "abandoned"}

    for i in sorted(planned & shipped):
        findings.append(Finding(
            "roadmap_ids", "error", "ROADMAP.md",
            f"{i} is open in ROADMAP but already shipped in release-notes "
            f"(collision: allocate a fresh ID with make next-id)"))

    # Re-scan each file: _gather_ids merges both into one dict, so an ID
    # bulleted in both files would vanish from one side of the intersection.
    seen: dict[str, set[str]] = {"planned": set(), "abandoned": set()}
    for rel, default_state in _ROADMAP_FILES:
        md = repo / rel
        if md.is_file():
            for i, s in roadmap_ids_from_text(md.read_text(encoding="utf-8"),
                                              default_state).items():
                seen[s].add(i)
    for i in sorted(seen["planned"] & seen["abandoned"]):
        findings.append(Finding(
            "roadmap_ids", "error", "ROADMAP.md",
            f"{i} is listed both as Planned and in docs/ROADMAP-ABANDONED.md"))

    roadmap_md = repo / "ROADMAP.md"
    if roadmap_md.is_file():
        for n, line in enumerate(roadmap_md.read_text(encoding="utf-8").splitlines(), 1):
            if re.match(r"^##\s+Abandoned", line):
                findings.append(Finding(
                    "roadmap_ids", "error", f"ROADMAP.md:{n}",
                    "abandoned entries live in docs/ROADMAP-ABANDONED.md; "
                    "ROADMAP.md carries forward-looking work only"))

    unreleased = repo / ACCUMULATOR
    if unreleased.is_file():
        for i in sorted(shipped_ids_from_text(unreleased.read_text(encoding="utf-8"))):
            parsed = _parse_id(i)
            if parsed and parsed[1] == "Q":
                findings.append(Finding(
                    "roadmap_ids", "error", ACCUMULATOR,
                    f"{i} is a Q-typed (open-question) ID that appears shipped: "
                    f"a Q must be promoted to B/DEV/DOC/F/STD before implementation"))

    active = project_version(repo)
    if active:
        by_type: dict[str, set[int]] = {}
        for i in planned | abandoned | shipped:
            p = _parse_id(i)
            if p and p[0] == active:
                by_type.setdefault(p[1], set()).add(p[2])
        for typ, nums in sorted(by_type.items()):
            for k in range(1, max(nums) + 1):
                if k not in nums:
                    findings.append(Finding(
                        "roadmap_ids", "warn", "ROADMAP.md",
                        f"{active}-{typ}{k} is missing from the {active}-{typ} "
                        f"sequence (gap in the active cycle)"))
    return findings


# ===========================================================================
# Release notes (Keep a Changelog)
# ===========================================================================

def check_changelog(repo: Path) -> list[Finding]:
    findings: list[Finding] = []
    for md in _notes_files(repo):
        rel = md.relative_to(repo).as_posix()
        lines = md.read_text(encoding="utf-8").splitlines()
        if not any(ln.startswith("# ") for ln in lines):
            findings.append(Finding("changelog", "error", rel,
                                    "missing a `# ` title heading"))
        for lineno, ln in enumerate(lines, 1):
            m = re.match(r"(#+)\s+(.*)", ln)
            if not m:
                continue
            level, heading = len(m.group(1)), m.group(2).strip()
            if level == 1:
                continue
            if heading in _KAC_HEADINGS:
                if level != 2:
                    findings.append(Finding(
                        "changelog", "error", f"{rel}:{lineno}",
                        f"`{'#' * level} {heading}` must be a `## ` "
                        f"Keep a Changelog section heading"))
            elif level == 2:
                findings.append(Finding(
                    "changelog", "error", f"{rel}:{lineno}",
                    f"`## {heading}` is not a Keep a Changelog category "
                    f"({', '.join(sorted(_KAC_HEADINGS))})"))
    unreleased = repo / ACCUMULATOR
    if unreleased.is_file():
        findings.extend(_check_accumulator_entries(repo, unreleased))
    return findings


def _entry_sort_key(block: str) -> tuple[int, int, int, str, int, int] | None:
    """Ascending-order key for one entry: its first (filing) ID, then its facet."""
    body = _HTML_COMMENT_RE.sub("", block)
    body = re.sub(r"promoted from\s+`?" + _ID_RE.pattern, "", body)
    m = _ID_RE.search(body)
    if not m:
        return None
    ver, typ, num = _parse_id(m.group(0))  # type: ignore[misc]
    major, minor, patch = (int(p) for p in ver.split("."))
    lead = _RN_ENTRY_RE.match(block)
    facet = int(lead.group(2)) if lead and lead.group(2) else 0
    return (major, minor, patch, typ, num, facet)


def _check_before_now(text: str, cur_id: str, typ: str, where: str) -> list[Finding]:
    """Every entry says what it does `**Now:**`; a fix also says `**Before:**`, first."""
    findings: list[Finding] = []
    now = text.find(_NOW_LABEL)
    before = text.find(_BEFORE_LABEL)
    if now < 0:
        findings.append(Finding(
            "changelog", "error", where,
            f"`{cur_id}` has no `{_NOW_LABEL}` part: say what the behaviour "
            f"is after the change (and under `{_BEFORE_LABEL}` what it was)"))
    if typ == "B" and before < 0:
        findings.append(Finding(
            "changelog", "error", where,
            f"`{cur_id}` is a fix with no `{_BEFORE_LABEL}` part: say what the "
            f"defective behaviour was, then under `{_NOW_LABEL}` what it is now"))
    if before >= 0 and now >= 0 and before > now:
        findings.append(Finding(
            "changelog", "error", where,
            f"`{cur_id}`: `{_BEFORE_LABEL}` must come before `{_NOW_LABEL}`"))
    return findings


def _check_section(rel: str, heading: str,
                   blocks: list[tuple[int, list[str]]]) -> list[Finding]:
    findings: list[Finding] = []
    parsed: list[tuple[int, str, tuple[int, int, int, str, int, int],
                       re.Match[str] | None]] = []
    for lineno, block in blocks:
        text = "\n".join(block)
        where = f"{rel}:{lineno}"
        key = _entry_sort_key(text)
        if key is None:
            findings.append(Finding(
                "changelog", "error", where,
                f"entry under `## {heading}` cites no roadmap ID "
                f"(every entry records the item it shipped)"))
            continue
        lead = _RN_ENTRY_RE.match(block[0])
        if lead is None:
            findings.append(Finding(
                "changelog", "error", where,
                f"entry under `## {heading}` must lead with its roadmap ID: "
                "``- **`<ID>` — <title>.** <body>``, the same shape ROADMAP.md uses"))
        cur_id = f"{key[0]}.{key[1]}.{key[2]}-{key[3]}{key[4]}"
        findings.extend(_check_before_now(text, cur_id, key[3], where))
        if key[3] in ("DOC", "DEV") and heading != "Changed":
            findings.append(Finding(
                "changelog", "error", where,
                f"`{cur_id}` is a {key[3]} entry under `## {heading}`: "
                f"{key[3]} work files under `## Changed` only (the section "
                f"drives the bump, and it changes no interface)"))
        parsed.append((lineno, cur_id, key, lead))

    counts = Counter(cur_id for _, cur_id, _, _ in parsed)
    seen: dict[str, set[int]] = {}
    prev_key = None
    prev_label = None
    for lineno, cur_id, key, lead in parsed:
        where = f"{rel}:{lineno}"
        total, facet = counts[cur_id], key[5]
        if total == 1 and facet:
            findings.append(Finding(
                "changelog", "error", where,
                f"`{cur_id}` appears once under `## {heading}`: drop the "
                f"`(n/N)` suffix"))
        elif total > 1 and not facet:
            findings.append(Finding(
                "changelog", "error", where,
                f"`{cur_id}` repeats {total} times under `## {heading}`: "
                f"suffix each entry's ID `(n/{total})`"))
        elif total > 1 and lead is not None and int(lead.group(3)) != total:
            findings.append(Finding(
                "changelog", "error", where,
                f"`{cur_id}` denominator is `/{lead.group(3)}` but it has "
                f"{total} entries under `## {heading}`: restate as `(n/{total})`"))
        if total > 1 and facet:
            bucket = seen.setdefault(cur_id, set())
            if facet in bucket or not 1 <= facet <= total:
                findings.append(Finding(
                    "changelog", "error", where,
                    f"`{cur_id}` facets must number 1..{total} once each "
                    f"under `## {heading}`"))
            bucket.add(facet)
        label = f"{cur_id} ({facet}/{total})" if facet else cur_id
        if prev_key is not None and key < prev_key:
            findings.append(Finding(
                "changelog", "error", where,
                f"`## {heading}` entries must ascend by roadmap ID: "
                f"{label} follows {prev_label}"))
        prev_key, prev_label = key, label
    return findings


def _check_accumulator_entries(repo: Path, unreleased: Path) -> list[Finding]:
    """Per-entry rules, for the accumulator only (released notes are history).

    Order within a section is (version, type, number), so in one cycle
    B < DEV < DOC < F < Q < STD.
    """
    findings: list[Finding] = []
    rel = unreleased.relative_to(repo).as_posix()
    text = _blank_comments(unreleased.read_text(encoding="utf-8"))
    heading: str | None = None
    blocks: list[tuple[int, list[str]]] = []
    for lineno, ln in enumerate(text.splitlines(), 1):
        if ln.startswith("## "):
            if heading is not None:
                findings.extend(_check_section(rel, heading, blocks))
            heading, blocks = ln[3:].strip(), []
        elif heading is None:
            continue
        elif ln.startswith("- "):
            blocks.append((lineno, [ln]))
        elif blocks:
            blocks[-1][1].append(ln)
    if heading is not None:
        findings.extend(_check_section(rel, heading, blocks))
    return findings


# ===========================================================================
# Bump
# ===========================================================================

def derive_bump(text: str) -> tuple[str | None, str]:
    """The bump an accumulator requires, and the evidence for it.

    The strongest section present wins; a `**Breaking:**` marker anywhere in an
    entry forces major. Returns (None, "no authored entries") for an empty
    accumulator.
    """
    body = _blank_comments(text)
    best: str | None = None
    evidence = "no authored entries"
    section: str | None = None
    blocks: list[tuple[int, str | None, list[str]]] = []
    for lineno, line in enumerate(body.splitlines(), start=1):
        m = re.match(r"^##\s+(\w+)\s*$", line)
        if m:
            section = m.group(1)
            continue
        if line.lstrip().startswith("- "):
            blocks.append((lineno, section, [line]))
        elif blocks:
            blocks[-1][2].append(line)
    for lineno, sect, block in blocks:
        if "**Breaking:**" in "\n".join(block):
            candidate, why = "major", f"**Breaking:** marker, line {lineno}"
        elif sect is not None and sect in _SECTION_BUMP:
            candidate, why = _SECTION_BUMP[sect], f"## {sect}, line {lineno}"
        else:
            continue
        if best is None or BUMP_ORDER.index(candidate) > BUMP_ORDER.index(best):
            best, evidence = candidate, why
    return best, evidence


# ===========================================================================
# CLI
# ===========================================================================

def check(repo: Path) -> list[Finding]:
    return check_roadmap_ids(repo) + check_changelog(repo)


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(
        description="Lint roadmap IDs and the release notes.")
    p.add_argument("--repo", type=Path, default=REPO,
                   help="repo root (default: this script's repo)")
    p.add_argument("--next-id", metavar="TYPE",
                   help="print the next free roadmap ID and exit; a bare TYPE "
                        "(e.g. F) uses the Cargo.toml version, or pass "
                        "VERSION-TYPE (e.g. 0.1.0-F) for another cycle")
    p.add_argument("--derive-bump", action="store_true",
                   help="print the bump the accumulated release notes require")
    args = p.parse_args(argv)
    repo = args.repo.resolve()

    if args.next_id:
        try:
            print(next_id(repo, args.next_id))
        except ValueError as e:
            print(str(e), file=sys.stderr)
            return 2
        return 0

    if args.derive_bump:
        acc = repo / ACCUMULATOR
        if not acc.is_file():
            print(f"ERROR: {ACCUMULATOR} is missing", file=sys.stderr)
            return 2
        bump, evidence = derive_bump(acc.read_text(encoding="utf-8"))
        if bump is None:
            print(f"ERROR: {ACCUMULATOR} has no authored entries", file=sys.stderr)
            return 1
        print(f"{bump} (from {evidence})")
        return 0

    findings = check(repo)
    for f in findings:
        print(f"{f.severity.upper()} [{f.group}] {f.location}: {f.message}",
              file=sys.stderr)
    return 1 if any(f.severity == "error" for f in findings) else 0


if __name__ == "__main__":
    sys.exit(main())

"""Sole definition of the SemVer bump vocabulary.

Imported by both `check_notes.py` (which derives the required bump from the
release-notes accumulator) and `gen_roadmap_table.py` (which validates the
`Bump:` tag on ROADMAP entries), so the two cannot disagree on what a valid
bump is.
"""
from __future__ import annotations

# Weakest first; the index is the rank.
BUMP_ORDER = ["patch", "minor", "major"]

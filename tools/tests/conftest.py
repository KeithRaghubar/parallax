"""Shared fixtures for the roadmap and release-notes tools."""
from __future__ import annotations

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

REPO = Path(__file__).resolve().parents[2]


@pytest.fixture
def repo(tmp_path: Path):
    """A minimal tree with the files the tools read, filled in by the test."""

    def make(roadmap: str = "", abandoned: str = "", notes: dict[str, str] | None = None,
             version: str = "0.1.0") -> Path:
        (tmp_path / "Cargo.toml").write_text(
            f'[package]\nname = "x"\nversion = "{version}"\n\n'
            '[dependencies]\nanyhow = { version = "9.9.9" }\n',
            encoding="utf-8",
        )
        (tmp_path / "ROADMAP.md").write_text(roadmap, encoding="utf-8")
        (tmp_path / "docs" / "release-notes").mkdir(parents=True, exist_ok=True)
        (tmp_path / "docs" / "ROADMAP-ABANDONED.md").write_text(abandoned, encoding="utf-8")
        for name, text in (notes or {}).items():
            (tmp_path / "docs" / "release-notes" / name).write_text(text, encoding="utf-8")
        return tmp_path

    return make

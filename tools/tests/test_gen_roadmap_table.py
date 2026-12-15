"""The Planned summary table is generated from each entry's tag."""
from __future__ import annotations

import pytest

import gen_roadmap_table as g

TABLE = (
    "<!-- BEGIN roadmap-table (generated) -->\n"
    "<!-- END roadmap-table -->\n"
)


def roadmap(*entries: str) -> str:
    return "# Roadmap\n\n## Planned\n\n" + TABLE + "\n" + "\n---\n\n".join(entries)


def entry(id_: str, title: str, tag: str = "low · Effort: small · Bump: patch") -> str:
    return f"- **`{id_}` — {title}.** Body.\n  *Priority: {tag}* — why.\n"


def test_table_is_in_triage_order():
    text = roadmap(
        entry("0.1.0-F2", "cheap and low"),
        entry("0.1.0-F1", "costly and high", "high · Effort: large · Bump: minor"),
        entry("0.1.0-B1", "cheap and low bug"),
    )
    rows = [ln for ln in g.build(text).splitlines() if ln.startswith("| `")]
    assert [r.split("`")[1] for r in rows] == ["0.1.0-F1", "0.1.0-B1", "0.1.0-F2"]
    assert rows[0] == "| `0.1.0-F1` | costly and high | high | large | minor |"


def test_inline_code_is_unwrapped_in_the_title():
    text = roadmap(entry("0.1.0-F1", "`parallax env` prints the fingerprint"))
    assert "| parallax env prints the fingerprint |" in g.build(text)


def test_an_untagged_entry_is_an_error():
    text = roadmap("- **`0.1.0-F1` — no tag.** Body.\n")
    with pytest.raises(g.RoadmapError, match="0.1.0-F1.*no"):
        g.build(text)


@pytest.mark.parametrize("tag", [
    "urgent · Effort: small · Bump: patch",
    "low · Effort: huge · Bump: patch",
    "low · Effort: small · Bump: epic",
])
def test_a_tag_outside_the_vocabulary_is_an_error(tag):
    with pytest.raises(g.RoadmapError):
        g.build(roadmap(entry("0.1.0-F1", "x", tag)))


def test_entries_after_the_planned_section_are_not_tabled():
    text = roadmap(entry("0.1.0-F1", "kept")) + "\n## Notes\n\n- **`0.1.0-F9` — not planned.**\n"
    rows = [ln for ln in g.build(text).splitlines() if ln.startswith("| `")]
    assert [r.split("`")[1] for r in rows] == ["0.1.0-F1"]


def test_a_fresh_table_round_trips():
    text = g.build(roadmap(entry("0.1.0-F1", "x")))
    assert g.build(text) == text


def test_the_printed_view_fits_the_width():
    entries = g.parse_entries(roadmap(entry("0.1.0-F1", "a very long title " * 10)))
    out = g.render_table(entries, pad=True, width=80)
    assert all(len(line) <= 80 for line in out.splitlines())
    assert "..." in out


def test_the_printed_view_sorts_by_effort():
    entries = g.parse_entries(roadmap(
        entry("0.1.0-F1", "large", "high · Effort: large · Bump: minor"),
        entry("0.1.0-F2", "small", "low · Effort: small · Bump: patch"),
    ))
    out = g.render_table(entries, sort="effort", pad=True, width=200)
    assert out.index("0.1.0-F2") < out.index("0.1.0-F1")

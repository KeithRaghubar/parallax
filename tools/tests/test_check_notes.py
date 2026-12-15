"""Roadmap IDs and the release-notes accumulator follow the scheme."""
from __future__ import annotations

import pytest

import check_notes as c
from conftest import REPO

ACC = "# parallax (unreleased)\n\n"


def errors(findings):
    return [f.message for f in findings if f.severity == "error"]


def warnings(findings):
    return [f.message for f in findings if f.severity == "warn"]


def planned(*ids: str) -> str:
    return "# Roadmap\n\n## Planned\n\n" + "\n---\n\n".join(
        f"- **`{i}` — item.** Body.\n" for i in ids)


def abandoned(*ids: str) -> str:
    return "# Abandoned\n\n" + "\n---\n\n".join(
        f"- **`{i}` — idea — decided against 2026-12-15.** Why.\n" for i in ids)


def notes(**sections: list[str]) -> str:
    out = ACC
    for heading, entries in sections.items():
        out += f"## {heading}\n\n" + "\n---\n\n".join(entries) + "\n\n"
    return out


def f(id_: str, body: str = "**Now:** it works.", facet: str = "") -> str:
    return f"- **`{id_}`{facet} — it works.** {body}\n"


# --- version and IDs -------------------------------------------------------

def test_the_version_is_the_packages_not_a_dependencys(repo):
    assert c.project_version(repo(version="0.4.2")) == "0.4.2"


def test_next_id_starts_at_one(repo):
    assert c.next_id(repo(), "F") == "0.1.0-F1"


def test_next_id_counts_planned_abandoned_and_shipped(repo):
    root = repo(
        roadmap=planned("0.1.0-F1"),
        abandoned=abandoned("0.1.0-F4"),
        notes={"unreleased.md": notes(Added=[f("0.1.0-F2")])},
    )
    assert c.next_id(root, "F") == "0.1.0-F5"
    assert c.next_id(root, "B") == "0.1.0-B1"


def test_next_id_ignores_other_cycles(repo):
    root = repo(roadmap=planned("0.0.9-F7"))
    assert c.next_id(root, "F") == "0.1.0-F1"
    assert c.next_id(root, "0.0.9-F") == "0.0.9-F8"


def test_next_id_rejects_a_malformed_prefix(repo):
    with pytest.raises(ValueError):
        c.next_id(repo(), "f1")


# --- roadmap_ids -----------------------------------------------------------

def test_a_planned_id_already_shipped_collides(repo):
    root = repo(roadmap=planned("0.1.0-F1"),
                notes={"unreleased.md": notes(Added=[f("0.1.0-F1")])})
    assert any("0.1.0-F1" in m and "shipped" in m for m in errors(c.check(root)))


def test_an_id_both_planned_and_abandoned_is_an_error(repo):
    root = repo(roadmap=planned("0.1.0-F1"), abandoned=abandoned("0.1.0-F1"))
    assert any("both" in m for m in errors(c.check(root)))


def test_an_abandoned_section_in_the_roadmap_is_misfiled(repo):
    root = repo(roadmap=planned("0.1.0-F1") + "\n## Abandoned\n\n- **`0.1.0-F2` — x.**\n")
    assert any("ROADMAP-ABANDONED" in m for m in errors(c.check(root)))


def test_a_shipped_question_was_never_promoted(repo):
    root = repo(notes={"unreleased.md": notes(Added=[f("0.1.0-Q1")])})
    assert any("Q-typed" in m for m in errors(c.check(root)))


def test_a_gap_in_the_active_cycle_warns(repo):
    root = repo(roadmap=planned("0.1.0-F1", "0.1.0-F3"))
    assert any("0.1.0-F2" in m for m in warnings(c.check(root)))
    assert errors(c.check(root)) == []


# --- changelog -------------------------------------------------------------

def test_a_clean_accumulator_passes(repo):
    root = repo(notes={"unreleased.md": notes(
        Added=[f("0.1.0-F1"), f("0.1.0-F2")],
        Changed=[f("0.1.0-DEV1")],
        Fixed=[f("0.1.0-B1", "**Before:** it broke. **Now:** it works.")],
    )})
    assert c.check(root) == []


def test_a_notes_file_needs_a_title(repo):
    root = repo(notes={"unreleased.md": notes(Added=[f("0.1.0-F1")]).replace(ACC, "")})
    assert any("title" in m for m in errors(c.check(root)))


def test_a_heading_outside_keep_a_changelog_is_an_error(repo):
    root = repo(notes={"unreleased.md": notes(Features=[f("0.1.0-F1")])})
    assert any("not a Keep a Changelog" in m for m in errors(c.check(root)))


def test_a_mislevelled_category_is_an_error(repo):
    text = ACC + "### Added\n\n" + f("0.1.0-F1")
    root = repo(notes={"unreleased.md": text})
    assert any("must be a `## `" in m for m in errors(c.check(root)))


def test_an_entry_must_cite_an_id(repo):
    root = repo(notes={"unreleased.md": notes(Added=["- **It works.** **Now:** yes.\n"])})
    assert any("cites no roadmap ID" in m for m in errors(c.check(root)))


def test_an_entry_must_lead_with_its_id(repo):
    entry = "- **It works.** **Now:** see `0.1.0-F1`.\n"
    root = repo(notes={"unreleased.md": notes(Added=[entry])})
    assert any("must lead with its roadmap ID" in m for m in errors(c.check(root)))


def test_entries_ascend_by_id_within_a_section(repo):
    root = repo(notes={"unreleased.md": notes(Added=[f("0.1.0-F2"), f("0.1.0-F1")])})
    assert any("must ascend" in m for m in errors(c.check(root)))


def test_bugs_sort_before_features_in_a_cycle(repo):
    root = repo(notes={"unreleased.md": notes(Changed=[
        f("0.1.0-B1", "**Before:** x. **Now:** y."), f("0.1.0-DEV1"), f("0.1.0-F1")])})
    assert c.check(root) == []


def test_every_entry_says_what_it_does_now(repo):
    root = repo(notes={"unreleased.md": notes(Added=[f("0.1.0-F1", "It works.")])})
    assert any("**Now:**" in m for m in errors(c.check(root)))


def test_a_fix_says_what_it_did_before(repo):
    root = repo(notes={"unreleased.md": notes(Fixed=[f("0.1.0-B1")])})
    assert any("**Before:**" in m for m in errors(c.check(root)))


def test_before_comes_first(repo):
    body = "**Now:** y. **Before:** x."
    root = repo(notes={"unreleased.md": notes(Fixed=[f("0.1.0-B1", body)])})
    assert any("must come before" in m for m in errors(c.check(root)))


@pytest.mark.parametrize("typ", ["DOC", "DEV"])
def test_docs_and_dev_work_file_under_changed(repo, typ):
    root = repo(notes={"unreleased.md": notes(Added=[f(f"0.1.0-{typ}1")])})
    assert any("`## Changed` only" in m for m in errors(c.check(root)))


def test_a_repeated_id_needs_facets(repo):
    root = repo(notes={"unreleased.md": notes(Added=[f("0.1.0-F1"), f("0.1.0-F1")])})
    assert any("suffix each entry" in m for m in errors(c.check(root)))


def test_a_stale_facet_denominator_is_an_error(repo):
    root = repo(notes={"unreleased.md": notes(Added=[
        f("0.1.0-F1", facet=" (1/3)"), f("0.1.0-F1", facet=" (2/3)")])})
    assert any("denominator" in m for m in errors(c.check(root)))


def test_correct_facets_pass(repo):
    root = repo(notes={"unreleased.md": notes(Added=[
        f("0.1.0-F1", facet=" (1/2)"), f("0.1.0-F1", facet=" (2/2)")])})
    assert c.check(root) == []


def test_released_notes_are_exempt_from_entry_rules(repo):
    root = repo(notes={"v0.1.0.md": "# parallax v0.1.0\n\n## Added\n\n- Anything.\n"})
    assert c.check(root) == []


# --- derive_bump -----------------------------------------------------------

@pytest.mark.parametrize("sections,bump", [
    ({"Changed": [f("0.1.0-DEV1")]}, "patch"),
    ({"Fixed": [f("0.1.0-B1")], "Added": [f("0.1.0-F1")]}, "minor"),
    ({"Removed": [f("0.1.0-F1")]}, "major"),
    ({"Changed": [f("0.1.0-F1", "**Breaking:** gone.\n  **Now:** x.")]}, "major"),
])
def test_the_bump_is_the_strongest_section(sections, bump):
    assert c.derive_bump(notes(**sections))[0] == bump


def test_an_empty_accumulator_needs_no_bump():
    assert c.derive_bump(ACC + "<!--\n## Added\n- x\n-->\n") == (None, "no authored entries")


# --- this repository ---------------------------------------------------------

def test_this_repository_follows_the_scheme():
    assert errors(c.check(REPO)) == []


def test_the_bump_evidence_cites_the_real_line():
    text = ACC + "<!--\none\ntwo\n-->\n\n## Added\n\n" + f("0.1.0-F1")
    assert c.derive_bump(text) == ("minor", "## Added, line 10")

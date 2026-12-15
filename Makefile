.PHONY: build test test-x lint fmt check clean layer-run \
	test-tools check-notes roadmap-table check-roadmap-table roadmap-view next-id next-bump

# Settings for layer-run. Add VK_LAYER_KHRONOS_validation to LAYERS to check the
# layer itself.
APP ?= vkcube
LAYERS ?= VK_LAYER_PARALLAX_frames
PARALLAX_LAYER_DIR ?= $(HOME)/.local/share/parallax/layer

build:
	cargo build --release

test:
	cargo test $(ARGS)

# Serial, with output. libtest has no fail-fast on stable; cargo already stops
# after the first failing test target.
test-x:
	cargo test $(ARGS) -- --test-threads=1 --nocapture

lint:
	cargo clippy --all-targets -- -D warnings

fmt:
	cargo fmt --all

check: check-roadmap-table check-notes test-tools
	cargo fmt --all --check && cargo clippy --all-targets -- -D warnings && cargo test

# The roadmap and release-notes scheme (ROADMAP.md, "ID scheme"). The tools are
# stdlib-only Python, run through uv with no project of their own.
PY := uv run --no-project python
SORT ?= triage

test-tools: ## Tests for the roadmap and release-notes tools
	uv run --no-project --with pytest pytest -q -p no:cacheprovider tools/tests

check-notes: ## Gate: roadmap IDs and the release-notes accumulator follow the scheme
	$(PY) tools/check_notes.py

roadmap-table: ## Regenerate the Planned summary table in ROADMAP.md
	$(PY) tools/gen_roadmap_table.py

check-roadmap-table: ## Gate: the Planned table is fresh and every entry is tagged
	$(PY) tools/gen_roadmap_table.py --check

# Read-only: SORT=<triage|id|item|priority|effort|bump> [REVERSE=1] [WIDTH=n].
roadmap-view: ## Print the Planned table sorted by SORT
	@$(PY) tools/gen_roadmap_table.py --print --sort $(SORT) \
	    $(if $(REVERSE),--reverse) $(if $(WIDTH),--width $(WIDTH))

# Always allocate a new ROADMAP ID with this: make next-id TYPE=F
next-id: ## Print the next free ROADMAP ID (TYPE=B|DEV|DOC|F|Q|STD)
	@$(PY) tools/check_notes.py --next-id $(TYPE)

next-bump: ## Print the version bump the release notes require
	@$(PY) tools/check_notes.py --derive-bump

# Run APP with the Vulkan layer logging its frames. Affects this launch only.
layer-run:
	cargo build --release -p parallax-layer
	@echo "logging to $(PARALLAX_LAYER_DIR)"
	VK_ADD_LAYER_PATH="$(CURDIR)/layer/manifest" VK_INSTANCE_LAYERS="$(LAYERS)" \
		PARALLAX_LAYER_DIR="$(PARALLAX_LAYER_DIR)" $(APP)

clean:
	cargo clean

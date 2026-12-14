.PHONY: build test test-x lint fmt check clean layer-run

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

check:
	cargo fmt --all --check && cargo clippy --all-targets -- -D warnings && cargo test

# Run APP with the Vulkan layer logging its frames. Affects this launch only.
layer-run:
	cargo build --release -p parallax-layer
	@echo "logging to $(PARALLAX_LAYER_DIR)"
	VK_ADD_LAYER_PATH="$(CURDIR)/layer/manifest" VK_INSTANCE_LAYERS="$(LAYERS)" \
		PARALLAX_LAYER_DIR="$(PARALLAX_LAYER_DIR)" $(APP)

clean:
	cargo clean

.PHONY: build test test-x lint fmt check clean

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

clean:
	cargo clean

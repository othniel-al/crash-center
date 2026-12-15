.PHONY: build run demo test deb install uninstall clean fmt lint

build:
	cargo build --release

run:
	cargo run

demo:
	cargo run -- --demo

test:
	cargo test

fmt:
	cargo fmt --all

lint:
	cargo clippy --all-targets -- -D warnings

deb:
	@command -v cargo-deb >/dev/null 2>&1 || cargo install cargo-deb --locked
	cargo deb
	@ls -1 target/debian/*.deb

install:
	./scripts/install.sh

uninstall:
	sudo apt-get remove -y crash-center

clean:
	cargo clean

# Thrift (prompt-cache-lint). Every target works from a clean clone with a Rust toolchain.
BIN := target/release/prompt-cache-lint
MUSL := x86_64-unknown-linux-musl
PLAYGROUND := playground/Cargo.toml

.PHONY: dev build test lint typecheck fmt stats stats-check bench demo walkthrough site e2e wasm docker fixtures

dev: ## Lint the fixtures with a debug build
	cargo run -- fixtures/clean fixtures/broken --fail-on never

build: ## Static release binary
	cargo build --release --target $(MUSL)

test:
	cargo test --lib --bins --tests
	cargo test --manifest-path $(PLAYGROUND)

lint:
	cargo fmt --all -- --check
	cargo clippy --all-targets -- -D warnings
	cargo fmt --manifest-path $(PLAYGROUND) -- --check
	cargo clippy --manifest-path $(PLAYGROUND) --all-targets -- -D warnings

typecheck:
	cargo check --all-targets
	cargo check --manifest-path $(PLAYGROUND) --all-targets

fmt:
	cargo fmt --all
	cargo fmt --manifest-path $(PLAYGROUND)

fixtures: ## Regenerate the fixture files
	python3 scripts/make_fixtures.py

stats: ## Measure and rewrite the README "By the numbers" table (needs tokei, cargo-llvm-cov)
	python3 scripts/stats.py

stats-check: ## Fail if the README table or bench/stats.json is out of date
	python3 scripts/stats.py --check

bench: ## Throughput benchmark; writes bench/results.json
	cargo bench --bench throughput

demo: ## assets/demo.gif and assets/demo.png (needs vhs, ttyd, ffmpeg)
	cargo build --release
	PATH="$(CURDIR)/target/release:$$PATH" vhs demo/demo.tape

walkthrough: ## docs/walkthrough.mp4 (needs vhs, ttyd, ffmpeg, jq)
	cargo build --release
	PATH="$(CURDIR)/target/release:$$PATH" vhs demo/walkthrough.tape

wasm: ## The playground's WebAssembly module (needs the wasm32-unknown-unknown target)
	cargo build --release --locked --manifest-path $(PLAYGROUND) --target wasm32-unknown-unknown

site: ## Static site for Cloudflare in site/dist, playground included
	cargo build --release
	PATH="$(CURDIR)/target/release:$$PATH" scripts/build_site.sh

e2e: site ## Browser tests of the site and playground (needs pnpm and Playwright's Chromium)
	cd e2e && pnpm install --frozen-lockfile && pnpm exec playwright test --trace off

docker:
	docker build -t prompt-cache-lint .

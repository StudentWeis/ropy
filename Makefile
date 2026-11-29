.DEFAULT_GOAL := help

CARGO ?= cargo

.PHONY: help setup build build-release run check test fmt fmt-check clippy doc precheck clean bench bench-compare bench-record bench-search

help: ## Show available development commands
	@awk 'BEGIN { FS = ":.*## " } /^[a-zA-Z0-9_-]+:.*## / { printf "  %-18s %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

setup: ## Install development tools and Git hooks
	./scripts/init.sh

build: ## Build the debug application
	$(CARGO) build --locked

build-release: ## Build the optimized application
	$(CARGO) build --locked --release

run: ## Build and run the debug application
	$(CARGO) run --locked

check: ## Check all targets and features
	$(CARGO) check --locked --workspace --all-targets --all-features

test: ## Run the test suite (unit, integration and doc tests)
	$(CARGO) test --locked --workspace --all-features

fmt: ## Format Rust code with the pinned stable rustfmt
	$(CARGO) fmt --all

fmt-check: ## Check Rust formatting without modifying files
	$(CARGO) fmt --all --check

clippy: ## Lint all targets and features
	$(CARGO) clippy --locked --workspace --all-targets --all-features -- -D warnings

doc: ## Generate documentation with warnings treated as errors
	RUSTDOCFLAGS="-D warnings" $(CARGO) doc --locked --workspace --no-deps

precheck: ## Run the full local pre-commit gate (including formatting)
	./scripts/precheck.sh

clean: ## Remove Cargo build artifacts
	$(CARGO) clean

BENCH_ARGS ?=
BASELINE ?=
CURRENT ?=

bench: ## Collect release size, storage latency and isolated macOS RSS
	python3 scripts/bench.py run $(BENCH_ARGS)

bench-compare: ## Compare with the repository baseline (optional BASELINE=... CURRENT=...)
	python3 scripts/bench.py compare $(if $(BASELINE),--baseline "$(BASELINE)",) $(if $(CURRENT),--current "$(CURRENT)",)

bench-record: ## Save CURRENT (default latest version result) in docs/benchmarks for the PR
	python3 scripts/bench.py record $(if $(CURRENT),--current "$(CURRENT)",)

bench-search: ## Benchmark production history filtering (SEARCH_BENCH_ARGS for Criterion options)
	$(CARGO) bench --locked -p ropy-core --bench search -- --noplot $(SEARCH_BENCH_ARGS)

targets := help build release test check fmt lint docs setup clean smoke test-integration test-determinism bench dist release-check format production-demo production-test production-diff writers-room-demo mcp mcp-test
.PHONY: $(targets)
help:
	@echo "Setup      setup build release clean"
	@echo "Quality    fmt format lint test test-integration test-determinism check"
	@echo "Writers    smoke production-demo production-test production-diff"
	@echo "Room       writers-room-demo mcp mcp-test"
	@echo "Delivery   docs bench release-check dist"
	@echo "Start with make check smoke"
build:
	cargo build --locked
release:
	cargo build --release --locked
test:
	cargo test --workspace --locked
check: lint test
	cargo fmt --all --check
fmt:
	cargo fmt --all
lint:
	cargo clippy --locked --workspace --all-targets -- -D warnings
docs:
	cargo doc --locked --no-deps
setup:
	cargo fetch --locked
clean:
	cargo clean
smoke: build
	@set -eu; dir=$$(mktemp -d); trap 'rm -rf "$$dir"' EXIT; \
	target/debug/showrunner init "$$dir/project"; \
	target/debug/showrunner -C "$$dir/project" build; \
	test -s "$$dir/project/dist/production.json"
test-integration:
	cargo test --locked --tests
test-determinism:
	cargo test --locked --test determinism
format: fmt
bench:
	cargo bench --locked --bench stages
release-check: check smoke docs release
	target/release/showrunner --version
dist: release-check
	mkdir -p dist
	tar -czf dist/showrunner-$$(rustc -vV | awk '/^host/ {print $$2}').tar.gz -C target/release showrunner
	tar -tzf dist/showrunner-$$(rustc -vV | awk '/^host/ {print $$2}').tar.gz
production-test:
	cargo test --locked --test records
production-demo: build
	sh tools/production-demo.sh target/debug/showrunner
production-diff: build
	sh tools/production-demo.sh target/debug/showrunner --diff

writers-room-demo: build
	sh tools/writers-room-demo.sh target/debug/showrunner
mcp:
	cargo build --locked --features mcp
mcp-test:
	cargo clippy --locked --all-features --all-targets -- -D warnings
	cargo test --locked --features mcp --test mcp

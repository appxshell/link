.PHONY: check fix test check-target

# Reads only: formatting, lint and types in Rust and TypeScript, the sample client as NSH checks an app, and the rules
# in tools/gate.ts.
check:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets --locked -- -D warnings
	nsh check examples/client
	bun tools/gate.ts
	bun fmt --check
	bun lint --max-warnings 0

# Rewrites what check reports, where a tool can.
fix:
	cargo clippy --workspace --all-targets --fix --allow-dirty --allow-staged
	cargo fmt --all
	bun lint --fix
	bun fmt

test:
	cargo test --workspace --locked
	bun test tools
	nsh test examples/client

# Whether the crates compile for a phone: make check-target TARGET=aarch64-apple-ios. iOS needs Xcode; Android needs
# the NDK's clang in CC_<target> and AR_<target>.
check-target:
	rustup target add $(TARGET)
	cargo check --locked -p xshell-link-core -p xshell-link-rust -p xshell-link-nsh --target $(TARGET)

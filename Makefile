.PHONY: test check fmt ui-check dev app

UI_DEPS = app/node_modules/.modules.yaml

test: $(UI_DEPS)
	cargo test --workspace
	cd app && pnpm vitest run

# Must be green before every commit.
check: $(UI_DEPS)
	cargo fmt --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo test --workspace
	$(MAKE) ui-check

ui-check: $(UI_DEPS)
	cd app && pnpm check
	cd app && pnpm vitest run

fmt:
	cargo fmt

# Run the app with hot reload (Vite on :1420).
dev: $(UI_DEPS)
	cd app && pnpm tauri dev

# Build slate.app (debug) into target/debug/bundle/macos/.
app: $(UI_DEPS)
	cd app && pnpm tauri build --debug

$(UI_DEPS): app/package.json app/pnpm-lock.yaml
	cd app && pnpm install --frozen-lockfile
	touch $@

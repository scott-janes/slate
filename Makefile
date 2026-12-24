.PHONY: test check fmt ui-check dev app release install install-app uninstall test-install

# Where `make install` puts slate.app, and the PATH folder it links `slate` into.
APP_DIR ?= /Applications
BIN_DIR ?= $(HOME)/.local/bin
# The release bundle `make release` builds (and `make install-app` copies).
RELEASE_APP ?= target/release/bundle/macos/slate.app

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

# Build slate.app (release) into target/release/bundle/macos/.
release: $(UI_DEPS)
	cd app && pnpm tauri build

# Build a release, copy slate.app to $(APP_DIR) and link `slate` (the binary
# inside the app) into $(BIN_DIR). Run `make install-app` to skip the build.
install: release
	$(MAKE) install-app

install-app:
	@test -x "$(RELEASE_APP)/Contents/MacOS/slate" || { echo "no release build at $(RELEASE_APP): run make install (or make release)"; exit 1; }
	mkdir -p "$(APP_DIR)" "$(BIN_DIR)"
	rm -rf "$(APP_DIR)/slate.app"
	cp -R "$(RELEASE_APP)" "$(APP_DIR)/slate.app"
	ln -sfn "$(APP_DIR)/slate.app/Contents/MacOS/slate" "$(BIN_DIR)/slate"
	@echo "installed $(APP_DIR)/slate.app and $(BIN_DIR)/slate"
	@case ":$$PATH:" in *":$(BIN_DIR):"*) ;; *) echo "note: $(BIN_DIR) isn't on your PATH; add it to use slate from a shell";; esac

# Remove slate.app from $(APP_DIR) and the `slate` link from $(BIN_DIR)
# (only if it is the link `make install` made).
uninstall:
	@if [ -L "$(BIN_DIR)/slate" ] && [ "$$(readlink "$(BIN_DIR)/slate")" = "$(APP_DIR)/slate.app/Contents/MacOS/slate" ]; then rm "$(BIN_DIR)/slate"; echo "removed $(BIN_DIR)/slate"; fi
	rm -rf "$(APP_DIR)/slate.app"
	@echo "removed $(APP_DIR)/slate.app"

# Install and uninstall into temp dirs (never /Applications or ~/.local/bin).
# Builds a release unless SKIP_BUILD=1 (then it needs one already built).
test-install:
	scripts/test-install.sh

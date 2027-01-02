.PHONY: test check bench fmt tidy ui-check site dev app shots release install install-app uninstall test-install version mac_only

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
	scripts/tidy-target.sh
	scripts/file-size-test.sh
	scripts/file-size.sh
	scripts/set-version-test.sh
	scripts/plugin-check.sh
	scripts/ci-changes-test.sh
	scripts/install-server-test.sh
	scripts/latest-json-test.sh
	cargo fmt --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo test --workspace
	$(MAKE) server-check ui-check

# The slate for a server, with no app (docs/architecture.md): the same code
# without the `desktop` feature.
server-check:
	cargo clippy -p slate --no-default-features --all-targets -- -D warnings
	cargo test -p slate --no-default-features

# Times slate-core on a generated 10k-Page Space against the budgets in
# docs/bench.md (core/examples/bench.rs). Not part of `make check`.
bench:
	cargo run --release -p slate-core --example bench

ui-check: $(UI_DEPS)
	cd app && pnpm check
	cd app && pnpm vitest run
	node scripts/site.mjs

# The website into target/site, failing on a broken link (scripts/site.mjs).
site: $(UI_DEPS)
	node scripts/site.mjs

fmt:
	cargo fmt

# Sets slate's version everywhere (the crates, the UI, Tauri, the sw
# plugin, Cargo.lock): V=X.Y.Z, or V=patch|minor|major from the current one.
version:
	scripts/set-version.sh "$(V)"

# Deletes the stray .o files killed builds leave in target/*/deps (they
# slow the file-watcher tests 100x and fill the disk). `make check` runs it first.
tidy:
	scripts/tidy-target.sh

# Run the app with hot reload (Vite on :1420).
dev: $(UI_DEPS)
	cd app && pnpm tauri dev

# Build the app (debug) into target/debug/bundle/: slate.app in macos/, a
# .deb and an AppImage on Linux, an installer in nsis/ on Windows.
app: $(UI_DEPS)
	cd app && pnpm tauri build --debug

# Screenshots of every screen in a dark and a light theme (the UI over the
# test fakes, headless Chrome at 1440x900 2x) into target/shots/.
# ONLY=<name part> and THEMES="<id> …" narrow it.
shots: $(UI_DEPS)
	scripts/shots.sh

$(UI_DEPS): app/package.json app/pnpm-lock.yaml
	cd app && pnpm install --frozen-lockfile
	touch $@

# Build the app (release) into target/release/bundle/, as `make app` does.
release: $(UI_DEPS)
	cd app && pnpm tauri build

# `make install` and `make uninstall` are macOS only; elsewhere the package
# `make release` builds installs slate.
mac_only:
	@[ "$$(uname -s)" = Darwin ] || { echo "make install is for macOS. Run make release, then install the package in target/release/bundle/ (Linux: deb/ or appimage/; Windows: nsis/)"; exit 1; }

# Build a release, copy slate.app to $(APP_DIR) and link `slate` (the binary
# inside the app) into $(BIN_DIR). Run `make install-app` to skip the build.
install: mac_only release
	$(MAKE) install-app

# The bundle id `make install` and `make uninstall` check before removing a
# slate.app, so another app's bundle of that name is never removed.
BUNDLE_ID = dev.slate.app

# Refuses an empty APP_DIR or BIN_DIR (the removal would be at the root),
# and a slate.app in APP_DIR that isn't slate's own bundle.
define check_dirs
	@test -n "$(APP_DIR)" || { echo "APP_DIR is empty: give the folder slate.app goes in"; exit 1; }
	@test -n "$(BIN_DIR)" || { echo "BIN_DIR is empty: give the folder the slate link goes in"; exit 1; }
	@if [ -e "$(APP_DIR)/slate.app" ]; then \
	  id=$$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$(APP_DIR)/slate.app/Contents/Info.plist" 2>/dev/null || echo "no bundle id"); \
	  [ "$$id" = "$(BUNDLE_ID)" ] || { echo "$(APP_DIR)/slate.app isn't slate's ($$id, not $(BUNDLE_ID)): leaving it alone"; exit 1; }; \
	fi
endef

install-app: mac_only
	$(check_dirs)
	@test -x "$(RELEASE_APP)/Contents/MacOS/slate" || { echo "no release build at $(RELEASE_APP): run make install (or make release)"; exit 1; }
	@if [ -e "$(BIN_DIR)/slate" ] && [ ! -L "$(BIN_DIR)/slate" ]; then echo "$(BIN_DIR)/slate isn't a link make install made: move it away, or give another BIN_DIR"; exit 1; fi
	mkdir -p "$(APP_DIR)" "$(BIN_DIR)"
	rm -rf "$(APP_DIR)/slate.app"
	cp -R "$(RELEASE_APP)" "$(APP_DIR)/slate.app"
	ln -sfn "$(APP_DIR)/slate.app/Contents/MacOS/slate" "$(BIN_DIR)/slate"
	@echo "installed $(APP_DIR)/slate.app and $(BIN_DIR)/slate"
	@case ":$$PATH:" in *":$(BIN_DIR):"*) ;; *) echo "note: $(BIN_DIR) isn't on your PATH; add it to use slate from a shell";; esac

# Remove slate.app from $(APP_DIR) and the `slate` link from $(BIN_DIR)
# (only if it is the link `make install` made).
uninstall: mac_only
	$(check_dirs)
	@if [ -L "$(BIN_DIR)/slate" ] && [ "$$(readlink "$(BIN_DIR)/slate")" = "$(APP_DIR)/slate.app/Contents/MacOS/slate" ]; then rm "$(BIN_DIR)/slate"; echo "removed $(BIN_DIR)/slate"; fi
	rm -rf "$(APP_DIR)/slate.app"
	@echo "removed $(APP_DIR)/slate.app"

# Install and uninstall into temp dirs (never /Applications or ~/.local/bin).
# Builds a release unless SKIP_BUILD=1 (then it needs one already built).
test-install:
	scripts/test-install.sh

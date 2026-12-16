set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-Command"]

export CARGO_BUILD_JOBS := env_var_or_default("OUTPOST_JOBS", "12")
package_command := if os() == "windows" { "powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package.ps1" } else { "bash scripts/package.sh" }

# List the available project commands.
default:
    @just --list

# Run the native game in development mode. Pass game arguments after `--`.
run *args:
    cargo run --bin outpost {{ args }}

# Run an optimized native build. Pass game arguments after `--`.
run-release *args:
    cargo run --release --bin outpost {{ args }}

# Build the native game in development mode.
build:
    cargo build --bin outpost

# Build the optimized native game.
build-release:
    cargo build --release --bin outpost

# Check all native targets and features without producing binaries.
check:
    cargo check --workspace --all-targets --all-features

# Check the browser target.
check-wasm:
    cargo check --target wasm32-unknown-unknown --bin outpost

# Format the Rust source.
fmt:
    cargo fmt --all

# Verify Rust formatting without changing files.
fmt-check:
    cargo fmt --all -- --check

# Run Clippy and reject warnings.
lint:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

# Run all tests. Additional arguments are passed to Cargo.
test *args:
    cargo test --workspace --all-targets --all-features {{ args }}

# Refresh changed infantry and Hive sprite sheets, portraits, and emergence art.
assets:
    cargo run --locked --features asset-pipeline --bin build-assets

# Rewrite all generated infantry and Hive sprite sheets, portraits, and emergence art.
assets-force:
    cargo run --locked --features asset-pipeline --bin build-assets -- --force

# Verify that the generated infantry and Hive art matches its sources.
assets-check:
    cargo run --locked --features asset-pipeline --bin build-assets -- --check

# Run the full local quality gate.
ci: fmt-check lint test assets-check check-wasm packaging-check

# Verify archive contents and check each WebP's dimensions and alpha.
packaging-check:
    {{ package_command }} check

# Package the native executable and WebP artwork for this platform in dist/.
package-native:
    {{ package_command }} native

# Package the size-optimized browser build and WebP artwork in dist/outpost-html and dist/outpost-html.zip.
package-web:
    {{ package_command }} web

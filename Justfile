set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-Command"]

export CARGO_BUILD_JOBS := env_var_or_default("OUTPOST_JOBS", "12")
python := env_var_or_default("OUTPOST_PYTHON", if os() == "windows" { "py -3" } else { "python3" })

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
    cargo check --all-targets --all-features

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
    cargo clippy --all-targets --all-features -- -D warnings

# Run all tests. Additional arguments are passed to Cargo.
test *args:
    cargo test --all-targets --all-features {{ args }}

# Refresh changed Hive sprite sheets and portraits.
assets:
    {{ python }} tools/animate_brood.py

# Rewrite all generated Hive sprite sheets and portraits.
assets-force:
    {{ python }} tools/animate_brood.py --force

# Verify that generated Hive art matches its source atlas.
assets-check:
    {{ python }} tools/animate_brood.py --check

# Run the full local quality gate.
ci: fmt-check lint test assets-check check-wasm packaging-check

# Verify the native archive layout without a release build.
packaging-check:
    {{ python }} tools/package_native.py --check

# Package the native executable and its assets into target/outpost-native.zip.
package-native: build-release
    {{ python }} tools/package_native.py

# Package the browser build into target/web.
package-web:
    {{ python }} web/build.py

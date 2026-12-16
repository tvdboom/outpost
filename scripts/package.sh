#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
repository="$(pwd -P)"
dist="$repository/dist"

assert_package_path() {
  if [[ -L "$1" ]]; then
    echo "Package path is a link: $1" >&2
    exit 1
  fi
}

write_archive() {
  local stage="$1" archive="$2"
  shift 2
  cargo run --locked -p package-assets -- "$stage" "$@"
  (cd "$stage" && zip -9qr "$archive" .)
}

kind="${1:-}"
case "$kind" in
  native|web|check) ;;
  *) echo "Usage: $0 native|web|check" >&2; exit 1 ;;
esac

assert_package_path "$dist"
mkdir -p "$dist"
temp="$(mktemp -d "$dist/.package-XXXXXXXX")"
trap 'assert_package_path "$dist"; assert_package_path "$temp"; rm -rf -- "$temp"' EXIT

if [[ "$kind" == check ]]; then
  mkdir "$temp/check"
  cp web/index.html "$temp/check/"
  touch "$temp/check/"{outpost,outpost.js,outpost_bg.wasm}
  write_archive "$temp/check" "$temp/check.zip" --check
  entries="$(unzip -Z1 "$temp/check.zip")"
  for file in outpost index.html outpost.js outpost_bg.wasm assets/art/menu.webp \
      assets/art/hive/brood-walk.webp assets/audio/menu-music.ogg assets/outpost.ico README.md; do
    grep -Fxq "$file" <<< "$entries"
  done
  if grep -Eiq '\.(png|jpe?g)$|^scenery/|/brood-atlas\.webp$' <<< "$entries"; then
    echo "Source artwork found in package" >&2
    exit 1
  fi
  echo "Package archive layout verified"
  exit
fi

cargo_target_dir="${CARGO_TARGET_DIR:-target}"
if [[ "$kind" == web ]]; then
  target=wasm32-unknown-unknown
  profile=wasm-release
  channel=html
  expected="$(tr -d '[:space:]' < scripts/wasm-bindgen-version.txt)"
  if [[ "$(wasm-bindgen --version 2>/dev/null || true)" != "wasm-bindgen $expected" ]]; then
    echo "Install the matching CLI with: cargo install wasm-bindgen-cli --version $expected --locked" >&2
    exit 1
  fi
else
  profile=release
  target="${TARGET:-$(rustc -vV | sed -n 's/^host: //p')}"
  case "$target" in
    *windows*) channel=windows; executable=outpost.exe ;;
    *apple-darwin*) channel=mac; executable=outpost ;;
    *) channel=linux; executable=outpost ;;
  esac
fi

if [[ "${SKIP_BUILD:-0}" != 1 ]]; then
  cargo build --locked --profile "$profile" --target "$target" --target-dir "$cargo_target_dir" --bin outpost
fi
stage="$temp/outpost-$channel"
mkdir "$stage"
if [[ "$kind" == web ]]; then
  wasm-bindgen "$cargo_target_dir/$target/$profile/outpost.wasm" \
    --target web --out-dir "$stage" --out-name outpost --no-typescript
  cp web/index.html "$stage/"
else
  cp "${BINARY_PATH:-$cargo_target_dir/$target/release/$executable}" "$stage/$executable"
  chmod +x "$stage/$executable"
fi
write_archive "$stage" "$stage.zip"

output="$dist/outpost-$channel"
assert_package_path "$dist"
assert_package_path "$output"
assert_package_path "$output.zip"
rm -rf -- "$output"
mv -- "$stage" "$output"
mv -f -- "$stage.zip" "$output.zip"
echo "Created $output.zip"

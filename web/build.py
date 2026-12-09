"""Build a static copy of Outpost into target/web."""

import argparse
from pathlib import Path
import shutil
import subprocess


ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "target" / "web"
TARGET = "wasm32-unknown-unknown"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--wasm-bindgen", default="wasm-bindgen", help="Path to the matching wasm-bindgen CLI")
    args = parser.parse_args()

    subprocess.run(["cargo", "build", "--locked", "--release", "--target", TARGET],
                   cwd=ROOT, check=True)
    subprocess.run([args.wasm_bindgen, "--target", "web", "--no-typescript",
                    "--out-dir", OUTPUT / "pkg",
                    ROOT / "target" / TARGET / "release" / "outpost.wasm"],
                   cwd=ROOT, check=True)
    shutil.copy2(ROOT / "web" / "index.html", OUTPUT / "index.html")
    shutil.copytree(ROOT / "assets", OUTPUT / "assets", dirs_exist_ok=True)
    print(f"Web build ready at {OUTPUT}")


if __name__ == "__main__":
    main()

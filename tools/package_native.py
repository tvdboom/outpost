"""Package the native Outpost release executable and its runtime assets."""

import argparse
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZIP_DEFLATED, ZipFile


ROOT = Path(__file__).resolve().parents[1]
EXECUTABLE = "outpost.exe" if os.name == "nt" else "outpost"


def package(binary, source, archive):
    if not (source / "assets" / "art" / "menu.jpg").is_file():
        raise FileNotFoundError("Outpost runtime assets are missing")

    archive.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=archive.parent) as temp:
        pending = Path(temp) / archive.name
        with ZipFile(pending, "w", ZIP_DEFLATED) as bundle:
            bundle.write(binary, EXECUTABLE)
            bundle.write(source / "README.md", "README.md")
            for asset in sorted((source / "assets").rglob("*")):
                if asset.is_file():
                    bundle.write(asset, asset.relative_to(source))
        pending.replace(archive)


def check_package():
    with TemporaryDirectory() as temp:
        root = Path(temp)
        files = {EXECUTABLE: b"binary", "README.md": b"readme", "assets/art/menu.jpg": b"asset"}
        for name, contents in files.items():
            path = root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(contents)

        archive = root / "target" / "outpost-native.zip"
        package(root / EXECUTABLE, root, archive)
        with ZipFile(archive) as bundle:
            if sorted(bundle.namelist()) != sorted(files):
                raise ValueError(f"Unexpected package entries: {bundle.namelist()}")
            for name, contents in files.items():
                if bundle.read(name) != contents:
                    raise ValueError(f"Incorrect package contents: {name}")
    print("Native package layout verified")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Check the package layout with sample files")
    if parser.parse_args().check:
        check_package()
        return

    metadata = subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=ROOT,
    )
    binary = Path(json.loads(metadata)["target_directory"]) / "release" / EXECUTABLE
    archive = ROOT / "target" / "outpost-native.zip"
    package(binary, ROOT, archive)
    print(f"Created {archive}")


if __name__ == "__main__":
    main()

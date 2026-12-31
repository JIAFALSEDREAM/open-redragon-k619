"""Check the base version and prepare the ten native release assets."""

import argparse
import hashlib
import json
import re
import tomllib
from pathlib import Path


def version(root, tag):
    workspace = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    base = workspace["workspace"]["package"]["version"]
    app = json.loads((root / "app/nsh.json").read_text(encoding="utf-8"))["version"]
    if app != base or not re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}", base):
        raise ValueError(f"Expected matching X.Y.Z versions, got Cargo {base} and NSH {app}")
    if tag is not None:
        identifier = r"(?:0|[1-9][0-9]*|[0-9A-Za-z-]*[A-Za-z-][0-9A-Za-z-]*)"
        if not re.fullmatch(rf"v{re.escape(base)}(?:-{identifier}(?:\.{identifier})*)?", tag):
            raise ValueError(f"Expected v{base} or a prerelease such as v{base}-beta.1, got {tag}")
    return base


def filenames(base):
    for arch, deb, win in [("x86_64", "amd64", "x64"), ("aarch64", "arm64", "arm64")]:
        yield f"k619-{base}-{arch}-unknown-linux-gnu.tar.gz"
        yield f"k619-{base}-{arch}-apple-darwin.tar.gz"
        yield f"k619-{base}-windows-{win}-portable.zip"
        yield f"open-redragon-k619_{base}_{deb}.deb"
        yield f"open-redragon-k619-{base}-1.{arch}.rpm"


def manifest(directory, base, *, stable_names=False):
    expected = set(filenames(base))
    actual = {p.name for p in directory.iterdir()} - {"SHA256SUMS"}
    if actual != expected:
        raise ValueError(f"Missing {sorted(expected - actual)}, unexpected {sorted(actual - expected)}")
    lines = []
    for name in sorted(expected):
        path = directory / name
        if path.is_symlink() or not path.is_file() or path.stat().st_size == 0:
            raise ValueError(f"Invalid or empty package {name}")
        with path.open("rb") as package:
            digest = hashlib.file_digest(package, "sha256").hexdigest()
        if stable_names:
            # GitHub latest/download requires the exact asset name across releases.
            name = (name.replace(f"-{base}-1.", "-")
                        .replace(f"-{base}-", "-")
                        .replace(f"_{base}_", "_"))
            path.rename(directory / name)
        lines.append(f"{digest}  {name}\n")
    output = directory / "SHA256SUMS"
    if output.is_symlink():
        raise ValueError("Invalid checksum path")
    output.write_text("".join(lines), encoding="ascii", newline="\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tag")
    parser.add_argument("--stable-names", action="store_true")
    parser.add_argument("--packages", type=Path)
    args = parser.parse_args()
    base = version(Path.cwd(), args.tag)
    if args.packages:
        manifest(args.packages, base, stable_names=args.stable_names)
    print(f"Checked release version {base}")

import hashlib
import tempfile
import unittest
from pathlib import Path

from release import filenames, manifest, version


class ReleaseChecks(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        (self.root / "Cargo.toml").write_text('[workspace.package]\nversion = "1.2.3"')
        (self.root / "app").mkdir()
        (self.root / "app/nsh.json").write_text('{"version":"1.2.3"}')

    def test_tag_and_app(self):
        for tag in [None, "v1.2.3", "v1.2.3-beta.1"]:
            self.assertEqual(version(self.root, tag), "1.2.3")
        for tag in ["v1.2.4", "v1.2.30", "v1.2.3-", "v1.2.3-beta..1", "v1.2.3-01"]:
            with self.assertRaises(ValueError, msg=tag):
                version(self.root, tag)
        (self.root / "app/nsh.json").write_text('{"version":"1.2.4"}')
        with self.assertRaises(ValueError):
            version(self.root, None)

    def test_latest_downloads(self):
        previous_assets = None
        for base in ("1.2.3", "2.0.0"):
            target = self.root / base
            target.mkdir()
            for name in filenames(base):
                (target / name).write_bytes(name.encode())
            manifest(target, base, stable_names=True)
            assets = {p.name for p in target.iterdir()}
            self.assertEqual(len(assets), 11)
            if previous_assets is not None:
                self.assertEqual(assets, previous_assets)
            previous_assets = assets
            for line in (target / "SHA256SUMS").read_text().splitlines():
                digest, name = line.split("  ")
                self.assertEqual(digest, hashlib.sha256((target / name).read_bytes()).hexdigest())

    def test_readme_download_links(self):
        target = self.root / "packages"
        target.mkdir()
        for name in filenames("1.2.3"):
            (target / name).write_bytes(name.encode())
        manifest(target, "1.2.3", stable_names=True)
        for readme in ("README.md", "README.en.md"):
            text = (Path(__file__).resolve().parents[1] / readme).read_text()
            for asset in target.iterdir():
                self.assertIn(f"/releases/latest/download/{asset.name})", text)

    def test_exact_package_set(self):
        target = self.root / "packages"
        target.mkdir()
        names = sorted(filenames("1.2.3"))
        self.assertEqual(len(set(names)), 10)
        for name in names:
            (target / name).write_bytes(name.encode())
        manifest(target, "1.2.3")
        self.assertEqual((target / "SHA256SUMS").read_text().splitlines(), [
            f"{hashlib.sha256(n.encode()).hexdigest()}  {n}" for n in names
        ])
        extra = target / "trial.zip"
        extra.touch()
        with self.assertRaises(ValueError):
            manifest(target, "1.2.3")
        extra.unlink()
        last = target / names[-1]
        last.write_bytes(b"")
        with self.assertRaises(ValueError):
            manifest(target, "1.2.3")
        last.unlink()
        with self.assertRaises(ValueError):
            manifest(target, "1.2.3")


if __name__ == "__main__":
    unittest.main()

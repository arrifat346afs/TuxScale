import os
import pathlib
import subprocess
import tempfile
import unittest


SCRIPTS = pathlib.Path(__file__).resolve().parents[1]
SETUP = SCRIPTS.parents[1] / "resources/python/setup-cuda-env.sh"


class PackagingTests(unittest.TestCase):
    def run_script(self, script, *args):
        return subprocess.run(
            ["bash", str(SCRIPTS / script), *map(str, args)],
            capture_output=True,
            text=True,
        )

    def test_download_size_boundary(self):
        with tempfile.TemporaryDirectory() as directory:
            package = pathlib.Path(directory) / "package with spaces.AppImage"
            for size, expected in ((1_999_999_999, 0), (2_000_000_000, 1), (2_000_000_001, 1)):
                with self.subTest(size=size):
                    with package.open("wb") as stream:
                        stream.truncate(size)  # Sparse: no multi-GB allocation.
                    result = self.run_script("check-package-sizes.sh", package)
                    self.assertEqual(result.returncode, expected, result.stderr)

    def test_missing_empty_and_mixed_packages_fail(self):
        with tempfile.TemporaryDirectory() as directory:
            empty = pathlib.Path(directory) / "empty.deb"
            empty.touch()
            valid = pathlib.Path(directory) / "valid.rpm"
            valid.write_bytes(b"package")
            for args in ((), (empty,), (empty.with_name("missing"),), (empty, valid)):
                with self.subTest(args=args):
                    self.assertNotEqual(self.run_script("check-package-sizes.sh", *args).returncode, 0)

    def test_setup_requires_new_directory(self):
        self.assertNotEqual(self.run_script(SETUP).returncode, 0)
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            target = root / "tuxscale-python"
            target.mkdir()
            data = target / "personal"
            data.write_text("keep")
            self.assertNotEqual(self.run_script(SETUP, target).returncode, 0)
            self.assertEqual(data.read_text(), "keep")

    def test_failed_download_allows_retry(self):
        with tempfile.TemporaryDirectory(prefix="with spaces ") as directory:
            root = pathlib.Path(directory)
            curl = root / "curl"
            curl.write_text("#!/bin/sh\nexit 42\n")
            curl.chmod(0o755)
            target = root / "tuxscale-python"
            for _ in range(2):
                result = subprocess.run(["bash", SETUP, target], capture_output=True,
                                        env=dict(os.environ, PATH=f"{root}:{os.environ['PATH']}"))
                self.assertEqual(result.returncode, 42)
                self.assertFalse(target.exists())
                self.assertTrue(curl.is_file())

    def test_launcher_skips_old_archive_and_preserves_host_path(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / "usr/lib").mkdir(parents=True)
            resources = root / "usr/share/tuxscale/resources"
            resources.mkdir(parents=True)
            (resources / "python-env.tar.xz").touch()
            app = root / "usr/bin/tuxscale"
            app.parent.mkdir()
            app.write_text('#!/bin/sh\necho "$TUXSCALE_ORIGINAL_LD_LIBRARY_PATH:$1"\n')
            app.chmod(0o755)
            launcher = root / "AppRun"
            launcher.write_bytes((SCRIPTS / "apprun.sh").read_bytes())
            result = subprocess.check_output(["sh", launcher, "argument with spaces"], text=True,
                                             env={"PATH": os.environ["PATH"], "LD_LIBRARY_PATH": "/host"})
            self.assertEqual(result.strip(), "/host:argument with spaces")

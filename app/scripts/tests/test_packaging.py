import hashlib
import contextlib
import io
import json
import os
import pathlib
import shutil
import subprocess
import runpy
import sys
import tempfile
import tarfile
import unittest
from types import ModuleType, SimpleNamespace
from unittest.mock import patch


SCRIPTS = pathlib.Path(__file__).resolve().parents[1]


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

    def test_pruning_retains_runtime_and_licenses(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            site = root / "lib/python3.11/site-packages"
            removed = [
                root / "include/Python.h",
                site / "torch/include/torch.h",
                site / "torch/share/cmake/Torch.cmake",
                site / "example/tests/test_example.py",
                site / "example/__pycache__/example.pyc",
                root / "lib/libpython.a",
            ]
            retained = [
                root / "share/licenses/python/LICENSE",
                site / "example-1.0.dist-info/LICENSE",
                site / "example/__init__.py",
                site / "triton/backends/nvidia/include/cuda.h",
                site / "torch/share/NOTICE",
            ]
            for path in removed + retained:
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("fixture\n")
            library = site / "nvidia/cuda_runtime/lib/libcudart.so.12"
            library.parent.mkdir(parents=True)
            shutil.copy2(shutil.which("true"), library)
            alias = library.with_name("libcudart.so")
            alias.symlink_to(library.name)
            # No target interpreter: pruning must use the host, since stripping
            # libpython from a running target interpreter crashes it.
            for _ in range(2):
                result = self.run_script("prune-python.sh", root)
                self.assertEqual(result.returncode, 0, result.stderr)
            self.assertTrue(all(not path.exists() for path in removed))
            self.assertTrue(all(path.read_text() == "fixture\n" for path in retained))
            self.assertTrue(alias.is_symlink())
            self.assertEqual(subprocess.run([str(library)]).returncode, 0)

    def test_dependency_plan_removes_only_unused_files(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            python = root / "bin/python3"
            python.parent.mkdir()
            python.write_text('#!/bin/sh\nprintf \'%s\\n\' \'{"files": ["unused/library"], "packages": ["training"]}\'\n')
            python.chmod(0o755)
            unused = root / "unused/library"
            unused.parent.mkdir()
            unused.write_text("unused\n")
            retained = root / "lib/runtime-library"
            retained.parent.mkdir()
            retained.write_text("runtime\n")
            result = self.run_script("prune-python.sh", root)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertFalse(unused.exists())
            self.assertTrue(retained.is_file())


class DependencyPlanTests(unittest.TestCase):
    def test_runtime_extras_cuda_and_shared_wheel_files_are_preserved(self):
        for gui in (False, True):
            with self.subTest(gui=gui), tempfile.TemporaryDirectory() as directory:
                root = pathlib.Path(directory)
                dependencies = {
                    "spandrel": ["feature[needed]"],
                    "feature": ["extra-backend; needed", "training; training"],
                }
                names = ["torch", "torchvision", "spandrel", "numpy", "pillow", "packaging", "feature", "extra-backend", "training", "nvidia-dynamic-cu12", "triton", "opencv-python", "opencv-python-headless"]
                distributions = []
                # Empty metadata directories can remain after pruning a reused
                # environment and must not break a subsequent packaging run.
                distributions.append(SimpleNamespace(metadata={}))
                for name in names:
                    files = [f"site/{name}/runtime.py", f"site/{name}.dist-info/LICENSE"]
                    if name.startswith("opencv-"):
                        files.append("site/cv2/cv2.so")  # Shared by both wheels.
                    if name == "training":
                        files.append("../outside-environment")
                    distributions.append(SimpleNamespace(
                        metadata={"Name": name}, requires=dependencies.get(name, []),
                        files=files, locate_file=lambda file: root / file,
                    ))

                def requirement(value):
                    name, _, condition = value.partition("; ")
                    base, _, extras = name.partition("[")
                    marker = None
                    if condition:
                        marker = SimpleNamespace(evaluate=lambda environment: environment["extra"] == condition)
                    return SimpleNamespace(name=base, extras={extras.rstrip("]")} if extras else set(), marker=marker)

                modules = {
                    "cv2": SimpleNamespace(getBuildInformation=lambda: "GUI: QT5" if gui else "GUI: NONE"),
                    "packaging": ModuleType("packaging"),
                    "packaging.requirements": SimpleNamespace(Requirement=requirement),
                    "packaging.utils": SimpleNamespace(canonicalize_name=lambda name: name.lower().replace("_", "-")),
                }
                output = io.StringIO()
                with patch.dict(sys.modules, modules), patch("importlib.metadata.distributions", return_value=distributions), patch.object(sys, "argv", ["planner", str(root)]), contextlib.redirect_stdout(output):
                    runpy.run_path(str(SCRIPTS / "python-runtime-files.py"), run_name="__main__")
                plan = json.loads(output.getvalue())
                inactive = "opencv-python-headless" if gui else "opencv-python"
                self.assertEqual(set(plan["packages"]), {"training", inactive})
                self.assertIn("site/training/runtime.py", plan["files"])
                self.assertNotIn("site/cv2/cv2.so", plan["files"])
                self.assertNotIn("../outside-environment", plan["files"])
                self.assertTrue(all("nvidia-" not in path and "triton" not in path for path in plan["files"]))


class LauncherTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = pathlib.Path(self.temporary.name)
        self.appdir = self.root / "AppDir with spaces"
        self.resources = self.appdir / "usr/share/tuxscale/resources"
        self.resources.mkdir(parents=True)
        (self.appdir / "usr/lib").mkdir()
        (self.appdir / "usr/bin").mkdir()
        tools = self.appdir / "usr/libexec/tuxscale"
        tools.mkdir(parents=True)
        for tool in ("tar", "xz"):
            (tools / tool).symlink_to(shutil.which(tool))
        self.launcher = self.appdir / "AppRun"
        shutil.copy2(SCRIPTS / "apprun.sh", self.launcher)
        self.launcher.chmod(0o755)
        app = self.appdir / "usr/bin/tuxscale"
        app.write_text('#!/bin/sh\nprintf "%s\\n" "${TUXSCALE_PYTHON_PATH:-}" "${TUXSCALE_ORIGINAL_LD_LIBRARY_PATH-unset}" "$@"\n')
        app.chmod(0o755)
        environment = self.root / "python-env"
        (environment / "bin").mkdir(parents=True)
        python = environment / "bin/python3"
        python.write_text("#!/bin/sh\nexit 0\n")
        python.chmod(0o755)
        self.archive = self.resources / "python-env.tar.xz"
        with tarfile.open(self.archive, "w:xz") as archive:
            archive.add(environment, arcname="python-env")
        self.identifier = hashlib.sha256(self.archive.read_bytes()).hexdigest()
        self.archive.with_suffix(".xz.sha256").write_text(self.identifier + "\n")
        self.cache = self.root / "cache/tuxscale/python" / self.identifier
        self.env = {key: value for key, value in os.environ.items() if not key.startswith("TUXSCALE_")}
        self.env.pop("LD_LIBRARY_PATH", None)
        self.env["XDG_CACHE_HOME"] = str(self.root / "cache")

    def launch(self):
        return subprocess.run([str(self.launcher), "argument with spaces"], env=self.env, capture_output=True, text=True)

    def test_offline_extraction_cache_reuse_and_host_library_path(self):
        for original in (None, "", "/host/libraries"):
            with self.subTest(original=original):
                if original is not None:
                    self.env["LD_LIBRARY_PATH"] = original
                result = self.launch()
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(result.stdout.splitlines(), [str(self.cache / "bin/python3"), original if original is not None else "unset", "argument with spaces"])
        self.assertTrue((self.cache / ".tuxscale-complete").is_file())
        # Cached launches must not extract again, even when archive reading fails.
        self.archive.write_bytes(b"not an xz archive")
        result = self.launch()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertNotIn("Preparing", result.stderr)
        self.assertFalse(list(self.cache.parent.glob(".extract-*")))

    def test_corrupt_archive_does_not_launch_or_leave_partial_cache(self):
        self.archive.write_bytes(b"not an xz archive")
        result = self.launch()
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "")
        self.assertFalse(self.cache.exists())
        self.assertFalse(list(self.cache.parent.glob(".extract-*")))

    def test_custom_python_bypasses_extraction(self):
        self.env["TUXSCALE_PYTHON_PATH"] = "/custom/python3"
        self.archive.write_bytes(b"not an xz archive")
        result = self.launch()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.splitlines()[0], "/custom/python3")
        self.assertFalse(self.cache.exists())

    def test_concurrent_launches_share_complete_cache(self):
        processes = [subprocess.Popen([str(self.launcher)], env=self.env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) for _ in range(2)]
        for process in processes:
            stdout, stderr = process.communicate(timeout=30)
            self.assertEqual(process.returncode, 0, stderr)
            self.assertEqual(stdout.splitlines()[0], str(self.cache / "bin/python3"))
        self.assertTrue((self.cache / ".tuxscale-complete").is_file())
        self.assertFalse((self.cache / "python-env").exists())
        self.assertFalse(list(self.cache.parent.glob(".extract-*")))

    def test_compression_helper_produces_launchable_offline_bundle(self):
        shutil.copytree(self.root / "python-env", self.resources / "python-env")
        # Replace the fixture's symlinks with the tools installed by the helper.
        shutil.rmtree(self.appdir / "usr/libexec/tuxscale")
        result = subprocess.run(["bash", str(SCRIPTS / "compress-python.sh"), str(self.appdir)], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse((self.resources / "python-env").exists())
        digest = hashlib.sha256(self.archive.read_bytes()).hexdigest()
        self.assertEqual(self.archive.with_suffix(".xz.sha256").read_text().strip(), digest)
        self.assertTrue((self.appdir / "usr/share/licenses/tuxscale/tar-LICENSE").is_file())
        self.assertTrue((self.appdir / "usr/share/licenses/tuxscale/xz-LICENSE").is_file())
        result = self.launch()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.splitlines()[0], str(self.cache.parent / digest / "bin/python3"))


if __name__ == "__main__":
    unittest.main()

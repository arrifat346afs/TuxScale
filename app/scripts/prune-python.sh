#!/usr/bin/env bash
set -euo pipefail

target="${1:?Pass the bundled Python environment path}"
script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Only prune the packaged copy. Keep inference sources, their metadata/licenses,
# Triton, and every CUDA shared library so inference and GPU support are intact.
# Run with the host interpreter: stripping the loaded libpython in place would
# crash an interpreter running from the environment being pruned.
python3 -I -S -B - "$target" "$script_dir/python-runtime-files.py" <<'PY'
import json
import pathlib
import shutil
import subprocess
import sys

root = pathlib.Path(sys.argv[1]).resolve()
site = root / "lib/python3.11/site-packages"
before = sum(p.stat().st_size for p in root.rglob("*") if p.is_file())
# Reused development environments can include training, face restoration, and
# duplicate OpenCV packages. Retain the workers' dependency closure and all CUDA.
python = root / "bin/python3"
if python.is_file():
    plan = json.loads(subprocess.check_output([
        str(python), "-I", "-B", sys.argv[2], str(root),
    ], text=True))
    for relative in plan["files"]:
        path = root / relative
        if path.is_file() or path.is_symlink():
            path.unlink()
    if plan["packages"]:
        print("Removed unused Python packages: " + ", ".join(plan["packages"]))
for path in (root / "include", site / "torch/include", site / "torch/share/cmake"):
    if path.is_dir():
        shutil.rmtree(path)
for path in list(root.rglob("*")):
    if path.is_dir() and path.name in {"__pycache__", "tests", "test"}:
        shutil.rmtree(path, ignore_errors=True)
    elif path.is_file() and path.suffix in {".a", ".pyc", ".pyo"}:
        path.unlink()
strip = shutil.which("strip")
if not strip:
    raise SystemExit("strip is required to minimize the bundled Python runtime")
for path in root.rglob("*.so*"):
    if path.is_file() and not path.is_symlink():
        with path.open("rb") as stream:
            if stream.read(4) != b"\x7fELF":
                continue
        subprocess.run([strip, "--strip-unneeded", str(path)], check=True)
after = sum(p.stat().st_size for p in root.rglob("*") if p.is_file())
print(f"Bundled Python: {before:,} -> {after:,} bytes before compression")
PY

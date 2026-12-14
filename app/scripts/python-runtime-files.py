"""Plan removal of packages unused by TuxScale's Spandrel inference workers.

Run with the bundled interpreter before pruning; emit JSON for the host pruner.
Shared wheel files (notably cv2) are retained whenever a runtime wheel owns them.
"""

import importlib.metadata
import json
import pathlib
import re
import sys

import cv2
from packaging.requirements import Requirement
from packaging.utils import canonicalize_name


root = pathlib.Path(sys.argv[1]).resolve()
distributions = {
    canonicalize_name(dist.metadata["Name"]): dist
    for dist in importlib.metadata.distributions()
    if dist.metadata.get("Name")
}
roots = {"torch", "torchvision", "spandrel", "numpy", "pillow", "packaging"}
if re.search(r"^\s*GUI:\s*NONE\s*$", cv2.getBuildInformation(), re.M):
    roots.add("opencv-python-headless")
else:
    roots.add("opencv-python")
# Keep all installed CUDA components, plus the compiler/runtime tools PyTorch
# can load dynamically, even if a wheel omits one from its dependency metadata.
roots.update(name for name in distributions if name.startswith("nvidia-") or name in {"triton", "cusparselt", "pip", "setuptools", "wheel"})
kept = set()
expanded = set()
pending = [(name, {""}) for name in roots]
while pending:
    name, extras = pending.pop()
    name = canonicalize_name(name)
    dist = distributions[name]  # Fail if any required runtime dependency is absent.
    kept.add(name)
    for extra in extras | {""}:
        if (name, extra) in expanded:
            continue
        expanded.add((name, extra))
        for value in dist.requires or []:
            requirement = Requirement(value)
            if requirement.marker is None or requirement.marker.evaluate({"extra": extra}):
                pending.append((requirement.name, set(requirement.extras)))


def files(dist):
    for file in dist.files or []:
        path = pathlib.Path(dist.locate_file(file)).absolute()
        # Wheels may include ../bin scripts; never remove anything outside the
        # packaged environment, or follow a symlink out of it.
        if path.resolve().is_relative_to(root):
            yield path.resolve().relative_to(root).as_posix()


retained = {path for name in kept for path in files(distributions[name])}
removed = set(distributions) - kept
obsolete = {path for name in removed for path in files(distributions[name])} - retained
print(json.dumps({"files": sorted(obsolete), "packages": sorted(removed)}))

#!/usr/bin/env bash
set -euo pipefail

project_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
appdir="${1:?Pass the AppDir path}"
target="$appdir/usr/share/tuxscale/resources/python-env"
source_env="$project_dir/resources/python-env"

rm -rf "$target"
rm -f "$target.tar.xz" "$target.tar.xz.sha256" "$target.tar.xz.tmp"
if [ -x "$source_env/bin/python3" ]; then
  cp -a "$source_env" "$target"
else
  bash "$project_dir/resources/python/setup-cuda-env.sh" "$target" "$appdir/usr/share/tuxscale/resources/models"
fi

bash "$project_dir/app/scripts/prune-python.sh" "$target"

"$target/bin/python3" -I -B - "$target" "$appdir/usr/share/tuxscale/resources/models" <<'PY'
import pathlib
import sys
import torch, torchvision, spandrel, numpy, cv2

assert pathlib.Path(sys.prefix).resolve() == pathlib.Path(sys.argv[1]).resolve(), sys.prefix
assert torch.version.cuda, "Bundled PyTorch must support CUDA"
print(f"Bundled Python {sys.version.split()[0]}, PyTorch {torch.__version__}, CUDA {torch.version.cuda}")
# Exercise a real bundled model after stripping, including CUDA when available.
torch.set_num_threads(1)
device = "cuda" if torch.cuda.is_available() else "cpu"
model = spandrel.ModelLoader().load_from_file(str(pathlib.Path(sys.argv[2]) / "realesr-animevideov3.pth"))
model = model.to(device).eval()
with torch.inference_mode():
    result = model(torch.zeros(1, 3, 16, 16, device=device))
assert result.shape == (1, 3, 64, 64), result.shape
print(f"Bundled model inference passed on {device}")
PY

for worker in tuxscale_upscale.py tuxscale_upscale_images.py; do
  "$target/bin/python3" -B "$appdir/usr/share/tuxscale/resources/python/$worker" --help >/dev/null
done

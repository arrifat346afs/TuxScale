#!/usr/bin/env bash
set -euo pipefail
target="${1:?Choose an installation folder first}"
[[ "$target" = /*/tuxscale-python || "$target" = /tuxscale-python ]] || exit 1
umask 077
# Only clean up a directory this attempt created. Never reuse a selected folder.
mkdir -- "$target"
trap 'rm -rf -- "$target"' EXIT
python="$target/bin/python3"
archive="$target/python.tar.gz"
echo "PROGRESS:5:Downloading Python 3.11…"
curl -fsSL --retry 3 -o "$archive" \
  'https://github.com/astral-sh/python-build-standalone/releases/download/20251209/cpython-3.11.14%2B20251209-x86_64-unknown-linux-gnu-install_only_stripped.tar.gz'
echo "PROGRESS:15:Checking and extracting Python…"
(cd "$target" && echo 'b2c6b82b870994664fab6edfc0a3d0c5a1f39af1a9808db2b2d0ffbd97d47382  python.tar.gz' | sha256sum -c -)
tar -xzf "$archive" --strip-components=1 -C "$target"
rm "$archive"
echo "PROGRESS:25:Installing PyTorch and CUDA libraries (several GB)…"
"$python" -I -m pip --isolated install --no-cache-dir torch==2.6.0 torchvision==0.21.0 \
  --index-url https://download.pytorch.org/whl/cu124
echo "PROGRESS:75:Installing image and video dependencies…"
"$python" -I -m pip --isolated install --no-cache-dir spandrel==0.4.2 numpy opencv-python-headless packaging pillow
echo "PROGRESS:95:Checking dependencies and CUDA availability…"
"$python" -I -B "$(dirname "$0")/verify.py"
touch "$target/.tuxscale-managed"
trap - EXIT

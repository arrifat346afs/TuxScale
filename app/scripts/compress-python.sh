#!/usr/bin/env bash
set -euo pipefail

appdir="${1:?Pass the AppDir path}"
resources="$appdir/usr/share/tuxscale/resources"
archive="$resources/python-env.tar.xz"
test -x "$resources/python-env/bin/python3"

# SquashFS's small compression blocks cannot compress the full CUDA runtime
# below the download budget. Embed a strongly compressed, offline runtime that
# AppRun expands once into a cache keyed by the archive's content hash.
XZ_OPT="${XZ_OPT:--T2 -9e}" tar -C "$resources" -cJf "$archive.tmp" python-env
xz -t "$archive.tmp"
mv "$archive.tmp" "$archive"
sha256sum < "$archive" | cut -d ' ' -f 1 > "$archive.sha256"

tools="$appdir/usr/libexec/tuxscale"
licenses="$appdir/usr/share/licenses/tuxscale"
mkdir -p "$tools" "$licenses" "$appdir/usr/lib"
for tool in tar xz; do
  install -m755 "$(command -v "$tool")" "$tools/$tool"
done
for entry in 'tar tar GPL-3.0-or-later' 'xz xz-utils 0BSD'; do
  read -r tool package spdx <<< "$entry"
  found=false
  for license in "/usr/share/doc/$package/copyright" "/usr/share/licenses/$tool/COPYING" "/usr/share/licenses/spdx/$spdx.txt"; do
    if [[ -f "$license" ]]; then
      install -m644 "$license" "$licenses/$tool-LICENSE"
      found=true
      break
    fi
  done
  if ! "$found"; then echo "Missing license for bundled $tool" >&2; exit 1; fi
done
if [[ -f /usr/share/common-licenses/GPL-3 ]]; then
  install -m644 /usr/share/common-licenses/GPL-3 "$licenses/GPL-3"
fi
while read -r library; do
  case "$(basename "$library")" in
    ld-linux*|libc.so.*|libm.so.*|libmvec.so.*|libpthread.so.*|libdl.so.*|librt.so.*|libresolv.so.*) continue ;;
  esac
  cp -L "$library" "$appdir/usr/lib/"
done < <(ldd "$tools/tar" "$tools/xz" | awk '/=> \// {print $3}' | sort -u)
rm -rf "$resources/python-env"

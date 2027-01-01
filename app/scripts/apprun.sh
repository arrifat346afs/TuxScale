#!/usr/bin/env sh
set -eu
HERE="$(dirname "$(readlink -f "$0")")"
# Preserve the host search path for Python and FFmpeg subprocesses.
if [ -d "$HERE/usr/lib" ]; then
  if [ "${TUXSCALE_APPIMAGE_ENV:-}" != 1 ]; then
    if [ "${LD_LIBRARY_PATH+x}" = x ]; then
      export TUXSCALE_ORIGINAL_LD_LIBRARY_PATH="$LD_LIBRARY_PATH"
    else
      unset TUXSCALE_ORIGINAL_LD_LIBRARY_PATH
    fi
  fi
  export TUXSCALE_APPIMAGE_ENV=1
  export LD_LIBRARY_PATH="$HERE/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
fi
exec "$HERE/usr/bin/tuxscale" "$@"

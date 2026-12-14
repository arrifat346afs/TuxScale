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

archive="$HERE/usr/share/tuxscale/resources/python-env.tar.xz"
if [ -f "$archive" ] && [ -z "${TUXSCALE_PYTHON_PATH:-}" ]; then
  IFS= read -r python_id < "$archive.sha256"
  case "$python_id" in
    ''|*[!0-9a-f]*) echo "Invalid bundled Python identifier" >&2; exit 1 ;;
  esac
  [ "${#python_id}" = 64 ] || exit 1
  cache_root="${XDG_CACHE_HOME:-$HOME/.cache}/tuxscale/python"
  python_cache="$cache_root/$python_id"
  if [ ! -f "$python_cache/.tuxscale-complete" ] || [ ! -x "$python_cache/bin/python3" ]; then
    echo "Preparing bundled Python for first use (no download required)..." >&2
    mkdir -p "$cache_root"
    staging="$(mktemp -d "$cache_root/.extract-XXXXXX")"
    trap 'rm -rf "$staging"' EXIT
    trap 'exit 1' HUP INT TERM
    # Bundled tools and libraries make extraction independent of host tar/xz.
    PATH="$HERE/usr/libexec/tuxscale:$PATH" \
      "$HERE/usr/libexec/tuxscale/tar" -xJf "$archive" -C "$staging"
    test -x "$staging/python-env/bin/python3"
    touch "$staging/python-env/.tuxscale-complete"
    # Rename a complete environment atomically. Concurrent launches may finish
    # extraction first; use their complete copy rather than nesting directories.
    if ! mv -T "$staging/python-env" "$python_cache" 2>/dev/null; then
      test -f "$python_cache/.tuxscale-complete" && test -x "$python_cache/bin/python3"
    fi
    rm -rf "$staging"
    trap - EXIT HUP INT TERM
  fi
  export TUXSCALE_PYTHON_PATH="$python_cache/bin/python3"
  export TUXSCALE_BUNDLED_PYTHON_PATH="$python_cache/bin/python3"
fi
exec "$HERE/usr/bin/tuxscale" "$@"

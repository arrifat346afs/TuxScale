#!/usr/bin/env bash
set -euo pipefail

project_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
appdir="${1:-$project_dir/app/dist/TuxScale.AppDir}"
profile="${TUXSCALE_BUILD_PROFILE:-release}"
if compgen -G "$appdir/usr/share/tuxscale/resources/python-env*" >/dev/null; then
  echo "Old Python bundle found. Choose a clean AppDir: $appdir" >&2
  exit 1
fi
case "$profile" in
  release) binary_dir=release ;;
  dev) binary_dir=debug ;;
  *) echo "TUXSCALE_BUILD_PROFILE must be release or dev" >&2; exit 1 ;;
esac

cargo build --locked --profile "$profile" --manifest-path "$project_dir/app/Cargo.toml"
mkdir -p "$appdir/usr/bin" "$appdir/usr/share/tuxscale/resources" \
  "$appdir/usr/share/applications" "$appdir/usr/share/metainfo" \
  "$appdir/usr/share/licenses/tuxscale" "$appdir/usr/share/icons/hicolor/512x512/apps"
install -m755 "$project_dir/app/target/$binary_dir/tuxscale" "$appdir/usr/bin/tuxscale"
if [[ "$profile" == release ]]; then
  strip --strip-unneeded "$appdir/usr/bin/tuxscale"
fi
for resource in models python linux; do
  cp -a "$project_dir/resources/$resource" "$appdir/usr/share/tuxscale/resources/"
done
install -m644 "$project_dir/resources/icon.png" \
  "$appdir/usr/share/icons/hicolor/512x512/apps/io.github.arrifat346afs.TuxScale.png"
cat > "$appdir/io.github.arrifat346afs.TuxScale.desktop" <<'DESKTOP'
[Desktop Entry]
Name=TuxScale
Comment=AI-powered image and video upscaling for Linux
Exec=tuxscale %U
Icon=io.github.arrifat346afs.TuxScale
Type=Application
Categories=AudioVideo;Graphics;Video;
StartupNotify=true
DESKTOP
install -m644 "$appdir/io.github.arrifat346afs.TuxScale.desktop" \
  "$appdir/usr/share/applications/io.github.arrifat346afs.TuxScale.desktop"
cat > "$appdir/usr/share/metainfo/io.github.arrifat346afs.TuxScale.metainfo.xml" <<'METAINFO'
<?xml version="1.0" encoding="UTF-8"?>
<component type="desktop-application">
  <id>io.github.arrifat346afs.TuxScale</id>
  <name>TuxScale</name>
  <summary>AI-powered image and video upscaling for Linux</summary>
  <metadata_license>FSFAP</metadata_license>
  <project_license>AGPL-3.0-only</project_license>
  <url type="homepage">https://github.com/arrifat346afs/TuxScale</url>
  <provides><binary>tuxscale</binary></provides>
  <categories><category>Graphics</category><category>Video</category></categories>
</component>
METAINFO
install -m644 "$project_dir/LICENSE" "$appdir/usr/share/licenses/tuxscale/LICENSE"
install -m644 "$project_dir/app/assets/icons/LICENSE" "$appdir/usr/share/licenses/tuxscale/Lucide-LICENSE"
# AppImage tooling discovers the desktop entry and icon at the AppDir root.
install -m644 "$project_dir/resources/icon.png" "$appdir/io.github.arrifat346afs.TuxScale.png"
install -m755 "$project_dir/app/scripts/apprun.sh" "$appdir/AppRun"

if [[ "${TUXSCALE_SKIP_APPIMAGE:-0}" != 1 ]] && command -v appimagetool >/dev/null 2>&1; then
  ARCH=x86_64 appimagetool --comp zstd \
    --mksquashfs-opt -b --mksquashfs-opt 1M \
    --mksquashfs-opt -Xcompression-level --mksquashfs-opt 22 \
    "$appdir" "$(dirname "$appdir")/TuxScale-x86_64.AppImage"
  bash "$project_dir/app/scripts/check-package-sizes.sh" "$(dirname "$appdir")/TuxScale-x86_64.AppImage"
else
  echo "Created AppDir at $appdir (install appimagetool to produce an AppImage)."
fi

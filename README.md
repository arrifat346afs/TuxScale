<div align="center">
  <img src="resources/icon.png" alt="TuxScale Logo" width="120" />
  <h1>TuxScale</h1>
  <p>Native Rust + GPUI image and video upscaling for Linux</p>
</div>

TuxScale uses GPUI for its desktop interface and Rust for job orchestration. NCNN/Vulkan and the existing Python/PyTorch CUDA workers perform inference. The application does not require Electron, Node.js, or JavaScript dependencies.

## Run

Install a Rust toolchain and your distribution's GPUI build dependencies (C/C++ build tools, pkg-config, fontconfig, Vulkan, and X11/Wayland development libraries). The CI workflow lists the Ubuntu packages used for native builds.

```sh
git lfs install
git clone https://github.com/arrifat346afs/TuxScale.git
cd TuxScale
git lfs pull
cargo run --manifest-path app/Cargo.toml
```

FFmpeg and FFprobe must be on `PATH` for video processing. NCNN needs a working Vulkan driver. PyTorch requires an NVIDIA CUDA environment.

## Features

- Image/video modes, single-file and folder processing.
- Native file selection, drag and drop, and saved preferences.
- Model, scale, output format, quality, tile, and backend controls.
- Adjustable interface scale (80% by default).
- Full-area image preview and an interactive before/after reveal slider.
- Embedded muted video preview with play/pause, seeking, and a synchronized before/after reveal slider for completed videos.
- Progress, cancellation, process logs (`Ctrl+L`), and opening completed outputs.
- NCNN/Vulkan inference and Python/PyTorch CUDA inference.

Video previews are muted and decoded at up to 960×540 for responsive playback; exported video retains its original audio handling and selected upscale resolution. Automatic application updates and Flatpak packaging are not implemented. See [native application details](app/README.md).

## Python and PyTorch

Python is needed only for the PyTorch backend. The Rust app launches the image or video worker under `resources/python/` and reads its progress and logs.

Packaged builds include a Python and PyTorch CUDA environment alongside the native app; users do not need to install Python. AppImage and portable AppDir builds carry it in an internal XZ archive. Launching AppRun extracts it offline on first use to `${XDG_CACHE_HOME:-~/.cache}/tuxscale/python/<archive-hash>` and reuses it on later launches. Allow roughly 6 GB of writable cache space and extra time on the first launch. Debian, RPM, and Arch packages install the environment directly. Selection checks the executable chosen in Settings, `TUXSCALE_PYTHON_PATH`, then the bundled environment. Development builds can also use the TuxScale configuration environment, `~/.venvs/tuxscale`, or `python3` on `PATH`. Choose **PyTorch (CUDA)** in Settings and use **Refresh engine status** to inspect the resolved interpreter and CUDA availability.

See [Python setup](resources/python/README.md) if an environment is not already available. Python environments are not stored in Git.

## Check and build


```sh
cargo check --locked --manifest-path app/Cargo.toml
cargo test --locked --manifest-path app/Cargo.toml
cargo fmt --manifest-path app/Cargo.toml -- --check
cargo build --locked --release --manifest-path app/Cargo.toml
```

The interactive native preview test is ignored by default because it needs a display and image fixtures.

## Linux packaging

```sh
bash app/scripts/package-linux.sh
```

This creates `app/dist/TuxScale.AppDir`. If `appimagetool` is installed, it also creates an AppImage. The AppDir contains the native executable, model files, NCNN binary, Python workers and their CUDA environment, desktop metadata, and licenses. `app/scripts/bundle-python.sh` reuses a prepared `resources/python-env` or builds one into the AppDir, retains the inference workers' dependencies, trims build headers, static libraries, tests, caches, and debug symbols, then verifies imports and both worker entry points. Unused training/face-restoration packages and the inactive OpenCV wheel are removed from the packaged copy. Every installed CUDA package and the retained packages' licenses are preserved. FFmpeg and the required graphics/system libraries must be available on the destination system.

GitHub Actions runs `bash app/scripts/package-formats.sh` to build AppImage, Debian `.deb`, Fedora `.rpm`, Arch/Pacman `.pkg.tar.xz`, and AppDir `.tar.xz` archives, plus `SHA256SUMS`. Each format has its own complete Actions artifact so you can download only the package you need. A manual **Run workflow** on `main` or a matching version tag publishes all formats on the GitHub Releases page. The release tag follows the version in `app/Cargo.toml`; rerunning the workflow for the same version replaces its packages and removes old numbered parts after successful upload. To retry a successful build without rebuilding, enter its Actions run ID in the `release_run_id` workflow input; builds from before the single-file packaging change must be rebuilt. Local packaging requires FPM 1.17.0, Ruby, RPM tools, dpkg-deb, bsdtar, xz, and squashfs-tools; the workflow installs these dependencies.

Each package is a complete download containing Python and PyTorch CUDA. AppImage embeds an XZ-compressed Python runtime inside its Zstandard filesystem; the other download formats use XZ. Extraction tools are bundled with AppImage and AppDir, so first launch needs no system Python, tar, xz, or network access. Both packaging and publishing reject any file that reaches 2,000,000,000 bytes (2 GB), below GitHub's 2 GiB limit. Packages are never split. Download the format you want and `SHA256SUMS`, then verify it. For example:

```sh
package=TuxScale-2.0.3-x86_64.AppImage
grep -F "  $package" SHA256SUMS | sha256sum -c -
```

Release binaries target x86-64 and glibc 2.39 or newer (Ubuntu 24.04+, Fedora 40+, and current Arch Linux). AppImage includes linked application libraries and a Python/PyTorch CUDA environment but requires the host graphics drivers and FFmpeg. Package-manager formats declare their runtime dependencies and include the same Python environment.

## Project structure

- `app/src/`: native UI, settings, preview, and processing orchestration.
- `app/assets/`: embedded logo and icons, with asset licenses.
- `app/vendor/`: documented compatibility patch for a GPUI dependency.
- `resources/`: model weights, NCNN executable, and Python workers.
- `scripts/`: optional backend download and Python environment setup helpers.

## Credits

TuxScale builds on [GPUI](https://gpui.rs/), [Upscayl NCNN](https://github.com/upscayl/upscayl-ncnn), and [Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN). Icons are from Lucide; their license is included with the embedded assets.

## Developer documentation

See the [developer guide](docs/DEVELOPMENT.md) for the Rust/GPUI component structure, state and events, responsive layout, video comparison, processing backends, and packaging.

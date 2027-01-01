//! Installed resources, model discovery, Python selection and readiness checks.
use super::process::host_command;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Stdio,
};

pub(super) fn installed_root() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|executable| {
            executable
                .parent()?
                .parent()
                .map(|prefix| prefix.join("share/tuxscale"))
        })
        .filter(|path| path.join("resources").is_dir())
}

pub(crate) fn project_root() -> PathBuf {
    installed_root().unwrap_or_else(|| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap_or(Path::new("."))
            .to_path_buf()
    })
}

pub(super) fn models_dir() -> PathBuf {
    project_root().join("resources/models")
}

pub(crate) fn models_for(backend: &str) -> Vec<String> {
    let extension = if backend == "PyTorch" { "pth" } else { "param" };
    let mut models = fs::read_dir(models_dir())
        .ok()
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some(extension))
        .filter_map(|path| {
            path.file_stem()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .collect::<Vec<_>>();
    models.sort();
    models
}

pub(crate) fn runtime_summary(custom_python: Option<&Path>) -> String {
    let ncnn = project_root()
        .join("resources/linux/bin/upscayl-bin")
        .is_file();
    let ffmpeg = host_command("ffmpeg")
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let ffprobe = check_media_tool("ffprobe").is_ok();
    let Ok(python) = python_command(custom_python) else {
        return "Python unavailable. Choose an environment in Settings.".into();
    };
    let pytorch = host_command(python)
        .arg("-I")
        .args(["-c", "import torch; print('PyTorch ' + torch.__version__ + (' · CUDA ready · ' + torch.cuda.get_device_name(0) if torch.cuda.is_available() else ' · CUDA unavailable'))"])
        .output().ok().filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_owned()).unwrap_or_else(|| "PyTorch not detected".into());
    format!(
        "NCNN: {} · FFmpeg: {} · FFprobe: {} · Models: {}\nPython: {}\n{}",
        if ncnn { "found" } else { "missing" },
        if ffmpeg { "found" } else { "missing" },
        if ffprobe {
            "found"
        } else {
            "missing or unavailable"
        },
        if models_dir().is_dir() {
            "found"
        } else {
            "missing"
        },
        python.display(),
        pytorch
    )
}

pub(super) fn check_media_tool(program: &str) -> Result<(), String> {
    let output = host_command(program).arg("-version").output().map_err(|error| {
        format!("Could not start {program}: {error}. Install FFmpeg and FFprobe and ensure they are on PATH.")
    })?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{program} exited with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

pub(crate) fn environment_python(folder: &Path) -> Option<PathBuf> {
    // Preserve the virtual environment path even when Python is a symlink.
    ["bin/python3", "bin/python"]
        .into_iter()
        .map(|name| folder.join(name))
        .find(|path| python_command(Some(path)).is_ok())
}

pub(crate) fn python_command(path: Option<&Path>) -> Result<&Path, &'static str> {
    use std::os::unix::fs::PermissionsExt;
    path.filter(|p| {
        p.is_absolute()
            && p.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    })
    .ok_or("Choose a working Python environment folder.")
}

pub(super) fn choose_backend(preference: &str) -> &'static str {
    if preference == "PyTorch" {
        "pytorch"
    } else {
        "ncnn"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn finds_only_executable_python_inside_the_selected_environment() {
        let root = std::env::temp_dir().join(format!("tuxscale env {}", std::process::id()));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("bin")).unwrap();
        let python3 = root.join("bin/python3");
        let python = root.join("bin/python");
        fs::write(&python3, "").unwrap();
        assert_eq!(environment_python(&root), None);
        symlink(std::env::current_exe().unwrap(), &python).unwrap();
        assert_eq!(environment_python(&root).as_ref(), Some(&python));
        fs::remove_file(&python3).unwrap();
        symlink(&python, &python3).unwrap();
        assert_eq!(environment_python(&root), Some(python3));
        fs::remove_dir_all(root).unwrap();
    }
}

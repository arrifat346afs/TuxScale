use super::{
    JobEvent, JobRequest, RunError,
    events::progress,
    host_command,
    process::run_command,
    runtime::{project_root, python_command},
};
use async_channel::Sender;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};

pub(crate) fn managed_folder(python: &Path) -> Option<&Path> {
    let folder = python.parent()?.parent()?;
    (folder.is_absolute()
        && folder.ends_with("tuxscale-python")
        && python == folder.join("bin/python3")
        && !folder.is_symlink()
        && folder.join(".tuxscale-managed").is_file())
    .then_some(folder)
}

pub(super) fn install_pytorch(
    request: &JobRequest,
    events: &Sender<JobEvent>,
    cancel: &Arc<AtomicBool>,
) -> Result<PathBuf, RunError> {
    let scripts = project_root().join("resources/python");
    if let Some(path) = &request.custom_python_path {
        progress(
            events,
            0.5,
            "Checking Python, worker imports and CUDA availability…",
        );
        let result = host_command(python_command(Some(path))?)
            .args(["-I", "-B"])
            .arg(scripts.join("verify.py"))
            .output()
            .map_err(|e| format!("Could not run Python: {e}"))?;
        let stdout = String::from_utf8_lossy(&result.stdout);
        if !result.status.success()
            || !stdout
                .lines()
                .any(|line| line.starts_with("TuxScale ready:"))
        {
            let stderr = String::from_utf8_lossy(&result.stderr);
            return Err(format!(
                "Verification failed: {}",
                stderr
                    .lines()
                    .last()
                    .unwrap_or("select a Python interpreter with the required packages.")
            )
            .into());
        }
        for line in stdout.lines() {
            super::events::log(events, line.to_owned());
        }
        return Ok(path.clone());
    }
    let target = &request.input;
    if !target.is_absolute()
        || !target.ends_with("tuxscale-python")
        || target.exists()
        || target.is_symlink()
    {
        return Err("Choose another location. Setup needs a new tuxscale-python folder.".into());
    }
    let mut command = host_command("bash");
    command.arg(scripts.join("setup-cuda-env.sh")).arg(target);
    run_command(command, events, cancel)?;
    let python = target.join("bin/python3");
    python_command(Some(&python))?;
    Ok(python)
}

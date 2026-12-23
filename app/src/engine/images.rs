//! Image job iteration and backend dispatch.
use super::{JobEvent, JobRequest, RunError};
use super::{
    events::{files, log},
    media::{media_files, safe_output},
    ncnn::run_ncnn_image,
    pytorch::run_pytorch_image,
    runtime::choose_backend,
};
use async_channel::Sender;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub(super) fn run_images(
    request: &JobRequest,
    events: &Sender<JobEvent>,
    cancel: &Arc<AtomicBool>,
) -> Result<PathBuf, RunError> {
    let inputs = media_files(&request.input, true)?;
    if inputs.is_empty() {
        return Err("No supported image files were found.".into());
    }
    let mut last_output = PathBuf::new();
    for (index, input) in inputs.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err(RunError::Cancelled);
        }
        let output = safe_output(
            input,
            request.output.as_deref(),
            &request.format,
            "_upscaled",
        )?;
        log(
            events,
            format!(
                "Upscaling image {} of {}: {}",
                index + 1,
                inputs.len(),
                input.display()
            ),
        );
        if index == 0 {
            files(events, &output, 0, inputs.len());
        }
        if choose_backend(&request.backend) == "pytorch" {
            run_pytorch_image(input, &output, request, events, cancel)?;
        } else {
            run_ncnn_image(input, &output, request, events, cancel)?;
        }
        if !output.is_file() {
            return Err(format!("No output was created at {}", output.display()).into());
        }
        files(events, &output, index + 1, inputs.len());
        last_output = output;
    }
    Ok(last_output)
}

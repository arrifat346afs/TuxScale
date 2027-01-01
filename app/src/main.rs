mod assets;
mod engine;
mod layout;
mod preferences;
mod preview;
mod ui;
mod video_decode;
mod video_preview;

use async_channel::{Receiver, Sender};
use engine::{JobEvent, JobRequest};
use gpui::{
    App, AppContext, Application, Bounds, Context, PathPromptOptions, Window, WindowBounds,
    WindowOptions, px, size,
};
use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
    thread,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Video,
    Image,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Upscale,
    Settings,
}

#[derive(Default)]
struct PythonSetup {
    path: Option<PathBuf>,
    modules: Vec<PathBuf>,
    existing: bool,
    error: Option<String>,
    removing: bool,
}

struct TuxScale {
    ui: ui::UiState,
    interface_scale: u16,
    mode: Mode,
    page: Page,
    batch: bool,
    backend: String,
    model: String,
    scale: u8,
    format: String,
    tta: bool,
    tile_size: u32,
    low_vram: bool,
    pytorch_encoder: String,
    pytorch_skip_duplicates: bool,
    image_quality: u8,
    custom_python_path: Option<PathBuf>,
    python_modules: Vec<PathBuf>,
    setup: Option<PythonSetup>,
    batch_size: u16,
    input: Option<PathBuf>,
    output: Option<PathBuf>,
    files: Option<(usize, usize)>,
    result_folder: Option<PathBuf>,
    failed: bool,
    installer: bool,
    progress: Option<f32>,
    stage: String,
    logs: Vec<String>,
    completed_output: Option<PathBuf>,
    running: bool,
    cancellation: Option<Arc<AtomicBool>>,
}

impl Default for TuxScale {
    fn default() -> Self {
        Self::from_preferences(preferences::load())
    }
}

impl TuxScale {
    fn from_preferences(mut saved: preferences::Preferences) -> Self {
        let valid_formats: &[&str] = if saved.mode == "image" {
            &["png", "jpg", "webp"]
        } else {
            &[
                "mp4", "mkv", "webm", "avi", "mov", "mp3", "wav", "aac", "flac",
            ]
        };
        if !valid_formats.contains(&saved.format.as_str()) {
            saved.format = valid_formats[0].into();
        }
        let available_models = engine::models_for(&saved.backend);
        let model = if available_models.iter().any(|model| model == &saved.model) {
            saved.model
        } else {
            available_models
                .first()
                .cloned()
                .unwrap_or_else(|| "upscayl-standard-4x".into())
        };
        let python = saved.custom_python_path.filter(|p| {
            engine::python_command(Some(p)).is_ok()
                && !saved.python_modules.is_empty()
                && saved.python_modules.iter().all(|m| m.is_file())
        });
        Self {
            ui: ui::UiState::default(),
            interface_scale: saved.interface_scale.clamp(60, 125),
            mode: if saved.mode == "image" {
                Mode::Image
            } else {
                Mode::Video
            },
            page: Page::Upscale,
            batch: saved.batch,
            scale: saved.scale.clamp(1, 4),
            backend: saved.backend,
            model,
            format: saved.format,
            tta: saved.tta,
            tile_size: saved.tile_size,
            low_vram: saved.low_vram,
            pytorch_encoder: saved.pytorch_encoder,
            pytorch_skip_duplicates: saved.pytorch_skip_duplicates,
            image_quality: saved.image_quality,
            setup: python.is_none().then(PythonSetup::default),
            custom_python_path: python,
            python_modules: saved.python_modules,
            batch_size: saved.batch_size.max(1),
            input: None,
            output: saved.output,
            files: None,
            result_folder: None,
            failed: false,
            installer: false,
            progress: None,
            stage: "Ready to upscale".into(),
            logs: vec!["TuxScale is ready.".into()],
            completed_output: None,
            running: false,
            cancellation: None,
        }
    }
}

impl TuxScale {
    fn reset_result(&mut self) {
        self.completed_output = None;
        self.files = None;
        self.result_folder = None;
        self.failed = false;
        self.installer = false;
        self.progress = None;
        self.stage = "Ready to upscale".into();
    }

    fn set_backend(&mut self, backend: &str) {
        self.backend = backend.into();
        let models = engine::models_for(backend);
        if !models.iter().any(|model| model == &self.model) {
            if let Some(model) = models.first() {
                self.model = model.clone();
            }
        }
        self.persist();
    }

    fn persist(&self) {
        if let Err(err) = self.save_settings() {
            eprintln!("Could not save settings: {err}");
        }
    }
    fn save_settings(&self) -> std::io::Result<()> {
        preferences::save(&preferences::Preferences {
            interface_scale: self.interface_scale,
            mode: if self.mode == Mode::Image {
                "image"
            } else {
                "video"
            }
            .into(),
            batch: self.batch,
            backend: self.backend.clone(),
            model: self.model.clone(),
            scale: self.scale,
            format: self.format.clone(),
            output: self.output.clone(),
            tta: self.tta,
            tile_size: self.tile_size,
            low_vram: self.low_vram,
            pytorch_encoder: self.pytorch_encoder.clone(),
            pytorch_skip_duplicates: self.pytorch_skip_duplicates,
            image_quality: self.image_quality,
            custom_python_path: self.custom_python_path.clone(),
            python_modules: self.python_modules.clone(),
            batch_size: self.batch_size,
        })
    }
    fn pick_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: !self.batch,
            directories: self.batch,
            multiple: false,
            prompt: Some(if self.batch {
                "Select media folder".into()
            } else {
                "Select source media".into()
            }),
        });
        cx.spawn_in(window, async move |view, cx| match receiver.await {
            Ok(Ok(Some(paths))) => {
                view.update(cx, |this, cx| {
                    this.input = paths.into_iter().next();
                    this.ui.preview_open = true;
                    this.reset_result();
                    cx.notify();
                })
                .ok();
            }
            Ok(Err(error)) => {
                view.update(cx, |this, cx| {
                    this.logs
                        .push(format!("Could not open file picker: {error}"));
                    this.stage = "File picker unavailable".into();
                    this.failed = true;
                    this.ui.show_logs = true;
                    cx.notify();
                })
                .ok();
            }
            Err(error) => {
                view.update(cx, |this, cx| {
                    this.logs
                        .push(format!("File picker request ended: {error}"));
                    this.stage = "File picker unavailable".into();
                    this.failed = true;
                    this.ui.show_logs = true;
                    cx.notify();
                })
                .ok();
            }
            Ok(Ok(None)) => {}
        })
        .detach();
    }

    fn pick_output(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose output folder".into()),
        });
        cx.spawn_in(window, async move |view, cx| {
            if let Ok(Ok(Some(paths))) = receiver.await {
                view.update(cx, |this, cx| {
                    this.output = paths.into_iter().next();
                    this.persist();
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn start_job(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        let Some(input) = self.input.clone() else {
            self.logs
                .push("Select an input file or folder first.".into());
            self.stage = "Input required".into();
            cx.notify();
            return;
        };
        self.launch_task(self.job_request(input), window, cx);
    }

    fn job_request(&self, input: PathBuf) -> JobRequest {
        JobRequest {
            mode: if self.mode == Mode::Image {
                "image"
            } else {
                "video"
            }
            .into(),
            input,
            output: self.output.clone(),
            backend: self.backend.clone(),
            model: self.model.clone(),
            scale: self.scale,
            format: self.format.clone(),
            tta: self.tta,
            tile_size: self.tile_size,
            low_vram: self.low_vram,
            pytorch_encoder: self.pytorch_encoder.clone(),
            pytorch_skip_duplicates: self.pytorch_skip_duplicates,
            image_quality: self.image_quality,
            custom_python_path: self.custom_python_path.clone(),
            batch_size: self.batch_size,
        }
    }

    fn start_installer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(setup) = &mut self.setup else { return };
        let Some(path) = setup.path.clone() else {
            return;
        };
        setup.error = None;
        setup.modules.clear();
        let existing = setup.existing;
        let mut request = self.job_request(path.clone());
        request.mode = "installer".into();
        request.custom_python_path = existing.then_some(path);
        self.launch_task(request, window, cx);
    }

    fn launch_task(&mut self, request: JobRequest, window: &mut Window, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        let installer = request.mode == "installer";
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancellation = Some(cancel.clone());
        self.running = true;
        self.ui.preview_open = !installer;
        self.reset_result();
        self.installer = installer;
        self.stage = if installer {
            "Starting PyTorch installer"
        } else {
            "Starting"
        }
        .into();
        self.logs.push(format!("— {} —", self.stage));
        let (sender, receiver): (Sender<JobEvent>, Receiver<JobEvent>) = async_channel::unbounded();
        thread::spawn(move || engine::run(request, sender, cancel));
        cx.spawn_in(window, async move |view, cx| {
            while let Ok(event) = receiver.recv().await {
                view.update(cx, |this, cx| {
                    this.apply_event(event);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        cx.notify();
    }
    fn set_progress(&mut self, fraction: f32) {
        let (done, total) = self.files.unwrap_or((0, 1));
        self.progress = Some(((done as f32 + fraction.clamp(0., 1.)) / total as f32).min(1.));
    }

    fn apply_event(&mut self, event: JobEvent) {
        let finished = matches!(
            &event,
            JobEvent::Done(_) | JobEvent::Failed(_) | JobEvent::Cancelled
        );

        match event {
            JobEvent::Files {
                completed,
                total,
                folder,
            } => {
                self.result_folder = Some(folder);
                self.files = Some((completed, total));
                self.progress = Some(completed as f32 / total as f32);
                self.stage = "Upscaling".into();
            }
            JobEvent::Log(message) => {
                if self.installer
                    && let Some(setup) = &mut self.setup
                    && let Some(files) = message.strip_prefix("TuxScale ready:")
                {
                    setup.modules = serde_json::from_str(files).unwrap_or_default();
                    return;
                }
                // NCNN reports each image as a bare percentage. Video batches report per frame.
                if self.mode == Mode::Image
                    && !self.installer
                    && self.backend != "PyTorch"
                    && let Some(percent) = message
                        .trim()
                        .strip_suffix('%')
                        .and_then(|s| s.parse::<f32>().ok())
                    && (0.0..=100.).contains(&percent)
                {
                    self.set_progress(percent / 100.);
                }
                self.logs.push(message);
                self.ui.trim_logs(&mut self.logs);
            }
            JobEvent::Progress { fraction, stage } => {
                self.set_progress(fraction);
                self.stage = stage;
            }
            JobEvent::Done(path) => {
                self.progress = Some(1.);
                if self.installer {
                    let modules = self
                        .setup
                        .as_mut()
                        .map(|s| std::mem::take(&mut s.modules))
                        .unwrap_or_default();
                    if modules.is_empty() || !modules.iter().all(|p| p.is_absolute() && p.is_file())
                    {
                        return self.apply_event(JobEvent::Failed(
                            "Could not verify Python dependencies.".into(),
                        ));
                    }
                    let old = self.custom_python_path.replace(path.clone());
                    let previous_modules = std::mem::replace(&mut self.python_modules, modules);
                    if let Err(err) = self.save_settings() {
                        self.custom_python_path = old;
                        self.python_modules = previous_modules;
                        self.setup = Some(PythonSetup {
                            path: Some(path),
                            existing: true,
                            error: Some(format!("Could not save settings: {err}")),
                            ..Default::default()
                        });
                    } else {
                        self.setup = None;
                        self.ui.status = "Python environment verified".into();
                    }
                    self.reset_result();
                } else {
                    self.stage = "Upscale complete".into();
                    self.completed_output = Some(path.clone());
                    self.logs.push(format!("Saved output: {}", path.display()));
                }
            }
            JobEvent::Failed(message) => {
                if self.installer
                    && let Some(setup) = &mut self.setup
                {
                    let detail = self
                        .logs
                        .last()
                        .filter(|_| message.starts_with("Worker exited"))
                        .cloned();
                    setup.error = Some(detail.unwrap_or_else(|| message.clone()));
                }
                self.failed = true;
                self.stage = "Failed".into();
                self.logs.push(format!("Error: {message}"));
            }
            JobEvent::Cancelled => {
                self.progress = None;
                self.stage = "Cancelled".into();
                self.logs.push("Upscaling cancelled.".into());
            }
        }
        if finished {
            self.running = false;
            self.cancellation = None;
        }
    }
}

fn main() {
    Application::new()
        .with_assets(assets::Assets)
        .run(|cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(900.), px(670.)), cx);
            cx.open_window(
                WindowOptions {
                    window_min_size: Some(size(px(480.), px(360.))),
                    titlebar: Some(gpui::TitlebarOptions {
                        title: Some("TuxScale".into()),
                        ..Default::default()
                    }),
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |window, cx| {
                    window.set_window_title("TuxScale");
                    window.set_app_id("io.github.arrifat346afs.TuxScale");
                    cx.new(|_| TuxScale::default())
                },
            )
            .expect("failed to open TuxScale window");
            cx.activate(true);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verified_environment_survives_restart() {
        use std::{fs, os::unix::fs::PermissionsExt};
        // Run with isolated settings so the test never writes user preferences.
        if let Some(root) = std::env::var_os("TUXSCALE_TEST_SETUP_ROOT") {
            let root = PathBuf::from(root);
            assert_eq!(
                std::env::var_os("XDG_CONFIG_HOME").as_deref(),
                Some(root.as_os_str())
            );
            let python = root.join("python");
            let module = root.join("torch.py");
            fs::write(&module, "").unwrap();
            fs::write(
                &python,
                "#!/bin/sh\nprintf 'TuxScale ready:[\"%s/torch.py\"]\\n' \"$XDG_CONFIG_HOME\"\n",
            )
            .unwrap();
            fs::set_permissions(&python, fs::Permissions::from_mode(0o755)).unwrap();
            let mut app = TuxScale::default();
            assert!(app.setup.is_some());
            app.installer = true;
            let mut request = app.job_request(python.clone());
            request.mode = "installer".into();
            request.custom_python_path = Some(python.clone());
            let (tx, rx) = async_channel::unbounded();
            engine::run(request, tx, Arc::new(AtomicBool::new(false)));
            while let Ok(event) = rx.recv_blocking() {
                app.apply_event(event);
            }
            assert!(app.setup.is_none(), "{:?}", app.logs);
            fs::write(&python, "#!/bin/sh\nexit 1\n").unwrap();
            let reopened = TuxScale::default();
            assert!(reopened.setup.is_none());
            assert_eq!(reopened.custom_python_path, Some(python));
            fs::remove_file(module).unwrap();
            assert!(TuxScale::default().setup.is_some());
            return;
        }
        let root = std::env::temp_dir().join(format!("tuxscale setup {}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "tests::verified_environment_survives_restart"])
            .env("XDG_CONFIG_HOME", &root)
            .env("TUXSCALE_TEST_SETUP_ROOT", &root)
            .status()
            .unwrap();
        fs::remove_dir_all(root).unwrap();
        assert!(status.success());
    }

    #[test]
    fn setup_requires_explicit_verification_and_a_live_executable() {
        let mut saved = preferences::Preferences::default();
        let mut app = TuxScale::from_preferences(saved.clone());
        assert!(app.setup.as_ref().unwrap().path.is_none());
        app.installer = true;
        app.apply_event(JobEvent::Failed("missing torch".into()));
        assert_eq!(app.setup.unwrap().error.as_deref(), Some("missing torch"));
        saved.custom_python_path = Some(std::env::current_exe().unwrap());
        assert!(TuxScale::from_preferences(saved.clone()).setup.is_some());
        saved.python_modules = vec![std::env::current_exe().unwrap()];
        assert!(TuxScale::from_preferences(saved.clone()).setup.is_none());
        saved
            .python_modules
            .push("/missing/torch/__init__.py".into());
        assert!(TuxScale::from_preferences(saved.clone()).setup.is_some());
        saved.python_modules.pop();
        saved.custom_python_path = Some("/missing/tuxscale/python3".into());
        assert!(TuxScale::from_preferences(saved).setup.is_some());
        assert!(engine::python_command(None).is_err());
        assert!(engine::python_command(Some("python3".as_ref())).is_err());
    }

    #[test]
    #[ignore = "requires Vulkan and bundled NCNN weights"]
    fn ncnn_batch_results() {
        let root = std::env::temp_dir().join(format!("tuxscale-batch-test-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        for name in ["first.png", "second.png"] {
            image::RgbImage::new(32, 32).save(root.join(name)).unwrap();
        }
        let mut app = TuxScale {
            mode: Mode::Image,
            backend: "NCNN".into(),
            model: "upscayl-lite-4x".into(),
            format: "png".into(),
            output: None,
            scale: 2,
            tta: false,
            tile_size: 0,
            batch: true,
            running: true,
            ..TuxScale::default()
        };
        let (tx, rx) = async_channel::unbounded();
        engine::run(
            app.job_request(root.clone()),
            tx,
            Arc::new(AtomicBool::new(false)),
        );
        let mut counts = Vec::new();
        while let Ok(event) = rx.recv_blocking() {
            if let JobEvent::Files { completed, .. } = &event {
                counts.push(*completed);
            }
            app.apply_event(event);
        }
        assert_eq!(counts, [0, 1, 2], "{:?}", app.logs);
        assert_eq!(app.files, Some((2, 2)));
        assert_eq!(app.result_folder, Some(root.join("upscaled")));
        assert_eq!(
            image::image_dimensions(app.completed_output.unwrap()).unwrap(),
            (64, 64)
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}

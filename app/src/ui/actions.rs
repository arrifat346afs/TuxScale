use super::*;

fn action(
    label: &'static str,
    symbol: Option<&'static str>,
    primary: bool,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    Button {
        label,
        primary,
        disabled: false,
        element: div()
            .id(label)
            .max_h(px(40.))
            .map(|d| {
                if let Some(name) = symbol {
                    d.w(logical(36.))
                        .max_w(px(40.))
                        .child(icon(name, 18.))
                        .tooltip(tip(label.into()))
                } else {
                    d.px_3().child(label)
                }
            })
            .on_click(click),
    }
}

impl UiState {
    fn following_logs(&self) -> bool {
        self.log_scroll.max_offset().height + self.log_scroll.offset().y <= px(2.)
    }
    pub(crate) fn trim_logs(&mut self, logs: &mut Vec<String>) {
        if logs.len() > 500 {
            // Keep the visible history stable while the live buffer rolls over.
            if self.show_logs && !self.following_logs() && self.reading.is_none() {
                self.reading = Some(logs.clone());
            }
            logs.drain(..100);
        }
    }
}

impl TuxScale {
    fn status(&self) -> String {
        let mut status = if self.ui.layout.compact && self.completed_output.is_some() {
            "Complete".into()
        } else {
            self.stage.clone()
        };
        if self.batch
            && let Some((done, total)) = self.files
        {
            status = format!("{done}/{total} files · {}", self.stage);
        }
        if self.running
            && let Some(value) = self.progress
        {
            status = format!("{:.0}% · {status}", value * 100.);
        }
        status
    }

    fn open_output(&mut self, path: &std::path::Path, folder: bool, cx: &mut Context<Self>) {
        let exists = if folder {
            path.is_dir()
        } else {
            path.is_file()
        };
        if exists {
            cx.open_with_system(path);
        } else {
            self.logs
                .push(format!("Output no longer exists: {}", path.display()));
            self.ui.show_logs = true;
            if !self.running {
                self.stage = "Output missing".into();
                self.failed = true;
                self.completed_output = None;
                if folder {
                    self.result_folder = None;
                }
            }
            cx.notify();
        }
    }

    pub(super) fn footer(&mut self, height: f32, cx: &Context<Self>) -> impl IntoElement {
        let success = self.completed_output.is_some()
            || (self.installer && self.progress == Some(1.) && !self.running && !self.failed);
        let color = if self.failed {
            0xff9999
        } else if success {
            0x74dba5
        } else if self.running {
            PRIMARY
        } else {
            MUTED
        };
        let folder = self
            .result_folder
            .clone()
            .or_else(|| self.completed_output.as_ref()?.parent().map(PathBuf::from));
        let status = self.status();
        let zoom = self.interface_scale as f32 / 100.;
        let bar = (64. * zoom).clamp(48., 64.);
        let max_height = (height - bar - 110. * zoom).max(92.);
        let drawer = self
            .ui
            .drawer_height
            .unwrap_or(180. * zoom)
            .clamp(92., max_height);
        div()
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .when(self.ui.show_logs, |d| {
                let scroll = &self.ui.log_scroll;
                if self.ui.following_logs() {
                    self.ui.reading = None;
                    scroll.scroll_to_bottom();
                }
                d.child(
                    div()
                        .w_full()
                        .overflow_hidden()
                        .bg(rgb(CARD))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .id("resize-logs")
                                .h(px(6.))
                                .flex_shrink_0()
                                .cursor(CursorStyle::ResizeUpDown)
                                .bg(rgb(BORDER))
                                .hover(|s| s.bg(rgb(PRIMARY)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, e: &MouseDownEvent, _, _| {
                                        this.ui.resizing =
                                            Some((drawer + f32::from(e.position.y), max_height))
                                    }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_shrink_0()
                                .items_center()
                                .px_3()
                                .py_1()
                                .gap_2()
                                .child(div().flex_1().child("Logs"))
                                .child(action(
                                    "Copy",
                                    None,
                                    false,
                                    cx.listener(|this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            this.logs.join("\n"),
                                        ))
                                    }),
                                ))
                                .child(action(
                                    "Clear",
                                    None,
                                    false,
                                    cx.listener(|this, _, _, cx| {
                                        this.logs.clear();
                                        this.ui.reading = None;
                                        cx.notify();
                                    }),
                                ))
                                .child(action(
                                    "Close",
                                    None,
                                    false,
                                    cx.listener(|this, _, _, cx| {
                                        this.ui.show_logs = false;
                                        cx.notify();
                                    }),
                                )),
                        )
                        .child(
                            div()
                                .id("process-logs")
                                .flex_1()
                                .min_h_0()
                                .overflow_scroll()
                                .track_scroll(scroll)
                                .px_3()
                                .pb_2()
                                .text_xs()
                                .font_family("monospace")
                                .children(
                                    self.ui
                                        .reading
                                        .as_ref()
                                        .unwrap_or(&self.logs)
                                        .iter()
                                        .map(|line| div().child(line.clone())),
                                ),
                        )
                        .with_animation(
                            "drawer",
                            Animation::new(std::time::Duration::from_millis(130)),
                            move |d, t| d.h(px(drawer * t)),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .when(self.ui.layout.compact, |d| d.text_xs().gap_1())
                    .h(px(bar))
                    .border_t_1()
                    .border_color(rgb(BORDER))
                    .child(
                        div()
                            .size(logical(9.))
                            .rounded_full()
                            .flex_shrink_0()
                            .bg(rgb(color)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .id("status")
                                    .text_ellipsis()
                                    .overflow_hidden()
                                    .text_color(rgb(color))
                                    .tooltip(tip(status.clone()))
                                    .child(status),
                            )
                            .when(self.running, |d| {
                                d.when_some(self.progress, |d, value| {
                                    d.child(
                                        div().w_full().h(px(3.)).bg(rgb(BORDER)).child(
                                            div().h_full().w(relative(value)).bg(rgb(PRIMARY)),
                                        ),
                                    )
                                })
                            }),
                    )
                    .child(action(
                        if self.failed {
                            "Error details · Logs (Ctrl+L)"
                        } else {
                            "Logs (Ctrl+L)"
                        },
                        Some("terminal"),
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.ui.show_logs = !this.ui.show_logs;
                            cx.notify();
                        }),
                    ))
                    .when(self.batch || self.completed_output.is_some(), |d| {
                        d.when_some(folder, |d, path| {
                            d.child(action(
                                "Open output folder",
                                Some("folder"),
                                false,
                                cx.listener(move |this, _, _, cx| {
                                    this.open_output(&path, true, cx)
                                }),
                            ))
                        })
                    })
                    .when(self.running, |d| {
                        d.child(action(
                            "Cancel",
                            None,
                            false,
                            cx.listener(|this, _, _, cx| {
                                if let Some(cancel) = &this.cancellation {
                                    cancel.store(true, std::sync::atomic::Ordering::SeqCst);
                                    this.stage = "Cancelling…".into();
                                    cx.notify();
                                }
                            }),
                        ))
                    })
                    .when(self.failed, |d| {
                        d.child(action(
                            "Retry",
                            None,
                            true,
                            cx.listener(|this, _, w, cx| {
                                if this.installer {
                                    this.start_installer(w, cx)
                                } else {
                                    this.start_job(w, cx)
                                }
                            }),
                        ))
                    })
                    .when_some(self.completed_output.clone(), |d, path| {
                        d.child(action(
                            "Open result",
                            None,
                            true,
                            cx.listener(move |this, _, _, cx| this.open_output(&path, false, cx)),
                        ))
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn job_states_and_batch_progress() {
        let mut app = TuxScale::default();
        assert_eq!(app.status(), "Ready to upscale");
        app.batch = true;
        app.running = true;
        let files = |completed| JobEvent::Files {
            completed,
            total: 4,
            folder: "out".into(),
        };
        app.apply_event(files(1));
        app.apply_event(JobEvent::Progress {
            fraction: 0.5,
            stage: "Processing".into(),
        });
        assert_eq!(app.status(), "38% · 1/4 files · Processing");
        assert_eq!(
            app.result_folder.as_deref(),
            Some(std::path::Path::new("out"))
        );
        app.apply_event(JobEvent::Log("diagnostic".into()));
        app.apply_event(JobEvent::Failed("worker stopped".into()));
        assert!(app.failed && !app.running);
        assert_eq!(app.status(), "1/4 files · Failed");
        app.reset_result();
        assert!(
            app.logs
                .ends_with(&["diagnostic".into(), "Error: worker stopped".into()])
        );
        app.running = true;
        app.apply_event(files(4));
        app.apply_event(JobEvent::Done("out/image.png".into()));
        assert_eq!(app.status(), "4/4 files · Upscale complete");
        assert!(!app.running && !app.failed && app.completed_output.is_some());
        app.reset_result();
        app.batch = false;
        app.running = true;
        app.apply_event(JobEvent::Cancelled);
        assert_eq!(app.status(), "Cancelled");
        assert!(!app.running && app.completed_output.is_none());
    }
}

use super::*;

impl TuxScale {
    fn pick_python(&mut self, existing: bool, window: &mut Window, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(
                if existing {
                    "Select Python environment folder"
                } else {
                    "Choose installation folder"
                }
                .into(),
            ),
        });
        cx.spawn_in(window, async move |view, cx| {
            let result = picker.await;
            let _ = view.update(cx, |this, cx| {
                let Some(setup) = &mut this.setup else { return };
                if this.running {
                    return;
                }
                match result {
                    Ok(Ok(Some(paths))) => {
                        let Some(folder) = paths.into_iter().next() else { return };
                        setup.existing = existing;
                        setup.path = if existing {
                            engine::environment_python(&folder)
                        } else {
                            Some(folder.join("tuxscale-python"))
                        };
                        setup.error = setup.path.is_none().then(|| {
                            "Python wasn’t found. Choose the environment folder containing bin/python3 or bin/python.".into()
                        });
                    }
                    Ok(Ok(None)) => return,
                    Ok(Err(e)) => setup.error = Some(format!("Could not open picker: {e}")),
                    Err(e) => setup.error = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn remove_python(&mut self) -> Result<(), String> {
        let folder = self
            .custom_python_path
            .as_deref()
            .and_then(engine::managed_folder)
            .ok_or("Cannot identify a TuxScale-managed environment.")?;
        let result = engine::host_command("gio")
            .arg("trash")
            .arg(folder)
            .output()
            .map_err(|e| format!("Could not start gio: {e}"))?;
        if !result.status.success() {
            return Err(String::from_utf8_lossy(&result.stderr).into_owned());
        }
        self.custom_python_path = None;
        self.python_modules.clear();
        self.persist();
        self.setup = Some(PythonSetup::default());
        Ok(())
    }

    fn setup_choice(
        &self,
        setup: &PythonSetup,
        existing: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let (symbol, title, detail) = if existing {
            (
                "terminal",
                "Use an existing environment",
                "Choose a trusted environment folder. TuxScale will find Python inside it.",
            )
        } else {
            (
                "folder-open",
                "Create a new environment",
                "Choose where to install Python, PyTorch and CUDA libraries. Requires internet and several GB of free space.",
            )
        };
        let selected = setup.path.is_some() && setup.existing == existing;
        div()
            .id(title)
            .flex()
            .items_center()
            .gap_3()
            .p_4()
            .rounded_lg()
            .border_1()
            .border_color(rgb(if selected { PRIMARY } else { BORDER }))
            .bg(rgb(if selected { SECONDARY } else { BG }))
            .focusable()
            .tab_index(0)
            .cursor_pointer()
            .hover(|s| s.bg(rgb(SECONDARY)).border_color(rgb(PRIMARY)))
            .focus(|s| s.border_color(rgb(TEXT)))
            .on_click(cx.listener(move |this, _, w, cx| this.pick_python(existing, w, cx)))
            .child(
                svg()
                    .path(symbol)
                    .size(logical(22.))
                    .flex_shrink_0()
                    .text_color(rgb(PRIMARY)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(caption(detail)),
            )
            .when(selected, |d| d.child(icon("check", 18.)))
            .when(!selected, |d| {
                d.child(div().text_xl().text_color(rgb(MUTED)).child("›"))
            })
    }

    pub(super) fn setup_dialog(&self, setup: &PythonSetup, cx: &Context<Self>) -> Stateful<Div> {
        let required = self.custom_python_path.is_none();
        let title = if setup.removing {
            "Remove Python environment?"
        } else if self.running {
            if setup.existing {
                "Verifying Python"
            } else {
                "Setting up Python"
            }
        } else if required {
            "Welcome to TuxScale"
        } else {
            "Change Python environment"
        };
        let folder = self
            .custom_python_path
            .as_deref()
            .filter(|_| setup.removing)
            .and_then(engine::managed_folder);
        let action = if setup.removing {
            "Move to Trash"
        } else if setup.error.is_some() && setup.path.is_some() {
            "Retry"
        } else if setup.existing {
            "Verify and continue"
        } else {
            "Start setup"
        };
        let disabled = if setup.removing {
            folder.is_none()
        } else {
            setup.path.is_none()
        };
        let card = div()
            .w_full()
            .max_w(logical(540.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap_5()
            .p_6()
            .rounded_xl()
            .bg(rgb(CARD))
            .border_1()
            .border_color(rgb(BORDER))
            .shadow_lg()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        img(Arc::new(Image::from_bytes(
                            ImageFormat::Png,
                            include_bytes!("../../assets/logo.png").to_vec(),
                        )))
                        .size(logical(46.))
                        .flex_shrink_0()
                        .object_fit(ObjectFit::Contain),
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
                                    .text_xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .when(!setup.removing && !self.running, |d| {
                                d.child(caption("Choose how to set up Python to continue."))
                            }),
                    ),
            )
            .when(setup.removing, |card| {
                card.child(
                    "The entire folder will move to Trash. You’ll need to set up Python again.",
                )
                .when_some(folder, |d, path| {
                    d.child(caption(path.display().to_string()))
                })
            })
            .when(!setup.removing && !self.running, |card| {
                card.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(self.setup_choice(setup, false, cx))
                        .child(self.setup_choice(setup, true, cx)),
                )
                .when_some(setup.path.as_ref(), |card, path| {
                    let label = if setup.existing {
                        "Detected Python executable"
                    } else {
                        "Installation folder"
                    };
                    card.child(
                        div().flex().flex_col().gap_1().child(caption(label)).child(
                            div()
                                .id("setup-path")
                                .text_ellipsis()
                                .overflow_hidden()
                                .tooltip(tip(path.display().to_string()))
                                .child(path.display().to_string()),
                        ),
                    )
                })
            })
            .when(self.running, |card| {
                let value = self.progress.unwrap_or_default();
                card.child(format!("{:.0}% · {}", value * 100., self.stage))
                    .child(
                        div()
                            .h_2()
                            .flex_shrink_0()
                            .bg(rgb(BORDER))
                            .rounded_md()
                            .overflow_hidden()
                            .child(div().h_full().w(relative(value)).bg(rgb(PRIMARY))),
                    )
                    .when_some(self.logs.last(), |d, line| d.child(caption(line.clone())))
            })
            .when_some(setup.error.clone(), |card, error| {
                card.child(div().text_color(rgb(0xffaba4)).child(error))
            })
            .when(!self.running, |card| {
                card.child(
                    div()
                        .flex()
                        .gap_3()
                        .pt_4()
                        .border_t_1()
                        .border_color(rgb(BORDER))
                        .child(div().flex_1().child(button(
                            if required { "Exit" } else { "Cancel" },
                            false,
                            false,
                            cx.listener(move |this, _, _, cx| {
                                if required {
                                    cx.quit();
                                } else {
                                    this.setup = None;
                                    if this.installer {
                                        this.reset_result();
                                    }
                                    cx.notify();
                                }
                            }),
                        )))
                        .child(div().flex_1().child(button(
                            action,
                            true,
                            disabled,
                            cx.listener(|this, _, w, cx| {
                                if this.setup.as_ref().is_some_and(|s| s.removing) {
                                    if let Err(e) = this.remove_python()
                                        && let Some(setup) = &mut this.setup
                                    {
                                        setup.error = Some(e);
                                    }
                                    cx.notify();
                                } else {
                                    this.start_installer(w, cx);
                                }
                            }),
                        ))),
                )
            });
        div()
            .id("python-setup")
            .track_focus(self.ui.focus.as_ref().unwrap())
            .on_key_down(|event, window, _| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev();
                    } else {
                        window.focus_next();
                    }
                }
            })
            .size_full()
            .p_4()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .items_center()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family("Geist")
            .text_sm()
            .child(div().flex_1())
            .child(card)
            .child(div().flex_1())
    }
}

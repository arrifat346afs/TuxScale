//! Sidebar upscale panel composed from shared controls.
use super::*;

impl TuxScale {
    pub(super) fn upscale_controls(&self, cx: &Context<Self>) -> AnyElement {
        let image = self.mode == Mode::Image;
        let model_options = engine::models_for(&self.backend)
            .into_iter()
            .map(|m| {
                let mut label = m.replace('-', " ").to_uppercase();
                if m.to_lowercase().contains("ultrasharpv2") || m.to_lowercase().contains("dat") {
                    label.push_str(" (Image only - slow)");
                }
                (m, label)
            })
            .collect();
        // Both workers resize the native model output to the requested target scale.
        div()
            .w_full()
            .min_w_0()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                section("INPUT", "")
                    .child(button(
                        if self.batch {
                            "Select Folder"
                        } else if image {
                            "Select Image"
                        } else {
                            "Select Video"
                        },
                        false,
                        self.running,
                        cx.listener(|this, _, w, cx| this.pick_input(w, cx)),
                    ))
                    .when_some(self.input.as_ref(), |d, path| {
                        d.child(filename("selected-input", path))
                    })
                    .child(toggle(
                        "Batch processing",
                        self.batch,
                        self.running,
                        cx.listener(|this, _, _, cx| {
                            this.batch = !this.batch;
                            this.input = None;
                            this.reset_result();
                            this.persist();
                            cx.notify();
                        }),
                    )),
            )
            .child(
                section("UPSCALE SETTINGS", self.backend.clone())
                    .child(self.dropdown(
                        "model",
                        Field::Model,
                        self.model.clone(),
                        model_options,
                        cx,
                    ))
                    .child(caption("Output scale"))
                    .child(div().flex().gap_1().children((1..=4).map(|scale| {
                        div().flex_1().child(button(
                            ["1×", "2×", "3×", "4×"][scale as usize - 1],
                            self.scale == scale,
                            self.running,
                            cx.listener(move |this, _, _, cx| {
                                this.scale = scale;
                                this.persist();
                                cx.notify();
                            }),
                        ))
                    })))
                    .when(self.backend != "PyTorch", |d| {
                        d.child(toggle(
                            "TTA mode",
                            self.tta,
                            self.running,
                            cx.listener(|this, _, _, cx| {
                                this.tta = !this.tta;
                                this.persist();
                                cx.notify();
                            }),
                        ))
                    }),
            )
            .child(
                section("OUTPUT", "")
                    .child(button(
                        "Set Output Folder",
                        false,
                        self.running,
                        cx.listener(|this, _, w, cx| this.pick_output(w, cx)),
                    ))
                    .child(if let Some(path) = &self.output {
                        filename("output-name", path)
                    } else {
                        caption("upscaled/").into_any_element()
                    }),
            )
            .into_any_element()
    }
}

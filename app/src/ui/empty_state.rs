use super::*;

impl TuxScale {
    pub(super) fn empty_state(&self, cx: &Context<Self>) -> AnyElement {
        let (symbol, label) = if self.batch {
            ("folder-open", "Drop a folder here")
        } else if self.mode == Mode::Image {
            ("image", "Drop an image here")
        } else {
            ("video", "Drop a video here")
        };
        div()
            .id("import")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .cursor_pointer()
            .hover(|s| s.bg(rgb(CARD)))
            .on_click(cx.listener(|this, _, w, cx| {
                if !this.running {
                    this.pick_input(w, cx)
                }
            }))
            .child(icon(symbol, 36.))
            .child(label)
            .child(caption("Choose a file to start"))
            .child(
                div()
                    .id("browse-input")
                    .mt_2()
                    .px_4()
                    .py_2()
                    .rounded_md()
                    .bg(rgb(SECONDARY))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .text_color(rgb(TEXT))
                    .focusable()
                    .tab_index(0)
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(BORDER)))
                    .on_click(cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        if !this.running {
                            this.pick_input(window, cx);
                        }
                    }))
                    .child("Browse files…"),
            )
            .into_any_element()
    }
}

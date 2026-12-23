//! Shared GPUI controls. Callers supply state and event callbacks.
use super::*;

// Use the same rem basis for fixed dimensions and spacing, so interface zoom
// changes menus, icons, sliders, and text together without changing display DPI.
pub(super) fn logical(value: f32) -> Rems {
    rems(value / 16.)
}

pub(super) fn icon(name: &'static str, size: f32) -> impl IntoElement {
    svg()
        .path(name)
        .size(logical(size))
        .text_color(rgb(MUTED))
        .flex_shrink_0()
}
pub(super) fn caption(text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .min_w_0()
        .overflow_hidden()
        .text_xs()
        .text_color(rgb(MUTED))
        .child(text.into())
}
pub(super) fn section(title: &'static str, meta: impl Into<SharedString>) -> Stateful<Div> {
    let meta = meta.into();
    div()
        .id(title)
        .w_full()
        .min_w_0()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap_4()
        .p_4()
        .rounded_md()
        .border_1()
        .border_color(rgba(0x8590a01c))
        .bg(rgba(0x1c232d30))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(MUTED))
                        .child(title),
                )
                .when(!meta.is_empty(), |d| d.child(caption(meta).opacity(0.55))),
        )
}
pub(super) fn panel() -> Div {
    div()
        .w_full()
        .min_w_0()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap_2()
        .pb_3()
        .border_b_1()
        .border_color(rgb(BORDER))
}

#[derive(IntoElement)]
pub(super) struct Button {
    pub label: &'static str,
    pub primary: bool,
    pub disabled: bool,
    pub element: Stateful<Div>,
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use std::time::Instant;
        let state = window.use_keyed_state((self.label, 0usize), cx, |_, _| {
            (0_f32, 0_f32, Instant::now())
        });
        let (from, to, start) = *state.read(cx);
        let t = (start.elapsed().as_secs_f32() / 0.1).min(1.);
        let light = from + (to - from) * t;
        if from != to && t < 1. {
            window.request_animation_frame();
        }
        let feedback = move |target: f32, cx: &mut App| {
            state.update(cx, |state, cx| {
                *state = (light, target, Instant::now());
                cx.notify();
            })
        };
        let hover = feedback.clone();
        let press = feedback.clone();
        let release = feedback.clone();
        let base: Hsla = rgb(if self.primary { PRIMARY } else { SECONDARY }).into();
        self.element
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .h(logical(40.))
            .rounded_md()
            .bg(base.blend(opaque_grey(if light < 0. { 0. } else { 1. }, light.abs())))
            .text_color(rgb(if self.primary { BG } else { TEXT }))
            .when(self.disabled, |d| d.opacity(0.45))
            .when(!self.disabled, |d| {
                d.focusable()
                    .tab_index(0)
                    .border_1()
                    .border_color(transparent_black())
                    .focus(|s| s.border_color(rgb(TEXT)))
                    .cursor_pointer()
                    .on_hover(move |over, _, cx| hover(if *over { 0.09 } else { 0. }, cx))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| press(-0.14, cx))
                    .on_mouse_up(MouseButton::Left, move |_, _, cx| release(0.09, cx))
                    .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                        if to < 0. {
                            feedback(0., cx)
                        }
                    })
            })
    }
}

pub(super) fn button(
    label: &'static str,
    primary: bool,
    disabled: bool,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let symbol = match label {
        "Select Video" => Some("file-video"),
        "Select Image" => Some("file-image"),
        "Select Folder" => Some("folder-open"),
        "Set Output Folder" => Some("folder"),
        _ => None,
    };
    Button {
        label,
        primary,
        disabled,
        element: div()
            .id(label)
            .w_full()
            .min_w_0()
            .text_sm()
            .gap_2()
            .when(!disabled, |d| d.on_click(click))
            .when_some(symbol, |d, name| d.child(icon(name, 16.)))
            .child(label),
    }
}
pub(super) fn tab(
    label: &'static str,
    active: bool,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(label)
        .px_3()
        .hover(|s| s.bg(rgb(BORDER)))
        .py_1()
        .rounded_md()
        .text_sm()
        .focusable()
        .tab_index(0)
        .border_1()
        .border_color(transparent_black())
        .focus(|s| s.border_color(rgb(PRIMARY)))
        .active(|s| s.opacity(0.75))
        .cursor_pointer()
        .bg(rgb(if active { SECONDARY } else { CARD }))
        .text_color(rgb(if active { TEXT } else { MUTED }))
        .on_click(click)
        .flex()
        .items_center()
        .gap_2()
        .when_some(
            match label {
                "Videos" => Some("film"),
                "Images" => Some("image"),
                _ => None,
            },
            |d, name| d.child(icon(name, 14.)),
        )
        .child(label)
}
pub(super) fn toggle(
    label: &'static str,
    enabled: bool,
    disabled: bool,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(label)
        .flex()
        .gap_2()
        .items_center()
        .text_sm()
        .focusable()
        .tab_index(0)
        .border_1()
        .border_color(transparent_black())
        .focus(|s| s.border_color(rgb(PRIMARY)))
        .active(|s| s.opacity(0.75))
        .cursor_pointer()
        .opacity(if disabled { 0.45 } else { 1. })
        .on_click(move |e, w, c| {
            if !disabled {
                click(e, w, c);
            }
        })
        .child(
            div()
                .w(logical(32.))
                .h(logical(18.))
                .p(logical(2.))
                .rounded_full()
                .bg(rgb(if enabled { PRIMARY } else { BORDER }))
                .flex()
                .when(enabled, |d| d.justify_end())
                .child(div().size(logical(14.)).rounded_full().bg(rgb(TEXT))),
        )
        .child(label)
}
pub(super) fn options(values: &[(&str, &str)]) -> Vec<(String, String)> {
    values
        .iter()
        .map(|(v, l)| (v.to_string(), l.to_string()))
        .collect()
}

struct Tip(String);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(logical(360.))
            .bg(rgb(POPOVER))
            .border_1()
            .border_color(rgb(BORDER))
            .rounded_md()
            .p_2()
            .text_color(rgb(TEXT))
            .text_xs()
            .child(self.0.clone())
    }
}
pub(super) fn tip(text: String) -> impl Fn(&mut Window, &mut App) -> AnyView {
    move |_, cx| cx.new(|_| Tip(text.clone())).into()
}
pub(super) fn filename(id: &'static str, path: &std::path::Path) -> AnyElement {
    div()
        .id(id)
        .min_w_0()
        .overflow_hidden()
        .text_ellipsis()
        .text_xs()
        .text_color(rgb(MUTED))
        .tooltip(tip(path.display().to_string()))
        .child(
            path.file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned(),
        )
        .into_any_element()
}

use std::time::Duration;

use gpui::{prelude::*, *};
use gpui_component::{Icon, IconName, button::ButtonVariants};

use crate::{
    editor_dialog,
    label::single_line,
    model::ForceView,
    view::{
        CONTROL_LINE, ControlState, DESTRUCTIVE, INK, LINE, MUTED, PAPER, button, control_icon,
        control_label, field, field_label, outlined_button, primary_button, surface_gradient,
    },
};

impl ForceView {
    pub(crate) fn smart_entry_sheet(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let state = &self.smart_entry;
        let loading = state.loading;
        let has_drafts = !state.drafts.is_empty();
        let selected_count = state.drafts.iter().filter(|draft| draft.selected).count();
        let can_save = selected_count > 0 && !loading;
        let config_ready = state.config.is_ready();
        let settings_link = outlined_button("smart-open-settings")
            .debug_selector(|| "smart-open-settings".into())
            .h(px(30.))
            .px(px(10.))
            .child(control_label("去设置", INK))
            .on_click(cx.listener(|this, _, window, cx| {
                this.navigate(crate::model::Page::Settings, window, cx);
                // AI configuration is the final section in both layouts.
                this.panel_scroll[2].scroll_to_bottom();
                this.smart_entry
                    .endpoint_input
                    .update(cx, |input, cx| input.focus(window, cx));
            }));

        let close = button("close-smart-entry")
            .debug_selector(|| "close-smart-entry".into())
            .custom(crate::view::quiet_variant(cx))
            .size(px(28.))
            .icon(control_icon(IconName::Close, MUTED))
            .tooltip("关闭")
            .on_click(cx.listener(|this, _, window, cx| this.close_smart_entry(window, cx)));

        let prompt_height = px(120.);
        let parse_label = if loading {
            "正在解析…"
        } else if has_drafts {
            "重新解析"
        } else {
            "解析"
        };

        let drafts: Vec<_> = state
            .drafts
            .iter()
            .enumerate()
            .map(|(index, draft)| {
                let inner_width = (editor_dialog::content_width(window) - 26.).max(200.);
                self.smart_draft_row(index, draft, inner_width, cx)
                    .with_animation(
                        ElementId::NamedInteger(
                            "smart-entry-reveal".into(),
                            state.generation.wrapping_mul(32).wrapping_add(index as u64),
                        ),
                        Animation::new(Duration::from_millis(240)).with_easing(ease_out_quint()),
                        |row, delta| row.opacity(delta),
                    )
            })
            .collect();

        let fields = editor_dialog::fields("smart-entry-fields", &state.scroll)
            .child(
                div()
                    .debug_selector(|| "smart-entry-privacy".into())
                    .w_full()
                    .min_w_0()
                    .flex_shrink_0()
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(rgb(MUTED))
                    .whitespace_normal()
                    .child("点击「解析」才会向你的 AI 服务发送输入、当前时间和活动名称，不发送历史记录。"),
            )
            .when(!config_ready, |body| {
                body.child(
                    div()
                        .debug_selector(|| "smart-entry-config-hint".into())
                        .w_full()
                        .min_w_0()
                        .flex_shrink_0()
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(rgb(MUTED))
                        .whitespace_normal()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child("请先设置接口、模型和 API Key。")
                        .when(state.prompt.read(cx).value().is_empty(), |row| row.child(settings_link)),
                )
            })
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(field_label("要录入的内容"))
                    .child(
                        div()
                            .debug_selector(|| "smart-entry-prompt".into())
                            .w_full()
                            .min_w_0()
                            .h(prompt_height)
                            .child(Styled::h(
                                field(&state.prompt).h(prompt_height),
                                prompt_height,
                            )),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_end()
                    .child(
                        outlined_button("smart-entry-parse")
                            .debug_selector(|| "smart-entry-parse".into())
                            .h(px(36.))
                            .px(px(14.))
                            .unavailable(loading)
                            .child(control_label(parse_label, if loading { MUTED } else { INK }))
                            .on_click(cx.listener(|this, _, _, cx| this.parse_smart_entry(cx))),
                    ),
            )
            .when(has_drafts, |body| {
                body.child(
                    div()
                        .flex_shrink_0()
                        .pt(px(2.))
                        .child(field_label("解析结果")),
                )
                .children(drafts)
            })
            .when(!has_drafts, |body| {
                body.child(
                    div()
                        .debug_selector(|| "smart-entry-empty".into())
                        .w_full()
                        .min_w_0()
                        .flex_shrink_0()
                        .py(px(8.))
                        .text_size(px(13.))
                        .line_height(px(19.))
                        .text_color(rgb(MUTED))
                        .whitespace_normal()
                        .child("解析结果会显示在这里，勾选后写入。"),
                )
            });

        let footer = editor_dialog::footer("smart-entry-actions")
            .child(
                button("cancel-smart-entry")
                    .debug_selector(|| "cancel-smart-entry".into())
                    .custom(crate::view::quiet_variant(cx))
                    .h(px(36.))
                    .px(px(12.))
                    .child(control_label("取消", MUTED))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.close_smart_entry(window, cx)),
                    ),
            )
            .child(
                primary_button("smart-entry-save")
                    .debug_selector(|| "smart-entry-save".into())
                    .h(px(36.))
                    .px(px(16.))
                    .unavailable(!can_save)
                    .when(!can_save, |button| {
                        button.bg(rgb(crate::control_style::DISABLED_START_BACKGROUND))
                    })
                    .child(control_label(
                        format!("写入 {selected_count} 项"),
                        if can_save { PAPER } else { MUTED },
                    ))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.save_smart_drafts(window, cx);
                    })),
            );

        let heading = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .size(px(28.))
                    .flex_shrink_0()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgba(0xffffffcc))
                    .bg(surface_gradient(0xe9ecf2, 0xd9dee8, 180.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(control_icon(Icon::new(IconName::Bot).size(px(15.)), INK)),
            )
            .child(editor_dialog::heading("智能录入", close).flex_1());

        let panel = editor_dialog::panel("smart-entry-sheet", window)
            .track_focus(&state.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key.as_str() == "escape" {
                    cx.stop_propagation();
                    this.close_smart_entry(window, cx);
                }
            }))
            .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, window, cx| {
                this.close_smart_entry(window, cx);
            }))
            .when(loading, |body| {
                body.child(smart_entry_sheen(state.generation))
            })
            .child(heading)
            .child(fields)
            .when_some(state.notice.as_ref(), |body, notice| {
                body.child(
                    div()
                        .debug_selector(|| "smart-entry-notice".into())
                        .w_full()
                        .min_w_0()
                        .flex_shrink_0()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(rgb(MUTED))
                        .whitespace_normal()
                        .child(notice.clone()),
                )
            })
            .when_some(state.error.as_ref(), |body, error| {
                body.child(
                    div()
                        .debug_selector(|| "smart-entry-error".into())
                        .w_full()
                        .min_w_0()
                        .flex_shrink_0()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(rgb(DESTRUCTIVE))
                        .whitespace_normal()
                        .child(error.clone()),
                )
            })
            .child(footer);

        if loading {
            let aura = div()
                .debug_selector(|| "smart-entry-aura".into())
                .absolute()
                .inset(px(-10.))
                .rounded(px(26.))
                .shadow(vec![BoxShadow {
                    color: rgba(0x8798b366).into(),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(46.),
                    spread_radius: px(0.),
                }])
                .with_animation(
                    ElementId::NamedInteger("smart-entry-aura-anim".into(), state.generation),
                    Animation::new(Duration::from_millis(900)).with_easing(ease_out_quint()),
                    |aura, delta| aura.opacity(delta),
                );
            editor_dialog::overlay(
                "smart-entry-overlay",
                window,
                div()
                    .relative()
                    .flex()
                    .justify_center()
                    .child(aura)
                    .child(panel),
            )
        } else {
            editor_dialog::overlay("smart-entry-overlay", window, panel)
        }
    }

    fn smart_draft_row(
        &self,
        index: usize,
        draft: &crate::smart_entry::SmartDraft,
        inner_width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let selected = draft.selected;
        div()
            .debug_selector(move || format!("smart-entry-draft-{index}"))
            .w_full()
            .min_w_0()
            .flex_shrink_0()
            .child(
                button(("smart-entry-toggle", index as u64))
                    .debug_selector(move || format!("smart-entry-toggle-{index}"))
                    .custom(crate::view::quiet_variant(cx))
                    .w_full()
                    .min_w_0()
                    .min_h(px(56.))
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(rgb(if selected { CONTROL_LINE } else { LINE }))
                    .bg(if selected {
                        surface_gradient(0xe9e9ee, 0xdedee5, 180.)
                    } else {
                        surface_gradient(0xffffff, 0xfafafc, 180.)
                    })
                    .child(
                        div()
                            .w(px(inner_width))
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                div()
                                    .size(px(18.))
                                    .flex_shrink_0()
                                    .rounded(px(5.))
                                    .border_1()
                                    .border_color(rgb(if selected { INK } else { MUTED }))
                                    .bg(rgb(if selected { INK } else { PAPER }))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(selected, |checkbox| {
                                        checkbox.child(control_icon(
                                            Icon::new(IconName::Check).size(px(12.)),
                                            PAPER,
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .h(px(22.))
                                    .px(px(8.))
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(rgb(LINE))
                                    .bg(surface_gradient(0xf7f7f9, 0xededf0, 180.))
                                    .flex()
                                    .items_center()
                                    .text_size(px(12.))
                                    .text_color(rgb(MUTED))
                                    .child(draft.kind.label()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        single_line(draft.title.clone(), 14.)
                                            .debug_selector(move || {
                                                format!("smart-entry-title-{index}")
                                            })
                                            .text_color(rgb(INK))
                                            .when(selected, |title| {
                                                title.font_weight(FontWeight::MEDIUM)
                                            }),
                                    )
                                    .child(
                                        single_line(draft.summary(), 12.)
                                            .debug_selector(move || {
                                                format!("smart-entry-summary-{index}")
                                            })
                                            .text_color(rgb(MUTED)),
                                    ),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_smart_draft(index, cx);
                    })),
            )
    }
}

/// A single soft light streak that sweeps across the sheet header while a
/// request is in flight. One-shot on purpose: it reads as activity feedback
/// without turning the dialog into a perpetual loading animation.
fn smart_entry_sheen(generation: u64) -> impl IntoElement {
    let streak_color = 0x8998ae;
    let fade = rgba(streak_color << 8);
    let light = rgba((streak_color << 8) | 0xb8);
    div()
        .debug_selector(|| "smart-entry-sheen".into())
        .absolute()
        .top(px(-1.))
        .left(px(0.))
        .right(px(0.))
        .h(px(2.))
        .rounded(px(18.))
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .top(px(0.))
                .h(px(2.))
                .w(px(180.))
                .flex()
                .child(div().w(px(90.)).h_full().bg(linear_gradient(
                    90.,
                    linear_color_stop(fade, 0.),
                    linear_color_stop(light, 1.),
                )))
                .child(div().w(px(90.)).h_full().bg(linear_gradient(
                    90.,
                    linear_color_stop(light, 0.),
                    linear_color_stop(fade, 1.),
                )))
                .with_animation(
                    ElementId::NamedInteger("smart-entry-sheen-anim".into(), generation),
                    Animation::new(Duration::from_millis(1400)).with_easing(ease_in_out),
                    |streak, delta| streak.left(relative(delta * 1.2 - 0.2)),
                ),
        )
}

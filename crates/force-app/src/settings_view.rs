use force_core::{TagClass, TagKind};
use gpui::{prelude::*, *};
use gpui_component::{
    Disableable, Icon, IconName, Sizable, button::ButtonVariants, input::InputState,
    scroll::ScrollableElement, switch::Switch, tooltip::Tooltip,
};

use crate::{
    label::single_line,
    model::ForceView,
    view::{
        ControlState, DESTRUCTIVE, INK, LINE, MUTED, PAPER, SURFACE, button, control_icon,
        control_label, field, field_label, outlined_button, primary_button, section_heading,
        surface_gradient,
    },
};

impl ForceView {
    pub(crate) fn settings_links(&self, cx: &mut Context<Self>) -> Div {
        enum Destination {
            Top,
            Section(ScrollAnchor),
            Bottom,
        }
        div().flex().items_center().gap(px(4.)).children(
            [
                ("jump-timing", "计时", Destination::Top),
                (
                    "jump-tags",
                    "活动",
                    Destination::Section(self.settings_tags_anchor.clone()),
                ),
                (
                    "jump-shortcuts",
                    "快捷键",
                    Destination::Section(self.shortcuts_anchor.clone()),
                ),
                ("jump-ai", "AI 录入", Destination::Bottom),
            ]
            .into_iter()
            .map(|(id, label, destination)| {
                button(id)
                    .debug_selector(move || id.into())
                    .custom(crate::view::quiet_variant(cx))
                    .h(px(30.))
                    .px(px(8.))
                    .child(control_label(label, MUTED))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        window.focus(&this.focus_handle);
                        match &destination {
                            Destination::Top => this.panel_scroll[2].set_offset(Point::default()),
                            Destination::Bottom => this.panel_scroll[2].scroll_to_bottom(),
                            Destination::Section(anchor) => {
                                anchor.scroll_to(window, cx);
                                window.on_next_frame(|window, _| window.refresh());
                            }
                        }
                        cx.notify();
                    }))
            }),
        )
    }

    pub(crate) fn settings_panel(&self, wide: bool, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "settings-column".into())
            .w_full()
            .flex()
            .flex_col()
            .gap(px(24.))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_start()
                    .gap(px(32.))
                    .when(!wide, |body| body.flex_col())
                    .child(
                        div()
                            .debug_selector(|| "settings-general".into())
                            .flex()
                            .flex_col()
                            .gap(px(24.))
                            .when(wide, |column| column.w(px(280.)).flex_shrink_0())
                            .when(!wide, |column| column.w_full())
                            .child(self.settings_timing(cx))
                            .when(wide, |column| {
                                column.child(self.settings_about(cx)).child(
                                    settings_shortcuts()
                                        .id("settings-shortcuts-section")
                                        .anchor_scroll(Some(self.shortcuts_anchor.clone())),
                                )
                            }),
                    )
                    .child(
                        div()
                            .debug_selector(|| "settings-labels".into())
                            .min_w_0()
                            .when(wide, |column| column.flex_1())
                            .when(!wide, |column| column.w_full())
                            .flex()
                            .flex_col()
                            .gap(px(24.))
                            .child(self.settings_classifications(cx))
                            .child(
                                self.settings_tags(cx)
                                    .id("settings-tags-section")
                                    .anchor_scroll(Some(self.settings_tags_anchor.clone())),
                            ),
                    ),
            )
            .when(!wide, |body| {
                body.child(self.settings_about(cx)).child(
                    settings_shortcuts()
                        .id("settings-shortcuts-section")
                        .anchor_scroll(Some(self.shortcuts_anchor.clone())),
                )
            })
            .child(self.settings_ai(wide, cx))
    }

    fn settings_ai(&self, wide: bool, cx: &mut Context<Self>) -> Div {
        let dirty = self.smart_entry.config_is_dirty(cx);
        let endpoint = ai_field(
            "接口地址",
            "ai-endpoint-input",
            &self.smart_entry.endpoint_input,
        );
        let model = ai_field("模型", "ai-model-input", &self.smart_entry.model_input);
        let api_key = ai_field("API Key", "ai-key-input", &self.smart_entry.api_key_input);
        let inputs = if wide {
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .items_start()
                        .gap(px(12.))
                        .child(endpoint.flex_1().min_w_0())
                        .child(model.w(px(200.)).flex_shrink_0()),
                )
                .child(api_key)
        } else {
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(endpoint)
                .child(model)
                .child(api_key)
        };
        let mut content = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(14.))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .text_size(px(13.))
                    .line_height(px(19.))
                    .text_color(rgb(MUTED))
                    .whitespace_normal()
                    .flex()
                    .flex_col()
                    .gap(px(0.))
                    .child(
                        div().child("使用兼容 OpenAI 的接口。API Key 只保存在本机。"),
                    )
                    .child(
                        div().child("仅在点「解析」时发送输入、当前时间和活动名称，不发送历史记录或路径。"),
                    ),
            )
            .child(inputs)
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(rgb(MUTED))
                    .whitespace_normal()
                    .child(
                        "接口地址可填 base URL 或完整 /chat/completions；除本机网关外必须使用 HTTPS。",
                    ),
            );
        if let Some(error) = self.smart_entry.config_error.as_ref() {
            content = content.child(
                div()
                    .debug_selector(|| "ai-config-error".into())
                    .w_full()
                    .min_w_0()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .text_color(rgb(DESTRUCTIVE))
                    .whitespace_normal()
                    .child(error.clone()),
            );
        }
        content = content.child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(12.))
                .when(dirty, |row| {
                    row.child(
                        div()
                            .debug_selector(|| "ai-config-dirty".into())
                            .flex_shrink_0()
                            .text_size(px(13.))
                            .text_color(rgb(MUTED))
                            .child("有未保存更改"),
                    )
                })
                .child(
                    primary_button("save-ai-config")
                        .debug_selector(|| "save-ai-config".into())
                        .h(px(40.))
                        .px(px(16.))
                        .child(control_label("保存", PAPER))
                        .on_click(cx.listener(|this, _, _, cx| this.save_smart_config(cx))),
                ),
        );
        settings_section("AI 录入", content).debug_selector(|| "settings-ai".into())
    }

    fn settings_timing(&self, cx: &mut Context<Self>) -> Div {
        settings_section(
            "计时",
            div()
                .debug_selector(|| "settings-timing".into())
                .flex()
                .flex_col()
                .child(
                    settings_row()
                        .border_b_1()
                        .border_color(rgb(LINE))
                        .child(setting_label("薄荷钟始终置顶"))
                        .child(
                            button("pin-strip")
                                .debug_selector(|| "settings-pin".into())
                                .custom(crate::view::quiet_variant(cx))
                                .h(px(40.))
                                .px(px(8.))
                                .unavailable(!cfg!(any(target_os = "macos", target_os = "windows")))
                                .tooltip(
                                    if !cfg!(any(target_os = "macos", target_os = "windows")) {
                                        "置顶由窗口管理器控制"
                                    } else if self.pinned {
                                        "薄荷钟置顶已开启"
                                    } else {
                                        "薄荷钟置顶已关闭"
                                    },
                                )
                                .child(
                                    Switch::new("pin-indicator")
                                        .small()
                                        .checked(self.pinned)
                                        .disabled(!cfg!(any(
                                            target_os = "macos",
                                            target_os = "windows"
                                        )))
                                        // Switch stops mouse-down propagation, so its
                                        // native surface and the outer keyboard button
                                        // each activate once through their own path.
                                        .on_click(cx.listener(|this, _: &bool, _, cx| {
                                            this.toggle_strip_pin(cx);
                                        })),
                                )
                                .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                                    if event.click_count() == 1 {
                                        this.toggle_strip_pin(cx);
                                    }
                                })),
                        ),
                )
                .child(
                    settings_row()
                        .border_b_1()
                        .border_color(rgb(LINE))
                        .child(setting_label("倒计时结束时响铃"))
                        .child(
                            button("completion-sound")
                                .debug_selector(|| "settings-sound".into())
                                .custom(crate::view::quiet_variant(cx))
                                .h(px(40.))
                                .px(px(8.))
                                .unavailable(!cfg!(any(target_os = "macos", target_os = "windows")))
                                .tooltip(
                                    if !cfg!(any(target_os = "macos", target_os = "windows")) {
                                        "此平台暂不支持提示音"
                                    } else if self.sound_enabled {
                                        "到时提示音已开启"
                                    } else {
                                        "到时提示音已关闭"
                                    },
                                )
                                .child(
                                    Switch::new("sound-indicator")
                                        .small()
                                        .checked(self.sound_enabled)
                                        .disabled(!cfg!(any(
                                            target_os = "macos",
                                            target_os = "windows"
                                        )))
                                        .on_click(cx.listener(|this, enabled: &bool, _, cx| {
                                            this.set_sound_enabled(*enabled, cx);
                                        })),
                                )
                                .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                                    if event.click_count() == 1 {
                                        this.set_sound_enabled(!this.sound_enabled, cx);
                                    }
                                })),
                        ),
                )
                .child(
                    settings_row()
                        .child(setting_label("每日专注目标"))
                        .child(
                            div()
                                .debug_selector(|| "goal-input".into())
                                .w(px(88.))
                                .flex_shrink_0()
                                .child(gpui::Styled::h(field(&self.goal_input), px(40.))),
                        )
                        .child(
                            div()
                                .text_size(px(14.))
                                .text_color(rgb(MUTED))
                                .child("分钟"),
                        ),
                )
                .when(self.goal_has_unsaved_changes(cx), |body| {
                    body.child(
                        div()
                            .debug_selector(|| "goal-actions".into())
                            .w_full()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .px(px(12.))
                            .pb(px(8.))
                            .child(
                                outlined_button("save-goal")
                                    .debug_selector(|| "save-goal".into())
                                    .h(px(40.))
                                    .w(px(72.))
                                    .px(px(12.))
                                    .child(control_label(
                                        "保存",
                                        if self.can_save_goal(cx) { INK } else { MUTED },
                                    ))
                                    .unavailable(!self.can_save_goal(cx))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.save_goal(cx);
                                        this.goal_input
                                            .update(cx, |input, cx| input.focus(window, cx));
                                    })),
                            )
                            .child(
                                button("reset-goal")
                                    .debug_selector(|| "reset-goal".into())
                                    .custom(crate::view::quiet_variant(cx))
                                    .h(px(40.))
                                    .w(px(56.))
                                    .px(px(8.))
                                    .child(control_label("撤销", MUTED))
                                    .tooltip(format!("撤销未保存的修改，恢复为 {} 分钟", self.goal))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.reset_goal_draft(window, cx)
                                    })),
                            ),
                    )
                })
                .when(self.goal_draft(cx).is_none(), |body| {
                    body.child(
                        div()
                            .debug_selector(|| "goal-error".into())
                            .px(px(12.))
                            .pb(px(8.))
                            .text_right()
                            .text_size(px(14.))
                            .text_color(rgb(DESTRUCTIVE))
                            .child("请输入 1–1440 之间的整数分钟数。"),
                    )
                }),
        )
    }

    fn settings_tags(&self, cx: &mut Context<Self>) -> Div {
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .min_h(px(32.))
                    .px(px(2.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(section_heading("活动"))
                    .when(
                        !self.tag_form_open || self.editing_tag.is_some(),
                        |header| {
                            header.child(
                                button("new-tag")
                                    .debug_selector(|| "new-tag".into())
                                    .custom(crate::view::quiet_variant(cx))
                                    .h(px(32.))
                                    .px(px(8.))
                                    .icon(control_icon(
                                        Icon::new(IconName::Plus).size(px(14.)),
                                        INK,
                                    ))
                                    .child(control_label("新活动", INK))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_tag_settings(window, cx)
                                    })),
                            )
                        },
                    ),
            )
            .when(self.tag_form_open, |section| {
                section.child(div().px(px(2.)).child(self.tag_editor(cx)))
            })
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .rounded(px(14.))
                    .border_1()
                    .border_color(rgb(LINE))
                    .bg(surface_gradient(0xffffff, 0xfafafc, 180.))
                    .overflow_hidden()
                    .child(
                        // The scrollbar must stay outside the translated scroll content.
                        div()
                            .debug_selector(|| "settings-tag-viewport".into())
                            .relative()
                            .child(
                                div()
                                    .id("settings-tags")
                                    .debug_selector(|| "settings-tags".into())
                                    .max_h(px(240.))
                                    .overflow_hidden()
                                    .pr(px(20.))
                                    .track_scroll(&self.tag_scroll)
                                    // GPUI scroll containers otherwise also scroll their parents.
                                    .on_scroll_wheel(cx.listener(
                                        |this, event: &ScrollWheelEvent, window, cx| {
                                            let old = this.tag_scroll.offset();
                                            let delta =
                                                event.delta.pixel_delta(window.line_height()).y;
                                            let next = (old.y + delta).clamp(
                                                -this.tag_scroll.max_offset().height,
                                                px(0.),
                                            );
                                            if next != old.y {
                                                this.tag_scroll.set_offset(point(old.x, next));
                                                cx.notify();
                                                cx.stop_propagation();
                                            }
                                        },
                                    ))
                                    .when(self.tags.is_empty(), |list| {
                                        list.child(
                                            div()
                                                .h(px(40.))
                                                .flex()
                                                .items_center()
                                                .px(px(12.))
                                                .text_size(px(14.))
                                                .text_color(rgb(MUTED))
                                                .child("暂无活动"),
                                        )
                                    })
                                    .children(self.tags.iter().enumerate().map(|(index, tag)| {
                                        let id = tag.id;
                                        let last = index + 1 == self.tags.len();
                                        let help_name = tag.name.clone();
                                        let editing = self.editing_tag == Some(id);
                                        let color =
                                            self.display_tag_color(tag).and_then(tag_text_color);
                                        let class_color = self
                                            .classification
                                            .colors
                                            .color(tag.class)
                                            .and_then(tag_text_color);
                                        div()
                                            .debug_selector(move || {
                                                if editing {
                                                    format!("editing-tag-row-{id}")
                                                } else {
                                                    format!("tag-row-{id}")
                                                }
                                            })
                                            .h(px(40.))
                                            .flex_shrink_0()
                                            .when(editing, |row| row.bg(rgb(SURFACE)))
                                            .flex()
                                            .items_center()
                                            .gap(px(12.))
                                            .px(px(12.))
                                            .border_b_1()
                                            .border_color(rgb(if last { PAPER } else { LINE }))
                                            .child(
                                                div()
                                                    .size(px(8.))
                                                    .flex_shrink_0()
                                                    .rounded_full()
                                                    .when_some(
                                                        self.display_tag_color(tag)
                                                            .and_then(tag_color_rgb),
                                                        |dot, color| dot.bg(rgb(color)),
                                                    ),
                                            )
                                            .child(
                                                single_line(tag.name.clone(), 14.)
                                                    .id(("tag-name", id as u64))
                                                    .text_color(rgb(color.unwrap_or(INK)))
                                                    .flex_1()
                                                    .min_w_0()
                                                    .tooltip(move |window, cx| {
                                                        Tooltip::new(help_name.clone())
                                                            .build(window, cx)
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .text_color(rgb(class_color.unwrap_or(MUTED)))
                                                    .flex_shrink_0()
                                                    .child(tag_class_label(tag.class)),
                                            )
                                            .when(
                                                tag.kind == TagKind::Rest && tag.name != "休息",
                                                |row| {
                                                    row.child(
                                                        div()
                                                            .w(px(32.))
                                                            .flex_shrink_0()
                                                            .text_size(px(14.))
                                                            .text_color(rgb(MUTED))
                                                            .child("休息"),
                                                    )
                                                },
                                            )
                                            .child(
                                                button(("edit-tag", id as u64))
                                                    .debug_selector(move || {
                                                        format!("edit-tag-{id}")
                                                    })
                                                    .custom(crate::view::quiet_variant(cx))
                                                    .size(px(32.))
                                                    .icon(control_icon(
                                                        crate::view::action_icon("pencil"),
                                                        if editing { INK } else { MUTED },
                                                    ))
                                                    .tooltip("编辑活动")
                                                    .on_click(cx.listener(
                                                        move |this, _, window, cx| {
                                                            this.begin_edit_tag(id, window, cx)
                                                        },
                                                    )),
                                            )
                                            .child(
                                                button(("remove-tag", id as u64))
                                                    .debug_selector(move || {
                                                        format!("remove-tag-{id}")
                                                    })
                                                    .custom(crate::view::quiet_variant(cx))
                                                    .size(px(32.))
                                                    .icon(control_icon(
                                                        crate::view::action_icon("trash"),
                                                        MUTED,
                                                    ))
                                                    .tooltip("移除活动")
                                                    .on_click(cx.listener(
                                                        move |this, _, window, cx| {
                                                            this.delete_tag(id, window, cx)
                                                        },
                                                    )),
                                            )
                                    })),
                            )
                            .vertical_scrollbar(&self.tag_scroll),
                    ),
            )
    }

    fn tag_editor(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let can_save = self.can_save_tag(cx);
        div()
            .id("tag-form")
            .debug_selector(|| "settings-form".into())
            .anchor_scroll(Some(self.tag_form_anchor.clone()))
            .w_full()
            .max_w(px(480.))
            .pb(px(16.))
            .border_b_1()
            .border_color(rgb(LINE))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(if self.editing_tag.is_some() {
                                "编辑活动"
                            } else {
                                "新活动"
                            }),
                    )
                    .when(self.editing_tag.is_some(), |heading| {
                        heading.child(
                            button("tag-edit-help")
                                .custom(crate::view::quiet_variant(cx))
                                .size(px(24.))
                                .icon(control_icon(Icon::new(IconName::Info).size(px(13.)), MUTED))
                                .tooltip("名称和分类影响未完成及之后的记录；日历颜色同步更新。"),
                        )
                    }),
            )
            .child(tag_form_row(
                "名称",
                div()
                    .debug_selector(|| "tag-input".into())
                    .w_full()
                    .child(field(&self.tag_input)),
            ))
            .child(tag_form_row(
                "分类",
                div()
                    .debug_selector(|| "tag-class-options".into())
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .children(
                        [
                            TagClass::Positive,
                            TagClass::Neutral,
                            TagClass::Negative,
                            TagClass::Leisure,
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(index, class)| {
                            let selected = self.new_tag_class == class;
                            let foreground = self
                                .classification
                                .colors
                                .color(class)
                                .and_then(tag_text_color)
                                .unwrap_or(if selected { INK } else { MUTED });
                            button(("tag-class", index as u64))
                                .debug_selector(move || {
                                    format!("tag-class-{}", tag_class_key(class))
                                })
                                .custom(
                                    crate::view::quiet_variant(cx)
                                        .border(rgb(if selected { INK } else { LINE }).into()),
                                )
                                .h(px(32.))
                                .px(px(10.))
                                .border_1()
                                .border_color(rgb(if selected { INK } else { LINE }))
                                .child(control_label(tag_class_label(class), foreground))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.new_tag_class = class;
                                    cx.notify();
                                }))
                        }),
                    )
                    .child(
                        button("tag-class-help")
                            .custom(crate::view::quiet_variant(cx))
                            .size(px(24.))
                            .icon(control_icon(Icon::new(IconName::Info).size(px(13.)), MUTED))
                            .tooltip("专注活动的正向和负向计入专注，中性和休闲保留记录。"),
                    ),
            ))
            .child(tag_form_row(
                "颜色",
                div()
                    .debug_selector(|| "tag-color-options".into())
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .children(
                        TAG_COLORS
                            .into_iter()
                            .enumerate()
                            .map(|(index, (label, value))| {
                                let selected = self
                                    .tag_color_input
                                    .read(cx)
                                    .value()
                                    .trim()
                                    .eq_ignore_ascii_case(value);
                                button(("tag-color", index as u64))
                                    .debug_selector(move || format!("tag-color-{label}"))
                                    .custom(
                                        crate::view::quiet_variant(cx)
                                            .border(rgb(if selected { INK } else { LINE }).into()),
                                    )
                                    .h(px(28.))
                                    .w(px(if value.is_empty() { 84. } else { 28. }))
                                    .px(px(if value.is_empty() { 8. } else { 0. }))
                                    .whitespace_nowrap()
                                    .border_1()
                                    .border_color(rgb(if selected { INK } else { LINE }))
                                    .tooltip(if value.is_empty() {
                                        "跟随分类颜色".to_owned()
                                    } else {
                                        format!("{label} {value}")
                                    })
                                    .when(value.is_empty(), |button| {
                                        button.child(
                                            control_label("跟随分类", MUTED)
                                                .whitespace_nowrap()
                                                .debug_selector(|| "tag-color-follow-label".into()),
                                        )
                                    })
                                    .when_some(tag_color_rgb(value), |button, color| {
                                        button.child(
                                            div().size(px(12.)).rounded_full().bg(rgb(color)),
                                        )
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.tag_color_input.update(cx, |input, cx| {
                                            input.set_value(value, window, cx)
                                        });
                                        cx.notify();
                                    }))
                            }),
                    )
                    .child(
                        div()
                            .debug_selector(|| "tag-color-input".into())
                            .w(px(104.))
                            .child(gpui::Styled::h(field(&self.tag_color_input), px(32.))),
                    ),
            ))
            .when_some(self.tag_draft_error(cx), |form, message| {
                form.child(
                    div()
                        .debug_selector(|| "tag-draft-error".into())
                        .pl(px(48.))
                        .text_size(px(13.))
                        .text_color(rgb(DESTRUCTIVE))
                        .child(message),
                )
            })
            .child(
                div()
                    .debug_selector(|| "tag-form-actions".into())
                    .pl(px(48.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        primary_button("save-tag")
                            .debug_selector(|| "save-tag".into())
                            .h(px(36.))
                            .w(px(72.))
                            .px(px(12.))
                            .unavailable(!can_save)
                            .when(!can_save, |button| {
                                button.bg(rgb(crate::control_style::DISABLED_START_BACKGROUND))
                            })
                            .child(control_label(
                                if self.editing_tag.is_some() {
                                    "保存"
                                } else {
                                    "添加"
                                },
                                if can_save { PAPER } else { MUTED },
                            ))
                            .on_click(cx.listener(|this, _, window, cx| this.save_tag(window, cx))),
                    )
                    .child(
                        button("cancel-tag-edit")
                            .debug_selector(|| "cancel-tag-edit".into())
                            .custom(crate::view::quiet_variant(cx))
                            .h(px(36.))
                            .w(px(56.))
                            .px(px(8.))
                            .child(control_label("取消", MUTED))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.cancel_tag_edit(window, cx)),
                            ),
                    ),
            )
    }

    fn settings_about(&self, cx: &mut Context<Self>) -> Div {
        settings_section(
            "应用",
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(12.))
                .p(px(12.))
                .child(
                    div()
                        .debug_selector(|| "settings-version".into())
                        .h(px(32.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(img(crate::embedded_image_source("force-logo.png")).size(px(20.)))
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Force"),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(rgb(MUTED))
                                .child(env!("CARGO_PKG_VERSION")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            outlined_button("check-updates")
                                .debug_selector(|| "settings-update".into())
                                .justify_start()
                                .px(px(12.))
                                .w_full()
                                .h(px(40.))
                                .unavailable(
                                    self.update_state == crate::updates::UpdateState::Checking,
                                )
                                .child(control_label(self.update_state.label(), INK))
                                .on_click(cx.listener(|this, _, _, cx| this.update_action(cx))),
                        )
                        .when_some(self.update_state.message(), |body, message| {
                            body.child(
                                div()
                                    .debug_selector(|| "settings-update-status".into())
                                    .w_full()
                                    .text_size(px(13.))
                                    .line_height(px(19.))
                                    .text_color(rgb(MUTED))
                                    .whitespace_normal()
                                    .child(message),
                            )
                        }),
                )
                .child(
                    outlined_button("data-folder")
                        .debug_selector(|| "settings-data-folder".into())
                        .justify_start()
                        .px(px(12.))
                        .w_full()
                        .h(px(40.))
                        .child(control_label("打开数据文件夹", INK))
                        .on_click(cx.listener(|this, _, _, cx| cx.reveal_path(&this.data_dir))),
                )
                .child(
                    div().pt(px(8.)).border_t_1().border_color(rgb(LINE)).child(
                        button("quit-force")
                            .debug_selector(|| "settings-quit".into())
                            .justify_start()
                            .px(px(12.))
                            .custom(crate::view::quiet_variant(cx))
                            .w_full()
                            .h(px(40.))
                            .child(control_label("退出 Force", MUTED))
                            .on_click(cx.listener(|_, _, _, cx| cx.quit())),
                    ),
                ),
        )
        .debug_selector(|| "settings-about".into())
    }
}

pub(crate) fn tag_class_label(class: TagClass) -> &'static str {
    match class {
        TagClass::Positive => "正向",
        TagClass::Neutral => "中性",
        TagClass::Negative => "负向",
        TagClass::Leisure => "休闲",
        TagClass::Legacy => "未分类",
    }
}

pub(crate) fn tag_class_key(class: TagClass) -> &'static str {
    match class {
        TagClass::Positive => "positive",
        TagClass::Neutral => "neutral",
        TagClass::Negative => "negative",
        TagClass::Leisure => "leisure",
        TagClass::Legacy => "legacy",
    }
}

pub(crate) fn tag_color_rgb(value: &str) -> Option<u32> {
    (value.len() == 7 && value.starts_with('#'))
        .then(|| u32::from_str_radix(&value[1..], 16).ok())
        .flatten()
}

// Preserve the chosen hue while keeping small text legible on white and on
// neutral selected, hovered and pressed surfaces. Swatches retain the exact saved color.
pub(crate) fn tag_text_color(value: &str) -> Option<u32> {
    let color = tag_color_rgb(value)?;
    let mut channels = [(color >> 16) & 255, (color >> 8) & 255, color & 255];
    while tag_luminance(channels) > 0.138 {
        channels = channels.map(|channel| channel.saturating_sub((channel / 16).max(1)));
    }
    Some((channels[0] << 16) | (channels[1] << 8) | channels[2])
}

fn tag_luminance(channels: [u32; 3]) -> f64 {
    let linear = channels.map(|channel| {
        let value = channel as f64 / 255.;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    });
    linear[0] * 0.2126 + linear[1] * 0.7152 + linear[2] * 0.0722
}

pub(crate) const TAG_COLORS: [(&str, &str); 7] = [
    ("跟随分类", ""),
    ("灰", "#858585"),
    ("陶", "#B56F67"),
    ("琥珀", "#B58A4A"),
    ("苔", "#6C9079"),
    ("海", "#688BA5"),
    ("紫灰", "#8A7B9D"),
];

fn settings_shortcuts() -> Div {
    let rows = [
        ("新任务", "⌘N", "Ctrl N"),
        ("安排日程", "⌘2", "Ctrl 2"),
        ("补记时间", "⌘3", "Ctrl 3"),
        ("随手记", "⇧⌘N", "Ctrl Shift N"),
        ("智能录入", "⌘5", "Ctrl 5"),
        ("提交当前表单", "⌘↩", "Ctrl Enter"),
        ("搜索记录", "⌘F", "Ctrl F"),
        ("开始 / 暂停 / 继续", "⌘P", "Ctrl P"),
        ("结束本次计时", "⇧⌘P", "Ctrl Shift P"),
        ("打开设置", "⌘,", "Ctrl ,"),
        ("显示 / 隐藏主窗口", "⇧⌘M", "Ctrl Shift M"),
    ];
    settings_section(
        "快捷键",
        div()
            .debug_selector(|| "settings-shortcuts".into())
            .w_full()
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .children(rows.into_iter().map(|(title, mac, other)| {
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(13.))
                    .child(title)
                    .child(
                        div()
                            .rounded(px(5.))
                            .bg(rgb(SURFACE))
                            .px(px(7.))
                            .py(px(2.))
                            .text_color(rgb(MUTED))
                            .font_weight(FontWeight::MEDIUM)
                            .child(crate::view::key_hint(mac, other)),
                    )
            })),
    )
}

fn settings_section(title: &'static str, content: impl IntoElement) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(section_heading(title).px(px(2.)))
        .child(
            div()
                .w_full()
                .min_w_0()
                .rounded(px(14.))
                .border_1()
                .border_color(rgb(LINE))
                .bg(surface_gradient(0xffffff, 0xfafafc, 180.))
                .overflow_hidden()
                .child(content),
        )
}

fn tag_form_row(label: &'static str, content: impl IntoElement) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .child(
            field_label(label)
                .w(px(36.))
                .h(px(32.))
                .flex_shrink_0()
                .flex()
                .items_center(),
        )
        .child(div().flex_1().min_w_0().child(content))
}

fn ai_field(label: &'static str, selector: &'static str, input: &Entity<InputState>) -> Div {
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(field_label(label))
        .child(
            div()
                .debug_selector(move || selector.into())
                .w_full()
                .min_w_0()
                .child(field(input)),
        )
}

fn settings_row() -> Div {
    div()
        .min_h(px(48.))
        .px(px(12.))
        .py(px(4.))
        .flex()
        .items_center()
        .gap(px(10.))
}

fn setting_label(title: &'static str) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .text_size(px(14.))
        .text_color(rgb(INK))
        .child(title)
}

#[cfg(test)]
mod tests {
    use super::{TAG_COLORS, tag_luminance, tag_text_color};
    use crate::view::{HOVER, PAPER, PRESSED, SURFACE};

    #[test]
    fn tag_text_colors_keep_light_custom_colors_readable() {
        for value in TAG_COLORS
            .iter()
            .map(|(_, value)| *value)
            .chain(["#FFFFFF", "#FFFF00", "#00FF00", "#AABBCC"])
        {
            let Some(color) = tag_text_color(value) else {
                continue;
            };
            let foreground = tag_luminance([(color >> 16) & 255, (color >> 8) & 255, color & 255]);
            for background in [PAPER, SURFACE, HOVER, PRESSED] {
                let surface = tag_luminance([
                    (background >> 16) & 255,
                    (background >> 8) & 255,
                    background & 255,
                ]);
                assert!(
                    (surface + 0.05) / (foreground + 0.05) >= 4.5,
                    "{value} on {background:x}"
                );
            }
        }
        assert_eq!(tag_text_color("#123456"), Some(0x123456));
        assert_eq!(tag_text_color(""), None);
        assert_eq!(tag_text_color("#GGGGGG"), None);
    }
}

#[cfg(all(test, feature = "ui-test-support"))]
mod layout_tests {
    use super::TAG_COLORS;
    use crate::headless_ui_tests::ManagerHarness;
    use crate::model::Page;
    use gpui::{TestAppContext, point, px};

    #[gpui::test]
    fn settings_links_fit_header_and_jump_to_both_ends(cx: &mut TestAppContext) {
        for (width, height) in [(1040., 780.), (780., 620.)] {
            let mut manager = ManagerHarness::new_on_page(cx, width, height, Page::Settings);
            let viewport = manager.bounds("manager-viewport");
            // ScrollAnchor uses a native next-frame callback. Check intermediate
            // section jumps on macOS, and synchronous top/bottom jumps here.
            let header = manager.bounds("manager-header");
            let mut right = header.left();
            for link in ["jump-timing", "jump-tags", "jump-shortcuts", "jump-ai"] {
                let bounds = manager.bounds(link);
                assert!(bounds.left() >= right && bounds.right() <= header.right());
                assert!(bounds.top() >= header.top() && bounds.bottom() <= header.bottom());
                right = bounds.right();
            }
            for (link, section) in [
                ("jump-ai", "ai-endpoint-input"),
                ("jump-timing", "settings-pin"),
            ] {
                manager.click(link);
                manager.cx.update(|window, _| window.refresh());
                manager.cx.run_until_parked();
                let bounds = manager.bounds(section);
                assert!(
                    bounds.top() >= viewport.top() && bounds.bottom() <= viewport.bottom(),
                    "{width} {link} {bounds:?} {viewport:?}"
                );
            }
        }
    }

    fn reveal_in_page(manager: &mut ManagerHarness, selector: &'static str) {
        let viewport = manager.bounds("manager-viewport");
        let bounds = manager.bounds(selector);
        let top = viewport.top() + px(12.);
        let bottom = viewport.bottom() - px(12.);
        let delta = if bounds.bottom() > bottom {
            bottom - bounds.bottom()
        } else if bounds.top() < top {
            top - bounds.top()
        } else {
            px(0.)
        };
        if delta != px(0.) {
            manager.scroll_at(
                point(viewport.left() + px(8.), viewport.center().y),
                f32::from(delta),
            );
        }
    }

    #[gpui::test]
    fn settings_tag_color_follow_option_stays_on_one_line(cx: &mut TestAppContext) {
        for (width, height) in [(1040., 780.), (780., 620.)] {
            let mut manager = ManagerHarness::new_on_page(cx, width, height, Page::Settings);
            reveal_in_page(&mut manager, "new-tag");
            manager.click("new-tag");

            let form = manager.bounds("settings-form");
            let colors = manager.bounds("tag-color-options");
            let follow = manager.bounds("tag-color-跟随分类");
            let label = manager.bounds("tag-color-follow-label");
            let input = manager.bounds("tag-color-input");

            // Four 14px CJK glyphs need 56px natively. The button leaves room
            // for them beside low horizontal padding; TestPlatform's simulated
            // glyphs are narrower, so its line height is the wrap check.
            assert!(
                follow.size.height <= px(30.),
                "{width}x{height}: follow button: {follow:?}"
            );
            assert!(
                follow.size.width >= px(72.),
                "{width}x{height}: follow button: {follow:?}"
            );
            assert!(
                label.size.height <= px(20.),
                "{width}x{height}: label wrapped: {label:?}"
            );
            assert!(
                label.size.width >= px(34.),
                "{width}x{height}: label: {label:?}"
            );
            assert!(
                label.left() >= follow.left() - px(1.) && label.right() <= follow.right() + px(1.),
                "{width}x{height}: label {label:?} outside button {follow:?}"
            );

            // All seven choices and the hex field stay on one 28px row, fully
            // inside the form; wrapping or squeezing would grow the row height.
            assert!(
                colors.size.height <= px(36.),
                "{width}x{height}: color row wrapped: {colors:?}"
            );
            assert!(
                colors.left() >= form.left() - px(1.) && colors.right() <= form.right() + px(1.),
                "{width}x{height}: color row {colors:?} outside form {form:?}"
            );
            for (index, (name, _)) in TAG_COLORS.into_iter().enumerate() {
                let selector: &'static str =
                    Box::leak(format!("tag-color-{name}").into_boxed_str());
                let swatch = manager.bounds(selector);
                assert!(
                    swatch.size.height <= px(30.),
                    "{width}x{height}: {selector}: {swatch:?}"
                );
                assert!(
                    swatch.size.width >= px(if index == 0 { 72. } else { 28. }),
                    "{width}x{height}: {selector}: {swatch:?}"
                );
                assert!(
                    swatch.left() >= colors.left() - px(1.)
                        && swatch.right() <= colors.right() + px(1.)
                        && swatch.top() >= colors.top() - px(1.)
                        && swatch.bottom() <= colors.bottom() + px(1.),
                    "{width}x{height}: {selector} {swatch:?} outside color row {colors:?}"
                );
                assert!(
                    (swatch.center().y - follow.center().y).abs() <= px(1.),
                    "{width}x{height}: {selector} moved off the button row: {swatch:?} vs {follow:?}"
                );
            }
            assert!(
                input.left() >= colors.left() - px(1.)
                    && input.right() <= colors.right() + px(1.)
                    && input.top() >= colors.top() - px(1.)
                    && input.bottom() <= colors.bottom() + px(1.),
                "{width}x{height}: color input {input:?} outside color row {colors:?}"
            );
            assert!(
                (input.center().y - follow.center().y).abs() <= px(2.),
                "{width}x{height}: color input wrapped: {input:?} vs {follow:?}"
            );
        }
    }

    #[gpui::test]
    fn classification_default_color_option_stays_on_one_line(cx: &mut TestAppContext) {
        let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Settings);
        reveal_in_page(&mut manager, "edit-class-color-positive");
        let controls = manager.bounds("class-controls-positive");
        let dot = manager.bounds("class-color-dot-positive");
        assert!(dot.size.width >= px(8.));
        assert!(
            dot.left() >= controls.left() - px(1.) && dot.right() <= controls.right() + px(1.),
            "default class dot {dot:?} must stay inside its row {controls:?}"
        );

        manager.click("edit-class-color-positive");
        reveal_in_page(&mut manager, "class-color-editor");
        let editor = manager.bounds("class-color-editor");
        let option = manager.bounds("class-color-option-0");
        // Two 14px CJK glyphs need 28px. The old 48px button left only 16px
        // after the Button padding, so “默认” wrapped onto two lines.
        assert!(
            option.size.width >= px(56.),
            "default color option too narrow: {option:?}"
        );
        assert!(
            option.size.height <= px(30.),
            "default color option wrapped: {option:?}"
        );
        assert!(
            option.left() >= editor.left() - px(1.) && option.right() <= editor.right() + px(1.),
            "default color option {option:?} outside editor {editor:?}"
        );
    }
}

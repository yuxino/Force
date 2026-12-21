//! Header "新建" menu: five explicit intents, each opening its own form.
use gpui::{prelude::*, *};
use gpui_component::{Icon, IconName};

use crate::{
    model::ForceView,
    view::{HOVER, INK, MUTED, SELECTED, SURFACE, key_hint, surface_gradient},
};

impl ForceView {
    pub(crate) fn toggle_creation_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.creation_menu_open {
            self.close_creation_menu(window, cx);
            return;
        }
        self.creation_menu_open = true;
        self.date_picker
            .update(cx, |picker, cx| picker.dismiss(window, cx));
        self.time_picker
            .update(cx, |picker, cx| picker.dismiss(window, cx));
        self.creation_menu_focus[0].focus(window);
        cx.notify();
    }

    pub(crate) fn close_creation_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.creation_menu_open {
            return;
        }
        self.creation_menu_open = false;
        if self
            .creation_menu_focus
            .iter()
            .any(|focus| focus.is_focused(window))
        {
            window.focus(&self.focus_handle);
        }
        cx.notify();
    }

    pub(crate) fn creation_menu_layer(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        div()
            .debug_selector(|| "creation-menu-layer".into())
            .absolute()
            .inset_0()
            .child(
                div()
                    .debug_selector(|| "creation-menu-scrim".into())
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.close_creation_menu(window, cx);
                        }),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "creation-menu".into())
                    .absolute()
                    .top(px(54.))
                    .right(px(crate::view::toolbar_gutter(window)))
                    .w(px(252.))
                    .occlude()
                    .p(px(6.))
                    .rounded(px(16.))
                    .border_1()
                    .border_color(rgba(0xffffffc7))
                    .bg(surface_gradient(0xffffff, 0xf7f8fb, 180.))
                    .shadow(vec![BoxShadow {
                        color: rgba(0x0000002b).into(),
                        offset: point(px(0.), px(12.)),
                        blur_radius: px(34.),
                        spread_radius: px(-4.),
                    }])
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(menu_item(
                        MenuItemSpec {
                            id: "creation-menu-task",
                            index: 0,
                            icon: IconName::CircleCheck,
                            title: "新任务",
                            detail: "保存待办或开始计时",
                            shortcut: key_hint("⌘N", "Ctrl N"),
                        },
                        &self.creation_menu_focus[0],
                        |this, window, cx| this.new_task(window, cx),
                        cx,
                    ))
                    .child(menu_item(
                        MenuItemSpec {
                            id: "creation-menu-plan",
                            index: 1,
                            icon: IconName::Calendar,
                            title: "安排日程",
                            detail: "为一件事预留时间",
                            shortcut: key_hint("⌘2", "Ctrl 2"),
                        },
                        &self.creation_menu_focus[1],
                        |this, window, cx| this.begin_today_plan(window, cx),
                        cx,
                    ))
                    .child(menu_item(
                        MenuItemSpec {
                            id: "creation-menu-record",
                            index: 2,
                            icon: IconName::Undo2,
                            title: "补记时间",
                            detail: "补上已用的时间",
                            shortcut: key_hint("⌘3", "Ctrl 3"),
                        },
                        &self.creation_menu_focus[2],
                        |this, window, cx| this.begin_record_entry(window, cx),
                        cx,
                    ))
                    .child(menu_item(
                        MenuItemSpec {
                            id: "creation-menu-moment",
                            index: 3,
                            icon: IconName::File,
                            title: "随手记",
                            detail: "记下当天或某个时刻",
                            shortcut: key_hint("⌘4", "Ctrl 4"),
                        },
                        &self.creation_menu_focus[3],
                        |this, window, cx| this.begin_moment(None, window, cx),
                        cx,
                    ))
                    .child(menu_item(
                        MenuItemSpec {
                            id: "creation-menu-ai",
                            index: 4,
                            icon: IconName::Bot,
                            title: "智能录入",
                            detail: "用文字生成待确认的条目",
                            shortcut: key_hint("⌘5", "Ctrl 5"),
                        },
                        &self.creation_menu_focus[4],
                        |this, window, cx| this.begin_smart_entry(window, cx),
                        cx,
                    )),
            )
    }
}

struct MenuItemSpec {
    id: &'static str,
    index: usize,
    icon: IconName,
    title: &'static str,
    detail: &'static str,
    shortcut: &'static str,
}

fn menu_item(
    spec: MenuItemSpec,
    focus: &FocusHandle,
    on_click: impl Fn(&mut ForceView, &mut Window, &mut Context<ForceView>) + 'static,
    cx: &mut Context<ForceView>,
) -> Stateful<Div> {
    let MenuItemSpec {
        id,
        index,
        icon,
        title,
        detail,
        shortcut,
    } = spec;
    let on_click = std::rc::Rc::new(on_click);
    let click_action = on_click.clone();
    let key_action = on_click;
    div()
        .id(id)
        .debug_selector(move || id.into())
        .track_focus(focus)
        .tab_stop(true)
        .group("creation-menu-item")
        .h(px(46.))
        .w_full()
        .px(px(9.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .gap(px(10.))
        .cursor_pointer()
        .text_color(rgb(INK))
        .group_hover("creation-menu-item", |style| style.bg(rgb(HOVER)))
        .focus(|style| style.bg(rgb(SELECTED)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, _| {
                this.creation_menu_focus[index].focus(window);
            }),
        )
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            let key = event.keystroke.key.as_str();
            let count = this.creation_menu_focus.len();
            let target = match key {
                "down" => Some((index + 1) % count),
                "up" => Some((index + count - 1) % count),
                "home" => Some(0),
                "end" => Some(count - 1),
                _ => None,
            };
            if let Some(target) = target {
                window.prevent_default();
                cx.stop_propagation();
                this.creation_menu_focus[target].focus(window);
                cx.notify();
            } else if key == "escape" {
                window.prevent_default();
                cx.stop_propagation();
                this.close_creation_menu(window, cx);
            } else if matches!(key, "enter" | "space" | " ") {
                window.prevent_default();
                cx.stop_propagation();
                this.creation_menu_open = false;
                key_action(this, window, cx);
                cx.notify();
            }
        }))
        .on_click(cx.listener(move |this, _, window, cx| {
            this.creation_menu_open = false;
            click_action(this, window, cx);
            cx.notify();
        }))
        .child(
            div()
                .size(px(28.))
                .flex_shrink_0()
                .rounded(px(7.))
                .bg(rgb(SURFACE))
                .flex()
                .items_center()
                .justify_center()
                .group_hover("creation-menu-item", |style| style.bg(rgb(SELECTED)))
                .child(Icon::new(icon).size(px(15.))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .text_size(px(13.5))
                        .line_height(relative(1.25))
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(relative(1.25))
                        .text_color(rgb(MUTED))
                        .child(detail),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(12.))
                .text_color(rgb(MUTED))
                .child(shortcut),
        )
}

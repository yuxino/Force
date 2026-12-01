use gpui::{prelude::*, *};
use gpui_component::{
    Disableable, Icon, IconName,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    input::{Input, InputEvent, InputState},
    menu::{PopupMenu, PopupMenuItem},
    tooltip::Tooltip,
};

use crate::{
    label::single_line,
    view::{CONTROL_LINE, HOVER, INK, LINE, MUTED, PAPER, PRESSED, SURFACE, button},
};

const WIDTH: f32 = 220.;
const SEARCH_THRESHOLD: usize = 8;

#[derive(Clone, Eq, PartialEq)]
pub(crate) struct FocusTagOption {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) color: Option<String>,
}

pub(crate) struct TagPicked(pub(crate) i64);

pub(crate) struct TagPicker {
    options: Vec<FocusTagOption>,
    selected: Option<i64>,
    enabled: bool,
    focus_handle: FocusHandle,
    return_focus: Option<FocusHandle>,
    trigger_bounds: Option<Bounds<Pixels>>,
    trigger_width: f32,
    trigger_was_open: bool,
    menu: Option<Entity<PopupMenu>>,
    search_input: Option<Entity<InputState>>,
    search_scroll: ScrollHandle,
    highlighted: usize,
    dismiss_subscription: Option<Subscription>,
    blur_subscription: Option<Subscription>,
    search_subscriptions: Vec<Subscription>,
}

impl TagPicker {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            options: Vec::new(),
            selected: None,
            enabled: false,
            focus_handle: cx.focus_handle().tab_stop(false),
            return_focus: None,
            trigger_bounds: None,
            trigger_width: WIDTH,
            trigger_was_open: false,
            menu: None,
            search_input: None,
            search_scroll: ScrollHandle::default(),
            highlighted: 0,
            dismiss_subscription: None,
            blur_subscription: None,
            search_subscriptions: Vec::new(),
        }
    }

    pub(crate) fn selected_value(&self) -> Option<i64> {
        self.selected
    }

    pub(crate) fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub(crate) fn is_open(&self) -> bool {
        self.menu.is_some() || self.search_input.is_some()
    }

    pub(crate) fn set_trigger_width(&mut self, width: f32, cx: &mut Context<Self>) {
        let width = width.max(48.);
        if self.trigger_width != width {
            self.trigger_width = width;
            cx.notify();
        }
    }

    pub(crate) fn synchronize(
        &mut self,
        options: Vec<FocusTagOption>,
        selected: Option<i64>,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !enabled || self.options != options || self.selected != selected {
            self.dismiss(window, enabled, cx);
        }
        self.options = options;
        self.selected = selected;
        self.enabled = enabled;
        cx.notify();
    }

    pub(crate) fn dismiss(
        &mut self,
        window: &mut Window,
        restore_focus: bool,
        cx: &mut Context<Self>,
    ) {
        // Dismiss/blur may arrive while PopupMenu is dispatching an action.
        // Those paths never restore focus and must not reborrow that menu.
        let menu_was_focused = restore_focus
            && (self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.focus_handle(cx).is_focused(window))
                || self
                    .search_input
                    .as_ref()
                    .is_some_and(|input| input.focus_handle(cx).is_focused(window)));
        self.menu = None;
        self.search_input = None;
        self.dismiss_subscription = None;
        self.blur_subscription = None;
        self.search_subscriptions.clear();
        if restore_focus && menu_was_focused {
            if let Some(focus) = self.return_focus.take() {
                focus.focus(window);
            }
        } else {
            self.return_focus = None;
        }
        cx.notify();
    }

    fn filtered_options(&self, cx: &App) -> Vec<&FocusTagOption> {
        let query = self
            .search_input
            .as_ref()
            .map(|input| input.read(cx).value().trim().to_lowercase())
            .unwrap_or_default();
        self.options
            .iter()
            .filter(|option| query.is_empty() || option.name.to_lowercase().contains(&query))
            .collect()
    }

    fn pick_option(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        if self.options.iter().any(|option| option.id == id) {
            self.selected = Some(id);
            self.dismiss(window, false, cx);
            cx.emit(TagPicked(id));
            cx.notify();
        }
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.enabled || self.options.is_empty() {
            return;
        }
        let return_focus = window
            .focused(cx)
            .unwrap_or_else(|| self.focus_handle.clone());
        if self.options.len() > SEARCH_THRESHOLD {
            self.open_searchable(return_focus, window, cx);
            return;
        }
        let menu_return_focus = return_focus.clone();
        let options = self.options.clone();
        let selected = self.selected;
        let picker = cx.entity().downgrade();
        let menu_width = self.trigger_width;
        let max_height = (f32::from(window.bounds().size.height) - 16.).clamp(32., 240.);
        let menu = PopupMenu::build(window, cx, move |mut menu, _, _| {
            menu = menu
                .action_context(menu_return_focus)
                .scrollable(true)
                .min_w(px(menu_width - 2.))
                .max_w(px(menu_width - 2.))
                .max_h(px(max_height));
            for option in options {
                let id = option.id;
                let name = option.name;
                let color = option
                    .color
                    .as_deref()
                    .and_then(crate::settings_view::tag_color_rgb);
                let picker = picker.clone();
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| {
                        let help = name.clone();
                        div()
                            .flex()
                            .items_center()
                            .gap(px(if color.is_some() { 8. } else { 0. }))
                            .when_some(color, |row, color| {
                                row.child(
                                    div()
                                        .debug_selector(move || format!("focus-tag-color-{id}"))
                                        .size(px(8.))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .bg(rgb(color)),
                                )
                            })
                            .child(
                                single_line(name.clone(), 14.)
                                    .id(("focus-tag-option", id as u64))
                                    .debug_selector(move || format!("focus-tag-option-{id}"))
                                    .w(px(menu_width - if color.is_some() { 62. } else { 46. }))
                                    .text_color(rgb(INK))
                                    .tooltip(move |window, cx| {
                                        Tooltip::new(help.clone()).build(window, cx)
                                    }),
                            )
                    })
                    .checked(Some(id) == selected)
                    .on_click(move |_, _, cx| {
                        let _ = picker.update(cx, |this, cx| {
                            if this.options.iter().any(|option| option.id == id) {
                                this.selected = Some(id);
                                cx.emit(TagPicked(id));
                                cx.notify();
                            }
                        });
                    }),
                );
            }
            menu
        });
        let menu_focus = menu.focus_handle(cx);
        self.return_focus = Some(return_focus);
        self.dismiss_subscription = Some(cx.subscribe_in(
            &menu,
            window,
            |this, _, _: &DismissEvent, window, cx| this.dismiss(window, false, cx),
        ));
        self.blur_subscription = Some(cx.on_blur(&menu_focus, window, |this, window, cx| {
            // Navigation and shortcuts may have deliberately focused another
            // control. Close the menu without moving that new focus back.
            this.dismiss(window, false, cx);
        }));
        self.menu = Some(menu);
        menu_focus.focus(window);
        cx.notify();
    }

    fn open_searchable(
        &mut self,
        return_focus: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索活动"));
        let input_sub = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    this.highlighted = 0;
                    this.search_scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                }
                InputEvent::PressEnter { secondary: false } => {
                    let chosen = this
                        .filtered_options(cx)
                        .get(this.highlighted)
                        .map(|option| option.id);
                    if let Some(id) = chosen {
                        this.pick_option(id, window, cx);
                    }
                }
                _ => {}
            },
        );
        self.return_focus = Some(return_focus);
        self.highlighted = self
            .selected
            .and_then(|id| self.options.iter().position(|option| option.id == id))
            .unwrap_or(0);
        self.search_scroll.set_offset(point(px(0.), px(0.)));
        self.search_subscriptions = vec![input_sub];
        input.update(cx, |input, cx| input.focus(window, cx));
        self.search_input = Some(input);
        cx.notify();
    }

    fn toggle(&mut self, event: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        // PopupMenu closes on outside mouse-down. Remember whether this same
        // pointer gesture began on the open trigger, so mouse-up does not reopen it.
        let was_open = std::mem::take(&mut self.trigger_was_open);
        if !event.is_keyboard() && was_open {
            self.dismiss(window, false, cx);
        } else if self.is_open() {
            self.dismiss(window, true, cx);
        } else {
            self.open(window, cx);
        }
    }

    fn render_search_dropdown(
        &self,
        input: &Entity<InputState>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let menu_width = self.trigger_width;
        let max_list_height = (f32::from(window.bounds().size.height) - 120.).clamp(80., 216.);
        let filtered: Vec<FocusTagOption> =
            self.filtered_options(cx).into_iter().cloned().collect();
        let selected = self.selected;
        let highlighted = self.highlighted.min(filtered.len().saturating_sub(1));
        div()
            .id("focus-tag-search-dropdown")
            .debug_selector(|| "focus-tag-search-dropdown".into())
            .w(px(menu_width))
            .p(px(6.))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(CONTROL_LINE))
            .bg(rgb(PAPER))
            .occlude()
            .flex()
            .flex_col()
            .gap(px(6.))
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                this.dismiss(window, false, cx);
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let plain = !event.keystroke.modifiers.platform
                    && !event.keystroke.modifiers.control
                    && !event.keystroke.modifiers.alt;
                if !plain {
                    return;
                }
                let count = this.filtered_options(cx).len();
                match event.keystroke.key.as_str() {
                    "down" if count > 0 => {
                        this.highlighted = (this.highlighted + 1) % count;
                        cx.notify();
                        cx.stop_propagation();
                    }
                    "up" if count > 0 => {
                        this.highlighted = (this.highlighted + count - 1) % count;
                        cx.notify();
                        cx.stop_propagation();
                    }
                    "escape" => {
                        this.dismiss(window, true, cx);
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            }))
            .child(
                div()
                    .debug_selector(|| "focus-tag-search-input".into())
                    .child(
                        Styled::h(Input::new(input), px(34.))
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .px(px(8.))
                            .py(px(4.))
                            .bg(rgb(SURFACE))
                            .rounded(px(5.))
                            .prefix(
                                Icon::new(IconName::Search)
                                    .size(px(13.))
                                    .text_color(rgb(MUTED)),
                            ),
                    ),
            )
            .child(
                div()
                    .id("focus-tag-search-list")
                    .max_h(px(max_list_height))
                    .overflow_y_scroll()
                    .track_scroll(&self.search_scroll)
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .when(filtered.is_empty(), |list| {
                        list.child(
                            div()
                                .py(px(12.))
                                .text_center()
                                .text_size(px(13.))
                                .text_color(rgb(MUTED))
                                .child("没有匹配的活动"),
                        )
                    })
                    .children(filtered.into_iter().enumerate().map(|(index, option)| {
                        let id = option.id;
                        let name = option.name;
                        let help = name.clone();
                        let color = option
                            .color
                            .as_deref()
                            .and_then(crate::settings_view::tag_color_rgb);
                        let is_selected = Some(id) == selected;
                        let is_highlighted = index == highlighted;
                        button(("focus-tag-search-item", id as u64))
                            .custom(
                                ButtonCustomVariant::new(cx)
                                    .color(
                                        rgb(if is_highlighted {
                                            HOVER
                                        } else if is_selected {
                                            SURFACE
                                        } else {
                                            PAPER
                                        })
                                        .into(),
                                    )
                                    .foreground(rgb(INK).into())
                                    .border(rgba(0x00000000).into())
                                    .hover(rgb(HOVER).into())
                                    .active(rgb(PRESSED).into()),
                            )
                            .w_full()
                            .h(px(32.))
                            .px(px(8.))
                            .justify_start()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .w_full()
                                    .when_some(color, |row, color| {
                                        row.child(
                                            div()
                                                .debug_selector(move || {
                                                    format!("focus-tag-color-{id}")
                                                })
                                                .size(px(8.))
                                                .flex_shrink_0()
                                                .rounded_full()
                                                .bg(rgb(color)),
                                        )
                                    })
                                    .child(
                                        single_line(name, 14.)
                                            .id(("focus-tag-option", id as u64))
                                            .debug_selector(move || {
                                                format!("focus-tag-option-{id}")
                                            })
                                            .w(px(menu_width
                                                - if color.is_some() { 76. } else { 60. }))
                                            .text_color(rgb(INK))
                                            .tooltip(move |window, cx| {
                                                Tooltip::new(help.clone()).build(window, cx)
                                            }),
                                    )
                                    .when(is_selected, |row| {
                                        row.child(
                                            Icon::new(IconName::Check)
                                                .size(px(13.))
                                                .text_color(rgb(INK)),
                                        )
                                    }),
                            )
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.pick_option(id, window, cx);
                            }))
                    })),
            )
    }
}

impl EventEmitter<TagPicked> for TagPicker {}

impl Render for TagPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected_option = self
            .options
            .iter()
            .find(|option| Some(option.id) == self.selected);
        let title = selected_option
            .map_or("选择活动", |option| option.name.as_str())
            .to_owned();
        let color = selected_option
            .and_then(|option| option.color.as_deref())
            .and_then(crate::settings_view::tag_color_rgb);
        let view = cx.entity();
        let focused = self.focus_handle.is_focused(window);
        div()
            .id("focus-tag-picker")
            .debug_selector(|| "focus-tag-picker".into())
            .relative()
            .size_full()
            .track_focus(&self.focus_handle)
            .tab_stop(false)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                let plain = !event.keystroke.modifiers.platform
                    && !event.keystroke.modifiers.control
                    && !event.keystroke.modifiers.alt;
                if plain
                    && !this.is_open()
                    && (key == "down"
                        || (this.focus_handle.is_focused(window)
                            && matches!(key, "enter" | "space" | " ")))
                {
                    this.open(window, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_any_mouse_down(cx.listener(|this, event: &MouseDownEvent, _, _| {
                if event.button == MouseButton::Left {
                    this.trigger_was_open = this.is_open();
                }
            }))
            .child(
                Button::new("focus-tag-trigger")
                    .w_full()
                    .h(px(40.))
                    .px(px(10.))
                    .custom(
                        ButtonCustomVariant::new(cx)
                            .color(rgb(0xffffff).into())
                            .foreground(rgb(INK).into())
                            .border(rgb(if focused { INK } else { CONTROL_LINE }).into())
                            .hover(rgb(HOVER).into())
                            .active(rgb(PRESSED).into()),
                    )
                    .cursor_pointer()
                    .disabled(!self.enabled)
                    .when(!self.enabled, |button| {
                        button.bg(rgb(PRESSED)).cursor_default()
                    })
                    .when_some(color, |button, color| {
                        button.child(
                            div()
                                .debug_selector(|| "focus-tag-selected-color".into())
                                .size(px(8.))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(rgb(color)),
                        )
                    })
                    .child(
                        single_line(title, 14.)
                            .w(px(
                                self.trigger_width - if color.is_some() { 64. } else { 48. }
                            ))
                            .text_color(rgb(INK)),
                    )
                    .child(
                        Icon::new(IconName::ChevronDown)
                            .size(px(13.))
                            .text_color(rgb(INK)),
                    )
                    .on_click(cx.listener(Self::toggle)),
            )
            .child(
                canvas(
                    move |bounds, _, cx| {
                        view.update(cx, |this, _| this.trigger_bounds = Some(bounds));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .when_some(self.menu.clone(), |body, menu| {
                body.when_some(self.trigger_bounds, |body, bounds| {
                    body.child(
                        deferred(
                            anchored()
                                .position(bounds.bottom_left() + point(px(0.), px(4.)))
                                .snap_to_window_with_margin(px(8.))
                                .child(menu),
                        )
                        .with_priority(1),
                    )
                })
            })
            .when_some(self.search_input.clone(), |body, input| {
                body.when_some(self.trigger_bounds, |body, bounds| {
                    body.child(
                        deferred(
                            anchored()
                                .position(bounds.bottom_left() + point(px(0.), px(4.)))
                                .snap_to_window_with_margin(px(8.))
                                .child(self.render_search_dropdown(&input, window, cx)),
                        )
                        .with_priority(1),
                    )
                })
            })
    }
}

impl Focusable for TagPicker {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// Compact recent-activity chips; never preselects, only speeds up explicit choice.
pub(crate) fn recent_chips_row<V: 'static>(
    scope: &'static str,
    recent: &[FocusTagOption],
    selected: i64,
    cx: &mut Context<V>,
    on_select: impl Fn(&mut V, i64, &mut Window, &mut Context<V>) + Copy + 'static,
) -> Option<Div> {
    if recent.is_empty() {
        return None;
    }
    Some(
        div()
            .debug_selector(move || format!("{scope}-row"))
            .flex()
            .items_center()
            .gap(px(4.))
            .children(recent.iter().map(|option| {
                let id = option.id;
                let name = option.name.clone();
                let color = option
                    .color
                    .as_deref()
                    .and_then(crate::settings_view::tag_color_rgb);
                let is_selected = selected == id;
                button((scope, id as u64))
                    .debug_selector(move || format!("{scope}-{id}"))
                    .custom(
                        ButtonCustomVariant::new(cx)
                            .color(rgb(if is_selected { SURFACE } else { PAPER }).into())
                            .foreground(rgb(if is_selected { INK } else { MUTED }).into())
                            .border(rgb(if is_selected { CONTROL_LINE } else { LINE }).into())
                            .hover(rgb(HOVER).into())
                            .active(rgb(PRESSED).into()),
                    )
                    .h(px(26.))
                    .px(px(8.))
                    .rounded(px(4.))
                    .tooltip(format!("快速选择活动：{name}"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .when_some(color, |row, color| {
                                row.child(
                                    div()
                                        .size(px(6.))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .bg(rgb(color)),
                                )
                            })
                            .child(
                                div()
                                    .max_w(px(88.))
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .text_size(px(13.))
                                    .font_weight(if is_selected {
                                        FontWeight::MEDIUM
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(rgb(if is_selected { INK } else { MUTED }))
                                    .child(name),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        on_select(this, id, window, cx);
                    }))
            })),
    )
}

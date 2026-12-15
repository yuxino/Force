use gpui::{ElementId, ParentElement as _, SharedString, Styled as _, rgb};
use gpui_component::{Icon, button::Button};

use crate::view::{ControlState as _, control_icon, control_label, primary_button};

pub(crate) const START_FOREGROUND: u32 = 0xffffff;
pub(crate) const DISABLED_START_FOREGROUND: u32 = 0x626262;
pub(crate) const DISABLED_START_BACKGROUND: u32 = 0xe9e9e9;

/// Keep the label and icon consistent with the disabled button surface.
/// Child colors are explicit because the component's hover foreground is red.
pub(crate) fn start_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon: Icon,
    disabled: bool,
) -> Button {
    let foreground = if disabled {
        DISABLED_START_FOREGROUND
    } else {
        START_FOREGROUND
    };
    let button = primary_button(id)
        .unavailable(disabled)
        .icon(control_icon(icon, foreground))
        .child(control_label(label, foreground));
    if disabled {
        // ButtonCustomVariant also fades disabled backgrounds in 0.5.1.
        // An explicit style override is applied after that component policy.
        button.bg(rgb(DISABLED_START_BACKGROUND))
    } else {
        button
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DISABLED_START_BACKGROUND, DISABLED_START_FOREGROUND, START_FOREGROUND, start_button,
    };
    use crate::view::contrast_ratio;
    use gpui::{Styled as _, rgb};
    use gpui_component::Icon;

    #[test]
    fn disabled_start_label_and_icon_remain_readable_on_their_actual_surface() {
        let mut control = start_button("contrast-check", "Start", Icon::default(), true);
        let style = control.style();
        assert_eq!(
            style.opacity.unwrap_or(1.),
            1.,
            "do not fade the whole control"
        );
        assert!(style.background == Some(rgb(DISABLED_START_BACKGROUND).into()));
        assert!(
            contrast_ratio(DISABLED_START_FOREGROUND, DISABLED_START_BACKGROUND) >= 4.5,
            "disabled start content must remain readable without group opacity"
        );
        // Guard the original failure: a white child label on this light surface.
        assert!(contrast_ratio(START_FOREGROUND, DISABLED_START_BACKGROUND) < 4.5);
    }
}

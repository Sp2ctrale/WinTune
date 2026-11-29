//! Design kit: tokens (colors, spacing, radii, type scale) and the light /
//! dark egui styles built from them. Every screen draws with these values,
//! never with hand-picked colors.

mod chrome;
mod controls;
mod feedback;
pub mod fonts;
pub mod icons;
mod inputs;
mod nav;
mod style;
mod surfaces;
#[cfg(test)]
mod test_input;
mod tokens;

pub use chrome::{caption_bar, resize_edge, CaptionAction, CaptionLabels, CAPTION_HEIGHT};
pub use controls::{
    disclosure, overflow_menu, overflow_menu_in, overflow_slot, pill, primary_button,
    secondary_button, segmented, slider, status_dot, toggle, toggle_enabled, MenuItem, PillKind,
    BUTTON_HEIGHT, OVERFLOW_BUTTON, SLIDER_MIN_WIDTH, SLIDER_WIDTH,
};
pub use feedback::{
    action_bar, dialog, dialog_buttons, ActionBarState, ToastKind, Toasts, TOAST_SECONDS,
};
pub use fonts::FontReport;
pub use icons::Icon;
pub use inputs::{
    dropdown, field, path_label, search_box, text_field, DropdownEntry, DROPDOWN_MIN_WIDTH,
    DROPDOWN_WIDTH, FIELD_MIN_WIDTH, FIELD_WIDTH,
};
pub use nav::{nav_sidebar, nav_width, page_header, Brand, NavGroup, NavItem};
pub use style::{current_palette, install_styles, resolved, set_theme_mode};
pub use surfaces::{
    banner, card, empty_state, section, section_title, section_with_action, tile, BannerKind,
    SettingRow, TITLE_MIN_WIDTH,
};
pub use tokens::{palette, radius, space, text_size, Palette, SEARCH_WIDTH};

#[cfg(test)]
mod tests;

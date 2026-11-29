//! Value inputs: a dropdown with per-entry states and a capped text field.
//! They edit the value they are given and report `changed()`; they never act.

use egui::{Response, RichText, Stroke, Ui};

use super::controls::menu_item_clicked;
use super::{current_palette, radius, text_size, MenuItem};

/// Width of a `dropdown`.
pub const DROPDOWN_WIDTH: f32 = 280.0;

/// Width of a `text_field`.
pub const FIELD_WIDTH: f32 = 200.0;

/// One entry of a `dropdown`: same fields as an `overflow_menu` item.
pub type DropdownEntry<'a> = MenuItem<'a>;

/// A drop-down list showing `entries[*selected]`. A disabled entry is greyed
/// out, shows its hint on hover and cannot be picked; `changed()` is set only
/// when the user picked another enabled entry. Given a reason, the whole
/// control is greyed out, ignores input and shows the reason on hover.
pub fn dropdown(
    ui: &mut Ui,
    id_salt: &str,
    selected: &mut usize,
    entries: &[DropdownEntry<'_>],
    disabled_reason: Option<&str>,
) -> Response {
    let enabled = disabled_reason.is_none();
    let shown = entries.get(*selected).map_or("", |e| e.label);
    let current = *selected;
    let mut picked = None;
    let mut response = ui
        .add_enabled_ui(enabled, |ui| {
            egui::ComboBox::from_id_salt(id_salt)
                .selected_text(RichText::new(shown).size(text_size::BODY))
                .width(DROPDOWN_WIDTH)
                .show_ui(ui, |ui| {
                    for (i, entry) in entries.iter().enumerate() {
                        if menu_item_clicked(ui, entry) {
                            picked = Some(i);
                        }
                    }
                })
                .response
        })
        .inner;
    if let Some(i) = picked.filter(|i| *i != current) {
        *selected = i;
        response.mark_changed();
    }
    if let Some(reason) = disabled_reason {
        response = response.on_disabled_hover_text(reason);
    }
    response
}

/// A single-line text field of `FIELD_WIDTH`. Typed or pasted text is cut to
/// `max_units` UTF-16 units; text that arrived without input this frame is
/// left as it is. `error` draws a 1 px danger outline. Given a reason, the
/// field is greyed out, ignores input and shows the reason on hover.
pub fn text_field(
    ui: &mut Ui,
    text: &mut String,
    max_units: usize,
    error: bool,
    disabled_reason: Option<&str>,
) -> Response {
    let p = current_palette(ui.ctx());
    let enabled = disabled_reason.is_none();
    let edit = egui::TextEdit::singleline(text)
        .font(egui::FontId::proportional(text_size::BODY))
        .desired_width(FIELD_WIDTH);
    let mut response = ui.add_enabled(enabled, edit);
    if enabled && response.changed() {
        cap_utf16(text, max_units);
    }
    if error && ui.is_rect_visible(response.rect) {
        ui.painter().rect_stroke(
            response.rect,
            egui::Rounding::same(radius::CONTROL),
            Stroke::new(1.0_f32, p.danger),
        );
    }
    if let Some(reason) = disabled_reason {
        response = response.on_disabled_hover_text(reason);
    }
    response
}

/// Cuts `text` at the last character boundary whose UTF-16 length is at most
/// `max_units`, so a surrogate pair is never split.
pub(crate) fn cap_utf16(text: &mut String, max_units: usize) {
    let mut units = 0;
    for (at, c) in text.char_indices() {
        units += c.len_utf16();
        if units > max_units {
            text.truncate(at);
            return;
        }
    }
}

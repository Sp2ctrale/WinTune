//! Value inputs: a dropdown with per-entry states, a capped text field and
//! the search box. They edit the value they are given and report
//! `changed()`; they never act.

use egui::{vec2, Align, Layout, Margin, Response, RichText, Shape, Stroke, Ui};

use super::controls::{menu_item_clicked, BUTTON_HEIGHT};
use super::icons::icon_text;
use super::surfaces::fitted_width;
use super::{current_palette, radius, space, text_size, Icon, MenuItem, SEARCH_WIDTH};

/// Width of a `dropdown` when its row has room.
pub const DROPDOWN_WIDTH: f32 = 280.0;
/// Least width a `dropdown` shrinks to in a crowded setting row.
pub const DROPDOWN_MIN_WIDTH: f32 = 150.0;

/// Width of a `text_field` when its row has room.
pub const FIELD_WIDTH: f32 = 200.0;
/// Least width a `text_field` shrinks to in a crowded setting row.
pub const FIELD_MIN_WIDTH: f32 = 110.0;

/// Inner margin of the kit's text boxes: their text sits where a button's
/// label would.
const FIELD_MARGIN: Margin = Margin {
    left: space::S,
    right: space::S,
    top: 0.0,
    bottom: 0.0,
};

/// One entry of a `dropdown`: same fields as an `overflow_menu` item.
pub type DropdownEntry<'a> = MenuItem<'a>;

/// A down chevron, drawn the same way whatever the popup's side.
fn chevron_icon(
    ui: &Ui,
    rect: egui::Rect,
    visuals: &egui::style::WidgetVisuals,
    _open: bool,
    _side: egui::AboveOrBelow,
) {
    let c = rect.center();
    ui.painter().add(Shape::line(
        vec![
            egui::pos2(c.x - 4.0, c.y - 2.0),
            egui::pos2(c.x, c.y + 2.0),
            egui::pos2(c.x + 4.0, c.y - 2.0),
        ],
        Stroke::new(1.5_f32, visuals.fg_stroke.color),
    ));
}

/// A drop-down list showing `entries[*selected]`, `DROPDOWN_WIDTH` wide
/// (less in a crowded setting row) and never wider: a long selection is cut
/// with an ellipsis and shown in full on hover. A disabled entry is greyed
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
    let width = fitted_width(ui, DROPDOWN_WIDTH, DROPDOWN_MIN_WIDTH);
    let mut response = ui
        .allocate_ui_with_layout(
            vec2(width, BUTTON_HEIGHT),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_max_width(width);
                let padding = ui.spacing().button_padding.x;
                let text_height = ui.text_style_height(&egui::TextStyle::Button);
                ui.spacing_mut().button_padding.y = ((BUTTON_HEIGHT - text_height) / 2.0).max(0.0);
                ui.spacing_mut().interact_size.y = BUTTON_HEIGHT;
                let icon_room = ui.spacing().icon_spacing + ui.spacing().icon_width;
                let text_room = width - 2.0 * padding - icon_room;
                let full = ui
                    .painter()
                    .layout_no_wrap(
                        shown.to_owned(),
                        egui::FontId::proportional(text_size::BODY),
                        egui::Color32::PLACEHOLDER,
                    )
                    .size()
                    .x;
                let r = ui
                    .add_enabled_ui(enabled, |ui| {
                        egui::ComboBox::from_id_salt(id_salt)
                            .selected_text(RichText::new(shown).size(text_size::BODY))
                            .width(width)
                            .truncate()
                            .icon(chevron_icon)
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
                if enabled && full > text_room {
                    r.on_hover_text(shown)
                } else {
                    r
                }
            },
        )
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

/// A single-line text field `FIELD_WIDTH` wide (less in a crowded setting
/// row) and as tall as a button. Typed or pasted text is cut to `max_units`
/// UTF-16 units; text that arrived without input this frame is left as it
/// is. `error` draws a 1 px danger outline. Given a reason, the field is
/// greyed out, ignores input and shows the reason on hover.
pub fn text_field(
    ui: &mut Ui,
    text: &mut String,
    max_units: usize,
    error: bool,
    disabled_reason: Option<&str>,
) -> Response {
    let p = current_palette(ui.ctx());
    let enabled = disabled_reason.is_none();
    let mut response = ui.add_enabled(enabled, field(ui, text, FIELD_WIDTH));
    // egui answers with the text's rect, inside the margin: the box is the
    // rect around it.
    response.rect += FIELD_MARGIN;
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

/// The kit's text box: `width` wide outside (less in a crowded setting row,
/// down to `FIELD_MIN_WIDTH`), as tall as a button, its text vertically
/// centered.
pub fn field<'t>(ui: &Ui, text: &'t mut String, width: f32) -> egui::TextEdit<'t> {
    let width = fitted_width(ui, width, FIELD_MIN_WIDTH.min(width));
    egui::TextEdit::singleline(text)
        .font(egui::FontId::proportional(text_size::BODY))
        .margin(FIELD_MARGIN)
        .vertical_align(Align::Center)
        .desired_width((width - FIELD_MARGIN.sum().x).max(0.0))
        .min_size(vec2(width, BUTTON_HEIGHT))
}

/// A path (or other long value) in secondary text, on one line at most
/// `DROPDOWN_WIDTH` wide (less in a crowded setting row): when longer it is
/// cut with an ellipsis and shown in full on hover.
pub fn path_label(ui: &mut Ui, text: &str) -> Response {
    let p = current_palette(ui.ctx());
    let font = egui::FontId::proportional(text_size::BODY);
    let full = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), p.text_secondary)
        .size()
        .x;
    let preferred = full.min(DROPDOWN_WIDTH);
    let width = fitted_width(ui, preferred, FIELD_MIN_WIDTH.min(preferred));
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::text::TextFormat::simple(font, p.text_secondary),
    );
    job.wrap = egui::text::TextWrapping {
        max_width: width.max(0.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('\u{2026}'),
    };
    let galley = ui.fonts(|f| f.layout_job(job));
    // Exactly the width it was given, like every control that gives way in
    // a setting row (the cut text may be a little narrower): the row's
    // measure of its controls must not move with the cut.
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, galley.size().y), egui::Sense::hover());
    let elided = galley.elided;
    if ui.is_rect_visible(rect) {
        let at = egui::pos2(rect.right() - galley.size().x, rect.top());
        ui.painter().galley(at, galley, p.text_secondary);
    }
    if elided {
        response.on_hover_text(text)
    } else {
        response
    }
}

/// Room left of a search box's text for its magnifier.
const SEARCH_ICON_ROOM: f32 = space::S + 16.0 + space::S;

/// A page's search box, with the stable `id` that Ctrl+F focuses:
/// `SEARCH_WIDTH` wide (or the width left, when less), as tall as a button,
/// with a magnifier on its left and `hint` while empty.
pub fn search_box(ui: &mut Ui, id: egui::Id, text: &mut String, hint: &str) -> Response {
    let p = current_palette(ui.ctx());
    let width = SEARCH_WIDTH.min(ui.available_width());
    // egui never wraps a one-line hint, it only clips it: a hint longer
    // than the box is cut here, with an ellipsis.
    let mut job = egui::text::LayoutJob::single_section(
        hint.to_owned(),
        egui::text::TextFormat::simple(
            egui::FontId::proportional(text_size::BODY),
            egui::Color32::PLACEHOLDER,
        ),
    );
    job.wrap = egui::text::TextWrapping {
        max_width: (width - SEARCH_ICON_ROOM - FIELD_MARGIN.right).max(0.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('\u{2026}'),
    };
    let hint_galley = ui.fonts(|f| f.layout_job(job));
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .font(egui::FontId::proportional(text_size::BODY))
        .hint_text(egui::WidgetText::Galley(hint_galley))
        .margin(Margin {
            left: SEARCH_ICON_ROOM,
            ..FIELD_MARGIN
        })
        .vertical_align(Align::Center)
        .desired_width((width - SEARCH_ICON_ROOM - FIELD_MARGIN.right).max(0.0))
        .min_size(vec2(width, BUTTON_HEIGHT));
    let mut response = ui.add(edit);
    // egui answers with the text's rect, inside the margin: the box is the
    // rect around it.
    response.rect += Margin {
        left: SEARCH_ICON_ROOM,
        ..FIELD_MARGIN
    };
    if ui.is_rect_visible(response.rect) {
        if let Some(icon) = icon_text(ui.ctx(), Icon::Search, text_size::BODY) {
            let galley = egui::WidgetText::from(icon.color(p.text_secondary)).into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::TextStyle::Button,
            );
            let at = egui::pos2(
                response.rect.left() + space::S + (16.0 - galley.size().x) / 2.0,
                response.rect.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(at, galley, p.text_secondary);
        }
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

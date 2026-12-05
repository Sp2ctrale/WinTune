//! Small interactive controls: toggle, pill, segmented choice, disclosure and
//! the action button. They return `Response`s or values and never act.

use egui::{
    pos2, vec2, Align2, Color32, CursorIcon, FontId, Galley, Id, Rect, Response, RichText,
    Rounding, Sense, Shape, Stroke, Ui, WidgetInfo, WidgetType,
};
use std::sync::Arc;

use super::{current_palette, radius, space, text_size, Palette};

/// Height of the buttons of the page header and the action bar.
pub const BUTTON_HEIGHT: f32 = 32.0;

/// The page's main action: accent fill.
pub fn primary_button(p: &Palette, text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).size(text_size::BODY).color(p.on_accent))
        .fill(p.accent)
        .min_size(vec2(0.0, BUTTON_HEIGHT))
}

/// A page button that is not the main action.
pub fn secondary_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).size(text_size::BODY)).min_size(vec2(0.0, BUTTON_HEIGHT))
}

/// Windows 11 style on/off switch, 40x20, accent when on.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    toggle_enabled(ui, on, None)
}

/// A toggle that, given a reason, is greyed out, ignores clicks, never
/// changes `on` and shows the reason on hover.
pub fn toggle_enabled(ui: &mut Ui, on: &mut bool, disabled_reason: Option<&str>) -> Response {
    let p = current_palette(ui.ctx());
    let enabled = disabled_reason.is_none();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(vec2(40.0, 20.0), sense);
    if enabled && response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if let Some(reason) = disabled_reason {
        response = response.on_hover_text(reason);
    } else {
        response = response.on_hover_cursor(CursorIcon::PointingHand);
    }
    let value = *on;
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, enabled, value, ""));

    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool_responsive(response.id, value);
        let hovered = enabled && response.hovered();
        let (fill, stroke, knob_off, knob_on) = if !enabled {
            (
                if value { p.text_disabled } else { p.control },
                Stroke::new(1.0_f32, if value { p.text_disabled } else { p.border }),
                p.text_disabled,
                p.on_accent,
            )
        } else if value {
            let f = if hovered { p.accent_hover } else { p.accent };
            (f, Stroke::new(1.0_f32, f), p.on_accent, p.on_accent)
        } else {
            (
                if hovered { p.surface_hover } else { p.control },
                Stroke::new(1.0_f32, p.text_secondary),
                p.text_secondary,
                p.on_accent,
            )
        };
        let painter = ui.painter();
        painter.rect(rect, Rounding::same(rect.height() / 2.0), fill, stroke);
        // The knob grows slightly while on, as in Windows.
        let knob_r = 5.0 + t;
        let x = egui::lerp((rect.left() + 10.0)..=(rect.right() - 10.0), t);
        painter.circle_filled(
            pos2(x, rect.center().y),
            knob_r,
            knob_off.lerp_to_gamma(knob_on, t),
        );
    }
    response
}

/// Width of a `slider`'s track when its row has room.
pub const SLIDER_WIDTH: f32 = 160.0;
/// Least width a `slider`'s track shrinks to in a crowded setting row.
pub const SLIDER_MIN_WIDTH: f32 = 100.0;

/// Paints a Windows 11 slider over the track egui laid out (and left
/// invisible): a 4 pt rail, the part left of the knob in accent, and a
/// round knob with an accent center that grows under the pointer.
fn paint_slider(ui: &Ui, response: &Response, fraction: f32, enabled: bool) {
    let rect = response.rect;
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = current_palette(ui.ctx());
    // egui maps the pointer over the track shrunk by this radius.
    let reach = rect.x_range().shrink(rect.height() / 2.5);
    let x = egui::lerp(reach, fraction.clamp(0.0, 1.0));
    let y = rect.center().y;
    let rail = Rect::from_min_max(pos2(rect.left(), y - 2.0), pos2(rect.right(), y + 2.0));
    let (fill, rail_color) = if enabled {
        (p.accent, p.text_disabled)
    } else {
        (p.text_disabled, p.border)
    };
    let painter = ui.painter();
    painter.rect_filled(rail, Rounding::same(2.0), rail_color);
    let filled = Rect::from_min_max(rail.min, pos2(x, rail.max.y));
    painter.rect_filled(filled, Rounding::same(2.0), fill);
    painter.circle(pos2(x, y), 10.0, p.surface, Stroke::new(1.0_f32, p.border));
    let hot = enabled && (response.hovered() || response.dragged());
    painter.circle_filled(pos2(x, y), if hot { 7.0 } else { 5.0 }, fill);
    if enabled && response.has_focus() {
        painter.circle_stroke(pos2(x, y), 12.0, Stroke::new(2.0_f32, p.accent));
    }
}

/// A horizontal slider over `(min, max, step)`, with `label` (the value as
/// the page words it) right of the track. The knob moves a copy clamped into
/// the span and rounded to the steps, so a value outside the span or off its
/// steps stays until the user moves the knob:
/// `*value` changes only when the returned response `changed()`. Given a
/// reason, it is greyed out, ignores input and shows the reason on hover.
pub fn slider(
    ui: &mut Ui,
    value: &mut u32,
    spec: (u32, u32, u32),
    label: &str,
    disabled_reason: Option<&str>,
) -> Response {
    let (min, max, step) = spec;
    let enabled = disabled_reason.is_none();
    // Start egui on the value already rounded to its steps (the rounding of
    // its own `set_value`), so its snap is a no-op and `changed()` only
    // reports a real move.
    let step = step.max(1);
    let clamped = (*value).clamp(min, max);
    let mut local =
        (min + ((clamped - min) as f64 / f64::from(step)).round() as u32 * step).min(max);
    let width = super::surfaces::fitted_width(ui, SLIDER_WIDTH, SLIDER_MIN_WIDTH);
    let track_ui = |ui: &mut Ui, local: &mut u32| {
        ui.spacing_mut().slider_width = width;
        // egui only lays the track out and handles input; `paint_slider`
        // draws it.
        let v = ui.visuals_mut();
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.noninteractive,
        ] {
            w.bg_fill = Color32::TRANSPARENT;
            w.fg_stroke = Stroke::NONE;
        }
        v.selection.stroke = Stroke::NONE;
        let slider = egui::Slider::new(local, min..=max)
            .show_value(false)
            .trailing_fill(false)
            .step_by(f64::from(step.max(1)));
        let r = ui.add_enabled(enabled, slider);
        let span = (max - min).max(1) as f32;
        paint_slider(ui, &r, (*local - min) as f32 / span, enabled);
        r
    };
    let track = |ui: &mut Ui, local: &mut u32| {
        // Its own scope, so the invisible visuals never reach the label.
        ui.scope(|ui| track_ui(ui, local)).inner
    };
    let text = |ui: &mut Ui| {
        ui.add_enabled(
            enabled,
            egui::Label::new(RichText::new(label).size(text_size::BODY)),
        );
    };
    // The track first, then its label, in either direction of the parent;
    // a gap on the label's far side keeps it off the next control.
    let mut response = ui
        .scope(|ui| {
            if ui.layout().prefer_right_to_left() {
                ui.add_space(space::S);
                text(ui);
                track(ui, &mut local)
            } else {
                let r = track(ui, &mut local);
                text(ui);
                ui.add_space(space::S);
                r
            }
        })
        .inner;
    // A press on the track counts as a move, even onto the clamped value.
    let moved = response.changed() || (enabled && response.interact_pointer_pos().is_some());
    if moved && local != *value {
        *value = local;
        response.mark_changed();
    }
    if let Some(reason) = disabled_reason {
        response = response.on_disabled_hover_text(reason);
    }
    response
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PillKind {
    Success,
    Warning,
    Accent,
    Neutral,
    Danger,
}

/// The palette color a status kind is drawn in.
fn kind_color(p: &Palette, kind: PillKind) -> Color32 {
    match kind {
        PillKind::Success => p.success,
        PillKind::Warning => p.warning,
        PillKind::Accent => p.accent,
        PillKind::Neutral => p.neutral,
        PillKind::Danger => p.danger,
    }
}

/// Small status label with a soft tinted background.
pub fn pill(ui: &mut Ui, text: &str, kind: PillKind) -> Response {
    let p = current_palette(ui.ctx());
    let color = kind_color(p, kind);
    // Grey text on a grey tint is too faint: neutral pills write in the
    // secondary text color.
    let text_color = if kind == PillKind::Neutral {
        p.text_secondary
    } else {
        color
    };
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        FontId::proportional(text_size::SECONDARY),
        text_color,
    );
    let size = galley.size() + vec2(2.0 * space::S, 2.0 * space::XS - 2.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(
            rect,
            Rounding::same(radius::CONTROL),
            color.gamma_multiply(0.14),
            Stroke::NONE,
        );
        painter.galley(rect.center() - galley.size() / 2.0, galley, text_color);
    }
    response
}

/// An 8 px status dot in a 16x16 slot: filled with the kind's color, or a
/// 1.5 px ring in the secondary text color when `kind` is `None` (not
/// applied). `hover` is the hover text.
pub fn status_dot(ui: &mut Ui, kind: Option<PillKind>, hover: Option<&str>) -> Response {
    let p = current_palette(ui.ctx());
    let (rect, mut response) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        match kind {
            Some(kind) => {
                let color = kind_color(p, kind);
                painter.circle_filled(rect.center(), 4.0, color);
            }
            None => {
                painter.circle_stroke(rect.center(), 3.25, Stroke::new(1.5_f32, p.text_secondary));
            }
        }
    }
    if let Some(text) = hover {
        response = response.on_hover_text(text);
    }
    response
}

/// Joined buttons of which exactly one is selected. The response reports
/// `changed()` when the user picked another option.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    value: &mut T,
    options: &[(T, &str)],
) -> Response {
    let p = current_palette(ui.ctx());
    let font = FontId::proportional(text_size::BODY);
    let galleys: Vec<_> = options
        .iter()
        .map(|(_, label)| {
            ui.painter()
                .layout_no_wrap((*label).to_owned(), font.clone(), p.text)
        })
        .collect();
    let widths: Vec<f32> = galleys
        .iter()
        .map(|g| g.size().x + 2.0 * space::L)
        .collect();
    let height = 32.0;
    let total = widths.iter().sum::<f32>() + 2.0;
    let (rect, mut response) = ui.allocate_exact_size(vec2(total, height), Sense::hover());

    // Interact first (pointer input), then paint with the updated value.
    let mut x = rect.left() + 1.0;
    let mut cells = Vec::with_capacity(options.len());
    for (i, w) in widths.iter().enumerate() {
        let cell = egui::Rect::from_min_size(pos2(x, rect.top() + 1.0), vec2(*w, height - 2.0));
        let r = ui
            .interact(cell, response.id.with(i), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if r.clicked() && *value != options[i].0 {
            *value = options[i].0;
            response.mark_changed();
        }
        let selected = *value == options[i].0;
        let label = options[i].1;
        r.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, selected, label));
        cells.push((cell, r.hovered(), r.has_focus()));
        x += w;
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(
            rect,
            Rounding::same(radius::CONTROL),
            p.control,
            Stroke::new(1.0_f32, p.border),
        );
        for (i, ((cell, hovered, focused), galley)) in cells.into_iter().zip(galleys).enumerate() {
            let selected = *value == options[i].0;
            let (fill, text) = if selected {
                (Some(p.accent), p.on_accent)
            } else if hovered {
                (Some(p.surface_hover), p.text)
            } else {
                (None, p.text)
            };
            if let Some(fill) = fill {
                painter.rect_filled(cell, Rounding::same(radius::CONTROL - 1.0), fill);
            }
            painter.galley(cell.center() - galley.size() / 2.0, galley, text);
            if focused {
                painter.rect_stroke(
                    cell,
                    Rounding::same(radius::CONTROL - 1.0),
                    Stroke::new(2.0_f32, p.accent),
                );
            }
        }
    }
    response
}

/// Collapsible block: a clickable header with a chevron and, when open, the
/// body. Open state is remembered under `id_salt`.
pub fn disclosure<R>(
    ui: &mut Ui,
    id_salt: &str,
    title: &str,
    default_open: bool,
    body: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let p = current_palette(ui.ctx());
    let id: Id = ui.make_persistent_id(("kit_disclosure", id_salt));
    let mut open = ui
        .ctx()
        .data_mut(|d| d.get_persisted::<bool>(id))
        .unwrap_or(default_open);

    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
    if response.clicked() {
        open = !open;
        ui.ctx().data_mut(|d| d.insert_persisted(id, open));
    }
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::CollapsingHeader, true, title));
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool_responsive(id, open);
        let painter = ui.painter();
        if response.hovered() {
            painter.rect_filled(rect, Rounding::same(radius::CONTROL), p.surface_hover);
        }
        if response.has_focus() {
            painter.rect_stroke(
                rect,
                Rounding::same(radius::CONTROL),
                Stroke::new(2.0_f32, p.accent),
            );
        }
        // Chevron: points right when closed, down when open.
        let c = pos2(rect.left() + space::M + 4.0, rect.center().y);
        let a = egui::lerp(-std::f32::consts::FRAC_PI_2..=0.0, t);
        let rot = |dx: f32, dy: f32| {
            let (s, co) = a.sin_cos();
            pos2(c.x + dx * co - dy * s, c.y + dx * s + dy * co)
        };
        painter.add(Shape::line(
            vec![rot(-4.0, -2.0), rot(0.0, 2.0), rot(4.0, -2.0)],
            Stroke::new(1.5_f32, p.text_secondary),
        ));
        painter.text(
            pos2(rect.left() + space::XL + space::S, rect.center().y),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(text_size::BODY),
            p.text,
        );
    }
    if open {
        Some(
            ui.indent(id, |ui| {
                ui.add_space(space::XS);
                body(ui)
            })
            .inner,
        )
    } else {
        None
    }
}

/// One entry of an `overflow_menu`.
pub struct MenuItem<'a> {
    pub label: &'a str,
    pub enabled: bool,
    /// Shown on hover when the item is disabled.
    pub disabled_hint: Option<&'a str>,
}

/// Size of the `…` button of an `overflow_menu`.
pub const OVERFLOW_BUTTON: egui::Vec2 = egui::vec2(28.0, 28.0);

/// The empty place of an `overflow_menu`, for a setting row that has
/// nothing in it: the `…` column stays in the same place on every row.
/// It is only space: no widget answers there. A row that has a menu
/// reserves the slot first (so it sits at the far right), adds its control,
/// then draws the menu into the slot with `overflow_menu_in`: the keyboard
/// then reaches the control before the `…`, in reading order.
pub fn overflow_slot(ui: &mut Ui) -> Rect {
    ui.allocate_space(OVERFLOW_BUTTON).1
}

/// `overflow_menu` drawn in a `slot` reserved earlier by `overflow_slot`.
pub fn overflow_menu_in(
    ui: &mut Ui,
    slot: Rect,
    id_salt: &str,
    tooltip: &str,
    label: &str,
    items: &[MenuItem<'_>],
) -> Option<usize> {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(slot)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    overflow_menu(&mut child, id_salt, tooltip, label, items)
}

/// Draws one menu entry and says whether the user clicked it. A disabled
/// entry is greyed out, shows its hint on hover and never reports a click.
/// Shared by `overflow_menu` and `dropdown`.
pub(super) fn menu_item_clicked(ui: &mut Ui, item: &MenuItem<'_>) -> bool {
    let text = RichText::new(item.label).size(text_size::BODY);
    let button = egui::Button::new(text).frame(false);
    let mut r = ui.add_enabled(item.enabled, button);
    if !item.enabled {
        if let Some(hint) = item.disabled_hint {
            r = r.on_disabled_hover_text(hint);
        }
    }
    item.enabled && r.clicked()
}

/// A small `…` button that opens a popup with one entry per item. `tooltip`
/// is the visible hover text; `label` is the accessible name of the button
/// (for example to say which row it belongs to). Returns the index of the
/// enabled item the user clicked; a disabled item never returns.
pub fn overflow_menu(
    ui: &mut Ui,
    id_salt: &str,
    tooltip: &str,
    label: &str,
    items: &[MenuItem<'_>],
) -> Option<usize> {
    let p = current_palette(ui.ctx());
    let popup_id = ui.make_persistent_id(("kit_overflow_menu", id_salt));
    let (rect, response) = ui.allocate_exact_size(OVERFLOW_BUTTON, Sense::click());
    let response = response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tooltip);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    if response.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    if ui.is_rect_visible(rect) {
        let open = ui.memory(|m| m.is_popup_open(popup_id));
        let painter = ui.painter();
        if response.hovered() || open {
            painter.rect_filled(rect, Rounding::same(radius::CONTROL), p.surface_hover);
        }
        if response.has_focus() {
            painter.rect_stroke(
                rect,
                Rounding::same(radius::CONTROL),
                Stroke::new(2.0_f32, p.accent),
            );
        }
        match super::icons::icon_text(ui.ctx(), super::Icon::More, text_size::BODY) {
            Some(icon) => {
                let galley = egui::WidgetText::from(icon.color(p.text)).into_galley(
                    ui,
                    Some(egui::TextWrapMode::Extend),
                    f32::INFINITY,
                    egui::TextStyle::Button,
                );
                painter.galley(rect.center() - galley.size() / 2.0, galley, p.text);
            }
            None => {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "\u{2026}",
                    FontId::proportional(text_size::BODY),
                    p.text,
                );
            }
        }
    }

    let mut picked = None;
    egui::popup_below_widget(
        ui,
        popup_id,
        &response,
        egui::PopupCloseBehavior::CloseOnClick,
        |ui| {
            ui.set_min_width(160.0);
            for (i, item) in items.iter().enumerate() {
                if menu_item_clicked(ui, item) {
                    picked = Some(i);
                }
            }
        },
    );
    picked
}

/// Text button used by banners and empty states. `primary` draws it with the
/// accent fill.
pub(super) fn action_button(ui: &mut Ui, text: &str, primary: bool) -> Response {
    let galley = action_button_galley(ui, text, primary);
    let size = vec2(galley.size().x + 2.0 * space::L, 32.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    paint_action_button(ui, rect, response, text, primary, galley)
}

/// The width an `action_button` showing `text` takes.
pub(super) fn action_button_width(ui: &Ui, text: &str) -> f32 {
    action_button_galley(ui, text, false).size().x + 2.0 * space::L
}

/// `action_button` with a stable id, so callers can ask whether it has
/// focus, and at least `min_width` wide.
pub(super) fn action_button_with_id(
    ui: &mut Ui,
    id: Id,
    text: &str,
    primary: bool,
    min_width: f32,
) -> Response {
    let galley = action_button_galley(ui, text, primary);
    let size = vec2((galley.size().x + 2.0 * space::L).max(min_width), 32.0);
    let (_, rect) = ui.allocate_space(size);
    let response = ui.interact(rect, id, Sense::click());
    paint_action_button(ui, rect, response, text, primary, galley)
}

fn action_button_galley(ui: &Ui, text: &str, primary: bool) -> Arc<Galley> {
    let p = current_palette(ui.ctx());
    let color = if primary { p.on_accent } else { p.text };
    ui.painter().layout_no_wrap(
        text.to_owned(),
        FontId::proportional(text_size::BODY),
        color,
    )
}

fn paint_action_button(
    ui: &Ui,
    rect: Rect,
    response: Response,
    text: &str,
    primary: bool,
    galley: Arc<Galley>,
) -> Response {
    let p = current_palette(ui.ctx());
    let (fill_rest, fill_hover, stroke, text_color) = if primary {
        (p.accent, p.accent_hover, Stroke::NONE, p.on_accent)
    } else {
        (
            p.control,
            p.surface_hover,
            Stroke::new(1.0_f32, p.border),
            p.text,
        )
    };
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, text));
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() {
            fill_hover
        } else {
            fill_rest
        };
        let painter = ui.painter();
        painter.rect(rect, Rounding::same(radius::CONTROL), fill, stroke);
        if response.has_focus() {
            painter.rect_stroke(
                rect.expand(1.0),
                Rounding::same(radius::CONTROL),
                Stroke::new(2.0_f32, p.accent),
            );
        }
        painter.galley(rect.center() - galley.size() / 2.0, galley, text_color);
    }
    response
}

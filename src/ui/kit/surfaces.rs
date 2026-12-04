//! Containers: card, section, setting row, banner and empty state.

use egui::{
    pos2, vec2, Align, CursorIcon, FontFamily, FontId, Frame, Id, Layout, Margin, Response,
    RichText, Rounding, Sense, Stroke, Ui, WidgetInfo, WidgetType,
};

use super::controls::{action_button, BUTTON_HEIGHT};
use super::fonts::{semibold, ICONS};
use super::icons::{glyph, icon_text, icons_available};
use super::{current_palette, radius, space, text_size, Icon};

/// Runs `leading` on the left and `trailing` right-aligned on the same row,
/// at least `height` tall. Returns the trailing result.
pub(super) fn split_row<R>(
    ui: &mut Ui,
    height: f32,
    trailing: impl FnOnce(&mut Ui) -> R,
    leading: impl FnOnce(&mut Ui),
) -> R {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        vec2(width, height),
        Layout::right_to_left(Align::Center),
        |ui| {
            let result = trailing(ui);
            ui.with_layout(Layout::left_to_right(Align::Center), leading);
            result
        },
    )
    .inner
}

/// White rounded panel with a hairline border.
pub fn card<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    let p = current_palette(ui.ctx());
    let inner_width = ui.available_width() - 2.0 * space::L - 2.0;
    Frame::none()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .rounding(Rounding::same(radius::CARD))
        .inner_margin(Margin::symmetric(space::L, space::S))
        .show(ui, |ui| {
            ui.set_width(inner_width.max(0.0));
            body(ui)
        })
        .inner
}

/// A semibold section title, as `section` draws it.
pub fn section_title(ui: &mut Ui, title: &str) {
    let p = current_palette(ui.ctx());
    ui.label(
        RichText::new(title)
            .font(semibold(ui.ctx(), text_size::SECTION))
            .color(p.text),
    );
}

fn section_card<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(space::S);
    let result = card(ui, body);
    ui.add_space(space::L);
    result
}

/// A semibold title above a card.
pub fn section<R>(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui) -> R) -> R {
    section_title(ui, title);
    section_card(ui, body)
}

/// `section` with an action on the title line: `action` is laid out
/// right-to-left at the far right, the title on the left.
pub fn section_with_action<R>(
    ui: &mut Ui,
    title: &str,
    action: impl FnOnce(&mut Ui),
    body: impl FnOnce(&mut Ui) -> R,
) -> R {
    split_row(ui, BUTTON_HEIGHT, action, |ui| section_title(ui, title));
    section_card(ui, body)
}

/// Least width a setting row keeps for its title and description: the
/// controls on its right shrink first (see `fitted_width`).
pub const TITLE_MIN_WIDTH: f32 = 200.0;
/// Least height of a setting row.
const ROW_MIN_HEIGHT: f32 = 48.0;

/// What a setting row measured on its last frame, so this frame can share
/// its width and center its two sides.
///
/// Convergence: the shrinkable controls take exactly `preferred - factor *
/// (preferred - min)`, so from `natural` and `slack` this frame knows the
/// width the controls will take, hence the text's width (linear in the row
/// width and the controls' width) and the text's height, before laying
/// anything out. A row whose controls did not change is therefore laid out
/// right the first time; a change of its controls costs one extra frame,
/// and a row that still disagrees with itself after that never asks for
/// another (`misses`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct RowFit {
    /// Width the trailing controls take at their preferred sizes.
    natural: f32,
    /// How much narrower they can get, summed over the shrinkable ones.
    slack: f32,
    /// The squeeze factor used on that frame.
    factor: f32,
    /// The row's width on that frame.
    width: f32,
    /// The width the text block had on that frame.
    text_width: f32,
    /// Frames in a row whose controls did not match the previous frame.
    misses: u8,
}

/// Height of a setting row's text block when `width` wide.
fn text_block_height(
    ui: &Ui,
    title: &str,
    description: Option<&str>,
    note: Option<&str>,
    width: f32,
) -> f32 {
    let line = |text: &str, size: f32| {
        ui.fonts(|f| {
            f.layout(
                text.to_owned(),
                FontId::proportional(size),
                egui::Color32::PLACEHOLDER,
                width.max(1.0),
            )
        })
        .size()
        .y
    };
    let mut height = line(title, text_size::BODY);
    for text in [description, note].into_iter().flatten() {
        height += TEXT_LINE_GAP + line(text, text_size::SECONDARY);
    }
    height
}

/// Gap between the lines of a setting row's text block.
const TEXT_LINE_GAP: f32 = 2.0;

/// The squeeze of the setting row being laid out: how far (0 = not at all,
/// 1 = to their least width) its shrinkable controls give way, and the
/// slack they reported.
#[derive(Clone, Copy, Debug, Default)]
struct Squeeze {
    factor: f32,
    slack: f32,
}

fn squeeze_id() -> Id {
    Id::new("kit_setting_row_squeeze")
}

/// Width of a control that may give way inside a setting row: `preferred`,
/// or less, down to `min`, when the row lacks room for its title. Outside a
/// setting row it is always `preferred`.
pub(super) fn fitted_width(ui: &Ui, preferred: f32, min: f32) -> f32 {
    let slack = (preferred - min).max(0.0);
    ui.ctx().data_mut(
        |d| match d.get_temp_mut_or_default::<Option<Squeeze>>(squeeze_id()) {
            Some(s) => {
                s.slack += slack;
                preferred - s.factor * slack
            }
            None => preferred,
        },
    )
}

/// One line of a settings card: icon, title and description on the left, a
/// control on the right.
pub struct SettingRow<'a> {
    pub icon: Option<Icon>,
    pub title: &'a str,
    pub description: Option<&'a str>,
    /// A tooltip for the whole row, not only its control.
    pub hover: Option<&'a str>,
}

impl SettingRow<'_> {
    /// `trailing` is laid out right-to-left: the first widget it adds sits at
    /// the far right edge.
    pub fn show<R>(self, ui: &mut Ui, trailing: impl FnOnce(&mut Ui) -> R) -> R {
        self.show_inner(ui, None, trailing)
    }

    /// `show`, plus one more line of small secondary text under the
    /// description (`note`), with its own hover text (`note_hover`).
    pub fn show_with_note<R>(
        self,
        ui: &mut Ui,
        note: &str,
        note_hover: &str,
        trailing: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        self.show_inner(ui, Some((note, note_hover)), trailing)
    }

    fn show_inner<R>(
        self,
        ui: &mut Ui,
        note: Option<(&str, &str)>,
        trailing: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        let p = current_palette(ui.ctx());
        let ctx = ui.ctx().clone();
        // Keyed by the row's place in its parent, never by its text: two
        // rows that read the same must not share a measure.
        let fit_id = ui.next_auto_id().with("kit_setting_row");
        let fit = ctx.data(|d| d.get_temp::<RowFit>(fit_id));
        let width = ui.available_width();
        let icon = self.icon.and_then(|i| icon_text(&ctx, i, 20.0));
        let icon_room = if icon.is_some() {
            20.0 + space::S + ui.spacing().item_spacing.x
        } else {
            0.0
        };
        // The title keeps TITLE_MIN_WIDTH; the controls share the rest and
        // shrink (as far as they can) when they would need more.
        let budget = (width - icon_room - TITLE_MIN_WIDTH - space::L).max(0.0);
        let factor = match fit {
            Some(f) if f.natural > budget && f.slack > 0.0 => {
                ((f.natural - budget) / f.slack).clamp(0.0, 1.0)
            }
            _ => 0.0,
        };
        // The text's width this frame, from last frame's: it moves with the
        // row's width and against the controls' width.
        let note_text = note.map(|(text, _)| text);
        let text_height = fit.map(|f| {
            let controls_then = f.natural - f.factor * f.slack;
            let controls_now = f.natural - factor * f.slack;
            let text_width = f.text_width + (width - f.width) + (controls_then - controls_now);
            text_block_height(ui, self.title, self.description, note_text, text_width)
        });
        // Both sides are centered on the taller of the row and the text.
        let height = text_height.map_or(ROW_MIN_HEIGHT, |h| {
            (h + 2.0 * space::XS).max(ROW_MIN_HEIGHT)
        });

        let mut trailing_width = 0.0;
        let mut text_width = 0.0;
        let mut slack = 0.0;
        let inner = ui.allocate_ui_with_layout(
            vec2(width, height),
            Layout::right_to_left(Align::Center),
            |ui| {
                ctx.data_mut(|d| {
                    d.insert_temp::<Option<Squeeze>>(
                        squeeze_id(),
                        Some(Squeeze { factor, slack: 0.0 }),
                    )
                });
                let scope = ui.scope(trailing);
                let squeeze = ctx.data_mut(|d| {
                    d.remove_temp::<Option<Squeeze>>(squeeze_id())
                        .flatten()
                        .unwrap_or_default()
                });
                slack = squeeze.slack;
                trailing_width = scope.response.rect.width();
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if let Some(icon) = icon {
                        ui.label(icon.color(p.text));
                        ui.add_space(space::S);
                    }
                    text_width = ui.available_width();
                    // Without a measure yet, the text starts at the top.
                    let block = vec2(text_width, text_height.unwrap_or(height));
                    ui.allocate_ui_with_layout(block, Layout::top_down(Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = TEXT_LINE_GAP;
                        ui.label(
                            RichText::new(self.title)
                                .size(text_size::BODY)
                                .color(p.text),
                        );
                        if let Some(d) = self.description {
                            ui.label(
                                RichText::new(d)
                                    .size(text_size::SECONDARY)
                                    .color(p.text_secondary),
                            );
                        }
                        if let Some((text, hover)) = note {
                            ui.label(
                                RichText::new(text)
                                    .size(text_size::SECONDARY)
                                    .color(p.text_secondary),
                            )
                            .on_hover_text(hover);
                        }
                    });
                });
                scope.inner
            },
        );
        // Settled when the controls are what last frame said: then this
        // frame's layout was already right. Otherwise one more frame puts
        // it right, and it is asked for once per change (`misses`).
        let natural = trailing_width + factor * slack;
        let settled =
            fit.is_some_and(|f| (f.natural - natural).abs() < 0.5 && (f.slack - slack).abs() < 0.5);
        let misses = match fit {
            Some(f) if !settled => f.misses.saturating_add(1),
            None => 1,
            _ => 0,
        };
        let measured = RowFit {
            natural,
            slack,
            factor,
            width,
            text_width,
            misses,
        };
        if fit != Some(measured) {
            ctx.data_mut(|d| d.insert_temp(fit_id, measured));
        }
        if misses == 1 {
            ctx.request_repaint();
        }
        let row = inner.response.rect;
        if let Some(hover) = self.hover {
            let id = ui
                .id()
                .with(("setting_row_hover", self.title, row.min.y as i32));
            ui.interact(row, id, Sense::hover()).on_hover_text(hover);
        }
        inner.inner
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerKind {
    Info,
    Warning,
    Error,
}

/// Full-width message with a tinted background. Returns true when the
/// optional action button was clicked.
pub fn banner(ui: &mut Ui, kind: BannerKind, text: &str, action: Option<&str>) -> bool {
    let p = current_palette(ui.ctx());
    let (color, icon) = match kind {
        BannerKind::Info => (p.accent, Icon::Info),
        BannerKind::Warning => (p.warning, Icon::Warning),
        BannerKind::Error => (p.danger, Icon::Error),
    };
    let inner_width = ui.available_width() - 2.0 * space::M - 2.0;
    let mut clicked = false;
    Frame::none()
        .fill(color.gamma_multiply(0.12))
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.4)))
        .rounding(Rounding::same(radius::CARD))
        .inner_margin(Margin::symmetric(space::M, space::S))
        .show(ui, |ui| {
            ui.set_width(inner_width.max(0.0));
            clicked = split_row(
                ui,
                32.0,
                |ui| action.is_some_and(|a| action_button(ui, a, false).clicked()),
                |ui| {
                    if let Some(i) = icon_text(ui.ctx(), icon, 18.0) {
                        ui.label(i.color(color));
                        ui.add_space(space::S);
                    }
                    ui.add(
                        egui::Label::new(RichText::new(text).size(text_size::BODY).color(p.text))
                            .wrap(),
                    );
                },
            );
        });
    ui.add_space(space::S);
    clicked
}

const TILE_HEIGHT: f32 = 88.0;

/// A clickable card (Home's module cards): icon, title and a status line.
/// It only senses clicks while `enabled`; when disabled the text is dimmed
/// and `disabled_hint` shows on hover.
pub fn tile(
    ui: &mut Ui,
    icon: Icon,
    title: &str,
    status: &str,
    enabled: bool,
    disabled_hint: Option<&str>,
) -> Response {
    let p = current_palette(ui.ctx());
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), TILE_HEIGHT), sense);
    let response = if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else if let Some(hint) = disabled_hint {
        response.on_hover_text(hint)
    } else {
        response
    };
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, title));
    if ui.is_rect_visible(rect) {
        let fill = if enabled && response.hovered() {
            p.surface_hover
        } else {
            p.surface
        };
        let (title_color, status_color) = if enabled {
            (p.text, p.text_secondary)
        } else {
            (p.text_disabled, p.text_disabled)
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            Rounding::same(radius::CARD),
            fill,
            Stroke::new(1.0_f32, p.border),
        );
        if enabled && response.has_focus() {
            painter.rect_stroke(
                rect.expand(1.0),
                Rounding::same(radius::CARD),
                Stroke::new(2.0_f32, p.accent),
            );
        }
        let mut x = rect.left() + space::L;
        if icons_available(ui.ctx()) {
            let galley = painter.layout_no_wrap(
                glyph(icon).to_string(),
                FontId::new(24.0, FontFamily::Name(ICONS.into())),
                title_color,
            );
            painter.galley(
                pos2(x, rect.center().y - galley.size().y / 2.0),
                galley,
                title_color,
            );
            x += 24.0 + space::M;
        }
        let title_galley = painter.layout_no_wrap(
            title.to_owned(),
            semibold(ui.ctx(), text_size::BODY),
            title_color,
        );
        let status_galley = painter.layout_no_wrap(
            status.to_owned(),
            FontId::proportional(text_size::SECONDARY),
            status_color,
        );
        let total = title_galley.size().y + 2.0 + status_galley.size().y;
        let top = rect.center().y - total / 2.0;
        let status_y = top + title_galley.size().y + 2.0;
        painter.galley(pos2(x, top), title_galley, title_color);
        painter.galley(pos2(x, status_y), status_galley, status_color);
    }
    response
}

/// Centered placeholder for an empty list. Returns true when the optional
/// action button was clicked.
pub fn empty_state(ui: &mut Ui, icon: Icon, text: &str, action: Option<&str>) -> bool {
    let p = current_palette(ui.ctx());
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        ui.add_space(space::XXL);
        if let Some(i) = icon_text(ui.ctx(), icon, 36.0) {
            ui.label(i.color(p.text_secondary));
            ui.add_space(space::S);
        }
        ui.label(
            RichText::new(text)
                .size(text_size::BODY)
                .color(p.text_secondary),
        );
        if let Some(a) = action {
            ui.add_space(space::M);
            clicked = action_button(ui, a, true).clicked();
        }
        ui.add_space(space::XXL);
    });
    clicked
}

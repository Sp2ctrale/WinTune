//! Navigation sidebar and page header, after the Windows 11 Settings app.
//! They return values (the selection changed) and never act.

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    pos2, vec2, Align, CursorIcon, FontFamily, FontId, Frame, Id, Layout, Margin, Rect, RichText,
    Rounding, ScrollArea, Sense, Stroke, Ui, WidgetInfo, WidgetType,
};

use super::fonts::semibold;
use super::fonts::ICONS;
use super::icons::{glyph, icon_text, icons_available};
use super::surfaces::split_row;
use super::{current_palette, radius, space, text_size, Icon};

/// Sidebar width in a window at least `NARROW_BELOW` wide.
const NAV_WIDTH: f32 = 260.0;
/// Sidebar width in a narrower window, which leaves the page more room.
const NAV_WIDTH_NARROW: f32 = 232.0;
/// Window width under which the sidebar narrows.
const NARROW_BELOW: f32 = 1000.0;
const ITEM_HEIGHT: f32 = 40.0;
/// Height of the page header's actions when they get a row of their own.
const BUTTON_ROW: f32 = 32.0;
/// Gap between a nav label and its count badge.
const BADGE_GAP: f32 = space::S;

/// The sidebar width for a window `window_width` wide.
pub fn nav_width(window_width: f32) -> f32 {
    if window_width < NARROW_BELOW {
        NAV_WIDTH_NARROW
    } else {
        NAV_WIDTH
    }
}

pub struct NavItem<'a, K> {
    pub key: K,
    pub icon: Icon,
    pub label: &'a str,
    pub badge: Option<usize>,
    pub enabled: bool,
    /// Shown on hover while the item is disabled; `None` shows nothing.
    pub disabled_hint: Option<&'a str>,
}

pub struct NavGroup<'a, K> {
    pub title: Option<&'a str>,
    pub items: Vec<NavItem<'a, K>>,
}

/// The label of a nav row laid out on one line at most `max_width` wide,
/// cut with an ellipsis when longer.
fn nav_label_galley(
    ui: &Ui,
    label: &str,
    max_width: f32,
    color: egui::Color32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::single_section(
        label.to_owned(),
        TextFormat::simple(FontId::proportional(text_size::BODY), color),
    );
    job.wrap = TextWrapping {
        max_width: max_width.max(0.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('\u{2026}'),
    };
    ui.fonts(|f| f.layout_job(job))
}

/// The badge of a nav row: its text galley and its size.
fn nav_badge(ui: &Ui, n: usize) -> (std::sync::Arc<egui::Galley>, egui::Vec2) {
    let p = current_palette(ui.ctx());
    let galley = ui.painter().layout_no_wrap(
        n.to_string(),
        FontId::proportional(text_size::SECONDARY),
        p.on_accent,
    );
    let size = vec2(galley.size().x.max(8.0) + 2.0 * space::S, 18.0);
    (galley, size)
}

/// One row: subtle pill when selected with an accent bar on its left edge.
/// The label is cut with an ellipsis before the badge, with the full label
/// on hover. Returns whether the selection changed, and the row's response.
fn nav_item<K: PartialEq + Copy>(
    ui: &mut Ui,
    selected: &mut K,
    item: &NavItem<'_, K>,
) -> (bool, egui::Response) {
    let p = current_palette(ui.ctx());
    let is_selected = *selected == item.key;
    let sense = if item.enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ITEM_HEIGHT), sense);
    let text_color = if item.enabled {
        p.text
    } else {
        p.text_disabled
    };
    let text_x = rect.left() + space::M + 18.0 + space::M;
    let badge = item.badge.filter(|n| *n > 0).map(|n| nav_badge(ui, n));
    let label_right = match &badge {
        Some((_, size)) => rect.right() - space::M - size.x - BADGE_GAP,
        None => rect.right() - space::M,
    };
    let label = nav_label_galley(ui, item.label, label_right - text_x, text_color);
    let response = if item.enabled {
        let r = response.on_hover_cursor(CursorIcon::PointingHand);
        if label.elided {
            r.on_hover_text(item.label)
        } else {
            r
        }
    } else if let Some(hint) = item.disabled_hint {
        response.on_hover_text(hint)
    } else if label.elided {
        response.on_hover_text(item.label)
    } else {
        response
    };
    response.widget_info(|| {
        WidgetInfo::selected(
            WidgetType::SelectableLabel,
            item.enabled,
            is_selected,
            item.label,
        )
    });

    let mut changed = false;
    if item.enabled && response.clicked() && !is_selected {
        *selected = item.key;
        changed = true;
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if is_selected {
            painter.rect_filled(rect, Rounding::same(radius::CONTROL), p.surface_hover);
            let bar =
                Rect::from_center_size(pos2(rect.left() + 2.0, rect.center().y), vec2(3.0, 16.0));
            painter.rect_filled(bar, Rounding::same(1.5), p.accent);
        } else if item.enabled && response.hovered() {
            painter.rect_filled(
                rect,
                Rounding::same(radius::CONTROL),
                p.surface_hover.gamma_multiply(0.6),
            );
        }
        if item.enabled && response.has_focus() {
            painter.rect_stroke(
                rect.expand(1.0),
                Rounding::same(radius::CONTROL),
                Stroke::new(2.0_f32, p.accent),
            );
        }
        if icons_available(ui.ctx()) {
            let galley = painter.layout_no_wrap(
                glyph(item.icon).to_string(),
                FontId::new(18.0, FontFamily::Name(ICONS.into())),
                text_color,
            );
            painter.galley(
                pos2(
                    rect.left() + space::M,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                text_color,
            );
        }
        painter.galley(
            pos2(text_x, rect.center().y - label.size().y / 2.0),
            label,
            text_color,
        );
        if let Some((galley, size)) = badge {
            let badge = Rect::from_center_size(
                pos2(rect.right() - space::M - size.x / 2.0, rect.center().y),
                size,
            );
            painter.rect_filled(badge, Rounding::same(9.0), p.accent);
            painter.galley(badge.center() - galley.size() / 2.0, galley, p.on_accent);
        }
    }
    (changed, response)
}

/// App identity drawn at the top of the sidebar.
pub struct Brand<'a> {
    pub logo: Option<egui::TextureId>,
    pub name: &'a str,
    pub caption: &'a str,
}

fn brand_header(ui: &mut Ui, brand: &Brand<'_>) {
    let p = current_palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.add_space(space::S);
        if let Some(logo) = brand.logo {
            ui.add(egui::Image::new(egui::load::SizedTexture::new(
                logo,
                vec2(28.0, 28.0),
            )));
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(
                RichText::new(brand.name)
                    .font(semibold(ui.ctx(), text_size::BODY))
                    .color(p.text),
            );
            ui.label(
                RichText::new(brand.caption)
                    .size(text_size::SECONDARY)
                    .color(p.text_secondary),
            );
        });
    });
    ui.add_space(space::S);
}

/// Left navigation. Returns true when the selection changed.
pub fn nav_sidebar<K: PartialEq + Copy>(
    ctx: &egui::Context,
    brand: &Brand<'_>,
    selected: &mut K,
    groups: &[NavGroup<'_, K>],
    footer: &[NavItem<'_, K>],
) -> bool {
    let p = current_palette(ctx);
    let mut changed = false;
    // The selection the sidebar last drew: when the page changed some other
    // way (a Home tile, a shortcut), its row is scrolled into view.
    let seen_id = Id::new("wintune_nav_selected_seen");
    let mut seen_key: Option<usize> = None;
    let selected_index = groups
        .iter()
        .flat_map(|g| g.items.iter())
        .chain(footer.iter())
        .position(|i| i.key == *selected);
    let last_seen = ctx.data(|d| d.get_temp::<Option<usize>>(seen_id));
    let reveal = last_seen.is_some_and(|seen| seen != selected_index);
    egui::SidePanel::left("wintune_nav")
        .exact_width(nav_width(ctx.screen_rect().width()))
        .resizable(false)
        .frame(
            Frame::none()
                .fill(p.page)
                .stroke(Stroke::new(1.0_f32, p.border))
                .inner_margin(Margin::symmetric(space::S, space::M)),
        )
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            // The footer is pinned to the bottom; the groups scroll in the
            // space left above it, so they can never run under it.
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                for item in footer.iter().rev() {
                    let (c, _) = nav_item(ui, selected, item);
                    changed |= c;
                }
                ui.add_space(space::XS);
                let line = ui.available_rect_before_wrap();
                ui.painter().hline(
                    line.x_range(),
                    line.bottom(),
                    Stroke::new(1.0_f32, p.border),
                );
                ui.add_space(space::XS);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    brand_header(ui, brand);
                    // The same hairline as above the footer: the groups
                    // scroll between the two.
                    let line = ui.available_rect_before_wrap();
                    ui.painter()
                        .hline(line.x_range(), line.top(), Stroke::new(1.0_f32, p.border));
                    ui.add_space(space::XS);
                    ScrollArea::vertical()
                        .id_salt("wintune_nav_groups")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for (i, group) in groups.iter().enumerate() {
                                if i > 0 {
                                    ui.add_space(space::S);
                                }
                                if let Some(title) = group.title {
                                    ui.add_space(space::XS);
                                    ui.label(
                                        RichText::new(title)
                                            .size(text_size::SECONDARY)
                                            .color(p.text_secondary),
                                    );
                                    ui.add_space(space::XS);
                                }
                                for item in &group.items {
                                    let (c, r) = nav_item(ui, selected, item);
                                    changed |= c;
                                    if reveal && item.key == *selected && !c {
                                        r.scroll_to_me(Some(Align::Center));
                                    }
                                }
                            }
                        });
                });
            });
        });
    if let Some(i) = groups
        .iter()
        .flat_map(|g| g.items.iter())
        .chain(footer.iter())
        .position(|i| i.key == *selected)
    {
        seen_key = Some(i);
    }
    ctx.data_mut(|d| d.insert_temp(seen_id, seen_key));
    changed
}

/// Breadcrumb, large title, optional subtitle and right-aligned actions.
pub fn page_header(
    ui: &mut Ui,
    breadcrumb: &[&str],
    title: &str,
    subtitle: Option<&str>,
    actions: impl FnOnce(&mut Ui),
) {
    let p = current_palette(ui.ctx());
    if !breadcrumb.is_empty() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::XS;
            for (i, part) in breadcrumb.iter().enumerate() {
                if i > 0 {
                    match icon_text(ui.ctx(), Icon::ChevronRight, 10.0) {
                        Some(chevron) => ui.label(chevron.color(p.text_secondary)),
                        None => ui.label(
                            RichText::new(">")
                                .size(text_size::SECONDARY)
                                .color(p.text_secondary),
                        ),
                    };
                }
                ui.label(
                    RichText::new(*part)
                        .size(text_size::SECONDARY)
                        .color(p.text_secondary),
                );
            }
        });
        ui.add_space(space::XS);
    }
    // Only the title shares its row with the actions; the subtitle gets
    // the full width below, so it stays on one line. When the actions (as
    // wide as last frame) leave the title too little room, they go on a
    // row of their own under it.
    let ctx = ui.ctx().clone();
    let actions_id = ui.id().with(("kit_page_header_actions", title));
    let actions_width = ctx.data(|d| d.get_temp::<f32>(actions_id));
    let title_text = RichText::new(title)
        .font(semibold(&ctx, text_size::TITLE))
        .color(p.text);
    let title_width = egui::WidgetText::from(title_text.clone())
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Heading,
        )
        .size()
        .x;
    let stacked =
        actions_width.is_some_and(|w| w > 0.0 && title_width + space::L + w > ui.available_width());
    let measured = if stacked {
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 40.0),
            Layout::left_to_right(Align::Center),
            |ui| ui.add(egui::Label::new(title_text).truncate()),
        );
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), BUTTON_ROW),
            Layout::right_to_left(Align::Center),
            |ui| ui.scope(actions).response.rect.width(),
        )
        .inner
    } else {
        split_row(
            ui,
            40.0,
            |ui| ui.scope(actions).response.rect.width(),
            |ui| {
                ui.add(egui::Label::new(title_text).truncate());
            },
        )
    };
    if actions_width.is_none_or(|w| (w - measured).abs() > 0.5) {
        ctx.data_mut(|d| d.insert_temp(actions_id, measured));
        ctx.request_repaint();
    }
    if let Some(sub) = subtitle {
        ui.add_space(space::XS);
        ui.label(
            RichText::new(sub)
                .size(text_size::BODY)
                .color(p.text_secondary),
        );
    }
    ui.add_space(space::L);
}

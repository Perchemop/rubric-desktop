//! Markups List panel: filter, sort, group and select markups.
//!
//! The panel is a thin view over the pure-domain [`MarkupList`] model. It never
//! re-implements filtering, sorting or grouping; it only translates the UI
//! controls into domain values and renders the resulting rows.
//!
//! **v0.2.0 planned feature** — domain foundation (v0.2-01) and UI (v0.2-02).
//! Currently integrated in `app.rs` via `app_markups_list` but only activated
//! when `show_markups_list` is enabled in preferences.

#![allow(dead_code)] // Planned v0.2.0 feature; code extracted but not yet wired in

use std::collections::{BTreeMap, HashMap, HashSet};

use cpui::{Align, Color, Layout, Rect, Response, Ui, Vec2};
use uuid::Uuid;

use crate::domain::{
    session::{MarkupLayerFilter, StatusKind, UiState},
    MarkupGroupKey, MarkupKind, MarkupList, MarkupListFilter, MarkupListSort, Project,
    ReviewStatus, NONE_LABEL,
};

/// A column shown in the Markups List table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) enum MarkupListColumn {
    Page,
    Type,
    Author,
    Subject,
    Summary,
    #[default]
    Status,
    Date,
    Colour,
    Layer,
}

impl MarkupListColumn {
    pub const ALL: [MarkupListColumn; 9] = [
        MarkupListColumn::Page,
        MarkupListColumn::Type,
        MarkupListColumn::Author,
        MarkupListColumn::Subject,
        MarkupListColumn::Summary,
        MarkupListColumn::Status,
        MarkupListColumn::Date,
        MarkupListColumn::Colour,
        MarkupListColumn::Layer,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MarkupListColumn::Page => "Page",
            MarkupListColumn::Type => "Type",
            MarkupListColumn::Author => "Author",
            MarkupListColumn::Subject => "Subject",
            MarkupListColumn::Summary => "Summary",
            MarkupListColumn::Status => "Status",
            MarkupListColumn::Date => "Date",
            MarkupListColumn::Colour => "Colour",
            MarkupListColumn::Layer => "Layer",
        }
    }
}

/// Default visible set: the six current columns plus Date.
pub(crate) const DEFAULT_VISIBLE_COLUMNS: [MarkupListColumn; 7] = [
    MarkupListColumn::Page,
    MarkupListColumn::Type,
    MarkupListColumn::Author,
    MarkupListColumn::Subject,
    MarkupListColumn::Summary,
    MarkupListColumn::Status,
    MarkupListColumn::Date,
];

/// A request from the list to the app: select `id` and show its page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MarkupListAction {
    pub(crate) id: Uuid,
    pub(crate) page: usize,
}

/// Translate the panel's UI controls into the domain filter.
///
/// A blank search and `MarkupLayerFilter::All` leave the corresponding domain
/// fields unset. The default layer is represented by an empty layer set plus
/// `include_default_layer`, matching the domain contract for markups whose
/// `layer_id` is `None`.
pub(crate) fn filter_from_state(state: &UiState) -> MarkupListFilter {
    let mut filter = MarkupListFilter::default();
    let search = state.markup_search.trim();
    if !search.is_empty() {
        filter.search = Some(search.to_string());
    }
    if let Some(status) = state.markup_status {
        filter.statuses = Some([status].into_iter().collect());
    }
    if let Some(author) = &state.markup_author {
        filter.authors = Some([author.clone()].into_iter().collect());
    }
    if let Some(subject) = &state.markup_subject {
        filter.subjects = Some([subject.clone()].into_iter().collect());
    }
    if let Some(kind) = state.markup_kind {
        filter.kinds = Some([kind].into_iter().collect());
    }
    if let Some(page) = state.markup_page {
        filter.pages = Some([page].into_iter().collect());
    }
    match state.markup_layer {
        MarkupLayerFilter::All => {}
        MarkupLayerFilter::DefaultLayer => {
            filter.layers = Some(HashSet::new());
            filter.include_default_layer = true;
        }
        MarkupLayerFilter::Layer(id) => {
            filter.layers = Some([id].into_iter().collect());
        }
    }
    filter
}

/// Case-insensitive, sorted dedupe of non-empty values. The first spelling of
/// a value wins, so "Alice" is preferred over "alice".
fn unique_sorted<I, S>(values: I) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for value in values {
        let value = value.as_ref().trim();
        if value.is_empty() {
            continue;
        }
        map.entry(value.to_lowercase())
            .or_insert_with(|| value.to_string());
    }
    map.into_values().collect()
}

fn status_color(status: ReviewStatus) -> Color {
    let c = status.color();
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

/// Status colour for *text*: the bright swatch on the dark chrome (where it
/// already reads), and the darkened [`ReviewStatus::text_color`] on the light
/// chrome, where the swatch fails WCAG AA (the amber is only ≈ 1.9:1 on white).
fn status_text_color(status: ReviewStatus, dark: bool) -> Color {
    let c = if dark {
        status.color()
    } else {
        status.text_color()
    };
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

/// Keep a table cell from stretching the panel on a long value.
fn truncate(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value.to_string();
    }
    let mut out: String = value.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Format a markup's creation date as YYYY-MM-DD.
fn format_date(created: chrono::DateTime<chrono::Utc>) -> String {
    created.format("%Y-%m-%d").to_string()
}

/// Reset every markup filter control to its default (All / blank).
pub(crate) fn clear_markup_filters(state: &mut UiState) {
    state.markup_search.clear();
    state.markup_status = None;
    state.markup_author = None;
    state.markup_subject = None;
    state.markup_kind = None;
    state.markup_page = None;
    state.markup_layer = MarkupLayerFilter::All;
}

/// Draw the Markups List panel. Returns a selection request when a row is
/// clicked; the app owns selection/page changes and their snapshot policy.
pub(crate) fn draw_markups_list(
    ui: &mut Ui,
    project: &mut Project,
    state: &mut UiState,
) -> (Option<MarkupListAction>, bool) {
    let mut status_changed = false;

    let Some(doc) = project.active() else {
        ui.heading("Markups List");
        ui.separator();
        ui.text("No active document.");
        return (None, false);
    };

    let layer_names: HashMap<Uuid, String> =
        doc.layers.iter().map(|l| (l.id, l.name.clone())).collect();
    let layer_name = |id: Uuid| {
        layer_names
            .get(&id)
            .cloned()
            .unwrap_or_else(|| id.to_string())
    };

    let all = MarkupList::from_document(doc);
    let authors = unique_sorted(all.rows().iter().map(|r| r.author.as_str()));
    let subjects = unique_sorted(all.rows().iter().map(|r| r.subject.as_str()));
    let default_layer_name = doc
        .default_layer()
        .map(|l| l.name.clone())
        .unwrap_or_else(|| "Default".to_string());

    // Header row
    ui.row().children(|ui| {
        ui.heading("Markups List");
        let plural = if all.len() == 1 { "" } else { "s" };
        ui.text(format!("{} markup{plural}", all.len()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("Clear filters").clicked() {
                clear_markup_filters(state);
                state.set_status(StatusKind::Info, "Markup filters cleared");
            }
            ui.separator();
            // Columns menu
            ui.menu_button("Columns…").children(|ui| {
                ui.text("Visible columns");
                for col in MarkupListColumn::ALL {
                    let mut on = state.markup_list_columns.contains(&col);
                    if ui.checkbox(&mut on, col.label()).changed() {
                        if on {
                            if !state.markup_list_columns.contains(&col) {
                                state.markup_list_columns.push(col);
                            }
                        } else {
                            state.markup_list_columns.retain(|c| *c != col);
                            // Always keep at least one column visible.
                            if state.markup_list_columns.is_empty() {
                                state.markup_list_columns.push(MarkupListColumn::Status);
                            }
                        }
                    }
                }
            });
        });
    });
    ui.separator();

    // Filter row - split into two rows to avoid wrapping issues
    // Row 1: Search, Status, Author, Subject
    ui.row().gap(8).children(|ui| {
        // Search field
        ui.text_input(&mut state.markup_search)
            .placeholder("Search author, subject, summary")
            .w(170.0);

        // Status filter
        let status_options: Vec<_> = std::iter::once((None, "All statuses".to_string()))
            .chain(
                ReviewStatus::ALL
                    .iter()
                    .map(|s| (Some(*s), s.label().to_string())),
            )
            .collect();
        ui.select(&mut state.markup_status, &status_options)
            .w_fill();

        // Author filter
        let author_options: Vec<_> = std::iter::once((None, "All authors".to_string()))
            .chain(authors.iter().map(|a| (Some(a.clone()), a.clone())))
            .collect();
        ui.select(&mut state.markup_author, &author_options)
            .w_fill();

        // Subject filter
        let subject_options: Vec<_> = std::iter::once((None, "All subjects".to_string()))
            .chain(subjects.iter().map(|s| (Some(s.clone()), s.clone())))
            .collect();
        ui.select(&mut state.markup_subject, &subject_options)
            .w_fill();
    });

    // Row 2: Kind, Page, Layer, Sort, Group
    ui.row().gap(8).children(|ui| {
        // Kind filter
        let kind_options: Vec<_> = std::iter::once((None, "All kinds".to_string()))
            .chain(
                MarkupKind::ALL
                    .iter()
                    .map(|k| (Some(*k), k.label().to_string())),
            )
            .collect();
        ui.select(&mut state.markup_kind, &kind_options).w_fill();

        // Page filter
        let page_options: Vec<_> = std::iter::once((None, "All pages".to_string()))
            .chain((0..doc.pages.len()).map(|p| (Some(p), format!("Page {}", p + 1))))
            .collect();
        ui.select(&mut state.markup_page, &page_options).w_fill();

        // Layer filter
        let layer_options: Vec<_> =
            std::iter::once((MarkupLayerFilter::All, "All layers".to_string()))
                .chain(std::iter::once((
                    MarkupLayerFilter::DefaultLayer,
                    format!("{default_layer_name} (default)"),
                )))
                .chain(
                    doc.layers
                        .iter()
                        .skip(1)
                        .map(|l| (MarkupLayerFilter::Layer(l.id), l.name.clone())),
                )
                .collect();
        ui.select(&mut state.markup_layer, &layer_options).w_fill();

        // Sort filter
        let sort_options: Vec<_> = MarkupListSort::ALL
            .iter()
            .map(|s| (*s, s.label().to_string()))
            .collect();
        ui.select(&mut state.markup_sort, &sort_options).w_fill();

        // Group filter
        let group_options: Vec<_> = std::iter::once((None, "None".to_string()))
            .chain(
                MarkupGroupKey::ALL
                    .iter()
                    .map(|k| (Some(*k), k.label().to_string())),
            )
            .collect();
        ui.select(&mut state.markup_group, &group_options).w_fill();
    });
    ui.separator();

    let filter = filter_from_state(state);
    let mut filtered = all.filter(&filter);
    filtered.sort(state.markup_sort);

    // Showing count and export
    ui.row().children(|ui| {
        let plural = if filtered.len() == 1 { "" } else { "s" };
        ui.text(format!(
            "Showing {} markup{plural} of {}",
            filtered.len(),
            all.len()
        ))
        .text_sm();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("Export CSV…").clicked() {
                export_csv(project, &filtered, state);
            }
        });
    });

    // Batch status for multi-select (v0.4-02)
    let selected_count = state.selected.len();
    if selected_count > 1 {
        ui.row().children(|ui| {
            ui.text(format!("{} selected:", selected_count));
            let batch_options: Vec<_> = ReviewStatus::ALL
                .iter()
                .map(|s| (*s, s.label().to_string()))
                .collect();
            let mut batch_status = ReviewStatus::Approved; // default
            let before = batch_status;
            ui.select(&mut batch_status, &batch_options);
            if batch_status != before {
                for id in &state.selected {
                    if let Some(doc) = project.active_mut() {
                        let editable = doc
                            .find_markup(*id)
                            .map(|m| doc.is_markup_editable(m))
                            .unwrap_or(false);
                        if editable {
                            if let Some(markup) = doc.find_markup_mut(*id) {
                                markup.status = batch_status;
                                markup.touch();
                            }
                        }
                    }
                }
                if let Some(doc) = project.active_mut() {
                    doc.touch();
                }
                status_changed = true;
                state.set_status(
                    StatusKind::Success,
                    format!(
                        "Batch status → {} for {} markup(s)",
                        batch_status.label(),
                        selected_count
                    ),
                );
            }
        });
        ui.separator();
    }

    if filtered.is_empty() {
        if all.is_empty() {
            ui.text("No markups yet. Draw a markup on the canvas to see it here.");
        } else {
            ui.text("No markups match the current filters.");
            if ui.button("Clear filters").clicked() {
                clear_markup_filters(state);
                state.set_status(StatusKind::Info, "Markup filters cleared");
            }
        }
        return (None, status_changed);
    }

    // Render list with scrolling
    let list_action = ui.scroll().vertical().children(|ui| {
        render_list(
            ui,
            &filtered,
            project,
            state,
            &layer_name,
            &default_layer_name,
            &mut status_changed,
        )
    });

    // Measurement totals footer over the FILTERED view
    render_totals_footer(ui, project, &filtered);

    (list_action, status_changed)
}

fn render_list(
    ui: &mut Ui,
    list: &MarkupList,
    project: &mut Project,
    state: &mut UiState,
    layer_name: &dyn Fn(Uuid) -> String,
    default_layer_name: &str,
    status_changed: &mut bool,
) -> Option<MarkupListAction> {
    match state.markup_group {
        Some(key) => {
            for (label, group) in list.group(key, layer_name) {
                // Keep the domain label as the widget identity; only the
                // visible text changes for the default layer.
                let shown = if key == MarkupGroupKey::Layer && label == NONE_LABEL {
                    format!("{default_layer_name} (default)")
                } else {
                    label.clone()
                };
                let mut action = None;
                ui.collapsible(format!("{} ({})", shown, group.len()))
                    .default_open(true)
                    .children(|ui| {
                        action = render_rows(ui, &group, project, state, &label, status_changed);
                    });
                if action.is_some() {
                    return action;
                }
            }
            None
        }
        None => render_rows(ui, list, project, state, "all", status_changed),
    }
}

fn render_rows(
    ui: &mut Ui,
    list: &MarkupList,
    project: &mut Project,
    state: &mut UiState,
    id_salt: &str,
    status_changed: &mut bool,
) -> Option<MarkupListAction> {
    let mut action = None;
    let dark = ui.theme().is_dark();
    let visible: Vec<MarkupListColumn> = state.markup_list_columns.clone();

    // Header row
    ui.row().children(|ui| {
        for col in &visible {
            ui.text(col.label()).strong();
        }
    });
    ui.separator();

    // Data rows
    for row in list.rows() {
        let selected = state.selected.contains(&row.id);
        let mut clicked = false;

        ui.row().children(|ui| {
            for col in &visible {
                match col {
                    MarkupListColumn::Page => {
                        let resp = ui.selectable_label(selected, (row.page + 1).to_string());
                        resp.tooltip(format!("Page {}", row.page + 1));
                        if resp.clicked() {
                            clicked = true;
                        }
                    }
                    MarkupListColumn::Type => {
                        let resp = ui.selectable_label(selected, row.kind.label());
                        resp.tooltip(row.kind.label());
                        if resp.clicked() {
                            clicked = true;
                        }
                    }
                    MarkupListColumn::Author => {
                        let resp = ui.selectable_label(selected, truncate(row.author.as_str(), 24));
                        resp.tooltip(row.author.as_str());
                        if resp.clicked() {
                            clicked = true;
                        }
                    }
                    MarkupListColumn::Subject => {
                        let resp =
                            ui.selectable_label(selected, truncate(row.subject.as_str(), 24));
                        resp.tooltip(row.subject.as_str());
                        if resp.clicked() {
                            clicked = true;
                        }
                    }
                    MarkupListColumn::Summary => {
                        let resp =
                            ui.selectable_label(selected, truncate(row.summary.as_str(), 40));
                        resp.tooltip(row.summary.as_str());
                        if resp.clicked() {
                            clicked = true;
                        }
                    }
                    MarkupListColumn::Date => {
                        let date_str = format_date(row.created);
                        let resp = ui.selectable_label(selected, date_str.clone());
                        resp.tooltip(date_str);
                        if resp.clicked() {
                            clicked = true;
                        }
                    }
                    MarkupListColumn::Colour => {
                        // Colour swatch: the markup's stroke colour, or the
                        // kind default when the markup is not in the doc.
                        let colour = project
                            .active()
                            .and_then(|d| d.markups.iter().find(|m| m.id == row.id))
                            .map(|m| m.style.stroke)
                            .unwrap_or_else(|| row.kind.default_style().stroke);
                        let swatch_color = Color::from_rgba(colour.r, colour.g, colour.b, colour.a);
                        let theme = ui.theme();
                        let border_color = theme.border;

                        ui.canvas(16.0, 16.0)
                            .paint(|p| {
                                let rect = Rect::new(0.0, 0.0, 16.0, 16.0);
                                p.rounded(rect, 2.0, swatch_color);
                                p.rounded_stroke(rect, 2.0, 1.0, border_color);
                            })
                            .tooltip(format!("#{:02X}{:02X}{:02X}", colour.r, colour.g, colour.b));
                    }
                    MarkupListColumn::Layer => {
                        let layer_label = project
                            .active()
                            .and_then(|d| {
                                row.layer_id
                                    .and_then(|id| {
                                        d.layers.iter().find(|l| l.id == id).map(|l| l.name.clone())
                                    })
                                    .or_else(|| d.default_layer().map(|l| l.name.clone()))
                            })
                            .unwrap_or_else(|| "Default".to_string());
                        let resp = ui.selectable_label(selected, &layer_label);
                        resp.tooltip(&layer_label);
                        if resp.clicked() {
                            clicked = true;
                        }
                    }
                    MarkupListColumn::Status => {
                        // Inline status editor. Locked (or otherwise
                        // non-editable) markups show a dimmed label.
                        let editable = project
                            .active()
                            .and_then(|d| d.find_markup(row.id))
                            .map(|m| {
                                project
                                    .active()
                                    .map(|d| d.is_markup_editable(m))
                                    .unwrap_or(false)
                            })
                            .unwrap_or(false);
                        if editable {
                            let status_options: Vec<_> = ReviewStatus::ALL
                                .iter()
                                .map(|s| (*s, s.label().to_string()))
                                .collect();
                            let mut new_status = row.status;
                            let before = new_status;
                            ui.select(&mut new_status, &status_options);
                            if new_status != before {
                                if let Some(doc) = project.active_mut() {
                                    doc.apply_status_to(&[row.id], new_status);
                                }
                                *status_changed = true;
                                state.set_status(
                                    StatusKind::Success,
                                    format!("Status → {} for 1 markup", new_status.label()),
                                );
                            }
                        } else {
                            let color = status_text_color(row.status, dark);
                            ui.text(row.status.label()).color(color).weak();
                        }
                    }
                }
            }
        });

        if clicked {
            action = Some(MarkupListAction {
                id: row.id,
                page: row.page,
            });
        }
    }
    action
}

fn render_totals_footer(ui: &mut Ui, project: &Project, filtered: &MarkupList) {
    ui.separator();
    let Some(doc) = project.active() else {
        return;
    };
    let mut by_kind: BTreeMap<
        &'static str,
        (
            crate::domain::units::MeasureKind,
            f64,
            crate::domain::units::MeasureUnit,
        ),
    > = BTreeMap::new();
    let mut total_measurements = 0usize;
    let mut count_markers = 0usize;
    for row in filtered.rows() {
        let Some(markup) = doc.markups.iter().find(|m| m.id == row.id) else {
            continue;
        };
        let Some(meas) = &markup.measurement else {
            continue;
        };
        total_measurements += 1;
        if markup.kind == MarkupKind::MeasureCount {
            count_markers += 1;
        }
        let scale = doc
            .pages
            .get(row.page)
            .map(|p| p.scale)
            .unwrap_or(crate::domain::Scale::PAPER);
        let converted = match meas.kind {
            crate::domain::units::MeasureKind::Angle | crate::domain::units::MeasureKind::Count => {
                meas.value_points
            }
            crate::domain::units::MeasureKind::Area => {
                meas.value_points * scale.units_per_point * scale.units_per_point
            }
            _ => scale.points_to_units(meas.value_points),
        };
        let entry = by_kind
            .entry(meas.kind.label())
            .or_insert((meas.kind, 0.0, scale.unit));
        entry.1 += converted;
    }
    ui.row().children(|ui| {
        for (kind, sum, unit) in by_kind.values() {
            let label = match kind {
                crate::domain::units::MeasureKind::Length => "Total length".to_string(),
                crate::domain::units::MeasureKind::Area => "Total area".to_string(),
                crate::domain::units::MeasureKind::Count => {
                    format!("Count: {} markers", *sum as usize)
                }
                _ => format!("Total {}", kind.label()),
            };
            if matches!(kind, crate::domain::units::MeasureKind::Count) {
                ui.text(label);
            } else {
                let text = crate::domain::units::format_value_precise(
                    *kind,
                    *unit,
                    *sum,
                    project.settings.precision,
                );
                ui.text(format!("{label}: {text}"));
            }
        }
        if count_markers > 0
            && !by_kind.contains_key(crate::domain::units::MeasureKind::Count.label())
        {
            ui.text(format!("Count: {} markers", count_markers));
        }
        ui.text(format!("Measurements: {}", total_measurements));
    });
}

fn export_csv(project: &Project, filtered: &MarkupList, state: &mut UiState) {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("CSV", &["csv"])
        .set_file_name("markups.csv")
        .save_file()
    else {
        return;
    };
    let Some(doc) = project.active() else {
        state.set_status(StatusKind::Error, "No active document.");
        return;
    };
    let mut out = String::new();
    out.push_str("Page,Kind,Author,Subject,Status,Measurement,Comments\n");
    for row in filtered.rows() {
        let markup = doc.markups.iter().find(|m| m.id == row.id);
        let measurement = markup
            .and_then(|m| m.measurement.as_ref())
            .map(|me| {
                let scale = doc
                    .pages
                    .get(row.page)
                    .map(|p| p.scale)
                    .unwrap_or(crate::domain::Scale::PAPER);
                me.label_with(scale.unit, project.settings.precision)
            })
            .unwrap_or_default();
        let comments = markup
            .map(|m| {
                m.comments
                    .iter()
                    .map(|c| c.text.clone())
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .unwrap_or_default();
        let fields = [
            (row.page + 1).to_string(),
            row.kind.label().to_string(),
            row.author.clone(),
            row.subject.clone(),
            row.status.label().to_string(),
            measurement,
            comments,
        ];
        let line: Vec<String> = fields.iter().map(csv_escape).collect();
        out.push_str(&line.join(","));
        out.push('\n');
    }
    match std::fs::write(&path, out) {
        Ok(_) => state.set_status(
            StatusKind::Success,
            format!("Exported {} row(s) to {}", filtered.len(), path.display()),
        ),
        Err(e) => state.set_status(StatusKind::Error, format!("CSV export failed: {e}")),
    }
}

fn csv_escape(value: &String) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_from_state_translates_every_control() {
        let mut state = UiState::default();
        state.markup_search = "  roof  ".to_string();
        state.markup_status = Some(ReviewStatus::Approved);
        state.markup_author = Some("Alice".to_string());
        state.markup_subject = Some("Roof".to_string());

        let filter = filter_from_state(&state);
        assert_eq!(filter.search.as_deref(), Some("roof"));
        assert!(filter
            .statuses
            .as_ref()
            .is_some_and(|s| s.contains(&ReviewStatus::Approved)));
        assert!(filter.authors.as_ref().is_some_and(|s| s.contains("Alice")));
        assert!(filter.subjects.as_ref().is_some_and(|s| s.contains("Roof")));
        assert!(filter.layers.is_none());
        assert!(!filter.include_default_layer);
    }

    #[test]
    fn filter_from_state_maps_default_and_named_layers() {
        let mut state = UiState::default();
        state.markup_layer = MarkupLayerFilter::DefaultLayer;
        let filter = filter_from_state(&state);
        assert!(filter.layers.as_ref().is_some_and(|s| s.is_empty()));
        assert!(filter.include_default_layer);

        let id = Uuid::new_v4();
        state.markup_layer = MarkupLayerFilter::Layer(id);
        let filter = filter_from_state(&state);
        assert!(filter.layers.as_ref().is_some_and(|s| s.contains(&id)));
        assert!(!filter.include_default_layer);
    }

    #[test]
    fn blank_search_and_all_layers_are_unset() {
        let state = UiState::default();
        let filter = filter_from_state(&state);
        assert!(filter.search.is_none());
        assert!(filter.statuses.is_none());
        assert!(filter.authors.is_none());
        assert!(filter.subjects.is_none());
        assert!(filter.layers.is_none());
        assert!(!filter.include_default_layer);
    }

    #[test]
    fn unique_sorted_dedupes_case_insensitively_and_drops_blanks() {
        let values = unique_sorted(["Alice", "alice", "", "  ", "Bob"]);
        assert_eq!(values, vec!["Alice".to_string(), "Bob".to_string()]);
    }

    #[test]
    fn truncate_preserves_short_values_and_marks_long_ones() {
        assert_eq!(truncate("short", 10), "short");
        assert_eq!(truncate("abcdefghij", 5), "abcd…");
    }

    #[test]
    fn default_visible_columns_are_the_six_current_plus_date() {
        assert_eq!(
            DEFAULT_VISIBLE_COLUMNS,
            [
                MarkupListColumn::Page,
                MarkupListColumn::Type,
                MarkupListColumn::Author,
                MarkupListColumn::Subject,
                MarkupListColumn::Summary,
                MarkupListColumn::Status,
                MarkupListColumn::Date,
            ]
        );
        assert!(!DEFAULT_VISIBLE_COLUMNS.contains(&MarkupListColumn::Colour));
        assert!(!DEFAULT_VISIBLE_COLUMNS.contains(&MarkupListColumn::Layer));
    }

    #[test]
    fn all_columns_has_nine_entries_and_labels() {
        assert_eq!(MarkupListColumn::ALL.len(), 9);
        assert_eq!(MarkupListColumn::Date.label(), "Date");
        assert_eq!(MarkupListColumn::Colour.label(), "Colour");
        assert_eq!(MarkupListColumn::Layer.label(), "Layer");
    }

    #[test]
    fn clear_markup_filters_resets_every_control() {
        let mut state = UiState::default();
        state.markup_search = "roof".to_string();
        state.markup_status = Some(ReviewStatus::Approved);
        state.markup_author = Some("Alice".to_string());
        state.markup_subject = Some("Roof".to_string());
        state.markup_kind = Some(MarkupKind::MeasureLength);
        state.markup_page = Some(2);
        state.markup_layer = MarkupLayerFilter::Layer(Uuid::new_v4());

        clear_markup_filters(&mut state);

        assert!(state.markup_search.is_empty());
        assert!(state.markup_status.is_none());
        assert!(state.markup_author.is_none());
        assert!(state.markup_subject.is_none());
        assert!(state.markup_kind.is_none());
        assert!(state.markup_page.is_none());
        assert!(matches!(state.markup_layer, MarkupLayerFilter::All));
    }

    #[test]
    fn format_date_is_iso() {
        use chrono::TimeZone;
        let created = chrono::Utc.with_ymd_and_hms(2026, 3, 5, 14, 30, 0).unwrap();
        assert_eq!(format_date(created), "2026-03-05");
    }
}

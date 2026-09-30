use std::rc::Rc;
use std::sync::atomic::Ordering;

use gpui_kit::{AppContext as _, Context, Window};

use super::{DatabaseWorkspace, query};
use crate::domain::query::{TableColumnFilter, TableFilterOperator};
use crate::infrastructure::QueryResult;
use crate::ui::components::data_grid::AsciiCaseInsensitiveMatcher;

pub(crate) fn matching_row_indices_with_cancellation(
    result: &QueryResult,
    filter: Option<&str>,
    filter_column: Option<&str>,
    empty_filter: Option<&(String, bool)>,
    max_visible_rows: usize,
    mut should_continue: impl FnMut() -> bool,
) -> Option<Vec<usize>> {
    if filter.is_none() && empty_filter.is_none() {
        return None;
    }
    if max_visible_rows == 0 {
        return Some(Vec::new());
    }
    let empty_filter_column_index = empty_filter
        .as_ref()
        .and_then(|(column, _)| result.columns.iter().position(|name| name == column));
    let filter_column_index =
        filter_column.and_then(|column| result.columns.iter().position(|name| name == column));
    let filter_matcher = filter.map(AsciiCaseInsensitiveMatcher::new);

    let mut indices = Vec::new();
    for (row_index, row) in result.rows.iter().enumerate() {
        if !should_continue() {
            return None;
        }
        let matches_filter = empty_filter.is_none_or(|(_, is_empty)| {
            empty_filter_column_index
                .and_then(|index| row.get(index))
                .is_some_and(|cell| {
                    let empty = cell.is_empty() || cell.eq_ignore_ascii_case("NULL");
                    empty == *is_empty
                })
        }) && filter_matcher.as_ref().is_none_or(|matcher| {
            if filter_column.is_some() {
                filter_column_index
                    .and_then(|index| row.get(index))
                    .is_some_and(|cell| matcher.contains(cell))
            } else {
                row.iter().any(|cell| matcher.contains(cell))
            }
        });
        if matches_filter {
            indices.push(row_index);
            if indices.len() == max_visible_rows {
                break;
            }
        }
    }
    Some(indices)
}

#[cfg(test)]
pub(crate) fn matching_row_indices(
    result: &QueryResult,
    filter: Option<&str>,
    filter_column: Option<&str>,
    empty_filter: Option<&(String, bool)>,
    max_visible_rows: usize,
) -> Option<Vec<usize>> {
    matching_row_indices_with_cancellation(
        result,
        filter,
        filter_column,
        empty_filter,
        max_visible_rows,
        || true,
    )
}

pub(crate) fn apply_table_data_filter(
    workspace: &mut DatabaseWorkspace,
    cx: &mut Context<DatabaseWorkspace>,
) {
    let filter = workspace
        .table_data_filter_input
        .read(cx)
        .value()
        .trim()
        .to_owned();
    workspace.table_data_filter = (!filter.is_empty()).then_some(filter);
    refresh_table_data_filter_cache(workspace, cx);
    cx.notify();
}

pub(crate) fn set_table_data_filter_column(
    workspace: &mut DatabaseWorkspace,
    column: Option<String>,
    cx: &mut Context<DatabaseWorkspace>,
) {
    workspace.table_data_filter_column = column;
    refresh_table_data_filter_cache(workspace, cx);
    cx.notify();
}

pub(crate) fn set_table_data_sort(
    workspace: &mut DatabaseWorkspace,
    column: String,
    window: &mut Window,
    cx: &mut Context<DatabaseWorkspace>,
) {
    let descending = match workspace.table_data_sort.as_ref() {
        Some((current, descending)) if current == &column => !descending,
        _ => false,
    };
    workspace.table_data_sort = Some((column, descending));
    workspace.table_data_offset = 0;
    if let Some((schema, table)) = workspace.selected_table.clone() {
        query::preview_table_page(workspace, &schema, &table, window, cx);
    }
}

pub(crate) fn open_table_filter_editor(
    workspace: &mut DatabaseWorkspace,
    column: String,
    window: &mut Window,
    cx: &mut Context<DatabaseWorkspace>,
) {
    let existing = workspace
        .table_column_filters
        .iter()
        .find(|filter| filter.column == column);
    let default_operator = workspace
        .query_result
        .as_ref()
        .and_then(|result| {
            result
                .columns
                .iter()
                .position(|name| name == &column)
                .and_then(|index| result.column_types.get(index))
        })
        .is_some_and(|type_name| {
            matches!(
                type_name.to_ascii_lowercase().as_str(),
                "text" | "varchar" | "bpchar" | "name" | "citext"
            )
        });
    workspace.table_filter_editor_operator =
        existing
            .map(|filter| filter.operator)
            .unwrap_or(if default_operator {
                TableFilterOperator::Contains
            } else {
                TableFilterOperator::Equals
            });
    let value = existing
        .and_then(|filter| filter.value.clone())
        .unwrap_or_default();
    workspace.table_filter_editor_column = Some(column);
    workspace.table_filter_input.update(cx, |input, cx| {
        input.set_value(value, window, cx);
    });
    cx.notify();
}

pub(crate) fn set_table_filter_editor_operator(
    workspace: &mut DatabaseWorkspace,
    operator: TableFilterOperator,
    cx: &mut Context<DatabaseWorkspace>,
) {
    workspace.table_filter_editor_operator = operator;
    cx.notify();
}

pub(crate) fn apply_table_column_filter(
    workspace: &mut DatabaseWorkspace,
    window: &mut Window,
    cx: &mut Context<DatabaseWorkspace>,
) {
    let Some(column) = workspace.table_filter_editor_column.clone() else {
        return;
    };
    let operator = workspace.table_filter_editor_operator;
    let value = match operator {
        TableFilterOperator::IsNull | TableFilterOperator::IsNotNull => None,
        _ => Some(workspace.table_filter_input.read(cx).value().to_string()),
    };
    workspace
        .table_column_filters
        .retain(|filter| filter.column != column);
    workspace.table_column_filters.push(TableColumnFilter {
        column,
        operator,
        value,
    });
    workspace.table_data_offset = 0;
    workspace.active_cell_edit = None;
    refresh_table_data_filter_cache(workspace, cx);
    if let Some((schema, table)) = workspace.selected_table.clone() {
        query::preview_table_page(workspace, &schema, &table, window, cx);
    } else {
        cx.notify();
    }
}

pub(crate) fn clear_table_column_filter(
    workspace: &mut DatabaseWorkspace,
    column: &str,
    window: &mut Window,
    cx: &mut Context<DatabaseWorkspace>,
) {
    workspace
        .table_column_filters
        .retain(|filter| filter.column != column);
    workspace.table_data_offset = 0;
    workspace.active_cell_edit = None;
    if let Some((schema, table)) = workspace.selected_table.clone() {
        query::preview_table_page(workspace, &schema, &table, window, cx);
    } else {
        cx.notify();
    }
}

pub(crate) fn set_table_data_empty_filter(
    workspace: &mut DatabaseWorkspace,
    filter: Option<(String, bool)>,
    cx: &mut Context<DatabaseWorkspace>,
) {
    workspace.table_data_empty_filter = filter;
    refresh_table_data_filter_cache(workspace, cx);
    cx.notify();
}

pub(crate) fn refresh_table_data_filter_cache(
    workspace: &mut DatabaseWorkspace,
    cx: &mut Context<DatabaseWorkspace>,
) {
    let generation = workspace
        .filter_cache_generation
        .fetch_add(1, Ordering::AcqRel)
        .wrapping_add(1);
    let filters_active =
        workspace.table_data_filter.is_some() || workspace.table_data_empty_filter.is_some();
    let Some(result) = workspace.query_result.clone().filter(|_| filters_active) else {
        workspace.filtered_table_data_rows = None;
        workspace.table_data_filter_pending = false;
        return;
    };

    let filter = workspace.table_data_filter.clone();
    let filter_column = workspace.table_data_filter_column.clone();
    let empty_filter = workspace.table_data_empty_filter.clone();
    let generation_guard = workspace.filter_cache_generation.clone();
    workspace.filtered_table_data_rows = None;
    workspace.table_data_filter_pending = true;

    let task = cx.background_spawn(async move {
        matching_row_indices_with_cancellation(
            &result,
            filter.as_deref(),
            filter_column.as_deref(),
            empty_filter.as_ref(),
            usize::MAX,
            || generation_guard.load(Ordering::Acquire) == generation,
        )
    });
    cx.spawn(async move |this, cx| {
        let filtered_rows = task.await;
        this.update(cx, |workspace, cx| {
            if workspace.filter_cache_generation.load(Ordering::Acquire) != generation {
                return;
            }
            workspace.filtered_table_data_rows = filtered_rows.map(Rc::new);
            workspace.table_data_filter_pending = false;
            cx.notify();
        })
        .ok();
    })
    .detach();
}

pub(crate) fn clear_table_data_filter(
    workspace: &mut DatabaseWorkspace,
    window: &mut Window,
    cx: &mut Context<DatabaseWorkspace>,
) {
    workspace.table_data_filter_input.update(cx, |state, cx| {
        state.set_value(String::new(), window, cx);
    });
    workspace.table_data_filter = None;
    refresh_table_data_filter_cache(workspace, cx);
    cx.notify();
}

pub(crate) fn toggle_table_data_column(
    workspace: &mut DatabaseWorkspace,
    column: &str,
    columns: &[String],
    cx: &mut Context<DatabaseWorkspace>,
) {
    let is_hidden = workspace.hidden_table_data_columns.contains(column);
    let visible_count = columns
        .iter()
        .filter(|name| !workspace.hidden_table_data_columns.contains(*name))
        .count();
    if !is_hidden && visible_count <= 1 {
        return;
    }
    if is_hidden {
        workspace.hidden_table_data_columns.remove(column);
    } else {
        workspace
            .hidden_table_data_columns
            .insert(column.to_owned());
    }
    cx.notify();
}

pub(crate) fn hide_table_data_column(
    workspace: &mut DatabaseWorkspace,
    column: &str,
    cx: &mut Context<DatabaseWorkspace>,
) {
    if let Some(result) = workspace.query_result.as_ref() {
        let cols = result.columns.clone();
        toggle_table_data_column(workspace, column, &cols, cx);
    }
}

use std::collections::HashSet;
use std::rc::Rc;

use super::DatabaseWorkspace;
use crate::ui::components::table_column_width;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveDirection {
    Left,
    Right,
}

pub(crate) fn table_key(workspace: &DatabaseWorkspace) -> (String, String) {
    if let Some((schema, table)) = &workspace.selected_table {
        (schema.clone(), table.clone())
    } else if let Some(table) = workspace
        .query_result
        .as_ref()
        .and_then(|r| r.editable.as_ref())
    {
        (table.schema.clone(), table.table.clone())
    } else {
        (String::new(), String::new())
    }
}

pub(crate) fn pinned_columns_for(
    workspace: &DatabaseWorkspace,
    schema: &str,
    table: &str,
) -> HashSet<String> {
    if let Some(pinned) = workspace
        .pinned_columns
        .get(&(schema.to_string(), table.to_string()))
    {
        pinned.clone()
    } else {
        let mut default_set = HashSet::new();
        if let Some(editable) = workspace
            .query_result
            .as_ref()
            .and_then(|result| result.editable.as_ref())
        {
            let schema_matches = schema.is_empty() || editable.schema == schema;
            let table_matches = table.is_empty() || editable.table == table;
            if schema_matches
                && table_matches
                && !editable.primary_key_columns.is_empty()
                && editable.primary_key_columns.len() <= 2
            {
                for pk in &editable.primary_key_columns {
                    default_set.insert(pk.clone());
                }
            }
        }
        default_set
    }
}

#[allow(dead_code)]
pub(crate) fn is_column_pinned(
    workspace: &DatabaseWorkspace,
    schema: &str,
    table: &str,
    column: &str,
) -> bool {
    pinned_columns_for(workspace, schema, table).contains(column)
}

pub(crate) fn custom_column_order_for<'a>(
    workspace: &'a DatabaseWorkspace,
    schema: &str,
    table: &str,
) -> Option<&'a [String]> {
    workspace
        .custom_column_order
        .get(&(schema.to_string(), table.to_string()))
        .map(Vec::as_slice)
}

pub(crate) fn set_column_width(
    workspace: &mut DatabaseWorkspace,
    schema: &str,
    table: &str,
    column: &str,
    width: f32,
) {
    let clamped = width.clamp(80.0, 500.0);
    workspace.custom_column_widths.insert(
        (schema.to_string(), table.to_string(), column.to_string()),
        clamped,
    );
    refresh_result_column_widths(workspace);
}

pub(crate) fn autofit_column_width(
    workspace: &mut DatabaseWorkspace,
    schema: &str,
    table: &str,
    column: &str,
) {
    let Some(result) = workspace.query_result.as_ref() else {
        return;
    };
    let Some(column_index) = result.columns.iter().position(|c| c == column) else {
        return;
    };
    let column_type = result
        .column_types
        .get(column_index)
        .map(String::as_str)
        .unwrap_or_default();
    let mut max_chars = column.len().max(column_type.len());
    for row in result.rows.iter().take(100) {
        if let Some(cell) = row.get(column_index) {
            let cell_len = cell.lines().map(|l| l.chars().count()).max().unwrap_or(0);
            max_chars = max_chars.max(cell_len);
        }
    }
    let computed_width = (max_chars as f32 * 8.5 + 48.0).clamp(80.0, 500.0);
    set_column_width(workspace, schema, table, column, computed_width);
}

pub(crate) fn toggle_pin_column(
    workspace: &mut DatabaseWorkspace,
    schema: &str,
    table: &str,
    column: &str,
) {
    let key = (schema.to_string(), table.to_string());
    let mut pinned = pinned_columns_for(workspace, schema, table);
    if pinned.contains(column) {
        pinned.remove(column);
    } else {
        pinned.insert(column.to_string());
    }
    workspace.pinned_columns.insert(key, pinned);
}

pub(crate) fn move_column(
    workspace: &mut DatabaseWorkspace,
    schema: &str,
    table: &str,
    column: &str,
    direction: MoveDirection,
) {
    let key = (schema.to_string(), table.to_string());
    let mut order = workspace
        .custom_column_order
        .remove(&key)
        .unwrap_or_else(|| {
            workspace
                .query_result
                .as_ref()
                .map(|r| r.columns.clone())
                .unwrap_or_default()
        });
    if let Some(pos) = order.iter().position(|c| c == column) {
        match direction {
            MoveDirection::Left if pos > 0 => {
                order.swap(pos, pos - 1);
            }
            MoveDirection::Right if pos + 1 < order.len() => {
                order.swap(pos, pos + 1);
            }
            _ => {}
        }
    }
    workspace.custom_column_order.insert(key, order);
    refresh_result_column_widths(workspace);
}

pub(crate) fn reorder_column(
    workspace: &mut DatabaseWorkspace,
    schema: &str,
    table: &str,
    column: &str,
    target_index: usize,
) {
    let key = (schema.to_string(), table.to_string());
    let mut order = workspace
        .custom_column_order
        .remove(&key)
        .unwrap_or_else(|| {
            workspace
                .query_result
                .as_ref()
                .map(|r| r.columns.clone())
                .unwrap_or_default()
        });
    if let Some(pos) = order.iter().position(|c| c == column) {
        let col = order.remove(pos);
        let target = target_index.min(order.len());
        order.insert(target, col);
    }
    workspace.custom_column_order.insert(key, order);
    refresh_result_column_widths(workspace);
}

pub(crate) fn reset_column_layout(workspace: &mut DatabaseWorkspace, schema: &str, table: &str) {
    workspace
        .custom_column_widths
        .retain(|(s, t, _), _| s != schema || t != table);
    workspace
        .custom_column_order
        .remove(&(schema.to_string(), table.to_string()));
    workspace
        .pinned_columns
        .remove(&(schema.to_string(), table.to_string()));
    refresh_result_column_widths(workspace);
}

pub(crate) fn refresh_result_column_widths(workspace: &mut DatabaseWorkspace) {
    let Some(result) = workspace.query_result.as_ref() else {
        workspace.result_column_widths = Rc::new(Vec::new());
        return;
    };
    let (schema, table) = table_key(workspace);
    let widths = result
        .columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            if let Some(custom) =
                workspace
                    .custom_column_widths
                    .get(&(schema.clone(), table.clone(), column.clone()))
            {
                *custom
            } else {
                table_column_width(
                    column,
                    result
                        .column_types
                        .get(index)
                        .map(String::as_str)
                        .unwrap_or_default(),
                )
            }
        })
        .collect();
    workspace.result_column_widths = Rc::new(widths);
}

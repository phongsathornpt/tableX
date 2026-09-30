use std::rc::Rc;
#[cfg(test)]
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use gpui_kit::base::h_flex;
use gpui_kit::base::v_flex;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{Input, InputState},
};
use gpui_kit::{
    Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px, uniform_list,
};

use crate::domain::query::{TableColumnFilter, TableFilterOperator};
use crate::infrastructure::QueryResult;
use crate::infrastructure::postgres::sql::quote_identifier;
use crate::ui::DatabaseWorkspace;
use crate::ui::database_workspace::ActiveCellEditView;

pub(crate) mod cell_editor;
pub(crate) mod filter_dialog;
pub(crate) mod header;
pub(crate) mod pagination;
pub(crate) mod row;

pub(crate) use row::table_column_width;

#[cfg(test)]
pub(crate) use row::{
    flatten_cell_preview, is_inline_editable_cell, is_mono_column_type, result_cell_value,
    visible_cell_prefix,
};

pub(crate) const TABLE_CELL_PREVIEW_CHARS: usize = 160;

#[cfg(test)]
pub(crate) static EAGER_CELL_TOOLTIPS_FOR_BENCHMARK: AtomicBool = AtomicBool::new(false);
#[cfg(test)]
pub(crate) static ROW_SQL_ACTIONS_FOR_BENCHMARK: AtomicBool = AtomicBool::new(true);
#[cfg(test)]
pub(crate) static RESULT_ROW_RENDER_COUNT: AtomicUsize = AtomicUsize::new(0);
#[cfg(test)]
pub(crate) static RESULT_CELL_RENDER_COUNT: AtomicUsize = AtomicUsize::new(0);

#[cfg(test)]
pub(crate) fn set_eager_cell_tooltips_for_benchmark(enabled: bool) {
    EAGER_CELL_TOOLTIPS_FOR_BENCHMARK.store(enabled, Ordering::Relaxed);
}

#[cfg(test)]
pub(crate) fn set_row_sql_actions_for_benchmark(enabled: bool) {
    ROW_SQL_ACTIONS_FOR_BENCHMARK.store(enabled, Ordering::Relaxed);
}

#[cfg(test)]
pub(crate) fn reset_render_counts_for_benchmark() {
    RESULT_ROW_RENDER_COUNT.store(0, Ordering::Relaxed);
    RESULT_CELL_RENDER_COUNT.store(0, Ordering::Relaxed);
}

#[cfg(test)]
pub(crate) fn render_counts_for_benchmark() -> (usize, usize) {
    (
        RESULT_ROW_RENDER_COUNT.load(Ordering::Relaxed),
        RESULT_CELL_RENDER_COUNT.load(Ordering::Relaxed),
    )
}

pub(crate) fn contains_ascii_case_insensitive(value: &str, pattern: &str) -> bool {
    let value = value.as_bytes();
    let pattern = pattern.as_bytes();
    pattern.is_empty()
        || value.windows(pattern.len()).any(|window| {
            window
                .iter()
                .zip(pattern)
                .all(|(left, right)| left.eq_ignore_ascii_case(right))
        })
}

pub(crate) struct AsciiCaseInsensitiveMatcher {
    pattern: Vec<u8>,
    prefix_lengths: Vec<usize>,
}

impl AsciiCaseInsensitiveMatcher {
    pub(crate) fn new(pattern: &str) -> Self {
        let pattern = pattern
            .bytes()
            .map(|byte| byte.to_ascii_lowercase())
            .collect::<Vec<_>>();
        let mut prefix_lengths = vec![0; pattern.len()];
        let mut prefix_length = 0;
        for index in 1..pattern.len() {
            while prefix_length > 0 && pattern[index] != pattern[prefix_length] {
                prefix_length = prefix_lengths[prefix_length - 1];
            }
            if pattern[index] == pattern[prefix_length] {
                prefix_length += 1;
            }
            prefix_lengths[index] = prefix_length;
        }
        Self {
            pattern,
            prefix_lengths,
        }
    }

    pub(crate) fn contains(&self, value: &str) -> bool {
        if self.pattern.is_empty() {
            return true;
        }
        let value = value.as_bytes();
        let mut matched = 0;
        for byte in value {
            let lower = byte.to_ascii_lowercase();
            while matched > 0 && lower != self.pattern[matched] {
                matched = self.prefix_lengths[matched - 1];
            }
            if lower == self.pattern[matched] {
                matched += 1;
                if matched == self.pattern.len() {
                    return true;
                }
            }
        }
        false
    }
}

pub(crate) struct DataGridProps<'a> {
    pub(crate) result: Option<&'a QueryResult>,
    pub(crate) column_widths: Rc<Vec<f32>>,
    pub(crate) table_data_offset: usize,
    pub(crate) table_data_limit: usize,
    pub(crate) table_data_has_next: bool,
    pub(crate) query_running: bool,
    pub(crate) table_data_sort: Option<&'a (String, bool)>,
    pub(crate) table_data_filter_input: Option<&'a Entity<InputState>>,
    pub(crate) table_data_filter: Option<&'a str>,
    pub(crate) filter_column: Option<String>,
    pub(crate) empty_filter: Option<(String, bool)>,
    pub(crate) cached_filtered_row_indices: Option<Rc<Vec<usize>>>,
    pub(crate) filter_pending: bool,
    pub(crate) hidden_columns: std::collections::HashSet<String>,
    pub(crate) result_scroll: Option<&'a gpui_kit::UniformListScrollHandle>,
    pub(crate) horizontal_scroll: Option<&'a gpui_kit::ScrollHandle>,
    pub(crate) workspace_layout: bool,
    pub(crate) table_column_filters: &'a [TableColumnFilter],
    pub(crate) active_cell_edit: Option<ActiveCellEditView>,
    pub(crate) table_filter_editor:
        Option<(Option<String>, TableFilterOperator, Entity<InputState>)>,
    pub(crate) table_preview_loading: bool,
    pub(crate) table_preview_error: Option<&'a str>,
    pub(crate) selected_table: Option<&'a (String, String)>,
    pub(crate) pinned_columns: &'a std::collections::HashSet<String>,
    pub(crate) custom_column_order: Option<&'a [String]>,
}

pub(crate) fn render_result_grid(
    cx: &mut Context<DatabaseWorkspace>,
    props: DataGridProps<'_>,
) -> impl IntoElement {
    let workspace = cx.entity();
    let Some(result) = props.result else {
        if props.table_preview_loading {
            let label = if let Some((schema, table)) = props.selected_table {
                format!("Loading {schema}.{table}…")
            } else {
                "Loading table preview…".to_string()
            };
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap_3()
                .child(
                    div()
                        .w(px(24.))
                        .h(px(24.))
                        .child(Icon::new(gpui_kit::assets::IconName::RefreshCw)),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_base()
                        .child(label),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("Fetching table columns and rows from PostgreSQL…"),
                )
                .into_any_element();
        }

        if let Some(error) = props.table_preview_error {
            let retry_workspace = workspace.clone();
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap_3()
                .p_6()
                .child(
                    v_flex()
                        .w(px(460.))
                        .p_5()
                        .rounded_lg()
                        .bg(cx.theme().secondary)
                        .border_1()
                        .border_color(cx.theme().border)
                        .gap_3()
                        .items_center()
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().foreground)
                                .child("Could not load table"),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(error.to_string()),
                        )
                        .child(
                            Button::new("retry-table-preview")
                                .primary()
                                .small()
                                .icon(Icon::new(gpui_kit::assets::IconName::RefreshCw))
                                .label("Retry")
                                .on_click(move |_, window, cx| {
                                    retry_workspace.update(cx, |this, cx| {
                                        this.retry_preview_table(window, cx);
                                    });
                                }),
                        ),
                )
                .into_any_element();
        }

        let mut empty_state = v_flex()
            .w_full()
            .items_center()
            .justify_center()
            .gap_2()
            .child(Icon::new(gpui_kit::assets::IconName::Table))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Select a table or run a query"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("Choose an object from the navigator to inspect its rows."),
            );
        if props.workspace_layout {
            empty_state = empty_state.flex_1().min_h(px(0.));
        } else {
            empty_state = empty_state
                .p_4()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border);
        }
        return empty_state.into_any_element();
    };

    #[cfg(test)]
    let eager_cell_tooltips = EAGER_CELL_TOOLTIPS_FOR_BENCHMARK.load(Ordering::Relaxed);
    #[cfg(not(test))]
    let eager_cell_tooltips = false;

    let (current_schema, current_table) = if let Some((schema, table)) = props.selected_table {
        (schema.clone(), table.clone())
    } else if let Some(editable) = result.editable.as_ref() {
        (editable.schema.clone(), editable.table.clone())
    } else {
        (String::new(), String::new())
    };

    let mut ordered_indices = Vec::with_capacity(result.columns.len());
    let mut seen_indices = std::collections::HashSet::new();
    if let Some(custom_order) = props.custom_column_order {
        for name in custom_order {
            if let Some(idx) = result
                .columns
                .iter()
                .position(|c| c == name)
                .filter(|idx| seen_indices.insert(*idx))
            {
                ordered_indices.push(idx);
            }
        }
    }
    for idx in 0..result.columns.len() {
        if seen_indices.insert(idx) {
            ordered_indices.push(idx);
        }
    }

    let mut pinned_indices = Vec::new();
    let mut scrollable_indices = Vec::new();
    for &idx in &ordered_indices {
        let col_name = &result.columns[idx];
        if props.hidden_columns.contains(col_name) {
            continue;
        }
        if props.pinned_columns.contains(col_name) {
            pinned_indices.push(idx);
        } else {
            scrollable_indices.push(idx);
        }
    }

    let pinned_gutter_width = if props.workspace_layout { 40.0 } else { 0.0 };
    let total_pinned_width = pinned_gutter_width
        + pinned_indices
            .iter()
            .map(|&idx| props.column_widths.get(idx).copied().unwrap_or(120.0))
            .sum::<f32>();

    let scroll_offset_x = props
        .horizontal_scroll
        .filter(|_| props.workspace_layout)
        .map(|s| (-s.offset().x.as_f32()).max(0.0))
        .unwrap_or(0.0);

    let (visible_scrollable_indices, leading_column_width, trailing_column_width) =
        visible_column_window_with_pinned(
            &scrollable_indices,
            &props.column_widths,
            total_pinned_width,
            props.workspace_layout,
            props.horizontal_scroll,
        );

    let total_columns = result.columns.len();

    let scroll_shift = (leading_column_width - scroll_offset_x).min(0.0);
    let mut scrollable_headers = h_flex()
        .h_full()
        .items_center()
        .gap_0()
        .ml(px(scroll_shift));
    scrollable_headers =
        scrollable_headers.children(visible_scrollable_indices.iter().enumerate().filter_map(
            |(col_pos, &index)| {
                header::render_header_cell(
                    index,
                    result,
                    &props.column_widths,
                    &current_schema,
                    &current_table,
                    false,
                    pinned_indices.len() + col_pos,
                    total_columns,
                    props.table_data_sort,
                    props.table_column_filters,
                    props.table_filter_editor.as_ref(),
                    &workspace,
                    cx,
                )
            },
        ));
    if trailing_column_width > 0. {
        scrollable_headers =
            scrollable_headers.child(div().w(px(trailing_column_width)).flex_shrink_0());
    }
    if result.editable.is_some() && !props.workspace_layout {
        scrollable_headers = scrollable_headers.child(
            div()
                .w(px(112.))
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("Row SQL"),
        );
    }

    let mut header = h_flex()
        .relative()
        .w_full()
        .gap_0()
        .px_2()
        .h(px(56.))
        .flex_shrink_0()
        .border_b_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().table_head)
        .overflow_hidden();

    if total_pinned_width > 0. {
        let mut pinned_headers = h_flex()
            .w(px(total_pinned_width))
            .h_full()
            .flex_shrink_0()
            .items_center()
            .gap_0()
            .bg(cx.theme().table_head)
            .border_r_1()
            .border_color(cx.theme().border);

        if props.workspace_layout {
            pinned_headers = pinned_headers.child(
                h_flex()
                    .w(px(40.))
                    .h_full()
                    .flex_shrink_0()
                    .items_center()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("#"),
            );
        }

        pinned_headers = pinned_headers.children(pinned_indices.iter().enumerate().filter_map(
            |(col_pos, &index)| {
                header::render_header_cell(
                    index,
                    result,
                    &props.column_widths,
                    &current_schema,
                    &current_table,
                    true,
                    col_pos,
                    total_columns,
                    props.table_data_sort,
                    props.table_column_filters,
                    props.table_filter_editor.as_ref(),
                    &workspace,
                    cx,
                )
            },
        ));

        header = header.child(pinned_headers);
    }

    header = header.child(
        div()
            .flex_1()
            .h_full()
            .overflow_hidden()
            .child(scrollable_headers),
    );

    let max_visible_rows = if props.workspace_layout {
        usize::MAX
    } else {
        100
    };
    let filters_active = props.table_data_filter.is_some() || props.empty_filter.is_some();
    let filter_pending =
        props.filter_pending || (filters_active && props.cached_filtered_row_indices.is_none());
    let filtered_row_indices = filters_active
        .then_some(props.cached_filtered_row_indices)
        .flatten();
    let visible_row_count = if filter_pending {
        0
    } else {
        filtered_row_indices
            .as_ref()
            .map_or(result.rows.len().min(max_visible_rows), |indices| {
                indices.len()
            })
    };
    let rows = if filter_pending {
        v_flex()
            .w_full()
            .items_center()
            .justify_center()
            .py_8()
            .child(IconName::Search)
            .child(div().text_sm().child("Filtering loaded rows…"))
            .into_any_element()
    } else if visible_row_count == 0 {
        v_flex()
            .w_full()
            .items_center()
            .gap_2()
            .py_8()
            .child(IconName::Search)
            .child(div().text_sm().child(
                if props.table_data_filter.is_some() || props.empty_filter.is_some() {
                    "No loaded rows match this filter."
                } else {
                    "This table has no rows on the loaded page."
                },
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        if props.table_data_filter.is_some() || props.empty_filter.is_some() {
                            "Clear the filter or load another page."
                        } else {
                            "Try another table or run a different query."
                        },
                    ),
            )
            .into_any_element()
    } else {
        if props.workspace_layout {
            let row_indices = filtered_row_indices;
            let column_widths = props.column_widths.clone();
            let pinned_indices = Rc::new(pinned_indices);
            let visible_scrollable_indices = Rc::new(visible_scrollable_indices);
            let workspace = workspace.clone();
            let active_cell_edit = props.active_cell_edit.clone();
            let scroll = props
                .result_scroll
                .expect("workspace results require a uniform scroll handle");
            uniform_list(
                "query-result-rows",
                visible_row_count,
                cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                    let Some(result) = this.query_result() else {
                        return Vec::new();
                    };
                    range
                        .filter_map(|visible_index| {
                            let source_index = row_indices
                                .as_ref()
                                .map_or(Some(visible_index), |indices| {
                                    indices.get(visible_index).copied()
                                })?;
                            let row = result.rows.get(source_index)?;
                            Some(row::render_result_row(
                                result,
                                row,
                                visible_index,
                                source_index,
                                eager_cell_tooltips,
                                props.table_data_offset,
                                true,
                                &column_widths,
                                &pinned_indices,
                                &visible_scrollable_indices,
                                total_pinned_width,
                                leading_column_width,
                                trailing_column_width,
                                scroll_offset_x,
                                &workspace,
                                active_cell_edit.as_ref(),
                                props.query_running,
                                cx,
                            ))
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .size_full()
            .track_scroll(scroll)
            .into_any_element()
        } else {
            (0..visible_row_count)
                .filter_map(|visible_index| {
                    let source_index = filtered_row_indices
                        .as_ref()
                        .map_or(Some(visible_index), |indices| {
                            indices.get(visible_index).copied()
                        })?;
                    let row = result.rows.get(source_index)?;
                    Some(row::render_result_row(
                        result,
                        row,
                        visible_index,
                        source_index,
                        eager_cell_tooltips,
                        props.table_data_offset,
                        false,
                        &props.column_widths,
                        &pinned_indices,
                        &visible_scrollable_indices,
                        total_pinned_width,
                        leading_column_width,
                        trailing_column_width,
                        scroll_offset_x,
                        &workspace,
                        props.active_cell_edit.as_ref(),
                        props.query_running,
                        cx,
                    ))
                })
                .fold(v_flex().w_full(), |rows, row| rows.child(row))
                .into_any_element()
        }
    };
    let footer = if result
        .editable
        .as_ref()
        .is_some_and(|table| table.primary_key_columns.is_empty())
    {
        "This table has no primary key, so row update SQL is unavailable."
    } else if result.truncated || result.rows.len() > 100 {
        "Showing the first 100 rows; the query result is capped at 500 rows."
    } else {
        ""
    };

    let mut result_heading = h_flex()
        .justify_between()
        .child(
            h_flex()
                .items_center()
                .gap_2()
                .child(IconName::FileText)
                .child(
                    v_flex()
                        .gap_1()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(
                            if result.editable.is_some() {
                                "Rows"
                            } else {
                                "Query results"
                            },
                        ))
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{} columns · scroll horizontally for more · read-only preview",
                                    result.columns.len()
                                )),
                        ),
                ),
        )
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(if filter_pending {
                    "Filtering loaded rows…".to_owned()
                } else if props.table_data_filter.is_some() {
                    format!("{visible_row_count} visible · {} loaded", result.rows.len())
                } else {
                    format!("{} loaded", result.rows.len())
                }),
        );
    if let Some(table) = result.editable.as_ref() {
        let workspace = workspace.clone();
        let insert_sql = format!(
            "INSERT INTO {}.{} DEFAULT VALUES;",
            quote_identifier(&table.schema),
            quote_identifier(&table.table)
        );
        result_heading = result_heading.child(
            Button::new("insert-table-row")
                .outline()
                .xsmall()
                .label("Insert row SQL")
                .on_click(move |_, window, cx| {
                    workspace.update(cx, |this, cx| {
                        this.prepare_query(insert_sql.clone(), window, cx);
                    });
                }),
        );
    }

    let filter_bar = if result.editable.is_some() {
        if let Some(filter_input) = props.table_data_filter_input {
            let apply_workspace = workspace.clone();
            h_flex()
                .items_center()
                .gap_2()
                .w(px(340.))
                .flex_shrink_0()
                .child(Input::new(filter_input).flex_1())
                .child(
                    Button::new("apply-row-filter")
                        .outline()
                        .small()
                        .label("Filter rows")
                        .on_click(move |_, _, cx| {
                            apply_workspace.update(cx, |this, cx| this.apply_table_data_filter(cx))
                        }),
                )
                .child(if props.workspace_layout {
                    div().into_any_element()
                } else {
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(props.table_data_filter.map_or_else(
                            || "Searches loaded rows".to_owned(),
                            |filter| format!("Filter: {filter}"),
                        ))
                        .into_any_element()
                })
                .child(if props.table_data_filter.is_some() {
                    let clear_workspace = workspace.clone();
                    Button::new("clear-row-filter")
                        .ghost()
                        .xsmall()
                        .label("Clear")
                        .on_click(move |_, window, cx| {
                            clear_workspace.update(cx, |this, cx| {
                                this.clear_table_data_filter(window, cx);
                            })
                        })
                        .into_any_element()
                } else {
                    div().into_any_element()
                })
                .into_any_element()
        } else {
            div().into_any_element()
        }
    } else {
        div().into_any_element()
    };

    let workspace_toolbar = if props.workspace_layout {
        let refresh_workspace = workspace.clone();
        let sort_workspace = workspace.clone();
        let size_workspace = workspace.clone();
        let filter_scope_workspace = workspace.clone();
        let empty_filter_workspace = workspace.clone();
        let result_columns = Rc::new(result.columns.clone());
        let filter_columns = result_columns.clone();
        let columns_workspace = workspace.clone();
        let columns_to_toggle = result_columns.clone();
        let hidden_columns_for_menu = props.hidden_columns.clone();
        let visible_column_count = result
            .columns
            .iter()
            .filter(|column| !props.hidden_columns.contains(*column))
            .count();
        let sort_columns = result_columns.clone();
        let filter_columns_for_menu = result_columns;
        h_flex()
            .items_center()
            .gap_2()
            .flex_1()
            .child(
                Button::new("filter-column-scope")
                    .outline()
                    .small()
                    .dropdown_caret(true)
                    .label(props.filter_column.as_deref().unwrap_or("All columns"))
                    .dropdown_menu(move |menu, _, _| {
                        let workspace = filter_scope_workspace.clone();
                        let menu = menu.item(
                            PopupMenuItem::new("All columns")
                                .checked(props.filter_column.is_none())
                                .on_click(move |_, _, cx| {
                                    workspace.update(cx, |this, cx| {
                                        this.set_table_data_filter_column(None, cx)
                                    });
                                }),
                        );
                        filter_columns.iter().fold(menu, |menu, column| {
                            let workspace = filter_scope_workspace.clone();
                            let column_name = column.clone();
                            menu.item(
                                PopupMenuItem::new(column.clone())
                                    .checked(props.filter_column.as_ref() == Some(column))
                                    .on_click(move |_, _, cx| {
                                        workspace.update(cx, |this, cx| {
                                            this.set_table_data_filter_column(
                                                Some(column_name.clone()),
                                                cx,
                                            )
                                        });
                                    }),
                            )
                        })
                    }),
            )
            .child(
                Button::new("add-table-filter")
                    .outline()
                    .small()
                    .dropdown_caret(true)
                    .label(props.empty_filter.as_ref().map_or_else(
                        || "Add filter".to_owned(),
                        |(column, is_empty)| {
                            format!(
                                "{column} {}",
                                if *is_empty { "is empty" } else { "has value" }
                            )
                        },
                    ))
                    .dropdown_menu(move |menu, _, _| {
                        let workspace = empty_filter_workspace.clone();
                        let menu = menu.item(PopupMenuItem::new("Clear value filter").on_click(
                            move |_, _, cx| {
                                workspace.update(cx, |this, cx| {
                                    this.set_table_data_empty_filter(None, cx)
                                });
                            },
                        ));
                        filter_columns_for_menu.iter().fold(menu, |menu, column| {
                            let workspace_empty = empty_filter_workspace.clone();
                            let empty_column = column.clone();
                            let workspace_value = empty_filter_workspace.clone();
                            let value_column = column.clone();
                            menu.item(PopupMenuItem::new(format!("{column} is empty")).on_click(
                                move |_, _, cx| {
                                    workspace_empty.update(cx, |this, cx| {
                                        this.set_table_data_empty_filter(
                                            Some((empty_column.clone(), true)),
                                            cx,
                                        );
                                    });
                                },
                            ))
                            .item(
                                PopupMenuItem::new(format!("{column} has a value")).on_click(
                                    move |_, _, cx| {
                                        workspace_value.update(cx, |this, cx| {
                                            this.set_table_data_empty_filter(
                                                Some((value_column.clone(), false)),
                                                cx,
                                            );
                                        });
                                    },
                                ),
                            )
                        })
                    }),
            )
            .child(
                Button::new("sort-table-rows")
                    .outline()
                    .small()
                    .dropdown_caret(true)
                    .label(props.table_data_sort.map_or_else(
                        || "Sort".to_owned(),
                        |(column, descending)| {
                            format!("{column} {}", if *descending { "↓" } else { "↑" })
                        },
                    ))
                    .dropdown_menu(move |menu, _, _| {
                        sort_columns.iter().fold(menu, |menu, column| {
                            let workspace = sort_workspace.clone();
                            let column_name = column.clone();
                            menu.item(PopupMenuItem::new(column.clone()).on_click(
                                move |_, window, cx| {
                                    workspace.update(cx, |this, cx| {
                                        this.set_table_data_sort(column_name.clone(), window, cx)
                                    });
                                },
                            ))
                        })
                    }),
            )
            .child(div().flex_1())
            .child(
                Button::new("table-page-size")
                    .outline()
                    .small()
                    .dropdown_caret(true)
                    .label(format!("Rows {}", props.table_data_limit))
                    .dropdown_menu(move |menu, _, _| {
                        [25_usize, 50, 100].into_iter().fold(menu, |menu, limit| {
                            let workspace = size_workspace.clone();
                            menu.item(PopupMenuItem::new(format!("{limit} rows")).on_click(
                                move |_, window, cx| {
                                    workspace.update(cx, |this, cx| {
                                        this.set_table_data_limit(limit, window, cx)
                                    });
                                },
                            ))
                        })
                    }),
            )
            .child(
                Button::new("visible-table-columns")
                    .outline()
                    .small()
                    .icon(Icon::new(gpui_kit::assets::IconName::Table))
                    .dropdown_caret(true)
                    .label(format!("Columns ({visible_column_count})"))
                    .dropdown_menu({
                        let reset_workspace = columns_workspace.clone();
                        let s = current_schema.clone();
                        let t = current_table.clone();
                        move |menu, _, _| {
                            let menu = columns_to_toggle.iter().enumerate().fold(
                                menu,
                                |menu, (index, column)| {
                                    let workspace = columns_workspace.clone();
                                    let toggle_columns = columns_to_toggle.clone();
                                    let column_index = index;
                                    menu.item(
                                        PopupMenuItem::new(column.clone())
                                            .checked(!hidden_columns_for_menu.contains(column))
                                            .on_click(move |_, _, cx| {
                                                workspace.update(cx, |this, cx| {
                                                    this.toggle_table_data_column(
                                                        &toggle_columns[column_index],
                                                        toggle_columns.as_ref(),
                                                        cx,
                                                    );
                                                });
                                            }),
                                    )
                                },
                            );
                            let r_ws = reset_workspace.clone();
                            let r_s = s.clone();
                            let r_t = t.clone();
                            menu.item(PopupMenuItem::separator()).item(
                                PopupMenuItem::new("Reset Column Layout").on_click(
                                    move |_, _, cx| {
                                        r_ws.update(cx, |this, _| {
                                            this.reset_column_layout(&r_s, &r_t);
                                        });
                                    },
                                ),
                            )
                        }
                    }),
            )
            .child(
                Button::new("refresh-table-data")
                    .ghost()
                    .small()
                    .icon(Icon::new(gpui_kit::assets::IconName::RefreshCw))
                    .tooltip("Refresh loaded rows")
                    .disabled(props.query_running)
                    .on_click(move |_, window, cx| {
                        refresh_workspace
                            .update(cx, |this, cx| this.refresh_selected_table(window, cx));
                    }),
            )
            .into_any_element()
    } else {
        div().into_any_element()
    };

    let column_filter_chips = if props.workspace_layout && result.editable.is_some() {
        filter_dialog::render_column_filter_chips(&workspace, props.table_column_filters)
            .into_any_element()
    } else {
        div().into_any_element()
    };

    let cell_edit_bar = if props.workspace_layout && result.editable.is_some() {
        cell_editor::render_cell_edit_bar(
            cx,
            &workspace,
            result,
            props.active_cell_edit.as_ref(),
            props.table_data_offset,
            props.query_running,
        )
        .into_any_element()
    } else {
        div().into_any_element()
    };

    if props.workspace_layout {
        let workspace = workspace.clone();
        let row_range = if result.rows.is_empty() {
            "0 rows".to_owned()
        } else {
            let range = format!(
                "Rows {}–{}",
                props.table_data_offset + 1,
                props.table_data_offset + result.rows.len()
            );
            if props.table_data_has_next {
                format!("{range} · more rows available")
            } else {
                range
            }
        };
        v_flex()
            .w_full()
            .flex_1()
            .min_h(px(0.))
            .bg(cx.theme().background)
            .child(
                h_flex()
                    .w_full()
                    .h(px(60.))
                    .items_center()
                    .gap_2()
                    .px_3()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(filter_bar)
                    .child(workspace_toolbar),
            )
            .child(column_filter_chips)
            .child(cell_edit_bar)
            .child({
                let total_scrollable_width: f32 = scrollable_indices
                    .iter()
                    .map(|&idx| props.column_widths.get(idx).copied().unwrap_or(120.0))
                    .sum();

                let shadow_overlay =
                    (total_pinned_width > 0. && scroll_offset_x > 0.0).then(|| {
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(px(total_pinned_width))
                            .w(px(1.))
                            .shadow_md()
                    });

                let horizontal_bar = if props.workspace_layout && total_scrollable_width > 0. {
                    let scroll = props
                        .horizontal_scroll
                        .expect("workspace results require a horizontal scroll handle");
                    Some(
                        div()
                            .id("query-result-horizontal-scroll")
                            .absolute()
                            .bottom_0()
                            .left(px(total_pinned_width))
                            .right_0()
                            .h(px(12.))
                            .overflow_x_scroll()
                            .track_scroll(scroll)
                            .horizontal_scrollbar(scroll)
                            .child(div().w(px(total_scrollable_width)).h(px(1.))),
                    )
                } else {
                    None
                };

                let grid = v_flex()
                    .w_full()
                    .h_full()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(header)
                    .child(if props.workspace_layout {
                        let result_scroll_handle = props
                            .result_scroll
                            .expect("workspace results require a uniform scroll handle");
                        div()
                            .flex_1()
                            .min_h(px(0.))
                            .vertical_scrollbar(result_scroll_handle)
                            .child(rows)
                            .into_any_element()
                    } else {
                        div()
                            .flex_1()
                            .min_h(px(0.))
                            .overflow_y_scrollbar()
                            .child(rows)
                            .into_any_element()
                    });

                if props.workspace_layout {
                    let ws = workspace.clone();
                    div()
                        .id("query-result-grid-container")
                        .relative()
                        .flex_1()
                        .min_h(px(0.))
                        .overflow_hidden()
                        .child(grid)
                        .children(shadow_overlay)
                        .children(horizontal_bar)
                        .on_scroll_wheel(move |event: &gpui_kit::ScrollWheelEvent, window, cx| {
                            let line_height = window.line_height();
                            let delta = event.delta.pixel_delta(line_height);
                            let shift = event.modifiers.shift;

                            let raw_dx = delta.x.as_f32();
                            let raw_dy = delta.y.as_f32();
                            let dx = if shift
                                && raw_dx.abs() < f32::EPSILON
                                && raw_dy.abs() > f32::EPSILON
                            {
                                raw_dy
                            } else {
                                raw_dx
                            };

                            if dx.abs() > f32::EPSILON {
                                ws.update(cx, |this, _| {
                                    this.scroll_horizontal_by(dx);
                                });
                            }
                        })
                        .on_key_down({
                            let ws = workspace.clone();
                            move |event, _, cx| {
                                let cmd_or_ctrl = event.keystroke.modifiers.platform
                                    || event.keystroke.modifiers.control;
                                match event.keystroke.key.as_str() {
                                    "pageup" => {
                                        ws.update(cx, |this, _| {
                                            this.scroll_page_up();
                                        });
                                    }
                                    "pagedown" => {
                                        ws.update(cx, |this, _| {
                                            this.scroll_page_down();
                                        });
                                    }
                                    "home" if cmd_or_ctrl => {
                                        ws.update(cx, |this, _| {
                                            this.scroll_to_first_column();
                                        });
                                    }
                                    "home" => {
                                        ws.update(cx, |this, _| {
                                            this.scroll_to_top();
                                        });
                                    }
                                    "end" if cmd_or_ctrl => {
                                        ws.update(cx, |this, _| {
                                            this.scroll_to_last_column();
                                        });
                                    }
                                    "end" => {
                                        ws.update(cx, |this, _| {
                                            this.scroll_to_bottom();
                                        });
                                    }
                                    _ => {}
                                }
                            }
                        })
                        .into_any_element()
                } else {
                    div()
                        .flex_1()
                        .min_h(px(0.))
                        .overflow_x_scrollbar()
                        .child(grid)
                        .into_any_element()
                }
            })
            .child(
                h_flex()
                    .h(px(40.))
                    .flex_shrink_0()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(if !footer.is_empty() {
                                footer.to_owned()
                            } else if props.table_data_filter.is_some()
                                || props.empty_filter.is_some()
                            {
                                format!("{visible_row_count} visible · {row_range}")
                            } else {
                                row_range
                            }),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                Button::new("previous-data-page")
                                    .ghost()
                                    .xsmall()
                                    .label("Previous")
                                    .disabled(props.query_running || props.table_data_offset == 0)
                                    .on_click({
                                        let workspace = workspace.clone();
                                        move |_, window, cx| {
                                            workspace.update(cx, |this, cx| {
                                                this.previous_table_data_page(window, cx)
                                            })
                                        }
                                    }),
                            )
                            .child(
                                Button::new("next-data-page")
                                    .ghost()
                                    .xsmall()
                                    .label("Next")
                                    .disabled(props.query_running || !props.table_data_has_next)
                                    .on_click(move |_, window, cx| {
                                        workspace.update(cx, |this, cx| {
                                            this.next_table_data_page(window, cx)
                                        })
                                    }),
                            ),
                    ),
            )
            .into_any_element()
    } else {
        v_flex()
            .w_full()
            .gap_2()
            .p_4()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .child(result_heading)
            .child(filter_bar)
            .child(
                div().overflow_x_scrollbar().child(
                    v_flex()
                        .border_1()
                        .border_color(cx.theme().border)
                        .rounded_md()
                        .overflow_hidden()
                        .child(header)
                        .child(rows),
                ),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(footer),
            )
            .child(pagination::render_page_footer(
                cx,
                &workspace,
                result,
                props.table_data_offset,
                props.table_data_limit,
                props.table_data_has_next,
                props.query_running,
            ))
            .into_any_element()
    }
}

#[cfg(test)]
pub(crate) fn result_column_widths(result: &QueryResult) -> Rc<Vec<f32>> {
    Rc::new(
        result
            .columns
            .iter()
            .enumerate()
            .map(|(index, column)| {
                table_column_width(
                    column,
                    result
                        .column_types
                        .get(index)
                        .map(String::as_str)
                        .unwrap_or_default(),
                )
            })
            .collect(),
    )
}

pub(crate) fn visible_column_window_with_pinned(
    scrollable_indices: &[usize],
    column_widths: &[f32],
    total_pinned_width: f32,
    workspace_layout: bool,
    scroll: Option<&gpui_kit::ScrollHandle>,
) -> (Vec<usize>, f32, f32) {
    let Some(scroll) = scroll.filter(|_| workspace_layout) else {
        return (scrollable_indices.to_vec(), 0., 0.);
    };
    let viewport_width = scroll.bounds().size.width.as_f32();
    if viewport_width <= 0. {
        return (scrollable_indices.to_vec(), 0., 0.);
    }

    let viewport_left = (-scroll.offset().x.as_f32()).max(0.);
    let viewport_right = viewport_left + viewport_width;
    const COLUMN_OVERSCAN_PX: f32 = 250.0;
    let buffered_viewport_left = (viewport_left - COLUMN_OVERSCAN_PX).max(0.);
    let buffered_viewport_right = viewport_right + COLUMN_OVERSCAN_PX;
    let mut column_left = total_pinned_width;
    let mut first_visible_left = None;
    let mut visible_columns = Vec::new();
    let mut trailing_width = 0.;

    for &index in scrollable_indices {
        let width = column_widths.get(index).copied().unwrap_or(120.0);
        let column_right = column_left + width;
        if column_right > buffered_viewport_left && column_left < buffered_viewport_right {
            first_visible_left.get_or_insert(column_left);
            visible_columns.push(index);
        } else if first_visible_left.is_some() && column_left >= buffered_viewport_right {
            trailing_width += width;
        }
        column_left = column_right;
    }

    let Some(first_visible_left) = first_visible_left else {
        return (scrollable_indices.to_vec(), 0., 0.);
    };
    (
        visible_columns,
        first_visible_left - total_pinned_width,
        trailing_width,
    )
}

#[cfg(test)]
pub(crate) fn visible_column_window(
    columns: &[String],
    column_widths: &[f32],
    hidden_columns: &std::collections::HashSet<String>,
    workspace_layout: bool,
    scroll: Option<&gpui_kit::ScrollHandle>,
) -> (Vec<usize>, f32, f32) {
    let unpinned_indices: Vec<usize> = columns
        .iter()
        .enumerate()
        .filter_map(|(index, name)| (!hidden_columns.contains(name)).then_some(index))
        .collect();
    let total_pinned_width = if workspace_layout { 40. } else { 0. };
    visible_column_window_with_pinned(
        &unpinned_indices,
        column_widths,
        total_pinned_width,
        workspace_layout,
        scroll,
    )
}

#[cfg(test)]
#[path = "../../../../tests/unit/ui/components/data_grid.rs"]
mod tests;

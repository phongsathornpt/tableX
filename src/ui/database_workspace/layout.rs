use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, resizable_panel, v_resizable};
use gpui_kit::{
    Context, Entity, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px,
};

use super::{ActiveCellEditView, DatabaseWorkspace, QueryDockTab};
use crate::domain::query::{TableColumnFilter, TableFilterOperator};
use crate::infrastructure::QueryResult;
use crate::ui::components::data_grid::{DataGridProps, render_result_grid};
use crate::ui::components::notice::{self, Notice, NoticeLevel};
use crate::ui::components::sql_console::{SqlConsoleProps, render_workspace_dock};

pub(crate) struct WorkspaceLayoutProps<'a> {
    pub(crate) notice: Option<&'a Notice>,
    pub(crate) selected_table: Option<&'a (String, String)>,
    pub(crate) query_input: &'a Entity<TextareaState>,
    pub(crate) query_result: Option<&'a QueryResult>,
    pub(crate) result_column_widths: Rc<Vec<f32>>,
    pub(crate) query_running: bool,
    pub(crate) write_confirmation_pending: bool,
    pub(crate) table_data_offset: usize,
    pub(crate) table_data_limit: usize,
    pub(crate) table_data_has_next: bool,
    pub(crate) table_data_sort: Option<&'a (String, bool)>,
    pub(crate) table_data_filter_input: &'a Entity<InputState>,
    pub(crate) table_data_filter: Option<&'a str>,
    pub(crate) table_data_filter_column: Option<String>,
    pub(crate) table_data_empty_filter: Option<(String, bool)>,
    pub(crate) filtered_table_data_rows: Option<Rc<Vec<usize>>>,
    pub(crate) table_data_filter_pending: bool,
    pub(crate) hidden_table_data_columns: HashSet<String>,
    pub(crate) table_result_scroll: &'a gpui_kit::UniformListScrollHandle,
    pub(crate) table_result_horizontal_scroll: &'a gpui_kit::ScrollHandle,
    pub(crate) compact_layout: bool,
    pub(crate) query_dock_tab: QueryDockTab,
    pub(crate) table_column_filters: &'a [TableColumnFilter],
    pub(crate) active_cell_edit: Option<ActiveCellEditView>,
    pub(crate) table_filter_editor:
        Option<(Option<String>, TableFilterOperator, Entity<InputState>)>,
    pub(crate) sql_console_expanded: bool,
    pub(crate) table_preview_loading: bool,
    pub(crate) table_preview_error: Option<&'a str>,
    pub(crate) pinned_columns: &'a HashSet<String>,
    pub(crate) custom_column_order: Option<&'a [String]>,
}

pub(crate) fn render_workspace(
    cx: &mut Context<DatabaseWorkspace>,
    props: WorkspaceLayoutProps<'_>,
) -> impl IntoElement {
    let relation = props.selected_table.cloned().or_else(|| {
        props
            .query_result
            .and_then(|result| result.editable.as_ref())
            .map(|table| (table.schema.clone(), table.table.clone()))
    });

    let data_grid_props = DataGridProps {
        result: props.query_result,
        column_widths: props.result_column_widths.clone(),
        table_data_offset: props.table_data_offset,
        table_data_limit: props.table_data_limit,
        table_data_has_next: props.table_data_has_next,
        query_running: props.query_running,
        table_data_sort: props.table_data_sort,
        table_data_filter_input: Some(props.table_data_filter_input),
        table_data_filter: props.table_data_filter,
        filter_column: props.table_data_filter_column,
        empty_filter: props.table_data_empty_filter,
        cached_filtered_row_indices: props.filtered_table_data_rows.clone(),
        filter_pending: props.table_data_filter_pending,
        hidden_columns: props.hidden_table_data_columns,
        result_scroll: Some(props.table_result_scroll),
        horizontal_scroll: Some(props.table_result_horizontal_scroll),
        workspace_layout: true,
        table_column_filters: props.table_column_filters,
        active_cell_edit: props.active_cell_edit.clone(),
        table_filter_editor: props.table_filter_editor.clone(),
        table_preview_loading: props.table_preview_loading,
        table_preview_error: props.table_preview_error,
        selected_table: props.selected_table,
        pinned_columns: props.pinned_columns,
        custom_column_order: props.custom_column_order,
    };

    v_flex()
        .size_full()
        .flex_1()
        .min_w(px(0.))
        .bg(cx.theme().background)
        .text_color(cx.theme().foreground)
        .child(
            if let Some(notice) = props.notice.filter(|n| n.level != NoticeLevel::Success) {
                notice::render(cx, notice).into_any_element()
            } else {
                div().into_any_element()
            },
        )
        .child(
            v_flex()
                .flex_1()
                .min_h(px(0.))
                .gap_0()
                .px_3()
                .pt_2()
                .child(
                    h_flex()
                        .h(px(52.))
                        .justify_between()
                        .items_center()
                        .px_1()
                        .pb_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(if let Some((schema, table)) = relation.as_ref() {
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_lg()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(cx.theme().primary)
                                                .child(schema.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child("›"),
                                        )
                                        .child(
                                            div()
                                                .text_lg()
                                                .font_weight(FontWeight::BOLD)
                                                .child(table.clone()),
                                        )
                                        .into_any_element()
                                } else {
                                    div()
                                        .text_lg()
                                        .font_weight(FontWeight::BOLD)
                                        .child("Database Workspace")
                                        .into_any_element()
                                })
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(relation.as_ref().map_or_else(
                                            || "Browse tables and run safe queries.".to_owned(),
                                            |(schema, _)| {
                                                if props.table_preview_loading {
                                                    format!("Schema {schema} · Loading rows…")
                                                } else {
                                                    let columns = props
                                                        .query_result
                                                        .map(|result| result.columns.len())
                                                        .unwrap_or_default();
                                                    let rows = props
                                                        .query_result
                                                        .map(|result| result.rows.len())
                                                        .unwrap_or_default();
                                                    format!(
                                                        "Schema {schema} · {columns} columns · {rows} rows loaded"
                                                    )
                                                }
                                            },
                                        )),
                                ),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(if props.compact_layout {
                                    Button::new("show-table-sidebar")
                                        .ghost()
                                        .xsmall()
                                        .label("Tables")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_table_sidebar(cx)
                                        }))
                                        .into_any_element()
                                } else {
                                    div().into_any_element()
                                })
                                .child(
                                    Button::new("toggle-sql-console")
                                        .ghost()
                                        .xsmall()
                                        .icon(Icon::new(gpui_kit::assets::IconName::Terminal))
                                        .label(if props.sql_console_expanded {
                                            "Hide SQL"
                                        } else {
                                            "SQL Console"
                                        })
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.toggle_sql_console(window, cx);
                                        })),
                                ),
                        ),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_h(px(0.))
                        .child(if props.sql_console_expanded {
                            v_resizable("tablex-data-sql-split")
                                .child(
                                    resizable_panel()
                                        .size(px(660.))
                                        .size_range(px(300.)..px(920.))
                                        .child(render_result_grid(cx, data_grid_props)),
                                )
                                .child(
                                    resizable_panel()
                                        .size(px(260.))
                                        .size_range(px(180.)..px(480.))
                                        .child(render_workspace_dock(
                                            cx,
                                            SqlConsoleProps {
                                                query_input: props.query_input,
                                                query_result: props.query_result,
                                                query_running: props.query_running,
                                                write_confirmation_pending: props
                                                    .write_confirmation_pending,
                                                active_tab: props.query_dock_tab,
                                            },
                                        )),
                                )
                                .into_any_element()
                        } else {
                            render_result_grid(cx, data_grid_props).into_any_element()
                        }),
                ),
        )
}

use gpui_kit::base::{Selectable as _, h_flex, v_flex};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{Textarea, TextareaState},
};
use gpui_kit::{
    Context, Entity, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px,
};

use crate::infrastructure::QueryResult;
use crate::ui::DatabaseWorkspace;
use crate::ui::database_workspace::QueryDockTab;

pub(crate) struct SqlConsoleProps<'a> {
    pub(crate) query_input: &'a Entity<TextareaState>,
    pub(crate) query_result: Option<&'a QueryResult>,
    pub(crate) query_running: bool,
    pub(crate) write_confirmation_pending: bool,
    pub(crate) active_tab: QueryDockTab,
}

pub(crate) fn render_workspace_dock(
    cx: &mut Context<DatabaseWorkspace>,
    props: SqlConsoleProps<'_>,
) -> impl IntoElement {
    let query_selected = props.active_tab == QueryDockTab::Query;
    let results_selected = props.active_tab == QueryDockTab::Results;
    let query_workspace = cx.entity();
    let format_workspace = query_workspace.clone();
    let run_workspace = query_workspace.clone();
    let write_workspace = query_workspace.clone();
    v_flex()
        .size_full()
        .min_h(px(0.))
        .bg(cx.theme().background)
        .child(
            h_flex()
                .h(px(42.))
                .items_center()
                .justify_between()
                .px_3()
                .border_b_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().secondary)
                .child(
                    h_flex()
                        .h_full()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new("query-dock-tab")
                                .ghost()
                                .small()
                                .icon(IconName::FileText)
                                .label("Query")
                                .selected(query_selected)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.set_query_dock_tab(QueryDockTab::Query, window, cx)
                                })),
                        )
                        .child(
                            Button::new("results-dock-tab")
                                .ghost()
                                .small()
                                .icon(Icon::new(gpui_kit::assets::IconName::Table))
                                .label("Results")
                                .selected(results_selected)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.set_query_dock_tab(QueryDockTab::Results, window, cx)
                                })),
                        ),
                )
                .child(
                    div()
                        .w(px(32.))
                        .h(px(4.))
                        .rounded_full()
                        .bg(cx.theme().border),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("PostgreSQL"),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1()
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .bg(cx.theme().accent)
                                .child(Icon::new(gpui_kit::assets::IconName::LockKeyhole))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().accent_foreground)
                                        .child("Read only"),
                                ),
                        )
                        .child(
                            Button::new("format-query-dock")
                                .ghost()
                                .xsmall()
                                .label("Format")
                                .on_click(move |_, window, cx| {
                                    format_workspace
                                        .update(cx, |this, cx| this.format_query(window, cx));
                                }),
                        )
                        .child(
                            Button::new("run-query-dock")
                                .primary()
                                .small()
                                .icon(IconName::Play)
                                .label(if props.query_running {
                                    "Running…"
                                } else {
                                    "Run"
                                })
                                .disabled(props.query_running)
                                .on_click(move |_, _, cx| {
                                    run_workspace.update(cx, |this, cx| this.execute_query(cx));
                                }),
                        )
                        .child(
                            Button::new("run-write-query-dock")
                                .danger()
                                .small()
                                .label(if props.write_confirmation_pending {
                                    "Confirm write"
                                } else {
                                    "Run write"
                                })
                                .disabled(props.query_running)
                                .on_click(move |_, _, cx| {
                                    write_workspace
                                        .update(cx, |this, cx| this.execute_write_query(cx));
                                }),
                        )
                        .child(
                            Button::new("collapse-query-dock")
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(gpui_kit::assets::IconName::PanelBottomClose))
                                .tooltip("Hide SQL Console")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_sql_console(window, cx);
                                })),
                        ),
                ),
        )
        .child(if query_selected {
            v_flex()
                .flex_1()
                .min_h(px(0.))
                .px_3()
                .py_2()
                .gap_1()
                .child(Textarea::new(props.query_input).flex_1().w_full())
                .child(
                    h_flex()
                        .h(px(20.))
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(IconName::Info)
                        .child("One read-only statement · result limit 500 rows"),
                )
                .into_any_element()
        } else {
            v_flex()
                .flex_1()
                .min_h(px(0.))
                .justify_center()
                .items_center()
                .gap_2()
                .child(Icon::new(gpui_kit::assets::IconName::Table))
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                    if props.query_result.is_some() {
                        "Query results are shown in the data canvas"
                    } else {
                        "No query results yet"
                    },
                ))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(props.query_result.map_or_else(
                            || "Run a query to populate the table view.".to_owned(),
                            |result| {
                                format!(
                                    "{} rows · {} columns",
                                    result.rows.len(),
                                    result.columns.len()
                                )
                            },
                        )),
                )
                .into_any_element()
        })
}

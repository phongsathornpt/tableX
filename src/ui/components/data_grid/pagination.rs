use gpui_kit::base::h_flex;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
};
use gpui_kit::{Context, Entity, IntoElement, ParentElement as _, Styled as _, div};

use crate::infrastructure::QueryResult;
use crate::ui::DatabaseWorkspace;

pub(crate) fn render_page_footer(
    cx: &mut Context<DatabaseWorkspace>,
    workspace: &Entity<DatabaseWorkspace>,
    result: &QueryResult,
    table_data_offset: usize,
    table_data_limit: usize,
    table_data_has_next: bool,
    query_running: bool,
) -> impl IntoElement {
    if result.editable.is_none() {
        return div().into_any_element();
    }

    let page_size_menu = {
        let workspace = workspace.clone();
        Button::new("table-page-size")
            .outline()
            .xsmall()
            .label(format!("Page size: {table_data_limit}"))
            .dropdown_menu(move |menu, _, _| {
                [25_usize, 50, 100].into_iter().fold(menu, |menu, limit| {
                    let workspace = workspace.clone();
                    menu.item(PopupMenuItem::new(format!("Rows {limit}")).on_click(
                        move |_, window, cx| {
                            workspace
                                .update(cx, |this, cx| this.set_table_data_limit(limit, window, cx))
                        },
                    ))
                })
            })
    };

    let row_range = if result.rows.is_empty() {
        "0 rows".to_owned()
    } else {
        format!(
            "Rows {}–{}",
            table_data_offset + 1,
            table_data_offset + result.rows.len()
        )
    };

    h_flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(format!("{row_range} · page size {table_data_limit}")),
        )
        .child(page_size_menu)
        .child(
            h_flex()
                .gap_1()
                .child(
                    Button::new("previous-data-page")
                        .ghost()
                        .xsmall()
                        .label("Prev")
                        .disabled(query_running || table_data_offset == 0)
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
                        .disabled(query_running || !table_data_has_next)
                        .on_click({
                            let workspace = workspace.clone();
                            move |_, window, cx| {
                                workspace
                                    .update(cx, |this, cx| this.next_table_data_page(window, cx))
                            }
                        }),
                ),
        )
        .into_any_element()
}

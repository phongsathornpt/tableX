use gpui_kit::base::h_flex;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::{Context, Entity, IntoElement, ParentElement as _, Styled as _, div};

use crate::infrastructure::QueryResult;
use crate::ui::DatabaseWorkspace;
use crate::ui::database_workspace::ActiveCellEditView;

pub(crate) fn render_cell_edit_bar(
    cx: &mut Context<DatabaseWorkspace>,
    workspace: &Entity<DatabaseWorkspace>,
    result: &QueryResult,
    active_cell_edit: Option<&ActiveCellEditView>,
    table_data_offset: usize,
    query_running: bool,
) -> impl IntoElement {
    let Some(edit) = active_cell_edit else {
        return div().into_any_element();
    };

    let editing_null = edit.set_null;
    let column = result
        .columns
        .get(edit.column_index)
        .map(String::as_str)
        .unwrap_or("cell");
    let row_label = table_data_offset + edit.row_index + 1;
    let null_workspace = workspace.clone();
    let save_workspace = workspace.clone();
    let cancel_workspace = workspace.clone();

    h_flex()
        .w_full()
        .items_center()
        .gap_2()
        .px_3()
        .py_1()
        .border_b_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().secondary)
        .child(
            div()
                .flex_1()
                .text_sm()
                .child(format!("Editing {column} · row {row_label}")),
        )
        .child(
            Button::new("cell-edit-null-toggle")
                .outline()
                .xsmall()
                .label(if editing_null {
                    "Restore value"
                } else {
                    "Set SQL NULL"
                })
                .disabled(query_running)
                .on_click(move |_, _, cx| {
                    null_workspace
                        .update(cx, |this, cx| this.set_cell_edit_null(!editing_null, cx));
                }),
        )
        .child(
            Button::new("cell-edit-save")
                .primary()
                .xsmall()
                .label("Save")
                .disabled(query_running)
                .on_click(move |_, _, cx| {
                    save_workspace.update(cx, |this, cx| this.save_table_cell_edit(cx));
                }),
        )
        .child(
            Button::new("cell-edit-cancel")
                .ghost()
                .xsmall()
                .label("Cancel")
                .disabled(query_running)
                .on_click(move |_, _, cx| {
                    cancel_workspace.update(cx, |this, cx| this.cancel_table_cell_edit(cx));
                }),
        )
        .into_any_element()
}

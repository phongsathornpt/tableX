use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::{Selectable as _, h_flex, v_flex};
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{Input, InputState},
};
use gpui_kit::{
    AnyElement, AppContext as _, ClipboardItem, Context, DragMoveEvent, ElementId, Entity,
    FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use crate::domain::query::{TableColumnFilter, TableFilterOperator};
use crate::infrastructure::QueryResult;
use crate::ui::DatabaseWorkspace;
use crate::ui::database_workspace::{MAX_ENUM_MENU_OPTIONS, MoveDirection};

use super::filter_dialog::{table_filter_operator_label, table_filter_operators};

#[derive(Clone)]
struct ColumnDragGhost {
    column: String,
}

impl Render for ColumnDragGhost {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_1()
            .rounded_md()
            .bg(cx.theme().primary)
            .text_color(cx.theme().primary_foreground)
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .shadow_md()
            .child(self.column.clone())
    }
}

#[derive(Clone)]
struct EmptyDragPreview;

impl Render for EmptyDragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[derive(Clone)]
struct ResizeColumnDrag {
    schema: String,
    table: String,
    column: String,
    initial_width: f32,
    start_x: Rc<Cell<Option<f32>>>,
}

#[allow(clippy::too_many_arguments)]
fn build_column_menu(
    menu: PopupMenu,
    workspace: Entity<DatabaseWorkspace>,
    schema: String,
    table: String,
    column_name: String,
    is_pinned: bool,
    col_pos: usize,
    total_columns: usize,
) -> PopupMenu {
    let pin_workspace = workspace.clone();
    let pin_schema = schema.clone();
    let pin_table = table.clone();
    let pin_column = column_name.clone();
    let pin_label = if is_pinned {
        "Unpin column"
    } else {
        "Pin column"
    };

    let autofit_workspace = workspace.clone();
    let autofit_schema = schema.clone();
    let autofit_table = table.clone();
    let autofit_column = column_name.clone();

    let move_left_workspace = workspace.clone();
    let move_left_schema = schema.clone();
    let move_left_table = table.clone();
    let move_left_column = column_name.clone();

    let move_right_workspace = workspace.clone();
    let move_right_schema = schema.clone();
    let move_right_table = table.clone();
    let move_right_column = column_name.clone();

    let hide_workspace = workspace.clone();
    let hide_column = column_name.clone();

    let copy_column = column_name;

    menu.item(PopupMenuItem::new(pin_label).on_click(move |_, _, cx| {
        pin_workspace.update(cx, |this, _| {
            this.toggle_pin_column(&pin_schema, &pin_table, &pin_column);
        });
    }))
    .item(
        PopupMenuItem::new("Auto-fit width").on_click(move |_, _, cx| {
            autofit_workspace.update(cx, |this, _| {
                this.autofit_column_width(&autofit_schema, &autofit_table, &autofit_column);
            });
        }),
    )
    .item(PopupMenuItem::separator())
    .item(
        PopupMenuItem::new("Move Left")
            .disabled(col_pos == 0)
            .on_click(move |_, _, cx| {
                move_left_workspace.update(cx, |this, _| {
                    this.move_column(
                        &move_left_schema,
                        &move_left_table,
                        &move_left_column,
                        MoveDirection::Left,
                    );
                });
            }),
    )
    .item(
        PopupMenuItem::new("Move Right")
            .disabled(col_pos + 1 >= total_columns)
            .on_click(move |_, _, cx| {
                move_right_workspace.update(cx, |this, _| {
                    this.move_column(
                        &move_right_schema,
                        &move_right_table,
                        &move_right_column,
                        MoveDirection::Right,
                    );
                });
            }),
    )
    .item(PopupMenuItem::separator())
    .item(PopupMenuItem::new("Hide Column").on_click(move |_, _, cx| {
        hide_workspace.update(cx, |this, cx| {
            this.hide_table_data_column(&hide_column, cx);
        });
    }))
    .item(
        PopupMenuItem::new("Copy Column Name").on_click(move |_, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(copy_column.clone()));
        }),
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_header_cell(
    index: usize,
    result: &QueryResult,
    column_widths: &[f32],
    schema: &str,
    table: &str,
    is_pinned: bool,
    col_pos: usize,
    total_columns: usize,
    table_data_sort: Option<&(String, bool)>,
    table_column_filters: &[TableColumnFilter],
    table_filter_editor: Option<&(Option<String>, TableFilterOperator, Entity<InputState>)>,
    workspace: &Entity<DatabaseWorkspace>,
    cx: &mut Context<DatabaseWorkspace>,
) -> Option<AnyElement> {
    let column = result.columns.get(index)?;
    let column_type = result
        .column_types
        .get(index)
        .cloned()
        .unwrap_or_else(|| "unknown".to_owned());
    let sortable = result.editable.is_some();
    let sort_direction = if sortable {
        table_data_sort.and_then(|(sorted_column, descending)| {
            (sorted_column == column).then_some(*descending)
        })
    } else {
        None
    };
    let is_sorted = sort_direction.is_some();
    let column_width = column_widths.get(index).copied().unwrap_or(120.0);
    let column_name = column.clone();
    let sort_workspace = workspace.clone();
    let filter_workspace = workspace.clone();
    let filter_column_name = column.clone();
    let filter_is_active = table_column_filters
        .iter()
        .any(|filter| filter.column == *column);
    let enum_values = result
        .column_enum_values
        .get(index)
        .and_then(Option::as_ref)
        .filter(|values| values.len() <= MAX_ENUM_MENU_OPTIONS)
        .cloned()
        .unwrap_or_default();
    let operators = table_filter_operators(&column_type);
    let filter_button = Button::new(format!("filter-column-{index}"))
        .ghost()
        .xsmall()
        .icon(Icon::new(gpui_kit::assets::IconName::ListFilter))
        .selected(filter_is_active)
        .accessibility_label(if filter_is_active {
            format!("Edit filter for {column}")
        } else {
            format!("Filter {column}")
        })
        .tooltip(if filter_is_active {
            format!("Edit filter for {column}")
        } else {
            format!("Filter {column}")
        });
    let filter_control = if result.editable.is_some() {
        let content_filter_editor = table_filter_editor.cloned();
        Popover::new(format!("column-filter-popover-{index}"))
            .trigger(filter_button)
            .on_open_change({
                let workspace = filter_workspace.clone();
                let column = filter_column_name.clone();
                move |open, window, cx| {
                    if *open {
                        workspace.update(cx, |this, cx| {
                            this.open_table_filter_editor(column.clone(), window, cx)
                        });
                    }
                }
            })
            .content(move |_, _window, _cx| {
                let Some((editing_column, selected_operator, input)) =
                    content_filter_editor.clone()
                else {
                    return div().into_any_element();
                };
                if editing_column.as_deref() != Some(filter_column_name.as_str()) {
                    return div().into_any_element();
                }
                let operator_label = table_filter_operator_label(selected_operator);
                let menu_workspace = filter_workspace.clone();
                let menu_operators = operators.clone();
                let operator_menu = Button::new(format!("filter-operator-{index}"))
                    .outline()
                    .small()
                    .dropdown_caret(true)
                    .label(operator_label)
                    .dropdown_menu(move |menu, _, _| {
                        menu_operators.iter().fold(menu, |menu, (operator, label)| {
                            let workspace = menu_workspace.clone();
                            let operator_value = *operator;
                            menu.item(
                                PopupMenuItem::new(*label)
                                    .checked(operator_value == selected_operator)
                                    .on_click(move |_, _, cx| {
                                        workspace.update(cx, |this, cx| {
                                            this.set_table_filter_editor_operator(
                                                operator_value,
                                                cx,
                                            )
                                        });
                                    }),
                            )
                        })
                    });
                let is_null_operator = matches!(
                    selected_operator,
                    TableFilterOperator::IsNull | TableFilterOperator::IsNotNull
                );
                let apply_workspace = filter_workspace.clone();
                let clear_workspace = filter_workspace.clone();
                let clear_column = filter_column_name.clone();
                let value_control = if enum_values.is_empty() {
                    Input::new(&input).w_full().into_any_element()
                } else {
                    let values_for_menu = enum_values.clone();
                    let workspace_for_value = filter_workspace.clone();
                    h_flex()
                        .gap_1()
                        .child(Input::new(&input).flex_1())
                        .child(
                            Button::new(format!("enum-filter-values-{index}"))
                                .outline()
                                .small()
                                .dropdown_caret(true)
                                .label("Values")
                                .dropdown_menu(move |menu, _, _| {
                                    values_for_menu.iter().fold(menu, |menu, value| {
                                        let workspace = workspace_for_value.clone();
                                        let value = value.clone();
                                        menu.item(PopupMenuItem::new(value.clone()).on_click(
                                            move |_, window, cx| {
                                                workspace.update(cx, |this, cx| {
                                                    this.set_table_filter_input(
                                                        value.clone(),
                                                        window,
                                                        cx,
                                                    )
                                                });
                                            },
                                        ))
                                    })
                                }),
                        )
                        .into_any_element()
                };
                v_flex()
                    .w(px(272.))
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("Filter {filter_column_name}")),
                    )
                    .child(operator_menu)
                    .child(if is_null_operator {
                        div().into_any_element()
                    } else {
                        value_control
                    })
                    .child(
                        h_flex()
                            .justify_between()
                            .child(
                                Button::new(format!("clear-column-filter-{index}"))
                                    .ghost()
                                    .small()
                                    .label("Clear")
                                    .on_click(move |_, window, cx| {
                                        clear_workspace.update(cx, |this, cx| {
                                            this.clear_table_column_filter(
                                                &clear_column,
                                                window,
                                                cx,
                                            )
                                        });
                                    }),
                            )
                            .child(
                                Button::new(format!("apply-column-filter-{index}"))
                                    .primary()
                                    .small()
                                    .label("Apply")
                                    .on_click(move |_, window, cx| {
                                        apply_workspace.update(cx, |this, cx| {
                                            this.apply_table_column_filter(window, cx)
                                        });
                                    }),
                            ),
                    )
                    .into_any_element()
            })
            .into_any_element()
    } else {
        div().w(px(0.)).into_any_element()
    };
    let sort_accessibility_label = match (sortable, sort_direction) {
        (false, _) => {
            format!("{column_name}, {column_type}. Sorting is unavailable for query results.")
        }
        (true, Some(true)) => {
            format!("Sort by {column_name}, currently descending. Activate to sort ascending.")
        }
        (true, Some(false)) => {
            format!("Sort by {column_name}, currently ascending. Activate to sort descending.")
        }
        (true, None) => format!("Sort by {column_name} ascending."),
    };
    let sort_tooltip = if sortable {
        match sort_direction {
            Some(true) => format!("{column_name} · {column_type} · Sorted descending"),
            Some(false) => format!("{column_name} · {column_type} · Sorted ascending"),
            None => format!("{column_name} · {column_type} · Sort ascending"),
        }
    } else {
        format!("{column_name} · {column_type} · Sort with SQL ORDER BY")
    };
    let sort_indicator = match sort_direction {
        Some(true) => "↓",
        Some(false) => "↑",
        None => "",
    };
    let column_label = v_flex()
        .w_full()
        .min_w(px(0.))
        .gap_0()
        .child(
            div()
                .w_full()
                .min_w(px(0.))
                .text_sm()
                .font_weight(if is_sorted {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .whitespace_nowrap()
                .text_ellipsis()
                .child(column_name.clone()),
        )
        .child(
            h_flex()
                .w_full()
                .min_w(px(0.))
                .items_center()
                .justify_between()
                .gap_1()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(column_type.clone()),
                )
                .child(if is_sorted {
                    div()
                        .flex_shrink_0()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().primary)
                        .child(sort_indicator)
                        .into_any_element()
                } else {
                    div().into_any_element()
                }),
        );
    let sort_control = if sortable {
        Button::new(format!("sort-column-{index}"))
            .ghost()
            .flex_1()
            .min_w(px(0.))
            .small()
            .h(px(56.))
            .justify_start()
            .px_1()
            .accessibility_label(sort_accessibility_label)
            .tooltip(sort_tooltip)
            .child(column_label)
            .on_click(move |_, window, cx| {
                sort_workspace.update(cx, |this, cx| {
                    this.set_table_data_sort(column_name.clone(), window, cx)
                })
            })
            .into_any_element()
    } else {
        div()
            .flex_1()
            .min_w(px(0.))
            .h(px(56.))
            .px_1()
            .items_center()
            .child(column_label)
            .into_any_element()
    };

    let menu_workspace = workspace.clone();
    let menu_schema = schema.to_string();
    let menu_table = table.to_string();
    let menu_column = column.clone();
    let column_menu_btn = Button::new(format!("column-menu-{index}"))
        .ghost()
        .xsmall()
        .icon(Icon::new(gpui_kit::assets::IconName::Ellipsis))
        .tooltip("Column options")
        .dropdown_menu({
            let ws = menu_workspace;
            let s = menu_schema;
            let t = menu_table;
            let c = menu_column;
            move |menu, _, _| {
                build_column_menu(
                    menu,
                    ws.clone(),
                    s.clone(),
                    t.clone(),
                    c.clone(),
                    is_pinned,
                    col_pos,
                    total_columns,
                )
            }
        });

    let start_x = Rc::new(std::cell::Cell::new(None));
    let resize_drag = ResizeColumnDrag {
        schema: schema.to_string(),
        table: table.to_string(),
        column: column.clone(),
        initial_width: column_width,
        start_x: start_x.clone(),
    };
    let resize_workspace = workspace.clone();
    let autofit_workspace = workspace.clone();
    let autofit_schema = schema.to_string();
    let autofit_table = table.to_string();
    let autofit_col = column.clone();
    let resize_handle = div()
        .id(ElementId::from(SharedString::from(format!(
            "col-resize-{index}"
        ))))
        .absolute()
        .top_0()
        .bottom_0()
        .right(px(-3.))
        .w(px(7.))
        .cursor_col_resize()
        .on_drag(resize_drag, |_, _, _, cx| cx.new(|_| EmptyDragPreview))
        .on_drag_move(move |event: &DragMoveEvent<ResizeColumnDrag>, _, cx| {
            let (schema, table, column, new_width) = {
                let drag = event.drag(cx);
                let current_x = event.event.position.x.as_f32();
                let start = match drag.start_x.get() {
                    Some(s) => s,
                    None => {
                        drag.start_x.set(Some(current_x));
                        current_x
                    }
                };
                let delta = current_x - start;
                let new_width = (drag.initial_width + delta).clamp(80.0, 500.0);
                (
                    drag.schema.clone(),
                    drag.table.clone(),
                    drag.column.clone(),
                    new_width,
                )
            };
            resize_workspace.update(cx, |this, _| {
                this.set_column_width(&schema, &table, &column, new_width);
            });
        })
        .on_click(move |event, _, cx| {
            if event.click_count() >= 2 {
                autofit_workspace.update(cx, |this, _| {
                    this.autofit_column_width(&autofit_schema, &autofit_table, &autofit_col);
                });
            }
        });

    let reorder_workspace = workspace.clone();
    let reorder_schema = schema.to_string();
    let reorder_table = table.to_string();
    let reorder_col_name = column.clone();
    let right_click_ws = workspace.clone();
    let right_click_schema = schema.to_string();
    let right_click_table = table.to_string();
    let right_click_col = column.clone();

    let cell = h_flex()
        .id(ElementId::from(SharedString::from(format!(
            "header-cell-{index}"
        ))))
        .relative()
        .w(px(column_width))
        .h(px(56.))
        .flex_shrink_0()
        .items_center()
        .gap_0()
        .on_drag(
            ColumnDragGhost {
                column: column.clone(),
            },
            |ghost, _, _, cx| cx.new(|_| ghost.clone()),
        )
        .drag_over::<ColumnDragGhost>(|style, _, _, cx| {
            style.border_l(px(2.)).border_color(cx.theme().primary)
        })
        .on_drop(move |ghost: &ColumnDragGhost, _, cx| {
            if ghost.column != reorder_col_name {
                reorder_workspace.update(cx, |this, _| {
                    this.reorder_column(&reorder_schema, &reorder_table, &ghost.column, col_pos);
                });
            }
        })
        .child(sort_control)
        .child(
            h_flex()
                .items_center()
                .gap_0()
                .child(filter_control)
                .child(column_menu_btn),
        )
        .child(resize_handle)
        .context_menu(move |menu, _, _| {
            build_column_menu(
                menu,
                right_click_ws.clone(),
                right_click_schema.clone(),
                right_click_table.clone(),
                right_click_col.clone(),
                is_pinned,
                col_pos,
                total_columns,
            )
        });

    Some(cell.into_any_element())
}

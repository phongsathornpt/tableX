use gpui_kit::base::h_flex;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::Button;
use gpui_kit::{Entity, IntoElement, ParentElement as _, Styled as _};

use crate::domain::query::{TableColumnFilter, TableFilterOperator};
use crate::ui::DatabaseWorkspace;

pub(crate) fn table_filter_operators(
    column_type: &str,
) -> Vec<(TableFilterOperator, &'static str)> {
    let mut operators = vec![
        (TableFilterOperator::Equals, "Equals"),
        (TableFilterOperator::NotEquals, "Does not equal"),
    ];
    if matches!(
        column_type.to_ascii_lowercase().as_str(),
        "text" | "varchar" | "bpchar" | "name" | "citext"
    ) {
        operators.extend([
            (TableFilterOperator::Contains, "Contains"),
            (TableFilterOperator::StartsWith, "Starts with"),
        ]);
    } else if matches!(
        column_type.to_ascii_lowercase().as_str(),
        "int2"
            | "int4"
            | "int8"
            | "float4"
            | "float8"
            | "numeric"
            | "date"
            | "time"
            | "timetz"
            | "timestamp"
            | "timestamptz"
    ) {
        operators.extend([
            (TableFilterOperator::GreaterThan, "Greater than"),
            (TableFilterOperator::LessThan, "Less than"),
        ]);
    }
    operators.extend([
        (TableFilterOperator::IsNull, "Is NULL"),
        (TableFilterOperator::IsNotNull, "Is not NULL"),
    ]);
    operators
}

pub(crate) fn table_filter_operator_label(operator: TableFilterOperator) -> &'static str {
    match operator {
        TableFilterOperator::Equals => "Equals",
        TableFilterOperator::NotEquals => "Does not equal",
        TableFilterOperator::Contains => "Contains",
        TableFilterOperator::StartsWith => "Starts with",
        TableFilterOperator::GreaterThan => "Greater than",
        TableFilterOperator::LessThan => "Less than",
        TableFilterOperator::IsNull => "Is NULL",
        TableFilterOperator::IsNotNull => "Is not NULL",
    }
}

pub(crate) fn table_filter_chip_label(filter: &TableColumnFilter) -> String {
    let value = filter.value.as_deref().unwrap_or_default();
    format!(
        "{} {}{} ×",
        filter.column,
        table_filter_operator_label(filter.operator),
        if value.is_empty() {
            String::new()
        } else {
            format!(" {value}")
        }
    )
}

pub(crate) fn render_column_filter_chips(
    workspace: &Entity<DatabaseWorkspace>,
    table_column_filters: &[TableColumnFilter],
) -> impl IntoElement {
    h_flex()
        .w_full()
        .flex_wrap()
        .gap_1()
        .px_3()
        .py_1()
        .children(
            table_column_filters
                .iter()
                .enumerate()
                .map(|(index, filter)| {
                    let workspace = workspace.clone();
                    let column = filter.column.clone();
                    Button::new(format!("active-column-filter-{index}"))
                        .outline()
                        .xsmall()
                        .label(table_filter_chip_label(filter))
                        .on_click(move |_, window, cx| {
                            workspace.update(cx, |this, cx| {
                                this.clear_table_column_filter(&column, window, cx)
                            });
                        })
                        .into_any_element()
                }),
        )
}

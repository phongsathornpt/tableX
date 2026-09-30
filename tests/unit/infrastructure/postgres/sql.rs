use super::{build_delete_sql, build_update_sql, quote_identifier, quote_literal};
use crate::domain::query::EditableTable;

#[test]
fn quotes_identifiers_and_literals() {
    assert_eq!(quote_identifier("user\"data"), "\"user\"\"data\"");
    assert_eq!(quote_literal("O'Reilly"), "'O''Reilly'");
}

#[test]
fn builds_review_sql_for_composite_and_null_keys() {
    let table = EditableTable {
        schema: "public".into(),
        table: "items".into(),
        primary_key_columns: vec!["tenant\"id".into(), "item_id".into()],
    };
    let columns = vec!["tenant\"id".into(), "item_id".into(), "label".into()];
    let row = vec!["NULL".into(), "7".into(), "new".into()];

    assert_eq!(
        build_update_sql(&table, &columns, &row),
        Some("UPDATE \"public\".\"items\" SET \"label\" = 'new' WHERE \"tenant\"\"id\" IS NULL AND \"item_id\" = '7';".into())
    );
    assert_eq!(
        build_delete_sql(&table, &columns, &row),
        Some("DELETE FROM \"public\".\"items\" WHERE \"tenant\"\"id\" IS NULL AND \"item_id\" = '7';".into())
    );
}

#[test]
fn generates_reviewable_update_with_escaped_values() {
    let table = EditableTable {
        schema: "public".into(),
        table: "people".into(),
        primary_key_columns: vec!["id".into()],
    };
    let sql = build_update_sql(
        &table,
        &["id".into(), "name".into()],
        &["7".into(), "O'Reilly".into()],
    )
    .unwrap();
    assert_eq!(
        sql,
        "UPDATE \"public\".\"people\" SET \"name\" = 'O''Reilly' WHERE \"id\" = '7';"
    );
}

#[test]
fn generates_delete_with_composite_key_and_null_literal() {
    let table = EditableTable {
        schema: "sales".into(),
        table: "line_items".into(),
        primary_key_columns: vec!["order_id".into(), "line_id".into()],
    };
    let sql = build_delete_sql(
        &table,
        &["order_id".into(), "line_id".into(), "label".into()],
        &["9".into(), "NULL".into(), "item".into()],
    )
    .unwrap();
    assert_eq!(
        sql,
        "DELETE FROM \"sales\".\"line_items\" WHERE \"order_id\" = '9' AND \"line_id\" IS NULL;"
    );
}

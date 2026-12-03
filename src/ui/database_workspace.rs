use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::{
    ActiveTheme as _, Root, TitleBar,
    input::{InputState, TextareaState},
};
use gpui_kit::{
    AppContext as _, Context, Focusable as _, IntoElement, ParentElement as _, Render, Styled as _,
    UniformListScrollHandle, Window, px,
};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
#[cfg(feature = "perf-overlay")]
use std::sync::atomic::AtomicBool;
use std::sync::atomic::AtomicU64;

use crate::domain::{
    connection::{ConnectionId, ConnectionStatus, ConnectionSummary},
    database_object::{TableCursor, TableRelationType},
    query::{TableColumnFilter, TableDataCursor, TableDataCursorDirection, TableFilterOperator},
    workspace::WorkspaceState,
};
use crate::infrastructure::postgres::model::{PostgresConnectionProfile, PostgresSslMode};
use crate::infrastructure::{ConnectionStore, CredentialStore, PostgresProvider, QueryResult};
use crate::ui::components::{
    ConnectionEditor, LandingView, Notice, ObjectExplorer, TitlebarProps, render_landing,
    render_titlebar,
};

pub(crate) mod columns;
pub(crate) mod connections;
pub(crate) mod filter;
pub(crate) mod layout;
pub(crate) mod metadata;
pub(crate) mod query;

pub(crate) use columns::MoveDirection;
pub(crate) use layout::WorkspaceLayoutProps;
pub(crate) use query::is_inline_edit_type;

pub(crate) const MAX_ENUM_MENU_OPTIONS: usize = 100;

#[cfg(feature = "perf-overlay")]
static STARTUP_RENDER_TIMING_REPORTED: AtomicBool = AtomicBool::new(false);

pub struct DatabaseWorkspace {
    workspace: WorkspaceState,
    connections: Vec<ConnectionSummary>,
    connection_store: ConnectionStore,
    credential_store: CredentialStore,
    postgres_provider: PostgresProvider,
    connection_profiles: HashMap<ConnectionId, PostgresConnectionProfile>,
    connection_generation: u64,
    connection_status: ConnectionStatus,
    server_version: Option<String>,
    active_database: Option<String>,
    available_databases: Vec<String>,
    database_switch_loading: bool,
    notice: Option<Notice>,
    pub(crate) connection_editor: Option<ConnectionEditor>,
    object_explorer: Option<ObjectExplorer>,
    pending_delete: Option<ConnectionId>,
    query_input: gpui_kit::Entity<TextareaState>,
    query_dock_tab: QueryDockTab,
    query_result: Option<Arc<QueryResult>>,
    result_column_widths: Rc<Vec<f32>>,
    query_running: bool,
    query_generation: u64,
    connection_test_running: bool,
    connection_test_generation: u64,
    write_confirmation_sql: Option<String>,
    table_search: gpui_kit::Entity<InputState>,
    global_search: gpui_kit::Entity<InputState>,
    table_schema_filter: Option<String>,
    table_type_filter: Option<TableRelationType>,
    table_page_loading: bool,
    table_page_generation: u64,
    table_page_offset: usize,
    table_page_limit: usize,
    table_page_has_next: bool,
    table_page_cursors: Vec<Option<TableCursor>>,
    selected_table: Option<(String, String)>,
    table_data_offset: usize,
    table_data_limit: usize,
    table_data_has_next: bool,
    table_data_sort: Option<(String, bool)>,
    table_data_filter_input: gpui_kit::Entity<InputState>,
    table_data_filter: Option<String>,
    table_data_filter_column: Option<String>,
    table_data_empty_filter: Option<(String, bool)>,
    table_column_filters: Vec<TableColumnFilter>,
    table_filter_input: gpui_kit::Entity<InputState>,
    table_filter_editor_column: Option<String>,
    table_filter_editor_operator: TableFilterOperator,
    active_cell_edit: Option<ActiveCellEdit>,
    cell_update_reload_pending: bool,
    filtered_table_data_rows: Option<Rc<Vec<usize>>>,
    table_data_filter_pending: bool,
    filter_cache_generation: Arc<AtomicU64>,
    hidden_table_data_columns: HashSet<String>,
    table_result_scroll: UniformListScrollHandle,
    table_result_horizontal_scroll: gpui_kit::ScrollHandle,
    table_sidebar_visible: bool,
    pub(crate) sql_console_expanded: bool,
    pub(crate) table_preview_loading: bool,
    pub(crate) table_preview_error: Option<String>,
    pub(crate) custom_column_widths: HashMap<(String, String, String), f32>,
    pub(crate) custom_column_order: HashMap<(String, String), Vec<String>>,
    pub(crate) pinned_columns: HashMap<(String, String), HashSet<String>>,
}

struct ActiveCellEdit {
    row_index: usize,
    column_index: usize,
    input: gpui_kit::Entity<InputState>,
    set_null: bool,
    enum_values: Option<Vec<String>>,
    enum_value: Option<String>,
}

#[derive(Clone)]
pub(crate) struct ActiveCellEditView {
    pub(crate) row_index: usize,
    pub(crate) column_index: usize,
    pub(crate) input: gpui_kit::Entity<InputState>,
    pub(crate) set_null: bool,
    pub(crate) enum_values: Option<Vec<String>>,
    pub(crate) enum_value: Option<String>,
}

impl DatabaseWorkspace {
    pub(crate) fn query_result(&self) -> Option<&QueryResult> {
        self.query_result.as_deref()
    }

    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new_with_stores(window, cx, ConnectionStore::new(), CredentialStore::new())
    }

    fn new_with_stores(
        window: &mut Window,
        cx: &mut Context<Self>,
        connection_store: ConnectionStore,
        credential_store: CredentialStore,
    ) -> Self {
        let (connections, storage_notice) = match connection_store.load() {
            Ok(persisted_connections) if !persisted_connections.is_empty() => {
                (persisted_connections, None)
            }
            Ok(_) => (Vec::new(), None),
            Err(error) => (
                Vec::new(),
                Some(
                    Notice::warning(
                        "Could not load saved connections",
                        "Saved connections could not be restored.",
                    )
                    .with_detail(error.message),
                ),
            ),
        };
        let connection = connections.first().cloned();
        let selected_connection = connection.map(|connection| connection.id);
        let connection_profiles = connections
            .iter()
            .map(|connection| {
                let mut profile = PostgresConnectionProfile::new(
                    connection.id.clone(),
                    connection.name.clone(),
                    connection.host.clone(),
                    connection.database.clone(),
                    connection.user.clone(),
                );
                profile.port = connection.port;
                profile.ssl = connection.ssl.into();
                profile.reject_unauthorized = connection.reject_unauthorized;
                profile.ca_certificate_path = connection.ca_certificate_path.clone();
                (connection.id.clone(), profile)
            })
            .collect();

        let table_search =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search objects..."));
        let global_search =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search tables by name"));
        cx.subscribe_in(
            &table_search,
            window,
            |this: &mut Self, _, event: &gpui_kit::component::input::InputEvent, _window, cx| {
                if matches!(
                    event,
                    gpui_kit::component::input::InputEvent::Change
                        | gpui_kit::component::input::InputEvent::PressEnter { .. }
                ) {
                    this.apply_table_filter(cx);
                }
            },
        )
        .detach();
        cx.subscribe_in(
            &global_search,
            window,
            |this: &mut Self, _, event: &gpui_kit::component::input::InputEvent, window, cx| {
                if matches!(
                    event,
                    gpui_kit::component::input::InputEvent::Change
                        | gpui_kit::component::input::InputEvent::PressEnter { .. }
                ) {
                    this.apply_global_table_search(window, cx);
                }
            },
        )
        .detach();

        Self {
            workspace: WorkspaceState::new(selected_connection),
            connections,
            connection_store,
            credential_store,
            postgres_provider: PostgresProvider::new(),
            connection_profiles,
            connection_generation: 0,
            connection_status: ConnectionStatus::Disconnected,
            server_version: None,
            active_database: None,
            available_databases: Vec::new(),
            database_switch_loading: false,
            notice: storage_notice,
            connection_editor: None,
            object_explorer: None,
            pending_delete: None,
            query_input: cx.new(|cx| TextareaState::new(window, cx).default_value("SELECT 1;")),
            query_dock_tab: QueryDockTab::Query,
            query_result: None,
            result_column_widths: Rc::new(Vec::new()),
            query_running: false,
            query_generation: 0,
            connection_test_running: false,
            connection_test_generation: 0,
            write_confirmation_sql: None,
            table_search,
            global_search,
            table_schema_filter: None,
            table_type_filter: None,
            table_page_loading: false,
            table_page_generation: 0,
            table_page_offset: 0,
            table_page_limit: 100,
            table_page_has_next: false,
            table_page_cursors: vec![None],
            selected_table: None,
            table_data_offset: 0,
            table_data_limit: 25,
            table_data_has_next: false,
            table_data_sort: None,
            table_data_filter_input: cx
                .new(|cx| InputState::new(window, cx).placeholder("Filter loaded rows")),
            table_data_filter: None,
            table_data_filter_column: None,
            table_column_filters: Vec::new(),
            table_filter_input: cx
                .new(|cx| InputState::new(window, cx).placeholder("Filter value")),
            table_filter_editor_column: None,
            table_filter_editor_operator: TableFilterOperator::Contains,
            active_cell_edit: None,
            cell_update_reload_pending: false,
            table_data_empty_filter: None,
            filtered_table_data_rows: None,
            table_data_filter_pending: false,
            filter_cache_generation: Arc::new(AtomicU64::new(0)),
            hidden_table_data_columns: HashSet::new(),
            table_result_scroll: UniformListScrollHandle::new(),
            table_result_horizontal_scroll: gpui_kit::ScrollHandle::new(),
            table_sidebar_visible: true,
            sql_console_expanded: true,
            table_preview_loading: false,
            table_preview_error: None,
            custom_column_widths: HashMap::new(),
            custom_column_order: HashMap::new(),
            pinned_columns: HashMap::new(),
        }
    }

    pub(crate) fn open_connection_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        connections::open_editor(self, window, cx);
    }

    pub(crate) fn edit_connection(
        &mut self,
        connection_id: &ConnectionId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        connections::edit_editor(self, connection_id, window, cx);
    }

    pub(crate) fn close_connection_editor(&mut self, cx: &mut Context<Self>) {
        connections::close_editor(self, cx);
    }

    pub(crate) fn set_ssl_mode(&mut self, mode: PostgresSslMode, cx: &mut Context<Self>) {
        connections::set_ssl_mode(self, mode, cx);
    }

    pub(crate) fn test_connection(&mut self, cx: &mut Context<Self>) {
        connections::test_connection(self, cx);
    }

    pub(crate) fn save_connection(&mut self, cx: &mut Context<Self>) {
        connections::save(self, cx);
    }

    pub(crate) fn connect_connection(
        &mut self,
        connection_id: &ConnectionId,
        cx: &mut Context<Self>,
    ) {
        self.connection_editor = None;
        metadata::connect(self, connection_id, cx);
    }

    pub(crate) fn manage_connections(&mut self, cx: &mut Context<Self>) {
        self.connection_editor = None;
        self.object_explorer = None;
        self.pending_delete = None;
        cx.notify();
    }

    pub(crate) fn disconnect_connection(&mut self, cx: &mut Context<Self>) {
        self.connection_generation = self.connection_generation.wrapping_add(1);
        self.table_page_generation = self.table_page_generation.wrapping_add(1);
        self.query_generation = self.query_generation.wrapping_add(1);
        self.postgres_provider.invalidate_metadata_session();
        self.connection_status = ConnectionStatus::Disconnected;
        self.server_version = None;
        self.active_database = None;
        self.available_databases.clear();
        self.database_switch_loading = false;
        self.object_explorer = None;
        self.connection_editor = None;
        self.selected_table = None;
        self.query_result = None;
        self.table_preview_loading = false;
        self.table_preview_error = None;
        self.notice = Some(Notice::info("Disconnected from PostgreSQL."));
        cx.notify();
    }

    pub(crate) fn active_profile(
        &self,
        connection_id: &ConnectionId,
    ) -> Option<PostgresConnectionProfile> {
        let mut profile = self.connection_profiles.get(connection_id).cloned()?;
        if let Some(active_db) = &self.active_database {
            profile.database = active_db.clone();
        }
        Some(profile)
    }

    pub(crate) fn switch_database(&mut self, target_database: &str, cx: &mut Context<Self>) {
        metadata::switch_database(self, target_database, cx);
    }

    pub(crate) fn refresh_databases(&mut self, cx: &mut Context<Self>) {
        metadata::refresh_databases(self, cx);
    }

    pub(crate) fn execute_query(&mut self, cx: &mut Context<Self>) {
        query::execute_read_query(self, cx);
    }

    pub(crate) fn execute_write_query(&mut self, cx: &mut Context<Self>) {
        query::execute_write_query(self, cx);
    }

    pub(crate) fn format_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let formatted = self.query_input.read(cx).value().trim().to_owned();
        self.query_input.update(cx, |state, cx| {
            state.set_value(formatted, window, cx);
        });
        cx.notify();
    }

    pub(crate) fn set_query_dock_tab(
        &mut self,
        tab: QueryDockTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.query_dock_tab = tab;
        if tab == QueryDockTab::Query {
            self.sql_console_expanded = true;
            self.query_input.read(cx).focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn toggle_sql_console(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sql_console_expanded = !self.sql_console_expanded;
        if self.sql_console_expanded {
            self.set_query_dock_tab(QueryDockTab::Query, window, cx);
        } else {
            cx.notify();
        }
    }

    pub(crate) fn open_sql_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sql_console_expanded = true;
        self.set_query_dock_tab(QueryDockTab::Query, window, cx);
    }

    pub(crate) fn open_table_viewer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_query_dock_tab(QueryDockTab::Results, window, cx);
    }

    pub(crate) fn edit_selected_connection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(connection_id) = self.workspace.selected_connection.clone() {
            self.edit_connection(&connection_id, window, cx);
        }
    }

    pub(crate) fn preview_table(
        &mut self,
        schema: &str,
        table: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.inner_window_bounds().get_bounds().size.width < px(760.) {
            self.table_sidebar_visible = false;
        }
        self.query_dock_tab = QueryDockTab::Results;
        self.table_data_offset = 0;
        self.table_data_limit = 25;
        self.table_data_has_next = false;
        query::preview_table_page(self, schema, table, window, cx);
    }

    pub(crate) fn retry_preview_table(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((schema, table)) = self.selected_table.clone() {
            query::preview_table_page(self, &schema, &table, window, cx);
        }
    }

    pub(crate) fn refresh_selected_table(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((schema, table)) = self.selected_table.clone() {
            query::preview_table_page(self, &schema, &table, window, cx);
        }
    }

    pub(crate) fn previous_table_data_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let page_cursor = self.table_data_cursor(TableDataCursorDirection::Before);
        self.table_data_offset = self.table_data_offset.saturating_sub(self.table_data_limit);
        if let Some((schema, table)) = self.selected_table.clone() {
            query::preview_table_page_with_cursor(self, &schema, &table, window, cx, page_cursor);
        }
    }

    pub(crate) fn next_table_data_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.table_data_has_next {
            return;
        }
        let page_cursor = self.table_data_cursor(TableDataCursorDirection::After);
        self.table_data_offset = self.table_data_offset.saturating_add(self.table_data_limit);
        if let Some((schema, table)) = self.selected_table.clone() {
            query::preview_table_page_with_cursor(self, &schema, &table, window, cx, page_cursor);
        }
    }

    fn table_data_cursor(&self, direction: TableDataCursorDirection) -> Option<TableDataCursor> {
        let (schema, table) = self.selected_table.as_ref()?;
        let (sort_column, _) = self.table_data_sort.as_ref()?;
        let result = self.query_result()?;
        let editable = result.editable.as_ref()?;
        if editable.schema != *schema
            || editable.table != *table
            || editable.primary_key_columns.first().map(String::as_str)
                != Some(sort_column.as_str())
        {
            return None;
        }
        let row = match direction {
            TableDataCursorDirection::After => result.rows.last(),
            TableDataCursorDirection::Before => result.rows.first(),
        }?;
        let values = editable
            .primary_key_columns
            .iter()
            .map(|key| {
                let column_index = result.columns.iter().position(|column| column == key)?;
                row.get(column_index).cloned()
            })
            .collect::<Option<Vec<_>>>()?;
        Some(TableDataCursor { values, direction })
    }

    pub(crate) fn set_table_data_limit(
        &mut self,
        limit: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.table_data_limit = limit.clamp(1, 100);
        self.table_data_offset = 0;
        if let Some((schema, table)) = self.selected_table.clone() {
            query::preview_table_page(self, &schema, &table, window, cx);
        }
    }

    pub(crate) fn set_table_data_sort(
        &mut self,
        column: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        filter::set_table_data_sort(self, column, window, cx);
    }

    pub(crate) fn apply_table_data_filter(&mut self, cx: &mut Context<Self>) {
        filter::apply_table_data_filter(self, cx);
    }

    pub(crate) fn set_table_data_filter_column(
        &mut self,
        column: Option<String>,
        cx: &mut Context<Self>,
    ) {
        filter::set_table_data_filter_column(self, column, cx);
    }

    #[cfg(test)]
    pub(crate) fn table_column_filters(&self) -> &[TableColumnFilter] {
        &self.table_column_filters
    }

    pub(crate) fn active_cell_edit(&self) -> Option<ActiveCellEditView> {
        self.active_cell_edit
            .as_ref()
            .map(|edit| ActiveCellEditView {
                row_index: edit.row_index,
                column_index: edit.column_index,
                input: edit.input.clone(),
                set_null: edit.set_null,
                enum_values: edit.enum_values.clone(),
                enum_value: edit.enum_value.clone(),
            })
    }

    #[cfg(test)]
    pub(crate) fn table_filter_editor(
        &self,
    ) -> (
        Option<String>,
        TableFilterOperator,
        gpui_kit::Entity<InputState>,
    ) {
        (
            self.table_filter_editor_column.clone(),
            self.table_filter_editor_operator,
            self.table_filter_input.clone(),
        )
    }

    pub(crate) fn begin_table_cell_edit(
        &mut self,
        row_index: usize,
        column_index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        query::begin_table_cell_edit(self, row_index, column_index, window, cx);
    }

    pub(crate) fn save_table_cell_edit(&mut self, cx: &mut Context<Self>) {
        query::save_table_cell_edit(self, cx);
    }

    pub(crate) fn cancel_table_cell_edit(&mut self, cx: &mut Context<Self>) {
        self.active_cell_edit = None;
        cx.notify();
    }

    pub(crate) fn set_cell_edit_null(&mut self, set_null: bool, cx: &mut Context<Self>) {
        if let Some(edit) = &mut self.active_cell_edit {
            edit.set_null = set_null;
            cx.notify();
        }
    }

    pub(crate) fn select_table_cell_enum_value(
        &mut self,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        query::select_table_cell_enum_value(self, value, window, cx);
    }

    pub(crate) fn set_table_filter_input(
        &mut self,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.table_filter_input.update(cx, |input, cx| {
            input.set_value(value, window, cx);
        });
    }

    pub(crate) fn open_table_filter_editor(
        &mut self,
        column: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        filter::open_table_filter_editor(self, column, window, cx);
    }

    pub(crate) fn set_table_filter_editor_operator(
        &mut self,
        operator: TableFilterOperator,
        cx: &mut Context<Self>,
    ) {
        filter::set_table_filter_editor_operator(self, operator, cx);
    }

    pub(crate) fn apply_table_column_filter(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        filter::apply_table_column_filter(self, window, cx);
    }

    pub(crate) fn clear_table_column_filter(
        &mut self,
        column: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        filter::clear_table_column_filter(self, column, window, cx);
    }

    pub(crate) fn set_table_data_empty_filter(
        &mut self,
        filter: Option<(String, bool)>,
        cx: &mut Context<Self>,
    ) {
        filter::set_table_data_empty_filter(self, filter, cx);
    }

    pub(crate) fn refresh_table_data_filter_cache(&mut self, cx: &mut Context<Self>) {
        filter::refresh_table_data_filter_cache(self, cx);
    }

    pub(crate) fn toggle_table_data_column(
        &mut self,
        column: &str,
        columns: &[String],
        cx: &mut Context<Self>,
    ) {
        filter::toggle_table_data_column(self, column, columns, cx);
    }

    pub(crate) fn hide_table_data_column(&mut self, column: &str, cx: &mut Context<Self>) {
        filter::hide_table_data_column(self, column, cx);
    }

    pub(crate) fn table_key(&self) -> (String, String) {
        columns::table_key(self)
    }

    pub(crate) fn pinned_columns_for(&self, schema: &str, table: &str) -> HashSet<String> {
        columns::pinned_columns_for(self, schema, table)
    }

    #[allow(dead_code)]
    pub(crate) fn is_column_pinned(&self, schema: &str, table: &str, column: &str) -> bool {
        columns::is_column_pinned(self, schema, table, column)
    }

    pub(crate) fn custom_column_order_for(&self, schema: &str, table: &str) -> Option<&[String]> {
        columns::custom_column_order_for(self, schema, table)
    }

    pub(crate) fn set_column_width(&mut self, schema: &str, table: &str, column: &str, width: f32) {
        columns::set_column_width(self, schema, table, column, width);
    }

    pub(crate) fn autofit_column_width(&mut self, schema: &str, table: &str, column: &str) {
        columns::autofit_column_width(self, schema, table, column);
    }

    pub(crate) fn toggle_pin_column(&mut self, schema: &str, table: &str, column: &str) {
        columns::toggle_pin_column(self, schema, table, column);
    }

    pub(crate) fn move_column(
        &mut self,
        schema: &str,
        table: &str,
        column: &str,
        direction: MoveDirection,
    ) {
        columns::move_column(self, schema, table, column, direction);
    }

    pub(crate) fn reorder_column(
        &mut self,
        schema: &str,
        table: &str,
        column: &str,
        target_index: usize,
    ) {
        columns::reorder_column(self, schema, table, column, target_index);
    }

    pub(crate) fn reset_column_layout(&mut self, schema: &str, table: &str) {
        columns::reset_column_layout(self, schema, table);
    }

    pub(crate) fn refresh_result_column_widths(&mut self) {
        columns::refresh_result_column_widths(self);
    }

    pub(crate) fn clear_table_data_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        filter::clear_table_data_filter(self, window, cx);
    }

    pub(crate) fn scroll_to_top(&self) {
        self.table_result_scroll
            .scroll_to_item(0, gpui_kit::ScrollStrategy::Top);
    }

    pub(crate) fn scroll_to_bottom(&self) {
        self.table_result_scroll.scroll_to_bottom();
    }

    pub(crate) fn scroll_page_up(&self) {
        let (current_top, _) = self
            .table_result_scroll
            .0
            .borrow()
            .base_handle
            .logical_scroll_top();
        let target = current_top.saturating_sub(15);
        self.table_result_scroll
            .scroll_to_item(target, gpui_kit::ScrollStrategy::Top);
    }

    pub(crate) fn scroll_page_down(&self) {
        let total_rows = if let Some(indices) = self.filtered_table_data_rows.as_ref() {
            indices.len()
        } else if let Some(result) = self.query_result.as_ref() {
            result.rows.len()
        } else {
            0
        };
        let (current_top, _) = self
            .table_result_scroll
            .0
            .borrow()
            .base_handle
            .logical_scroll_top();
        let target = (current_top + 15).min(total_rows.saturating_sub(1));
        self.table_result_scroll
            .scroll_to_item(target, gpui_kit::ScrollStrategy::Top);
    }

    pub(crate) fn scroll_to_first_column(&self) {
        self.table_result_horizontal_scroll
            .set_offset(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(0.)));
    }

    pub(crate) fn scroll_to_last_column(&self) {
        let max_x = self.table_result_horizontal_scroll.max_offset().x;
        self.table_result_horizontal_scroll
            .set_offset(gpui_kit::point(-max_x, gpui_kit::px(0.)));
    }

    pub(crate) fn scroll_horizontal_by(&self, delta_x: f32) {
        let current_offset = self.table_result_horizontal_scroll.offset();
        let max_x = self.table_result_horizontal_scroll.max_offset().x.as_f32();
        let new_x = if max_x > 0.0 {
            (current_offset.x.as_f32() + delta_x).clamp(-max_x, 0.0)
        } else {
            (current_offset.x.as_f32() + delta_x).min(0.0)
        };
        self.table_result_horizontal_scroll
            .set_offset(gpui_kit::point(gpui_kit::px(new_x), gpui_kit::px(0.)));
    }

    pub(crate) fn prepare_query(
        &mut self,
        sql: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.query_input.update(cx, |state, cx| {
            state.set_value(sql, window, cx);
        });
        self.write_confirmation_sql = None;
        self.notice = Some(Notice::warning(
            "Review generated SQL",
            "Use Run write twice to confirm this data change.",
        ));
        cx.notify();
    }

    pub(crate) fn request_delete_connection(
        &mut self,
        connection_id: &ConnectionId,
        cx: &mut Context<Self>,
    ) {
        connections::request_delete(self, connection_id, cx);
    }

    pub(crate) fn refresh_database_objects(&mut self, cx: &mut Context<Self>) {
        metadata::refresh(self, cx);
    }

    pub(crate) fn apply_table_filter(&mut self, cx: &mut Context<DatabaseWorkspace>) {
        self.table_page_offset = 0;
        self.table_page_cursors = vec![None];
        metadata::refresh_table_list(self, cx);
    }

    pub(crate) fn apply_global_table_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<DatabaseWorkspace>,
    ) {
        let value = self.global_search.read(cx).value().to_string();
        self.table_search.update(cx, |state, cx| {
            state.set_value(value, window, cx);
        });
        self.apply_table_filter(cx);
    }

    pub(crate) fn clear_table_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<DatabaseWorkspace>,
    ) {
        self.table_search.update(cx, |state, cx| {
            state.set_value("", window, cx);
        });
        self.global_search.update(cx, |state, cx| {
            state.set_value("", window, cx);
        });
        self.apply_table_filter(cx);
    }

    pub(crate) fn clear_all_object_filters(
        &mut self,
        window: &mut Window,
        cx: &mut Context<DatabaseWorkspace>,
    ) {
        self.table_schema_filter = None;
        self.table_type_filter = None;
        self.clear_table_search(window, cx);
    }

    pub(crate) fn toggle_table_schema(&mut self, schema: &str, cx: &mut Context<Self>) {
        if let Some(explorer) = &mut self.object_explorer {
            explorer.toggle_schema(schema, cx);
        }
    }

    pub(crate) fn toggle_table_category(
        &mut self,
        schema: &str,
        category: &str,
        default_expanded: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(explorer) = &mut self.object_explorer {
            explorer.toggle_category(schema, category, default_expanded, cx);
        }
    }

    pub(crate) fn toggle_table_sidebar(&mut self, cx: &mut Context<Self>) {
        self.table_sidebar_visible = !self.table_sidebar_visible;
        cx.notify();
    }

    pub(crate) fn set_table_schema_filter(
        &mut self,
        schema: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.table_schema_filter = schema;
        self.table_page_offset = 0;
        self.table_page_cursors = vec![None];
        metadata::refresh_table_list(self, cx);
    }

    pub(crate) fn set_table_type_filter(
        &mut self,
        relation_type: Option<TableRelationType>,
        cx: &mut Context<Self>,
    ) {
        self.table_type_filter = relation_type;
        self.table_page_offset = 0;
        self.table_page_cursors = vec![None];
        metadata::refresh_table_list(self, cx);
    }

    pub(crate) fn clear_table_filters(&mut self, cx: &mut Context<Self>) {
        self.table_schema_filter = None;
        self.table_type_filter = None;
        self.table_page_offset = 0;
        self.table_page_cursors = vec![None];
        metadata::refresh_table_list(self, cx);
    }

    pub(crate) fn previous_table_page(&mut self, cx: &mut Context<Self>) {
        self.table_page_offset = self.table_page_offset.saturating_sub(self.table_page_limit);
        metadata::refresh_table_list(self, cx);
    }

    pub(crate) fn next_table_page(&mut self, cx: &mut Context<Self>) {
        if self.table_page_has_next {
            self.table_page_offset = self.table_page_offset.saturating_add(self.table_page_limit);
            metadata::refresh_table_list(self, cx);
        }
    }

    pub(crate) fn dismiss_notice(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        cx.notify();
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum QueryDockTab {
    #[default]
    Query,
    Results,
}

impl Render for DatabaseWorkspace {
    fn render(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        #[cfg(feature = "perf-overlay")]
        let render_started = std::time::Instant::now();
        let connected = self.workspace.selected_connection.is_some()
            && matches!(self.connection_status, ConnectionStatus::Connected);
        let in_workspace = self.object_explorer.is_some() && self.connection_editor.is_none();
        let compact_layout = window.inner_window_bounds().get_bounds().size.width < px(980.);
        let selected_connection = self.workspace.selected_connection.as_ref().and_then(|id| {
            self.connections
                .iter()
                .find(|connection| &connection.id == id)
        });

        let element = v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(TitleBar::new().child(render_titlebar(
                cx,
                TitlebarProps {
                    selected_connection,
                    connections: &self.connections,
                    connected,
                    server_version: self.server_version.as_deref(),
                    active_database: self.active_database.as_deref(),
                    available_databases: &self.available_databases,
                    database_switch_loading: self.database_switch_loading,
                    global_search: &self.global_search,
                    sidebar_visible: self.table_sidebar_visible,
                    sql_console_expanded: self.sql_console_expanded,
                    in_workspace,
                },
            )))
            .child({
                let (key_schema, key_table) = self.table_key();
                let pinned_columns = self.pinned_columns_for(&key_schema, &key_table);
                let custom_order = self
                    .custom_column_order_for(&key_schema, &key_table)
                    .map(|s| s.to_vec());
                if self.connection_editor.is_none()
                    && let Some(explorer) = &self.object_explorer
                {
                    let sidebar = explorer
                        .render(
                            cx,
                            &self.table_search,
                            self.table_schema_filter.as_deref(),
                            self.table_type_filter,
                            self.table_page_loading,
                            self.table_page_offset,
                            self.table_page_has_next,
                            self.selected_table.as_ref(),
                            compact_layout,
                            self.query_dock_tab,
                            self.sql_console_expanded,
                            connected,
                            selected_connection.map(|c| c.name.as_str()),
                        )
                        .into_any_element();
                    let workspace = layout::render_workspace(
                        cx,
                        WorkspaceLayoutProps {
                            notice: self.notice.as_ref(),
                            selected_table: self.selected_table.as_ref(),
                            query_input: &self.query_input,
                            query_result: self.query_result.as_deref(),
                            result_column_widths: self.result_column_widths.clone(),
                            query_running: self.query_running,
                            write_confirmation_pending: self.write_confirmation_sql.is_some(),
                            table_data_offset: self.table_data_offset,
                            table_data_limit: self.table_data_limit,
                            table_data_has_next: self.table_data_has_next,
                            table_data_sort: self.table_data_sort.as_ref(),
                            table_data_filter_input: &self.table_data_filter_input,
                            table_data_filter: self.table_data_filter.as_deref(),
                            table_data_filter_column: self.table_data_filter_column.clone(),
                            table_data_empty_filter: self.table_data_empty_filter.clone(),
                            filtered_table_data_rows: self.filtered_table_data_rows.clone(),
                            table_data_filter_pending: self.table_data_filter_pending,
                            hidden_table_data_columns: self.hidden_table_data_columns.clone(),
                            table_result_scroll: &self.table_result_scroll,
                            table_result_horizontal_scroll: &self.table_result_horizontal_scroll,
                            compact_layout,
                            query_dock_tab: self.query_dock_tab,
                            table_column_filters: &self.table_column_filters,
                            active_cell_edit: self.active_cell_edit(),
                            table_filter_editor: Some((
                                self.table_filter_editor_column.clone(),
                                self.table_filter_editor_operator,
                                self.table_filter_input.clone(),
                            )),
                            sql_console_expanded: self.sql_console_expanded,
                            table_preview_loading: self.table_preview_loading,
                            table_preview_error: self.table_preview_error.as_deref(),
                            pinned_columns: &pinned_columns,
                            custom_column_order: custom_order.as_deref(),
                        },
                    )
                    .into_any_element();
                    if compact_layout {
                        if self.table_sidebar_visible {
                            h_flex().size_full().child(sidebar).into_any_element()
                        } else {
                            h_flex().size_full().child(workspace).into_any_element()
                        }
                    } else {
                        let mut layout = h_flex().size_full();
                        if self.table_sidebar_visible {
                            layout = layout.child(sidebar);
                        }
                        layout.child(workspace).into_any_element()
                    }
                } else {
                    render_landing(
                        cx,
                        LandingView {
                            connections: &self.connections,
                            selected_connection,
                            connection_editor: self.connection_editor.as_ref(),
                            connection_test_running: self.connection_test_running,
                            pending_delete: self.pending_delete.as_ref(),
                            notice: self.notice.as_ref(),
                            connected,
                            server_version: self.server_version.as_deref(),
                        },
                    )
                    .into_any_element()
                }
            })
            .children(Root::render_dialog_layer(window, cx))
            .children(Root::render_sheet_layer(window, cx))
            .children(Root::render_notification_layer(window, cx));
        #[cfg(feature = "perf-overlay")]
        if std::env::var_os("TABLEX_DEBUG_FRAME_OVERLAY").is_some()
            && !STARTUP_RENDER_TIMING_REPORTED.swap(true, Ordering::Relaxed)
        {
            eprintln!(
                "[tableX perf] DatabaseWorkspace::render element build: {:.2} ms",
                render_started.elapsed().as_secs_f64() * 1000.0
            );
        }
        element
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/database_workspace.rs"]
mod tests;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::{
    ActiveTheme as _, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    status_bar::StatusBar,
};
use gpui_kit::{Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px};

use crate::domain::connection::ConnectionSummary;
use crate::ui::DatabaseWorkspace;
use crate::ui::components::connection_editor::ConnectionEditor;
use crate::ui::components::notice::{self, Notice};

pub(crate) struct LandingView<'a> {
    pub(crate) connections: &'a [ConnectionSummary],
    pub(crate) selected_connection: Option<&'a ConnectionSummary>,
    pub(crate) connection_editor: Option<&'a ConnectionEditor>,
    pub(crate) connection_test_running: bool,
    pub(crate) pending_delete: Option<&'a String>,
    pub(crate) notice: Option<&'a Notice>,
    pub(crate) connected: bool,
    pub(crate) server_version: Option<&'a str>,
}

pub(crate) fn render_landing(
    cx: &mut Context<DatabaseWorkspace>,
    view: LandingView<'_>,
) -> impl IntoElement {
    let status = if let Some(notice) = view.notice {
        format!("{}: {}", notice.title, notice.message)
    } else if view.connected {
        "●  Connected".to_string()
    } else {
        "●  Not connected".to_string()
    };

    let connection_content = if let Some(editor) = view.connection_editor {
        editor
            .render(view.connection_test_running, cx)
            .into_any_element()
    } else {
        render_connections(
            cx,
            view.connections,
            view.selected_connection,
            view.connected,
            view.pending_delete,
        )
        .into_any_element()
    };

    let mut workspace = v_flex()
        .w(px(860.))
        .gap_6()
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_2xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(cx.theme().primary)
                        .child("Database connections"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("Connect to a PostgreSQL server to browse and query your data."),
                ),
        )
        .child(connection_content);

    if view.connection_editor.is_none() {
        workspace = workspace.child(recent(cx));
    }

    v_flex()
        .size_full()
        .bg(cx.theme().background)
        .text_color(cx.theme().foreground)
        .child(if let Some(notice) = view.notice {
            notice::render(cx, notice).into_any_element()
        } else {
            div().into_any_element()
        })
        .child(
            v_flex()
                .flex_1()
                .items_center()
                .justify_center()
                .child(workspace),
        )
        .child(
            StatusBar::new().left(status).right(
                view.server_version
                    .map_or("PostgreSQL".to_string(), |version| {
                        format!("PostgreSQL {version}")
                    }),
            ),
        )
}

pub(crate) fn render_connections(
    cx: &mut Context<DatabaseWorkspace>,
    connections: &[ConnectionSummary],
    selected_connection: Option<&ConnectionSummary>,
    connected: bool,
    pending_delete: Option<&String>,
) -> impl IntoElement {
    let mut list = v_flex().w_full().gap_3();

    for connection in connections {
        list = list.child(render_card(
            cx,
            connection,
            selected_connection.is_some_and(|selected| selected.id == connection.id),
            connected,
            pending_delete.is_some_and(|id| id == &connection.id),
        ));
    }

    if connections.is_empty() {
        list = list.child(
            v_flex()
                .w_full()
                .items_center()
                .gap_2()
                .px_4()
                .py_8()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("No connections yet"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("Add a PostgreSQL connection to get started."),
                ),
        );
    }

    list.child(
        h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .pt_2()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "{} saved connection{}",
                        connections.len(),
                        if connections.len() == 1 { "" } else { "s" }
                    )),
            )
            .child(
                Button::new("add-connection")
                    .primary()
                    .small()
                    .icon(IconName::Plus)
                    .label("Add connection")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_connection_editor(window, cx);
                    })),
            ),
    )
}

fn render_card(
    cx: &mut Context<DatabaseWorkspace>,
    connection: &ConnectionSummary,
    selected: bool,
    connected: bool,
    delete_pending: bool,
) -> impl IntoElement {
    let connection_id = connection.id.clone();
    let edit_connection_id = connection.id.clone();
    let delete_connection_id = connection.id.clone();
    let status_color = if selected && connected {
        cx.theme().success
    } else {
        cx.theme().muted_foreground
    };

    h_flex()
        .w_full()
        .px_4()
        .py_4()
        .gap_3()
        .rounded_md()
        .border_1()
        .border_color(cx.theme().border)
        .bg(if selected {
            cx.theme().secondary
        } else {
            cx.theme().background
        })
        .child(div().size_3().rounded_full().bg(status_color))
        .child(
            v_flex()
                .flex_1()
                .gap_1()
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(connection.name.clone()),
                        )
                        .child(div().text_sm().text_color(status_color).child(
                            if selected && connected {
                                "Connected"
                            } else if selected {
                                "Current"
                            } else {
                                "Saved"
                            },
                        )),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!(
                            "{}  •  {}:{}",
                            connection.database, connection.host, connection.port
                        )),
                ),
        )
        .child(
            Button::new(format!("edit-{}", connection.id))
                .ghost()
                .small()
                .label("Edit")
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.edit_connection(&edit_connection_id, window, cx);
                })),
        )
        .child({
            let mut delete_btn = Button::new(format!("delete-{}", connection.id)).small();
            if delete_pending {
                delete_btn = delete_btn.danger().label("Confirm delete");
            } else {
                delete_btn = delete_btn.ghost().label("Delete");
            }
            delete_btn.on_click(cx.listener(move |this, _, _, cx| {
                this.request_delete_connection(&delete_connection_id, cx);
            }))
        })
        .child(
            Button::new(format!("connect-{}", connection.id))
                .outline()
                .small()
                .label(if selected && connected {
                    "Connected"
                } else {
                    "Connect"
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.connect_connection(&connection_id, cx);
                })),
        )
}

pub(crate) fn recent(cx: &mut Context<DatabaseWorkspace>) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;

    v_flex()
        .w_full()
        .gap_3()
        .pt_4()
        .border_t_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child("Recent activity"),
        )
        .child(
            v_flex().w_full().items_center().gap_2().py_6().child(
                div().text_sm().text_color(muted).child(
                    "Recent queries and tables will appear after you connect and open data.",
                ),
            ),
        )
}

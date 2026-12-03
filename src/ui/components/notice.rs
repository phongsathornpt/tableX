use gpui_kit::base::v_flex;
use gpui_kit::component::{ActiveTheme as _, alert::Alert};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Styled as _, div, px};

use crate::ui::DatabaseWorkspace;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoticeLevel {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Notice {
    pub(crate) level: NoticeLevel,
    pub(crate) title: String,
    pub(crate) message: String,
    pub(crate) detail: Option<String>,
}

impl Notice {
    pub(crate) fn info(message: impl Into<String>) -> Self {
        Self::new(NoticeLevel::Info, "Working", message, None)
    }

    pub(crate) fn success(message: impl Into<String>) -> Self {
        Self::new(NoticeLevel::Success, "Done", message, None)
    }

    pub(crate) fn warning(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(NoticeLevel::Warning, title, message, None)
    }

    pub(crate) fn error(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(NoticeLevel::Error, title, message, None)
    }

    pub(crate) fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    fn new(
        level: NoticeLevel,
        title: impl Into<String>,
        message: impl Into<String>,
        detail: Option<String>,
    ) -> Self {
        Self {
            level,
            title: title.into(),
            message: message.into(),
            detail,
        }
    }
}

pub(crate) fn render(cx: &mut Context<DatabaseWorkspace>, notice: &Notice) -> impl IntoElement {
    let alert = match notice.level {
        NoticeLevel::Info => Alert::info("workspace-toast", notice.message.clone()),
        NoticeLevel::Success => Alert::success("workspace-toast", notice.message.clone()),
        NoticeLevel::Warning => Alert::warning("workspace-toast", notice.message.clone()),
        NoticeLevel::Error => Alert::error("workspace-toast", notice.message.clone()),
    }
    .title(notice.title.clone())
    .on_close(cx.listener(|this, _, _, cx| this.dismiss_notice(cx)))
    .border_0()
    .rounded_none();

    v_flex()
        .absolute()
        .top(px(64.))
        .right(px(20.))
        .w(px(460.))
        .bg(cx.theme().secondary)
        .border_1()
        .border_color(cx.theme().border)
        .rounded_lg()
        .shadow_lg()
        .overflow_hidden()
        .child(alert)
        .when_some(notice.detail.clone(), |this, detail| {
            this.child(
                div()
                    .px_4()
                    .pb_3()
                    .pt_1()
                    .border_t_1()
                    .border_color(cx.theme().border.opacity(0.5))
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(detail),
            )
        })
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/components/notice.rs"]
mod tests;

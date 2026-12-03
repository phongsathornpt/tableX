use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};
use gpui_kit::{TestAppContext, rgb};

use super::apply_tablex_theme;

#[gpui_kit::test]
fn dark_theme_configures_high_contrast_palette(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        apply_tablex_theme(cx);

        let theme = cx.theme();
        assert_eq!(theme.background, rgb(0x1e1e1e).into());
        assert_eq!(theme.foreground, rgb(0xf5f5f7).into());
        assert_eq!(theme.primary, rgb(0x0a84ff).into());
        assert_eq!(theme.primary_foreground, rgb(0xffffff).into());
        assert_eq!(theme.sidebar, rgb(0x18181a).into());
        assert_eq!(theme.sidebar_accent, rgb(0x1b324a).into());
        assert_eq!(theme.sidebar_accent_foreground, rgb(0xe5f0ff).into());
        assert_eq!(theme.list_active, rgb(0x1b324a).into());
        assert_eq!(theme.table, rgb(0x1e1e1e).into());
        assert_eq!(theme.table_head, rgb(0x28282b).into());
        assert_eq!(theme.title_bar, rgb(0x1a1a1c).into());
        assert_eq!(theme.success, rgb(0x30d158).into());
        assert_eq!(theme.danger, rgb(0xff453a).into());
        assert_eq!(theme.info, rgb(0x0a84ff).into());
        assert_eq!(theme.warning, rgb(0xff9f0a).into());
        assert_eq!(theme.ring, rgb(0x0a84ff).into());
    });
}

#[gpui_kit::test]
fn light_theme_configures_high_contrast_palette(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Light, None, cx);
        apply_tablex_theme(cx);

        let theme = cx.theme();
        assert_eq!(theme.background, rgb(0xffffff).into());
        assert_eq!(theme.foreground, rgb(0x1d1d1f).into());
        assert_eq!(theme.primary, rgb(0x007aff).into());
        assert_eq!(theme.primary_foreground, rgb(0xffffff).into());
        assert_eq!(theme.sidebar, rgb(0xf5f5f7).into());
        assert_eq!(theme.sidebar_accent, rgb(0xe5f1ff).into());
        assert_eq!(theme.sidebar_accent_foreground, rgb(0x004db3).into());
        assert_eq!(theme.list_active, rgb(0xe5f1ff).into());
        assert_eq!(theme.table, rgb(0xffffff).into());
        assert_eq!(theme.table_head, rgb(0xf2f2f7).into());
        assert_eq!(theme.title_bar, rgb(0xf5f5f7).into());
        assert_eq!(theme.success, rgb(0x16a34a).into());
        assert_eq!(theme.danger, rgb(0xdc2626).into());
        assert_eq!(theme.info, rgb(0x0284c7).into());
        assert_eq!(theme.warning, rgb(0xd97706).into());
        assert_eq!(theme.ring, rgb(0x007aff).into());
    });
}

#[gpui_kit::test]
fn theme_switching_updates_palette_cleanly(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);

        // Start Dark
        Theme::change(ThemeMode::Dark, None, cx);
        apply_tablex_theme(cx);
        assert_eq!(cx.theme().background, rgb(0x1e1e1e).into());

        // Switch Light
        Theme::change(ThemeMode::Light, None, cx);
        apply_tablex_theme(cx);
        assert_eq!(cx.theme().background, rgb(0xffffff).into());
        assert_eq!(cx.theme().primary, rgb(0x007aff).into());

        // Switch back to Dark
        Theme::change(ThemeMode::Dark, None, cx);
        apply_tablex_theme(cx);
        assert_eq!(cx.theme().background, rgb(0x1e1e1e).into());
        assert_eq!(cx.theme().primary, rgb(0x0a84ff).into());
    });
}

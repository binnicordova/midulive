//! Ventana «Acerca de Midulive»: versión, copyright, licencia y enlaces.
//!
//! Son los avisos legales que pide la GPL-3.0 a una app con interfaz (sección 0,
//! «Appropriate Legal Notices»): el copyright, que no hay garantía, que se puede
//! redistribuir con esa licencia y cómo leerla. Aquí va también la atribución que
//! exigen los términos adicionales de `NOTICE.md` a quien parta de Midulive.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

const REPO: &str = "https://github.com/midudev/midulive";

pub fn open(window: &mut Window, cx: &mut App) {
    if window.has_active_dialog(cx) {
        return;
    }
    window.open_dialog(cx, |dialog, _, cx| dialog.w(px(460.)).child(body(cx)));
}

fn body(cx: &App) -> Div {
    let theme = cx.theme();
    let link = |id: &'static str, label: &'static str, url: String| {
        Button::new(id).xsmall().ghost().icon(IconName::ExternalLink).label(label).on_click(move |_, _, cx| cx.open_url(&url))
    };
    v_flex()
        .gap_3()
        .items_center()
        .text_center()
        .pb_2()
        .child(
            v_flex()
                .items_center()
                .child(div().text_lg().font_semibold().child("Midulive"))
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(tr!("ui.about.version_by_midudev", { version: env!("CARGO_PKG_VERSION") })),
                ),
        )
        .child(div().text_sm().child("Copyright © 2026 Miguel Ángel Durán (midudev)"))
        .child(div().text_xs().text_color(theme.muted_foreground).child(tr!("ui.about.free_software_you_can_redistribute"))).child(
            h_flex()
                .gap_1()
                .flex_wrap()
                .justify_center()
                .child(link(
                    "about-source",
                    tr!("ui.about.source_code"),
                    REPO.into(),
                ))
                .child(link(
                    "about-license",
                    tr!("ui.about.license"),
                    format!("{REPO}/blob/main/LICENSE"),
                ))
                .child(link(
                    "about-notice",
                    tr!("ui.about.additional_terms"),
                    format!("{REPO}/blob/main/NOTICE.md"),
                ))
                .child(link(
                    "about-third-party",
                    tr!("ui.about.third_party_licenses"),
                    format!("{REPO}/blob/main/THIRD_PARTY_LICENSES.md"),
                )),
        )
}

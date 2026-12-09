//! Ventana «Acerca de Midulive»: versión, copyright, licencia y enlaces.
//!
//! Son los avisos legales que pide la GPL-3.0 a una app con interfaz (sección 0,
//! «Appropriate Legal Notices»): el copyright, que no hay garantía, que se puede
//! redistribuir con esa licencia y cómo leerla. Aquí va también la atribución que
//! exigen los términos adicionales de `NOTICE.md` a quien parta de Midulive.

use crate::i18n::tr;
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
                        .child(trf!(
                            "Versión {} · por midudev",
                            "Version {} · by midudev",
                            "Version {} · par midudev",
                            "Versão {} · por midudev",
                            "Версия {} · от midudev",
                            "Version {} · von midudev",
                            "バージョン {} · midudev 作",
                            env!("CARGO_PKG_VERSION"),
                        )),
                ),
        )
        .child(div().text_sm().child("Copyright © 2026 Miguel Ángel Durán (midudev)"))
        .child(div().text_xs().text_color(theme.muted_foreground).child(tr(
            "Software libre: puedes redistribuirlo y modificarlo según la GNU General Public License versión 3, \
             con los términos adicionales de atribución y marca de NOTICE.md. Se ofrece SIN NINGUNA GARANTÍA.",
            "Free software: you can redistribute and modify it under the GNU General Public License version 3, \
             with the additional attribution and trademark terms in NOTICE.md. It comes with ABSOLUTELY NO WARRANTY.",
            "Logiciel libre : tu peux le redistribuer et le modifier selon la GNU General Public License version 3, avec les conditions supplémentaires d’attribution et de marque de NOTICE.md. Il est fourni SANS AUCUNE GARANTIE.",
            "Software livre: você pode redistribuí-lo e modificá-lo sob a GNU General Public License versão 3, com os termos adicionais de atribuição e marca de NOTICE.md. Ele é fornecido SEM NENHUMA GARANTIA.",
            "Свободное ПО: вы можете распространять и изменять его на условиях GNU General Public License версии 3 с дополнительными условиями об указании авторства и товарном знаке из NOTICE.md. Предоставляется БЕЗ КАКИХ-ЛИБО ГАРАНТИЙ.",
            "Freie Software: Du darfst sie unter der GNU General Public License Version 3 weitergeben und ändern, mit den zusätzlichen Namensnennungs- und Markenbedingungen aus NOTICE.md. Sie wird OHNE JEDE GEWÄHRLEISTUNG bereitgestellt.",
            "フリーソフトウェアです。GNU General Public License バージョン 3 と NOTICE.md の帰属表示・商標に関する追加条項に従って再配布・改変できます。いかなる保証もありません。",
        )))
        .child(
            h_flex()
                .gap_1()
                .flex_wrap()
                .justify_center()
                .child(link(
                    "about-source",
                    tr(
                        "Código fuente",
                        "Source code",
                        "Code source",
                        "Código-fonte",
                        "Исходный код",
                        "Quellcode",
                        "ソースコード",
                    ),
                    REPO.into(),
                ))
                .child(link(
                    "about-license",
                    tr("Licencia", "License", "Licence", "Licença", "Лицензия", "Lizenz", "ライセンス"),
                    format!("{REPO}/blob/main/LICENSE"),
                ))
                .child(link(
                    "about-notice",
                    tr(
                        "Términos adicionales",
                        "Additional terms",
                        "Conditions supplémentaires",
                        "Termos adicionais",
                        "Дополнительные условия",
                        "Zusätzliche Bedingungen",
                        "追加条項",
                    ),
                    format!("{REPO}/blob/main/NOTICE.md"),
                ))
                .child(link(
                    "about-third-party",
                    tr(
                        "Licencias de terceros",
                        "Third-party licenses",
                        "Licences tierces",
                        "Licenças de terceiros",
                        "Сторонние лицензии",
                        "Lizenzen von Drittanbietern",
                        "サードパーティのライセンス",
                    ),
                    format!("{REPO}/blob/main/THIRD_PARTY_LICENSES.md"),
                )),
        )
}

//! Indicador de GPU de la barra de estado y su panel: uso de GPU, si la
//! composición y la codificación van de verdad por GPU / hardware o han caído
//! a la CPU, y qué hacer para arreglarlo.

use super::main_view::MainView;
use super::{palette, settings};
use crate::config::EncoderKind;
use crate::engine::Stats;
use crate::engine::gpu::{self, EncoderStatus, Finding, Fix, Level, Renderer, Thermal};
use crate::i18n::tr;
use gpui_kit::component::button::Button;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

const BATTERY_SETTINGS: &str = "x-apple.systempreferences:com.apple.Battery-Settings.extension";

fn color(level: Level, _cx: &App) -> Hsla {
    match level {
        Level::Ok => palette::ok(),
        Level::Warn => palette::warn(),
        Level::Bad => palette::live(),
    }
}

fn dot(level: Level, cx: &App) -> Div {
    div().flex_none().size(px(7.)).rounded_full().bg(color(level, cx))
}

fn findings(s: &Stats, configured: EncoderKind) -> Vec<Finding> {
    gpu::diagnose(&s.gpu, &s.encoders, configured, s.frames_lagged)
}

/// «● GPU 39 %» en la barra de estado. Al hacer clic abre el panel.
pub fn status_item(main: &Entity<MainView>, cx: &App) -> Stateful<Div> {
    let m = main.read(cx);
    let s = &m.stats;
    let found = findings(s, m.config.output.encoder);
    let level = gpu::level(&found);
    let text = match (&s.gpu.renderer, s.gpu.utilization) {
        (Renderer::Failed, _) => tr(
            "GPU: sin Metal",
            "GPU: no Metal",
            "GPU : pas de Metal",
            "GPU: sem Metal",
            "GPU: нет Metal",
            "GPU: kein Metal",
            "GPU: Metal なし",
        )
        .to_string(),
        (_, Some(u)) => trf!(
            "GPU {u:.0} %",
            "GPU {u:.0}%",
            "GPU {u:.0} %",
            "GPU {u:.0}%",
            "GPU {u:.0}%",
            "GPU {u:.0} %",
            "GPU {u:.0}%",
        ),
        (_, None) => "GPU".to_string(),
    };
    let tooltip = match found.first() {
        Some(f) => trf!(
            "{}\nHaz clic para ver por qué y cómo arreglarlo.",
            "{}\nClick to see why and how to fix it.",
            "{}\nClique pour voir pourquoi et comment corriger.",
            "{}\nClique para ver por que e como resolver.",
            "{}\nНажмите, чтобы узнать причину и как исправить.",
            "{}\nKlicke, um Ursache und Lösung zu sehen.",
            "{}\nクリックすると原因と対処法を表示します。",
            f.title,
        ),
        None => tr(
            "Composición y codificación en la GPU.\nHaz clic para ver los detalles.",
            "Compositing and encoding on the GPU.\nClick for details.",
            "Composition et encodage sur le GPU.\nClique pour les détails.",
            "Composição e codificação na GPU.\nClique para ver os detalhes.",
            "Композитинг и кодирование на GPU.\nНажмите для подробностей.",
            "Compositing und Encoding auf der GPU.\nKlicke für Details.",
            "合成とエンコードは GPU で実行中。\nクリックで詳細を表示。",
        )
        .to_string(),
    };
    let main = main.clone();
    h_flex()
        .id("gpu-status")
        .debug_selector(|| "gpu-status".into())
        .gap_1p5()
        .px_1()
        .rounded(cx.theme().radius)
        .cursor_pointer()
        .hover(|el| el.bg(palette::row_hover()))
        .text_color(if level == Level::Ok { cx.theme().muted_foreground } else { color(level, cx) })
        .child(dot(level, cx))
        .child(super::steady(text, "GPU 000 %"))
        .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
        .on_click(move |_, window, cx| open(main.clone(), window, cx))
}

/// Cuerpo del panel. Va cacheado (la capa de diálogos se rehace con cada
/// frame del preview) y se rehace con las estadísticas, una vez por segundo.
struct GpuPanel {
    main: Entity<MainView>,
    _subs: [Subscription; 2],
}

impl Render for GpuPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        panel_body(&self.main, cx)
    }
}

/// Panel con el estado de cada etapa y los avisos; sigue los datos en vivo
/// mientras está abierto.
pub fn open(main: Entity<MainView>, window: &mut Window, cx: &mut App) {
    if window.has_active_dialog(cx) {
        return;
    }
    let ticker = main.read(cx).ticker.clone();
    let panel = cx.new(|cx| GpuPanel {
        _subs: [cx.observe(&main, |_, _, cx| cx.notify()), cx.observe(&ticker, |_, _, cx| cx.notify())],
        main,
    });
    let body = cx.new(|_| super::measured::Measured::new(panel));
    window.open_dialog(cx, move |dialog, _, cx| {
        dialog.title("GPU").w(px(560.)).child(super::measured::Measured::element(&body, cx))
    });
}

fn panel_body(main: &Entity<MainView>, cx: &App) -> Div {
    let m = main.read(cx);
    let s = &m.stats;
    let configured = m.config.output.encoder;
    let found = findings(s, configured);
    let level = gpu::level(&found);
    let theme = cx.theme();
    let summary = match level {
        Level::Ok => tr(
            "Todo se procesa en la GPU",
            "Everything runs on the GPU",
            "Tout tourne sur le GPU",
            "Tudo roda na GPU",
            "Всё работает на GPU",
            "Alles läuft auf der GPU",
            "すべて GPU で動作しています",
        )
        .to_string(),
        _ if found.len() == 1 => {
            tr("Hay 1 aviso", "1 warning", "1 avertissement", "1 aviso", "1 предупреждение", "1 Warnung", "警告 1 件")
                .to_string()
        }
        _ => trf!(
            "Hay {} avisos",
            "{} warnings",
            "{} avertissements",
            "{} avisos",
            "Предупреждений: {}",
            "{} Warnungen",
            "警告 {} 件",
            found.len(),
        ),
    };
    v_flex()
        .gap_4()
        .child(
            h_flex()
                .gap_2()
                .text_sm()
                .child(dot(level, cx).size(px(9.)))
                .child(div().text_color(color(level, cx)).child(summary)),
        )
        .child(stages(s, configured, cx))
        .when(!found.is_empty(), |el| {
            el.child(v_flex().gap_2().children(
                found.into_iter().enumerate().map(|(ix, f)| finding_card(ix, f, main, cx)),
            ))
        })
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(tr(
                    "Captura, composición, preview y codificación comparten buffers de GPU (IOSurface): el vídeo no pasa por la CPU mientras todo esté en verde.",
                    "Capture, compositing, preview and encoding share GPU buffers (IOSurface): video never goes through the CPU while everything is green.",
                    "Capture, composition, aperçu et encodage partagent des buffers GPU (IOSurface) : la vidéo ne passe jamais par le CPU tant que tout est vert.",
                    "Captura, composição, prévia e codificação compartilham buffers da GPU (IOSurface): o vídeo nunca passa pela CPU enquanto tudo estiver verde.",
                    "Захват, композитинг, предпросмотр и кодирование используют общие буферы GPU (IOSurface): пока всё зелёное, видео не проходит через CPU.",
                    "Aufnahme, Compositing, Vorschau und Encoding teilen sich GPU-Puffer (IOSurface): Solange alles grün ist, geht das Video nie über die CPU.",
                    "キャプチャ・合成・プレビュー・エンコードは GPU バッファ（IOSurface）を共有します。すべて緑の間、映像は CPU を通りません。",
                )),
        )
}

/// Filas «etapa · valor · estado».
fn stages(s: &Stats, configured: EncoderKind, cx: &App) -> Div {
    let theme = cx.theme();
    let row = |label: &'static str, value: String, level: Option<Level>| {
        h_flex()
            .gap_3()
            .py_1p5()
            .border_b_1()
            .border_color(theme.border)
            .child(div().w(px(130.)).flex_none().text_color(theme.muted_foreground).child(label))
            .child(div().flex_1().min_w_0().truncate().child(value))
            .when_some(level, |el, level| el.child(dot(level, cx)))
    };
    let (composition, composition_level) = match &s.gpu.renderer {
        Renderer::Metal { name, .. } => (format!("Metal · {name}"), Level::Ok),
        Renderer::Pending => (
            tr(
                "Sin componer todavía",
                "Not compositing yet",
                "Pas encore de composition",
                "Ainda sem composição",
                "Композитинг ещё не идёт",
                "Noch kein Compositing",
                "まだ合成していません",
            )
                .into(),
            Level::Ok,
        ),
        Renderer::Failed => (
            tr(
                "Sin GPU: no se pudo crear el dispositivo Metal",
                "No GPU: could not create the Metal device",
                "Pas de GPU : impossible de créer le périphérique Metal",
                "Sem GPU: não foi possível criar o dispositivo Metal",
                "Нет GPU: не удалось создать устройство Metal",
                "Keine GPU: Das Metal-Gerät konnte nicht erstellt werden",
                "GPU なし: Metal デバイスを作成できませんでした",
            )
            .into(),
            Level::Bad,
        ),
    };
    let encoder_rows: Vec<Div> = if s.encoders.is_empty() {
        let level = if configured == EncoderKind::H264Software { Level::Warn } else { Level::Ok };
        let value = trf!(
            "{} · al emitir o grabar",
            "{} · when streaming or recording",
            "{} · pendant la diffusion ou l’enregistrement",
            "{} · ao transmitir ou gravar",
            "{} · при трансляции или записи",
            "{} · beim Streamen oder Aufnehmen",
            "{} · 配信中または録画中",
            encoder_name(configured, None),
        );
        vec![row(
            tr("Codificación", "Encoding", "Encodage", "Codificação", "Кодирование", "Encoding", "エンコード"),
            value,
            Some(level),
        )]
    } else {
        s.encoders
            .iter()
            .map(|e| {
                let label = if s.encoders.len() > 1 && e.canvas == crate::config::Canvas::Vertical {
                    tr(
                        "Codificación (vertical)",
                        "Encoding (vertical)",
                        "Encodage (vertical)",
                        "Codificação (vertical)",
                        "Кодирование (вертикальное)",
                        "Encoding (vertikal)",
                        "エンコード（縦型）",
                    )
                } else {
                    tr("Codificación", "Encoding", "Encodage", "Codificação", "Кодирование", "Encoding", "エンコード")
                };
                let value = match &e.detail {
                    Some(detail) => format!("{detail} · {}", encoder_name(e.kind, Some(e))),
                    None => encoder_name(e.kind, Some(e)),
                };
                row(label, value, Some(encoder_level(e)))
            })
            .collect()
    };
    let usage = match (s.gpu.utilization, s.gpu.utilization_avg) {
        (Some(u), Some(avg)) => (
            trf!(
                "{u:.0} % en todo el sistema",
                "{u:.0}% system-wide",
                "{u:.0} % pour tout le système",
                "{u:.0}% em todo o sistema",
                "{u:.0}% по системе",
                "{u:.0} % systemweit",
                "システム全体で {u:.0}%",
            ),
            Some(if avg >= gpu::BUSY_PERCENT { Level::Warn } else { Level::Ok }),
        ),
        _ => (
            tr(
                "No disponible",
                "Not available",
                "Non disponible",
                "Indisponível",
                "Недоступно",
                "Nicht verfügbar",
                "利用できません",
            )
            .to_string(),
            None,
        ),
    };
    let thermal = match s.gpu.thermal {
        Thermal::Nominal => ("Normal", Level::Ok),
        Thermal::Fair => (
            tr(
                "Algo elevada",
                "Slightly elevated",
                "Légèrement élevée",
                "Um pouco elevada",
                "Слегка повышенное",
                "Leicht erhöht",
                "やや高め",
            ),
            Level::Ok,
        ),
        Thermal::Serious => (
            tr(
                "Alta: macOS reduce el rendimiento",
                "High: macOS reduces performance",
                "Élevée : macOS réduit les performances",
                "Alta: o macOS reduz o desempenho",
                "Высокое: macOS снижает производительность",
                "Hoch: macOS drosselt die Leistung",
                "高い: macOS が性能を下げています",
            ),
            Level::Warn,
        ),
        Thermal::Critical => (
            tr(
                "Crítica: macOS reduce mucho el rendimiento",
                "Critical: macOS greatly reduces performance",
                "Critique : macOS réduit fortement les performances",
                "Crítica: o macOS reduz muito o desempenho",
                "Критическое: macOS сильно снижает производительность",
                "Kritisch: macOS drosselt die Leistung stark",
                "危険: macOS が性能を大きく下げています",
            ),
            Level::Bad,
        ),
    };
    v_flex()
        .text_sm()
        .child(row(
            tr("Composición", "Compositing", "Composition", "Composição", "Композитинг", "Compositing", "合成"),
            composition,
            Some(composition_level),
        ))
        .child(row(
            "Preview",
            tr(
                "Reescalado en la GPU desde la composición",
                "Scaled on the GPU from the composite",
                "Mis à l’échelle sur le GPU depuis la composition",
                "Redimensionado na GPU a partir da composição",
                "Масштабируется на GPU из общего кадра",
                "Auf der GPU aus dem Gesamtbild skaliert",
                "合成結果から GPU で拡大縮小",
            )
            .into(),
            Some(composition_level),
        ))
        .children(encoder_rows)
        .child(row(
            tr(
                "Uso de GPU",
                "GPU usage",
                "Utilisation du GPU",
                "Uso da GPU",
                "Загрузка GPU",
                "GPU-Auslastung",
                "GPU 使用率",
            ),
            usage.0,
            usage.1,
        ))
        .child(row(
            tr("Temperatura", "Temperature", "Température", "Temperatura", "Температура", "Temperatur", "温度"),
            thermal.0.into(),
            Some(thermal.1),
        ))
        .child(row(
            tr(
                "Bajo consumo",
                "Low Power Mode",
                "Mode économie d’énergie",
                "Pouca Energia",
                "Режим энергосбережения",
                "Stromsparmodus",
                "低電力モード",
            ),
            if s.gpu.low_power_mode {
                tr("Activado", "On", "Activé", "Ativado", "Вкл.", "An", "オン").into()
            } else {
                tr("Desactivado", "Off", "Désactivé", "Desativado", "Выкл.", "Aus", "オフ").into()
            },
            Some(if s.gpu.low_power_mode { Level::Warn } else { Level::Ok }),
        ))
}

fn encoder_name(kind: EncoderKind, status: Option<&EncoderStatus>) -> String {
    let base = match kind {
        EncoderKind::H264Hardware => "VideoToolbox H.264",
        EncoderKind::HevcHardware => "VideoToolbox HEVC",
        EncoderKind::H264Software => tr(
            "VideoToolbox H.264 por software (CPU)",
            "VideoToolbox H.264 software (CPU)",
            "VideoToolbox H.264 logiciel (CPU)",
            "VideoToolbox H.264 por software (CPU)",
            "VideoToolbox H.264 программный (CPU)",
            "VideoToolbox H.264 Software (CPU)",
            "VideoToolbox H.264 ソフトウェア（CPU）",
        ),
    };
    match (kind, status.and_then(|s| s.hardware)) {
        (EncoderKind::H264Software, _) => base.into(),
        (_, Some(true)) => format!("{base} · hardware (Media Engine)"),
        (_, Some(false)) => {
            trf!(
                "{base} · ¡en la CPU!",
                "{base} · on the CPU!",
                "{base} · sur le CPU !",
                "{base} · na CPU!",
                "{base} · на CPU!",
                "{base} · auf der CPU!",
                "{base} · CPU で実行中！",
            )
        }
        (_, None) => format!("{base} · hardware"),
    }
}

fn encoder_level(e: &EncoderStatus) -> Level {
    match (e.kind, e.hardware) {
        (EncoderKind::H264Software, _) => Level::Warn,
        (_, Some(false)) => Level::Bad,
        _ => Level::Ok,
    }
}

fn finding_card(ix: usize, f: Finding, main: &Entity<MainView>, cx: &App) -> Div {
    let theme = cx.theme();
    let accent = color(f.level, cx);
    let action = f.action.map(|fix| {
        let main = main.clone();
        let (label, icon) = match fix {
            Fix::UseHardwareEncoder => (
                tr(
                    "Usar H.264 por hardware",
                    "Use hardware H.264",
                    "Utiliser le H.264 matériel",
                    "Usar H.264 por hardware",
                    "Использовать аппаратный H.264",
                    "Hardware-H.264 verwenden",
                    "ハードウェア H.264 を使う",
                ),
                IconName::Cpu,
            ),
            Fix::OpenBatterySettings => (
                tr(
                    "Abrir ajustes de batería",
                    "Open battery settings",
                    "Ouvrir les réglages de la batterie",
                    "Abrir ajustes de bateria",
                    "Открыть настройки аккумулятора",
                    "Batterie-Einstellungen öffnen",
                    "バッテリー設定を開く",
                ),
                IconName::ExternalLink,
            ),
            Fix::OpenVideoSettings => (
                tr(
                    "Ajustes de vídeo",
                    "Video settings",
                    "Réglages vidéo",
                    "Ajustes de vídeo",
                    "Настройки видео",
                    "Video-Einstellungen",
                    "ビデオ設定",
                ),
                IconName::Settings,
            ),
        };
        Button::new(("gpu-fix", ix))
            .small()
            .outline()
            .icon(icon)
            .label(label)
            .on_click(move |_, window, cx| apply(fix, &main, window, cx))
    });
    v_flex()
        .gap_1()
        .p_3()
        .rounded(theme.radius)
        .border_1()
        .border_color(accent.opacity(0.35))
        .bg(accent.opacity(0.06))
        .child(
            h_flex()
                .gap_2()
                .text_sm()
                .text_color(accent)
                .child(Icon::new(if f.level == Level::Bad { IconName::CircleX } else { IconName::TriangleAlert }).small())
                .child(f.title),
        )
        .child(div().text_xs().child(f.why))
        .child(div().text_xs().text_color(theme.muted_foreground).child(trf!(
            "Qué hacer: {}",
            "What to do: {}",
            "Que faire : {}",
            "O que fazer: {}",
            "Что сделать: {}",
            "Was zu tun ist: {}",
            "対処法: {}",
            f.fix,
        )))
        .when_some(action, |el, button| el.child(h_flex().pt_1().child(button)))
}

pub(super) fn apply(fix: Fix, main: &Entity<MainView>, window: &mut Window, cx: &mut App) {
    match fix {
        Fix::UseHardwareEncoder => {
            main.update(cx, |m, cx| {
                m.config.output.encoder = EncoderKind::H264Hardware;
                m.settings_changed(cx);
            });
        }
        Fix::OpenBatterySettings => cx.open_url(BATTERY_SETTINGS),
        Fix::OpenVideoSettings => {
            window.close_dialog(cx);
            // Pestañas de Ajustes: Emisión, Salida, Vídeo, Audio, Grabación.
            main.update(cx, |m, cx| settings::open_tab(m, 2, window, cx));
        }
    }
}

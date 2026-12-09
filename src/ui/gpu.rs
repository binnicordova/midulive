//! Indicador de GPU de la barra de estado y su panel: uso de GPU, si la
//! composición y la codificación van de verdad por GPU / hardware o han caído
//! a la CPU, y qué hacer para arreglarlo.

use super::main_view::MainView;
use super::{palette, settings};
use crate::config::EncoderKind;
use crate::engine::Stats;
use crate::engine::gpu::{self, EncoderStatus, Finding, Fix, Level, Renderer, Thermal};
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
        (Renderer::Failed, _) => tr!("ui.gpu.gpu_no_metal").to_string(),
        (_, Some(u)) => tr!("ui.gpu.gpu", { u: format!("{u:.0}") }),
        (_, None) => "GPU".to_string(),
    };
    let tooltip = match found.first() {
        Some(f) => tr!("ui.gpu.click_to_see_why_and", { title: f.title }),
        None => tr!("ui.gpu.compositing_and_encoding_on_the").to_string(),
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
        Level::Ok => tr!("ui.gpu.everything_runs_on_the_gpu").to_string(),
        _ if found.len() == 1 => {
            tr!("ui.gpu.1_warning").to_string()
        }
        _ => tr!("ui.gpu.warnings", { count: found.len() }),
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
                .child(tr!("ui.gpu.capture_compositing_preview_and_encoding")),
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
            tr!("ui.gpu.not_compositing_yet").into(),
            Level::Ok,
        ),
        Renderer::Failed => (
            tr!("ui.gpu.no_gpu_could_not_create").into(),
            Level::Bad,
        ),
    };
    let encoder_rows: Vec<Div> = if s.encoders.is_empty() {
        let level = if configured == EncoderKind::H264Software { Level::Warn } else { Level::Ok };
        let value = tr!("ui.gpu.when_streaming_or_recording", { encoder: encoder_name(configured, None) });
        vec![row(
            tr!("ui.gpu.encoding"),
            value,
            Some(level),
        )]
    } else {
        s.encoders
            .iter()
            .map(|e| {
                let label = if s.encoders.len() > 1 && e.canvas == crate::config::Canvas::Vertical {
                    tr!("ui.gpu.encoding_vertical")
                } else {
                    tr!("ui.gpu.encoding")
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
            tr!("ui.gpu.system_wide", { u: format!("{u:.0}") }),
            Some(if avg >= gpu::BUSY_PERCENT { Level::Warn } else { Level::Ok }),
        ),
        _ => (
            tr!("ui.gpu.not_available").to_string(),
            None,
        ),
    };
    let thermal = match s.gpu.thermal {
        Thermal::Nominal => ("Normal", Level::Ok),
        Thermal::Fair => (
            tr!("ui.gpu.slightly_elevated"),
            Level::Ok,
        ),
        Thermal::Serious => (
            tr!("ui.gpu.high_macos_reduces_performance"),
            Level::Warn,
        ),
        Thermal::Critical => (
            tr!("ui.gpu.critical_macos_greatly_reduces_performance"),
            Level::Bad,
        ),
    };
    v_flex()
        .text_sm()
        .child(row(
            tr!("ui.gpu.compositing"),
            composition,
            Some(composition_level),
        ))
        .child(row(
            "Preview",
            tr!("ui.gpu.scaled_on_the_gpu_from").into(),
            Some(composition_level),
        ))
        .children(encoder_rows)
        .child(row(
            tr!("ui.gpu.gpu_usage"),
            usage.0,
            usage.1,
        ))
        .child(row(
            tr!("ui.gpu.temperature"),
            thermal.0.into(),
            Some(thermal.1),
        ))
        .child(row(
            tr!("ui.gpu.low_power_mode"),
            if s.gpu.low_power_mode {
                tr!("ui.gpu.on").into()
            } else {
                tr!("ui.gpu.off").into()
            },
            Some(if s.gpu.low_power_mode { Level::Warn } else { Level::Ok }),
        ))
}

fn encoder_name(kind: EncoderKind, status: Option<&EncoderStatus>) -> String {
    let base = match kind {
        EncoderKind::H264Hardware => "VideoToolbox H.264",
        EncoderKind::HevcHardware => "VideoToolbox HEVC",
        EncoderKind::H264Software => tr!("ui.gpu.videotoolbox_h_264_software_cpu"),
    };
    match (kind, status.and_then(|s| s.hardware)) {
        (EncoderKind::H264Software, _) => base.into(),
        (_, Some(true)) => format!("{base} · hardware (Media Engine)"),
        (_, Some(false)) => {
            tr!("ui.gpu.on_the_cpu", { base })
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
                tr!("ui.gpu.use_hardware_h_264"),
                IconName::Cpu,
            ),
            Fix::OpenBatterySettings => (
                tr!("ui.gpu.open_battery_settings"),
                IconName::ExternalLink,
            ),
            Fix::OpenVideoSettings => (
                tr!("ui.gpu.video_settings"),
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
        .child(div().text_xs().text_color(theme.muted_foreground).child(tr!("ui.gpu.what_to_do", { fix: f.fix })))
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

//! Estado de la GPU para la barra de estado: uso, dispositivo Metal, límites
//! que impone macOS (temperatura, bajo consumo) y qué parte del pipeline se
//! está haciendo de verdad en la GPU o, sin avisar, en la CPU.

use crate::i18n::Percent;
use crate::config::EncoderKind;
use objc2_foundation::{NSProcessInfo, NSProcessInfoThermalState};
use std::time::{Duration, Instant};

/// Estado del compositor Metal.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Renderer {
    /// Todavía no se ha compuesto nada.
    #[default]
    Pending,
    /// Compone en la GPU con este dispositivo.
    Metal { name: String, registry_id: u64 },
    /// No se pudo crear el dispositivo Metal o compilar los shaders.
    Failed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Thermal {
    #[default]
    Nominal,
    Fair,
    Serious,
    Critical,
}

/// Codificador activo de un lienzo y si VideoToolbox confirma que usa el chip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncoderStatus {
    pub canvas: crate::config::Canvas,
    pub kind: EncoderKind,
    /// `None`: VideoToolbox no lo informa.
    pub hardware: Option<bool>,
    /// Para quién es, si no es el codificador del lienzo (p. ej. «Twitch 1280×720»).
    pub detail: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GpuStats {
    pub renderer: Renderer,
    /// Uso de la GPU en todo el sistema (%), como el Monitor de Actividad.
    pub utilization: Option<f32>,
    /// Media de los últimos segundos: los avisos no saltan por un pico suelto.
    pub utilization_avg: Option<f32>,
    pub thermal: Thermal,
    pub low_power_mode: bool,
}

/// Lee el uso de GPU una vez por segundo como mucho.
#[derive(Default)]
pub(crate) struct GpuSampler {
    last: Option<Instant>,
    utilization: Option<f32>,
    avg: Option<f32>,
    thermal: Thermal,
    low_power_mode: bool,
}

impl GpuSampler {
    pub fn sample(&mut self, renderer: &Renderer) -> GpuStats {
        let now = Instant::now();
        if !self.last.is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(900)) {
            self.last = Some(now);
            let registry_id = match renderer {
                Renderer::Metal { registry_id, .. } => Some(*registry_id),
                _ => None,
            };
            self.utilization = device_utilization(registry_id);
            self.avg = match (self.avg, self.utilization) {
                (Some(avg), Some(u)) => Some(avg + (u - avg) * 0.35),
                (_, u) => u,
            };
            objc2::rc::autoreleasepool(|_| {
                let info = NSProcessInfo::processInfo();
                self.thermal = match info.thermalState() {
                    NSProcessInfoThermalState::Fair => Thermal::Fair,
                    NSProcessInfoThermalState::Serious => Thermal::Serious,
                    NSProcessInfoThermalState::Critical => Thermal::Critical,
                    _ => Thermal::Nominal,
                };
                self.low_power_mode = info.isLowPowerModeEnabled();
            });
        }
        GpuStats {
            renderer: renderer.clone(),
            utilization: self.utilization,
            utilization_avg: self.avg,
            thermal: self.thermal,
            low_power_mode: self.low_power_mode,
        }
    }
}

// ---------- IOKit ----------

/// «Device Utilization %» de las estadísticas del acelerador (IOAccelerator).
/// Con varias GPU se queda con la del compositor; si no la encuentra, la más usada.
fn device_utilization(registry_id: Option<u64>) -> Option<f32> {
    platform::iokit::accelerator_utilization(registry_id)
}

// ---------- Diagnóstico ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Ok,
    Warn,
    Bad,
}

/// Arreglo que el panel puede aplicar con un botón.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    UseHardwareEncoder,
    OpenBatterySettings,
    OpenVideoSettings,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub level: Level,
    pub title: String,
    /// Por qué pasa.
    pub why: String,
    /// Qué hacer.
    pub fix: String,
    pub action: Option<Fix>,
}

/// Uso de GPU (media de unos segundos) a partir del que se avisa.
pub const BUSY_PERCENT: f32 = 90.;

/// Qué no va como debería, de más a menos grave. `configured` es el
/// codificador elegido en Ajustes (para avisar antes de emitir).
pub fn diagnose(
    gpu: &GpuStats,
    encoders: &[EncoderStatus],
    configured: EncoderKind,
    frames_lagged: u64,
) -> Vec<Finding> {
    let mut out = Vec::new();
    if gpu.renderer == Renderer::Failed {
        out.push(Finding {
            level: Level::Bad,
            title: tr!("engine.gpu.compositing_has_no_gpu").into(),
            why: tr!("engine.gpu.could_not_create_the_compositors").into(),
            fix: tr!("engine.gpu.restart_midulive_and_if_it").into(),
            action: None,
        });
    }
    for e in encoders.iter().filter(|e| e.kind != EncoderKind::H264Software && e.hardware == Some(false)) {
        out.push(Finding {
            level: Level::Bad,
            title: tr!("engine.gpu.the_canvas_encoder_is_running", { canvas: e.canvas.label().to_lowercase() }),
            why: tr!("engine.gpu.was_requested_but_videotoolbox_reports", { encoder: e.kind.label() }),
            fix: tr!("engine.gpu.stop_and_restart_the_stream").into(),
            action: None,
        });
    }
    let software_live = encoders.iter().any(|e| e.kind == EncoderKind::H264Software);
    if software_live || (encoders.is_empty() && configured == EncoderKind::H264Software) {
        out.push(Finding {
            level: Level::Warn,
            title: tr!("engine.gpu.software_encoding").into(),
            why: tr!("engine.gpu.encodes_on_the_cpu_more", { encoder: EncoderKind::H264Software.label() }),
            fix: if software_live {
                tr!("engine.gpu.switch_to_hardware_h_264").into()
            } else {
                tr!("engine.gpu.switch_to_hardware_h_264_before").into()
            },
            action: (configured == EncoderKind::H264Software).then_some(Fix::UseHardwareEncoder),
        });
    }
    if gpu.thermal >= Thermal::Serious {
        let critical = gpu.thermal == Thermal::Critical;
        out.push(Finding {
            level: if critical { Level::Bad } else { Level::Warn },
            title: tr!("engine.gpu.the_mac_is_heating_up").into(),
            why: if critical {
                tr!("engine.gpu.critical_thermal_state_macos_lowers")
            } else {
                tr!("engine.gpu.high_thermal_state_macos_lowers")
            }
            .into(),
            fix: tr!("engine.gpu.leave_room_for_ventilation_close").into(),
            action: Some(Fix::OpenVideoSettings),
        });
    }
    if gpu.low_power_mode {
        out.push(Finding {
            level: Level::Warn,
            title: tr!("engine.gpu.low_power_mode_is_on").into(),
            why: tr!("engine.gpu.macos_limits_gpu_and_cpu").into(),
            fix: tr!("engine.gpu.turn_it_off_in_system").into(),
            action: Some(Fix::OpenBatterySettings),
        });
    }
    if let Some(avg) = gpu.utilization_avg.filter(|u| *u >= BUSY_PERCENT) {
        let lagged = if frames_lagged > 0 {
            tr!("engine.gpu.frames_have_already_been_dropped", { frames_lagged })
        } else {
            String::new()
        };
        out.push(Finding {
            level: Level::Warn,
            title: tr!("engine.gpu.gpu_almost_maxed_out", { avg: Percent::new(avg.into(), 0) }),
            why: tr!("engine.gpu.the_system_wide_gpu_is", { lagged }),
            fix: tr!("engine.gpu.close_apps_that_use_the").into(),
            action: Some(Fix::OpenVideoSettings),
        });
    }
    out.sort_by(|a, b| b.level.cmp(&a.level));
    out
}

/// Nivel global (el del aviso más grave).
pub fn level(findings: &[Finding]) -> Level {
    findings.iter().map(|f| f.level).max().unwrap_or(Level::Ok)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Canvas;

    fn metal() -> GpuStats {
        GpuStats {
            renderer: Renderer::Metal { name: "Apple M3".into(), registry_id: 1 },
            utilization: Some(30.),
            utilization_avg: Some(30.),
            ..GpuStats::default()
        }
    }

    #[test]
    fn todo_en_gpu_es_verde() {
        let enc = [EncoderStatus { canvas: Canvas::Main, kind: EncoderKind::H264Hardware, hardware: Some(true), detail: None }];
        assert!(diagnose(&metal(), &enc, EncoderKind::H264Hardware, 0).is_empty());
        assert_eq!(level(&[]), Level::Ok);
    }

    #[test]
    fn codificador_que_cae_a_cpu_es_rojo() {
        let enc = [EncoderStatus { canvas: Canvas::Main, kind: EncoderKind::HevcHardware, hardware: Some(false), detail: None }];
        let f = diagnose(&metal(), &enc, EncoderKind::HevcHardware, 0);
        assert_eq!(level(&f), Level::Bad);
        assert!(f[0].title.contains("CPU"));
    }

    #[test]
    fn software_avisa_antes_y_durante_la_emision() {
        let f = diagnose(&metal(), &[], EncoderKind::H264Software, 0);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].action, Some(Fix::UseHardwareEncoder));
        let enc = [EncoderStatus { canvas: Canvas::Main, kind: EncoderKind::H264Software, hardware: Some(false), detail: None }];
        let f = diagnose(&metal(), &enc, EncoderKind::H264Software, 0);
        assert_eq!(f.len(), 1, "el software elegido no es una caída a CPU");
        assert_eq!(level(&f), Level::Warn);
    }

    #[test]
    fn sin_metal_y_gpu_saturada() {
        let mut gpu = metal();
        gpu.renderer = Renderer::Failed;
        gpu.utilization_avg = Some(97.);
        gpu.low_power_mode = true;
        let f = diagnose(&gpu, &[], EncoderKind::H264Hardware, 12);
        assert_eq!(f.len(), 3);
        assert_eq!(f[0].level, Level::Bad, "lo más grave primero");
        assert!(f.iter().any(|f| f.why.contains("12 frames")));
    }

    #[test]
    fn lee_el_uso_de_gpu() {
        // En cualquier Mac con GPU hay un IOAccelerator con estadísticas.
        let u = device_utilization(None).expect("uso de GPU");
        assert!((0.0..=100.0).contains(&u));
    }
}

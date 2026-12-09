//! Estado de la GPU para la barra de estado: uso, dispositivo Metal, límites
//! que impone macOS (temperatura, bajo consumo) y qué parte del pipeline se
//! está haciendo de verdad en la GPU o, sin avisar, en la CPU.

use crate::config::EncoderKind;
use crate::i18n::tr;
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
            title: tr(
                "La composición no tiene GPU",
                "Compositing has no GPU",
                "La composition n’a pas de GPU",
                "A composição não tem GPU",
                "Для композитинга нет GPU",
                "Für das Compositing gibt es keine GPU",
                "合成に使える GPU がありません",
            ).into(),
            why: tr(
                "No se pudo crear el dispositivo Metal del compositor: la escena no se compone y el preview, la emisión y la grabación se quedan sin imagen.",
                "Could not create the compositor's Metal device: the scene is not composited and the preview, stream and recording get no picture.",
                "Impossible de créer le périphérique Metal du compositeur : la scène n’est pas composée et l’aperçu, le stream et l’enregistrement restent sans image.",
                "Não foi possível criar o dispositivo Metal do compositor: a cena não é composta e a prévia, a transmissão e a gravação ficam sem imagem.",
                "Не удалось создать устройство Metal для композитинга: сцена не собирается, и предпросмотр, трансляция и запись остаются без картинки.",
                "Das Metal-Gerät für das Compositing konnte nicht erstellt werden: Die Szene wird nicht zusammengesetzt, Vorschau, Stream und Aufnahme bekommen kein Bild.",
                "合成用の Metal デバイスを作成できませんでした。シーンが合成されず、プレビュー・配信・録画に映像が出ません。",
            )
            .into(),
            fix: tr(
                "Reinicia Midulive y, si sigue igual, el Mac. En una máquina virtual, activa la aceleración gráfica (Metal).",
                "Restart Midulive and, if it persists, the Mac. In a virtual machine, turn on graphics acceleration (Metal).",
                "Redémarre Midulive et, si le problème persiste, le Mac. Dans une machine virtuelle, active l’accélération graphique (Metal).",
                "Reinicie o Midulive e, se continuar, o Mac. Em uma máquina virtual, ative a aceleração gráfica (Metal).",
                "Перезапустите Midulive, а если не поможет — Mac. В виртуальной машине включите графическое ускорение (Metal).",
                "Starte Midulive neu und, falls es bleibt, den Mac. In einer virtuellen Maschine aktiviere die Grafikbeschleunigung (Metal).",
                "Midulive を再起動し、それでも続く場合は Mac を再起動してください。仮想マシンではグラフィックアクセラレーション（Metal）を有効にしてください。",
            )
            .into(),
            action: None,
        });
    }
    for e in encoders.iter().filter(|e| e.kind != EncoderKind::H264Software && e.hardware == Some(false)) {
        out.push(Finding {
            level: Level::Bad,
            title: trf!(
                "El codificador del lienzo {} va por CPU",
                "The {} canvas encoder is running on the CPU",
                "L’encodeur du canevas {} tourne sur le CPU",
                "O codificador do canvas {} está rodando na CPU",
                "Кодировщик холста {} работает на CPU",
                "Der Encoder der Leinwand {} läuft auf der CPU",
                "キャンバス {} のエンコーダーが CPU で動作しています",
                e.canvas.label().to_lowercase(),
            ),
            why: trf!(
                "Se pidió {} pero VideoToolbox informa de que no usa el codificador del chip: la CPU hace el trabajo.",
                "{} was requested but VideoToolbox reports it is not using the chip's encoder: the CPU is doing the work.",
                "{} a été demandé mais VideoToolbox indique qu’il n’utilise pas l’encodeur de la puce : c’est le CPU qui fait le travail.",
                "{} foi solicitado, mas o VideoToolbox informa que não está usando o codificador do chip: a CPU está fazendo o trabalho.",
                "Был запрошен {}, но VideoToolbox сообщает, что аппаратный кодировщик чипа не используется: работу выполняет CPU.",
                "{} wurde angefordert, aber VideoToolbox meldet, dass der Encoder des Chips nicht genutzt wird: Die CPU erledigt die Arbeit.",
                "{} を要求しましたが、VideoToolbox によるとチップのエンコーダーは使われていません。CPU が処理しています。",
                e.kind.label(),
            ),
            fix: tr(
                "Detén y vuelve a iniciar la emisión. Si se repite, cierra otras apps que codifiquen vídeo (videollamadas, otra app de streaming o grabación): el chip admite pocas sesiones a la vez.",
                "Stop and restart the stream. If it happens again, close other apps that encode video (video calls, another streaming or recording app): the chip only supports a few sessions at once.",
                "Arrête et relance le stream. Si cela se reproduit, ferme les autres apps qui encodent de la vidéo (appels vidéo, autre app de streaming ou d’enregistrement) : la puce ne gère que quelques sessions à la fois.",
                "Pare e inicie a transmissão de novo. Se acontecer de novo, feche outros apps que codificam vídeo (videochamadas, outro app de transmissão ou gravação): o chip só aceita poucas sessões ao mesmo tempo.",
                "Остановите и снова запустите трансляцию. Если повторится, закройте другие приложения, которые кодируют видео (видеозвонки, другую программу для трансляции или записи): чип поддерживает лишь несколько сеансов одновременно.",
                "Stoppe den Stream und starte ihn neu. Passiert es wieder, schließe andere Apps, die Video encodieren (Videoanrufe, eine andere Streaming- oder Aufnahme-App): Der Chip unterstützt nur wenige Sitzungen gleichzeitig.",
                "配信を停止して再開してください。再発する場合は、動画をエンコードする他のアプリ（ビデオ通話、別の配信・録画アプリ）を閉じてください。チップが同時に扱えるセッションは少数です。",
            )
            .into(),
            action: None,
        });
    }
    let software_live = encoders.iter().any(|e| e.kind == EncoderKind::H264Software);
    if software_live || (encoders.is_empty() && configured == EncoderKind::H264Software) {
        out.push(Finding {
            level: Level::Warn,
            title: tr(
                "Codificación por software",
                "Software encoding",
                "Encodage logiciel",
                "Codificação por software",
                "Программное кодирование",
                "Software-Encoding",
                "ソフトウェアエンコード",
            ).into(),
            why: trf!(
                "{} codifica en la CPU: más carga y más calor que el codificador por hardware, que deja la CPU libre.",
                "{} encodes on the CPU: more load and more heat than the hardware encoder, which leaves the CPU free.",
                "{} encode sur le CPU : plus de charge et plus de chaleur que l’encodeur matériel, qui laisse le CPU libre.",
                "{} codifica na CPU: mais carga e mais calor que o codificador por hardware, que deixa a CPU livre.",
                "{} кодирует на CPU: нагрузка и нагрев выше, чем у аппаратного кодировщика, который оставляет CPU свободным.",
                "{} encodiert auf der CPU: mehr Last und mehr Wärme als der Hardware-Encoder, der die CPU frei lässt.",
                "{} は CPU でエンコードします。CPU を空けておけるハードウェアエンコーダーより負荷も発熱も大きくなります。",
                EncoderKind::H264Software.label(),
            ),
            fix: if software_live {
                tr(
                    "Cambia a H.264 por hardware; se aplicará en la próxima emisión.",
                    "Switch to hardware H.264; it will apply on the next stream.",
                    "Passe au H.264 matériel ; ce sera appliqué au prochain stream.",
                    "Mude para H.264 por hardware; vai valer na próxima transmissão.",
                    "Переключитесь на аппаратный H.264; это применится к следующей трансляции.",
                    "Wechsle zu Hardware-H.264; das gilt ab dem nächsten Stream.",
                    "ハードウェア H.264 に切り替えてください。次の配信から適用されます。",
                )
                .into()
            } else {
                tr(
                    "Cambia a H.264 por hardware antes de emitir.",
                    "Switch to hardware H.264 before going live.",
                    "Passe au H.264 matériel avant de passer en direct.",
                    "Mude para H.264 por hardware antes de entrar ao vivo.",
                    "Переключитесь на аппаратный H.264 перед выходом в эфир.",
                    "Wechsle vor dem Livegang zu Hardware-H.264.",
                    "配信を始める前にハードウェア H.264 に切り替えてください。",
                ).into()
            },
            action: (configured == EncoderKind::H264Software).then_some(Fix::UseHardwareEncoder),
        });
    }
    if gpu.thermal >= Thermal::Serious {
        let critical = gpu.thermal == Thermal::Critical;
        out.push(Finding {
            level: if critical { Level::Bad } else { Level::Warn },
            title: tr(
                "El Mac se está calentando",
                "The Mac is heating up",
                "Le Mac chauffe",
                "O Mac está esquentando",
                "Mac нагревается",
                "Der Mac wird heiß",
                "Mac が熱くなっています",
            ).into(),
            why: if critical {
                tr(
                    "Estado térmico crítico: macOS baja la frecuencia de la GPU y la CPU para enfriarse y pueden perderse frames.",
                    "Critical thermal state: macOS lowers the GPU and CPU clock speeds to cool down and frames may be dropped.",
                    "État thermique critique : macOS réduit la fréquence du GPU et du CPU pour refroidir et des images peuvent être perdues.",
                    "Estado térmico crítico: o macOS reduz a frequência da GPU e da CPU para esfriar e quadros podem ser perdidos.",
                    "Критическое тепловое состояние: macOS снижает частоты GPU и CPU для охлаждения, кадры могут теряться.",
                    "Kritischer Temperaturzustand: macOS senkt die Taktraten von GPU und CPU zum Abkühlen, Frames können verloren gehen.",
                    "熱状態が危険です。macOS が冷却のため GPU と CPU のクロックを下げており、フレームが落ちる可能性があります。",
                )
            } else {
                tr(
                    "Estado térmico alto: macOS baja la frecuencia de la GPU y la CPU para enfriarse y pueden perderse frames.",
                    "High thermal state: macOS lowers the GPU and CPU clock speeds to cool down and frames may be dropped.",
                    "État thermique élevé : macOS réduit la fréquence du GPU et du CPU pour refroidir et des images peuvent être perdues.",
                    "Estado térmico alto: o macOS reduz a frequência da GPU e da CPU para esfriar e quadros podem ser perdidos.",
                    "Высокое тепловое состояние: macOS снижает частоты GPU и CPU для охлаждения, кадры могут теряться.",
                    "Hoher Temperaturzustand: macOS senkt die Taktraten von GPU und CPU zum Abkühlen, Frames können verloren gehen.",
                    "熱状態が高めです。macOS が冷却のため GPU と CPU のクロックを下げており、フレームが落ちる可能性があります。",
                )
            }
            .into(),
            fix: tr(
                "Deja espacio para la ventilación, cierra apps pesadas o baja los fps o la resolución.",
                "Leave room for ventilation, close heavy apps or lower the fps or resolution.",
                "Laisse de la place pour la ventilation, ferme les apps lourdes ou baisse les fps ou la résolution.",
                "Deixe espaço para a ventilação, feche apps pesados ou reduza os fps ou a resolução.",
                "Оставьте место для вентиляции, закройте тяжёлые приложения или снизьте fps или разрешение.",
                "Lass Platz zur Belüftung, schließe ressourcenhungrige Apps oder senke fps oder Auflösung.",
                "通気スペースを空け、重いアプリを閉じるか、fps や解像度を下げてください。",
            )
            .into(),
            action: Some(Fix::OpenVideoSettings),
        });
    }
    if gpu.low_power_mode {
        out.push(Finding {
            level: Level::Warn,
            title: tr(
                "Modo de bajo consumo activado",
                "Low Power Mode is on",
                "Le mode économie d’énergie est activé",
                "O Modo de Pouca Energia está ativado",
                "Включён режим энергосбережения",
                "Der Stromsparmodus ist aktiv",
                "低電力モードがオンです",
            ).into(),
            why: tr(
                "macOS limita el rendimiento de la GPU y la CPU para ahorrar batería.",
                "macOS limits GPU and CPU performance to save battery.",
                "macOS limite les performances du GPU et du CPU pour économiser la batterie.",
                "O macOS limita o desempenho da GPU e da CPU para economizar bateria.",
                "macOS ограничивает производительность GPU и CPU, чтобы экономить батарею.",
                "macOS begrenzt die Leistung von GPU und CPU, um Akku zu sparen.",
                "macOS がバッテリー節約のため GPU と CPU の性能を制限しています。",
            )
            .into(),
            fix: tr(
                "Desactívalo en Ajustes del Sistema → Batería (o conecta el cargador si sólo se activa con batería).",
                "Turn it off in System Settings → Battery (or plug in the charger if it only turns on while on battery).",
                "Désactive-le dans Réglages Système → Batterie (ou branche le chargeur s’il ne s’active que sur batterie).",
                "Desative em Ajustes do Sistema → Bateria (ou conecte o carregador se ele só ativar na bateria).",
                "Отключите его в Системные настройки → Аккумулятор (или подключите зарядку, если он включается только от батареи).",
                "Schalte ihn unter Systemeinstellungen → Batterie aus (oder schließe das Ladegerät an, wenn er sich nur im Akkubetrieb einschaltet).",
                "システム設定 → バッテリー でオフにしてください（バッテリー駆動時のみオンになる場合は充電器を接続してください）。",
            )
            .into(),
            action: Some(Fix::OpenBatterySettings),
        });
    }
    if let Some(avg) = gpu.utilization_avg.filter(|u| *u >= BUSY_PERCENT) {
        let lagged = if frames_lagged > 0 {
            trf!(
                " Ya se han perdido {frames_lagged} frames por retraso de renderizado.",
                " {frames_lagged} frames have already been dropped due to rendering lag.",
                " {frames_lagged} images ont déjà été perdues à cause du retard de rendu.",
                " {frames_lagged} quadros já foram perdidos por atraso na renderização.",
                " Из-за задержки рендеринга уже потеряно кадров: {frames_lagged}.",
                " Wegen Rendering-Verzögerung wurden bereits {frames_lagged} Frames verworfen.",
                " レンダリングの遅れで既に {frames_lagged} フレームが落ちています。",
            )
        } else {
            String::new()
        };
        out.push(Finding {
            level: Level::Warn,
            title: trf!(
                "GPU casi al límite ({avg:.0} %)",
                "GPU almost maxed out ({avg:.0}%)",
                "GPU presque saturé ({avg:.0} %)",
                "GPU quase no limite ({avg:.0}%)",
                "GPU почти на пределе ({avg:.0}%)",
                "GPU fast am Limit ({avg:.0}%)",
                "GPU がほぼ限界です（{avg:.0}%）",
            ),
            why: trf!(
                "La GPU de todo el sistema está ocupada: la composición puede no llegar a tiempo a cada frame.{lagged}",
                "The system-wide GPU is busy: compositing may not make it in time for every frame.{lagged}",
                "Le GPU du système est occupé : la composition risque de ne pas suivre à chaque image.{lagged}",
                "A GPU do sistema está ocupada: a composição pode não ficar pronta a tempo para cada quadro.{lagged}",
                "GPU системы занят: композитинг может не успевать к каждому кадру.{lagged}",
                "Die GPU des Systems ist ausgelastet: Das Compositing schafft womöglich nicht jeden Frame rechtzeitig.{lagged}",
                "システムの GPU が混雑しています。すべてのフレームの合成が間に合わない可能性があります。{lagged}",
            ),
            fix: tr(
                "Cierra apps que usen la GPU (juegos, vídeo en el navegador), quita fuentes de navegador o vídeo que no se vean, o baja los fps o la resolución.",
                "Close apps that use the GPU (games, video in the browser), remove browser or video sources that are not visible, or lower the fps or resolution.",
                "Ferme les apps qui utilisent le GPU (jeux, vidéo dans le navigateur), retire les sources navigateur ou vidéo invisibles, ou baisse les fps ou la résolution.",
                "Feche apps que usam a GPU (jogos, vídeo no navegador), remova fontes de navegador ou vídeo que não estejam visíveis ou reduza os fps ou a resolução.",
                "Закройте приложения, использующие GPU (игры, видео в браузере), уберите невидимые источники браузера или видео либо снизьте fps или разрешение.",
                "Schließe Apps, die die GPU nutzen (Spiele, Video im Browser), entferne nicht sichtbare Browser- oder Videoquellen oder senke fps oder Auflösung.",
                "GPU を使うアプリ（ゲーム、ブラウザの動画）を閉じる、見えていないブラウザや動画のソースを削除する、または fps や解像度を下げてください。",
            )
            .into(),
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

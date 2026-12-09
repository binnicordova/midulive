//! Diálogos: añadir fuente, selector de pantalla/ventana/cámara, propiedades y renombrar.

use super::main_view::{Devices, MainView};
use super::{AppIcon, palette, parse_hex_color};
use crate::config::{
    BROWSER_FPS, BrowserSource, COUNTDOWN_MAX_SECS, ChatBackground, ChatFeed, ChatPlatforms, ChatPreset, Countdown,
    CountdownFont, CountdownFormat, CountdownState, CountdownWeight, Crop, Effects, Mask, Platform, SourceKind,
    TwitchAlertStyle, now_ms,
};
use crate::engine::devices::{self, DeviceInfo, DisplayInfo};
use crate::i18n::tr;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Selectable as _, Sizable as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
pub enum NewSource {
    Display,
    Window,
    Camera,
    Image,
    Video,
    Text,
    Color,
    Countdown,
    ChatFeed,
    Chat,
    Browser,
    TwitchAlerts,
}

/// Una opción del selector: título, detalle y la fuente que crearía.
#[derive(Clone)]
struct Choice {
    title: String,
    detail: String,
    name: String,
    kind: SourceKind,
}

pub fn add_source(m: &mut MainView, kind: NewSource, window: &mut Window, cx: &mut Context<MainView>) {
    match kind {
        NewSource::Text => {
            let text = SourceKind::Text {
                text: tr("Texto", "Text", "Texte", "Texto", "Текст", "Text", "テキスト").into(),
                size: 96.,
                rgb: 0xFFFFFF,
            };
            let id = m.add_source(tr("Texto", "Text", "Texte", "Texto", "Текст", "Text", "テキスト").into(), text, cx);
            edit_source(m, id, window, cx);
        }
        NewSource::Color => {
            let id = m.add_source("Color".into(), SourceKind::Color { rgb: 0x7C6CFF }, cx);
            edit_source(m, id, window, cx);
        }
        NewSource::Countdown => {
            let id = m.add_source(
                tr(
                    "Cuenta atrás",
                    "Countdown",
                    "Compte à rebours",
                    "Contagem regressiva",
                    "Обратный отсчёт",
                    "Countdown",
                    "カウントダウン",
                )
                .into(),
                SourceKind::Countdown(Countdown::default()),
                cx,
            );
            // La caja pasa de la estimación al tamaño real del texto, centrada.
            m.countdown_actual_size(id, cx);
            edit_source(m, id, window, cx);
        }
        NewSource::ChatFeed => {
            let id = m.add_source("Chat".into(), SourceKind::ChatFeed(ChatFeed::default()), cx);
            edit_source(m, id, window, cx);
        }
        NewSource::TwitchAlerts => {
            let kind = SourceKind::TwitchAlerts(TwitchAlertStyle::default());
            let id = m.add_source(
                tr(
                    "Alertas de Twitch",
                    "Twitch alerts",
                    "Alertes Twitch",
                    "Alertas da Twitch",
                    "Оповещения Twitch",
                    "Twitch-Alerts",
                    "Twitch アラート",
                )
                .into(),
                kind,
                cx,
            );
            edit_source(m, id, window, cx);
        }
        // Se ve al elegir un mensaje en el panel de chat.
        NewSource::Chat => {
            m.add_source(
                tr(
                    "Chat individual",
                    "Chat message",
                    "Message du chat",
                    "Mensagem do chat",
                    "Сообщение чата",
                    "Chat-Nachricht",
                    "チャットメッセージ",
                )
                .into(),
                SourceKind::Chat(Default::default()),
                cx,
            );
        }
        NewSource::Browser => {
            // La página, del tamaño del lienzo que se edita.
            let (width, height) = m.canvas();
            let browser = BrowserSource { width, height, ..BrowserSource::default() };
            let id = m.add_source(
                tr("Navegador", "Browser", "Navigateur", "Navegador", "Браузер", "Browser", "ブラウザ").into(),
                SourceKind::Browser(browser),
                cx,
            );
            edit_source(m, id, window, cx);
        }
        NewSource::Image => {
            let paths = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some(
                    tr(
                        "Añadir imagen",
                        "Add image",
                        "Ajouter une image",
                        "Adicionar imagem",
                        "Добавить изображение",
                        "Bild hinzufügen",
                        "画像を追加",
                    )
                    .into(),
                ),
            });
            cx.spawn(async move |this, cx| {
                let Ok(Ok(Some(paths))) = paths.await else { return };
                let Some(path) = paths.into_iter().next() else { return };
                let name = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or(tr("Imagen", "Image", "Image", "Imagem", "Изображение", "Bild", "画像").into());
                let kind = SourceKind::Image { path: path.to_string_lossy().to_string() };
                this.update(cx, |m, cx| {
                    m.add_source(name, kind, cx);
                })
                .ok();
            })
            .detach();
        }
        NewSource::Video => {
            let paths = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some(
                    tr(
                        "Añadir vídeo",
                        "Add video",
                        "Ajouter une vidéo",
                        "Adicionar vídeo",
                        "Добавить видео",
                        "Video hinzufügen",
                        "動画を追加",
                    )
                    .into(),
                ),
            });
            cx.spawn_in(window, async move |this, cx| {
                let Ok(Ok(Some(paths))) = paths.await else { return };
                let Some(path) = paths.into_iter().next() else { return };
                this.update_in(cx, |m, window, cx| {
                    if !is_supported_video(&path) {
                        window.push_notification(
                            Notification::warning(tr(
                                "macOS sólo reproduce MP4, MOV y M4V. Convierte el archivo a uno de esos formatos.",
                                "macOS only plays MP4, MOV and M4V. Convert the file to one of those formats.",
                                "macOS ne lit que les fichiers MP4, MOV et M4V. Convertis le fichier dans l’un de ces formats.",
                                "O macOS só reproduz MP4, MOV e M4V. Converta o arquivo para um desses formatos.",
                                "macOS воспроизводит только MP4, MOV и M4V. Преобразуйте файл в один из этих форматов.",
                                "macOS spielt nur MP4, MOV und M4V ab. Wandle die Datei in eines dieser Formate um.",
                                "macOS で再生できるのは MP4・MOV・M4V だけです。いずれかの形式に変換してください。",
                            ))
                            .title(tr(
                                "Formato de vídeo no compatible",
                                "Unsupported video format",
                                "Format vidéo non pris en charge",
                                "Formato de vídeo não suportado",
                                "Неподдерживаемый формат видео",
                                "Nicht unterstütztes Videoformat",
                                "対応していない動画形式です",
                            )),
                            cx,
                        );
                        return;
                    }
                    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or(tr(
                        "Vídeo",
                        "Video",
                        "Vidéo",
                        "Vídeo",
                        "Видео",
                        "Video",
                        "動画",
                    ).into());
                    let kind = SourceKind::Video { path: path.to_string_lossy().to_string(), looping: true, muted: false };
                    m.add_source(name, kind, cx);
                })
                .ok();
            })
            .detach();
        }
        NewSource::Display | NewSource::Window | NewSource::Camera => {
            if kind != NewSource::Camera && !devices::screen_permission() {
                devices::request_screen_permission();
                window.push_notification(
                    Notification::warning(tr(
                        "Activa Midulive en Ajustes del Sistema → Privacidad y seguridad → Grabación de pantalla y audio del sistema, y vuelve a abrir la app.",
                        "Turn on Midulive in System Settings → Privacy & Security → Screen & System Audio Recording, then reopen the app.",
                        "Active Midulive dans Réglages Système → Confidentialité et sécurité → Enregistrement de l’écran et de l’audio du système, puis rouvre l’app.",
                        "Ative o Midulive em Ajustes do Sistema → Privacidade e Segurança → Gravação de Tela e Áudio do Sistema e depois abra o app de novo.",
                        "Включите Midulive в Системные настройки → Конфиденциальность и безопасность → Запись экрана и системного звука, затем снова откройте приложение.",
                        "Aktiviere Midulive unter Systemeinstellungen → Datenschutz & Sicherheit → Bildschirm- & Systemaudioaufnahme und öffne die App dann erneut.",
                        "システム設定 → プライバシーとセキュリティ → 画面収録とシステムオーディオ録音 で Midulive をオンにしてから、アプリを開き直してください。",
                    ))
                    .title(tr(
                        "Falta el permiso de grabación de pantalla",
                        "Screen recording permission missing",
                        "Autorisation d’enregistrement de l’écran manquante",
                        "Falta a permissão de gravação de tela",
                        "Нет разрешения на запись экрана",
                        "Berechtigung für Bildschirmaufnahme fehlt",
                        "画面収録の許可がありません",
                    ))
                    .autohide(false),
                    cx,
                );
                return;
            }
            if m.enumerating_devices {
                return;
            }
            m.enumerating_devices = true;
            // La enumeración puede tardar: se hace fuera del hilo de UI.
            let load = cx.background_spawn(async move { Devices::load(kind) });
            cx.spawn_in(window, async move |this, cx| {
                let found = load.await;
                this.update_in(cx, |m, window, cx| {
                    m.enumerating_devices = false;
                    pick_device(m, kind, found, window, cx);
                })
                .ok();
            })
            .detach();
        }
    }
}

/// Contenedores que AVFoundation sabe abrir.
fn is_supported_video(path: &std::path::Path) -> bool {
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    matches!(ext.as_str(), "mp4" | "m4v" | "mov" | "qt" | "3gp" | "3g2")
}

/// Una pantalla tal y como se ofrece para elegirla.
#[derive(Clone, Debug, PartialEq)]
struct ScreenOption {
    id: u32,
    uuid: Option<String>,
    title: String,
    detail: String,
}

impl ScreenOption {
    /// Es la pantalla de una fuente: por su UUID si lo tiene (el id cambia al
    /// apagarse y volver) y, si no, por su id.
    fn is(&self, display_id: u32, uuid: Option<&str>) -> bool {
        match (uuid, &self.uuid) {
            (Some(wanted), Some(mine)) => wanted.eq_ignore_ascii_case(mine),
            _ => self.id == display_id,
        }
    }
}

/// Pantallas con el nombre que les da macOS. Llamar en el hilo de UI.
fn screen_options(displays: &[DisplayInfo]) -> Vec<ScreenOption> {
    label_screens(displays, &devices::display_names(), devices::main_display_id())
}

/// Sin nombre conocido se numeran; dos monitores del mismo modelo se distinguen por número.
fn label_screens(displays: &[DisplayInfo], names: &HashMap<u32, String>, main: u32) -> Vec<ScreenOption> {
    let titles: Vec<String> = displays
        .iter()
        .enumerate()
        .map(|(ix, d)| {
            names.get(&d.id).cloned().unwrap_or_else(|| {
                trf!("Pantalla {}", "Screen {}", "Écran {}", "Tela {}", "Экран {}", "Bildschirm {}", "画面 {}", ix + 1,)
            })
        })
        .collect();
    displays
        .iter()
        .enumerate()
        .map(|(ix, d)| {
            let title = &titles[ix];
            let title = if titles.iter().filter(|t| *t == title).count() > 1 {
                let n = titles[..ix].iter().filter(|t| *t == title).count() + 1;
                format!("{title} ({n})")
            } else {
                title.clone()
            };
            let (w, h) = (d.width, d.height);
            let detail = if d.id == main {
                trf!(
                    "{w}×{h} puntos · principal",
                    "{w}×{h} points · main",
                    "{w}×{h} points · principal",
                    "{w}×{h} pontos · principal",
                    "{w}×{h} точек · основной",
                    "{w}×{h} Punkte · Hauptbildschirm",
                    "{w}×{h} ポイント · メイン",
                )
            } else {
                trf!(
                    "{w}×{h} puntos",
                    "{w}×{h} points",
                    "{w}×{h} points",
                    "{w}×{h} pontos",
                    "{w}×{h} точек",
                    "{w}×{h} Punkte",
                    "{w}×{h} ポイント",
                )
            };
            let uuid = (!d.uuid.is_empty()).then(|| d.uuid.clone());
            ScreenOption { id: d.id, uuid, title, detail }
        })
        .collect()
}

fn pick_device(m: &mut MainView, kind: NewSource, found: Devices, window: &mut Window, cx: &mut Context<MainView>) {
    let (title, empty, choices): (&'static str, &'static str, Vec<Choice>) = match kind {
        NewSource::Display => (
            tr(
                "Captura de pantalla",
                "Screen capture",
                "Capture d’écran",
                "Captura de tela",
                "Захват экрана",
                "Bildschirmaufnahme",
                "画面キャプチャ",
            ),
            tr(
                "No se encontró ninguna pantalla activa.",
                "No active screen found.",
                "Aucun écran actif trouvé.",
                "Nenhuma tela ativa encontrada.",
                "Активный экран не найден.",
                "Kein aktiver Bildschirm gefunden.",
                "有効な画面が見つかりません。",
            ),
            screen_options(&found.shareable.displays)
                .into_iter()
                .map(|d| Choice {
                    name: d.title.clone(),
                    title: d.title,
                    detail: d.detail,
                    kind: SourceKind::Display { display_id: d.id, show_cursor: true, uuid: d.uuid },
                })
                .collect(),
        ),
        NewSource::Window => (
            tr(
                "Captura de ventana",
                "Window capture",
                "Capture de fenêtre",
                "Captura de janela",
                "Захват окна",
                "Fensteraufnahme",
                "ウインドウキャプチャ",
            ),
            tr(
                "No hay ventanas disponibles para capturar.",
                "No windows available to capture.",
                "Aucune fenêtre disponible à capturer.",
                "Nenhuma janela disponível para capturar.",
                "Нет окон для захвата.",
                "Keine Fenster zum Aufnehmen verfügbar.",
                "キャプチャできるウインドウがありません。",
            ),
            found
                .shareable
                .windows
                .iter()
                .map(|w| Choice {
                    title: w.title.clone(),
                    detail: format!("{} · {}×{}", w.app, w.width, w.height),
                    name: format!("{} — {}", w.app, w.title),
                    kind: SourceKind::Window { window_id: w.id, title: w.title.clone() },
                })
                .collect(),
        ),
        _ => (
            tr("Cámara", "Camera", "Caméra", "Câmera", "Камера", "Kamera", "カメラ"),
            tr(
                "No se encontró ninguna cámara.",
                "No camera found.",
                "Aucune caméra trouvée.",
                "Nenhuma câmera encontrada.",
                "Камера не найдена.",
                "Keine Kamera gefunden.",
                "カメラが見つかりません。",
            ),
            found
                .cameras
                .iter()
                .map(|c| Choice {
                    title: c.name.clone(),
                    detail: tr(
                        "Dispositivo de vídeo",
                        "Video device",
                        "Appareil vidéo",
                        "Dispositivo de vídeo",
                        "Видеоустройство",
                        "Videogerät",
                        "ビデオデバイス",
                    )
                    .into(),
                    name: c.name.clone(),
                    kind: SourceKind::Camera { device_id: c.id.clone() },
                })
                .collect(),
        ),
    };
    // Con una sola opción no hace falta preguntar.
    if kind == NewSource::Display && choices.len() == 1 {
        let Some(choice) = choices.into_iter().next() else { return };
        let id = m.add_source(choice.name, choice.kind, cx);
        m.fit_to_canvas(id, cx);
        return;
    }
    let main = cx.entity().downgrade();
    window.open_dialog(cx, move |dialog, _, cx| {
        let theme = cx.theme();
        let rows = choices.iter().enumerate().map(|(ix, choice)| {
            let (main, choice2) = (main.clone(), choice.clone());
            v_flex()
                .id(("choice", ix))
                .px_3()
                .py_2()
                .rounded(theme.radius)
                .cursor_pointer()
                .hover(|s| s.bg(palette::row_hover()))
                .on_click(move |_, window, cx| {
                    let choice = choice2.clone();
                    main.update(cx, |m, cx| {
                        let fit = !matches!(choice.kind, SourceKind::Camera { .. });
                        let id = m.add_source(choice.name, choice.kind, cx);
                        if fit {
                            m.fit_to_canvas(id, cx);
                        }
                    })
                    .ok();
                    window.close_dialog(cx);
                })
                .child(div().text_sm().truncate().child(choice.title.clone()))
                .child(div().text_xs().truncate().text_color(theme.muted_foreground).child(choice.detail.clone()))
        });
        dialog.title(title).w(px(520.)).child(
            v_flex()
                .max_h(px(420.))
                .gap_0p5()
                .overflow_y_scrollbar()
                .when(choices.is_empty(), |el| {
                    el.child(div().p_3().text_sm().text_color(theme.muted_foreground).child(empty))
                })
                .children(rows),
        )
    });
}

pub fn rename_scene(m: &mut MainView, window: &mut Window, cx: &mut Context<MainView>) {
    let scene_id = m.config.active_scene().id;
    let current = m.config.active_scene().name.clone();
    let input = cx.new(|cx| {
        InputState::new(window, cx).default_value(current).placeholder(tr(
            "Nombre de la escena",
            "Scene name",
            "Nom de la scène",
            "Nome da cena",
            "Название сцены",
            "Szenenname",
            "シーン名",
        ))
    });
    let main = cx.entity().downgrade();
    input.update(cx, |state, cx| state.focus(window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        let (input2, main) = (input.clone(), main.clone());
        dialog
            .title(tr(
                "Renombrar escena",
                "Rename scene",
                "Renommer la scène",
                "Renomear cena",
                "Переименовать сцену",
                "Szene umbenennen",
                "シーン名を変更",
            ))
            .w(px(420.))
            .child(Input::new(&input))
            .footer(
                DialogFooter::new()
                    .child(DialogClose::new().trigger(|b: Button| {
                        b.label(tr("Cancelar", "Cancel", "Annuler", "Cancelar", "Отмена", "Abbrechen", "キャンセル"))
                    }))
                    .child(DialogAction::new().child(Button::new("rename-ok").primary().label(tr(
                        "Renombrar",
                        "Rename",
                        "Renommer",
                        "Renomear",
                        "Переименовать",
                        "Umbenennen",
                        "名前を変更",
                    )))),
            )
            .on_ok(move |_, _, cx| {
                let name = input2.read(cx).value().to_string();
                main.update(cx, |m, cx| m.rename_scene_by_id(scene_id, name, cx)).ok();
                true
            })
    });
}

// ---------- Propiedades de una fuente ----------

struct SourceEditor {
    main: WeakEntity<MainView>,
    source_id: u64,
    name: Entity<InputState>,
    text: Option<Entity<InputState>>,
    font_size: Option<Entity<InputState>>,
    color: Option<Entity<InputState>>,
    path: Option<Entity<InputState>>,
    rect: [Entity<InputState>; 4],
    /// Izquierda, arriba, derecha, abajo (píxeles de la imagen original).
    crop: Option<[Entity<InputState>; 4]>,
    opacity: Entity<SliderState>,
    countdown: Option<CountdownFields>,
    browser: Option<BrowserFields>,
    effects: Option<EffectsFields>,
    /// Pantallas entre las que elegir (fuente de pantalla); `None` mientras se buscan.
    screens: Option<Vec<ScreenOption>>,
    _screens_task: Option<Task<()>>,
    cameras: Option<Rc<[DeviceInfo]>>,
    cameras_task: Option<Task<()>>,
    chat: Option<ChatFields>,
    alerts: Option<AlertFields>,
    /// Repinta el editor mientras está abierto para que el tiempo restante avance.
    _ticker: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

/// Campos de la fuente de navegador. Se aplican al pulsar Intro o salir del
/// campo: cada cambio recarga la página.
struct BrowserFields {
    url: Entity<InputState>,
    size: [Entity<InputState>; 2],
    css: Entity<InputState>,
}

/// Campos numéricos y de color de los efectos (el resto son interruptores).
struct EffectsFields {
    radius: Entity<InputState>,
    border_width: Entity<InputState>,
    border_color: Entity<InputState>,
}

/// Campos de la fuente «Chat» (el resto son menús e interruptores).
struct ChatFields {
    size: Entity<InputState>,
    rgb: Entity<InputState>,
    name_rgb: Entity<InputState>,
    gap: Entity<InputState>,
    bg_rgb: Entity<InputState>,
    bg_radius: Entity<InputState>,
    bg_opacity: Entity<SliderState>,
}

impl ChatFields {
    /// Vuelca los campos válidos; los inválidos no tocan el valor actual.
    fn apply_to(&self, feed: &mut ChatFeed, cx: &App) {
        let number = |state: &Entity<InputState>, value: &mut f32, range: std::ops::RangeInclusive<f32>| {
            let text = state.read(cx).value().trim().replace(',', ".");
            if let Some(v) = text.parse().ok().filter(|v| range.contains(v)) {
                *value = v;
            }
        };
        number(&self.size, &mut feed.size, 8.0..=400.0);
        number(&self.gap, &mut feed.gap, 0.0..=500.0);
        number(&self.bg_radius, &mut feed.bg_radius, 0.0..=1000.0);
        let color = |state: &Entity<InputState>, value: &mut u32| {
            if let Some(v) = parse_hex_color(&state.read(cx).value()) {
                *value = v;
            }
        };
        color(&self.rgb, &mut feed.rgb);
        color(&self.bg_rgb, &mut feed.bg_rgb);
        if let Some(rgb) = &mut feed.name_rgb {
            color(&self.name_rgb, rgb);
        }
        feed.bg_opacity = self.bg_opacity.read(cx).value().start().clamp(0., 1.);
    }
}

/// Campos de la fuente «Alertas de Twitch» (el resto son menús e interruptores).
struct AlertFields {
    size: Entity<InputState>,
    rgb: Entity<InputState>,
    bg_rgb: Entity<InputState>,
    bg_opacity: Entity<SliderState>,
    duration: Entity<InputState>,
}

impl AlertFields {
    /// Vuelca los campos válidos; los inválidos no tocan el valor actual.
    fn apply_to(&self, style: &mut TwitchAlertStyle, cx: &App) {
        let read = |state: &Entity<InputState>| state.read(cx).value().trim().replace(',', ".");
        if let Some(v) = read(&self.size).parse::<f32>().ok().filter(|v| (8.0..=400.0).contains(v)) {
            style.size = v;
        }
        if let Some(v) = read(&self.duration).parse::<u32>().ok().filter(|v| TwitchAlertStyle::DURATION_SECS.contains(v)) {
            style.duration_secs = v;
        }
        if let Some(v) = parse_hex_color(&read(&self.rgb)) {
            style.rgb = v;
        }
        if let Some(v) = parse_hex_color(&read(&self.bg_rgb)) {
            style.bg_rgb = v;
        }
        style.bg_opacity = self.bg_opacity.read(cx).value().start().clamp(0., 1.);
    }
}

/// Campos propios de la cuenta atrás (tamaño y color de letra usan los comunes).
struct CountdownFields {
    /// Horas, minutos y segundos.
    duration: [Entity<InputState>; 3],
    prefix: Entity<InputState>,
    end_text: Entity<InputState>,
    bg_color: Entity<InputState>,
    bg_radius: Entity<InputState>,
    bg_padding: Entity<InputState>,
    bg_opacity: Entity<SliderState>,
}

/// Valores leídos de los campos; los inválidos (`None`) no tocan el valor actual.
struct CountdownInput {
    duration: Option<u64>,
    size: Option<f32>,
    rgb: Option<u32>,
    prefix: String,
    end_text: String,
    bg_rgb: Option<u32>,
    bg_radius: Option<f32>,
    bg_padding: Option<f32>,
    bg_opacity: f32,
}

impl CountdownInput {
    fn apply_to(self, c: &mut Countdown) {
        if let Some(secs) = self.duration {
            c.duration_secs = secs;
        }
        let style = &mut c.style;
        if let Some(v) = self.size.filter(|v| (4.0..=2000.0).contains(v)) {
            style.size = v;
        }
        if let Some(v) = self.rgb {
            style.rgb = v;
        }
        style.prefix = self.prefix;
        style.end_text = self.end_text;
        if let Some(v) = self.bg_rgb {
            style.bg_rgb = v;
        }
        if let Some(v) = self.bg_radius.filter(|v| (0.0..=1000.0).contains(v)) {
            style.bg_radius = v;
        }
        if let Some(v) = self.bg_padding.filter(|v| (0.0..=1000.0).contains(v)) {
            style.bg_padding = v;
        }
        style.bg_opacity = self.bg_opacity.clamp(0., 1.);
    }
}

/// Horas, minutos y segundos (vacío = 0). `None` si algo no es un número o la
/// duración queda fuera de 1 s … 99:59:59.
fn parse_duration(fields: [String; 3]) -> Option<u64> {
    let mut total = 0u64;
    for (text, unit) in fields.iter().zip([3600u64, 60, 1]) {
        let text = text.trim();
        let value: u64 = if text.is_empty() { 0 } else { text.parse().ok()? };
        total = total.checked_add(value.checked_mul(unit)?)?;
    }
    (1..=COUNTDOWN_MAX_SECS).contains(&total).then_some(total)
}

impl SourceEditor {
    fn new(m: &MainView, id: u64, source: crate::config::Source, main: WeakEntity<MainView>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut subs = Vec::new();
        // Va cacheado (ver `measured`): se rehace al cambiar la app y una vez por
        // segundo, por el tamaño nativo de la fuente que informa el motor.
        if let Some(main) = main.upgrade() {
            subs.push(cx.observe(&main, |_, _, cx| cx.notify()));
        }
        subs.push(cx.observe(&m.ticker, |_, _, cx| cx.notify()));
        let mut bg_opacity = match &source.kind {
            SourceKind::Countdown(c) => Some(c.style.bg_opacity),
            SourceKind::ChatFeed(feed) => Some(feed.bg_opacity),
            SourceKind::TwitchAlerts(style) => Some(style.bg_opacity),
            _ => None,
        }
        .map(|value| {
            let slider = cx.new(|_| SliderState::new().min(0.).max(1.).step(0.01).default_value(value));
            subs.push(cx.subscribe_in(&slider, window, |this: &mut Self, _, _: &SliderEvent, window, cx| {
                this.apply(window, cx)
            }));
            slider
        });
        let mut field = |value: String, placeholder: &'static str, cx: &mut Context<Self>| {
            let state = cx.new(|cx| InputState::new(window, cx).default_value(value).placeholder(placeholder));
            subs.push(cx.subscribe_in(&state, window, |this: &mut Self, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.apply(window, cx);
                }
            }));
            state
        };
        let name = field(source.name.clone(), tr("Nombre", "Name", "Nom", "Nome", "Название", "Name", "名前"), cx);
        let (mut text, mut font_size, mut color, mut path) = (None, None, None, None);
        let (mut countdown, mut chat, mut alerts) = (None, None, None);
        let effects = source.kind.supports_effects().then(|| {
            let fx = &source.effects;
            EffectsFields {
                radius: field(format!("{:.0}", fx.radius), "32", cx),
                border_width: field(format!("{:.0}", fx.border_width), "0", cx),
                border_color: field(format!("#{:06X}", fx.border_rgb), "#RRGGBB", cx),
            }
        });
        match &source.kind {
            SourceKind::Text { text: t, size, rgb } => {
                text = Some(field(t.clone(), tr("Texto", "Text", "Texte", "Texto", "Текст", "Text", "テキスト"), cx));
                font_size = Some(field(
                    format!("{size:.0}"),
                    tr("Tamaño", "Size", "Taille", "Tamanho", "Размер", "Größe", "サイズ"),
                    cx,
                ));
                color = Some(field(format!("#{rgb:06X}"), "#RRGGBB", cx));
            }
            SourceKind::Color { rgb } => color = Some(field(format!("#{rgb:06X}"), "#RRGGBB", cx)),
            SourceKind::Image { path: p } | SourceKind::Video { path: p, .. } => {
                path = Some(field(
                    p.clone(),
                    tr(
                        "Ruta del archivo",
                        "File path",
                        "Chemin du fichier",
                        "Caminho do arquivo",
                        "Путь к файлу",
                        "Dateipfad",
                        "ファイルパス",
                    ),
                    cx,
                ))
            }
            SourceKind::Countdown(c) => {
                let style = &c.style;
                font_size = Some(field(
                    format!("{:.0}", style.size),
                    tr("Tamaño", "Size", "Taille", "Tamanho", "Размер", "Größe", "サイズ"),
                    cx,
                ));
                color = Some(field(format!("#{:06X}", style.rgb), "#RRGGBB", cx));
                let d = c.duration_secs;
                countdown = bg_opacity.take().map(|bg_opacity| CountdownFields {
                    duration: [
                        field((d / 3600).to_string(), "0", cx),
                        field(((d / 60) % 60).to_string(), "0", cx),
                        field((d % 60).to_string(), "0", cx),
                    ],
                    prefix: field(
                        style.prefix.clone(),
                        tr(
                            "Empezamos en",
                            "Starting in",
                            "On commence dans",
                            "Começamos em",
                            "Начало через",
                            "Beginnt in",
                            "開始まで",
                        ),
                        cx,
                    ),
                    end_text: field(
                        style.end_text.clone(),
                        tr(
                            "¡Empezamos! (vacío = se queda a cero)",
                            "Starting now! (empty = stays at zero)",
                            "C’est parti ! (vide = reste à zéro)",
                            "Começamos! (vazio = fica em zero)",
                            "Начинаем! (пусто = остаётся на нуле)",
                            "Es geht los! (leer = bleibt auf null)",
                            "まもなく開始！（空欄 = 0 のまま）",
                        ),
                        cx,
                    ),
                    bg_color: field(format!("#{:06X}", style.bg_rgb), "#RRGGBB", cx),
                    bg_radius: field(format!("{:.0}", style.bg_radius), "0", cx),
                    bg_padding: field(format!("{:.0}", style.bg_padding), "0", cx),
                    bg_opacity,
                });
            }
            SourceKind::ChatFeed(feed) => {
                chat = bg_opacity.take().map(|bg_opacity| ChatFields {
                    size: field(format!("{:.0}", feed.size), "28", cx),
                    rgb: field(format!("#{:06X}", feed.rgb), "#RRGGBB", cx),
                    name_rgb: field(format!("#{:06X}", feed.name_rgb.unwrap_or(feed.rgb)), "#RRGGBB", cx),
                    gap: field(format!("{:.0}", feed.gap), "0", cx),
                    bg_rgb: field(format!("#{:06X}", feed.bg_rgb), "#RRGGBB", cx),
                    bg_radius: field(format!("{:.0}", feed.bg_radius), "0", cx),
                    bg_opacity,
                });
            }
            SourceKind::TwitchAlerts(style) => {
                alerts = bg_opacity.take().map(|bg_opacity| AlertFields {
                    size: field(format!("{:.0}", style.size), "40", cx),
                    rgb: field(format!("#{:06X}", style.rgb), "#RRGGBB", cx),
                    bg_rgb: field(format!("#{:06X}", style.bg_rgb), "#RRGGBB", cx),
                    bg_opacity,
                    duration: field(style.duration_secs.to_string(), "8", cx),
                });
            }
            _ => {}
        }
        let rect = [
            field(format!("{:.0}", source.x), "X", cx),
            field(format!("{:.0}", source.y), "Y", cx),
            field(format!("{:.0}", source.w), tr("Ancho", "Width", "Largeur", "Largura", "Ширина", "Breite", "幅"), cx),
            field(format!("{:.0}", source.h), tr("Alto", "Height", "Hauteur", "Altura", "Высота", "Höhe", "高さ"), cx),
        ];
        let c = source.crop;
        let crop = source.kind.supports_crop().then(|| {
            [
                field(
                    format!("{:.0}", c.left),
                    tr("Izquierda", "Left", "Gauche", "Esquerda", "Слева", "Links", "左"),
                    cx,
                ),
                field(format!("{:.0}", c.top), tr("Arriba", "Top", "Haut", "Topo", "Сверху", "Oben", "上"), cx),
                field(
                    format!("{:.0}", c.right),
                    tr("Derecha", "Right", "Droite", "Direita", "Справа", "Rechts", "右"),
                    cx,
                ),
                field(format!("{:.0}", c.bottom), tr("Abajo", "Bottom", "Bas", "Base", "Снизу", "Unten", "下"), cx),
            ]
        });
        let browser = match &source.kind {
            SourceKind::Browser(b) => {
                let mut page_field = |value: String, placeholder: &'static str, cx: &mut Context<Self>| {
                    let state = cx.new(|cx| InputState::new(window, cx).default_value(value).placeholder(placeholder));
                    subs.push(cx.subscribe_in(&state, window, |this: &mut Self, _, ev: &InputEvent, window, cx| {
                        if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                            this.apply_browser(window, cx);
                        }
                    }));
                    state
                };
                Some(BrowserFields {
                    url: page_field(
                        b.url.clone(),
                        tr(
                            "https://… o /ruta/al/overlay.html",
                            "https://… or /path/to/overlay.html",
                            "https://… ou /chemin/vers/overlay.html",
                            "https://… ou /caminho/para/overlay.html",
                            "https://… или /путь/к/overlay.html",
                            "https://… oder /pfad/zu/overlay.html",
                            "https://… または /path/to/overlay.html",
                        ),
                        cx,
                    ),
                    size: [page_field(b.width.to_string(), "1920", cx), page_field(b.height.to_string(), "1080", cx)],
                    css: page_field(
                        b.css.clone(),
                        tr(
                            "CSS personalizado",
                            "Custom CSS",
                            "CSS personnalisé",
                            "CSS personalizado",
                            "Свой CSS",
                            "Eigenes CSS",
                            "カスタム CSS",
                        ),
                        cx,
                    ),
                })
            }
            _ => None,
        };
        let opacity = cx.new(|_| SliderState::new().min(0.).max(1.).step(0.01).default_value(source.opacity));
        subs.push(cx.subscribe_in(&opacity, window, |this: &mut Self, _, _: &SliderEvent, window, cx| {
            this.apply(window, cx)
        }));
        let ticker = countdown.is_some().then(|| {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_millis(250)).await;
                    let alive = this.update(cx, |this, cx| {
                        let running = this
                            .main
                            .upgrade()
                            .and_then(|m| m.read(cx).source(this.source_id))
                            .is_some_and(|s| matches!(&s.kind, SourceKind::Countdown(c) if c.is_running(now_ms())));
                        if running {
                            cx.notify();
                        }
                    });
                    if alive.is_err() {
                        break;
                    }
                }
            })
        });
        // La enumeración puede tardar: se hace fuera del hilo de UI.
        let screens_task = matches!(source.kind, SourceKind::Display { .. }).then(|| {
            let load = cx.background_spawn(async { devices::list_shareable().displays });
            cx.spawn(async move |this, cx| {
                let displays = load.await;
                this.update(cx, |this, cx| {
                    this.screens = Some(screen_options(&displays));
                    cx.notify();
                })
                .ok();
            })
        });
        Self {
            main,
            source_id: id,
            name,
            text,
            font_size,
            color,
            path,
            rect,
            crop,
            opacity,
            countdown,
            browser,
            effects,
            screens: None,
            _screens_task: screens_task,
            cameras: None,
            cameras_task: matches!(source.kind, SourceKind::Camera { .. }).then(|| Self::load_cameras(cx)),
            chat,
            alerts,
            _ticker: ticker,
            _subs: subs,
        }
    }

    /// Vuelca los campos válidos a la fuente; los inválidos se ignoran sin tocar el valor actual.
    fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let read = |state: &Entity<InputState>, cx: &App| state.read(cx).value().to_string();
        let number = |state: &Entity<InputState>, cx: &App| {
            read(state, cx).trim().replace(',', ".").parse::<f32>().ok().filter(|v| v.is_finite())
        };
        let name = read(&self.name, cx);
        let text = self.text.as_ref().map(|s| read(s, cx));
        let font_size = self.font_size.as_ref().and_then(|s| number(s, cx));
        let color = self.color.as_ref().and_then(|s| parse_hex_color(&read(s, cx)));
        let path = self.path.as_ref().map(|s| read(s, cx));
        let rect: Vec<Option<f32>> = self.rect.iter().map(|s| number(s, cx)).collect();
        let crop: Option<Vec<Option<f32>>> = self.crop.as_ref().map(|fields| {
            fields.iter().map(|s| number(s, cx).filter(|v| (0.0..=32768.0).contains(v))).collect()
        });
        let opacity = self.opacity.read(cx).value().start();
        let effect_fields = self.effects.as_ref().map(|f| {
            (number(&f.radius, cx), number(&f.border_width, cx), parse_hex_color(&read(&f.border_color, cx)))
        });
        let countdown = self.countdown.as_ref().map(|f| CountdownInput {
            duration: parse_duration(f.duration.each_ref().map(|s| read(s, cx))),
            size: font_size,
            rgb: color,
            prefix: read(&f.prefix, cx),
            end_text: read(&f.end_text, cx),
            bg_rgb: parse_hex_color(&read(&f.bg_color, cx)),
            bg_radius: number(&f.bg_radius, cx),
            bg_padding: number(&f.bg_padding, cx),
            bg_opacity: f.bg_opacity.read(cx).value().start(),
        });
        let id = self.source_id;
        let chat = self.chat.as_ref();
        let alerts = self.alerts.as_ref();
        let recropped = self
            .main
            .update(cx, |m, cx| {
                // Posición y recorte del lienzo que se edita.
                let Some(current) = m.edit_source(id, |source| {
                    if !name.trim().is_empty() {
                        source.name = name.trim().to_string();
                    }
                    match &mut source.kind {
                        SourceKind::Text { text: t, size, rgb } => {
                            if let Some(text) = text {
                                *t = text;
                            }
                            if let Some(v) = font_size.filter(|v| (4.0..=2000.0).contains(v)) {
                                *size = v;
                            }
                            if let Some(c) = color {
                                *rgb = c;
                            }
                        }
                        SourceKind::Color { rgb } => {
                            if let Some(c) = color {
                                *rgb = c;
                            }
                        }
                        SourceKind::Image { path: p } | SourceKind::Video { path: p, .. } => {
                            if let Some(path) = path {
                                *p = path;
                            }
                        }
                        SourceKind::ChatFeed(feed) => {
                            if let Some(fields) = chat {
                                fields.apply_to(feed, cx);
                            }
                        }
                        SourceKind::TwitchAlerts(style) => {
                            if let Some(fields) = alerts {
                                fields.apply_to(style, cx);
                            }
                        }
                        _ => {}
                    }
                    if let Some(v) = rect[0].filter(|v| (-32768.0..=32768.0).contains(v)) {
                        source.x = v;
                    }
                    if let Some(v) = rect[1].filter(|v| (-32768.0..=32768.0).contains(v)) {
                        source.y = v;
                    }
                    if let Some(v) = rect[2].filter(|v| (1.0..=32768.0).contains(v)) {
                        source.w = v;
                    }
                    if let Some(v) = rect[3].filter(|v| (1.0..=32768.0).contains(v)) {
                        source.h = v;
                    }
                    source.opacity = opacity.clamp(0., 1.);
                    if let Some((radius, border, border_rgb)) = effect_fields {
                        let fx = &mut source.effects;
                        if let Some(v) = radius.filter(|v| (0.0..=2000.0).contains(v)) {
                            fx.radius = v;
                        }
                        if let Some(v) = border.filter(|v| (0.0..=500.0).contains(v)) {
                            fx.border_width = v;
                        }
                        if let Some(c) = border_rgb {
                            fx.border_rgb = c;
                        }
                    }
                    source.crop
                }) else {
                    return false;
                };
                // Los campos vacíos o inválidos conservan el valor actual.
                let crop = crop.map(|v| Crop {
                    left: v[0].unwrap_or(current.left),
                    top: v[1].unwrap_or(current.top),
                    right: v[2].unwrap_or(current.right),
                    bottom: v[3].unwrap_or(current.bottom),
                });
                // Cambiar el texto de una cuenta atrás puede redimensionar su caja.
                let (countdown_changed, resized) = match countdown {
                    Some(input) => m.edit_countdown_silent(id, |c| input.apply_to(c)),
                    None => (false, false),
                };
                let recropped = match crop.filter(|c| *c != current) {
                    Some(crop) => {
                        m.set_crop(id, crop, cx);
                        true
                    }
                    None => false,
                };
                if !recropped {
                    let _ = countdown_changed;
                    m.scene_changed(cx);
                }
                recropped || resized
            })
            .unwrap_or(false);
        // Recortar (o reajustar una cuenta atrás) mueve y redimensiona la caja:
        // los campos de geometría deben reflejarlo.
        if recropped {
            self.reload_rect(window, cx);
        }
        cx.notify();
    }

    /// Vuelca URL, tamaño y CSS a la fuente de navegador (recarga la página).
    fn apply_browser(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(fields) = &self.browser else { return };
        let read = |state: &Entity<InputState>, cx: &App| state.read(cx).value().trim().to_string();
        let size = |state: &Entity<InputState>, cx: &App| read(state, cx).parse::<u32>().ok().filter(|v| (16..=4096).contains(v));
        let (url, width, height, css) =
            (read(&fields.url, cx), size(&fields.size[0], cx), size(&fields.size[1], cx), read(&fields.css, cx));
        let id = self.source_id;
        self.main
            .update(cx, |m, cx| {
                let Some(SourceKind::Browser(b)) = m.source_mut(id).map(|s| &mut s.kind) else { return };
                let before = b.clone();
                b.url = url;
                b.width = width.unwrap_or(b.width);
                b.height = height.unwrap_or(b.height);
                b.css = css;
                if *b != before {
                    m.scene_changed(cx);
                }
            })
            .ok();
        cx.notify();
    }

    fn set_browser_fps(&mut self, fps: u32, cx: &mut Context<Self>) {
        let id = self.source_id;
        self.main
            .update(cx, |m, cx| {
                if let Some(SourceKind::Browser(b)) = m.source_mut(id).map(|s| &mut s.kind)
                    && b.fps != fps
                {
                    b.fps = fps;
                    m.scene_changed(cx);
                }
            })
            .ok();
        cx.notify();
    }

    /// Interruptores y menús de los efectos (los campos van por `apply`).
    fn update_effects(&mut self, edit: impl FnOnce(&mut Effects), cx: &mut Context<Self>) {
        let id = self.source_id;
        self.main
            .update(cx, |m, cx| {
                if let Some(source) = m.source_mut(id) {
                    edit(&mut source.effects);
                    m.scene_changed(cx);
                }
            })
            .ok();
        cx.notify();
    }

    /// Cambios de la fuente «Chat» que no pasan por un campo de texto.
    fn update_chat(&mut self, edit: impl FnOnce(&mut ChatFeed), cx: &mut Context<Self>) {
        let id = self.source_id;
        self.main
            .update(cx, |m, cx| {
                if let Some(SourceKind::ChatFeed(feed)) = m.source_mut(id).map(|s| &mut s.kind) {
                    edit(feed);
                    m.scene_changed(cx);
                }
            })
            .ok();
        cx.notify();
    }

    /// Cambios de la fuente «Alertas de Twitch» que no pasan por un campo de texto.
    fn update_alerts(&mut self, edit: impl FnOnce(&mut TwitchAlertStyle), cx: &mut Context<Self>) {
        let id = self.source_id;
        self.main
            .update(cx, |m, cx| {
                if let Some(SourceKind::TwitchAlerts(style)) = m.source_mut(id).map(|s| &mut s.kind) {
                    edit(style);
                    m.scene_changed(cx);
                }
            })
            .ok();
        cx.notify();
    }

    fn alert_rows(&self, style: &TwitchAlertStyle, cx: &Context<Self>) -> Vec<Div> {
        let Some(f) = &self.alerts else { return Vec::new() };
        let app: &App = cx;
        let muted = app.theme().muted_foreground;
        let unit = |label: &'static str| div().text_xs().text_color(muted).child(label);
        let main = self.main.upgrade();
        let twitch = main.as_ref().and_then(|m| m.read(app).config.primary_destination(Platform::Twitch).cloned());
        // Sin codificador propio, Twitch recibe la misma señal que los demás.
        let warning = match &twitch {
            None => Some(tr(
                "Añade un destino de Twitch en Ajustes → Emisión.",
                "Add a Twitch destination in Settings → Stream.",
                "Ajoute une destination Twitch dans Réglages → Diffusion.",
                "Adicione um destino da Twitch em Ajustes → Transmissão.",
                "Добавьте назначение Twitch в Настройки → Трансляция.",
                "Füge unter Einstellungen → Stream ein Twitch-Ziel hinzu.",
                "設定 → 配信 で Twitch の配信先を追加してください。",
            )),
            Some(dest) if !dest.enhanced => Some(tr(
                "Activa Enhanced Broadcasting en el destino de Twitch: sin él, Twitch comparte la señal con los demás destinos y la alerta no llega.",
                "Turn on Enhanced Broadcasting in the Twitch destination: without it, Twitch shares the same feed as the other destinations and the alert never reaches it.",
                "Active Enhanced Broadcasting dans la destination Twitch : sans cela, Twitch partage le même flux que les autres destinations et l’alerte n’y arrive jamais.",
                "Ative o Enhanced Broadcasting no destino da Twitch: sem ele, a Twitch compartilha o mesmo sinal dos outros destinos e o alerta nunca chega.",
                "Включите Enhanced Broadcasting в назначении Twitch: без него Twitch получает тот же сигнал, что и остальные назначения, и оповещение до него не доходит.",
                "Aktiviere Enhanced Broadcasting im Twitch-Ziel: Ohne es teilt Twitch das Signal mit den anderen Zielen und der Alert kommt dort nie an.",
                "Twitch の配信先で Enhanced Broadcasting をオンにしてください。オフだと Twitch は他の配信先と同じ映像を受け取り、アラートが届きません。",
            )),
            Some(_) => None,
        };
        let editor = cx.entity().downgrade();
        let font = picker("alert-font", CountdownFont::ALL.map(|v| (v.label(), v)).to_vec(), style.font, move |font, _, cx| {
            editor.update(cx, |this, cx| this.update_alerts(|style| style.font = font, cx)).ok();
        });
        let event = |id: &'static str, label: &'static str, on: bool, set: fn(&mut TwitchAlertStyle, bool)| {
            Switch::new(id).small().label(label).checked(on).on_change(cx.listener(move |this, on: &bool, _, cx| {
                let on = *on;
                this.update_alerts(|style| set(style, on), cx);
            }))
        };
        let test = Button::new("alert-test")
            .small()
            .outline()
            .label(tr(
                "Probar alerta",
                "Test alert",
                "Tester l’alerte",
                "Testar alerta",
                "Тестовое оповещение",
                "Test-Alert",
                "テストアラート",
            ))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                if let Some(main) = this.main.upgrade() {
                    let chat = main.read(cx).chat.clone();
                    chat.update(cx, |c, cx| c.test_twitch_alert(cx));
                }
            },
        ));
        vec![
            row(
                tr("Dónde", "Where", "Où", "Onde", "Где", "Wo", "表示先"),
                v_flex()
                    .gap_1()
                    .child(div().text_xs().text_color(muted).child(
                        tr(
                            "Sólo en la emisión de Twitch. En el preview se ve con un marco morado; el resto de destinos y la grabación no la reciben. Va siempre por encima de las demás fuentes.",
                            "Only on the Twitch stream. The preview shows it with a purple frame; other destinations and the recording don't get it. It always stays above the other sources.",
                            "Uniquement sur le stream Twitch. L’aperçu l’affiche avec un cadre violet ; les autres destinations et l’enregistrement ne la reçoivent pas. Elle reste toujours au-dessus des autres sources.",
                            "Só na transmissão da Twitch. A prévia mostra com uma moldura roxa; os outros destinos e a gravação não recebem. Fica sempre acima das outras fontes.",
                            "Только в трансляции Twitch. В предпросмотре видно в фиолетовой рамке; другие назначения и запись его не получают. Всегда остаётся поверх других источников.",
                            "Nur im Twitch-Stream. Die Vorschau zeigt ihn mit violettem Rahmen; andere Ziele und die Aufnahme bekommen ihn nicht. Er bleibt immer über den anderen Quellen.",
                            "Twitch の配信だけに表示されます。プレビューでは紫の枠付きで表示され、他の配信先や録画には入りません。常に他のソースより前面に表示されます。",
                        ),
                    ))
                    .when_some(warning, |el, warning| el.child(div().text_xs().text_color(palette::warn()).child(warning))),
                app,
            ),
            row(
                tr("Avisar de", "Alert on", "Alerter pour", "Alertar sobre", "Оповещать о", "Alert bei", "アラート対象"),
                h_flex()
                    .gap_4()
                    .child(event(
                        "alert-subs",
                        tr("Suscripciones", "Subscriptions", "Abonnements", "Inscrições", "Подписки", "Abos", "サブスク"),
                        style.subscriptions,
                        |s, on| s.subscriptions = on,
                    ))
                    .child(event(
                        "alert-resubs",
                        tr(
                            "Renovaciones",
                            "Resubscriptions",
                            "Réabonnements",
                            "Renovações",
                            "Продления подписки",
                            "Abo-Verlängerungen",
                            "サブスク継続",
                        ),
                        style.resubscriptions,
                        |s, on| s.resubscriptions = on,
                    ))
                    .child(event(
                        "alert-gifts",
                        tr("Regalos", "Gifts", "Cadeaux", "Presentes", "Подарки", "Geschenke", "ギフト"),
                        style.gifts,
                        |s, on| s.gifts = on,
                    )),
                app,
            ),
            row(
                tr("Letra", "Font", "Police", "Fonte", "Шрифт", "Schrift", "フォント"),
                h_flex().gap_2().child(font).child(div().w(px(110.)).flex_none().child(Input::new(&f.size).suffix(unit("px")))),
                app,
            ),
            color_row(tr("Texto", "Text", "Texte", "Texto", "Текст", "Text", "テキスト"), &f.rgb, app),
            row(
                tr("Fondo", "Background", "Fond", "Fundo", "Фон", "Hintergrund", "背景"),
                v_flex().gap_2().child(color_input(&f.bg_rgb, app)).child(
                    h_flex()
                        .gap_3()
                        .child(div().flex_1().child(Slider::new(&f.bg_opacity)))
                        .child(div().w(px(40.)).text_xs().child(trf!(
                            "{:.0} %",
                            "{:.0}%",
                            "{:.0} %",
                            "{:.0}%",
                            "{:.0}%",
                            "{:.0} %",
                            "{:.0}%",
                            style.bg_opacity * 100.,
                        ))),
                ),
                app,
            ),
            row(
                tr("Mensaje", "Message", "Message", "Mensagem", "Сообщение", "Nachricht", "メッセージ"),
                Switch::new("alert-message").small().label(tr(
                    "Lo que escribe al suscribirse",
                    "What they write when subscribing",
                    "Ce qu’ils écrivent en s’abonnant",
                    "O que escrevem ao se inscrever",
                    "Что пишут при подписке",
                    "Was beim Abonnieren geschrieben wird",
                    "サブスク時に書かれたメッセージ",
                )).checked(style.message).on_change(
                    cx.listener(|this, on: &bool, _, cx| {
                        let on = *on;
                        this.update_alerts(|style| style.message = on, cx);
                    }),
                ),
                app,
            ),
            row(
                tr("Duración", "Duration", "Durée", "Duração", "Длительность", "Dauer", "長さ"),
                div().w(px(110.)).child(Input::new(&f.duration).suffix(unit("s"))),
                app,
            ),
            row(
                tr("Prueba", "Test", "Test", "Teste", "Тест", "Test", "テスト"),
                h_flex().gap_3().child(test).child(unit(tr(
                    "Se ve en el preview; no se emite.",
                    "Shown in the preview; not streamed.",
                    "Visible dans l’aperçu ; non diffusé.",
                    "Aparece na prévia; não é transmitido.",
                    "Видно в предпросмотре; не транслируется.",
                    "In der Vorschau zu sehen; wird nicht gestreamt.",
                    "プレビューに表示され、配信はされません。",
                ))),
                app,
            ),
        ]
    }

    fn set_chat_preset(&mut self, preset: ChatPreset, window: &mut Window, cx: &mut Context<Self>) {
        let mut feed = None;
        self.update_chat(
            |f| {
                *f = f.with_preset(preset);
                feed = Some(f.clone());
            },
            cx,
        );
        let (Some(fields), Some(feed)) = (&self.chat, feed) else { return };
        for (state, value) in [
            (&fields.rgb, format!("#{:06X}", feed.rgb)),
            (&fields.name_rgb, format!("#{:06X}", feed.name_rgb.unwrap_or(feed.rgb))),
            (&fields.gap, format!("{:.0}", feed.gap)),
            (&fields.bg_rgb, format!("#{:06X}", feed.bg_rgb)),
            (&fields.bg_radius, format!("{:.0}", feed.bg_radius)),
        ] {
            state.update(cx, |s, cx| s.set_value(value, window, cx));
        }
        fields.bg_opacity.update(cx, |s, cx| s.set_value(feed.bg_opacity, window, cx));
    }

    fn chat_rows(&self, feed: &ChatFeed, cx: &Context<Self>) -> Vec<Div> {
        let Some(f) = &self.chat else { return Vec::new() };
        let app: &App = cx;
        let muted = app.theme().muted_foreground;
        let unit = |label: &'static str| div().text_xs().text_color(muted).child(label);
        let connected = self.main.upgrade().is_some_and(|m| m.read(app).has_chat_accounts());
        let presets = ChatFeed::PRESETS.into_iter().enumerate().map(|(i, (name, preset))| {
            let button = Button::new(("chat-preset", i))
                .small()
                .outline()
                .label(chat_preset_label(name))
                .selected(*feed == feed.with_preset(preset))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.set_chat_preset(preset, window, cx)));
            div().debug_selector(move || format!("chat-preset-{name}")).child(button)
        });
        let editor = cx.entity().downgrade();
        let font = picker("chat-font", CountdownFont::ALL.map(|v| (v.label(), v)).to_vec(), feed.font, move |font, _, cx| {
            editor.update(cx, |this, cx| this.update_chat(|feed| feed.font = font, cx)).ok();
        });
        let name_rgb = feed.name_rgb;
        vec![
            row(
                tr("Mostrar", "Show", "Afficher", "Mostrar", "Показать", "Anzeigen", "表示"),
                v_flex()
                    .gap_1()
                    .child(
                        TabBar::new("chat-platforms")
                            .segmented()
                            .small()
                            .selected_index(ChatPlatforms::ALL.iter().position(|p| *p == feed.platforms).unwrap_or(0))
                            .children(ChatPlatforms::ALL.map(|p| Tab::new().label(p.label())))
                            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                                let platforms = ChatPlatforms::ALL[*ix];
                                this.update_chat(|feed| feed.platforms = platforms, cx);
                            })),
                    )
                    .when(!connected, |el| {
                        el.child(unit(tr(
                            "Conecta Twitch o YouTube en Ajustes → Emisión.",
                            "Connect Twitch or YouTube in Settings → Stream.",
                            "Connecte Twitch ou YouTube dans Réglages → Diffusion.",
                            "Conecte a Twitch ou o YouTube em Ajustes → Transmissão.",
                            "Подключите Twitch или YouTube в Настройки → Трансляция.",
                            "Verbinde Twitch oder YouTube unter Einstellungen → Stream.",
                            "設定 → 配信 で Twitch または YouTube を接続してください。",
                        )))
                    }),
                app,
            ),
            row(
                tr("Estilo", "Style", "Style", "Estilo", "Стиль", "Stil", "スタイル"),
                h_flex().debug_selector(|| "chat-presets".into()).gap_1().children(presets),
                app,
            ),
            row(
                tr("Letra", "Font", "Police", "Fonte", "Шрифт", "Schrift", "フォント"),
                h_flex().gap_2().child(font).child(div().w(px(110.)).flex_none().child(Input::new(&f.size).suffix(unit("px")))),
                app,
            ),
            color_row(tr("Texto", "Text", "Texte", "Texto", "Текст", "Text", "テキスト"), &f.rgb, app),
            row(
                tr("Nombres", "Names", "Noms", "Nomes", "Имена", "Namen", "名前"),
                v_flex()
                    .gap_2()
                    .child(
                        Switch::new("chat-author-colors")
                            .small()
                            .label(tr(
                                "El color de cada autor",
                                "Each author's color",
                                "La couleur de chaque auteur",
                                "A cor de cada autor",
                                "Свой цвет у каждого автора",
                                "Farbe jedes Autors",
                                "投稿者ごとの色",
                            ))
                            .checked(name_rgb.is_none())
                            .on_change(cx.listener(|this, on: &bool, _, cx| {
                                let color = this.chat.as_ref().and_then(|f| parse_hex_color(&f.name_rgb.read(cx).value()));
                                let name_rgb = (!*on).then(|| color.unwrap_or(0xFFFFFF));
                                this.update_chat(|feed| feed.name_rgb = name_rgb, cx);
                            })),
                    )
                    .when(name_rgb.is_some(), |el| el.child(color_input(&f.name_rgb, app))),
                app,
            ),
            row(
                tr("Fondo", "Background", "Fond", "Fundo", "Фон", "Hintergrund", "背景"),
                v_flex()
                    .gap_2()
                    .child(
                        TabBar::new("chat-background")
                            .segmented()
                            .small()
                            .selected_index(ChatBackground::ALL.iter().position(|b| *b == feed.background).unwrap_or(0))
                            .children(ChatBackground::ALL.map(|b| Tab::new().label(b.label())))
                            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                                let background = ChatBackground::ALL[*ix];
                                this.update_chat(|feed| feed.background = background, cx);
                            })),
                    )
                    .when(feed.background != ChatBackground::None, |el| {
                        el.child(color_input(&f.bg_rgb, app)).child(
                            Input::new(&f.bg_radius)
                                .prefix(unit(tr("Radio", "Radius", "Rayon", "Raio", "Радиус", "Radius", "角の半径")))
                                .suffix(unit("px")),
                        )
                    }),
                app,
            ),
            row(
                tr("Separación", "Spacing", "Espacement", "Espaçamento", "Интервал", "Abstand", "間隔"),
                div().w(px(110.)).child(Input::new(&f.gap).suffix(unit("px"))),
                app,
            ),
            row(
                tr("Detalles", "Details", "Détails", "Detalhes", "Детали", "Details", "詳細"),
                h_flex()
                    .gap_4()
                    .child(
                        Switch::new("chat-logos")
                            .small()
                            .label(tr(
                                "Logo de la plataforma",
                                "Platform logo",
                                "Logo de la plateforme",
                                "Logo da plataforma",
                                "Логотип платформы",
                                "Plattform-Logo",
                                "プラットフォームのロゴ",
                            ))
                            .checked(feed.logos)
                            .on_change(cx.listener(|this, on: &bool, _, cx| {
                                let on = *on;
                                this.update_chat(|feed| feed.logos = on, cx);
                            })),
                    )
                    .child(
                        Switch::new("chat-shadow")
                            .small()
                            .label(tr(
                                "Sombra del texto",
                                "Text shadow",
                                "Ombre du texte",
                                "Sombra do texto",
                                "Тень текста",
                                "Textschatten",
                                "テキストの影",
                            ))
                            .checked(feed.shadow)
                            .on_change(cx.listener(|this, on: &bool, _, cx| {
                                let on = *on;
                                this.update_chat(|feed| feed.shadow = on, cx);
                            })),
                    ),
                app,
            ),
        ]
    }

    fn browser_rows(&self, browser: &BrowserSource, cx: &Context<Self>) -> Vec<Div> {
        let Some(fields) = &self.browser else { return Vec::new() };
        let app: &App = cx;
        let muted = app.theme().muted_foreground;
        let id = self.source_id;
        let editor = cx.entity().downgrade();
        let current = browser.fps;
        let fps = Button::new("browser-fps")
            .outline()
            .small()
            .label(format!("{current} fps"))
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                for fps in BROWSER_FPS {
                    let editor = editor.clone();
                    menu = menu.item(PopupMenuItem::new(format!("{fps} fps")).checked(fps == current).on_click(
                        move |_, _, cx| {
                            editor.update(cx, |this, cx| this.set_browser_fps(fps, cx)).ok();
                        },
                    ));
                }
                menu
            });
        let reload = Button::new("browser-reload")
            .small()
            .outline()
            .label(tr("Recargar", "Reload", "Recharger", "Recarregar", "Перезагрузить", "Neu laden", "再読み込み"))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.main.update(cx, |m, _| m.reload_source(id)).ok();
            },
        ));
        vec![
            row("URL", h_flex().gap_2().child(div().flex_1().child(Input::new(&fields.url))).child(reload), app),
            row(
                tr("Página", "Page", "Page", "Página", "Страница", "Seite", "ページ"),
                v_flex()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(Input::new(&fields.size[0]).prefix(div().text_xs().child(tr(
                                "An",
                                "W",
                                "L",
                                "L",
                                "Ш",
                                "B",
                                "幅",
                            ))))
                            .child(Input::new(&fields.size[1]).prefix(div().text_xs().child(tr(
                                "Al",
                                "H",
                                "H",
                                "A",
                                "В",
                                "H",
                                "高",
                            ))))
                            .child(fps),
                    )
                    .child(div().text_xs().text_color(muted).child(
                        tr(
                            "Sólo se carga mientras la fuente se ve y sólo se captura si hay preview o emisión. Intro aplica los cambios.",
                            "Only loaded while the source is visible, and only captured when there is a preview or stream. Enter applies changes.",
                            "Chargée uniquement quand la source est visible, et capturée seulement s’il y a un aperçu ou une diffusion. Entrée applique les changements.",
                            "Só carrega enquanto a fonte está visível e só é capturada se houver prévia ou transmissão. Enter aplica as alterações.",
                            "Загружается, только пока источник видим, и захватывается, только когда есть предпросмотр или трансляция. Enter применяет изменения.",
                            "Wird nur geladen, solange die Quelle sichtbar ist, und nur bei Vorschau oder Stream aufgenommen. Enter übernimmt die Änderungen.",
                            "ソースが表示されている間だけ読み込み、プレビューか配信があるときだけキャプチャします。Enter で変更を適用します。",
                        ),
                    )),
                app,
            ),
            row("CSS", Input::new(&fields.css), app),
        ]
    }

    fn effect_rows(&self, kind: &SourceKind, fx: &Effects, cx: &Context<Self>) -> Vec<Div> {
        let Some(fields) = &self.effects else { return Vec::new() };
        let app: &App = cx;
        let muted = app.theme().muted_foreground;
        let editor = cx.entity().downgrade();
        let current = fx.mask;
        let shape = Button::new("fx-mask")
            .outline()
            .small()
            .label(current.label())
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                for mask in Mask::ALL {
                    let editor = editor.clone();
                    menu = menu.item(PopupMenuItem::new(mask.label()).checked(mask == current).on_click(
                        move |_, _, cx| {
                            editor.update(cx, |this, cx| this.update_effects(|fx| fx.mask = mask, cx)).ok();
                        },
                    ));
                }
                menu
            },
        );
        let mut rows = vec![
            row(
                tr("Forma", "Shape", "Forme", "Forma", "Форма", "Form", "形"),
                h_flex().gap_2().child(shape).when(fx.mask == Mask::Rounded, |el| {
                    el.child(div().w(px(110.)).child(Input::new(&fields.radius).prefix(div().text_xs().child(tr(
                        "Radio",
                        "Radius",
                        "Rayon",
                        "Raio",
                        "Радиус",
                        "Radius",
                        "角の半径",
                    )))))
                }),
                app,
            ),
            row(
                tr("Borde", "Border", "Bordure", "Borda", "Рамка", "Rahmen", "枠線"),
                h_flex()
                    .gap_2()
                    .child(div().w(px(110.)).child(Input::new(&fields.border_width).prefix(div().text_xs().child("Px"))))
                    .child(div().flex_1().child(color_input(&fields.border_color, app))),
                app,
            ),
            row(
                tr("Sombra", "Shadow", "Ombre", "Sombra", "Тень", "Schatten", "影"),
                Switch::new("fx-shadow")
                    .small()
                    .label(tr(
                        "Sombra suave debajo",
                        "Soft shadow underneath",
                        "Ombre douce en dessous",
                        "Sombra suave embaixo",
                        "Мягкая тень снизу",
                        "Weicher Schatten darunter",
                        "下にやわらかい影",
                    ))
                    .checked(fx.shadow)
                    .on_change(cx.listener(|this, on: &bool, _, cx| {
                        let on = *on;
                        this.update_effects(|fx| fx.shadow = on, cx);
                    },
                )),
                app,
            ),
        ];
        if kind.supports_background_removal() {
            rows.push(row(
                tr("Fondo", "Background", "Fond", "Fundo", "Фон", "Hintergrund", "背景"),
                v_flex()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_4()
                            .child(
                                Switch::new("fx-remove-bg")
                                    .small()
                                    .label(tr(
                                        "Quitar el fondo (sin croma)",
                                        "Remove background (no chroma key)",
                                        "Supprimer l’arrière-plan (sans fond vert)",
                                        "Remover o fundo (sem chroma key)",
                                        "Убрать фон (без хромакея)",
                                        "Hintergrund entfernen (ohne Chroma Key)",
                                        "背景を除去（クロマキー不要）",
                                    ))
                                    .checked(fx.remove_background)
                                    .on_change(cx.listener(|this, on: &bool, _, cx| {
                                        let on = *on;
                                        this.update_effects(|fx| fx.remove_background = on, cx);
                                    })),
                            )
                            .child(
                                Switch::new("fx-fast-cutout")
                                    .small()
                                    .label(tr(
                                        "Recorte rápido",
                                        "Fast cutout",
                                        "Détourage rapide",
                                        "Recorte rápido",
                                        "Быстрая вырезка",
                                        "Schnelles Freistellen",
                                        "高速切り抜き",
                                    ))
                                    .checked(fx.fast_cutout)
                                    .disabled(!fx.remove_background)
                                    .on_change(cx.listener(|this, on: &bool, _, cx| {
                                        let on = *on;
                                        this.update_effects(|fx| fx.fast_cutout = on, cx);
                                    })),
                            ),
                    )
                    .child(div().text_xs().text_color(muted).child(
                        tr(
                            "Vision recorta a la persona en el Neural Engine. El recorte rápido gasta la mitad de CPU con bordes algo peores.",
                            "Vision cuts out the person on the Neural Engine. Fast cutout uses half the CPU, with slightly rougher edges.",
                            "Vision détoure la personne sur le Neural Engine. Le détourage rapide utilise deux fois moins de CPU, avec des bords un peu moins nets.",
                            "O Vision recorta a pessoa no Neural Engine. O recorte rápido usa metade da CPU, com bordas um pouco piores.",
                            "Vision вырезает человека на Neural Engine. Быстрая вырезка использует вдвое меньше CPU, края чуть грубее.",
                            "Vision stellt die Person auf der Neural Engine frei. Schnelles Freistellen braucht halb so viel CPU, mit etwas gröberen Kanten.",
                            "Vision が Neural Engine で人物を切り抜きます。高速切り抜きは CPU 使用量が半分で、輪郭が少し粗くなります。",
                        ),
                    )),
                app,
            ));
        }
        rows
    }

    /// Cambia el bucle o el silencio de un vídeo (no reinicia la reproducción).
    fn update_video(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut bool, &mut bool)) {
        let id = self.source_id;
        self.main
            .update(cx, |m, cx| {
                if let Some(SourceKind::Video { looping, muted, .. }) = m.source_mut(id).map(|s| &mut s.kind) {
                    edit(looping, muted);
                    m.scene_changed(cx);
                }
            })
            .ok();
        cx.notify();
    }

    /// Cambia la pantalla capturada. Si la fuente se llamaba como la pantalla
    /// anterior, pasa a llamarse como la nueva.
    fn set_screen(&mut self, screen_id: u32, window: &mut Window, cx: &mut Context<Self>) {
        let screens = self.screens.clone().unwrap_or_default();
        let title_of = |id: u32| screens.iter().find(|s| s.id == id).map(|s| s.title.clone());
        let id = self.source_id;
        let renamed = self
            .main
            .update(cx, |m, cx| {
                let source = m.source_mut(id)?;
                let SourceKind::Display { display_id, uuid, .. } = &mut source.kind else { return None };
                let chosen = screens.iter().find(|s| s.id == screen_id).and_then(|s| s.uuid.clone());
                if *display_id == screen_id && *uuid == chosen {
                    return None;
                }
                let previous = screens.iter().find(|s| s.is(*display_id, uuid.as_deref())).map(|s| s.title.clone());
                *display_id = screen_id;
                *uuid = chosen;
                let renamed = title_of(screen_id).filter(|_| previous.as_deref() == Some(source.name.as_str()));
                if let Some(name) = &renamed {
                    source.name = name.clone();
                }
                m.scene_changed(cx);
                renamed
            })
            .ok()
            .flatten();
        if let Some(name) = renamed {
            self.name.update(cx, |s, cx| s.set_value(name, window, cx));
        }
        cx.notify();
    }

    fn set_cursor(&mut self, on: bool, cx: &mut Context<Self>) {
        let id = self.source_id;
        self.main
            .update(cx, |m, cx| {
                if let Some(SourceKind::Display { show_cursor, .. }) = m.source_mut(id).map(|s| &mut s.kind) {
                    *show_cursor = on;
                    m.scene_changed(cx);
                }
            })
            .ok();
        cx.notify();
    }

    fn load_cameras(cx: &mut Context<Self>) -> Task<()> {
        let load = cx.background_spawn(async { devices::list_cameras() });
        cx.spawn(async move |this, cx| {
            let cameras = load.await;
            this.update(cx, |this, cx| {
                this.cameras = Some(cameras.into());
                cx.notify();
            }).ok();
        })
    }

    fn set_camera(&mut self, id: &str, cx: &mut Context<Self>) {
        self.main.update(cx, |m, cx| {
            if let Some(SourceKind::Camera { device_id }) = m.source_mut(self.source_id).map(|s| &mut s.kind)
                && device_id != id
            {
                id.clone_into(device_id);
                m.scene_changed(cx);
            }
        }).ok();
        cx.notify();
    }

    fn camera_row(&self, device_id: &str, cx: &Context<Self>) -> Div {
        let default = tr(
            "Predeterminado del sistema",
            "System default",
            "Par défaut du système",
            "Padrão do sistema",
            "Системное по умолчанию",
            "Systemstandard",
            "システムのデフォルト",
        );
        let cameras = self.cameras.as_deref().unwrap_or_default();
        let label = if self.cameras.is_none() {
            tr(
                "Buscando dispositivos…",
                "Looking for devices…",
                "Recherche d’appareils…",
                "Procurando dispositivos…",
                "Ищем устройства…",
                "Suche nach Geräten…",
                "デバイスを検索中…",
            )
        } else if device_id.is_empty() {
            default
        } else {
            cameras.iter().find(|d| d.id == device_id).map(|d| d.name.as_str()).unwrap_or(tr(
                "Dispositivo desconectado",
                "Device disconnected",
                "Appareil déconnecté",
                "Dispositivo desconectado",
                "Устройство отключено",
                "Gerät getrennt",
                "デバイスが切断されました",
            ))
        };
        let devices = self.cameras.clone();
        let current = device_id.to_owned();
        let editor = cx.entity().downgrade();
        let picker = Button::new("camera-picker")
            .outline()
            .small()
            .label(label.to_owned())
            .dropdown_caret(true)
            .disabled(self.cameras.is_none())
            .dropdown_menu(move |mut menu, _, _| {
                let cameras = devices.as_deref().unwrap_or_default();
                let options = std::iter::once(("", default)).chain(cameras.iter().map(|d| (d.id.as_str(), d.name.as_str())));
                for (id, name) in options {
                    let (editor, id) = (editor.clone(), id.to_owned());
                    menu = menu.item(PopupMenuItem::new(name.to_owned()).checked(id == current).on_click(move |_, _, cx| {
                        editor.update(cx, |this, cx| this.set_camera(&id, cx)).ok();
                    }));
                }
                let editor = editor.clone();
                menu.separator().item(
                    PopupMenuItem::new(tr(
                        "Actualizar dispositivos",
                        "Refresh devices",
                        "Actualiser les appareils",
                        "Atualizar dispositivos",
                        "Обновить устройства",
                        "Geräte aktualisieren",
                        "デバイスを更新",
                    ))
                    .on_click(move |_, _, cx| {
                        editor
                            .update(cx, |this, cx| {
                                this.cameras = None;
                                this.cameras_task = Some(Self::load_cameras(cx));
                                cx.notify();
                            })
                            .ok();
                    }),
                )
            });
        row(
            tr(
                "Dispositivo de vídeo",
                "Video device",
                "Appareil vidéo",
                "Dispositivo de vídeo",
                "Видеоустройство",
                "Videogerät",
                "ビデオデバイス",
            ),
            v_flex().gap_1().child(h_flex().debug_selector(|| "camera-picker".into()).child(picker)).when(
                self.cameras.is_some() && cameras.is_empty(),
                |el| {
                    el.child(div().text_xs().text_color(cx.theme().muted_foreground).child(tr(
                        "No se detectan cámaras ni capturadoras.",
                        "No cameras or capture cards detected.",
                        "Aucune caméra ni carte d’acquisition détectée.",
                        "Nenhuma câmera ou placa de captura detectada.",
                        "Камеры и карты захвата не найдены.",
                        "Keine Kameras oder Capture-Karten erkannt.",
                        "カメラやキャプチャカードが見つかりません。",
                    )))
                },
            ),
            cx,
        )
    }

    /// Selector de pantalla y cursor de una captura de pantalla.
    fn screen_row(&self, display_id: u32, uuid: Option<&str>, cursor: bool, cx: &Context<Self>) -> Div {
        let app: &App = cx;
        let muted = app.theme().muted_foreground;
        let current = self.screens.as_ref().map(|screens| screens.iter().find(|s| s.is(display_id, uuid)));
        let current_id = current.flatten().map(|s| s.id);
        let (label, detail): (String, Option<String>) = match current {
            None => (
                tr(
                    "Buscando pantallas…",
                    "Looking for screens…",
                    "Recherche d’écrans…",
                    "Procurando telas…",
                    "Ищем экраны…",
                    "Suche nach Bildschirmen…",
                    "画面を検索中…",
                ).into(),
                None,
            ),
            Some(Some(screen)) => (screen.title.clone(), Some(screen.detail.clone())),
            Some(None) => (
                tr(
                    "Pantalla no conectada",
                    "Screen not connected",
                    "Écran non connecté",
                    "Tela não conectada",
                    "Экран не подключён",
                    "Bildschirm nicht verbunden",
                    "画面が接続されていません",
                ).into(),
                Some(
                    tr(
                        "No se captura otra en su lugar: aparece en cuanto vuelva.",
                        "No other screen is captured instead: it shows up as soon as it's back.",
                        "Aucun autre écran n’est capturé à sa place : il réapparaît dès qu’il revient.",
                        "Nenhuma outra tela é capturada no lugar: ela aparece assim que voltar.",
                        "Другой экран вместо него не захватывается: он появится, как только вернётся.",
                        "Es wird kein anderer Bildschirm stattdessen aufgenommen: Er erscheint, sobald er wieder da ist.",
                        "代わりに別の画面をキャプチャすることはありません。戻りしだい表示されます。",
                    )
                    .into(),
                ),
            ),
        };
        let options = self.screens.clone().unwrap_or_default();
        let editor = cx.entity().downgrade();
        let picker = Button::new("screen-picker")
            .outline()
            .small()
            .label(label)
            .dropdown_caret(true)
            .disabled(options.is_empty())
            .dropdown_menu(move |mut menu, _, _| {
                for screen in &options {
                    let (editor, screen_id) = (editor.clone(), screen.id);
                    let item = PopupMenuItem::new(format!("{} · {}", screen.title, screen.detail))
                        .checked(Some(screen.id) == current_id)
                        .on_click(move |_, window, cx| {
                            editor.update(cx, |this, cx| this.set_screen(screen_id, window, cx)).ok();
                        });
                    menu = menu.item(item);
                }
                menu
            });
        let cursor = Switch::new("screen-cursor")
            .small()
            .label(tr(
                "Mostrar cursor",
                "Show cursor",
                "Afficher le curseur",
                "Mostrar cursor",
                "Показывать курсор",
                "Mauszeiger anzeigen",
                "カーソルを表示",
            ))
            .checked(cursor)
            .on_change(cx.listener(|this, on: &bool, _, cx| this.set_cursor(*on, cx)));
        row(
            "Monitor",
            v_flex()
                .gap_1()
                .child(h_flex().gap_4().child(picker).child(cursor))
                .when_some(detail, |el, detail| el.child(div().text_xs().text_color(muted).child(detail))),
            app,
        )
    }

    /// Quita el recorte y refleja la nueva geometría en todos los campos.
    fn reset_crop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.source_id;
        self.main.update(cx, |m, cx| m.set_crop(id, Crop::default(), cx)).ok();
        for state in self.crop.iter().flatten() {
            state.update(cx, |s, cx| s.set_value("0", window, cx));
        }
        self.reload_rect(window, cx);
    }

    /// Tras «ajustar» o «centrar», refleja en los campos la geometría resultante.
    fn reload_rect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(main) = self.main.upgrade() else { return };
        let Some(source) = main.read(cx).source(self.source_id) else { return };
        for (state, value) in self.rect.iter().zip([source.x, source.y, source.w, source.h]) {
            state.update(cx, |s, cx| s.set_value(format!("{value:.0}"), window, cx));
        }
    }

    /// Cambios de la cuenta atrás que no pasan por un campo de texto (botones, menús).
    fn update_countdown(&mut self, edit: impl FnOnce(&mut Countdown), window: &mut Window, cx: &mut Context<Self>) {
        let id = self.source_id;
        let resized = self.main.update(cx, |m, cx| m.edit_countdown(id, edit, cx)).unwrap_or(false);
        if resized {
            self.reload_rect(window, cx);
        }
        cx.notify();
    }

    fn set_duration(&mut self, secs: u64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(fields) = &self.countdown {
            for (state, value) in fields.duration.iter().zip([secs / 3600, (secs / 60) % 60, secs % 60]) {
                state.update(cx, |s, cx| s.set_value(value.to_string(), window, cx));
            }
        }
        self.update_countdown(move |c| c.duration_secs = secs, window, cx);
    }

    fn countdown_rows(&self, c: &Countdown, cx: &Context<Self>) -> Vec<Div> {
        let (Some(f), Some(size), Some(color)) = (&self.countdown, &self.font_size, &self.color) else {
            return Vec::new();
        };
        let app: &App = cx;
        let muted = app.theme().muted_foreground;
        let editor = cx.entity().downgrade();
        let now = now_ms();
        let clock = c.clock_text(now);
        let (status, toggle_label, toggle_icon) = match c.state {
            CountdownState::Stopped => (
                trf!(
                    "Parada · {clock}",
                    "Stopped · {clock}",
                    "Arrêté · {clock}",
                    "Parada · {clock}",
                    "Остановлен · {clock}",
                    "Gestoppt · {clock}",
                    "停止中 · {clock}",
                ),
                tr("Iniciar", "Start", "Démarrer", "Iniciar", "Старт", "Starten", "開始"),
                AppIcon::Play,
            ),
            _ if c.is_finished(now) => (
                tr("Terminada", "Finished", "Terminé", "Terminada", "Завершён", "Beendet", "終了").to_string(),
                tr(
                    "Volver a empezar",
                    "Start over",
                    "Recommencer",
                    "Recomeçar",
                    "Начать заново",
                    "Neu starten",
                    "最初から",
                ),
                AppIcon::Play,
            ),
            CountdownState::Running { .. } => (
                trf!(
                    "En marcha · {clock}",
                    "Running · {clock}",
                    "En cours · {clock}",
                    "Rodando · {clock}",
                    "Идёт · {clock}",
                    "Läuft · {clock}",
                    "実行中 · {clock}",
                ),
                tr("Pausar", "Pause", "Pause", "Pausar", "Пауза", "Pause", "一時停止"),
                AppIcon::Pause,
            ),
            CountdownState::Paused { .. } => (
                trf!(
                    "En pausa · {clock}",
                    "Paused · {clock}",
                    "En pause · {clock}",
                    "Pausada · {clock}",
                    "На паузе · {clock}",
                    "Pausiert · {clock}",
                    "一時停止中 · {clock}",
                ),
                tr("Reanudar", "Resume", "Reprendre", "Retomar", "Продолжить", "Fortsetzen", "再開"),
                AppIcon::Play,
            ),
        };
        let stopped = c.state == CountdownState::Stopped;
        let unit = |label: &'static str| div().text_xs().text_color(muted).child(label);
        let presets = [1u64, 5, 10, 15, 30].map(|min| {
            Button::new(("countdown-preset", min as usize)).xsmall().ghost().label(format!("{min} min")).on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| this.set_duration(min * 60, window, cx)),
            )
        });
        let style = &c.style;
        vec![
            row(
                tr("Duración", "Duration", "Durée", "Duração", "Длительность", "Dauer", "長さ"),
                v_flex()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(Input::new(&f.duration[0]).suffix(unit("h")))
                            .child(Input::new(&f.duration[1]).suffix(unit("min")))
                            .child(Input::new(&f.duration[2]).suffix(unit("s"))),
                    )
                    .child(h_flex().gap_1().children(presets))
                    .when(!stopped, |el| {
                        el.child(div().text_xs().text_color(muted).child(tr(
                            "La nueva duración se aplica al reiniciar.",
                            "The new duration applies on reset.",
                            "La nouvelle durée s’applique à la réinitialisation.",
                            "A nova duração vale ao reiniciar.",
                            "Новая длительность применится при сбросе.",
                            "Die neue Dauer gilt nach dem Zurücksetzen.",
                            "新しい長さはリセット時に適用されます。",
                        )))
                    }),
                app,
            ),
            row(
                "Control",
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("countdown-toggle").small().primary().icon(toggle_icon.icon()).label(toggle_label).on_click(
                            cx.listener(|this, _: &ClickEvent, window, cx| {
                                let now = now_ms();
                                this.update_countdown(move |c| c.toggle(now), window, cx);
                            }),
                        ),
                    )
                    .child(
                        Button::new("countdown-reset")
                            .small()
                            .outline()
                            .icon(AppIcon::RotateCcw.icon())
                            .label(tr(
                                "Reiniciar",
                                "Reset",
                                "Réinitialiser",
                                "Reiniciar",
                                "Сбросить",
                                "Zurücksetzen",
                                "リセット",
                            ))
                            .disabled(stopped)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.update_countdown(Countdown::reset, window, cx)
                            })),
                    )
                    .child(div().flex_1().text_sm().text_right().child(status)),
                app,
            ),
            row(
                tr(
                    "Al mostrar",
                    "When shown",
                    "À l’affichage",
                    "Ao mostrar",
                    "При показе",
                    "Beim Einblenden",
                    "表示されたとき",
                ),
                v_flex()
                    .gap_2()
                    .child(
                        Switch::new("countdown-auto-start")
                            .small()
                            .label(tr(
                                "Iniciar automáticamente al mostrar",
                                "Start automatically when shown",
                                "Démarrer automatiquement à l’affichage",
                                "Iniciar automaticamente ao mostrar",
                                "Запускать автоматически при показе",
                                "Beim Einblenden automatisch starten",
                                "表示されたら自動で開始",
                            ))
                            .checked(c.auto_start)
                            .on_change(cx.listener(|this, on: &bool, window, cx| {
                                let on = *on;
                                this.update_countdown(move |c| c.auto_start = on, window, cx);
                            })),
                    )
                    .child(
                        Switch::new("countdown-auto-reset")
                            .small()
                            .label(tr(
                                "Reiniciar automáticamente al mostrar",
                                "Reset automatically when shown",
                                "Réinitialiser automatiquement à l’affichage",
                                "Reiniciar automaticamente ao mostrar",
                                "Сбрасывать автоматически при показе",
                                "Beim Einblenden automatisch zurücksetzen",
                                "表示されたら自動でリセット",
                            ))
                            .checked(c.auto_reset)
                            .on_change(cx.listener(|this, on: &bool, window, cx| {
                                let on = *on;
                                this.update_countdown(move |c| c.auto_reset = on, window, cx);
                            })),
                    ),
                app,
            ),
            row(
                tr(
                    "Texto antes",
                    "Text before",
                    "Texte avant",
                    "Texto antes",
                    "Текст перед",
                    "Text davor",
                    "前に表示するテキスト",
                ),
                Input::new(&f.prefix),
                app,
            ),
            row(
                tr(
                    "Al terminar",
                    "When finished",
                    "À la fin",
                    "Ao terminar",
                    "По завершении",
                    "Wenn beendet",
                    "終了したとき",
                ),
                Input::new(&f.end_text),
                app,
            ),
            row(
                tr("Formato", "Format", "Format", "Formato", "Формат", "Format", "形式"),
                countdown_picker(
                    "countdown-format",
                    editor.clone(),
                    CountdownFormat::ALL.map(|v| (v.label(), v)).to_vec(),
                    style.format,
                    |c, v| c.style.format = v,
                ),
                app,
            ),
            row(
                tr("Letra", "Font", "Police", "Fonte", "Шрифт", "Schrift", "フォント"),
                h_flex()
                    .gap_2()
                    .child(countdown_picker(
                        "countdown-font",
                        editor.clone(),
                        CountdownFont::ALL.map(|v| (v.label(), v)).to_vec(),
                        style.font,
                        |c, v| c.style.font = v,
                    ))
                    .child(countdown_picker(
                        "countdown-weight",
                        editor,
                        CountdownWeight::ALL.map(|v| (v.label(), v)).to_vec(),
                        style.weight,
                        |c, v| c.style.weight = v,
                    ))
                    .child(div().w(px(110.)).flex_none().child(Input::new(size).suffix(unit("px")))),
                app,
            ),
            color_row("Color", color, app),
            row(
                tr("Fondo", "Background", "Fond", "Fundo", "Фон", "Hintergrund", "背景"),
                v_flex()
                    .gap_2()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(Switch::new("countdown-bg").small().checked(style.background).on_change(cx.listener(
                                |this, on: &bool, window, cx| {
                                    let on = *on;
                                    this.update_countdown(move |c| c.style.background = on, window, cx);
                                },
                            )))
                            .child(div().text_xs().text_color(muted).child(if style.background {
                                tr(
                                    "Caja redondeada detrás del texto",
                                    "Rounded box behind the text",
                                    "Boîte arrondie derrière le texte",
                                    "Caixa arredondada atrás do texto",
                                    "Скруглённая подложка под текстом",
                                    "Abgerundeter Kasten hinter dem Text",
                                    "テキストの後ろに角丸ボックス",
                                )
                            } else {
                                tr(
                                    "Sin fondo",
                                    "No background",
                                    "Sans fond",
                                    "Sem fundo",
                                    "Без фона",
                                    "Kein Hintergrund",
                                    "背景なし",
                                )
                            })),
                    )
                    .when(style.background, |el| {
                        el.child(color_input(&f.bg_color, app))
                            .child(h_flex().gap_3().child(div().flex_1().child(Slider::new(&f.bg_opacity))).child(
                                div().w(px(40.)).text_xs().child(trf!(
                                    "{:.0} %",
                                    "{:.0}%",
                                    "{:.0} %",
                                    "{:.0}%",
                                    "{:.0}%",
                                    "{:.0} %",
                                    "{:.0}%",
                                    style.bg_opacity * 100.,
                                )),
                            ))
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(
                                        Input::new(&f.bg_radius)
                                            .prefix(unit(tr(
                                                "Radio",
                                                "Radius",
                                                "Rayon",
                                                "Raio",
                                                "Радиус",
                                                "Radius",
                                                "角の半径",
                                            )))
                                            .suffix(unit("px")),
                                    )
                                    .child(
                                        Input::new(&f.bg_padding)
                                            .prefix(unit(tr(
                                                "Margen",
                                                "Padding",
                                                "Marge intérieure",
                                                "Margem interna",
                                                "Отступ",
                                                "Innenabstand",
                                                "余白",
                                            )))
                                            .suffix(unit("px")),
                                    ),
                            )
                    }),
                app,
            ),
        ]
    }
}

/// Desplegable para elegir un valor de estilo de la cuenta atrás.
fn countdown_picker<T: Copy + PartialEq + 'static>(
    id: &'static str,
    editor: WeakEntity<SourceEditor>,
    options: Vec<(&'static str, T)>,
    current: T,
    set: fn(&mut Countdown, T),
) -> AnyElement {
    picker(id, options, current, move |value, window, cx| {
        editor.update(cx, |this, cx| this.update_countdown(|c| set(c, value), window, cx)).ok();
    })
}

/// Nombre visible de un estilo de `ChatFeed::PRESETS` (el original, en
/// español, sigue sirviendo de identificador).
fn chat_preset_label(name: &'static str) -> &'static str {
    match name {
        "Burbujas" => tr("Burbujas", "Bubbles", "Bulles", "Balões", "Пузыри", "Blasen", "吹き出し"),
        "Transparente" => {
            tr("Transparente", "Transparent", "Transparent", "Transparente", "Прозрачный", "Transparent", "透明")
        }
        "Claro" => tr("Claro", "Light", "Clair", "Claro", "Светлый", "Hell", "ライト"),
        other => other,
    }
}

/// Desplegable para elegir un valor.
fn picker<T: Copy + PartialEq + 'static>(
    id: &'static str,
    options: Vec<(&'static str, T)>,
    current: T,
    set: impl Fn(T, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let label = options.iter().find(|(_, v)| *v == current).map(|(l, _)| *l).unwrap_or("—");
    let set = Rc::new(set);
    Button::new(id)
        .outline()
        .small()
        .label(label)
        .dropdown_caret(true)
        .dropdown_menu(move |mut menu, _, _| {
            for (label, value) in options.iter().copied() {
                let set = set.clone();
                menu = menu.item(
                    PopupMenuItem::new(label).checked(value == current).on_click(move |_, window, cx| set(value, window, cx)),
                );
            }
            menu
        })
        .into_any_element()
}

/// Muestra del color + campo hexadecimal (avisa si no es válido).
fn color_input(state: &Entity<InputState>, cx: &App) -> Div {
    let valid = parse_hex_color(&state.read(cx).value());
    let swatch: Option<Hsla> = valid.map(|v| rgb(v).into());
    let theme = cx.theme();
    h_flex()
        .gap_2()
        .child(
            div()
                .size(px(28.))
                .flex_none()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .when_some(swatch, |el, c| el.bg(c)),
        )
        .child(Input::new(state))
        .when(valid.is_none(), |el| {
            el.child(div().text_xs().text_color(palette::warn()).child(tr(
                "Usa #RRGGBB",
                "Use #RRGGBB",
                "Utilise #RRGGBB",
                "Use #RRGGBB",
                "Используйте #RRGGBB",
                "Verwende #RRGGBB",
                "#RRGGBB を使用してください",
            )))
        })
}

fn color_row(label: &'static str, state: &Entity<InputState>, cx: &App) -> Div {
    row(label, color_input(state, cx), cx)
}

fn row(label: &'static str, control: impl IntoElement, cx: &App) -> Div {
    h_flex()
        .gap_3()
        .child(div().w(px(96.)).flex_none().text_sm().text_color(cx.theme().muted_foreground).child(label))
        .child(div().flex_1().min_w_0().child(control))
}

impl Render for SourceEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let opacity = self.opacity.read(cx).value().start();
        let id = self.source_id;
        // Una sola copia de la fuente por render (la ventana puede rehacer este
        // diálogo con cada frame del preview).
        let main = self.main.upgrade();
        let current = main.as_ref().and_then(|main| main.read(cx).source(id));
        // Tamaño original y recorte actual, para orientar al usuario.
        let native = main.as_ref().and_then(|main| main.read(cx).engine.native_size(id));
        let crop = current.as_ref().map(|s| s.crop).unwrap_or_default();
        let cropped = !crop.is_empty();
        let crop_hint = match native {
            Some(n) => {
                let (vw, vh) = crop.visible(n);
                format!("Original {:.0}×{:.0} · visible {vw:.0}×{vh:.0}", n.0, n.1)
            }
            None => tr(
                "Esperando la primera imagen de la fuente…",
                "Waiting for the source's first frame…",
                "En attente de la première image de la source…",
                "Aguardando o primeiro quadro da fonte…",
                "Ждём первый кадр источника…",
                "Warte auf das erste Bild der Quelle…",
                "ソースの最初のフレームを待っています…",
            )
            .to_string(),
        };
        let kind = current.as_ref().map(|s| &s.kind);
        // La cuenta atrás tiene su propia sección (incluye tamaño y color de letra).
        let countdown = match kind {
            Some(SourceKind::Countdown(c)) if self.countdown.is_some() => Some(c),
            _ => None,
        };
        let is_countdown = countdown.is_some();
        let video = match kind {
            Some(SourceKind::Video { looping, muted, .. }) => Some((*looping, *muted)),
            _ => None,
        };
        let countdown_rows = countdown.map(|c| self.countdown_rows(c, cx)).unwrap_or_default();
        let chat_rows = match kind {
            Some(SourceKind::ChatFeed(feed)) => self.chat_rows(feed, cx),
            _ => Vec::new(),
        };
        let browser_rows = match kind {
            Some(SourceKind::Browser(b)) => self.browser_rows(b, cx),
            _ => Vec::new(),
        };
        let alert_rows = match kind {
            Some(SourceKind::TwitchAlerts(style)) => self.alert_rows(style, cx),
            _ => Vec::new(),
        };
        let effect_rows = current.as_ref().map(|s| self.effect_rows(&s.kind, &s.effects, cx)).unwrap_or_default();
        let device_row = match kind {
            Some(SourceKind::Camera { device_id }) => Some(self.camera_row(device_id, cx)),
            Some(SourceKind::Display { display_id, show_cursor, uuid }) => {
                Some(self.screen_row(*display_id, uuid.as_deref(), *show_cursor, cx))
            }
            _ => None,
        };
        let app: &App = cx;
        v_flex()
            .gap_3()
            .child(row(tr("Nombre", "Name", "Nom", "Nome", "Название", "Name", "名前"), Input::new(&self.name), app))
            .children(device_row)
            .children(countdown_rows)
            .children(chat_rows)
            .children(alert_rows)
            .when_some(self.text.as_ref(), |el, text| {
                el.child(row(tr("Texto", "Text", "Texte", "Texto", "Текст", "Text", "テキスト"), Input::new(text), app))
            })
            .when(!is_countdown, |el| {
                el.when_some(self.font_size.as_ref(), |el, size| {
                    el.child(row(
                        tr(
                            "Tamaño (px)",
                            "Size (px)",
                            "Taille (px)",
                            "Tamanho (px)",
                            "Размер (px)",
                            "Größe (px)",
                            "サイズ（px）",
                        ),
                        Input::new(size),
                        app,
                    ))
                })
                .when_some(self.color.as_ref(), |el, color| el.child(color_row("Color", color, app)))
            })
            .when_some(self.path.as_ref(), |el, path| {
                el.child(row(
                    tr("Archivo", "File", "Fichier", "Arquivo", "Файл", "Datei", "ファイル"),
                    Input::new(path),
                    app,
                ))
            })
            .children(browser_rows)
            .when_some(video, |el, (looping, muted)| {
                el.child(row(
                    tr("Reproducción", "Playback", "Lecture", "Reprodução", "Воспроизведение", "Wiedergabe", "再生"),
                    h_flex()
                        .gap_4()
                        .child(
                            Switch::new("video-loop")
                                .small()
                                .label(tr(
                                    "Repetir en bucle",
                                    "Loop",
                                    "Lire en boucle",
                                    "Repetir em loop",
                                    "Повтор",
                                    "Schleife",
                                    "ループ",
                                ))
                                .checked(looping)
                                .on_change(cx.listener(move |this, on: &bool, _, cx| {
                                    let on = *on;
                                    this.update_video(cx, |looping, _| *looping = on);
                                })),
                        )
                        .child(
                            Switch::new("video-mute")
                                .small()
                                .label(tr(
                                    "Silenciar audio",
                                    "Mute audio",
                                    "Couper le son",
                                    "Silenciar áudio",
                                    "Без звука",
                                    "Ton aus",
                                    "音声をミュート",
                                ))
                                .checked(muted)
                                .on_change(cx.listener(move |this, on: &bool, _, cx| {
                                    let on = *on;
                                    this.update_video(cx, |_, muted| *muted = on);
                                })),
                        ),
                    app,
                ))
            })
            .child(row(
                tr("Posición", "Position", "Position", "Posição", "Положение", "Position", "位置"),
                h_flex().gap_2().child(Input::new(&self.rect[0]).prefix(div().text_xs().child("X"))).child(
                    Input::new(&self.rect[1]).prefix(div().text_xs().child("Y")),
                ),
                app,
            ))
            .child(row(
                tr("Tamaño", "Size", "Taille", "Tamanho", "Размер", "Größe", "サイズ"),
                h_flex()
                    .gap_2()
                    .child(
                        Input::new(&self.rect[2])
                            .prefix(div().text_xs().child(tr("An", "W", "L", "L", "Ш", "B", "幅"))),
                    )
                    .child(
                        Input::new(&self.rect[3])
                            .prefix(div().text_xs().child(tr("Al", "H", "H", "A", "В", "H", "高"))),
                    ),
                app,
            ))
            .when_some(self.crop.as_ref(), |el, [left, top, right, bottom]| {
                let muted = app.theme().muted_foreground;
                el.child(row(
                    tr(
                        "Recorte (px)",
                        "Crop (px)",
                        "Recadrage (px)",
                        "Corte (px)",
                        "Обрезка (px)",
                        "Zuschnitt (px)",
                        "切り抜き（px）",
                    ),
                    v_flex()
                        .gap_1()
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Input::new(left)
                                        .prefix(div().text_xs().child(tr("Izq", "L", "G", "E", "Л", "L", "左"))),
                                )
                                .child(
                                    Input::new(top)
                                        .prefix(div().text_xs().child(tr("Arr", "T", "H", "T", "В", "O", "上"))),
                                )
                                .child(
                                    Input::new(right)
                                        .prefix(div().text_xs().child(tr("Der", "R", "D", "D", "П", "R", "右"))),
                                )
                                .child(
                                    Input::new(bottom)
                                        .prefix(div().text_xs().child(tr("Abj", "B", "B", "B", "Н", "U", "下"))),
                                ),
                        )
                        .child(div().text_xs().text_color(muted).child(crop_hint))
                        .child(div().text_xs().text_color(muted).child(tr(
                            "En el preview: arrastra los tiradores laterales, o ⌥ + esquina.",
                            "In the preview: drag the side handles, or ⌥ + corner.",
                            "Dans l’aperçu : fais glisser les poignées latérales, ou ⌥ + coin.",
                            "Na prévia: arraste as alças laterais, ou ⌥ + canto.",
                            "В предпросмотре: тяните боковые маркеры или ⌥ + угол.",
                            "In der Vorschau: Ziehe die seitlichen Griffe oder ⌥ + Ecke.",
                            "プレビューで側面のハンドル、または ⌥ + 角をドラッグします。",
                        ))),
                    app,
                ))
            })
            .child(row(
                tr("Opacidad", "Opacity", "Opacité", "Opacidade", "Непрозрачность", "Deckkraft", "不透明度"),
                h_flex().gap_3().child(div().flex_1().child(Slider::new(&self.opacity))).child(
                    div().w(px(40.)).text_xs().child(trf!(
                        "{:.0} %",
                        "{:.0}%",
                        "{:.0} %",
                        "{:.0}%",
                        "{:.0}%",
                        "{:.0} %",
                        "{:.0}%",
                        opacity * 100.,
                    )),
                ),
                app,
            ))
            .children(effect_rows)
            .child(row(
                tr("Ajuste", "Arrange", "Disposition", "Ajuste", "Расположить", "Anordnen", "配置"),
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("fit")
                            .small()
                            .outline()
                            .label(tr(
                                "Ajustar al lienzo",
                                "Fit to canvas",
                                "Ajuster au canevas",
                                "Ajustar ao canvas",
                                "Вписать в холст",
                                "An Leinwand anpassen",
                                "キャンバスに合わせる",
                            ))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.main.update(cx, |m, cx| m.fit_to_canvas(id, cx)).ok();
                                this.reload_rect(window, cx);
                            })),
                    )
                    .child(
                        Button::new("center")
                            .small()
                            .outline()
                            .label(tr("Centrar", "Center", "Centrer", "Centralizar", "По центру", "Zentrieren", "中央"))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.main.update(cx, |m, cx| m.center_source(id, cx)).ok();
                                this.reload_rect(window, cx);
                            })),
                    )
                    .when(is_countdown, |el| {
                        el.child(
                            Button::new("actual-size")
                                .small()
                                .outline()
                                .label(tr(
                                    "Tamaño real",
                                    "Actual size",
                                    "Taille réelle",
                                    "Tamanho real",
                                    "Реальный размер",
                                    "Originalgröße",
                                    "実際のサイズ",
                                ))
                                .tooltip(tr(
                                    "Caja al tamaño de la letra (1:1), sin escalar",
                                    "Box at the font size (1:1), unscaled",
                                    "Boîte à la taille de la police (1:1), sans mise à l’échelle",
                                    "Caixa no tamanho da fonte (1:1), sem escala",
                                    "Рамка по размеру шрифта (1:1), без масштабирования",
                                    "Kasten in Schriftgröße (1:1), ohne Skalierung",
                                    "フォントサイズ通りの枠（1:1）、拡大縮小なし",
                                ))
                                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    this.main.update(cx, |m, cx| m.countdown_actual_size(id, cx)).ok();
                                    this.reload_rect(window, cx);
                                })),
                        )
                    })
                    .when(self.crop.is_some(), |el| {
                        el.child(
                            Button::new("reset-crop")
                                .small()
                                .outline()
                                .label(tr(
                                    "Quitar recorte",
                                    "Remove crop",
                                    "Retirer le recadrage",
                                    "Remover corte",
                                    "Убрать обрезку",
                                    "Zuschnitt entfernen",
                                    "切り抜きを解除",
                                ))
                                .disabled(!cropped)
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.reset_crop(window, cx))),
                        )
                    }),
                app,
            ))
    }
}

pub fn edit_source(m: &mut MainView, id: u64, window: &mut Window, cx: &mut Context<MainView>) {
    let main = cx.entity().downgrade();
    let Some(source) = m.source(id) else { return };
    let title = format!("{} · {}", source.kind.type_label(), source.name);
    let entity = cx.new(|cx| SourceEditor::new(m, id, source, main, window, cx));
    // Cacheado: la capa de diálogos se rehace con cada frame del preview.
    let body = cx.new(|_| super::measured::Measured::new(entity));
    window.open_dialog(cx, move |dialog, _, cx| {
        dialog
            .title(title.clone())
            .w(px(520.))
            .child(div().max_h(px(560.)).overflow_y_scrollbar().child(super::measured::Measured::element(&body, cx)))
            .footer(DialogFooter::new().child(DialogClose::new().trigger(|b: Button| {
                b.primary().label(tr("Hecho", "Done", "Terminé", "Concluído", "Готово", "Fertig", "完了"))
            })))
    });
}

#[cfg(test)]
mod tests {
    use super::{DisplayInfo, HashMap, label_screens};

    fn display(id: u32, width: u32, height: u32) -> DisplayInfo {
        DisplayInfo { id, uuid: String::new(), width, height }
    }

    #[test]
    fn screens_take_macos_names_and_number_duplicates() {
        let displays = [display(34, 1024, 600), display(4, 1920, 1080), display(5, 1920, 1080), display(9, 800, 600)];
        let names = HashMap::from([(34, "Elgato Prompter".to_string()), (4, "DELL P2419H".into()), (5, "DELL P2419H".into())]);
        let screens = label_screens(&displays, &names, 4);
        let titles: Vec<&str> = screens.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["Elgato Prompter", "DELL P2419H (1)", "DELL P2419H (2)", "Pantalla 4"]);
        assert_eq!(screens[1].detail, "1920×1080 puntos · principal");
        assert_eq!(screens[0].detail, "1024×600 puntos");
    }
}

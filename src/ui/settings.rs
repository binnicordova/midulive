//! Ventana de ajustes: destinos de emisión, codificador, vídeo, audio y grabación.

use super::a11y::Hint as _;
use super::main_view::{MainView, on};
use super::palette;
use crate::i18n::{Locale, tr};
use crate::config::{
    AUDIO_BITRATES, Canvas, Destination, EncoderKind, FRAME_RATES, H264Profile, MouseAction, Platform, RESOLUTIONS,
    RateControl,
    RecordCodec, RecordQuality, VERTICAL_RESOLUTIONS, YouTubeClient,
};
use crate::engine::devices::{self, DeviceInfo};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::*;

struct DestInputs {
    id: u64,
    name: Entity<InputState>,
    server: Entity<InputState>,
    key: Entity<InputState>,
}

pub struct SettingsView {
    main: Entity<MainView>,
    tab: usize,
    dests: Vec<DestInputs>,
    bitrate: Entity<InputState>,
    vertical_bitrate: Entity<InputState>,
    record_dir: Entity<InputState>,
    /// Cliente OAuth de YouTube: Client ID y secreto.
    youtube_client: [Entity<InputState>; 2],
    /// Idioma de los textos de ejemplo de los campos (se puede cambiar con Ajustes abierto).
    locale: Locale,
    _subs: Vec<Subscription>,
}

pub fn open(m: &mut MainView, window: &mut Window, cx: &mut Context<MainView>) {
    open_tab(m, 0, window, cx);
}

pub fn open_tab(m: &mut MainView, tab: usize, window: &mut Window, cx: &mut Context<MainView>) {
    if window.has_active_dialog(cx) {
        return;
    }
    let main = cx.entity();
    let config = m.config.clone();
    let twitch = m.twitch.clone();
    let youtube = m.youtube.clone();
    let live = m.live_signal.clone();
    let view = cx.new(|cx| {
        let mut view = SettingsView::new(main, twitch, youtube, live, &config, window, cx);
        view.tab = tab.min(TAB_COUNT - 1);
        view
    });
    // La capa del diálogo se reconstruye con cada frame de la ventana (el preview
    // pinta 30-60 por segundo): pestañas y cuerpo van cacheados y sólo se rehacen al cambiar.
    let tabs = cx.new(|cx| SettingsTabs { _sub: cx.observe(&view, |_, _, cx| cx.notify()), view: view.clone() });
    let tabs = cx.new(|_| super::measured::Measured::new(tabs));
    window.open_dialog(cx, move |dialog, _, cx| {
        dialog
            .title(tr("Ajustes", "Settings", "Réglages", "Ajustes", "Настройки", "Einstellungen", "設定"))
            .w(px(780.))
            .child(
                v_flex()
                    .gap_3()
                    .child(super::measured::Measured::element(&tabs, cx))
                    .child(AnyView::from(view.clone()).cached(StyleRefinement::default().w_full().h(px(BODY_HEIGHT)))),
            )
            .footer(DialogFooter::new().child(DialogClose::new().trigger(|b: Button| {
                b.primary().label(tr("Hecho", "Done", "Terminé", "Concluído", "Готово", "Fertig", "完了"))
            })))
    });
}

/// Pestañas de Ajustes (cacheadas aparte del cuerpo).
struct SettingsTabs {
    view: Entity<SettingsView>,
    _sub: Subscription,
}

impl Render for SettingsTabs {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = self.view.clone();
        TabBar::new("settings-tabs")
            .segmented()
            .selected_index(self.view.read(cx).tab)
            .children(tabs().map(|label| Tab::new().label(label)))
            .on_click(move |ix: &usize, _, cx| {
                view.update(cx, |this, cx| {
                    this.tab = *ix;
                    cx.notify();
                });
            })
    }
}

/// Pestañas de Ajustes, en el idioma actual.
fn tabs() -> [&'static str; 6] {
    [
        tr("Emisión", "Stream", "Diffusion", "Transmissão", "Трансляция", "Stream", "配信"),
        tr("Salida", "Output", "Sortie", "Saída", "Вывод", "Ausgabe", "出力"),
        tr("Vídeo", "Video", "Vidéo", "Vídeo", "Видео", "Video", "動画"),
        tr("Audio", "Audio", "Audio", "Áudio", "Звук", "Audio", "オーディオ"),
        tr("Grabación", "Recording", "Enregistrement", "Gravação", "Запись", "Aufnahme", "録画"),
        tr("General", "General", "Général", "Geral", "Основные", "Allgemein", "一般"),
    ]
}
const TAB_COUNT: usize = 6;
const BODY_HEIGHT: f32 = 470.;

impl SettingsView {
    fn new(
        main: Entity<MainView>,
        twitch: Entity<super::twitch::Twitch>,
        youtube: Entity<super::youtube::YouTube>,
        live: Entity<super::main_view::Ticker>,
        config: &crate::config::Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut subs = vec![
            // Al conectar Twitch la clave cambia fuera de este formulario: se refleja aquí.
            cx.observe_in(&main, window, |this: &mut Self, main, window, cx| {
                this.sync_dest_inputs(&main, window, cx);
                this.sync_placeholders(window, cx);
                cx.notify();
            }),
            cx.observe(&twitch, |_, _, cx| cx.notify()),
            cx.observe(&youtube, |_, _, cx| cx.notify()),
            // Estado de Enhanced Broadcasting durante el directo.
            cx.observe(&live, |_, _, cx| cx.notify()),
            // Al cerrar Ajustes deja de esperar el botón del ratón que se iba a asignar.
            cx.on_release(|this: &mut Self, cx| {
                this.main.update(cx, |m, cx| {
                    if m.mouse_learning {
                        m.learn_mouse_button(false, cx);
                    }
                })
            }),
        ];
        let bitrate = cx.new(|cx| {
            InputState::new(window, cx).default_value(config.output.video_bitrate_kbps.to_string()).placeholder("6000")
        });
        subs.push(cx.subscribe(&bitrate, |this: &mut Self, state, ev: &InputEvent, cx| {
            if !matches!(ev, InputEvent::Change) {
                return;
            }
            if let Ok(kbps) = state.read(cx).value().trim().parse::<u32>() {
                if (200..=100_000).contains(&kbps) {
                    this.main.update(cx, |m, cx| {
                        m.config.output.video_bitrate_kbps = kbps;
                        m.settings_changed(cx);
                    });
                }
            }
        }));
        let vertical_bitrate = cx.new(|cx| {
            InputState::new(window, cx).default_value(config.vertical.bitrate_kbps.to_string()).placeholder("6000")
        });
        subs.push(cx.subscribe(&vertical_bitrate, |this: &mut Self, state, ev: &InputEvent, cx| {
            if !matches!(ev, InputEvent::Change) {
                return;
            }
            if let Ok(kbps) = state.read(cx).value().trim().parse::<u32>()
                && (200..=100_000).contains(&kbps)
            {
                this.main.update(cx, |m, cx| {
                    m.config.vertical.bitrate_kbps = kbps;
                    m.settings_changed(cx);
                });
            }
        }));
        let record_dir = cx.new(|cx| InputState::new(window, cx).default_value(config.output.record_dir.clone()));
        subs.push(cx.subscribe(&record_dir, |this: &mut Self, state, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                let dir = state.read(cx).value().trim().to_string();
                if !dir.is_empty() {
                    this.main.update(cx, |m, cx| {
                        m.config.output.record_dir = dir;
                        m.settings_changed(cx);
                    });
                }
            }
        }));
        let saved = &config.youtube_client;
        let set_id: fn(&mut YouTubeClient, String) = |c, v| c.id = v;
        let set_secret: fn(&mut YouTubeClient, String) = |c, v| c.secret = v;
        let [id_placeholder, secret_placeholder] = youtube_client_placeholders();
        let youtube_client = [
            (&saved.id, id_placeholder, false, set_id),
            (&saved.secret, secret_placeholder, true, set_secret),
        ]
        .map(|(value, placeholder, masked, set)| {
            let state =
                cx.new(|cx| InputState::new(window, cx).default_value(value.clone()).placeholder(placeholder).masked(masked));
            subs.push(cx.subscribe(&state, move |this: &mut Self, state, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let value = state.read(cx).value().trim().to_string();
                    this.main.update(cx, |m, cx| {
                        set(&mut m.config.youtube_client, value);
                        m.settings_changed(cx);
                    });
                }
            }));
            state
        });
        let mut this = Self {
            main,
            tab: 0,
            dests: Vec::new(),
            bitrate,
            vertical_bitrate,
            record_dir,
            youtube_client,
            locale: crate::i18n::locale(),
            _subs: subs,
        };
        for dest in &config.destinations {
            this.add_dest_inputs(dest, window, cx);
        }
        this
    }

    fn add_dest_inputs(&mut self, dest: &Destination, window: &mut Window, cx: &mut Context<Self>) {
        let id = dest.id;
        let mut field = |value: &str,
                         placeholder: &'static str,
                         masked: bool,
                         set: fn(&mut Destination, String),
                         cx: &mut Context<Self>| {
            let state = cx.new(|cx| {
                InputState::new(window, cx).default_value(value.to_string()).placeholder(placeholder).masked(masked)
            });
            self._subs.push(cx.subscribe(&state, move |this: &mut Self, state, ev: &InputEvent, cx| {
                if !matches!(ev, InputEvent::Change) {
                    return;
                }
                let value = state.read(cx).value().trim().to_string();
                this.main.update(cx, |m, cx| {
                    if let Some(dest) = m.config.destinations.iter_mut().find(|d| d.id == id) {
                        set(dest, value);
                        // Un destino sin clave o servidor no puede quedar activo.
                        if !dest.is_configured() {
                            dest.enabled = false;
                        }
                        m.settings_changed(cx);
                    }
                });
            }));
            state
        };
        let [name_placeholder, server_placeholder, key_placeholder] = dest_placeholders();
        let name = field(&dest.name, name_placeholder, false, |d, v| d.name = if v.is_empty() { d.platform.label().into() } else { v }, cx);
        let server = field(&dest.server, server_placeholder, false, |d, v| d.server = v, cx);
        let key = field(&dest.key, key_placeholder, true, |d, v| d.key = v, cx);
        self.dests.push(DestInputs { id, name, server, key });
    }

    /// Pone en el idioma actual los textos de ejemplo de los campos.
    fn sync_placeholders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let locale = crate::i18n::locale();
        if locale == self.locale {
            return;
        }
        self.locale = locale;
        let mut set = |input: &Entity<InputState>, text: &'static str| {
            input.update(cx, |s, cx| s.set_placeholder(text, window, cx));
        };
        for dest in &self.dests {
            for (input, text) in [&dest.name, &dest.server, &dest.key].into_iter().zip(dest_placeholders()) {
                set(input, text);
            }
        }
        for (input, text) in self.youtube_client.iter().zip(youtube_client_placeholders()) {
            set(input, text);
        }
    }

    /// Crea los campos de destinos nuevos y actualiza las claves o servidores cambiados desde fuera.
    fn sync_dest_inputs(&mut self, main: &Entity<MainView>, window: &mut Window, cx: &mut Context<Self>) {
        // Se llama con cada cambio de la app: sólo se copia lo que hay que tocar.
        let (mut missing, mut updates) = (Vec::new(), Vec::new());
        for dest in &main.read(cx).config.destinations {
            match self.dests.iter().find(|d| d.id == dest.id) {
                None => missing.push(dest.clone()),
                Some(inputs) => {
                    if inputs.server.read(cx).value().trim() != dest.server {
                        updates.push((inputs.server.clone(), dest.server.clone()));
                    }
                    if inputs.key.read(cx).value().trim() != dest.key {
                        updates.push((inputs.key.clone(), dest.key.clone()));
                    }
                }
            }
        }
        for dest in &missing {
            self.add_dest_inputs(dest, window, cx);
        }
        for (input, value) in updates {
            input.update(cx, |s, cx| s.set_value(value, window, cx));
        }
    }

    fn add_vertical(&mut self, platform: Platform, window: &mut Window, cx: &mut Context<Self>) {
        let dest = self.main.update(cx, |m, cx| {
            let dest = m.config.add_vertical_destination(platform);
            m.settings_changed(cx);
            dest
        });
        self.add_dest_inputs(&dest, window, cx);
    }

    fn add_custom(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dest = Destination::new(Platform::Custom);
        self.add_dest_inputs(&dest, window, cx);
        self.main.update(cx, |m, cx| {
            m.config.destinations.push(dest);
            m.settings_changed(cx);
        });
    }

    fn remove_dest(&mut self, id: u64, cx: &mut Context<Self>) {
        self.dests.retain(|d| d.id != id);
        self.main.update(cx, |m, cx| {
            m.config.destinations.retain(|d| d.id != id);
            m.settings_changed(cx);
        });
    }
}

/// Textos de ejemplo de los campos de un destino: nombre, servidor y clave.
fn dest_placeholders() -> [&'static str; 3] {
    [
        tr("Nombre", "Name", "Nom", "Nome", "Название", "Name", "名前"),
        tr(
            "rtmps://servidor/app",
            "rtmps://server/app",
            "rtmps://serveur/app",
            "rtmps://servidor/app",
            "rtmps://сервер/app",
            "rtmps://server/app",
            "rtmps://server/app",
        ),
        tr(
            "Clave de emisión",
            "Stream key",
            "Clé de flux",
            "Chave de transmissão",
            "Ключ трансляции",
            "Stream-Schlüssel",
            "ストリームキー",
        ),
    ]
}

/// Textos de ejemplo del cliente OAuth de YouTube: Client ID y secreto.
fn youtube_client_placeholders() -> [&'static str; 2] {
    [
        "Client ID (….apps.googleusercontent.com)",
        tr(
            "Secreto del cliente",
            "Client secret",
            "Secret client",
            "Segredo do cliente",
            "Секрет клиента",
            "Client-Secret",
            "クライアントシークレット",
        ),
    ]
}

/// Opciones del selector de micrófono: el predeterminado del sistema (con el
/// nombre del que es ahora), los conectados y, si el elegido no está conectado,
/// ese mismo marcado como tal para que se vea cuál era.
pub fn mic_choices(
    mics: &[DeviceInfo],
    default: Option<&DeviceInfo>,
    current: &Option<String>,
) -> Vec<(String, Option<String>)> {
    let default = match default {
        Some(d) => trf!(
            "Predeterminado del sistema ({})",
            "System default ({})",
            "Par défaut du système ({})",
            "Padrão do sistema ({})",
            "Системное по умолчанию ({})",
            "Systemstandard ({})",
            "システムのデフォルト（{}）",
            d.name,
        ),
        None => tr(
            "Predeterminado del sistema",
            "System default",
            "Par défaut du système",
            "Padrão do sistema",
            "Системное по умолчанию",
            "Systemstandard",
            "システムのデフォルト",
        )
        .into(),
    };
    let mut out = vec![(default, None)];
    out.extend(mics.iter().map(|d| (d.name.clone(), Some(d.id.clone()))));
    if !out.iter().any(|(_, id)| id == current) {
        let name = current.as_deref().and_then(devices::name_from_unique_id).unwrap_or_else(|| {
            tr("Micrófono", "Microphone", "Micro", "Microfone", "Микрофон", "Mikrofon", "マイク").into()
        });
        out.push((
            trf!(
                "{name} (no conectado)",
                "{name} (not connected)",
                "{name} (non connecté)",
                "{name} (não conectado)",
                "{name} (не подключено)",
                "{name} (nicht verbunden)",
                "{name}（未接続）",
            ),
            current.clone(),
        ));
    }
    out
}

/// Selector desplegable de una opción entre varias.
fn choice<T: Clone + PartialEq + 'static>(
    id: impl Into<ElementId>,
    main: &Entity<MainView>,
    options: Vec<(String, T)>,
    current: T,
    disabled: bool,
    apply: fn(&mut MainView, T, &mut Context<MainView>),
) -> AnyElement {
    let label = options.iter().find(|(_, v)| *v == current).map(|(l, _)| l.clone()).unwrap_or_else(|| "—".into());
    let button = Button::new(id).outline().small().label(label).dropdown_caret(true);
    if disabled {
        return button.disabled(true).into_any_element();
    }
    let weak = main.downgrade();
    button
        .dropdown_menu(move |mut menu, _, _| {
            for (label, value) in options.iter().cloned() {
                let weak = weak.clone();
                let checked = value == current;
                menu = menu.item(PopupMenuItem::new(label).checked(checked).on_click(move |_, _, cx| {
                    weak.update(cx, |m, cx| apply(m, value.clone(), cx)).ok();
                }));
            }
            menu
        })
        .into_any_element()
}

fn field(label: &'static str, hint: Option<&'static str>, control: impl IntoElement, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    super::a11y::group(label, hint)
        .flex()
        .flex_row()
        .items_start()
        .gap_4()
        .py_1p5()
        .child(
            v_flex()
                .w(px(210.))
                .flex_none()
                .child(div().text_sm().child(label))
                .when_some(hint, |el, hint| el.child(div().text_xs().text_color(theme.muted_foreground).child(hint))),
        )
        .child(div().flex_1().min_w_0().child(control))
}

#[derive(Clone, Copy)]
enum TwitchOption {
    Enhanced,
    DualFormat,
    TestMode,
}

/// Cambia una opción de Twitch del destino `id`.
fn set_twitch(main: &Entity<MainView>, id: u64, option: TwitchOption) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    on(main, move |m: &mut MainView, on: &bool, _, cx| {
        if let Some(d) = m.config.destinations.iter_mut().find(|d| d.id == id) {
            match option {
                TwitchOption::Enhanced => d.enhanced = *on,
                TwitchOption::DualFormat => d.enhanced_vertical = *on,
                TwitchOption::TestMode => d.bandwidth_test = *on,
            }
            m.settings_changed(cx);
        }
    })
}

/// Opciones propias de Twitch: Enhanced Broadcasting (con Dual Format y su
/// estado en directo) y el modo prueba.
fn twitch_block(ix: usize, dest: &Destination, main: &Entity<MainView>, m: &MainView, cx: &App) -> Div {
    use crate::engine::enhanced::EnhancedState;
    let theme = cx.theme();
    let main = main.clone();
    let id = dest.id;
    let vertical_on = m.config.vertical.enabled;
    let status =
        (dest.enhanced && m.stats.streaming).then(|| m.stats.enhanced.clone()).flatten().map(|state| match state {
            EnhancedState::Preparing => (
                tr(
                    "Pidiendo las calidades a Twitch…",
                    "Requesting qualities from Twitch…",
                    "Demande des qualités à Twitch…",
                    "Pedindo as qualidades à Twitch…",
                    "Запрашиваем у Twitch варианты качества…",
                    "Frage Qualitäten bei Twitch an…",
                    "Twitch に画質を要求中…",
                )
                .to_string(),
                theme.muted_foreground,
            ),
            EnhancedState::Active { summary, warning } => (
                match warning {
                    Some(w) => trf!(
                        "En directo: {summary}. Aviso de Twitch: {w}",
                        "Live: {summary}. Twitch warning: {w}",
                        "En direct : {summary}. Avertissement de Twitch : {w}",
                        "Ao vivo: {summary}. Aviso da Twitch: {w}",
                        "В эфире: {summary}. Предупреждение Twitch: {w}",
                        "Live: {summary}. Twitch-Warnung: {w}",
                        "配信中: {summary}。Twitch の警告: {w}",
                    ),
                    None => {
                        trf!(
                            "En directo: {summary}",
                            "Live: {summary}",
                            "En direct : {summary}",
                            "Ao vivo: {summary}",
                            "В эфире: {summary}",
                            "Live: {summary}",
                            "配信中: {summary}",
                        )
                    }
                },
                palette::ok(),
            ),
            EnhancedState::Fallback(reason) => (
                trf!(
                    "No disponible ({reason}). Twitch recibe la emisión normal.",
                    "Unavailable ({reason}). Twitch gets the regular stream.",
                    "Indisponible ({reason}). Twitch reçoit le stream normal.",
                    "Indisponível ({reason}). A Twitch recebe a transmissão normal.",
                    "Недоступно ({reason}). Twitch получает обычную трансляцию.",
                    "Nicht verfügbar ({reason}). Twitch bekommt den normalen Stream.",
                    "利用できません（{reason}）。Twitch には通常の配信が届きます。",
                ),
                palette::warn(),
            ),
        });
    let hint = |text: &'static str| div().text_xs().text_color(theme.muted_foreground).child(text);
    v_flex()
        .gap_1p5()
        .pt_1()
        .child(
            h_flex()
                .gap_2()
                .child(div().flex_1().text_sm().child("Enhanced Broadcasting"))
                .child(Switch::new(("enhanced", ix)).small().checked(dest.enhanced).on_change(set_twitch(&main, id, TwitchOption::Enhanced))),
        )
        .child(hint(tr(
            "Midulive codifica aquí las calidades que pide Twitch (en el Media Engine, sin CPU) y las envía juntas: \
             tus espectadores eligen calidad sin depender de la transcodificación de Twitch.",
            "Midulive encodes the qualities Twitch asks for here (on the Media Engine, no CPU) and sends them \
             together: your viewers pick a quality without relying on Twitch transcoding.",
            "Midulive encode ici les qualités demandées par Twitch (sur le Media Engine, sans CPU) et les envoie ensemble : tes spectateurs choisissent une qualité sans dépendre du transcodage de Twitch.",
            "O Midulive codifica aqui as qualidades que a Twitch pede (no Media Engine, sem CPU) e as envia juntas: seus espectadores escolhem a qualidade sem depender da transcodificação da Twitch.",
            "Midulive кодирует здесь варианты качества, которые просит Twitch (на Media Engine, без CPU), и отправляет их вместе: зрители выбирают качество, не завися от транскодирования Twitch.",
            "Midulive encodiert hier die Qualitäten, die Twitch anfordert (auf der Media Engine, ohne CPU), und sendet sie zusammen: Deine Zuschauer wählen eine Qualität, ohne auf das Transcoding von Twitch angewiesen zu sein.",
            "Midulive は Twitch が求める画質をここで（Media Engine で、CPU を使わずに）エンコードしてまとめて送ります。視聴者は Twitch のトランスコードに頼らず画質を選べます。",
        )))
        .when(dest.enhanced, |el| {
            el.child(
                h_flex()
                    .gap_2()
                    .pt_1()
                    .child(div().flex_1().text_sm().child(tr(
                        "Dual Format: también en vertical",
                        "Dual Format: vertical too",
                        "Dual Format : aussi en vertical",
                        "Dual Format: também na vertical",
                        "Dual Format: ещё и вертикальный",
                        "Dual Format: auch vertikal",
                        "Dual Format: 縦型も",
                    )))
                    .child(
                        Switch::new(("enhanced-vertical", ix))
                            .small()
                            .checked(dest.enhanced_vertical && vertical_on)
                            .disabled(!vertical_on)
                            .on_change(set_twitch(&main, id, TwitchOption::DualFormat)),
                    ),
            )
            .child(hint(if vertical_on {
                tr(
                    "Envía también el lienzo vertical: Twitch lo muestra a quien ve el directo en el móvil.",
                    "Also sends the vertical canvas: Twitch shows it to viewers watching on mobile.",
                    "Envoie aussi le canevas vertical : Twitch le montre aux spectateurs sur mobile.",
                    "Envia também o canvas vertical: a Twitch mostra para quem assiste no celular.",
                    "Отправляет и вертикальный холст: Twitch показывает его зрителям с телефонов.",
                    "Sendet auch die vertikale Leinwand: Twitch zeigt sie Zuschauern auf dem Handy.",
                    "縦型キャンバスも送信します。Twitch はスマホの視聴者にそれを表示します。",
                )
            } else {
                tr(
                    "Activa el lienzo vertical en Ajustes → Vídeo para enviarlo también.",
                    "Turn on the vertical canvas in Settings → Video to send it too.",
                    "Active le canevas vertical dans Réglages → Vidéo pour l’envoyer aussi.",
                    "Ative o canvas vertical em Ajustes → Vídeo para enviá-lo também.",
                    "Включите вертикальный холст в Настройки → Видео, чтобы отправлять и его.",
                    "Aktiviere die vertikale Leinwand unter Einstellungen → Video, um sie auch zu senden.",
                    "縦型も送るには、設定 → ビデオ で縦型キャンバスをオンにしてください。",
                )
            }))
        })
        .when(dest.enhanced && vertical_on && dest.canvas == Canvas::Vertical, |el| {
            el.child(hint(tr(
                "Sólo funciona con Twitch en el lienzo principal; en el vertical emite como siempre.",
                "Only works with Twitch on the main canvas; on the vertical one it streams as usual.",
                "Fonctionne uniquement avec Twitch sur le canevas principal ; sur le vertical, la diffusion reste normale.",
                "Só funciona com a Twitch no canvas principal; no vertical transmite como sempre.",
                "Работает только с Twitch на основном холсте; на вертикальном транслирует как обычно.",
                "Funktioniert nur mit Twitch auf der Hauptleinwand; auf der vertikalen wird wie gewohnt gestreamt.",
                "メインキャンバスの Twitch でのみ動作します。縦型では通常どおり配信します。",
            )))
        })
        .when(dest.enhanced && m.engine.is_streaming() && status.is_none(), |el| {
            el.child(hint(tr(
                "Se aplicará en la próxima emisión.",
                "Applies from the next stream.",
                "S’applique à partir de la prochaine diffusion.",
                "Vale a partir da próxima transmissão.",
                "Применится со следующей трансляции.",
                "Gilt ab dem nächsten Stream.",
                "次の配信から適用されます。",
            )))
        })
        .when_some(status, |el, (text, color)| el.child(div().text_xs().text_color(color).child(text)))
        .child(
            h_flex()
                .gap_2()
                .pt_2()
                .child(div().flex_1().text_sm().child(tr(
                    "Modo prueba: no sale en directo",
                    "Test mode: doesn't go live",
                    "Mode test : pas de direct",
                    "Modo de teste: não entra ao vivo",
                    "Тестовый режим: не выходит в эфир",
                    "Testmodus: geht nicht live",
                    "テストモード: 公開配信しません",
                )))
                .child(
                    Switch::new(("twitch-test", ix))
                        .small()
                        .checked(dest.bandwidth_test)
                        .on_change(set_twitch(&main, id, TwitchOption::TestMode)),
                ),
        )
        .child(hint(tr(
            "Twitch recibe la emisión pero no la publica ni avisa a tus seguidores (bandwidthtest). \
             Sirve para probar la conexión y Enhanced Broadcasting.",
            "Twitch receives the stream but doesn't publish it or notify your followers (bandwidthtest). \
             Useful for testing the connection and Enhanced Broadcasting.",
            "Twitch reçoit le stream mais ne le publie pas et ne prévient pas tes followers (bandwidthtest). Utile pour tester la connexion et Enhanced Broadcasting.",
            "A Twitch recebe a transmissão, mas não publica nem avisa seus seguidores (bandwidthtest). Serve para testar a conexão e o Enhanced Broadcasting.",
            "Twitch получает трансляцию, но не публикует её и не уведомляет фолловеров (bandwidthtest). Полезно, чтобы проверить соединение и Enhanced Broadcasting.",
            "Twitch empfängt den Stream, veröffentlicht ihn aber nicht und benachrichtigt deine Follower nicht (bandwidthtest). Praktisch, um die Verbindung und Enhanced Broadcasting zu testen.",
            "Twitch は配信を受け取りますが、公開もフォロワーへの通知もしません（bandwidthtest）。接続や Enhanced Broadcasting のテストに便利です。",
        )))
        .when(dest.bandwidth_test, |el| {
            el.child(
                h_flex().child(
                    Button::new(("twitch-inspector", ix))
                        .xsmall()
                        .ghost()
                        .icon(IconName::ExternalLink)
                        .label(tr(
                            "Ver la prueba en Twitch Inspector",
                            "View the test in Twitch Inspector",
                            "Voir le test dans Twitch Inspector",
                            "Ver o teste no Twitch Inspector",
                            "Посмотреть тест в Twitch Inspector",
                            "Test im Twitch Inspector ansehen",
                            "Twitch Inspector でテストを見る",
                        ))
                        .on_click(|_, _, cx| cx.open_url("https://inspector.twitch.tv")),
                ),
            )
        })
}

fn notice(text: &'static str, cx: &App) -> Div {
    div()
        .px_3()
        .py_2()
        .rounded(cx.theme().radius)
        .bg(palette::warn().opacity(0.12))
        .text_color(palette::warn())
        .text_xs()
        .child(text)
}

impl SettingsView {
    fn stream_tab(&self, cx: &mut Context<Self>) -> Div {
        let main = self.main.clone();
        let m = main.read(cx);
        let auto_reconnect = m.config.output.auto_reconnect;
        let dests: Vec<Destination> = m.config.destinations.clone();
        let twitch = m.twitch.clone();
        let youtube = m.youtube.clone();
        let twitch_connected = m.config.twitch.is_some();
        let first_twitch = m.config.primary_destination(Platform::Twitch).map(|d| d.id);
        let first_youtube = m.config.primary_destination(Platform::YouTube).map(|d| d.id);
        let has_youtube_vertical = dests.iter().any(|d| d.platform == Platform::YouTube && Some(d.id) != first_youtube);
        let theme = cx.theme().clone();
        let vertical_on = m.config.vertical.enabled;
        let cards = dests.iter().enumerate().filter_map(|(ix, dest)| {
            let inputs = self.dests.iter().find(|d| d.id == dest.id)?;
            let id = dest.id;
            let custom = dest.platform == Platform::Custom;
            // Las cuentas se vinculan al destino principal de su plataforma.
            let linked = first_twitch == Some(id);
            let linked_youtube = first_youtube == Some(id);
            // Señal extra de una plataforma (p. ej. YouTube vertical): con nombre propio y se puede borrar.
            let extra = !custom && Some(id) != m.config.primary_destination(dest.platform).map(|d| d.id);
            let named = custom || extra;
            // En YouTube la clave elige el directo programado: se puede cambiar siempre.
            let key_from_account = linked && twitch_connected;
            Some(
                v_flex()
                    .gap_2()
                    .p_3()
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(theme.border)
                    .bg(palette::panel())
                    .child(
                        h_flex()
                            .gap_2()
                            .child(super::platform_logo(dest.platform, theme.muted_foreground))
                            .child(div().text_sm().font_semibold().child(if extra { dest.name.clone() } else { dest.platform.label().to_string() }))
                            .child(div().flex_1())
                            .when(!dest.is_configured(), |el| {
                                el.child(div().text_xs().text_color(theme.muted_foreground).child(tr(
                                    "Sin configurar",
                                    "Not set up",
                                    "Non configuré",
                                    "Não configurado",
                                    "Не настроено",
                                    "Nicht eingerichtet",
                                    "未設定",
                                )))
                            })
                            .child(
                                Switch::new(("settings-dest", ix))
                                    .small()
                                    .hint(trf!(
                                        "Emitir en {}",
                                        "Stream to {}",
                                        "Diffuser sur {}",
                                        "Transmitir para {}",
                                        "Транслировать в {}",
                                        "Zu {} streamen",
                                        "{} に配信",
                                        dest.name,
                                    ))
                                    .checked(dest.enabled)
                                    .disabled(!dest.is_configured())
                                    .on_change(on(&main, move |m, on: &bool, window, cx| {
                                        m.set_destination_enabled(id, *on, window, cx)
                                    })),
                            )
                            .when(named, |el| {
                                el.child(
                                    Button::new(("settings-dest-del", ix))
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Delete)
                                        .hint(tr(
                                            "Eliminar destino",
                                            "Remove destination",
                                            "Supprimer la destination",
                                            "Remover destino",
                                            "Удалить назначение",
                                            "Ziel entfernen",
                                            "配信先を削除",
                                        ))
                                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.remove_dest(id, cx))),
                                )
                            }),
                    )
                    .when(linked, |el| el.child(super::twitch::settings_block(&twitch, &main, cx)))
                    .when(dest.platform == Platform::Twitch && !extra, |el| {
                        el.child(twitch_block(ix, dest, &main, m, cx))
                    })
                    .when(linked_youtube && youtube.read(cx).asks_client(), |el| {
                        let [id, secret] = &self.youtube_client;
                        el.child(div().debug_selector(|| "youtube-client-id".into()).child(Input::new(id).small()))
                            .child(Input::new(secret).small().mask_toggle())
                    })
                    .when(linked_youtube, |el| el.child(super::youtube::settings_block(&youtube, &main, cx)))
                    .when(vertical_on, |el| {
                        let current = dest.canvas;
                        let weak = main.downgrade();
                        el.child(
                            h_flex()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(tr(
                                            "Lienzo",
                                            "Canvas",
                                            "Canevas",
                                            "Canvas",
                                            "Холст",
                                            "Leinwand",
                                            "キャンバス",
                                        )),
                                )
                                .child(
                                    Button::new(("settings-dest-canvas", ix))
                                        .outline()
                                        .xsmall()
                                        .label(current.label())
                                        .dropdown_caret(true)
                                        .dropdown_menu(move |mut menu, _, _| {
                                            for canvas in Canvas::ALL {
                                                let weak = weak.clone();
                                                menu = menu.item(
                                                    PopupMenuItem::new(canvas.label())
                                                        .checked(canvas == current)
                                                        .on_click(move |_, _, cx| {
                                                            weak.update(cx, |m, cx| {
                                                                if let Some(d) = m.config.destinations.iter_mut().find(|d| d.id == id) {
                                                                    d.canvas = canvas;
                                                                    m.settings_changed(cx);
                                                                }
                                                            })
                                                            .ok();
                                                        }),
                                                );
                                            }
                                            menu
                                        }),
                                ),
                        )
                    })
                    .when(dest.needs_vertical() && !vertical_on, |el| {
                        el.child(div().text_xs().text_color(theme.muted_foreground).child(tr(
                            "Emite el lienzo vertical: al activar este destino se activa también el lienzo.",
                            "Streams the vertical canvas: turning on this destination turns on the canvas too.",
                            "Diffuse le canevas vertical : activer cette destination active aussi le canevas.",
                            "Transmite o canvas vertical: ativar este destino também ativa o canvas.",
                            "Транслирует вертикальный холст: при включении этого назначения включается и холст.",
                            "Streamt die vertikale Leinwand: Wenn du dieses Ziel aktivierst, wird auch die Leinwand aktiviert.",
                            "縦型キャンバスを配信します。この配信先をオンにするとキャンバスもオンになります。",
                        )))
                    })
                    .when(named, |el| el.child(Input::new(&inputs.name).small()))
                    .child(Input::new(&inputs.server).small())
                    .when(!key_from_account, |el| el.child(Input::new(&inputs.key).small().mask_toggle()))
                    .child(div().text_xs().text_color(theme.muted_foreground).child(dest.platform.hint())),
            )
        });
        v_flex()
            .gap_3()
            .children(cards)
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("add-custom")
                            .outline()
                            .small()
                            .icon(IconName::Plus)
                            .label(tr(
                                "Añadir RTMP personalizado",
                                "Add custom RTMP",
                                "Ajouter un RTMP personnalisé",
                                "Adicionar RTMP personalizado",
                                "Добавить свой RTMP",
                                "Eigenes RTMP hinzufügen",
                                "カスタム RTMP を追加",
                            ))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.add_custom(window, cx))),
                    )
                    .when(!has_youtube_vertical, |el| {
                        el.child(
                            Button::new("add-youtube-vertical")
                                .outline()
                                .small()
                                .icon(IconName::Plus)
                                .label(tr(
                                    "Añadir YouTube vertical",
                                    "Add YouTube vertical",
                                    "Ajouter YouTube vertical",
                                    "Adicionar YouTube vertical",
                                    "Добавить вертикальный YouTube",
                                    "YouTube vertikal hinzufügen",
                                    "YouTube 縦型を追加",
                                ))
                                .tooltip(tr(
                                    "Un segundo directo en YouTube, con otra clave, que recibe el lienzo vertical",
                                    "A second YouTube stream, with its own key, that gets the vertical canvas",
                                    "Un second stream YouTube, avec sa propre clé, qui reçoit le canevas vertical",
                                    "Uma segunda transmissão no YouTube, com outra chave, que recebe o canvas vertical",
                                    "Вторая трансляция YouTube со своим ключом, получающая вертикальный холст",
                                    "Ein zweiter YouTube-Stream mit eigenem Schlüssel, der die vertikale Leinwand bekommt",
                                    "独自のキーで縦型キャンバスを受け取る 2 本目の YouTube 配信",
                                ))
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                    this.add_vertical(Platform::YouTube, window, cx)
                                })),
                        )
                    }),
            )
            .child(field(
                tr(
                    "Reconexión automática",
                    "Auto reconnect",
                    "Reconnexion automatique",
                    "Reconexão automática",
                    "Автопереподключение",
                    "Automatisch neu verbinden",
                    "自動再接続",
                ),
                Some(tr(
                    "Si un destino se cae, se reintenta sin detener los demás.",
                    "If a destination drops, it retries without stopping the others.",
                    "Si une destination décroche, elle réessaie sans arrêter les autres.",
                    "Se um destino cair, ele tenta de novo sem parar os outros.",
                    "Если назначение отваливается, оно переподключается, не останавливая остальные.",
                    "Fällt ein Ziel aus, versucht es es erneut, ohne die anderen zu stoppen.",
                    "配信先が切れても、他を止めずに再試行します。",
                )),
                Switch::new("auto-reconnect").checked(auto_reconnect).on_change(on(&main, |m, on: &bool, _, cx| {
                    m.config.output.auto_reconnect = *on;
                    m.settings_changed(cx);
                })),
                cx,
            ))
            .child(div().text_xs().text_color(theme.muted_foreground).child(tr(
                "Las claves se guardan sólo en este Mac (archivo con permisos 600).",
                "Keys are stored only on this Mac (file with 600 permissions).",
                "Les clés sont stockées uniquement sur ce Mac (fichier avec permissions 600).",
                "As chaves ficam salvas só neste Mac (arquivo com permissões 600).",
                "Ключи хранятся только на этом Mac (файл с правами 600).",
                "Schlüssel werden nur auf diesem Mac gespeichert (Datei mit Rechten 600).",
                "キーはこの Mac にのみ保存されます（パーミッション 600 のファイル）。",
            )))
    }

    fn output_tab(&self, cx: &mut Context<Self>) -> Div {
        let main = &self.main;
        let m = main.read(cx);
        let out = m.config.output.clone();
        let live = m.is_live();
        let cx: &App = cx;
        v_flex()
            .when(live, |el| {
                el.child(notice(
                    tr(
                        "Hay una emisión o grabación en curso: los cambios se aplicarán en la siguiente.",
                        "A stream or recording is in progress: changes will apply to the next one.",
                        "Une diffusion ou un enregistrement est en cours : les changements s’appliqueront au prochain.",
                        "Há uma transmissão ou gravação em andamento: as mudanças valem para a próxima.",
                        "Идёт трансляция или запись: изменения применятся к следующей.",
                        "Ein Stream oder eine Aufnahme läuft: Änderungen gelten ab dem nächsten Mal.",
                        "配信または録画中です。変更は次回から適用されます。",
                    ),
                    cx,
                ))
            })
            .child(field(
                tr(
                    "Codificador de vídeo",
                    "Video encoder",
                    "Encodeur vidéo",
                    "Codificador de vídeo",
                    "Видеокодировщик",
                    "Video-Encoder",
                    "ビデオエンコーダー",
                ),
                Some(tr(
                    "Hardware = mínimo uso de CPU. HEVC sólo en plataformas con Enhanced RTMP (YouTube).",
                    "Hardware = minimal CPU use. HEVC only on platforms with Enhanced RTMP (YouTube).",
                    "Matériel = CPU minimal. HEVC uniquement sur les plateformes avec Enhanced RTMP (YouTube).",
                    "Hardware = uso mínimo de CPU. HEVC só em plataformas com Enhanced RTMP (YouTube).",
                    "Аппаратный = минимум нагрузки на CPU. HEVC только на платформах с Enhanced RTMP (YouTube).",
                    "Hardware = minimale CPU-Last. HEVC nur auf Plattformen mit Enhanced RTMP (YouTube).",
                    "ハードウェア = CPU 負荷が最小。HEVC は Enhanced RTMP 対応のプラットフォーム（YouTube）のみ。",
                )),
                choice(
                    "encoder",
                    main,
                    EncoderKind::ALL.iter().map(|e| (e.label().to_string(), *e)).collect(),
                    out.encoder,
                    false,
                    |m, v, cx| {
                        m.config.output.encoder = v;
                        m.settings_changed(cx);
                    },
                ),
                cx,
            ))
            .child(field(
                tr(
                    "Control de bitrate",
                    "Rate control",
                    "Contrôle du débit",
                    "Controle de bitrate",
                    "Управление битрейтом",
                    "Ratensteuerung",
                    "レート制御",
                ),
                Some(tr(
                    "CBR es lo que piden las plataformas de directo.",
                    "CBR is what streaming platforms ask for.",
                    "Le CBR est ce que demandent les plateformes de streaming.",
                    "CBR é o que as plataformas de transmissão pedem.",
                    "CBR — то, что требуют стриминговые платформы.",
                    "CBR ist das, was Streaming-Plattformen verlangen.",
                    "配信プラットフォームが求めるのは CBR です。",
                )),
                choice(
                    "rate-control",
                    main,
                    RateControl::ALL.iter().map(|e| (e.label().to_string(), *e)).collect(),
                    out.rate_control,
                    false,
                    |m, v, cx| {
                        m.config.output.rate_control = v;
                        m.settings_changed(cx);
                    },
                ),
                cx,
            ))
            .child(field(
                tr(
                    "Bitrate de vídeo (kbps)",
                    "Video bitrate (kbps)",
                    "Débit vidéo (kbps)",
                    "Bitrate de vídeo (kbps)",
                    "Битрейт видео (кбит/с)",
                    "Video-Bitrate (kbit/s)",
                    "ビデオビットレート（kbps）",
                ),
                Some("1080p30: 4500–6000 · 1080p60: 6000–9000 · 720p30: 2500–4000"),
                Input::new(&self.bitrate).small().w(px(140.)),
                cx,
            ))
            .child(field(
                tr(
                    "Perfil H.264",
                    "H.264 profile",
                    "Profil H.264",
                    "Perfil H.264",
                    "Профиль H.264",
                    "H.264-Profil",
                    "H.264 プロファイル",
                ),
                None,
                choice(
                    "profile",
                    main,
                    H264Profile::ALL.iter().map(|e| (e.label().to_string(), *e)).collect(),
                    out.profile,
                    out.encoder.is_hevc(),
                    |m, v, cx| {
                        m.config.output.profile = v;
                        m.settings_changed(cx);
                    },
                ),
                cx,
            ))
            .child(field(
                tr(
                    "Intervalo de keyframes",
                    "Keyframe interval",
                    "Intervalle des images clés",
                    "Intervalo de quadros-chave",
                    "Интервал ключевых кадров",
                    "Keyframe-Intervall",
                    "キーフレーム間隔",
                ),
                Some(tr(
                    "2 s es el valor recomendado por Twitch, YouTube y Kick.",
                    "2 s is the value Twitch, YouTube and Kick recommend.",
                    "2 s est la valeur recommandée par Twitch, YouTube et Kick.",
                    "2 s é o valor recomendado pela Twitch, YouTube e Kick.",
                    "2 с — значение, которое рекомендуют Twitch, YouTube и Kick.",
                    "2 s ist der Wert, den Twitch, YouTube und Kick empfehlen.",
                    "Twitch・YouTube・Kick が推奨するのは 2 秒です。",
                )),
                choice(
                    "keyframe",
                    main,
                    (1..=4u32).map(|s| (format!("{s} s"), s)).collect(),
                    out.keyframe_interval_sec,
                    false,
                    |m, v, cx| {
                        m.config.output.keyframe_interval_sec = v;
                        m.settings_changed(cx);
                    },
                ),
                cx,
            ))
            .child(field(
                tr(
                    "Bitrate dinámico",
                    "Dynamic bitrate",
                    "Débit dynamique",
                    "Bitrate dinâmico",
                    "Динамический битрейт",
                    "Dynamische Bitrate",
                    "動的ビットレート",
                ),
                Some(tr(
                    "Si un destino se satura, baja el bitrate de vídeo de su lienzo hasta que la red se recupera (y luego lo sube poco a poco).",
                    "If a destination gets congested, lowers its canvas's video bitrate until the network recovers (then raises it gradually).",
                    "Si une destination sature, baisse le débit vidéo de son canevas jusqu’à ce que le réseau se rétablisse (puis le remonte progressivement).",
                    "Se um destino congestionar, reduz o bitrate de vídeo do canvas dele até a rede se recuperar (e depois aumenta aos poucos).",
                    "Если назначение перегружено, снижает битрейт видео его холста, пока сеть не восстановится (затем постепенно поднимает).",
                    "Wird ein Ziel überlastet, senkt es die Video-Bitrate seiner Leinwand, bis sich das Netz erholt (und hebt sie dann schrittweise an).",
                    "配信先が混雑すると、ネットワークが回復するまでそのキャンバスのビットレートを下げます（その後少しずつ戻します）。",
                )),
                Switch::new("dynamic-bitrate").checked(out.dynamic_bitrate).on_change(on(main, |m, on: &bool, _, cx| {
                    m.config.output.dynamic_bitrate = *on;
                    m.settings_changed(cx);
                })),
                cx,
            ))
            .child(field(
                tr(
                    "Bitrate de audio (AAC)",
                    "Audio bitrate (AAC)",
                    "Débit audio (AAC)",
                    "Bitrate de áudio (AAC)",
                    "Битрейт звука (AAC)",
                    "Audio-Bitrate (AAC)",
                    "オーディオビットレート（AAC）",
                ),
                None,
                choice(
                    "audio-bitrate",
                    main,
                    AUDIO_BITRATES.iter().map(|b| (format!("{b} kbps"), *b)).collect(),
                    out.audio_bitrate_kbps,
                    false,
                    |m, v, cx| {
                        m.config.output.audio_bitrate_kbps = v;
                        m.settings_changed(cx);
                    },
                ),
                cx,
            ))
    }

    fn video_tab(&self, cx: &mut Context<Self>) -> Div {
        let main = &self.main;
        let m = main.read(cx);
        let video = m.config.video.clone();
        let vertical = m.config.vertical.clone();
        let live = m.is_live();
        let cx: &App = cx;
        let mut vertical_resolutions: Vec<(String, (u32, u32))> =
            VERTICAL_RESOLUTIONS.iter().map(|(w, h, label)| (label.to_string(), (*w, *h))).collect();
        if !vertical_resolutions.iter().any(|(_, r)| *r == (vertical.width, vertical.height)) {
            vertical_resolutions.push((format!("{}×{}", vertical.width, vertical.height), (vertical.width, vertical.height)));
        }
        let mut resolutions: Vec<(String, (u32, u32))> =
            RESOLUTIONS.iter().map(|(w, h, label)| (label.to_string(), (*w, *h))).collect();
        if !resolutions.iter().any(|(_, r)| *r == (video.width, video.height)) {
            resolutions.push((format!("{}×{}", video.width, video.height), (video.width, video.height)));
        }
        v_flex()
            .when(live, |el| {
                el.child(notice(
                    tr(
                        "Detén la emisión y la grabación para cambiar la resolución o los fps.",
                        "Stop streaming and recording to change the resolution or fps.",
                        "Arrête la diffusion et l’enregistrement pour changer la résolution ou les fps.",
                        "Pare a transmissão e a gravação para mudar a resolução ou os fps.",
                        "Остановите трансляцию и запись, чтобы изменить разрешение или fps.",
                        "Beende Stream und Aufnahme, um Auflösung oder fps zu ändern.",
                        "解像度や fps を変えるには配信と録画を停止してください。",
                    ),
                    cx,
                ))
            })
            .child(field(
                tr(
                    "Resolución del lienzo",
                    "Canvas resolution",
                    "Résolution du canevas",
                    "Resolução do canvas",
                    "Разрешение холста",
                    "Leinwand-Auflösung",
                    "キャンバスの解像度",
                ),
                Some(tr(
                    "Es también la resolución de salida. Para TikTok o Instagram a la vez, activa el lienzo vertical.",
                    "It's also the output resolution. For TikTok or Instagram at the same time, turn on the vertical canvas.",
                    "C’est aussi la résolution de sortie. Pour TikTok ou Instagram en même temps, active le canevas vertical.",
                    "É também a resolução de saída. Para TikTok ou Instagram ao mesmo tempo, ative o canvas vertical.",
                    "Это и разрешение вывода. Для одновременной трансляции в TikTok или Instagram включите вертикальный холст.",
                    "Das ist auch die Ausgabeauflösung. Für TikTok oder Instagram gleichzeitig aktiviere die vertikale Leinwand.",
                    "これが出力解像度にもなります。TikTok や Instagram に同時配信するなら縦型キャンバスをオンにしてください。",
                )),
                choice("resolution", main, resolutions, (video.width, video.height), live, |m, (w, h), cx| {
                    m.config.video.width = w;
                    m.config.video.height = h;
                    m.video_changed(cx);
                }),
                cx,
            ))
            .child(field(
                tr(
                    "Fotogramas por segundo",
                    "Frames per second",
                    "Images par seconde",
                    "Quadros por segundo",
                    "Кадров в секунду",
                    "Bilder pro Sekunde",
                    "フレームレート",
                ),
                None,
                choice(
                    "fps",
                    main,
                    FRAME_RATES.iter().map(|f| (format!("{f} fps"), *f)).collect(),
                    video.fps,
                    live,
                    |m, v, cx| {
                        m.config.video.fps = v;
                        m.video_changed(cx);
                    },
                ),
                cx,
            ))
            .child(field(
                tr(
                    "Lienzo vertical",
                    "Vertical canvas",
                    "Canevas vertical",
                    "Canvas vertical",
                    "Вертикальный холст",
                    "Vertikale Leinwand",
                    "縦型キャンバス",
                ),
                Some(tr(
                    "Un segundo lienzo, con sus propias posiciones, que se codifica aparte para TikTok, Instagram o Shorts mientras emites en horizontal. Elige qué destinos lo reciben en Emisión.",
                    "A second canvas, with its own layout, encoded separately for TikTok, Instagram or Shorts while you stream in landscape. Choose which destinations get it in Stream.",
                    "Un second canevas, avec sa propre disposition, encodé à part pour TikTok, Instagram ou Shorts pendant que tu diffuses en paysage. Choisis quelles destinations le reçoivent dans Diffusion.",
                    "Um segundo canvas, com layout próprio, codificado à parte para TikTok, Instagram ou Shorts enquanto você transmite na horizontal. Escolha quais destinos o recebem em Transmissão.",
                    "Второй холст со своей раскладкой, кодируется отдельно для TikTok, Instagram или Shorts, пока вы транслируете горизонтально. Выберите, какие назначения его получают, в разделе «Трансляция».",
                    "Eine zweite Leinwand mit eigenem Layout, separat encodiert für TikTok, Instagram oder Shorts, während du im Querformat streamst. Unter Stream legst du fest, welche Ziele sie bekommen.",
                    "横向きで配信しながら、TikTok・Instagram・Shorts 用に別レイアウトで個別にエンコードする 2 つ目のキャンバスです。どの配信先に送るかは「配信」で選びます。",
                )),
                Switch::new("vertical-enabled")
                    .checked(vertical.enabled)
                    .disabled(live)
                    .on_change(on(main, |m, on: &bool, _, cx| m.set_vertical_enabled(*on, cx))),
                cx,
            ))
            .when(vertical.enabled, |el| {
                el.child(field(
                    tr(
                        "Resolución vertical",
                        "Vertical resolution",
                        "Résolution verticale",
                        "Resolução vertical",
                        "Вертикальное разрешение",
                        "Vertikale Auflösung",
                        "縦型の解像度",
                    ),
                    None,
                    choice(
                        "vertical-resolution",
                        main,
                        vertical_resolutions,
                        (vertical.width, vertical.height),
                        live,
                        |m, (w, h), cx| {
                            m.config.vertical.width = w;
                            m.config.vertical.height = h;
                            m.vertical_changed(cx);
                        },
                    ),
                    cx,
                ))
                .child(field(
                    tr(
                        "Bitrate vertical (kbps)",
                        "Vertical bitrate (kbps)",
                        "Débit vertical (kbps)",
                        "Bitrate vertical (kbps)",
                        "Вертикальный битрейт (кбит/с)",
                        "Vertikale Bitrate (kbit/s)",
                        "縦型のビットレート（kbps）",
                    ),
                    Some(tr(
                        "Se suma al del lienzo principal: asegúrate de que tu subida aguanta los dos.",
                        "Adds to the main canvas bitrate: make sure your upload can handle both.",
                        "S’ajoute au débit du canevas principal : vérifie que ton upload supporte les deux.",
                        "Soma-se ao bitrate do canvas principal: confira se o seu upload aguenta os dois.",
                        "Добавляется к битрейту основного холста: убедитесь, что канал отдачи потянет оба.",
                        "Kommt zur Bitrate der Hauptleinwand hinzu: Achte darauf, dass dein Upload beide schafft.",
                        "メインキャンバスのビットレートに加算されます。両方に足りるアップロード速度か確認してください。",
                    )),
                    Input::new(&self.vertical_bitrate).small().w(px(140.)),
                    cx,
                ))
            })
            .child(field(
                tr(
                    "Preview en modo ahorro",
                    "Eco preview",
                    "Aperçu éco",
                    "Prévia econômica",
                    "Эко-предпросмотр",
                    "Eco-Vorschau",
                    "エコプレビュー",
                ),
                Some(tr(
                    "Limita el preview a 30 fps mientras no emites ni grabas.",
                    "Limits the preview to 30 fps while you're not streaming or recording.",
                    "Limite l’aperçu à 30 fps quand tu ne diffuses ni n’enregistres.",
                    "Limita a prévia a 30 fps enquanto você não transmite nem grava.",
                    "Ограничивает предпросмотр 30 fps, пока вы не транслируете и не записываете.",
                    "Begrenzt die Vorschau auf 30 fps, solange du nicht streamst oder aufnimmst.",
                    "配信・録画していない間、プレビューを 30 fps に制限します。",
                )),
                Switch::new("eco").checked(video.eco_preview).on_change(on(main, |m, on: &bool, _, cx| {
                    m.config.video.eco_preview = *on;
                    m.video_changed(cx);
                })),
                cx,
            ))
    }

    fn audio_tab(&self, cx: &mut Context<Self>) -> Div {
        let main = &self.main;
        let audio = main.read(cx).config.audio.clone();
        let m = main.read(cx);
        let mics = mic_choices(&m.mics, m.default_mic.as_ref(), &audio.mic_device);
        let cx: &App = cx;
        v_flex()
            .child(field(
                tr("Micrófono", "Microphone", "Micro", "Microfone", "Микрофон", "Mikrofon", "マイク"),
                None,
                Switch::new("mic-enabled").checked(audio.mic_enabled).on_change(on(main, |m, on: &bool, _, cx| {
                    m.config.audio.mic_enabled = *on;
                    m.audio_changed(cx);
                })),
                cx,
            ))
            .child(field(
                tr(
                    "Dispositivo de entrada",
                    "Input device",
                    "Périphérique d’entrée",
                    "Dispositivo de entrada",
                    "Устройство ввода",
                    "Eingabegerät",
                    "入力デバイス",
                ),
                None,
                choice("mic-device", main, mics, audio.mic_device.clone(), !audio.mic_enabled, |m, v, cx| {
                    m.config.audio.mic_device = v;
                    m.audio_changed(cx);
                }),
                cx,
            ))
            .child(field(
                tr(
                    "Procesado de voz",
                    "Voice processing",
                    "Traitement de la voix",
                    "Processamento de voz",
                    "Обработка голоса",
                    "Sprachverarbeitung",
                    "音声処理",
                ),
                Some(tr(
                    "Filtro de graves (80 Hz) y compresor en el micrófono: evitan los golpes de aire y que la voz \
                     sature al acercarte o subir el tono. La salida siempre pasa por un limitador a −1 dBFS.",
                    "Low-cut filter (80 Hz) and compressor on the mic: they prevent plosives and stop your voice \
                     clipping when you get closer or louder. The output always goes through a −1 dBFS limiter.",
                    "Filtre coupe-bas (80 Hz) et compresseur sur le micro : ils évitent les plosives et empêchent ta voix de saturer quand tu te rapproches ou parles plus fort. La sortie passe toujours par un limiteur à −1 dBFS.",
                    "Filtro passa-alta (80 Hz) e compressor no microfone: evitam os estouros de ar e que a voz sature quando você se aproxima ou fala mais alto. A saída sempre passa por um limitador a −1 dBFS.",
                    "Фильтр низких частот (80 Гц) и компрессор на микрофоне: убирают взрывные согласные и не дают голосу перегружаться, когда вы ближе или громче. Выход всегда проходит через лимитер −1 dBFS.",
                    "Low-Cut-Filter (80 Hz) und Kompressor am Mikrofon: Sie verhindern Plosivlaute und Übersteuerung, wenn du näher rangehst oder lauter wirst. Die Ausgabe läuft immer durch einen −1-dBFS-Limiter.",
                    "マイクにローカット（80 Hz）とコンプレッサーをかけます。破裂音を抑え、近づいたり声が大きくなってもクリップしません。出力は常に −1 dBFS のリミッターを通ります。",
                )),
                Switch::new("voice-processing").checked(audio.voice_processing).disabled(!audio.mic_enabled).on_change(
                    on(main, |m, on: &bool, _, cx| {
                        m.config.audio.voice_processing = *on;
                        m.audio_changed(cx);
                    }),
                ),
                cx,
            ))
            .child(field(
                tr(
                    "Audio del sistema",
                    "System audio",
                    "Audio du système",
                    "Áudio do sistema",
                    "Системный звук",
                    "Systemaudio",
                    "システムオーディオ",
                ),
                Some(tr(
                    "Captura lo que suena en el Mac (requiere el permiso de grabación de pantalla). El audio de Midulive se excluye.",
                    "Captures what plays on the Mac (needs the screen recording permission). Midulive's own audio is left out.",
                    "Capture ce qui joue sur le Mac (nécessite l’autorisation d’enregistrement de l’écran). Le son de Midulive est exclu.",
                    "Captura o que toca no Mac (requer a permissão de gravação de tela). O áudio do próprio Midulive fica de fora.",
                    "Захватывает то, что играет на Mac (нужно разрешение на запись экрана). Звук самого Midulive не попадает.",
                    "Nimmt auf, was auf dem Mac läuft (braucht die Berechtigung für Bildschirmaufnahme). Der Ton von Midulive selbst bleibt außen vor.",
                    "Mac で再生中の音をキャプチャします（画面収録の許可が必要）。Midulive 自身の音は含みません。",
                )),
                Switch::new("system-enabled").checked(audio.system_enabled).on_change(on(main, |m, on: &bool, _, cx| {
                    m.config.audio.system_enabled = *on;
                    m.audio_changed(cx);
                })),
                cx,
            ))
    }

    fn record_tab(&self, cx: &mut Context<Self>) -> Div {
        let main = self.main.clone();
        let m = main.read(cx);
        let quality = m.config.output.record_quality;
        let codec = m.config.output.record_codec;
        let recording = m.stats.recording;
        let dir_state = self.record_dir.clone();
        let browse = Button::new("browse-dir")
            .outline()
            .small()
            .label(tr("Elegir…", "Choose…", "Choisir…", "Escolher…", "Выбрать…", "Auswählen…", "選択…"))
            .on_click(cx.listener(move |_, _: &ClickEvent, window, cx| {
                let paths = cx.prompt_for_paths(PathPromptOptions {
                    files: false,
                    directories: true,
                    multiple: false,
                    prompt: Some(
                        tr(
                            "Elegir carpeta",
                            "Choose folder",
                            "Choisir un dossier",
                            "Escolher pasta",
                            "Выбрать папку",
                            "Ordner wählen",
                            "フォルダを選択",
                        )
                        .into(),
                    ),
                });
                let dir_state = dir_state.clone();
                cx.spawn_in(window, async move |this, cx| {
                    let Ok(Ok(Some(paths))) = paths.await else { return };
                    let Some(dir) = paths.into_iter().next().map(|p| p.to_string_lossy().to_string()) else { return };
                    this.update_in(cx, |this, window, cx| {
                        dir_state.update(cx, |s, cx| s.set_value(dir.clone(), window, cx));
                        this.main.update(cx, |m, cx| {
                            m.config.output.record_dir = dir;
                            m.settings_changed(cx);
                        });
                    })
                    .ok();
                })
                .detach();
            }));
        let reveal = Button::new("reveal-dir")
            .ghost()
            .small()
            .icon(IconName::FolderOpen)
            .hint(tr(
                "Abrir en Finder",
                "Open in Finder",
                "Ouvrir dans le Finder",
                "Abrir no Finder",
                "Показать в Finder",
                "Im Finder öffnen",
                "Finder で開く",
            ))
            .on_click(on(&main, |m, _: &ClickEvent, _, cx| {
                cx.open_with_system(std::path::Path::new(&m.config.output.record_dir))
            }));
        let app: &App = cx;
        let codec_name = match codec {
            RecordCodec::Hevc => "HEVC",
            RecordCodec::H264 => "H.264",
        };
        let summary = match quality {
            RecordQuality::High => trf!(
                "Usa un codificador {codec_name} por hardware propio con calidad constante alta ({}×{} {} fps): texto y detalles nítidos sin depender del bitrate de emisión.",
                "Uses its own {codec_name} hardware encoder at high constant quality ({}×{} {} fps): sharp text and detail regardless of the stream bitrate.",
                "Utilise son propre encodeur matériel {codec_name} en haute qualité constante ({}×{} {} fps) : texte et détails nets quel que soit le débit de la diffusion.",
                "Usa um codificador {codec_name} por hardware próprio com qualidade constante alta ({}×{} {} fps): texto e detalhes nítidos sem depender do bitrate da transmissão.",
                "Использует собственный аппаратный кодировщик {codec_name} с высоким постоянным качеством ({}×{} {} fps): чёткий текст и детали независимо от битрейта трансляции.",
                "Nutzt einen eigenen {codec_name}-Hardware-Encoder mit hoher konstanter Qualität ({}×{} {} fps): scharfer Text und Details unabhängig von der Stream-Bitrate.",
                "専用の {codec_name} ハードウェアエンコーダーを高い固定画質（{}×{} {} fps）で使います。配信ビットレートに関係なく文字も細部もくっきり。",
                m.config.video.width,
                m.config.video.height,
                m.config.video.fps,
            ),
            RecordQuality::Indistinguishable => trf!(
                "Usa un codificador {codec_name} por hardware propio con calidad casi sin pérdidas ({}×{} {} fps): máxima nitidez para edición y texto pequeño.",
                "Uses its own {codec_name} hardware encoder at near-lossless quality ({}×{} {} fps): maximum sharpness for editing and small text.",
                "Utilise son propre encodeur matériel {codec_name} en qualité quasi sans perte ({}×{} {} fps) : netteté maximale pour le montage et les petits textes.",
                "Usa um codificador {codec_name} por hardware próprio com qualidade quase sem perdas ({}×{} {} fps): nitidez máxima para edição e textos pequenos.",
                "Использует собственный аппаратный кодировщик {codec_name} почти без потерь ({}×{} {} fps): максимальная чёткость для монтажа и мелкого текста.",
                "Nutzt einen eigenen {codec_name}-Hardware-Encoder mit nahezu verlustfreier Qualität ({}×{} {} fps): maximale Schärfe für Schnitt und kleinen Text.",
                "専用の {codec_name} ハードウェアエンコーダーをほぼロスレス画質（{}×{} {} fps）で使います。編集や小さな文字に最高の鮮明さ。",
                m.config.video.width,
                m.config.video.height,
                m.config.video.fps,
            ),
            RecordQuality::SameAsStream => tr(
                "La grabación reutiliza el vídeo ya codificado para el directo: no añade carga al codificador.",
                "The recording reuses the video already encoded for the stream: no extra encoder load.",
                "L’enregistrement réutilise la vidéo déjà encodée pour la diffusion : aucune charge supplémentaire pour l’encodeur.",
                "A gravação reaproveita o vídeo já codificado para a transmissão: não adiciona carga ao codificador.",
                "Запись использует видео, уже закодированное для трансляции: без дополнительной нагрузки на кодировщик.",
                "Die Aufnahme nutzt das bereits für den Stream encodierte Video: keine zusätzliche Encoder-Last.",
                "録画は配信用にエンコード済みの映像を再利用するため、エンコーダーの負荷は増えません。",
            )
            .into(),
        };
        v_flex()
            .when(recording, |el| {
                el.child(notice(
                    tr(
                        "Hay una grabación en curso: los cambios se aplicarán en la siguiente.",
                        "A recording is in progress: changes will apply to the next one.",
                        "Un enregistrement est en cours : les changements s’appliqueront au prochain.",
                        "Há uma gravação em andamento: as mudanças valem para a próxima.",
                        "Идёт запись: изменения применятся к следующей.",
                        "Eine Aufnahme läuft: Änderungen gelten ab der nächsten.",
                        "録画中です。変更は次回から適用されます。",
                    ),
                    app,
                ))
            })
            .child(field(
                tr(
                    "Carpeta de grabaciones",
                    "Recordings folder",
                    "Dossier des enregistrements",
                    "Pasta de gravações",
                    "Папка для записей",
                    "Aufnahmeordner",
                    "録画フォルダ",
                ),
                None,
                h_flex().gap_2().child(Input::new(&self.record_dir).small()).child(browse).child(reveal),
                app,
            ))
            .child(field(
                tr("Calidad", "Quality", "Qualité", "Qualidade", "Качество", "Qualität", "画質"),
                Some(tr(
                    "Alta calidad graba con mayor nitidez y color fiel sin depender del bitrate de emisión.",
                    "High quality records sharper, with accurate color, regardless of the stream bitrate.",
                    "La haute qualité enregistre plus net, avec des couleurs fidèles, quel que soit le débit de la diffusion.",
                    "Alta qualidade grava com mais nitidez e cores fiéis, sem depender do bitrate da transmissão.",
                    "Высокое качество записывает чётче, с точными цветами, независимо от битрейта трансляции.",
                    "Hohe Qualität nimmt schärfer und farbgetreu auf, unabhängig von der Stream-Bitrate.",
                    "高画質では配信ビットレートに関係なく、よりくっきりと正確な色で録画します。",
                )),
                choice(
                    "record-quality",
                    &main,
                    RecordQuality::ALL.iter().map(|q| (q.label().to_string(), *q)).collect(),
                    quality,
                    false,
                    |m, v, cx| {
                        m.config.output.record_quality = v;
                        m.settings_changed(cx);
                    },
                ),
                app,
            ))
            .child(field(
                tr(
                    "Códec de grabación",
                    "Recording codec",
                    "Codec d’enregistrement",
                    "Codec de gravação",
                    "Кодек записи",
                    "Aufnahme-Codec",
                    "録画コーデック",
                ),
                Some(tr(
                    "HEVC da mejor nitidez en texto y archivos más ligeros. H.264 ofrece la máxima compatibilidad.",
                    "HEVC gives sharper text and smaller files. H.264 offers the widest compatibility.",
                    "HEVC donne un texte plus net et des fichiers plus légers. H.264 offre la meilleure compatibilité.",
                    "HEVC deixa o texto mais nítido e os arquivos menores. H.264 oferece a maior compatibilidade.",
                    "HEVC даёт более чёткий текст и меньшие файлы. H.264 — самая широкая совместимость.",
                    "HEVC liefert schärferen Text und kleinere Dateien. H.264 bietet die breiteste Kompatibilität.",
                    "HEVC は文字がくっきりしてファイルも小さく、H.264 は互換性が最も高いです。",
                )),
                choice(
                    "record-codec",
                    &main,
                    RecordCodec::ALL.iter().map(|c| (c.label().to_string(), *c)).collect(),
                    codec,
                    quality == RecordQuality::SameAsStream,
                    |m, v, cx| {
                        m.config.output.record_codec = v;
                        m.settings_changed(cx);
                    },
                ),
                app,
            ))
            .child(
                div()
                    .pt_2()
                    .text_xs()
                    .text_color(app.theme().muted_foreground)
                    .child(summary),
            )
    }

    fn mouse_tab(&self, cx: &mut Context<Self>) -> Div {
        let main = &self.main;
        let m = main.read(cx);
        let bindings = m.config.mouse_buttons.clone();
        let learning = m.mouse_learning;
        let scenes: Vec<(u64, String)> = m.config.scenes.iter().map(|s| (s.id, s.name.clone())).collect();
        let cx: &App = cx;
        let theme = cx.theme();
        let rows = bindings.iter().map(|binding| {
            let button = binding.button;
            let mut options: Vec<(String, (i64, MouseAction))> =
                mouse_actions(&scenes).into_iter().map(|(label, action)| (label, (button, action))).collect();
            if !options.iter().any(|(_, (_, a))| *a == binding.action) {
                options.push((
                    tr(
                        "Escena borrada (no hace nada)",
                        "Deleted scene (does nothing)",
                        "Scène supprimée (ne fait rien)",
                        "Cena apagada (não faz nada)",
                        "Удалённая сцена (ничего не делает)",
                        "Gelöschte Szene (tut nichts)",
                        "削除されたシーン（何もしません）",
                    )
                    .into(),
                    (button, binding.action),
                ));
            }
            h_flex()
                .gap_4()
                .py_1p5()
                .child(div().w(px(210.)).flex_none().text_sm().child(mouse_button_name(button)))
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .child(choice(("mouse-action", button as usize), main, options, (button, binding.action), false, |m, (b, a), cx| {
                            m.set_mouse_action(b, a, cx)
                        }))
                        .child(
                            Button::new(("mouse-remove", button as usize))
                                .ghost()
                                .xsmall()
                                .icon(IconName::Delete)
                                .hint(tr(
                                    "Quitar este botón",
                                    "Remove this button",
                                    "Retirer ce bouton",
                                    "Remover este botão",
                                    "Удалить эту кнопку",
                                    "Diese Taste entfernen",
                                    "このボタンを削除",
                                ))
                                .on_click(on(main, move |m, _: &ClickEvent, _, cx| m.remove_mouse_button(button, cx))),
                        ),
                )
        });
        let missing_permission = (learning || !bindings.is_empty()) && !::platform::input::has_permission();
        let language = m.config.ui.language;
        let languages = crate::i18n::Language::ALL.iter().map(|l| (l.label(), *l)).collect();
        v_flex()
            .child(
                super::a11y::group(tr("Idioma", "Language", "Langue", "Idioma", "Язык", "Sprache", "言語"), None)
                    .flex()
                    .items_center()
                    .gap_4()
                    .pb_3()
                    .mb_3()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(div().w(px(210.)).flex_none().text_sm().child(tr(
                        "Idioma",
                        "Language",
                        "Langue",
                        "Idioma",
                        "Язык",
                        "Sprache",
                        "言語",
                    )))
                    .child(choice("language", main, languages, language, false, |m, l, cx| m.set_language(l, cx))),
            )
            .child(div().pb_1().text_sm().font_semibold().child(tr(
                "Botones del ratón",
                "Mouse buttons",
                "Boutons de la souris",
                "Botões do mouse",
                "Кнопки мыши",
                "Maustasten",
                "マウスボタン",
            )))
            .child(
                div().pb_2().text_xs().text_color(theme.muted_foreground).child(tr(
                    "Los botones extra del ratón (la rueda y los laterales; nunca el izquierdo ni el derecho) funcionan aunque estés en otra app, y allí dejan de hacer lo que hacían: por ejemplo, atrás y adelante en el navegador.",
                    "Extra mouse buttons (the wheel and side buttons; never left or right) work even while you're in another app, and stop doing what they did there: back and forward in the browser, for example.",
                    "Les boutons supplémentaires de la souris (la molette et les boutons latéraux ; jamais le gauche ni le droit) fonctionnent même quand tu es dans une autre app, et n’y font plus ce qu’ils faisaient : précédent et suivant dans le navigateur, par exemple.",
                    "Os botões extras do mouse (a roda e os laterais; nunca o esquerdo nem o direito) funcionam mesmo quando você está em outro app e deixam de fazer o que faziam lá: voltar e avançar no navegador, por exemplo.",
                    "Дополнительные кнопки мыши (колесо и боковые; никогда левая или правая) работают, даже когда вы в другом приложении, и перестают делать там то, что делали: например, «назад» и «вперёд» в браузере.",
                    "Zusätzliche Maustasten (das Rad und die Seitentasten; nie links oder rechts) funktionieren auch, wenn du in einer anderen App bist, und tun dort nicht mehr, was sie vorher taten: zum Beispiel Zurück und Vor im Browser.",
                    "追加のマウスボタン（ホイールとサイドボタン。左右ボタンは対象外）は他のアプリを使っている間も動作し、そこでの本来の動作（ブラウザの戻る・進むなど）はしなくなります。",
                )),
            )
            .when(missing_permission, |el| {
                el.child(notice(
                    tr(
                        "Falta el permiso de Accesibilidad: actívalo para Midulive en Ajustes del Sistema → Privacidad y seguridad → Accesibilidad.",
                        "Accessibility permission missing: turn it on for Midulive in System Settings → Privacy & Security → Accessibility.",
                        "Autorisation d’accessibilité manquante : active-la pour Midulive dans Réglages Système → Confidentialité et sécurité → Accessibilité.",
                        "Falta a permissão de Acessibilidade: ative-a para o Midulive em Ajustes do Sistema → Privacidade e Segurança → Acessibilidade.",
                        "Нет разрешения универсального доступа: включите его для Midulive в Системные настройки → Конфиденциальность и безопасность → Универсальный доступ.",
                        "Bedienungshilfen-Berechtigung fehlt: Aktiviere sie für Midulive unter Systemeinstellungen → Datenschutz & Sicherheit → Bedienungshilfen.",
                        "アクセシビリティの許可がありません。システム設定 → プライバシーとセキュリティ → アクセシビリティ で Midulive をオンにしてください。",
                    ),
                    cx,
                ))
            })
            .when(bindings.is_empty() && !learning, |el| {
                el.child(
                    div()
                        .py_1p5()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(tr(
                            "Todavía no hay botones asignados.",
                            "No buttons assigned yet.",
                            "Aucun bouton attribué pour l’instant.",
                            "Nenhum botão atribuído ainda.",
                            "Кнопки ещё не назначены.",
                            "Noch keine Tasten zugewiesen.",
                            "まだボタンが割り当てられていません。",
                        )),
                )
            })
            .children(rows)
            .child(h_flex().pt_2().gap_3().map(|el| {
                if learning {
                    el.child(
                        div()
                            .text_sm()
                            .text_color(theme.primary)
                            .child(tr(
                                "Pulsa el botón del ratón que quieras asignar…",
                                "Press the mouse button you want to assign…",
                                "Appuie sur le bouton de la souris à attribuer…",
                                "Pressione o botão do mouse que você quer atribuir…",
                                "Нажмите кнопку мыши, которую хотите назначить…",
                                "Drücke die Maustaste, die du zuweisen willst…",
                                "割り当てたいマウスボタンを押してください…",
                            )),
                    )
                    .child(
                        Button::new("mouse-learn-cancel")
                            .outline()
                            .small()
                            .label(tr("Cancelar", "Cancel", "Annuler", "Cancelar", "Отмена", "Abbrechen", "キャンセル"))
                            .on_click(on(main, |m, _: &ClickEvent, _, cx| m.learn_mouse_button(false, cx))),
                    )
                } else {
                    el.child(
                        Button::new("mouse-learn")
                            .outline()
                            .small()
                            .icon(IconName::Plus)
                            .label(tr(
                                "Asignar botón",
                                "Assign button",
                                "Attribuer un bouton",
                                "Atribuir botão",
                                "Назначить кнопку",
                                "Taste zuweisen",
                                "ボタンを割り当て",
                            ))
                            .on_click(on(main, |m, _: &ClickEvent, _, cx| m.learn_mouse_button(true, cx))),
                    )
                }
            }))
    }
}

/// Nombre de un botón del ratón por su `buttonNumber` de macOS.
fn mouse_button_name(button: i64) -> String {
    match button {
        2 => tr(
            "Rueda (clic central)",
            "Wheel (middle click)",
            "Molette (clic du milieu)",
            "Roda (clique do meio)",
            "Колесо (средний щелчок)",
            "Rad (Mittelklick)",
            "ホイール（中クリック）",
        )
            .into(),
        3 => tr(
            "Lateral trasero",
            "Back side button",
            "Bouton latéral arrière",
            "Botão lateral de voltar",
            "Боковая кнопка «назад»",
            "Seitentaste Zurück",
            "サイドボタン（戻る）",
        )
        .into(),
        4 => tr(
            "Lateral delantero",
            "Forward side button",
            "Bouton latéral avant",
            "Botão lateral de avançar",
            "Боковая кнопка «вперёд»",
            "Seitentaste Vor",
            "サイドボタン（進む）",
        )
        .into(),
        n => trf!("Botón {}", "Button {}", "Bouton {}", "Botão {}", "Кнопка {}", "Taste {}", "ボタン {}", n + 1),
    }
}

/// Lo que puede hacer un botón del ratón. Emitir y grabar se quedan fuera: un
/// clic sin querer no debe cortar un directo.
fn mouse_actions(scenes: &[(u64, String)]) -> Vec<(String, MouseAction)> {
    let mut out = vec![
        (
            tr(
                "Escena siguiente",
                "Next scene",
                "Scène suivante",
                "Próxima cena",
                "Следующая сцена",
                "Nächste Szene",
                "次のシーン",
            )
            .to_string(),
            MouseAction::NextScene,
        ),
        (
            tr(
                "Escena anterior",
                "Previous scene",
                "Scène précédente",
                "Cena anterior",
                "Предыдущая сцена",
                "Vorherige Szene",
                "前のシーン",
            )
            .into(),
            MouseAction::PreviousScene,
        ),
        (
            tr(
                "Volver a la escena de antes",
                "Back to the last scene",
                "Revenir à la scène d’avant",
                "Voltar para a cena anterior",
                "Вернуться к последней сцене",
                "Zurück zur letzten Szene",
                "直前のシーンに戻る",
            )
            .into(),
            MouseAction::LastScene,
        ),
    ];
    out.extend(scenes.iter().map(|(id, name)| {
        (
            trf!(
                "Ir a «{name}»",
                "Go to “{name}”",
                "Aller à « {name} »",
                "Ir para “{name}”",
                "Перейти к «{name}»",
                "Zu „{name}“ wechseln",
                "「{name}」へ移動",
            ),
            MouseAction::Scene(*id),
        )
    }));
    out.extend([
        (
            tr(
                "Silenciar o activar el micrófono",
                "Mute or unmute the mic",
                "Couper ou réactiver le micro",
                "Silenciar ou ativar o microfone",
                "Выключить или включить микрофон",
                "Mikrofon stumm- oder lautschalten",
                "マイクのミュート / 解除",
            )
            .into(),
            MouseAction::ToggleMic,
        ),
        (
            tr(
                "Silenciar o activar el audio del sistema",
                "Mute or unmute system audio",
                "Couper ou réactiver l’audio du système",
                "Silenciar ou ativar o áudio do sistema",
                "Выключить или включить системный звук",
                "Systemaudio stumm- oder lautschalten",
                "システムオーディオのミュート / 解除",
            )
            .into(),
            MouseAction::ToggleSystemAudio,
        ),
        (
            tr(
                "Iniciar o pausar las cuentas atrás de la escena",
                "Start or pause the scene's countdowns",
                "Démarrer ou mettre en pause les comptes à rebours de la scène",
                "Iniciar ou pausar as contagens regressivas da cena",
                "Запустить или приостановить отсчёты сцены",
                "Countdowns der Szene starten oder pausieren",
                "シーンのカウントダウンを開始 / 一時停止",
            )
            .into(),
            MouseAction::ToggleCountdowns,
        ),
        (
            tr(
                "Quitar el mensaje destacado del chat",
                "Clear the highlighted chat message",
                "Retirer le message du chat mis en avant",
                "Tirar a mensagem destacada do chat",
                "Убрать выделенное сообщение чата",
                "Hervorgehobene Chat-Nachricht entfernen",
                "強調表示中のチャットメッセージを消す",
            )
            .into(),
            MouseAction::ClearChatHighlight,
        ),
    ]);
    out
}

/// Veces que se ha construido el cuerpo de Ajustes en este hilo.
#[cfg(test)]
pub fn renders() -> usize {
    RENDERS.with(std::cell::Cell::get)
}

#[cfg(test)]
thread_local! {
    static RENDERS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        RENDERS.with(|n| n.set(n.get() + 1));
        let body = match self.tab {
            0 => self.stream_tab(cx),
            1 => self.output_tab(cx),
            2 => self.video_tab(cx),
            3 => self.audio_tab(cx),
            4 => self.record_tab(cx),
            _ => self.mouse_tab(cx),
        };
        // Las pestañas las pinta el diálogo (ver `open_tab`): aquí sólo el cuerpo.
        div().size_full().child(v_flex().size_full().pr_2().overflow_y_scrollbar().child(body))
    }
}

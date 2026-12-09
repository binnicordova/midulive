//! Ventana de ajustes: destinos de emisión, codificador, vídeo, audio y grabación.

use super::a11y::Hint as _;
use super::main_view::{MainView, on};
use super::palette;
use crate::i18n::Locale;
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
            .title(tr!("common.settings")).w(px(780.)).child(
                v_flex()
                    .gap_3()
                    .child(super::measured::Measured::element(&tabs, cx))
                    .child(AnyView::from(view.clone()).cached(StyleRefinement::default().w_full().h(px(BODY_HEIGHT)))),
            )
            .footer(DialogFooter::new().child(DialogClose::new().trigger(|b: Button| {
                b.primary().label(tr!("common.done"))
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
        tr!("common.stream"),
        tr!("ui.settings.output"),
        tr!("common.video"),
        tr!("ui.settings.audio"),
        tr!("common.recording"),
        tr!("ui.settings.general"),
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
        tr!("common.name"),
        tr!("ui.settings.rtmps_server_app"),
        tr!("ui.settings.stream_key"),
    ]
}

/// Textos de ejemplo del cliente OAuth de YouTube: Client ID y secreto.
fn youtube_client_placeholders() -> [&'static str; 2] {
    [
        "Client ID (….apps.googleusercontent.com)",
        tr!("ui.settings.client_secret"),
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
        Some(d) => tr!("ui.settings.system_default", { device: d.name }),
        None => tr!("common.system_default").into(),
    };
    let mut out = vec![(default, None)];
    out.extend(mics.iter().map(|d| (d.name.clone(), Some(d.id.clone()))));
    if !out.iter().any(|(_, id)| id == current) {
        let name = current.as_deref().and_then(devices::name_from_unique_id).unwrap_or_else(|| {
            tr!("common.microphone").into()
        });
        out.push((
            tr!("ui.settings.not_connected", { name }),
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
                tr!("ui.settings.requesting_qualities_from_twitch").to_string(),
                theme.muted_foreground,
            ),
            EnhancedState::Active { summary, warning } => (
                match warning {
                    Some(w) => tr!("ui.settings.live_twitch_warning", { summary, w }),
                    None => {
                        tr!("ui.settings.live", { summary })
                    }
                },
                palette::ok(),
            ),
            EnhancedState::Fallback(reason) => (
                tr!("ui.settings.unavailable_twitch_gets_the_regular", { reason }),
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
        .child(hint(tr!("ui.settings.midulive_encodes_the_qualities_twitch"))).when(dest.enhanced, |el| {
            el.child(
                h_flex()
                    .gap_2()
                    .pt_1()
                    .child(div().flex_1().text_sm().child(tr!("ui.settings.dual_format_vertical_too"))).child(
                        Switch::new(("enhanced-vertical", ix))
                            .small()
                            .checked(dest.enhanced_vertical && vertical_on)
                            .disabled(!vertical_on)
                            .on_change(set_twitch(&main, id, TwitchOption::DualFormat)),
                    ),
            )
            .child(hint(if vertical_on {
                tr!("ui.settings.also_sends_the_vertical_canvas")
            } else {
                tr!("ui.settings.turn_on_the_vertical_canvas")
            }))
        })
        .when(dest.enhanced && vertical_on && dest.canvas == Canvas::Vertical, |el| {
            el.child(hint(tr!("ui.settings.only_works_with_twitch_on")))
        })
        .when(dest.enhanced && m.engine.is_streaming() && status.is_none(), |el| {
            el.child(hint(tr!("ui.settings.applies_from_the_next_stream")))
        })
        .when_some(status, |el, (text, color)| el.child(div().text_xs().text_color(color).child(text)))
        .child(
            h_flex()
                .gap_2()
                .pt_2()
                .child(div().flex_1().text_sm().child(tr!("ui.settings.test_mode_doesnt_go_live"))).child(
                    Switch::new(("twitch-test", ix))
                        .small()
                        .checked(dest.bandwidth_test)
                        .on_change(set_twitch(&main, id, TwitchOption::TestMode)),
                ),
        )
        .child(hint(tr!("ui.settings.twitch_receives_the_stream_but"))).when(dest.bandwidth_test, |el| {
            el.child(
                h_flex().child(
                    Button::new(("twitch-inspector", ix))
                        .xsmall()
                        .ghost()
                        .icon(IconName::ExternalLink)
                        .label(tr!("ui.settings.view_the_test_in_twitch")).on_click(|_, _, cx| cx.open_url("https://inspector.twitch.tv")),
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
                                el.child(div().text_xs().text_color(theme.muted_foreground).child(tr!("ui.settings.not_set_up")))
                            })
                            .child(
                                Switch::new(("settings-dest", ix))
                                    .small()
                                    .hint(tr!("common.stream_to", { destination: dest.name })).checked(dest.enabled)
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
                                        .hint(tr!("ui.settings.remove_destination"))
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
                                        .child(tr!("ui.settings.canvas")),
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
                        el.child(div().text_xs().text_color(theme.muted_foreground).child(tr!("ui.settings.streams_the_vertical_canvas_turning")))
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
                            .label(tr!("ui.settings.add_custom_rtmp"))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.add_custom(window, cx))),
                    )
                    .when(!has_youtube_vertical, |el| {
                        el.child(
                            Button::new("add-youtube-vertical")
                                .outline()
                                .small()
                                .icon(IconName::Plus)
                                .label(tr!("ui.settings.add_youtube_vertical")).tooltip(tr!("ui.settings.a_second_youtube_stream_with"))
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                    this.add_vertical(Platform::YouTube, window, cx)
                                })),
                        )
                    }),
            )
            .child(field(
                tr!("ui.settings.auto_reconnect"),
                Some(tr!("ui.settings.if_a_destination_drops_it")),
                Switch::new("auto-reconnect").checked(auto_reconnect).on_change(on(&main, |m, on: &bool, _, cx| {
                    m.config.output.auto_reconnect = *on;
                    m.settings_changed(cx);
                })),
                cx,
            ))
            .child(div().text_xs().text_color(theme.muted_foreground).child(tr!("ui.settings.keys_are_stored_only_on")))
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
                    tr!("ui.settings.a_stream_or_recording_is"),
                    cx,
                ))
            })
            .child(field(
                tr!("ui.settings.video_encoder"),
                Some(tr!("ui.settings.hardware_minimal_cpu_use_hevc")),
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
                tr!("ui.settings.rate_control"),
                Some(tr!("ui.settings.cbr_is_what_streaming_platforms")),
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
                tr!("ui.settings.video_bitrate_kbps"),
                Some("1080p30: 4500–6000 · 1080p60: 6000–9000 · 720p30: 2500–4000"),
                Input::new(&self.bitrate).small().w(px(140.)),
                cx,
            ))
            .child(field(
                tr!("ui.settings.h_264_profile"),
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
                tr!("ui.settings.keyframe_interval"),
                Some(tr!("ui.settings.2_s_is_the_value")),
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
                tr!("ui.settings.dynamic_bitrate"),
                Some(tr!("ui.settings.if_a_destination_gets_congested")),
                Switch::new("dynamic-bitrate").checked(out.dynamic_bitrate).on_change(on(main, |m, on: &bool, _, cx| {
                    m.config.output.dynamic_bitrate = *on;
                    m.settings_changed(cx);
                })),
                cx,
            ))
            .child(field(
                tr!("ui.settings.audio_bitrate_aac"),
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
                    tr!("ui.settings.stop_streaming_and_recording_to"),
                    cx,
                ))
            })
            .child(field(
                tr!("ui.settings.canvas_resolution"),
                Some(tr!("ui.settings.its_also_the_output_resolution")),
                choice("resolution", main, resolutions, (video.width, video.height), live, |m, (w, h), cx| {
                    m.config.video.width = w;
                    m.config.video.height = h;
                    m.video_changed(cx);
                }),
                cx,
            ))
            .child(field(
                tr!("common.frames_per_second"),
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
                tr!("ui.settings.vertical_canvas"),
                Some(tr!("ui.settings.a_second_canvas_with_its")),
                Switch::new("vertical-enabled")
                    .checked(vertical.enabled)
                    .disabled(live)
                    .on_change(on(main, |m, on: &bool, _, cx| m.set_vertical_enabled(*on, cx))),
                cx,
            ))
            .when(vertical.enabled, |el| {
                el.child(field(
                    tr!("ui.settings.vertical_resolution"),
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
                    tr!("ui.settings.vertical_bitrate_kbps"),
                    Some(tr!("ui.settings.adds_to_the_main_canvas")),
                    Input::new(&self.vertical_bitrate).small().w(px(140.)),
                    cx,
                ))
            })
            .child(field(
                tr!("ui.settings.eco_preview"),
                Some(tr!("ui.settings.limits_the_preview_to_30")),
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
                tr!("common.microphone"),
                None,
                Switch::new("mic-enabled").checked(audio.mic_enabled).on_change(on(main, |m, on: &bool, _, cx| {
                    m.config.audio.mic_enabled = *on;
                    m.audio_changed(cx);
                })),
                cx,
            ))
            .child(field(
                tr!("common.input_device"),
                None,
                choice("mic-device", main, mics, audio.mic_device.clone(), !audio.mic_enabled, |m, v, cx| {
                    m.config.audio.mic_device = v;
                    m.audio_changed(cx);
                }),
                cx,
            ))
            .child(field(
                tr!("ui.settings.voice_processing"),
                Some(tr!("ui.settings.low_cut_filter_80_hz")),
                Switch::new("voice-processing").checked(audio.voice_processing).disabled(!audio.mic_enabled).on_change(
                    on(main, |m, on: &bool, _, cx| {
                        m.config.audio.voice_processing = *on;
                        m.audio_changed(cx);
                    }),
                ),
                cx,
            ))
            .child(field(
                tr!("common.system_audio"),
                Some(tr!("ui.settings.captures_what_plays_on_the")),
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
            .label(tr!("ui.settings.choose")).on_click(cx.listener(move |_, _: &ClickEvent, window, cx| {
                let paths = cx.prompt_for_paths(PathPromptOptions {
                    files: false,
                    directories: true,
                    multiple: false,
                    prompt: Some(
                        tr!("ui.settings.choose_folder").into(),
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
            .hint(tr!("ui.settings.open_in_finder")).on_click(on(&main, |m, _: &ClickEvent, _, cx| {
                cx.open_with_system(std::path::Path::new(&m.config.output.record_dir))
            }));
        let app: &App = cx;
        let codec_name = match codec {
            RecordCodec::Hevc => "HEVC",
            RecordCodec::H264 => "H.264",
        };
        let (width, height, fps) = (m.config.video.width, m.config.video.height, m.config.video.fps);
        let summary = match quality {
            RecordQuality::High => tr!("ui.settings.uses_its_own_hardware_encoder", { codec_name, width, height, fps }),
            RecordQuality::Indistinguishable => {
                tr!("ui.settings.uses_its_own_hardware_encoder_at", { codec_name, width, height, fps })
            }
            RecordQuality::SameAsStream => tr!("ui.settings.the_recording_reuses_the_video").into(),
        };
        v_flex()
            .when(recording, |el| {
                el.child(notice(
                    tr!("ui.settings.a_recording_is_in_progress"),
                    app,
                ))
            })
            .child(field(
                tr!("ui.settings.recordings_folder"),
                None,
                h_flex().gap_2().child(Input::new(&self.record_dir).small()).child(browse).child(reveal),
                app,
            ))
            .child(field(
                tr!("ui.settings.quality"),
                Some(tr!("ui.settings.high_quality_records_sharper_with")),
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
                tr!("ui.settings.recording_codec"),
                Some(tr!("ui.settings.hevc_gives_sharper_text_and")),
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
                    tr!("ui.settings.deleted_scene_does_nothing").into(),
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
                                .hint(tr!("ui.settings.remove_this_button"))
                                .on_click(on(main, move |m, _: &ClickEvent, _, cx| m.remove_mouse_button(button, cx))),
                        ),
                )
        });
        let missing_permission = (learning || !bindings.is_empty()) && !::platform::input::has_permission();
        let language = m.config.ui.language;
        let languages = crate::i18n::Language::ALL.iter().map(|l| (l.label(), *l)).collect();
        v_flex()
            .child(
                super::a11y::group(tr!("ui.settings.language"), None).flex().items_center().gap_4().pb_3().mb_3().border_b_1()
                    .border_color(theme.border)
                    .child(div().w(px(210.)).flex_none().text_sm().child(tr!("ui.settings.language")))
                    .child(choice("language", main, languages, language, false, |m, l, cx| m.set_language(l, cx))),
            )
            .child(div().pb_1().text_sm().font_semibold().child(tr!("ui.settings.mouse_buttons"))).child(
                div().pb_2().text_xs().text_color(theme.muted_foreground).child(tr!("ui.settings.extra_mouse_buttons_the_wheel")),
            )
            .when(missing_permission, |el| {
                el.child(notice(
                    tr!("ui.settings.accessibility_permission_missing_turn_it"),
                    cx,
                ))
            })
            .when(bindings.is_empty() && !learning, |el| {
                el.child(
                    div()
                        .py_1p5()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(tr!("ui.settings.no_buttons_assigned_yet")),
                )
            })
            .children(rows)
            .child(h_flex().pt_2().gap_3().map(|el| {
                if learning {
                    el.child(
                        div()
                            .text_sm()
                            .text_color(theme.primary)
                            .child(tr!("ui.settings.press_the_mouse_button_you")),
                    )
                    .child(
                        Button::new("mouse-learn-cancel")
                            .outline()
                            .small()
                            .label(tr!("common.cancel")).on_click(on(main, |m, _: &ClickEvent, _, cx| m.learn_mouse_button(false, cx))),
                    )
                } else {
                    el.child(
                        Button::new("mouse-learn")
                            .outline()
                            .small()
                            .icon(IconName::Plus)
                            .label(tr!("ui.settings.assign_button"))
                            .on_click(on(main, |m, _: &ClickEvent, _, cx| m.learn_mouse_button(true, cx))),
                    )
                }
            }))
    }
}

/// Nombre de un botón del ratón por su `buttonNumber` de macOS.
fn mouse_button_name(button: i64) -> String {
    match button {
        2 => tr!("ui.settings.wheel_middle_click").into(),
        3 => tr!("ui.settings.back_side_button").into(),
        4 => tr!("ui.settings.forward_side_button").into(),
        n => tr!("ui.settings.button", { number: n + 1 }),
    }
}

/// Lo que puede hacer un botón del ratón. Emitir y grabar se quedan fuera: un
/// clic sin querer no debe cortar un directo.
fn mouse_actions(scenes: &[(u64, String)]) -> Vec<(String, MouseAction)> {
    let mut out = vec![
        (
            tr!("ui.settings.next_scene").to_string(),
            MouseAction::NextScene,
        ),
        (
            tr!("ui.settings.previous_scene").into(),
            MouseAction::PreviousScene,
        ),
        (
            tr!("ui.settings.back_to_the_last_scene").into(),
            MouseAction::LastScene,
        ),
    ];
    out.extend(scenes.iter().map(|(id, name)| {
        (
            tr!("ui.settings.go_to", { name }),
            MouseAction::Scene(*id),
        )
    }));
    out.extend([
        (
            tr!("ui.settings.mute_or_unmute_the_mic").into(),
            MouseAction::ToggleMic,
        ),
        (
            tr!("ui.settings.mute_or_unmute_system_audio").into(),
            MouseAction::ToggleSystemAudio,
        ),
        (
            tr!("ui.settings.start_or_pause_the_scenes").into(),
            MouseAction::ToggleCountdowns,
        ),
        (
            tr!("ui.settings.clear_the_highlighted_chat_message").into(),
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

//! Idioma de la interfaz: español, inglés, francés, portugués, ruso, alemán o japonés.
//!
//! Los textos viven en catálogos clave → texto, uno por idioma:
//! `locales/<código>.json` (`es`, `en`, `fr`, `pt`, `ru`, `de`, `ja`). Las claves
//! se agrupan por módulo (`ui.main_view.scenes`, `engine.rtmp.…`) y los textos
//! que comparten varios módulos van en `common.…`. Las variables se escriben
//! `{nombre}` en el catálogo y se pasan con la sintaxis de un struct:
//!
//! ```ignore
//! tr!("common.cancel")                                    // &'static str
//! tr!("common.stream_to", { destination: dest.name })     // String
//! tr!("twitch.api.timed_out_for_s", { user: name, seconds }) // `seconds` = `seconds: seconds`
//! tr_text!("ui.main_view.scenes")                         // Text, para tablas `const`
//! ```
//!
//! Al compilar, `build/i18n.rs` comprueba que todos los catálogos tienen las
//! mismas claves y que cada traducción usa las mismas variables que el
//! español, la referencia; y `tr!` comprueba que la clave existe y que se le
//! pasan exactamente sus variables. Una traducción que falta, una clave mal
//! escrita o una variable de más o de menos no compilan.
//!
//! El idioma es global: al cambiarlo en Ajustes se repintan las ventanas y
//! todos los textos salen ya en el nuevo. Los registros (log) no se traducen.
//!
//! Los plurales siguen la sintaxis de ICU y las reglas de CLDR de cada idioma
//! (ver [`message`] y [`plural`]): `{n, plural, one {# aviso} other {# avisos}}`.
//! Una variable que elige un plural tiene que ser un entero, y `#` sale con el
//! formato de números del idioma ([`number`]).
//!
//! Para añadir un idioma: su `locales/<código>.json`, su código en
//! `build/i18n.rs::LOCALES`, su variante en [`Locale`] y en [`Language`] en el
//! mismo orden (una comprobación al compilar lo exige), sus reglas en
//! [`plural`] y sus símbolos en [`number`].

pub mod message;
pub mod number;
pub mod plural;

pub use number::{Decimal, Integer, Percent};

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

// Tablas y macros (`tr!`, `tr_text!`) generadas por build/i18n.rs a partir de locales/*.json.
include!(concat!(env!("OUT_DIR"), "/i18n_catalog.rs"));

/// `tr!` pasa cada variable como `nombre` o `nombre: valor`; esto da el valor.
#[doc(hidden)]
macro_rules! __tr_arg {
    ($name:ident) => {
        $name
    };
    ($name:ident, $value:expr) => {
        $value
    };
}

/// Idioma en el que se muestra la interfaz.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Locale {
    Spanish,
    English,
    French,
    Portuguese,
    Russian,
    German,
    Japanese,
}

impl Locale {
    /// En el orden de `build/i18n.rs::LOCALES` (y de las tablas generadas).
    pub const ALL: [Locale; 7] = [
        Locale::Spanish,
        Locale::English,
        Locale::French,
        Locale::Portuguese,
        Locale::Russian,
        Locale::German,
        Locale::Japanese,
    ];

    /// Código ISO 639-1, el de las preferencias del sistema.
    pub const fn code(self) -> &'static str {
        match self {
            Locale::Spanish => "es",
            Locale::English => "en",
            Locale::French => "fr",
            Locale::Portuguese => "pt",
            Locale::Russian => "ru",
            Locale::German => "de",
            Locale::Japanese => "ja",
        }
    }

    /// Su nombre en su propio idioma, para el selector.
    pub const fn native_name(self) -> &'static str {
        match self {
            Locale::Spanish => "Español",
            Locale::English => "English",
            Locale::French => "Français",
            Locale::Portuguese => "Português",
            Locale::Russian => "Русский",
            Locale::German => "Deutsch",
            Locale::Japanese => "日本語",
        }
    }

    /// El idioma de una etiqueta BCP 47 («pt-BR», «es_419», «fr»), si es uno de los nuestros.
    fn from_tag(tag: &str) -> Option<Locale> {
        let base = tag.split(['-', '_']).next()?.to_ascii_lowercase();
        Locale::ALL.into_iter().find(|locale| locale.code() == base)
    }
}

/// Idioma elegido en Ajustes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    /// El del sistema: el primero de sus idiomas preferidos que tengamos; si no
    /// hay ninguno, inglés.
    #[default]
    System,
    Spanish,
    English,
    French,
    Portuguese,
    Russian,
    German,
    Japanese,
}

impl Language {
    pub const ALL: [Language; 8] = [
        Language::System,
        Language::English,
        Language::Spanish,
        Language::French,
        Language::Portuguese,
        Language::Russian,
        Language::German,
        Language::Japanese,
    ];

    pub fn locale(self) -> Locale {
        match self {
            Language::System => system_locale(),
            Language::Spanish => Locale::Spanish,
            Language::English => Locale::English,
            Language::French => Locale::French,
            Language::Portuguese => Locale::Portuguese,
            Language::Russian => Locale::Russian,
            Language::German => Locale::German,
            Language::Japanese => Locale::Japanese,
        }
    }

    /// Nombre para el selector de Ajustes: cada idioma en su propio idioma, y
    /// el del sistema diciendo cuál es («Idioma del sistema (English)»).
    pub fn label(self) -> String {
        match self {
            Language::System => tr!("i18n.system_language", { language: system_locale().native_name() }),
            fixed => fixed.locale().native_name().to_string(),
        }
    }
}

/// El idioma actual, como índice de `Locale::ALL`. Empieza en español, el
/// idioma de los tests: sólo la app, al arrancar o desde Ajustes, lo cambia.
static CURRENT: AtomicU8 = AtomicU8::new(Locale::Spanish as u8);

/// Aplica el idioma elegido (resolviendo el del sistema).
pub fn apply(language: Language) {
    CURRENT.store(language.locale() as u8, Ordering::Relaxed);
}

pub fn locale() -> Locale {
    Locale::ALL[CURRENT.load(Ordering::Relaxed) as usize]
}

const _: () = {
    let mut i = 0;
    while i < Locale::ALL.len() {
        assert!(str_eq(Locale::ALL[i].code(), LOCALE_CODES[i]), "Locale::ALL y build/i18n.rs::LOCALES, en el mismo orden");
        i += 1;
    }
};

const fn str_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Una clave de los catálogos. Sólo la crean `tr!` y `tr_text!`, que
/// comprueban al compilar que existe.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key(u16);

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Key({:?})", KEYS[self.0 as usize])
    }
}

impl Key {
    #[doc(hidden)]
    pub const fn __new(index: u16) -> Self {
        Self(index)
    }

    /// El texto (sin variables) en un idioma.
    pub const fn get_in(self, locale: Locale) -> &'static str {
        TEXTS[self.0 as usize][locale as usize]
    }

    /// El texto (sin variables) en el idioma actual.
    pub fn get(self) -> &'static str {
        self.get_in(locale())
    }

    /// La plantilla del idioma actual con sus variables sustituidas. `values`
    /// va en el orden de `ARGS`, que es el que usa `tr!`.
    #[doc(hidden)]
    pub fn format(self, values: &[Arg<'_>]) -> String {
        format_template(self.get(), locale(), ARGS[self.0 as usize], values)
    }
}

/// Una variable de `tr!`, según cómo la usa el mensaje (lo decide build/i18n.rs).
#[doc(hidden)]
#[derive(Clone, Copy)]
pub enum Arg<'a> {
    /// Sólo se muestra.
    Shown(&'a dyn std::fmt::Display),
    /// Elige un plural en algún idioma: se muestra como [`Integer`].
    Counted(u64),
}

/// Lo que puede elegir un plural: un entero sin signo. Pasar otra cosa a una
/// variable que cuenta no compila.
pub trait Count {
    fn count(&self) -> u64;
}

macro_rules! count_unsigned {
    ($($t:ty),*) => {$(
        impl Count for $t {
            fn count(&self) -> u64 {
                *self as u64
            }
        }
    )*};
}
count_unsigned!(u8, u16, u32, u64, usize);

impl<T: Count + ?Sized> Count for &T {
    fn count(&self) -> u64 {
        (**self).count()
    }
}

/// Sustituye las variables y elige los plurales de `template` en `locale`.
/// build/i18n.rs ya comprobó que la plantilla está bien formada y que usa
/// exactamente estas variables.
fn format_template(template: &str, locale: Locale, names: &[&str], values: &[Arg<'_>]) -> String {
    use message::Part;
    use std::fmt::Write;

    fn write(out: &mut String, parts: &[Part<'_>], count: Option<u64>, ctx: &(Locale, &[&str], &[Arg<'_>])) {
        use number::Localized as _;
        let (locale, names, values) = *ctx;
        let value = |name: &str| names.iter().position(|n| *n == name).map(|i| values[i]);
        for part in parts {
            match part {
                Part::Text(text) => out.push_str(text),
                Part::Count => out.push_str(&count.map(|n| Integer(n).in_locale(locale)).unwrap_or_default()),
                Part::Var(name) => match value(name) {
                    Some(Arg::Shown(v)) => {
                        let _ = write!(out, "{v}");
                    }
                    Some(Arg::Counted(n)) => out.push_str(&Integer(n).in_locale(locale)),
                    None => {
                        let _ = write!(out, "{{{name}}}");
                    }
                },
                Part::Plural { var, forms } => {
                    let n = match value(var) {
                        Some(Arg::Counted(n)) => n,
                        _ => 0,
                    };
                    let chosen = message::choose(forms, n, plural::category(locale.code(), n));
                    write(out, chosen, Some(n), ctx);
                }
            }
        }
    }

    let Ok(parts) = message::parse(template) else {
        debug_assert!(false, "plantilla no validada: {template}");
        return template.to_string();
    };
    let mut out = String::with_capacity(template.len() + 16);
    write(&mut out, &parts, None, &(locale, names, values));
    out
}

/// Un texto para guardar en tablas (también `const`) y traducir al mostrarlo:
/// una clave de los catálogos (`tr_text!("ui.main_view.scenes")`) o un texto
/// que no se traduce (`Text::same("1920×1080 (1080p)")`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Text {
    Key(Key),
    Same(&'static str),
}

impl Text {
    #[doc(hidden)]
    pub const fn key(key: Key) -> Self {
        Self::Key(key)
    }

    /// Un texto que no se traduce (nombres propios, cifras): el mismo en todos.
    pub const fn same(text: &'static str) -> Self {
        Self::Same(text)
    }

    pub const fn get(self, locale: Locale) -> &'static str {
        match self {
            Text::Key(key) => key.get_in(locale),
            Text::Same(text) => text,
        }
    }

    /// En el idioma actual.
    pub fn current(self) -> &'static str {
        self.get(locale())
    }
}

/// El primero de los idiomas preferidos del sistema que tengamos; si no hay
/// ninguno, inglés. Se consulta una vez: macOS pide reiniciar las apps al
/// cambiarlo.
fn system_locale() -> Locale {
    static SYSTEM: OnceLock<Locale> = OnceLock::new();
    *SYSTEM.get_or_init(|| {
        objc2::rc::autoreleasepool(|_| {
            let languages = objc2_foundation::NSLocale::preferredLanguages();
            let tags: Vec<String> = languages.iter().map(|l| l.to_string()).collect();
            preferred(tags.iter().map(String::as_str))
        })
    })
}

fn preferred<'a>(tags: impl IntoIterator<Item = &'a str>) -> Locale {
    tags.into_iter().find_map(Locale::from_tag).unwrap_or(Locale::English)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_preferred_supported_language_wins() {
        assert_eq!(preferred(["es-ES", "en-US"]), Locale::Spanish);
        assert_eq!(preferred(["en-GB", "es-ES"]), Locale::English);
        assert_eq!(preferred(["fr-CA", "en-US"]), Locale::French);
        assert_eq!(preferred(["pt-BR", "es-ES"]), Locale::Portuguese);
        assert_eq!(preferred(["pt_PT"]), Locale::Portuguese);
        assert_eq!(preferred(["ru-RU", "en-US"]), Locale::Russian);
        assert_eq!(preferred(["de-AT", "en-US"]), Locale::German);
        assert_eq!(preferred(["ja-JP", "en-US"]), Locale::Japanese);
        assert_eq!(preferred(["ca-ES", "es-419"]), Locale::Spanish, "el catalán no cuenta; luego, español");
        assert_eq!(preferred(["ko-KR", "zh-Hans-CN"]), Locale::English, "sin ninguno de los nuestros, inglés");
        assert_eq!(preferred(std::iter::empty()), Locale::English);
    }

    #[test]
    fn every_locale_is_in_its_place() {
        for (i, locale) in Locale::ALL.into_iter().enumerate() {
            assert_eq!(locale as usize, i, "CURRENT guarda el índice en Locale::ALL");
            assert_eq!(locale.code(), LOCALE_CODES[i], "mismo orden que los catálogos");
        }
        let scenes = tr_text!("ui.main_view.scenes");
        let got: Vec<_> = Locale::ALL.into_iter().map(|l| scenes.get(l)).collect();
        assert_eq!(got, ["Escenas", "Scenes", "Scènes", "Cenas", "Сцены", "Szenen", "シーン"]);
    }

    #[test]
    fn every_language_names_itself() {
        let names: Vec<_> = Language::ALL[1..].iter().map(|l| l.label()).collect();
        assert_eq!(names, ["English", "Español", "Français", "Português", "Русский", "Deutsch", "日本語"]);
        assert!(Language::System.label().starts_with("Idioma del sistema ("));
    }

    #[test]
    fn tests_run_in_spanish() {
        assert_eq!(locale(), Locale::Spanish);
        assert_eq!(tr!("common.cancel"), "Cancelar");
        let n = 3;
        assert_eq!(tr!("ui.clipboard.copy_name_numbered", { base: "Cámara", n }), "Cámara (copia 3)");
        assert_eq!(tr_text!("common.cancel").current(), "Cancelar");
        assert_eq!(Text::same("1080p").current(), "1080p");
        assert_eq!(format!("{:?}", tr_text!("common.cancel")), r#"Key(Key("common.cancel"))"#);
    }

    #[test]
    fn templates_fill_named_variables_in_any_order() {
        let values = [Arg::Shown(&"Twitch"), Arg::Shown(&5)];
        let es = Locale::Spanish;
        assert_eq!(format_template("{n} · {name}", es, &["name", "n"], &values), "5 · Twitch");
        assert_eq!(format_template("{{literal}} {name}", es, &["name", "n"], &values), "{literal} Twitch");
        assert_eq!(format_template("{name}{name}", es, &["name"], &values[..1]), "TwitchTwitch");
    }

    #[test]
    fn plurals_pick_the_cldr_form_of_each_language() {
        let ru = "{n, plural, one {# зритель} few {# зрителя} many {# зрителей} other {# зрителя}}";
        let pick = |template: &str, locale: Locale, n: u64| format_template(template, locale, &["n"], &[Arg::Counted(n)]);
        let got: Vec<_> = [1, 3, 5, 21, 1234].map(|n| pick(ru, Locale::Russian, n)).into();
        assert_eq!(got, ["1 зритель", "3 зрителя", "5 зрителей", "21 зритель", "1\u{A0}234 зрителя"]);
        let en = "{n, plural, =0 {Nobody} one {# viewer} other {# viewers}}";
        assert_eq!(pick(en, Locale::English, 0), "Nobody");
        assert_eq!(pick(en, Locale::English, 1), "1 viewer");
        assert_eq!(pick(en, Locale::English, 12345), "12,345 viewers");
        assert_eq!(pick("{n} 件", Locale::Japanese, 1234), "1,234 件", "una variable que cuenta sale como Integer");
    }

    #[test]
    fn tr_counts_and_formats_in_one_call() {
        assert_eq!(tr!("ui.gpu.warnings", { count: 1usize }), "Hay 1 aviso");
        assert_eq!(tr!("ui.gpu.warnings", { count: 2usize }), "Hay 2 avisos");
        assert_eq!(tr!("twitch.chat.raid_with_viewers", { n: 12345u64 }), "Raid con 12.345 espectadores");
    }

    #[test]
    fn every_key_resolves_in_every_locale() {
        for (index, key) in KEYS.iter().enumerate() {
            for locale in Locale::ALL {
                let text = TEXTS[index][locale as usize];
                assert!(!text.is_empty(), "«{key}» vacío en {}", locale.code());
            }
        }
    }
}

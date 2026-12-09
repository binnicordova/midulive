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
//! Para añadir un idioma: su `locales/<código>.json`, su código en
//! `build/i18n.rs::LOCALES` y su variante en [`Locale`] y en [`Language`], en el
//! mismo orden (una comprobación al compilar lo exige).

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

    /// Separador de miles: «1.234», «1,234», «1 234» (espacio fino).
    pub const fn thousands_separator(self) -> char {
        match self {
            Locale::Spanish | Locale::Portuguese | Locale::German => '.',
            Locale::English | Locale::Japanese => ',',
            Locale::French | Locale::Russian => '\u{202F}',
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
    pub fn format(self, values: &[&dyn std::fmt::Display]) -> String {
        format_template(self.get(), ARGS[self.0 as usize], values)
    }
}

/// Sustituye cada `{nombre}` por su valor; `{{` y `}}` son llaves. build/i18n.rs
/// ya comprobó que la plantilla está bien formada y que usa estas variables.
fn format_template(template: &str, names: &[&str], values: &[&dyn std::fmt::Display]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(at) = rest.find(['{', '}']) {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            out.push_str(&tail[..1]);
            rest = &tail[2..];
        } else if let Some(close) = tail.find('}').filter(|_| tail.starts_with('{')) {
            let name = &tail[1..close];
            match names.iter().position(|n| *n == name) {
                Some(i) => write!(out, "{}", values[i]).unwrap(),
                None => out.push_str(&tail[..=close]),
            }
            rest = &tail[close + 1..];
        } else {
            out.push_str(&tail[..1]);
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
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
        let values: [&dyn std::fmt::Display; 2] = [&"Twitch", &5];
        assert_eq!(format_template("{n} · {name}", &["name", "n"], &values), "5 · Twitch");
        assert_eq!(format_template("{{literal}} {name}", &["name", "n"], &values), "{literal} Twitch");
        assert_eq!(format_template("{name}{name}", &["name"], &values[..1]), "TwitchTwitch");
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

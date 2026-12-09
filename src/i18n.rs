//! Idioma de la interfaz: español, inglés, francés o portugués.
//!
//! Cada texto visible lleva todas sus versiones junto al código que lo usa, en
//! el orden de [`Locale::ALL`] (español, inglés, francés y portugués):
//! `tr("Escenas", "Scenes", "Scènes", "Cenas")` para textos fijos y
//! `trf!("{n} fuentes", "{n} sources", "{n} sources", "{n} fontes")` para
//! textos con formato. Así no puede faltar una traducción y el compilador
//! comprueba cada formato, también que cada versión use todos los argumentos.
//!
//! El idioma es global: al cambiarlo en Ajustes se repintan las ventanas y
//! todos los textos salen ya en el nuevo. Los registros (log) no se traducen.
//!
//! Para añadir un idioma: su variante en [`Locale`] y en [`Language`], su campo
//! en [`Text`] y su versión en cada `tr`/`trf!` (el compilador señala dónde).

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

/// Idioma en el que se muestra la interfaz.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Locale {
    Spanish,
    English,
    French,
    Portuguese,
}

impl Locale {
    /// En el orden de las versiones de `tr` y `trf!`.
    pub const ALL: [Locale; 4] = [Locale::Spanish, Locale::English, Locale::French, Locale::Portuguese];

    /// Código ISO 639-1, el de las preferencias del sistema.
    pub const fn code(self) -> &'static str {
        match self {
            Locale::Spanish => "es",
            Locale::English => "en",
            Locale::French => "fr",
            Locale::Portuguese => "pt",
        }
    }

    /// Su nombre en su propio idioma, para el selector.
    pub const fn native_name(self) -> &'static str {
        match self {
            Locale::Spanish => "Español",
            Locale::English => "English",
            Locale::French => "Français",
            Locale::Portuguese => "Português",
        }
    }

    /// Separador de miles: «1.234», «1,234», «1 234» (espacio fino).
    pub const fn thousands_separator(self) -> char {
        match self {
            Locale::Spanish | Locale::Portuguese => '.',
            Locale::English => ',',
            Locale::French => '\u{202F}',
        }
    }

    /// El idioma de una etiqueta BCP 47 («pt-BR», «es_419», «fr»), si es uno de los nuestros.
    fn from_tag(tag: &str) -> Option<Locale> {
        let base = tag.split(['-', '_']).next()?.to_ascii_lowercase();
        Locale::ALL.into_iter().find(|locale| locale.code() == base)
    }
}

/// Un texto en cada idioma de la interfaz, para guardarlo en tablas y
/// traducirlo al mostrarlo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Text {
    pub es: &'static str,
    pub en: &'static str,
    pub fr: &'static str,
    pub pt: &'static str,
}

impl Text {
    pub const fn new(es: &'static str, en: &'static str, fr: &'static str, pt: &'static str) -> Self {
        Self { es, en, fr, pt }
    }

    /// Un texto que no se traduce (nombres propios, cifras): el mismo en todos.
    pub const fn same(text: &'static str) -> Self {
        Self::new(text, text, text, text)
    }

    pub const fn get(self, locale: Locale) -> &'static str {
        match locale {
            Locale::Spanish => self.es,
            Locale::English => self.en,
            Locale::French => self.fr,
            Locale::Portuguese => self.pt,
        }
    }

    /// En el idioma actual.
    pub fn current(self) -> &'static str {
        self.get(locale())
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
}

impl Language {
    pub const ALL: [Language; 5] =
        [Language::System, Language::English, Language::Spanish, Language::French, Language::Portuguese];

    pub fn locale(self) -> Locale {
        match self {
            Language::System => system_locale(),
            Language::Spanish => Locale::Spanish,
            Language::English => Locale::English,
            Language::French => Locale::French,
            Language::Portuguese => Locale::Portuguese,
        }
    }

    /// Nombre para el selector de Ajustes: cada idioma en su propio idioma, y
    /// el del sistema diciendo cuál es («Idioma del sistema (English)»).
    pub fn label(self) -> String {
        match self {
            Language::System => crate::trf!(
                "Idioma del sistema ({})",
                "System language ({})",
                "Langue du système ({})",
                "Idioma do sistema ({})",
                system_locale().native_name()
            ),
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

/// El texto en el idioma actual.
pub fn tr(es: &'static str, en: &'static str, fr: &'static str, pt: &'static str) -> &'static str {
    Text::new(es, en, fr, pt).current()
}

/// `format!` en el idioma actual:
/// `trf!("{n} fuentes", "{n} sources", "{n} sources", "{n} fontes")`. Admite
/// los mismos argumentos que `format!` (se pasan a todas las versiones).
#[macro_export]
macro_rules! trf {
    ($es:literal, $en:literal, $fr:literal, $pt:literal $(, $($args:tt)*)?) => {
        match $crate::i18n::locale() {
            $crate::i18n::Locale::Spanish => format!($es $(, $($args)*)?),
            $crate::i18n::Locale::English => format!($en $(, $($args)*)?),
            $crate::i18n::Locale::French => format!($fr $(, $($args)*)?),
            $crate::i18n::Locale::Portuguese => format!($pt $(, $($args)*)?),
        }
    };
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
        assert_eq!(preferred(["ca-ES", "es-419"]), Locale::Spanish, "el catalán no cuenta; luego, español");
        assert_eq!(preferred(["de-DE", "ja-JP"]), Locale::English, "sin ninguno de los nuestros, inglés");
        assert_eq!(preferred(std::iter::empty()), Locale::English);
    }

    #[test]
    fn every_locale_is_in_its_place() {
        for (i, locale) in Locale::ALL.into_iter().enumerate() {
            assert_eq!(locale as usize, i, "CURRENT guarda el índice en Locale::ALL");
        }
        let text = Text::new("Escenas", "Scenes", "Scènes", "Cenas");
        let got: Vec<_> = Locale::ALL.into_iter().map(|l| text.get(l)).collect();
        assert_eq!(got, ["Escenas", "Scenes", "Scènes", "Cenas"], "mismo orden que tr y trf!");
    }

    #[test]
    fn every_language_names_itself() {
        let names: Vec<_> = Language::ALL[1..].iter().map(|l| l.label()).collect();
        assert_eq!(names, ["English", "Español", "Français", "Português"]);
        assert!(Language::System.label().starts_with("Idioma del sistema ("));
    }

    #[test]
    fn tests_run_in_spanish() {
        assert_eq!(locale(), Locale::Spanish);
        assert_eq!(tr("Escenas", "Scenes", "Scènes", "Cenas"), "Escenas");
        let n = 3;
        assert_eq!(trf!("{n} fuentes", "{n} sources", "{n} sources", "{n} fontes"), "3 fuentes");
        assert_eq!(trf!("{} de {}", "{} of {}", "{} sur {}", "{} de {}", 1, n), "1 de 3");
    }
}

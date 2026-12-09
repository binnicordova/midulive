//! Números en el formato del idioma de la interfaz: separador de miles,
//! separador decimal y signo de porcentaje, según CLDR.
//!
//! Son valores (`Integer`, `Decimal`, `Percent`) que se formatean al mostrarse,
//! así que valen igual en `format!` que como variables de `tr!`:
//!
//! ```ignore
//! tr!("ui.main_view.live_viewers", { viewers: Integer(total) })  // «1.234» / «1,234»
//! format!("{} GB", Decimal::new(gb, 1))                            // «2,5 GB» / «2.5 GB»
//! Percent::new(12.5, 1).to_string()                                // «12,5 %» / «12.5%»
//! ```
//!
//! Los campos que el usuario edita (posición, tamaño…) no pasan por aquí: se
//! escriben y se leen con `.` para que el texto se pueda volver a interpretar.

use super::{Locale, locale};
use std::fmt;

/// Lo que cambia de un idioma a otro al escribir un número.
pub struct Symbols {
    pub decimal: char,
    pub group: char,
    /// Cifras mínimas que tiene que haber delante del primer separador: en
    /// español, «1234» sin separar pero «12.345».
    pub min_grouping: usize,
    /// Lo que va entre el número y «%»: «12,5 %» en alemán, «12.5%» en inglés.
    pub percent_gap: Option<char>,
}

impl Locale {
    /// Los símbolos de números de CLDR para el idioma.
    pub const fn number_symbols(self) -> Symbols {
        const NBSP: char = '\u{00A0}';
        const NNBSP: char = '\u{202F}';
        match self {
            Locale::Spanish => Symbols { decimal: ',', group: '.', min_grouping: 2, percent_gap: Some(NBSP) },
            Locale::English => Symbols { decimal: '.', group: ',', min_grouping: 1, percent_gap: None },
            Locale::French => Symbols { decimal: ',', group: NNBSP, min_grouping: 1, percent_gap: Some(NNBSP) },
            Locale::Portuguese => Symbols { decimal: ',', group: '.', min_grouping: 1, percent_gap: None },
            Locale::Russian => Symbols { decimal: ',', group: NBSP, min_grouping: 1, percent_gap: Some(NBSP) },
            Locale::German => Symbols { decimal: ',', group: '.', min_grouping: 1, percent_gap: Some(NBSP) },
            Locale::Japanese => Symbols { decimal: '.', group: ',', min_grouping: 1, percent_gap: None },
        }
    }
}

/// Un entero con el separador de miles del idioma: «1.234», «1,234», «1 234».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Integer(pub u64);

/// Un número con `digits` decimales: «2,5», «2.5».
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decimal {
    value: f64,
    digits: usize,
}

impl Decimal {
    pub const fn new(value: f64, digits: usize) -> Self {
        Self { value, digits }
    }
}

/// Un porcentaje, en puntos (`12.5` es el 12,5 %), con `digits` decimales.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Percent(Decimal);

impl Percent {
    pub const fn new(points: f64, digits: usize) -> Self {
        Self(Decimal::new(points, digits))
    }
}

/// Un número que se escribe con los símbolos de un idioma. `Display` usa el de
/// la interfaz; [`Localized::in_locale`], uno concreto.
pub trait Localized {
    fn write(&self, out: &mut dyn fmt::Write, symbols: &Symbols) -> fmt::Result;

    fn in_locale(&self, locale: Locale) -> String {
        let mut out = String::new();
        self.write(&mut out, &locale.number_symbols()).expect("escribir en un String no falla");
        out
    }
}

impl Localized for Integer {
    fn write(&self, out: &mut dyn fmt::Write, symbols: &Symbols) -> fmt::Result {
        write_number(out, &self.0.to_string(), symbols)
    }
}

impl Localized for Decimal {
    fn write(&self, out: &mut dyn fmt::Write, symbols: &Symbols) -> fmt::Result {
        write_number(out, &format!("{:.*}", self.digits, self.value), symbols)
    }
}

impl Localized for Percent {
    fn write(&self, out: &mut dyn fmt::Write, symbols: &Symbols) -> fmt::Result {
        self.0.write(out, symbols)?;
        if let Some(gap) = symbols.percent_gap {
            out.write_char(gap)?;
        }
        out.write_char('%')
    }
}

macro_rules! display_in_current_locale {
    ($($type:ty),*) => {$(
        impl fmt::Display for $type {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.write(f, &locale().number_symbols())
            }
        }
    )*};
}
display_in_current_locale!(Integer, Decimal, Percent);

/// `plain` es el número como lo escribe Rust («-1234.5»): le pone los
/// separadores del idioma.
fn write_number(out: &mut dyn fmt::Write, plain: &str, symbols: &Symbols) -> fmt::Result {
    let (sign, unsigned) = plain.strip_prefix('-').map_or(("", plain), |rest| ("-", rest));
    let (int, frac) = unsigned.split_once('.').map_or((unsigned, None), |(i, d)| (i, Some(d)));
    out.write_str(sign)?;
    let grouped = int.len() >= 3 + symbols.min_grouping;
    for (i, digit) in int.chars().enumerate() {
        if grouped && i > 0 && (int.len() - i) % 3 == 0 {
            out.write_char(symbols.group)?;
        }
        out.write_char(digit)?;
    }
    if let Some(frac) = frac {
        out.write_char(symbols.decimal)?;
        out.write_str(frac)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn in_each(value: impl Localized) -> Vec<String> {
        Locale::ALL.into_iter().map(|l| value.in_locale(l)).collect()
    }

    #[test]
    fn integers_group_by_thousands_from_cldr() {
        // es, en, fr, pt, ru, de, ja
        assert_eq!(in_each(Integer(1234)), ["1234", "1,234", "1\u{202F}234", "1.234", "1\u{A0}234", "1.234", "1,234"]);
        assert_eq!(in_each(Integer(12345))[0], "12.345", "en español se agrupa a partir de 5 cifras");
        assert_eq!(in_each(Integer(1234567))[1], "1,234,567");
        assert_eq!(in_each(Integer(999)), ["999"; 7]);
    }

    #[test]
    fn decimals_and_percents_follow_the_language() {
        assert_eq!(in_each(Decimal::new(2.5, 1)), ["2,5", "2.5", "2,5", "2,5", "2,5", "2,5", "2.5"]);
        assert_eq!(in_each(Decimal::new(-12345.678, 2))[5], "-12.345,68");
        assert_eq!(
            in_each(Percent::new(12.5, 1)),
            ["12,5\u{A0}%", "12.5%", "12,5\u{202F}%", "12,5%", "12,5\u{A0}%", "12,5\u{A0}%", "12.5%"]
        );
    }
}

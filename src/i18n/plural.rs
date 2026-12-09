//! Reglas de plural de CLDR (Unicode) para los idiomas de la interfaz, sólo para
//! enteros: lo que cuenta la interfaz (espectadores, avisos, destinos) nunca
//! lleva decimales.
//!
//! Lo comparten `build/i18n.rs`, que comprueba que cada catálogo da las formas
//! que su idioma necesita, y `src/i18n.rs`, que elige la forma al mostrar el
//! texto: una sola definición para las dos cosas. Por eso no depende de nada del
//! crate y los idiomas van por su código ISO 639-1.
//!
//! Fuente: <https://www.unicode.org/cldr/charts/latest/supplemental/language_plural_rules.html>

/// Categoría de plural de CLDR. Cada idioma usa un subconjunto; `Other` está en todos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Zero,
    One,
    Two,
    Few,
    Many,
    Other,
}

impl Category {
    /// Por su nombre en la sintaxis ICU (`one`, `few`…).
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "zero" => Self::Zero,
            "one" => Self::One,
            "two" => Self::Two,
            "few" => Self::Few,
            "many" => Self::Many,
            "other" => Self::Other,
            _ => return None,
        })
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Zero => "zero",
            Self::One => "one",
            Self::Two => "two",
            Self::Few => "few",
            Self::Many => "many",
            Self::Other => "other",
        }
    }
}

/// Las formas que un idioma distingue en los enteros.
#[allow(dead_code, reason = "lo usa build/i18n.rs para validar los catálogos")]
pub struct Forms {
    /// Las que un mensaje en plural tiene que dar (además de `other`).
    pub required: &'static [Category],
    /// Las que puede dar pero no hace falta: si falta, se usa `other`. Son las
    /// de los millones exactos («1 000 000 d'abonnés»), que la interfaz no ve.
    pub optional: &'static [Category],
}

/// Las formas de un idioma; `None` si no tenemos sus reglas.
#[allow(dead_code, reason = "lo usa build/i18n.rs para validar los catálogos")]
pub fn forms(code: &str) -> Option<Forms> {
    use Category::*;
    Some(match code {
        "en" | "de" => Forms { required: &[One], optional: &[] },
        "es" | "fr" | "pt" => Forms { required: &[One], optional: &[Many] },
        "ru" => Forms { required: &[One, Few, Many], optional: &[] },
        "ja" => Forms { required: &[], optional: &[] },
        _ => return None,
    })
}

/// La categoría de `n` en un idioma. Un idioma sin reglas sólo tiene `other`.
pub fn category(code: &str, n: u64) -> Category {
    use Category::*;
    let millions = n != 0 && n % 1_000_000 == 0;
    match code {
        "en" | "de" if n == 1 => One,
        "es" if n == 1 => One,
        // En francés y en portugués (de Brasil), el cero también es singular.
        "fr" | "pt" if n <= 1 => One,
        "es" | "fr" | "pt" if millions => Many,
        "ru" => match (n % 10, n % 100) {
            (1, r) if r != 11 => One,
            (2..=4, r) if !(12..=14).contains(&r) => Few,
            _ => Many,
        },
        _ => Other,
    }
}

#[cfg(test)]
mod tests {
    use super::Category::*;
    use super::*;

    #[test]
    fn russian_has_three_forms_for_integers() {
        let got: Vec<_> = [1, 2, 4, 5, 11, 12, 14, 21, 22, 25, 101, 111].map(|n| category("ru", n)).into();
        assert_eq!(got, [One, Few, Few, Many, Many, Many, Many, One, Few, Many, One, Many]);
    }

    #[test]
    fn zero_is_singular_only_in_french_and_portuguese() {
        assert_eq!(category("fr", 0), One);
        assert_eq!(category("pt", 0), One);
        assert_eq!(category("es", 0), Other);
        assert_eq!(category("en", 0), Other);
        assert_eq!(category("de", 0), Other);
    }

    #[test]
    fn exact_millions_take_many_in_romance_languages() {
        assert_eq!(category("es", 1_000_000), Many);
        assert_eq!(category("fr", 2_000_000), Many);
        assert_eq!(category("es", 1_000_001), Other);
        assert_eq!(category("en", 1_000_000), Other);
    }

    #[test]
    fn japanese_does_not_inflect() {
        assert!([0, 1, 2, 5, 1_000_000].iter().all(|&n| category("ja", n) == Other));
    }

    #[test]
    fn every_category_a_language_can_reach_is_declared() {
        for code in ["es", "en", "fr", "pt", "ru", "de", "ja"] {
            let forms = forms(code).unwrap();
            for n in (0..2_000).chain([1_000_000, 2_000_000]) {
                let c = category(code, n);
                assert!(
                    c == Other || forms.required.contains(&c) || forms.optional.contains(&c),
                    "{code}: {n} es {c:?}, que no está en sus formas"
                );
            }
        }
    }
}

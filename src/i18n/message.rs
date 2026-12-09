//! La gramática de los textos de los catálogos: un subconjunto de ICU
//! MessageFormat, el estándar que entienden las herramientas de traducción
//! (Crowdin, Weblate, Lokalise).
//!
//! - `{nombre}`: una variable.
//! - `{n, plural, one {# espectador} other {# espectadores}}`: el texto según
//!   la categoría de plural de `n` en el idioma (ver [`super::plural`]). `=N`
//!   elige un número exacto antes que la categoría y `#` es `n` con el formato
//!   de números del idioma. Toda forma `other` es obligatoria.
//! - `{{` y `}}`: llaves literales. Dentro de una forma, `}` siempre la cierra.
//!
//! Lo comparten `build/i18n.rs`, que valida cada catálogo al compilar, y
//! `src/i18n.rs`, que lo formatea: un solo analizador, así que lo que pasa la
//! validación es exactamente lo que se sabe mostrar.

use super::plural::Category;

#[derive(Clone, Debug, PartialEq)]
pub enum Part<'a> {
    /// Texto tal cual (con las llaves dobles ya resueltas).
    Text(&'a str),
    /// `{nombre}`.
    Var(&'a str),
    /// `#`, dentro de una forma de plural: el número que la eligió.
    Count,
    /// `{nombre, plural, …}`.
    Plural { var: &'a str, forms: Vec<(Selector, Vec<Part<'a>>)> },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Selector {
    /// `=N`.
    Exact(u64),
    Category(Category),
}

/// Cómo usa el mensaje cada variable.
#[allow(dead_code, reason = "lo usa build/i18n.rs para validar los catálogos")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Use {
    /// Sólo se muestra: basta con que sea `Display`.
    Shown,
    /// Elige un plural: tiene que ser un entero.
    Counted,
}

pub fn parse(src: &str) -> Result<Vec<Part<'_>>, String> {
    let mut parser = Parser { src, pos: 0 };
    let parts = parser.parts(false)?;
    match parser.peek() {
        None => Ok(parts),
        Some(_) => Err("«}» sin abrir (escribe «}}» para una llave)".into()),
    }
}

/// Las variables del mensaje, en el orden en que aparecen, con su uso. Una
/// variable que elige un plural en algún sitio es [`Use::Counted`].
#[allow(dead_code, reason = "lo usa build/i18n.rs para validar los catálogos")]
pub fn variables<'a>(parts: &[Part<'a>]) -> Vec<(&'a str, Use)> {
    fn walk<'a>(parts: &[Part<'a>], out: &mut Vec<(&'a str, Use)>) {
        for part in parts {
            match part {
                Part::Var(name) => add(out, name, Use::Shown),
                Part::Plural { var, forms } => {
                    add(out, var, Use::Counted);
                    forms.iter().for_each(|(_, parts)| walk(parts, out));
                }
                Part::Text(_) | Part::Count => {}
            }
        }
    }
    fn add<'a>(out: &mut Vec<(&'a str, Use)>, name: &'a str, use_: Use) {
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some((_, seen)) => *seen = (*seen).max(use_),
            None => out.push((name, use_)),
        }
    }
    let mut out = Vec::new();
    walk(parts, &mut out);
    out
}

/// Cada `{n, plural, …}` del mensaje, con sus selectores, para validarlos.
#[allow(dead_code, reason = "lo usa build/i18n.rs para validar los catálogos")]
pub fn plurals<'p, 'a>(parts: &'p [Part<'a>]) -> Vec<(&'a str, Vec<Selector>)> {
    let mut out = Vec::new();
    for part in parts {
        if let Part::Plural { var, forms } = part {
            out.push((*var, forms.iter().map(|(s, _)| *s).collect()));
            for (_, parts) in forms {
                out.extend(plurals(parts));
            }
        }
    }
    out
}

/// La forma que toca para `n`: primero un `=n` exacto, luego su categoría, y si
/// el catálogo no la da (sólo pasa con las opcionales), `other`.
pub fn choose<'p, 'a>(forms: &'p [(Selector, Vec<Part<'a>>)], n: u64, category: Category) -> &'p [Part<'a>] {
    let find = |wanted: Selector| forms.iter().find(|(s, _)| *s == wanted).map(|(_, parts)| parts.as_slice());
    find(Selector::Exact(n))
        .or_else(|| find(Selector::Category(category)))
        .or_else(|| find(Selector::Category(Category::Other)))
        .unwrap_or_default()
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.src.as_bytes().get(self.pos).copied()
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    /// Texto y variables hasta el final o, dentro de una forma, hasta su `}`.
    fn parts(&mut self, in_form: bool) -> Result<Vec<Part<'a>>, String> {
        let mut parts = Vec::new();
        let mut start = self.pos;
        loop {
            let Some(c) = self.peek() else { break };
            let special = c == b'{' || c == b'}' || (in_form && c == b'#');
            if !special {
                self.pos += 1;
                continue;
            }
            if start < self.pos {
                parts.push(Part::Text(&self.src[start..self.pos]));
            }
            match c {
                b'{' if self.rest().starts_with("{{") => {
                    parts.push(Part::Text(&self.src[self.pos..self.pos + 1]));
                    self.pos += 2;
                }
                b'}' if in_form => return Ok(parts),
                b'}' if self.rest().starts_with("}}") => {
                    parts.push(Part::Text(&self.src[self.pos..self.pos + 1]));
                    self.pos += 2;
                }
                b'}' => return Ok(parts),
                b'#' => {
                    parts.push(Part::Count);
                    self.pos += 1;
                }
                _ => parts.push(self.placeholder()?),
            }
            start = self.pos;
        }
        if in_form {
            return Err("una forma de plural sin cerrar".into());
        }
        if start < self.pos {
            parts.push(Part::Text(&self.src[start..self.pos]));
        }
        Ok(parts)
    }

    /// `{nombre}` o `{nombre, plural, …}`, con el cursor en la `{`.
    fn placeholder(&mut self) -> Result<Part<'a>, String> {
        self.pos += 1;
        let name = self.word();
        let valid = name.starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
            && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if !valid {
            return Err(format!("«{{{name}…» no es una variable válida (minúsculas, cifras y «_»; «{{{{» para una llave)"));
        }
        self.spaces();
        match self.peek() {
            Some(b'}') => {
                self.pos += 1;
                return Ok(Part::Var(name));
            }
            Some(b',') => self.pos += 1,
            _ => return Err(format!("«{{{name}» sin cerrar")),
        }
        self.spaces();
        let kind = self.word();
        if kind != "plural" {
            return Err(format!("«{{{name}, {kind}»: sólo se admite «plural»"));
        }
        self.spaces();
        if self.peek() != Some(b',') {
            return Err(format!("«{{{name}, plural» necesita «,» y sus formas"));
        }
        self.pos += 1;

        let mut forms = Vec::new();
        loop {
            self.spaces();
            match self.peek() {
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                None => return Err(format!("«{{{name}, plural, …» sin cerrar")),
                _ => {}
            }
            let selector = self.selector(name)?;
            if forms.iter().any(|(s, _)| *s == selector) {
                return Err(format!("«{{{name}, plural}}»: la forma {} está repetida", show(selector)));
            }
            self.spaces();
            if self.peek() != Some(b'{') {
                return Err(format!("«{{{name}, plural}}»: falta «{{» tras {}", show(selector)));
            }
            self.pos += 1;
            let parts = self.parts(true)?;
            self.pos += 1; // la `}` de la forma
            forms.push((selector, parts));
        }
        if !forms.iter().any(|(s, _)| *s == Selector::Category(Category::Other)) {
            return Err(format!("«{{{name}, plural}}» necesita la forma «other»"));
        }
        Ok(Part::Plural { var: name, forms })
    }

    fn selector(&mut self, var: &str) -> Result<Selector, String> {
        if self.peek() == Some(b'=') {
            self.pos += 1;
            let digits = self.word();
            return digits.parse().map(Selector::Exact).map_err(|_| format!("«{{{var}, plural}}»: «={digits}» no es un número"));
        }
        let word = self.word();
        Category::from_name(word)
            .map(Selector::Category)
            .ok_or_else(|| format!("«{{{var}, plural}}»: «{word}» no es una categoría (zero, one, two, few, many, other o =N)"))
    }

    fn word(&mut self) -> &'a str {
        let start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_') {
            self.pos += 1;
        }
        &self.src[start..self.pos]
    }

    fn spaces(&mut self) {
        while self.peek().is_some_and(|c| c.is_ascii_whitespace()) {
            self.pos += 1;
        }
    }
}

pub fn show(selector: Selector) -> String {
    match selector {
        Selector::Exact(n) => format!("={n}"),
        Selector::Category(c) => c.name().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_and_variables() {
        assert_eq!(parse("Hola, {user}").unwrap(), [Part::Text("Hola, "), Part::Var("user")]);
        assert_eq!(parse("{{x}} #").unwrap(), [Part::Text("{"), Part::Text("x"), Part::Text("}"), Part::Text(" #")]);
    }

    #[test]
    fn plurals_with_categories_exact_values_and_count() {
        let parts = parse("{title} (+{n, plural, =1 {uno} one {# directo} other {# directos}})").unwrap();
        assert_eq!(variables(&parts), [("title", Use::Shown), ("n", Use::Counted)]);
        let Part::Plural { forms, .. } = &parts[2] else { panic!("{parts:?}") };
        assert_eq!(choose(forms, 1, Category::One), [Part::Text("uno")]);
        assert_eq!(choose(forms, 21, Category::One), [Part::Count, Part::Text(" directo")]);
        assert_eq!(choose(forms, 5, Category::Many), [Part::Count, Part::Text(" directos")], "sin many, other");
    }

    #[test]
    fn a_counted_variable_can_also_be_shown() {
        let parts = parse("{n} · {n, plural, one {uno} other {varios}}").unwrap();
        assert_eq!(variables(&parts), [("n", Use::Counted)]);
    }

    #[test]
    fn malformed_messages_are_rejected() {
        for bad in ["{Name}", "{n", "a } b", "{n, select, a {b}}", "{n, plural, one {x}}", "{n, plural, lots {x} other {y}}", "{n, plural, one {x} one {y} other {z}}", "{n, plural, other {x"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}

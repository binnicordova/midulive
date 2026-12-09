//! Catálogos de la interfaz: lee `locales/<código>.json`, comprueba que todos
//! tienen las mismas claves y las mismas variables, y genera el código que
//! incluye `src/i18n.rs` (tablas de textos y las macros `tr!` y `tr_text!`).
//!
//! Cualquier fallo (clave que falta o sobra, variable mal escrita, llave sin
//! cerrar) para la compilación con la lista completa de problemas.

use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

/// En el orden de `Locale::ALL`. El primero es la referencia: el idioma en el
/// que se escriben los textos nuevos y contra el que se comparan los demás.
pub const LOCALES: [&str; 7] = ["es", "en", "fr", "pt", "ru", "de", "ja"];

struct Message {
    /// Las variables, en el orden en que aparecen en la referencia.
    args: Vec<String>,
    /// El texto en cada idioma, tal cual está en el catálogo.
    texts: Vec<String>,
}

pub fn generate(root: &Path, out: &Path) {
    let dir = root.join("locales");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut errors = Vec::new();

    let catalogs: Vec<BTreeMap<String, String>> = LOCALES
        .iter()
        .map(|code| {
            let path = dir.join(format!("{code}.json"));
            println!("cargo:rerun-if-changed={}", path.display());
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let json: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let mut flat = BTreeMap::new();
            match json {
                Value::Object(map) => flatten(code, "", map, &mut flat, &mut errors),
                _ => errors.push(format!("{code}.json: debe ser un objeto")),
            }
            flat
        })
        .collect();

    let reference = &catalogs[0];
    let mut messages = BTreeMap::new();
    for (key, text) in reference {
        if !is_key(key) {
            errors.push(format!("«{key}»: cada parte de la clave va en minúsculas, cifras y «_»"));
        }
        let args = placeholders(text).unwrap_or_else(|e| {
            errors.push(format!("{}.json «{key}»: {e}", LOCALES[0]));
            Vec::new()
        });
        let mut texts = vec![text.clone()];
        for (code, catalog) in LOCALES.iter().zip(&catalogs).skip(1) {
            let Some(text) = catalog.get(key) else {
                errors.push(format!("{code}.json: falta «{key}»"));
                continue;
            };
            match placeholders(text) {
                Ok(mut got) => {
                    let mut want = args.clone();
                    got.sort();
                    want.sort();
                    if got != want {
                        errors.push(format!("{code}.json «{key}»: usa {{{}}} y debe usar {{{}}}", got.join("}, {"), want.join("}, {")));
                    }
                }
                Err(e) => errors.push(format!("{code}.json «{key}»: {e}")),
            }
            texts.push(text.clone());
        }
        messages.insert(key.clone(), Message { args, texts });
    }
    for (code, catalog) in LOCALES.iter().zip(&catalogs).skip(1) {
        for key in catalog.keys().filter(|k| !reference.contains_key(*k)) {
            errors.push(format!("{code}.json: «{key}» no está en {}.json", LOCALES[0]));
        }
    }

    if !errors.is_empty() {
        panic!("\n\nlocales/*.json tiene {} problema(s):\n  {}\n\n", errors.len(), errors.join("\n  "));
    }
    std::fs::write(out.join("i18n_catalog.rs"), render(&messages)).unwrap();
}

fn flatten(code: &str, prefix: &str, map: Map<String, Value>, out: &mut BTreeMap<String, String>, errors: &mut Vec<String>) {
    for (name, value) in map {
        let key = if prefix.is_empty() { name } else { format!("{prefix}.{name}") };
        match value {
            Value::String(text) => {
                out.insert(key, text);
            }
            Value::Object(map) => flatten(code, &key, map, out, errors),
            _ => errors.push(format!("{code}.json «{key}»: debe ser un texto o un objeto")),
        }
    }
}

fn is_key(key: &str) -> bool {
    key.split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'))
}

/// Las variables `{nombre}` del texto, sin repetir y en orden. `{{` y `}}` son
/// llaves literales.
fn placeholders(text: &str) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
            }
            '{' => {
                let name: String = chars.by_ref().take_while(|&c| c != '}').collect();
                let valid = name.starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
                    && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
                if !valid {
                    return Err(format!("«{{{name}}}» no es una variable válida (minúsculas, cifras y «_»; «{{{{» para una llave)"));
                }
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            '}' => return Err("«}» sin abrir (escribe «}}» para una llave)".into()),
            _ => {}
        }
    }
    Ok(names)
}

/// `{{` → `{` y `}}` → `}`, para los textos sin variables.
fn unescape(text: &str) -> String {
    text.replace("{{", "{").replace("}}", "}")
}

/// `ui.main_view.stream_to` → `UiMainViewStreamTo`: nombre del struct de
/// argumentos, el que sale en los errores del compilador.
fn struct_name(key: &str) -> String {
    key.split(['.', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default()
        })
        .collect()
}

fn render(messages: &BTreeMap<String, Message>) -> String {
    let n = messages.len();
    let locales = LOCALES.len();
    let mut out = String::from("// Generado por build/i18n.rs a partir de locales/*.json. No editar.\n\n");

    writeln!(out, "pub(crate) const LOCALE_CODES: [&str; {locales}] = {LOCALES:?};\n").unwrap();

    writeln!(out, "pub(crate) static KEYS: [&str; {n}] = [").unwrap();
    for key in messages.keys() {
        writeln!(out, "    {key:?},").unwrap();
    }
    out.push_str("];\n\n");

    writeln!(out, "/// Por clave y por idioma: el texto listo si no tiene variables, la plantilla si las tiene.").unwrap();
    writeln!(out, "pub(crate) static TEXTS: [[&str; {locales}]; {n}] = [").unwrap();
    for message in messages.values() {
        let texts: Vec<String> =
            message.texts.iter().map(|t| if message.args.is_empty() { unescape(t) } else { t.clone() }).collect();
        writeln!(out, "    {texts:?},").unwrap();
    }
    out.push_str("];\n\n");

    writeln!(out, "/// Las variables de cada clave, en el orden en que `format` recibe sus valores.").unwrap();
    writeln!(out, "pub(crate) static ARGS: [&[&str]; {n}] = [").unwrap();
    for message in messages.values() {
        writeln!(out, "    &{:?},", message.args).unwrap();
    }
    out.push_str("];\n\n");

    out.push_str("/// Un struct por clave con variables: el compilador comprueba que se pasan todas y ninguna más.\n");
    out.push_str("#[doc(hidden)]\npub mod args {\n");
    let mut seen = std::collections::HashSet::new();
    for (key, message) in messages.iter().filter(|(_, m)| !m.args.is_empty()) {
        let name = struct_name(key);
        assert!(seen.insert(name.clone()), "dos claves dan el mismo struct {name}");
        let generics: Vec<String> = (0..message.args.len()).map(|i| format!("T{i}")).collect();
        let fields: Vec<String> = message.args.iter().zip(&generics).map(|(a, t)| format!("pub {a}: {t}")).collect();
        writeln!(out, "    pub struct {name}<{}> {{ {} }}", generics.join(", "), fields.join(", ")).unwrap();
    }
    out.push_str("}\n\n");

    out.push_str(
        "/// El texto de una clave en el idioma actual: `tr!(\"common.cancel\")` da un\n\
         /// `&'static str`; `tr!(\"common.stream_to\", { destination: dest.name })` da\n\
         /// un `String`. Las variables siguen la sintaxis de un struct: `{ n }` equivale\n\
         /// a `{ n: n }`, en cualquier orden. Los valores sólo se toman prestados y\n\
         /// basta con que implementen `Display`. Una clave que no existe, o variables\n\
         /// que no son las suyas, no compilan.\n",
    );
    out.push_str("macro_rules! tr {\n");
    for (index, (key, message)) in messages.iter().enumerate() {
        if message.args.is_empty() {
            writeln!(out, "    ({key:?}) => {{ $crate::i18n::Key::__new({index}).get() }};").unwrap();
            writeln!(
                out,
                "    ({key:?}, $($rest:tt)*) => {{ compile_error!(concat!(\"i18n: «\", {key:?}, \"» no lleva variables\")) }};"
            )
            .unwrap();
        } else {
            let name = struct_name(key);
            let values: Vec<String> =
                message.args.iter().map(|a| format!("&args.{a} as &dyn ::core::fmt::Display")).collect();
            writeln!(
                out,
                "    ({key:?}, {{ $($name:ident $(: $value:expr)?),* $(,)? }}) => {{{{ \
                 let args = $crate::i18n::args::{name} {{ $($name: &__tr_arg!($name $(, $value)?)),* }}; \
                 $crate::i18n::Key::__new({index}).format(&[{}]) }}}};",
                values.join(", ")
            )
            .unwrap();
            writeln!(
                out,
                "    ({key:?} $($rest:tt)*) => {{ compile_error!(concat!(\"i18n: «\", {key:?}, \"» necesita {{ {} }}\")) }};",
                message.args.join(", ")
            )
            .unwrap();
        }
    }
    out.push_str("    ($key:literal $($rest:tt)*) => { compile_error!(concat!(\"i18n: la clave «\", $key, \"» no está en locales/*.json\")) };\n");
    out.push_str("}\n\n");

    out.push_str(
        "/// Una clave sin variables como [`Text`], para guardarla en tablas (también\n\
         /// en `const`) y traducirla al mostrarla.\n",
    );
    out.push_str("macro_rules! tr_text {\n");
    for (index, (key, message)) in messages.iter().enumerate() {
        if message.args.is_empty() {
            writeln!(out, "    ({key:?}) => {{ $crate::i18n::Text::key($crate::i18n::Key::__new({index})) }};").unwrap();
        }
    }
    out.push_str("    ($key:literal) => { compile_error!(concat!(\"i18n: la clave «\", $key, \"» no está en locales/*.json o tiene variables\")) };\n");
    out.push_str("}\n");
    out
}

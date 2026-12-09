//! Accesibilidad: lo que lee VoiceOver de los controles sin texto propio.
//!
//! Los botones de icono se describen con [`Hint::hint`], que pone el mismo
//! texto en el tooltip y en el nombre accesible: quien ve el icono y quien usa
//! VoiceOver reciben la misma explicación, en el idioma de la interfaz. Los
//! controles con una etiqueta al lado van dentro de un [`group`] con esa
//! etiqueta, que VoiceOver lee al llegar al control.

use gpui_kit::component::button::Button;
use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::*;
use gpui_kit::*;

/// Tooltip y nombre accesible a la vez, con el mismo texto.
pub trait Hint: Sized {
    fn hint(self, text: impl Into<SharedString>) -> Self;
}

impl Hint for Button {
    fn hint(mut self, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        self.interactivity().set_aria_label(text.clone());
        self.tooltip(text)
    }
}

impl Hint for Switch {
    fn hint(self, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        self.accessibility_label(text.clone()).tooltip(text)
    }
}

/// Un grupo con nombre (y, si la hay, la explicación de debajo) para un
/// control y su etiqueta visible. El id sale de la etiqueta: no se repite
/// dentro de una misma pestaña de Ajustes.
pub fn group(label: &'static str, description: Option<&'static str>) -> Stateful<Div> {
    div()
        .id(SharedString::from(label))
        .role(Role::Group)
        .aria_label(label)
        .when_some(description, |el, description| el.aria_description(description))
}


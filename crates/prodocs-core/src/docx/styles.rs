//! Los estilos de un documento (`styles.xml`) y las propiedades de párrafo y de letra, que se
//! escriben igual en ellos que en el texto.

use std::collections::HashMap;

use crate::rich::Align;
use crate::xlsx::Error;
use crate::xlsx::xml::{Element, Xml, name, prefixed_attribute};

/// Cuántos estilos basados unos en otros se siguen.
const MAX_CHAIN: usize = 16;

/// El aspecto de la letra que se enseña. Lo que no se dice, lo pone lo que hay debajo.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Look {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub caps: Option<bool>,
    pub hidden: Option<bool>,
}

impl Look {
    /// Lo de `self` y, donde no diga nada, lo de `base`.
    pub fn over(self, base: Look) -> Look {
        Look {
            bold: self.bold.or(base.bold),
            italic: self.italic.or(base.italic),
            caps: self.caps.or(base.caps),
            hidden: self.hidden.or(base.hidden),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct ParagraphProperties {
    pub style: Option<String>,
    /// El nivel de esquema: 0 a 8 es un título; 9, texto.
    pub outline: Option<u8>,
    pub align: Option<Align>,
    /// La lista a la que pertenece y su nivel, desde 0.
    pub list: Option<String>,
    pub level: Option<u8>,
}

#[derive(Debug, Default)]
pub(super) struct Style {
    /// En minúsculas. Los de Word no cambian con el idioma: `heading 1`, `title`.
    pub name: String,
    based_on: Option<String>,
    pub paragraph: ParagraphProperties,
    look: Look,
}

#[derive(Debug, Default)]
pub(super) struct Styles {
    /// La letra de lo que no dice nada.
    pub defaults: Look,
    /// El estilo de los párrafos que no nombran ninguno.
    pub default_paragraph: Option<String>,
    map: HashMap<String, Style>,
}

impl Styles {
    pub fn get(&self, id: &str) -> Option<&Style> {
        self.map.get(id)
    }

    /// El estilo `id` y los estilos en los que se basa, del más concreto al más general.
    pub fn chain(&self, id: Option<&str>) -> Vec<&Style> {
        let mut chain = Vec::new();
        let mut next = id;
        while let Some(style) = next.and_then(|id| self.map.get(id)) {
            if chain.len() == MAX_CHAIN {
                break;
            }
            chain.push(style);
            next = style.based_on.as_deref();
        }
        chain
    }

    /// El aspecto que pone el estilo `id`.
    pub fn look(&self, id: Option<&str>) -> Look {
        self.chain(id)
            .iter()
            .fold(Look::default(), |look, style| look.over(style.look))
    }
}

/// El atributo `w:val`.
pub(super) fn val(element: &Element<'_>) -> Option<String> {
    prefixed_attribute(element, "val").map(|value| value.into_owned())
}

/// Una propiedad que se pone y se quita: sin valor, está puesta.
pub(super) fn on(element: &Element<'_>) -> bool {
    !matches!(
        val(element).as_deref(),
        Some("0" | "false" | "off" | "none")
    )
}

/// Lee el `w:pPr` en curso.
pub(super) fn paragraph_properties(xml: &mut Xml<'_>) -> Result<ParagraphProperties, Error> {
    let mut properties = ParagraphProperties::default();
    while let Some(element) = xml.child()? {
        match name(&element) {
            "numPr" => {
                while let Some(inside) = xml.child()? {
                    match name(&inside) {
                        "numId" => properties.list = val(&inside),
                        "ilvl" => {
                            properties.level = val(&inside).and_then(|level| level.parse().ok());
                        }
                        _ => {}
                    }
                    xml.skip()?;
                }
                continue;
            }
            "pStyle" => properties.style = val(&element),
            "outlineLvl" => {
                properties.outline = val(&element).and_then(|level| level.parse().ok());
            }
            "jc" => {
                properties.align = Some(match val(&element).as_deref() {
                    Some("center") => Align::Center,
                    Some("right" | "end") => Align::Right,
                    _ => Align::Left,
                });
            }
            _ => {}
        }
        xml.skip()?;
    }
    Ok(properties)
}

/// Lee el `w:rPr` en curso: el aspecto y el estilo de letra que nombra.
pub(super) fn run_properties(xml: &mut Xml<'_>) -> Result<(Look, Option<String>), Error> {
    let mut look = Look::default();
    let mut style = None;
    while let Some(element) = xml.child()? {
        match name(&element) {
            "b" => look.bold = Some(on(&element)),
            "i" => look.italic = Some(on(&element)),
            // Las versalitas se ven como mayúsculas.
            "caps" | "smallCaps" => {
                look.caps = Some(on(&element) || look.caps == Some(true));
            }
            "vanish" => look.hidden = Some(on(&element)),
            "rStyle" => style = val(&element),
            _ => {}
        }
        xml.skip()?;
    }
    Ok((look, style))
}

fn style(xml: &mut Xml<'_>) -> Result<Style, Error> {
    let mut style = Style::default();
    while let Some(element) = xml.child()? {
        match name(&element) {
            "pPr" => {
                style.paragraph = paragraph_properties(xml)?;
                continue;
            }
            "rPr" => {
                style.look = run_properties(xml)?.0;
                continue;
            }
            "name" => style.name = val(&element).unwrap_or_default().to_lowercase(),
            "basedOn" => style.based_on = val(&element),
            _ => {}
        }
        xml.skip()?;
    }
    Ok(style)
}

pub(super) fn read(xml: &str, part: &str) -> Result<Styles, Error> {
    let mut xml = Xml::new(xml, part);
    xml.root()?;
    let mut styles = Styles::default();
    while let Some(element) = xml.child()? {
        match name(&element) {
            "docDefaults" => {
                while let Some(defaults) = xml.child()? {
                    if name(&defaults) != "rPrDefault" {
                        xml.skip()?;
                        continue;
                    }
                    while let Some(inside) = xml.child()? {
                        if name(&inside) == "rPr" {
                            styles.defaults = run_properties(&mut xml)?.0;
                        } else {
                            xml.skip()?;
                        }
                    }
                }
            }
            "style" => {
                let id = prefixed_attribute(&element, "styleId").map(|id| id.into_owned());
                let is_default = prefixed_attribute(&element, "type").as_deref()
                    == Some("paragraph")
                    && matches!(
                        prefixed_attribute(&element, "default").as_deref(),
                        Some("1" | "true" | "on")
                    );
                let style = style(&mut xml)?;
                if let Some(id) = id {
                    if is_default {
                        styles.default_paragraph = Some(id.clone());
                    }
                    styles.map.insert(id, style);
                }
            }
            _ => xml.skip()?,
        }
    }
    xml.finish()?;
    Ok(styles)
}

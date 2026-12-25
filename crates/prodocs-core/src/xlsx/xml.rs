//! Recorrer el XML de una parte del libro, elemento a elemento.

use std::borrow::Cow;

use quick_xml::events::attributes::Attribute;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use super::Error;

pub(super) type Element<'a> = BytesStart<'a>;

enum Node<'a> {
    Start(Element<'a>),
    Text(Cow<'a, str>),
    End,
}

/// El lector de una parte. Todo lo que no se entiende, incluido un documento cortado, es
/// [`Error::Damaged`] con el nombre de la parte.
pub(super) struct Xml<'a> {
    reader: Reader<&'a [u8]>,
    part: &'a str,
    depth: usize,
}

impl<'a> Xml<'a> {
    pub fn new(text: &'a str, part: &'a str) -> Self {
        let mut reader = Reader::from_str(text);
        // `<c/>` se recorre igual que `<c></c>`.
        reader.config_mut().expand_empty_elements = true;
        Xml {
            reader,
            part,
            depth: 0,
        }
    }

    pub fn damaged(&self) -> Error {
        Error::Damaged(self.part.to_owned())
    }

    fn next(&mut self) -> Result<Option<Node<'a>>, Error> {
        loop {
            let event = self.reader.read_event().map_err(|_| self.damaged())?;
            let node = match event {
                Event::Start(element) => {
                    self.depth += 1;
                    Node::Start(element)
                }
                Event::End(_) => {
                    self.depth = self.depth.checked_sub(1).ok_or_else(|| self.damaged())?;
                    Node::End
                }
                Event::Text(text) => Node::Text(text.xml10_content()),
                Event::CData(text) => Node::Text(text.xml10_content()),
                // `&amp;` y `&#10;` llegan aparte del texto que las rodea.
                Event::GeneralRef(reference) => {
                    let character = reference.resolve_char_ref().map_err(|_| self.damaged())?;
                    let text = match character {
                        Some(character) => Cow::Owned(character.to_string()),
                        None => quick_xml::escape::resolve_predefined_entity(&reference)
                            .ok_or_else(|| self.damaged())?
                            .into(),
                    };
                    Node::Text(text)
                }
                Event::Eof if self.depth == 0 => return Ok(None),
                Event::Eof => return Err(self.damaged()),
                _ => continue,
            };
            return Ok(Some(node));
        }
    }

    /// El elemento que envuelve el documento.
    pub fn root(&mut self) -> Result<Element<'a>, Error> {
        loop {
            match self.next()? {
                Some(Node::Start(element)) => return Ok(element),
                Some(Node::Text(_)) => {}
                Some(Node::End) | None => return Err(self.damaged()),
            }
        }
    }

    /// El siguiente hijo del elemento en curso, o `None` cuando este se cierra. Cada hijo hay
    /// que recorrerlo entero (con esta función, [`Xml::content`] o [`Xml::skip`]) antes de
    /// pedir el siguiente.
    pub fn child(&mut self) -> Result<Option<Element<'a>>, Error> {
        loop {
            match self.next()? {
                Some(Node::Start(element)) => return Ok(Some(element)),
                Some(Node::Text(_)) => {}
                Some(Node::End) => return Ok(None),
                None => return Err(self.damaged()),
            }
        }
    }

    /// Añade a `out` el texto del elemento en curso, hasta que se cierra.
    pub fn content(&mut self, out: &mut String) -> Result<(), Error> {
        let outside = self.depth.checked_sub(1).ok_or_else(|| self.damaged())?;
        while self.depth > outside {
            match self.next()? {
                Some(Node::Text(text)) if self.depth == outside + 1 => out.push_str(&text),
                Some(_) => {}
                None => return Err(self.damaged()),
            }
        }
        Ok(())
    }

    /// Pasa de largo el elemento en curso.
    pub fn skip(&mut self) -> Result<(), Error> {
        let outside = self.depth.checked_sub(1).ok_or_else(|| self.damaged())?;
        while self.depth > outside {
            if self.next()?.is_none() {
                return Err(self.damaged());
            }
        }
        Ok(())
    }

    /// Comprueba que lo que queda del documento está bien y entero.
    pub fn finish(&mut self) -> Result<(), Error> {
        while self.next()?.is_some() {}
        Ok(())
    }
}

/// El nombre de un elemento, sin el prefijo de su espacio de nombres.
pub(super) fn name<'e>(element: &'e Element<'_>) -> &'e str {
    element.local_name().into_inner()
}

/// El atributo `name` de un elemento, sin prefijo.
pub(super) fn attribute<'e>(element: &'e Element<'_>, name: &str) -> Option<Cow<'e, str>> {
    element
        .attributes()
        .flatten()
        .find(|attribute| attribute.key.into_inner() == name)
        .and_then(value)
}

/// El atributo `name` de otro espacio de nombres, como `r:id`.
pub(super) fn prefixed_attribute<'e>(element: &'e Element<'_>, name: &str) -> Option<Cow<'e, str>> {
    element
        .attributes()
        .flatten()
        .find(|attribute| {
            attribute.key.prefix().is_some() && attribute.key.local_name().into_inner() == name
        })
        .and_then(value)
}

fn value(attribute: Attribute<'_>) -> Option<Cow<'_, str>> {
    attribute.normalized_value(XmlVersion::Implicit1_0).ok()
}

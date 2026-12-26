//! Küçük XML ağacı: öznitelikler ve önekleri atılmış adlar. Dış varlık çözülmez.

use crate::Error;
use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};

#[derive(Debug, Default)]
pub struct Node {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub text: String,
    pub kids: Vec<Node>,
}
/// Bundan derin ağaç okunmaz.
const DEPTH: usize = 200;

impl Node {
    pub fn child(&self, name: &str) -> Option<&Node> {
        self.kids.iter().find(|k| k.name == name)
    }
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.kids.iter().filter(move |k| k.name == name)
    }
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.0 == name).map(|a| &a.1[..])
    }
    pub fn value(&self, name: &str) -> Option<&str> {
        self.child(name).map(|k| k.text.trim())
    }
    /// Alt ağaçta bu addaki bütün düğümler, belge sırasıyla.
    pub fn deep<'a>(&'a self, name: &str, out: &mut Vec<&'a Node>) {
        for k in &self.kids {
            if k.name == name {
                out.push(k);
            }
            k.deep(name, out);
        }
    }
    /// Bütün metni, alt düğümlerinki dahil.
    pub fn full(&self) -> String {
        self.kids.iter().fold(self.text.clone(), |s, k| s + &k.full())
    }
}

pub fn parse(bytes: &[u8]) -> Result<Node, Error> {
    let text = match std::str::from_utf8(bytes) {
        Ok(s) => s.trim_start_matches('\u{feff}').to_owned(),
        Err(_) => {
            // bildirilen kodlama; yoksa Türkçe Windows
            let head = String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).to_lowercase();
            let label = head.split("encoding=").nth(1).and_then(|s| s.split(['"', '\'']).nth(1)).unwrap_or("windows-1254").to_owned();
            let e = encoding_rs::Encoding::for_label(label.as_bytes()).unwrap_or(encoding_rs::WINDOWS_1254);
            e.decode(bytes).0.into_owned()
        }
    };
    let mut r = Reader::from_str(&text);
    let local = |n: &str| n.rsplit(':').next().unwrap_or("").to_owned();
    let mut stack = vec![Node::default()];
    loop {
        match r.read_event().map_err(|_| Error::Broken)? {
            Event::Start(e) => {
                if stack.len() > DEPTH {
                    return Err(Error::Broken);
                }
                stack.push(open(&e, local(e.name().as_ref()), &local)?);
            }
            Event::Empty(e) => {
                let n = open(&e, local(e.name().as_ref()), &local)?;
                stack.last_mut().ok_or(Error::Broken)?.kids.push(n);
            }
            Event::End(_) => {
                let n = stack.pop().ok_or(Error::Broken)?;
                stack.last_mut().ok_or(Error::Broken)?.kids.push(n);
            }
            Event::Text(t) => {
                if let Some(n) = stack.last_mut() {
                    n.text.push_str(&t.xml_content(XmlVersion::Implicit1_0));
                }
            }
            Event::CData(t) => {
                if let Some(n) = stack.last_mut() {
                    n.text.push_str(&t);
                }
            }
            Event::GeneralRef(e) => {
                let c = e.resolve_char_ref().ok().flatten().or(match &*e {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    _ => None,
                });
                if let (Some(n), Some(c)) = (stack.last_mut(), c) {
                    n.text.push(c);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    match (stack.pop(), stack.is_empty()) {
        (Some(mut root), true) => root.kids.pop().ok_or(Error::Broken),
        _ => Err(Error::Broken),
    }
}

fn open(e: &quick_xml::events::BytesStart, name: String, local: &dyn Fn(&str) -> String) -> Result<Node, Error> {
    let mut n = Node { name, ..Default::default() };
    for a in e.attributes() {
        let a = a.map_err(|_| Error::Broken)?;
        let v = a.normalized_value(XmlVersion::Implicit1_0).map_err(|_| Error::Broken)?;
        n.attrs.push((local(a.key.as_ref()), v.into_owned()));
    }
    Ok(n)
}

/// Metin ve öznitelik değeri; XML 1.0'da yeri olmayan denetim karakteri boşluk olur.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' => out.push(c),
            '\0'..='\x1f' | '\u{fffe}' | '\u{ffff}' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

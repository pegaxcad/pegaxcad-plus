//! Tablodan bağımsız nesne: düzenlerken değiştirilir, projeye yazılır. Adlar (katman, çizgi tipi, stil) sıra değil metindir.

use crate::document::{Common, Datum, Document, EntRef, FLAG_DELETED, FLAG_FROZEN};
use crate::hatch::Hatch;
use crate::{Kind, NameId};
use serde::{Deserialize, Serialize};

/// JSON'da NaN yoktur: `null` yazılır.
mod nan {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub fn serialize<S: Serializer>(v: &[f64], s: S) -> Result<S::Ok, S::Error> {
        v.iter().map(|v| v.is_finite().then_some(*v)).collect::<Vec<_>>().serialize(s)
    }
    pub fn deserialize<'d, D: Deserializer<'d>>(d: D) -> Result<Vec<f64>, D::Error> {
        Ok(Vec::<Option<f64>>::deserialize(d)?.into_iter().map(|v| v.unwrap_or(f64::NAN)).collect())
    }
    pub mod option {
        use super::*;
        pub fn serialize<S: Serializer>(v: &Option<Vec<f64>>, s: S) -> Result<S::Ok, S::Error> {
            v.as_ref().map(|v| v.iter().map(|v| v.is_finite().then_some(*v)).collect::<Vec<_>>()).serialize(s)
        }
        pub fn deserialize<'d, D: Deserializer<'d>>(d: D) -> Result<Option<Vec<f64>>, D::Error> {
            super::deserialize(d).map(Some)
        }
    }
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}
fn by_layer() -> i32 {
    256
}
fn is_by_layer(c: &i32) -> bool {
    *c == 256
}
fn one() -> f64 {
    1.0
}
fn is_one(v: &f64) -> bool {
    *v == 1.0
}
fn up() -> [f64; 3] {
    [0.0, 0.0, 1.0]
}
fn is_up(n: &[f64; 3]) -> bool {
    *n == up()
}

/// Alanların düzeni [`Kind`]'dadır.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    #[serde(default = "by_layer", skip_serializing_if = "is_by_layer")]
    pub color: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub true_color: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lineweight: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linetype: Option<String>,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub linetype_scale: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub flags: u8,
    #[serde(default = "up", skip_serializing_if = "is_up")]
    pub normal: [f64; 3],
    /// OCS kotu
    #[serde(default, skip_serializing_if = "is_default")]
    pub ocs_z: f64,
    #[serde(with = "nan")]
    pub f: Vec<f64>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub i: Vec<i32>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub s: Vec<Option<String>>,
    /// yazı stili; `i` içindeki sıranın adı
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub width: f64,
    /// [`EntRef::widths`]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widths: Option<Vec<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// [`EntRef::elevation`]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<Vec<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hatch: Option<Hatch>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "nan::option")]
    pub outline: Option<Vec<f64>>,
    /// [`EntRef::order`]
    #[serde(default, skip_serializing_if = "is_default")]
    pub order: i32,
    /// [`EntRef::transparency`]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transparency: Option<i8>,
    /// [`EntRef::data`]
    #[serde(default, skip_serializing_if = "is_default")]
    pub data: Vec<Datum>,
}

/// Yazı stili adının `ints` içindeki yeri.
fn style_at(k: Kind) -> Option<usize> {
    match k {
        Kind::Text | Kind::Attrib | Kind::Attdef => Some(3),
        Kind::MText => Some(2),
        _ => None,
    }
}

impl Entity {
    /// Katmanın renginde, düz nesne.
    pub fn new(kind: Kind, f: Vec<f64>, i: Vec<i32>) -> Entity {
        let c = Common::on(NameId::NONE);
        Entity {
            kind,
            layer: None,
            color: c.color,
            true_color: None,
            lineweight: None,
            linetype: None,
            linetype_scale: 1.0,
            flags: 0,
            normal: up(),
            ocs_z: 0.0,
            f,
            i,
            s: vec![],
            style: None,
            width: 0.0,
            widths: None,
            tag: None,
            z: None,
            clip: None,
            hatch: None,
            outline: None,
            order: 0,
            transparency: None,
            data: vec![],
        }
    }
    /// Aynı görünümde, başka geometride nesne.
    pub fn like(&self, kind: Kind, f: Vec<f64>, i: Vec<i32>) -> Entity {
        Entity {
            kind,
            f,
            i,
            s: vec![],
            style: None,
            width: 0.0,
            widths: None,
            tag: None,
            z: None,
            clip: None,
            hatch: None,
            outline: None,
            normal: up(),
            ocs_z: 0.0,
            ..self.clone()
        }
    }
    pub fn of(doc: &Document, e: &EntRef) -> Entity {
        let name = |n: NameId| doc.name(n).map(str::to_owned);
        let (normal, ocs_z) = e.normal().unwrap_or((up(), 0.0));
        let mut i = e.ints().to_vec();
        let style = style_at(e.kind()).and_then(|k| name(NameId(std::mem::replace(&mut i[k], -1) as u32)));
        Entity {
            kind: e.kind(),
            layer: name(e.layer()),
            color: e.color(),
            true_color: e.true_color(),
            lineweight: e.lineweight(),
            linetype: name(e.linetype()),
            linetype_scale: e.linetype_scale(),
            flags: e.flags() & !(FLAG_DELETED | FLAG_FROZEN),
            normal,
            ocs_z,
            f: e.f().to_vec(),
            i,
            s: (0..).map_while(|k| e.has_str(k).then(|| e.str(k).map(str::to_owned))).collect(),
            style,
            width: e.width(),
            widths: e.widths().map(<[f64]>::to_vec),
            tag: e.tag().and_then(name),
            z: e.elevation(),
            clip: e.clip().map(<[f64]>::to_vec),
            hatch: e.hatch().cloned(),
            outline: e.own_outline().map(<[f64]>::to_vec),
            order: e.order(),
            transparency: e.transparency(),
            data: e.data().to_vec(),
        }
    }
}

impl Document {
    /// Nesneyi model alanının sonuna ekler; sırasını verir.
    pub fn push(&mut self, x: &Entity) -> u32 {
        let mut name = |s: &Option<String>| s.as_ref().map_or(NameId::NONE, |s| self.intern(s));
        let (layer, linetype, style, tag) = (name(&x.layer), name(&x.linetype), name(&x.style), x.tag.as_ref().map(|t| self.intern(t)));
        let t = &mut self.entities;
        t.push_fs(&x.f);
        for (k, v) in x.i.iter().enumerate() {
            t.push_i(if style_at(x.kind) == Some(k) { style.0 as i32 } else { *v });
        }
        // eski proje dosyasındaki eğrinin derecesi ve düğümü yoktur
        if x.kind == Kind::Spline {
            (x.i.len()..6).for_each(|_| t.push_i(0));
        }
        x.s.iter().for_each(|s| t.push_str(s.as_deref().as_ref().map(std::slice::from_ref)));
        let c = Common {
            layer,
            color: x.color,
            true_color: x.true_color,
            lineweight: x.lineweight,
            linetype,
            linetype_scale: x.linetype_scale,
            flags: x.flags,
            normal: x.normal,
            elevation: x.ocs_z,
        };
        let id = t.finish(x.kind, &c, t.len() as u32);
        if x.width != 0.0 {
            t.set_width(id, x.width);
        }
        if let Some(w) = &x.widths {
            t.set_widths(id, w.clone());
        }
        if let Some(tag) = tag {
            t.set_tag(id, tag);
        }
        if let Some(z) = x.z {
            t.set_elevation(id, z);
        }
        if let Some(c) = &x.clip {
            t.set_clip(id, c.clone());
        }
        if let Some(h) = &x.hatch {
            t.set_hatch(id, h.clone());
        }
        if let Some(o) = &x.outline {
            t.set_outline(id, o.clone());
        }
        if x.order != 0 {
            t.set_order(id, x.order);
        }
        if let Some(v) = x.transparency {
            t.set_transparency(id, v);
        }
        if !x.data.is_empty() {
            t.set_data(id, x.data.clone());
        }
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Belgeden alınıp geri eklenen nesne, bütün seyrek alanlarıyla aynıdır; JSON'dan da öyle döner.
    #[test]
    fn round_trip() {
        let mut x = Entity::new(Kind::Text, vec![1.0, 2.0, f64::NAN, 2.5, 30.0, 1.0, 0.0, 3.0, 4.0], vec![0, 1, 1, -1, 0]);
        x.layer = Some("Yazı".into());
        x.style = Some("ROMANS".into());
        x.s = vec![Some("Şev".into()), None];
        x.tag = Some("AD".into());
        x.z = Some(812.5);
        x.normal = [0.0, 0.0, -1.0];
        x.ocs_z = 4.0;
        x.outline = Some(vec![1.0, f64::NAN]);
        x.true_color = Some(0x0012_3456);
        x.order = -2;
        x.transparency = Some(40);
        x.data = vec![("malik".into(), "Ali".into())];
        x.hatch = Some(Hatch { loops: vec![vec![0.1, 0.2]], solid: true, ..Default::default() });
        let mut doc = Document::default();
        doc.push(&Entity::new(Kind::Line, vec![0.0; 6], vec![]));
        let id = doc.push(&x);
        let same = |y: &Entity| assert_eq!(format!("{x:?}"), format!("{y:?}"));
        same(&Entity::of(&doc, &doc.entities.get(id as usize)));
        let json = serde_json::to_string(&x).unwrap();
        same(&serde_json::from_str(&json).unwrap());
        doc.entities.set_deleted(id, true);
        assert!(doc.entities.get(id as usize).is_hidden());
        same(&Entity::of(&doc, &doc.entities.get(id as usize)));
    }
}

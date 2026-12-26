//! Katman standardı: hangi katmanlar olmalı, nasıl görünmeli, içinde ne durmalı. Paket bir JSON dosyasıdır; kitaplık
//! uygulamanın veri klasöründedir (`firma`, `musteri`). Hazır gelenler (`standartlar.json`) kurumların resmî listesi değil,
//! düzenlenebilir başlangıçtır.

use crate::task::{value, TaskError};
use crate::template::{place, Group};
use pegax_edit::{fold, type_of, Done, Editor, Fault, LayerStyle, Request, Tables};
use pegax_model::{EntRef, Layer};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Standard {
    pub name: String,
    pub description: String,
    /// nesne rengini, çizgi tipini, kalınlığını ve saydamlığını katmanından almalı
    pub by_layer: bool,
    /// yazı, ölçü ve etiket stilleri
    #[serde(skip_serializing_if = "no_styles")]
    pub styles: Tables,
    pub layers: Vec<Rule>,
}
fn no_styles(t: &Tables) -> bool {
    *t == Tables::default()
}
/// Bir katman; yazılmamış özellik serbesttir.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Rule {
    /// `*` her şeyin yerini tutar: `MEVCUT_*`
    pub name: String,
    /// bu katmanın başka çizimlerdeki adları; `*` olabilir
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    /// RGB
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linetype: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lineweight: Option<i32>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// katmanda durabilecek türler; boşsa hepsi
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<String>,
}

/// Uymayan katman.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Odd {
    pub name: String,
    /// standartta yok
    pub unknown: bool,
    /// olması gereken ad, bulunabildiyse
    pub to: Option<String>,
    /// ayrılan özellikler: `color`, `linetype`, `lineweight`
    pub props: Vec<&'static str>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Report {
    pub layers: Vec<Odd>,
    /// özelliği katmanından gelmeyen nesne
    pub own: usize,
    /// bu katmanda durmaması gereken türde nesne
    pub kind: usize,
    /// uymayan nesnelerden ilk [`IDS`]'i
    pub ids: Vec<u32>,
}
const IDS: usize = 100_000;

/// `*` ile ayrılmış parçalar; ikisi de `fold`'lanmış.
fn like(pattern: &str, s: &str) -> bool {
    let v: Vec<&str> = pattern.split('*').collect();
    let [first, middle @ .., last] = &v[..] else { return pattern == s };
    let Some(mut rest) = s.strip_prefix(first) else { return false };
    for p in middle {
        let Some(k) = rest.find(p) else { return false };
        rest = &rest[k + p.len()..];
    }
    rest.ends_with(last)
}
/// Yazım ayrılığını siler: boşluk, alt çizgi, tire, Türkçe harf.
fn plain(s: &str) -> String {
    fold(s).chars().filter(|c| !matches!(c, ' ' | '_' | '-' | '.')).collect()
}
fn has_own(e: &EntRef, doc: &pegax_model::Document) -> bool {
    let free = doc.name(e.linetype()).is_none_or(|n| n.is_empty() || n.eq_ignore_ascii_case("bylayer"));
    e.color() != 256 || !free || e.lineweight().is_some_and(|w| w != -1) || e.transparency().is_some()
}

/// `from`'dakileri adıyla ekler; aynı adlı olan yalnız `replace` ise değişir. Eklenen ve değişen sayısı.
pub(crate) fn join<T: Clone + PartialEq>(to: &mut Vec<T>, from: &[T], name: fn(&T) -> &str, replace: bool) -> usize {
    let mut n = 0;
    for s in from {
        match to.iter().position(|x| fold(name(x)) == fold(name(s))) {
            Some(k) if replace && to[k] != *s => to[k] = s.clone(),
            Some(_) => continue,
            None => to.push(s.clone()),
        }
        n += 1;
    }
    n
}

impl Standard {
    /// Paketin yıldızsız katmanlarını çizimde açar; olanların özelliği yalnız `replace` ise değişir. Değişen katman sayısı.
    pub fn bring_layers(&self, e: &mut Editor, replace: bool) -> Result<usize, Fault> {
        let list: Vec<(String, LayerStyle)> = (self.layers.iter().filter(|r| !r.name.contains('*')))
            .filter_map(|r| {
                let old = e.doc().layer_id(&r.name).map(|k| &e.doc().layers[k]).filter(|l| !l.more.gone);
                let same = |l: &Layer| {
                    r.color.is_none_or(|c| c & 0xFF_FFFF == l.color & 0xFF_FFFF)
                        && r.linetype.as_ref().is_none_or(|t| t.eq_ignore_ascii_case(tip(l)))
                        && r.lineweight.is_none_or(|w| w == l.saved.lineweight)
                        && (r.description.is_empty() || r.description == l.more.description)
                };
                if old.is_some_and(|l| !replace || same(l)) {
                    return None;
                }
                let s = LayerStyle {
                    color: r.color,
                    linetype: r.linetype.clone().filter(|t| old.is_none_or(|l| !t.eq_ignore_ascii_case(tip(l)))),
                    lineweight: r.lineweight,
                    description: Some(r.description.clone()).filter(|d| !d.is_empty()),
                    ..Default::default()
                };
                Some((r.name.clone(), s))
            })
            .collect();
        e.set_layers(&list)?;
        Ok(list.len())
    }

    pub fn valid(&self) -> bool {
        let name = |s: &str| !s.trim().is_empty() && s.chars().count() <= 120 && !s.chars().any(char::is_control);
        name(&self.name)
            && self.layers.len() <= 100_000
            && self.layers.iter().all(|l| {
                name(&l.name)
                    && !l.name.chars().any(|c| "<>/\\\":;?|=`,".contains(c))
                    && l.lineweight.is_none_or(|w| w == -3 || pegax_edit::LINEWEIGHTS.contains(&w))
            })
    }
    /// Çizimin katmanları paket olarak.
    pub fn of(e: &Editor, name: &str) -> Standard {
        let rule = |l: &Layer| Rule {
            name: l.name.clone(),
            color: Some(l.color & 0xFF_FFFF),
            linetype: Some(tip(l).to_owned()),
            lineweight: Some(l.saved.lineweight),
            description: l.more.description.clone(),
            ..Default::default()
        };
        let layers = e.doc().layers.iter().filter(|l| !l.more.gone && l.name != "0").map(rule).collect();
        Standard { name: name.to_owned(), layers, styles: e.tables().clone(), ..Default::default() }
    }
    /// Katmanların kuralları, tablo sırasıyla.
    fn rules(&self, layers: &[Layer]) -> Vec<Option<&Rule>> {
        let exact: HashMap<String, &Rule> = self.layers.iter().map(|r| (r.name.to_uppercase(), r)).collect();
        let open: Vec<(String, &Rule)> = self.layers.iter().filter(|r| r.name.contains('*')).map(|r| (fold(&r.name), r)).collect();
        let of = |l: &Layer| {
            let f = fold(&l.name);
            exact.get(&l.name.to_uppercase()).copied().or_else(|| open.iter().find(|(p, _)| like(p, &f)).map(|o| o.1))
        };
        layers.iter().map(of).collect()
    }
    /// Standartta olmayan katmanın olması gereken adı.
    fn meant(&self, name: &str) -> Option<&Rule> {
        let (f, p) = (fold(name.trim()), plain(name));
        let named = || self.layers.iter().filter(|r| !r.name.contains('*'));
        named().find(|r| plain(&r.name) == p).or_else(|| named().find(|r| r.aliases.iter().any(|a| like(&fold(a), &f))))
    }

    /// Paketin stillerini çizime ekler; aynı adlı stil yalnız `replace` ise değişir. Eklenen ve değişen sayısı.
    pub fn bring_styles(&self, e: &mut Editor, replace: bool) -> Result<usize, Fault> {
        let mut t = e.tables().clone();
        let mut n = join(&mut t.texts, &self.styles.texts, |s| &s.name, replace);
        n += join(&mut t.dims, &self.styles.dims, |s| &s.name, replace);
        n += join(&mut t.labels, &self.styles.labels, |s| &s.name, replace);
        if n > 0 {
            e.set_tables(t)?;
        }
        Ok(n)
    }

    pub fn check(&self, e: &Editor) -> Report {
        let doc = e.doc();
        let rules = self.rules(&doc.layers);
        let counts = e.counts();
        let mut out = Report::default();
        for (k, l) in doc.layers.iter().enumerate().filter(|(_, l)| !l.more.gone) {
            let Some(r) = rules[k] else {
                // "0" her çizimde vardır; boşsa sorun değildir
                if l.name != "0" || counts[k] > 0 {
                    let to = self.meant(&l.name).map(|r| r.name.clone());
                    out.layers.push(Odd { name: l.name.clone(), unknown: true, to, props: vec![] });
                }
                continue;
            };
            let mut props = vec![];
            if r.color.is_some_and(|c| c & 0xFF_FFFF != l.color & 0xFF_FFFF) {
                props.push("color");
            }
            if r.linetype.as_ref().is_some_and(|t| !t.eq_ignore_ascii_case(tip(l))) {
                props.push("linetype");
            }
            if r.lineweight.is_some_and(|w| w != l.saved.lineweight) {
                props.push("lineweight");
            }
            if !props.is_empty() {
                out.layers.push(Odd { name: l.name.clone(), unknown: false, to: None, props });
            }
        }
        if !self.by_layer && self.layers.iter().all(|r| r.kinds.is_empty()) {
            return out;
        }
        let of: Vec<Option<&Rule>> = doc.names().iter().map(|n| rules[doc.layer_id(n)?]).collect();
        for x in doc.entities.iter().filter(|x| !x.is_deleted() && !x.is_paper()) {
            let r = of.get(x.layer().0 as usize).copied().flatten();
            let own = self.by_layer && has_own(&x, doc);
            let kind = r.is_some_and(|r| !r.kinds.is_empty() && !r.kinds.iter().any(|k| k == type_of(&x)));
            out.own += own as usize;
            out.kind += kind as usize;
            if (own || kind) && out.ids.len() < IDS {
                out.ids.push(x.id());
            }
        }
        out
    }

    /// Düzeltilebilenleri tek adımda düzeltir: ad, katman özellikleri, nesnenin özel değerleri. Yanlış katmandaki nesne ve
    /// karşılığı bilinmeyen katman kalır. Kalanların dökümü döner.
    pub fn conform(&self, e: &mut Editor, only: Option<&[String]>) -> Result<Report, Fault> {
        let wanted = |n: &str| only.is_none_or(|o| o.iter().any(|x| x == n));
        let before = e.revision();
        let odd: Vec<Odd> = self.check(e).layers.into_iter().filter(|o| wanted(&o.name)).collect();
        let mut names: Vec<String> = odd.iter().filter(|o| !o.unknown).map(|o| o.name.clone()).collect();
        for o in &odd {
            let Some(to) = &o.to else { continue };
            let taken = e.doc().layer_id(to).is_some_and(|k| !e.doc().layers[k].more.gone);
            let done = if taken { e.merge_layers(std::slice::from_ref(&o.name), to).map(drop) } else { e.rename_layer(&o.name, to) };
            match done {
                // kilitli katman ve "0" olduğu gibi kalır
                Err(Fault::Locked | Fault::Invalid) => {}
                r => {
                    r?;
                    names.push(to.clone());
                }
            }
        }
        let rules = self.rules(&e.doc().layers);
        let styles: Vec<(String, LayerStyle)> = names
            .iter()
            .filter_map(|n| {
                let k = e.doc().layer_id(n)?;
                let (l, r) = (&e.doc().layers[k], rules[k]?);
                let s = LayerStyle {
                    color: r.color.filter(|c| c & 0xFF_FFFF != l.color & 0xFF_FFFF),
                    linetype: r.linetype.clone().filter(|t| !t.eq_ignore_ascii_case(tip(l))),
                    lineweight: r.lineweight,
                    description: Some(r.description.clone()).filter(|d| !d.is_empty() && l.more.description.is_empty()),
                    ..Default::default()
                };
                Some((l.name.clone(), s))
            })
            .collect();
        drop(rules);
        e.set_layers(&styles)?;
        if self.by_layer {
            let doc = e.doc();
            let own = |x: &EntRef| {
                !x.is_deleted() && !x.is_paper() && !x.is_frozen() && has_own(x, doc) && wanted(doc.name(x.layer()).unwrap_or("0"))
            };
            let ids: Vec<u32> = doc.entities.iter().filter(own).map(|x| x.id()).collect();
            if !ids.is_empty() {
                let r: Request = serde_json::from_value(
                    json!({"cmd": "props", "ids": ids, "color": 256, "linetype": "ByLayer", "lineweight": -1, "transparency": -1}),
                )
                .expect("istek biçimi sabittir");
                match e.call(r) {
                    Err(Fault::Locked | Fault::Unsupported) => {}
                    r => drop(r?),
                }
            }
        }
        if e.revision() != before {
            e.merge(before, Done { cmd: "standard".into(), count: odd.len(), value: None, name: Some(self.name.clone()) });
        }
        Ok(self.check(e))
    }
}
fn tip(l: &Layer) -> &str {
    l.linetype.as_deref().filter(|t| !t.is_empty()).unwrap_or("Continuous")
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Library {
    /// hazır paketler ve kitaplıktakiler
    List {
        folder: PathBuf,
    },
    /// `was`: adı ya da bölümü değişen paketin eski yeri
    Store {
        folder: PathBuf,
        group: Group,
        standard: Box<Standard>,
        was: Option<(Group, String)>,
    },
    Remove {
        folder: PathBuf,
        group: Group,
        name: String,
    },
    Write {
        path: PathBuf,
        standard: Box<Standard>,
    },
    Read {
        path: PathBuf,
    },
}
pub const EXTENSION: &str = "pegaxkatman";
const FORMAT: &str = "PegaXCad+ katman standardı";
#[derive(Serialize, Deserialize)]
struct File {
    format: String,
    standard: Standard,
}
fn is_package(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
}

/// Programla gelen paketler.
pub fn ready() -> Vec<Standard> {
    serde_json::from_str(include_str!("standartlar.json")).expect("hazır paketler geçerlidir")
}

pub(crate) fn library(job: Library) -> Result<Value, TaskError> {
    let io = |e: std::io::Error| TaskError::new("save_io", e);
    match job {
        Library::List { folder } => {
            let mut out: Vec<Value> = ready().into_iter().map(|s| json!({ "group": "ready", "standard": s })).collect();
            for group in [Group::Company, Group::Client] {
                let Ok(dir) = std::fs::read_dir(folder.join(group.folder())) else { continue };
                // okunamayan dosya kitaplığı kapatmaz
                let mut list: Vec<Standard> =
                    dir.flatten().map(|e| e.path()).filter(|p| is_package(p)).filter_map(|p| read(&p).ok()).collect();
                list.sort_by_key(|s| s.name.to_lowercase());
                out.extend(list.into_iter().map(|s| json!({ "group": group, "standard": s })));
            }
            Ok(Value::Array(out))
        }
        Library::Store { folder, group, standard, was } => {
            let to = place(&folder, group, &standard.name, EXTENSION)?;
            let old = was.map(|(g, n)| place(&folder, g, &n, EXTENSION)).transpose()?;
            // başka bir paketin üstüne sessizce yazılmaz
            if old.as_ref() != Some(&to) && to.exists() {
                return Err(TaskError::new("standard_exists", &standard.name));
            }
            write(&to, &standard)?;
            if let Some(old) = old.filter(|o| *o != to && o.exists()) {
                std::fs::remove_file(old).map_err(io)?;
            }
            Ok(Value::Null)
        }
        Library::Remove { folder, group, name } => {
            std::fs::remove_file(place(&folder, group, &name, EXTENSION)?).map_err(io)?;
            Ok(Value::Null)
        }
        Library::Write { path, standard } => {
            if !is_package(&path) {
                return Err(TaskError::new("save_io", path.display()));
            }
            write(&path, &standard)?;
            Ok(Value::Null)
        }
        Library::Read { path } => value(read(&path)?),
    }
}
fn write(path: &Path, s: &Standard) -> Result<(), TaskError> {
    if !s.valid() {
        return Err(TaskError::new("invalid", ""));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| TaskError::new("save_io", e))?;
    }
    let file = File { format: FORMAT.into(), standard: s.clone() };
    let bytes = serde_json::to_vec_pretty(&file).map_err(|e| TaskError::new("internal", e))?;
    pegax_io::replace(path, |f| std::io::Write::write_all(f, &bytes)).map_err(|e| TaskError::new("save_io", e))
}
fn read(path: &Path) -> Result<Standard, TaskError> {
    let bytes = std::fs::read(path).map_err(|e| TaskError::new("io", e))?;
    let f: File = serde_json::from_slice(&bytes).map_err(|e| TaskError::new("standard_file", e))?;
    if f.format != FORMAT || !f.standard.valid() {
        return Err(TaskError::new("standard_file", ""));
    }
    Ok(f.standard)
}

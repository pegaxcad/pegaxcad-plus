//! Programla gelen harita sembolleri (`semboller.json`) ve blok kütüphanesi. Semboller kurumların resmî sembol kataloğu değil,
//! düzenlenebilir başlangıçtır; birimi yaklaşık kâğıtta 1 mm'dir. Kütüphane, içindeki çizim dosyalarının blokları olan klasördür.

use crate::task::{value, TaskError};
use pegax_edit::{path, prims::P2, text, BlockDef, Editor};
use pegax_model::{Document, Entity, Kind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// Bir listede en çok dosya; klasörün derinliği.
const FILES: usize = 2000;
const DEPTH: usize = 4;
const EXTENSIONS: [&str; 3] = ["dwg", "dxf", "ncz"];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Symbol {
    pub name: String,
    pub tr: String,
    pub en: String,
    pub group: String,
    /// arazide bu sembole verilen nokta kodları
    pub codes: Vec<String>,
    shapes: Vec<(String, Vec<Value>)>,
}

static SYMBOLS: LazyLock<Vec<Symbol>> = LazyLock::new(|| {
    #[derive(Deserialize)]
    struct Raw {
        name: String,
        tr: String,
        en: String,
        group: String,
        codes: Vec<String>,
        shapes: Vec<Vec<Value>>,
    }
    let raw: Vec<Raw> = serde_json::from_str(include_str!("semboller.json")).expect("hazır semboller geçerlidir");
    let shape = |mut v: Vec<Value>| (v.remove(0).as_str().unwrap_or("").to_owned(), v);
    raw.into_iter()
        .map(|r| Symbol {
            name: r.name,
            tr: r.tr,
            en: r.en,
            group: r.group,
            codes: r.codes,
            shapes: r.shapes.into_iter().map(shape).collect(),
        })
        .collect()
});
pub fn symbols() -> &'static [Symbol] {
    &SYMBOLS
}
impl Symbol {
    /// İçerik 0 katmanındadır: yerleştirildiği katmanın rengini alır.
    pub fn def(&self) -> BlockDef {
        let entities = self
            .shapes
            .iter()
            .filter_map(|(k, v)| {
                let n: Vec<f64> = v.iter().filter_map(Value::as_f64).collect();
                let points: Vec<P2> = n.chunks_exact(2).map(|p| [p[0], p[1]]).collect();
                Some(match &k[..] {
                    "c" => Entity::new(Kind::Circle, vec![n[0], n[1], 0.0, n[2]], vec![]),
                    "f" => {
                        // DXF'te üçüncü ile dördüncü köşe çapraz sıradadır
                        let q = [points[0], points[1], *points.get(3).unwrap_or(&points[2]), points[2]];
                        Entity::new(Kind::Solid, q.iter().flat_map(|p| [p[0], p[1], 0.0]).collect(), vec![])
                    }
                    "t" => text([n[0], n[1], 0.0], n[2], 0.0, v.last().and_then(Value::as_str).unwrap_or(""), [1, 2]),
                    _ => path(&points.iter().map(|p| [p[0], p[1], 0.0, 0.0]).collect::<Vec<_>>(), k == "p")?,
                })
            })
            .collect();
        BlockDef { name: self.name.clone(), base: [0.0; 2], entities, dynamic: false }
    }
}

/// Tanımların çizgileri, önizleme için.
fn lines(defs: &[BlockDef], name: &str) -> Vec<Vec<P2>> {
    let mut e = Editor::new(pegax_edit::blank()).0;
    e.put_defs(defs);
    e.block_lines(name)
}
pub(crate) fn symbol_list() -> Value {
    let row = |s: &Symbol| json!({"name": s.name, "tr": s.tr, "en": s.en, "group": s.group, "codes": s.codes, "lines": lines(&[s.def()], &s.name)});
    Value::Array(symbols().iter().map(row).collect())
}

fn is_drawing(p: &Path) -> bool {
    p.extension().is_some_and(|e| EXTENSIONS.iter().any(|k| e.eq_ignore_ascii_case(k)))
}
/// Klasördeki çizim dosyaları, klasöre göre yolları sırasıyla. Okunamayan alt klasör atlanır.
pub(crate) fn files(folders: &[PathBuf]) -> Vec<(PathBuf, String)> {
    let mut out = vec![];
    fn walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<(PathBuf, String)>) {
        let Ok(list) = std::fs::read_dir(dir) else { return };
        for e in list.flatten() {
            let (p, Ok(kind)) = (e.path(), e.file_type()) else { continue };
            if out.len() >= FILES {
                return;
            }
            // bağlar izlenmez: döngü olabilir
            if kind.is_dir() && depth > 0 {
                walk(root, &p, depth - 1, out);
            } else if kind.is_file() && is_drawing(&p) {
                let shown = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                out.push((p, shown));
            }
        }
    }
    folders.iter().for_each(|f| walk(f, f, DEPTH, &mut out));
    out.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    out
}

/// Dosyanın bütünü olan bloğun adı.
fn stem(p: &Path) -> String {
    let s = p.file_stem().map_or_else(String::new, |s| s.to_string_lossy().to_uppercase());
    let s: String = s.chars().map(|c| if pegax_edit::valid_block_name(&c.to_string()) { c } else { '_' }).collect();
    if pegax_edit::valid_block_name(&s) {
        s
    } else {
        "DOSYA".into()
    }
}
fn read(p: &Path) -> Result<Editor, TaskError> {
    if !is_drawing(p) {
        return Err(TaskError::new("io", p.display()));
    }
    let doc: Document = crate::Origin::read(p).map_err(|e| TaskError::new("library_file", e))?.0;
    Ok(Editor::new(doc).0)
}
/// Dosyanın kendisi tek blok olarak. Koordinatlı çizimde taban noktası sol alt köşedir; yoksa çizimin sıfırı.
fn whole(e: &Editor, name: &str) -> Option<BlockDef> {
    let t = &e.doc().entities;
    let ids: Vec<u32> = (0..t.len() as u32).filter(|i| !t.get(*i as usize).is_hidden() && !t.get(*i as usize).is_paper()).collect();
    let entities: Vec<Entity> = ids.iter().filter_map(|i| e.entity(*i).ok()).collect();
    if entities.is_empty() {
        return None;
    }
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for p in e.outline(&ids).into_iter().flatten() {
        b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
    }
    let (w, h) = (b[2] - b[0], b[3] - b[1]);
    let near = b[0].is_infinite() || b[0] - w <= 0.0 && b[2] + w >= 0.0 && b[1] - h <= 0.0 && b[3] + h >= 0.0;
    Some(BlockDef { name: name.to_owned(), base: if near { [0.0; 2] } else { [b[0], b[1]] }, entities, dynamic: false })
}
/// Modeldeki tek nesne kendi bloğunun yerleşimiyse dosya o bloktur.
fn is_shell(e: &Editor) -> bool {
    let heads = e.doc().entities.iter().filter(|e| !e.is_hidden() && !e.is_paper() && e.tag().is_none());
    let kinds: Vec<Kind> = heads.map(|e| e.kind()).take(2).collect();
    kinds.is_empty() || kinds == [Kind::Insert]
}
/// Dosyanın blokları ve (koşula göre) bütünü, önizleme çizgileriyle.
pub(crate) fn contents(p: &Path) -> Result<Value, TaskError> {
    let mut e = read(p)?;
    let mut rows = e.blocks();
    let list: Vec<String> = rows.iter().map(|r| r.name.clone()).collect();
    for (r, n) in rows.iter_mut().zip(&list) {
        r.lines = e.block_lines(n);
    }
    let whole = if is_shell(&e) { None } else { whole(&e, &stem(p)) };
    let whole = whole.map(|d| {
        let mut defs: Vec<BlockDef> = list.iter().filter_map(|n| e.block_def(n)).collect();
        defs.push(d.clone());
        json!({"name": d.name, "lines": lines(&defs, &d.name)})
    });
    value(json!({"blocks": rows, "whole": whole}))
}

/// Tanımlar ve içlerindeki katmanların renkleri.
pub(crate) type Taken = (Vec<BlockDef>, Vec<(String, u32)>);
/// Dosyadaki blok, içindeki öteki bloklarla.
pub(crate) fn take(p: &Path, name: &str) -> Result<Taken, TaskError> {
    let e = read(p)?;
    let mut defs = e.block_defs(name);
    if defs.is_empty() && stem(p) == name.to_uppercase() {
        let d = whole(&e, &stem(p)).ok_or(TaskError::new("library_file", ""))?;
        for i in d.entities.iter().filter(|i| matches!(i.kind, Kind::Insert | Kind::Dimension)) {
            for n in i.s.first().into_iter().flatten() {
                let new: Vec<BlockDef> = e.block_defs(n).into_iter().filter(|x| defs.iter().all(|d| d.name != x.name)).collect();
                defs.extend(new);
            }
        }
        defs.push(d);
    }
    if defs.is_empty() {
        return Err(TaskError::new("library_file", name));
    }
    let colors: BTreeMap<&str, u32> = e.doc().layers.iter().map(|l| (&l.name[..], l.color as u32)).collect();
    let mut layers: Vec<(String, u32)> = vec![];
    for l in defs.iter().flat_map(|d| &d.entities).filter_map(|x| x.layer.as_deref()) {
        if l != "0" && layers.iter().all(|x| x.0 != l) {
            layers.push((l.to_owned(), colors.get(l).copied().unwrap_or(0xFFFF_FFFF)));
        }
    }
    Ok((defs, layers))
}
/// Bloğu tek başına bir çizim dosyasına yazar; var olan dosyanın üstüne sorulmadan yazılmaz.
pub(crate) fn store(e: &Editor, name: &str, path: &Path, replace: bool) -> Result<(), TaskError> {
    if !is_drawing(path) || path.extension().is_some_and(|e| e.eq_ignore_ascii_case("dxf")) {
        return Err(TaskError::new("save_io", path.display()));
    }
    if path.exists() && !replace {
        return Err(TaskError::new("library_exists", path.display()));
    }
    let defs = e.block_defs(name);
    if defs.is_empty() {
        return Err(TaskError::new("edit", "nothing"));
    }
    let mut out = Editor::new(pegax_edit::blank()).0;
    let colors: Vec<(&str, u32)> = e.doc().layers.iter().map(|l| (&l.name[..], l.color as u32)).collect();
    let used: Vec<(&str, u32)> =
        colors.into_iter().filter(|(n, _)| defs.iter().flat_map(|d| &d.entities).any(|x| x.layer.as_deref() == Some(n))).collect();
    let seat = pegax_edit::Seat { p: [0.0; 2], scale: [1.0; 2], rot: 0.0 };
    out.place_block(name, &[seat], None, &BTreeMap::new(), defs, &used, false)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| TaskError::new("save_io", e))?;
    }
    pegax_io::save(path, out.doc()).map_err(|e| match e {
        pegax_io::SaveError::Io(e) => TaskError::new("save_io", e),
        _ => TaskError::new("too_large", ""),
    })?;
    Ok(())
}

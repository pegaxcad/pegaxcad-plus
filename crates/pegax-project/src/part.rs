//! Projenin tek parçası kendi dosyasında: yol (`.pegaxyol`), yüzey (`.pegaxyuzey`), kazı (`.pegaxkazi`). Kap `.pegax`'ınkidir
//! ([`crate::container`]). Dosya kendi başına okunur: yüzeyin üçgenleri, kotlarıyla birlikte içindedir; projedeki başka nesneye
//! (ana yol, tabaka yüzeyi) bağ taşınmaz. Koordinat sistemi yazılıdır; projeninkinden farklıysa istek hedefi söylemeden okunmaz.
//!
//! Çift tıklanan parça dosyası, çalışan programa [`Inbox`] ile iletilir.

use crate::container::{self, Section};
use crate::refs::{turn, Turn};
use crate::task::TaskError;
use crate::Work;
use pegax_model::{Entity, Kind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

const HEAD: &str = "parca";
const VALUE: &str = "deger";
const MESH: &str = "ucgenler";
const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PartKind {
    Road,
    Surface,
    Dig,
}
impl PartKind {
    pub fn extension(self) -> &'static str {
        match self {
            PartKind::Road => "pegaxyol",
            PartKind::Surface => "pegaxyuzey",
            PartKind::Dig => "pegaxkazi",
        }
    }
}
/// Dosya, uzantısına göre bir parça mı?
pub fn is_part(path: &Path) -> bool {
    let e = crate::exchange::extension(path);
    [PartKind::Road, PartKind::Surface, PartKind::Dig].iter().any(|k| k.extension() == e)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Head {
    version: u32,
    kind: PartKind,
    name: String,
    epsg: i32,
}
/// Yüzeyin köşeleri ve üçgenleri.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Mesh {
    points: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Job {
    /// `surface`: yüzeyin kimliği (yoksa çalışılan zemin); `value`: yolun, yüzeyin ya da kazının ayarları
    Save {
        path: PathBuf,
        kind: PartKind,
        name: String,
        epsg: i32,
        value: Value,
        #[serde(default)]
        surface: Option<u32>,
    },
    /// `epsg`: projenin sistemi. Farklıysa `convert` ister; yoksa yalnız sistemleri söyler (`differs`). Yüzeyin üçgenleri çizime
    /// `layer` katmanında eklenir.
    Read {
        path: PathBuf,
        epsg: i32,
        #[serde(default)]
        convert: bool,
        #[serde(default)]
        shifts: Vec<i32>,
    },
}

fn bad(e: impl ToString) -> TaskError {
    TaskError::new("part_file", e)
}
/// Plan koordinatı taşıyan alanlar.
fn plan(key: &str) -> bool {
    matches!(key, "ring" | "path" | "section" | "outer" | "holes" | "hide" | "breaks")
}
fn convert(v: &mut Value, inside: bool, to: &Turn) {
    match v {
        Value::Object(o) => {
            if let (Some(x), Some(y)) = (o.get("x").and_then(Value::as_f64), o.get("y").and_then(Value::as_f64)) {
                let p = to([x, y]);
                (o["x"], o["y"]) = (json!(p[0]), json!(p[1]));
            }
            o.iter_mut().for_each(|(k, v)| convert(v, plan(k), to));
        }
        Value::Array(a) if inside && a.len() >= 2 && a.iter().all(|v| v.is_number()) => {
            let p = to([a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0)]);
            (a[0], a[1]) = (json!(p[0]), json!(p[1]));
        }
        Value::Array(a) => a.iter_mut().for_each(|v| convert(v, inside, to)),
        _ => {}
    }
}
/// Başka nesneye verilen bağlar dosyaya yazılmaz.
fn alone(kind: PartKind, v: &mut Value) {
    if let Some(l) = v.get_mut("strata").and_then(Value::as_array_mut) {
        l.iter_mut().for_each(|s| s["surface"] = Value::Null);
    }
    match kind {
        PartKind::Road => v["links"] = json!([]),
        PartKind::Surface => v["inputs"] = json!([]),
        PartKind::Dig => {
            for k in ["surface", "measured", "applied"] {
                v[k] = Value::Null;
            }
            for r in v.get_mut("stages").and_then(Value::as_array_mut).into_iter().flatten() {
                r["roads"] = json!([]);
            }
        }
    }
}

impl Work {
    pub(crate) fn part(&self, job: Job) -> Result<Value, TaskError> {
        match job {
            Job::Save { path, kind, name, epsg, mut value, surface } => {
                if !value.is_object() {
                    return Err(TaskError::new("invalid", ""));
                }
                alone(kind, &mut value);
                let mut list = vec![Section::json(HEAD, &Head { version: VERSION, kind, name, epsg }), Section::json(VALUE, &value)];
                if kind == PartKind::Surface {
                    let t = self.surface(surface).ok_or_else(|| TaskError::new("site_no_ground", ""))?;
                    let points = (0..t.m.x.len()).map(|i| t.m.world(i)).collect();
                    list.push(Section::json(MESH, &Mesh { points, triangles: t.m.tri.as_chunks::<3>().0.to_vec() }));
                }
                let list: Vec<Section> = list.into_iter().collect::<Result<_, _>>().map_err(|e| TaskError::new("internal", e))?;
                pegax_io::replace(&path, |f| container::write(&list, f)).map_err(|e| TaskError::new("save_io", e))?;
                Ok(Value::Null)
            }
            Job::Read { path, epsg, convert: wanted, shifts } => {
                let bytes = std::fs::read(&path).map_err(|e| TaskError::new("io", e))?;
                if !container::is_container(&bytes) {
                    return Err(bad(""));
                }
                let list = container::read(&bytes).map_err(bad)?;
                let find = |n: &str| list.iter().find(|s| s.name == n).ok_or_else(|| bad(n));
                let head: Head = find(HEAD)?.read_json().map_err(bad)?;
                if head.version > VERSION {
                    return Err(TaskError::new("part_newer", head.version));
                }
                let differs = head.epsg != epsg;
                if differs && !wanted {
                    return Ok(json!({ "kind": head.kind, "name": head.name, "epsg": head.epsg, "differs": true }));
                }
                let to = if differs { Some(turn(head.epsg, epsg, &shifts)?) } else { None };
                let mut value: Value = find(VALUE)?.read_json().map_err(bad)?;
                if let Some(to) = &to {
                    convert(&mut value, false, to);
                }
                let mut layer = None;
                if head.kind == PartKind::Surface {
                    let mut m: Mesh = find(MESH)?.read_json().map_err(bad)?;
                    if let Some(to) = &to {
                        m.points.iter_mut().for_each(|p| [p[0], p[1]] = to([p[0], p[1]]));
                    }
                    let n = m.points.len();
                    if m.triangles.iter().flatten().any(|i| *i as usize >= n) {
                        return Err(bad(MESH));
                    }
                    layer = Some(self.place_mesh(&head.name, &m)?);
                }
                Ok(json!({ "kind": head.kind, "name": head.name, "epsg": head.epsg, "differs": false, "value": value, "layer": layer }))
            }
        }
    }
    /// Üçgenleri kendi katmanına koyar; katmanın sırasını döndürür.
    fn place_mesh(&self, name: &str, m: &Mesh) -> Result<usize, TaskError> {
        let mut e = self.editor();
        let taken = |e: &pegax_edit::Editor, n: &str| e.doc().layers.iter().any(|l| l.name.eq_ignore_ascii_case(n));
        let base = format!("YUZEY_{}", name.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect::<String>());
        let layer = std::iter::once(base.clone()).chain((2..).map(|i| format!("{base}_{i}"))).find(|n| !taken(&e, n)).expect("sonsuz dizi");
        let faces: Vec<Entity> = m
            .triangles
            .iter()
            .map(|t| {
                let f = [t[0], t[1], t[2], t[2]].iter().flat_map(|i| m.points[*i as usize]).collect();
                Entity { layer: Some(layer.clone()), ..Entity::new(Kind::Face3d, f, vec![0]) }
            })
            .collect();
        e.commit_on(vec![], &faces, &[(&layer, 0x8A_6D_4A)])?;
        let at = e.doc().layers.iter().position(|l| l.name == layer);
        at.ok_or_else(|| TaskError::new("internal", layer))
    }
}

/// Çalışan pencerelerin gelen kutusu. Her pencere kendi kilidini tutar; çift tıklanan parça dosyasının yolu, en son öne gelen
/// pencerenin alması için klasöre bırakılır. Süreç ölünce kilidi düşer, kutusu sayılmaz.
#[derive(Debug)]
pub struct Inbox {
    folder: PathBuf,
    own: PathBuf,
    _lock: File,
}
const LOCK: &str = "acik";
const LETTER: &str = "yol";
impl Inbox {
    pub fn open(folder: PathBuf) -> io::Result<Inbox> {
        std::fs::create_dir_all(&folder)?;
        let own = folder.join(format!("{}.{LOCK}", std::process::id()));
        let lock = File::options().write(true).create(true).truncate(true).open(&own)?;
        lock.try_lock()?;
        Ok(Inbox { folder, own, _lock: lock })
    }
    fn windows(folder: &Path) -> Vec<(std::time::SystemTime, PathBuf)> {
        let list = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
        let live = |p: &PathBuf| {
            let Ok(f) = File::options().write(true).open(p) else { return false };
            // kilit alınabiliyorsa sahibi ölmüştür
            if f.try_lock().is_ok() {
                drop(f);
                let _ = std::fs::remove_file(p);
                return false;
            }
            true
        };
        let on = |p: &PathBuf| p.extension().is_some_and(|e| e == LOCK) && live(p);
        list.filter(on).filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p))).collect()
    }
    /// Pencere öne geldi.
    pub fn focus(&self) -> io::Result<()> {
        self._lock.set_modified(std::time::SystemTime::now())
    }
    /// Bu pencereye bırakılan yollar; başka pencere daha yakında öndeyse ona bırakılır.
    pub fn take(&self) -> Vec<PathBuf> {
        let letters: Vec<PathBuf> = std::fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == LETTER))
            .collect();
        if letters.is_empty() {
            return vec![];
        }
        let own = self._lock.metadata().and_then(|m| m.modified()).ok();
        // kendi kilidi denenmez: Windows'ta aynı süreç de alamaz, Linux'ta alabilir
        if Self::others(&self.folder, &self.own).iter().any(|w| Some(w.0) > own) {
            return vec![];
        }
        let read = |p: PathBuf| {
            let path = std::fs::read_to_string(&p).ok().map(PathBuf::from);
            std::fs::remove_file(&p).ok()?;
            path
        };
        letters.into_iter().filter_map(read).collect()
    }
    fn others(folder: &Path, own: &Path) -> Vec<(std::time::SystemTime, PathBuf)> {
        Self::windows(folder).into_iter().filter(|w| w.1 != own).collect()
    }
    /// Açık pencere varsa yolu bırakır ve doğru döner.
    pub fn send(folder: &Path, path: &Path) -> bool {
        if Self::windows(folder).is_empty() {
            return false;
        }
        let whole = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        let Some(text) = whole.to_str() else { return false };
        let name = format!("{}", std::process::id());
        // önce başka adla yazılır: yarım yol okunmasın
        let draft = folder.join(format!("{name}.taslak"));
        std::fs::write(&draft, text).and_then(|()| std::fs::rename(&draft, folder.join(format!("{name}.{LETTER}")))).is_ok()
    }
}

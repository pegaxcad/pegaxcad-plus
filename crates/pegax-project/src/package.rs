//! Proje şablonu ve standart paketi: bir projenin bütün kuralları tek dosyada (`.pegaxsablon`, JSON). Kitaplık uygulamanın veri
//! klasöründedir (`firma`, `musteri`); hazır gelenler katman standartlarından kurulur ve kurumların resmî paketi değildir.
//! Projede paketin adı ve sürümü durur ([`crate::Modules::package`]): kitaplıkta yenisi çıkınca sorulur, sessizce uygulanmaz.

use crate::standard::{self, join, Standard};
use crate::task::{value, TaskError};
use crate::template::{place, Group};
use crate::{Angles, CodeRule, LayerFilter, Modules, SavedQuery, Units, Work};
use pegax_edit::{BlockDef, Done, Editor};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const EXTENSION: &str = "pegaxsablon";
const FORMAT: &str = "PegaXCad+ paketi";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Package {
    pub name: String,
    /// her değişiklikte artar
    pub version: u32,
    pub description: String,
    /// EPSG; yalnız yeni projede uygulanır
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crs: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub units: Option<Units>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angles: Option<Angles>,
    /// katmanlar; yazı, ölçü ve etiket stilleri
    #[serde(skip_serializing_if = "Option::is_none")]
    pub standard: Option<Standard>,
    /// semboller
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<BlockDef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub code_rules: Vec<CodeRule>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub data_fields: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub queries: Vec<SavedQuery>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layer_filters: Vec<LayerFilter>,
    /// antet ve pafta ayarları
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plot: Option<pegax_plot::Settings>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub setups: Vec<pegax_plot::Setup>,
    /// yalnız paftası olmayan projeye gelir
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sheets: Vec<pegax_plot::Layout>,
    /// en kesit şablonu; arazi ayarına arayüz koyar
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<pegax_plot::template::Template>,
}
/// Projenin hangi paketten kurulduğu.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub name: String,
    pub version: u32,
}
/// Uygulamanın yaptığı: neyin kaçı eklendi ya da değişti.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Applied {
    pub layers: usize,
    pub styles: usize,
    pub blocks: usize,
    pub queries: usize,
    pub sheets: usize,
    pub settings: usize,
}
impl Applied {
    pub fn total(&self) -> usize {
        self.layers + self.styles + self.blocks + self.queries + self.sheets + self.settings
    }
}

impl Package {
    pub fn valid(&self) -> bool {
        let named = |s: &str| !s.trim().is_empty() && s.chars().count() <= 120 && !s.chars().any(char::is_control);
        named(&self.name)
            && self.version > 0
            && self.standard.as_ref().is_none_or(Standard::valid)
            && self.sheets.iter().all(pegax_plot::Layout::is_valid)
            && self.blocks.len() <= 10_000
    }
    /// Açık projenin kuralları paket olarak: çizimin nesneleri girmez, blokları girer.
    pub fn of(e: &Editor, m: &Modules, name: &str) -> Package {
        // notların adsız blokları nesnedir
        let names: Vec<String> = e.blocks().into_iter().map(|b| b.name).filter(|n| !n.starts_with('*')).collect();
        let mut blocks: Vec<BlockDef> = vec![];
        for d in names.iter().flat_map(|n| e.block_defs(n)) {
            if blocks.iter().all(|b| b.name != d.name) {
                blocks.push(d);
            }
        }
        // projedeki standardın kuralları (yıldızlı ad, tür) çizimdekilerin önündedir
        let mut standard = Standard::of(e, name);
        if let Some(s) = &m.standard {
            (standard.by_layer, standard.description) = (s.by_layer, s.description.clone());
            let own = std::mem::replace(&mut standard.layers, s.layers.clone());
            join(&mut standard.layers, &own, |r| &r.name, false);
        }
        Package {
            name: name.to_owned(),
            version: 1,
            units: m.units.clone(),
            angles: m.angles,
            standard: Some(standard),
            blocks,
            code_rules: m.code_rules.clone(),
            data_fields: m.data_fields.clone(),
            queries: m.queries.clone(),
            layer_filters: m.layer_filters.clone(),
            plot: m.plot.clone(),
            setups: m.setups.clone(),
            sheets: m.sheets.clone(),
            ..Default::default()
        }
    }
    /// Çizime ve projeye uygular, tek adımda. Projede olanlar yalnız `replace` ise paketinkiyle değişir; projenin kendi eklediği
    /// hiçbir şey silinmez, antet ve paftalar yalnız boş projeye gelir.
    pub fn apply(&self, e: &mut Editor, m: &mut Modules, replace: bool) -> Result<Applied, TaskError> {
        let before = e.revision();
        let mut n = Applied::default();
        // katmanlar önce: bloğun içeriği olmayan katmanı varsayılan özelliklerle açar
        if let Some(s) = &self.standard {
            n.layers = s.bring_layers(e, replace)?;
            n.styles = s.bring_styles(e, replace)?;
        }
        n.blocks = e.bring_blocks(&self.blocks, replace)?;
        if e.revision() != before {
            let count = n.total();
            e.merge(before, Done { cmd: "package".into(), count, value: None, name: Some(self.name.clone()) });
        }
        fn put<T: Clone + PartialEq>(to: &mut Option<T>, from: &Option<T>, replace: bool) -> usize {
            let new = from.is_some() && to != from && (replace || to.is_none());
            if new {
                to.clone_from(from);
            }
            new as usize
        }
        n.settings += put(&mut m.units, &self.units, replace);
        n.settings += put(&mut m.angles, &self.angles, replace);
        n.settings += put(&mut m.standard, &self.standard, replace);
        n.settings += put(&mut m.plot, &self.plot, false);
        n.settings += join(&mut m.code_rules, &self.code_rules, |c| &c.code, replace);
        n.settings += join(&mut m.data_fields, &self.data_fields, |f| f, false);
        n.queries += join(&mut m.queries, &self.queries, |q| &q.name, replace);
        n.queries += join(&mut m.layer_filters, &self.layer_filters, |q| &q.name, replace);
        n.sheets += join(&mut m.setups, &self.setups, |s| &s.name, replace);
        if m.sheets.is_empty() {
            m.sheets.clone_from(&self.sheets);
            n.sheets += m.sheets.len();
        }
        m.package = Some(Stamp { name: self.name.clone(), version: self.version });
        Ok(n)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Job {
    /// açık projeden paket
    Extract {
        name: String,
        modules: Box<Modules>,
    },
    /// `attempt`: yalnız ne değişeceği söylenir
    Apply {
        package: Box<Package>,
        modules: Box<Modules>,
        #[serde(default)]
        replace: bool,
        #[serde(default)]
        attempt: bool,
    },
    /// hazır paketler ve kitaplıktakiler
    List {
        folder: PathBuf,
    },
    /// Kitaplığa koyar; `was`: düzenlenen paketin eski yeri. Üstüne yazılan paketin sürümü bir artar. Sonuç: yazılan sürüm.
    Store {
        folder: PathBuf,
        group: Group,
        package: Box<Package>,
        was: Option<(Group, String)>,
    },
    Remove {
        folder: PathBuf,
        group: Group,
        name: String,
    },
    Write {
        path: PathBuf,
        package: Box<Package>,
    },
    Read {
        path: PathBuf,
    },
}

/// Programla gelen paketler: hazır katman standartları, metre ve grad.
pub fn ready() -> Vec<Package> {
    let of = |s: Standard| Package {
        name: s.name.clone(),
        version: 1,
        description: s.description.clone(),
        units: Some(Units::default()),
        angles: Some(Angles { unit: crate::AngleUnit::Grad, geodetic: true }),
        standard: Some(s),
        ..Default::default()
    };
    standard::ready().into_iter().map(of).collect()
}

#[derive(Serialize, Deserialize)]
struct File {
    format: String,
    package: Package,
}
fn is_package(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
}
pub fn read(path: &Path) -> Result<Package, TaskError> {
    let bytes = std::fs::read(path).map_err(|e| TaskError::new("io", e))?;
    let f: File = serde_json::from_slice(&bytes).map_err(|e| TaskError::new("package_file", e))?;
    if f.format != FORMAT || !f.package.valid() {
        return Err(TaskError::new("package_file", ""));
    }
    Ok(f.package)
}
pub fn write(path: &Path, p: &Package) -> Result<(), TaskError> {
    if !p.valid() {
        return Err(TaskError::new("invalid", ""));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| TaskError::new("save_io", e))?;
    }
    let bytes =
        serde_json::to_vec_pretty(&File { format: FORMAT.into(), package: p.clone() }).map_err(|e| TaskError::new("internal", e))?;
    pegax_io::replace(path, |f| std::io::Write::write_all(f, &bytes)).map_err(|e| TaskError::new("save_io", e))
}

impl Work {
    pub(crate) fn package(&self, job: Job) -> Result<Value, TaskError> {
        let io = |e: std::io::Error| TaskError::new("save_io", e);
        match job {
            Job::Extract { name, modules } => value(Package::of(&self.editor(), &modules, &name)),
            Job::Apply { package, mut modules, replace, attempt } => {
                if !package.valid() {
                    return Err(TaskError::new("invalid", ""));
                }
                let mut e = self.editor();
                let applied = if attempt {
                    e.dry_run(|e| package.apply(e, &mut modules, replace))?
                } else {
                    package.apply(&mut e, &mut modules, replace)?
                };
                Ok(json!({ "applied": applied, "modules": modules }))
            }
            Job::List { folder } => {
                let mut out: Vec<Value> = ready().into_iter().map(|p| json!({ "group": "ready", "package": p })).collect();
                for group in [Group::Company, Group::Client] {
                    let Ok(dir) = std::fs::read_dir(folder.join(group.folder())) else { continue };
                    // okunamayan dosya kitaplığı kapatmaz
                    let mut list: Vec<Package> =
                        dir.flatten().map(|e| e.path()).filter(|p| is_package(p)).filter_map(|p| read(&p).ok()).collect();
                    list.sort_by_key(|p| p.name.to_lowercase());
                    out.extend(list.into_iter().map(|p| json!({ "group": group, "package": p })));
                }
                Ok(Value::Array(out))
            }
            Job::Store { folder, group, mut package, was } => {
                let to = place(&folder, group, &package.name, EXTENSION)?;
                let old = was.map(|(g, n)| place(&folder, g, &n, EXTENSION)).transpose()?;
                // başka bir paketin üstüne sessizce yazılmaz
                if old.as_ref() != Some(&to) && to.exists() {
                    return Err(TaskError::new("package_exists", &package.name));
                }
                if let Some(p) = old.as_deref().and_then(|o| read(o).ok()) {
                    package.version = p.version + 1;
                }
                write(&to, &package)?;
                if let Some(old) = old.filter(|o| *o != to && o.exists()) {
                    std::fs::remove_file(old).map_err(io)?;
                }
                Ok(json!(package.version))
            }
            Job::Remove { folder, group, name } => {
                std::fs::remove_file(place(&folder, group, &name, EXTENSION)?).map_err(io)?;
                Ok(Value::Null)
            }
            Job::Write { path, package } => {
                if !is_package(&path) {
                    return Err(TaskError::new("save_io", path.display()));
                }
                write(&path, &package)?;
                Ok(Value::Null)
            }
            Job::Read { path } => value(read(&path)?),
        }
    }
}

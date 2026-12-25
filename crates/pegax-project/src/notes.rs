//! Yazı, ölçü ve blokların çizim dışına bakan yanı: alanların değerleri, yüzey kotu, arazi uzunluğu, hesap tabloları, blok
//! kütüphanesi ve yazım denetimi. Çizimdeki iş `pegax_edit`'tedir.

use crate::symbols::{contents, files, store, symbol_list, symbols, take};
use crate::task::{value, TaskError};
use crate::utility::Net;
use crate::{UtilitySettings, Work};
use pegax_edit::{fold, BlockDef, Outside, Request, Search};
use pegax_geom::math::hypot;
use pegax_spell::Language;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

type P2 = [f64; 2];

/// Bloğun geldiği yer.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum From {
    Symbol(String),
    File { path: PathBuf, name: String },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Job {
    /// Alanlar, yüzey, koordinat sistemi ya da hesap değişti: dayanan yazılar yenilenir. Değişen varsa çizimin durumu döner.
    Refresh {
        epsg: i32,
        /// `{TARIH}`, `{PROJE_ADI}`…
        fields: BTreeMap<String, String>,
        utility: Option<Box<UtilitySettings>>,
        /// kübaj tablosunun başlıkları: km, kazı alanı, dolgu alanı, kazı hacmi, dolgu hacmi, kütle; sonra "toplam"
        words: Vec<String>,
    },
    Symbols,
    Library {
        folders: Vec<PathBuf>,
    },
    Contents {
        path: PathBuf,
    },
    /// bloğu kütüphaneye yazar
    Store {
        name: String,
        path: PathBuf,
        #[serde(default)]
        replace: bool,
    },
    /// Çizimde olmayan bloğu yerleştirir: `request` düzenleyicinin isteğidir (`place`, `codes`), tanımları burada eklenir.
    Place {
        #[serde(default)]
        from: Vec<From>,
        request: Value,
        #[serde(default)]
        preview: bool,
    },
    Spell {
        search: Search,
        languages: Vec<Language>,
        /// kullanıcının sözlüğü
        #[serde(default)]
        known: Vec<String>,
    },
    Suggest {
        word: String,
        languages: Vec<Language>,
    },
}

/// Boru hattının tasarlanan bir parçası.
struct Pipe {
    line: Vec<P2>,
    d: Option<f64>,
    slope: Option<f64>,
}
impl Pipe {
    fn far(&self, p: P2) -> f64 {
        let seg = |w: &[P2]| {
            let (a, b) = (w[0], w[1]);
            let d = [b[0] - a[0], b[1] - a[1]];
            let l = d[0] * d[0] + d[1] * d[1];
            let t = if l > 0.0 { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l).clamp(0.0, 1.0) } else { 0.0 };
            hypot(a[0] + d[0] * t - p[0], a[1] + d[1] * t - p[1])
        };
        self.line.windows(2).map(seg).fold(f64::INFINITY, f64::min)
    }
}

impl Work {
    pub(crate) fn note_job(&self, job: Job) -> Result<Value, TaskError> {
        match job {
            Job::Refresh { epsg, fields, utility, words } => {
                let outside = self.outside(epsg, fields, utility.as_deref(), &words);
                let mut e = self.editor();
                let n = e.refresh(outside);
                let state = if n > 0 { e.state(vec![], 0) } else { Value::Null };
                value(json!({"count": n, "state": state}))
            }
            Job::Symbols => Ok(symbol_list()),
            Job::Library { folders } => {
                value(files(&folders).into_iter().map(|(p, shown)| json!({"path": p, "name": shown})).collect::<Vec<_>>())
            }
            Job::Contents { path } => contents(&path),
            Job::Store { name, path, replace } => {
                store(&self.editor(), &name, &path, replace)?;
                Ok(Value::Null)
            }
            Job::Place { from, mut request, preview } => {
                let (mut defs, mut layers): (Vec<BlockDef>, Vec<(String, u32)>) = (vec![], vec![]);
                for f in from {
                    let (d, l) = match f {
                        From::Symbol(n) => {
                            let s = symbols().iter().find(|s| s.name == n).ok_or(TaskError::new("invalid", &n))?;
                            (vec![s.def()], vec![])
                        }
                        From::File { path, name } => take(&path, &name)?,
                    };
                    defs.extend(d.into_iter().filter(|d| defs.iter().all(|x| x.name != d.name)).collect::<Vec<_>>());
                    layers.extend(l);
                }
                request["job"]["defs"] = value(defs)?;
                if request["job"]["op"] == "place" {
                    request["job"]["layers"] = value(layers)?;
                }
                let mut r: Request = serde_json::from_value(request).map_err(|e| TaskError::new("invalid", e))?;
                if !matches!(r, Request::Note { .. }) {
                    return Err(TaskError::new("invalid", ""));
                }
                if preview {
                    r = Request::Preview { request: Box::new(r) };
                }
                Ok(self.edit(r)?)
            }
            Job::Spell { search, languages, known } => {
                let words = self.editor().vocabulary(&search);
                let known: std::collections::BTreeSet<String> = known.iter().map(|w| pegax_spell::lower(w)).collect();
                let list: Vec<Value> = words
                    .into_iter()
                    .filter(|(w, _)| !known.contains(&pegax_spell::lower(w)) && !pegax_spell::check(w, &languages))
                    .map(|(w, ids)| json!({"word": w, "ids": ids}))
                    .collect();
                value(list)
            }
            Job::Suggest { word, languages } => value(pegax_spell::suggest(&word, &languages, 8)),
        }
    }

    fn outside(&self, epsg: i32, fields: BTreeMap<String, String>, utility: Option<&UtilitySettings>, words: &[String]) -> Outside {
        let mut fields: BTreeMap<String, String> = fields.into_iter().map(|(k, v)| (fold(&k), v)).collect();
        let mut tables = BTreeMap::new();
        if let Some(w) = self.terrain().works() {
            let t = &w.works.table;
            let d = w.design();
            let regions = d.regions();
            let shown = |s: f64| crate::aim::km(regions.iter().find(|r| s <= r.to + 1e-9).or(regions.last()).map_or(s, |r| r.shown(s)));
            let f = |v: f64, k: usize| format!("{v:.k$}");
            let mut rows: Vec<Vec<String>> = vec![words.iter().take(6).cloned().collect()];
            for r in &t.rows {
                rows.push(vec![shown(r.s), f(r.cut, 2), f(r.fill, 2), f(r.cut_volume, 1), f(r.fill_volume, 1), f(r.mass, 1)]);
            }
            let total = words.get(6).cloned().unwrap_or_default();
            rows.push(vec![total, String::new(), String::new(), f(t.cut, 1), f(t.fill, 1), String::new()]);
            tables.insert("kubaj".to_owned(), rows);
            fields.insert("kazi".into(), f(t.cut, 0));
            fields.insert("dolgu".into(), f(t.fill, 0));
            fields.insert("yol_boyu".into(), f(d.alignment.length, 2));
        }
        let pipes = self.pipes(utility);
        let (a, b) = (self.terrain_shared(), self.terrain_shared());
        let crs = pegax_crs::by_epsg(epsg);
        let ground = crs.map(|c| {
            let f = move |p: P2, q: P2, level: Option<f64>| {
                let m = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
                let [lat, lon] = c.inverse(m[0], m[1]);
                // sistemin alanı dışındaki (yerel koordinatlı) çizimde indirgeme anlamsızdır
                if !c.contains(lat, lon) {
                    return None;
                }
                let level = level.or_else(|| b.heights(&[m])[0]).unwrap_or(0.0);
                let n = pegax_geoid::undulation(lat, lon).map_or(0.0, |n| n.0);
                c.ground_factor(p, q, level + n)
            };
            Arc::new(f) as Arc<dyn Fn(P2, P2, Option<f64>) -> Option<f64> + Send + Sync>
        });
        let measure = move |key: &str, line: &[P2]| {
            let m = line[line.len() / 2];
            // yay kirişlere bölünmüştür
            let p = pipes.iter().map(|p| (p.far(m), p)).filter(|p| p.0 < 0.05).min_by(|a, b| a.0.total_cmp(&b.0))?.1;
            match key {
                "cap" => p.d,
                "egim" => p.slope,
                _ => None,
            }
        };
        Outside { fields, level: Some(Arc::new(move |p| a.heights(&[p])[0])), ground, measure: Some(Arc::new(measure)), tables }
    }
    /// Tasarlanan borular; yalnız çapını ya da eğimini yazan etiket varsa hesaplanır.
    fn pipes(&self, utility: Option<&UtilitySettings>) -> Vec<Pipe> {
        let Some(u) = utility else { return vec![] };
        let wanted = {
            let e = self.editor();
            let asks = |f: &str| {
                let f = fold(f);
                ["{cap", "{diameter", "{egim", "{slope"].iter().any(|k| f.contains(k))
            };
            let found = e.tables().labels.iter().any(|s| asks(&s.form)) || e.links().values().any(|l| l.form.as_deref().is_some_and(asks));
            found
        };
        if !wanted {
            return vec![];
        }
        let mut out = vec![];
        for net in [Net::Sewer, Net::Storm, Net::Water] {
            let job = crate::utility::Job::Solve { net, settings: u.clone(), draw: None, shift: None };
            // çözülemeyen şebekenin etiketi boş kalır
            let Ok(v) = self.utility(job) else { continue };
            for p in v["pipes"].as_array().into_iter().flatten() {
                let line = serde_json::from_value(p["line"].clone()).unwrap_or_default();
                // ‰'den %'ye
                out.push(Pipe { line, d: p["d"].as_f64(), slope: p["slope"].as_f64().map(|s| s / 10.0) });
            }
        }
        out
    }
}

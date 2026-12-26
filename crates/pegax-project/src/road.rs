//! Yol ekranının çizimle bağı. Yol, arazi çalışmasında kuruludur ([`pegax_terrain::Terrain::works`]); burada yeniden hesaplanmaz.

use crate::site::{around, contours, lines, view};
use crate::task::TaskError;
use crate::Work;
use pegax_calc::raster::box_of;
use pegax_calc::stake::stakes;
use pegax_model::Entity;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Job {
    /// yolun çevresindeki zeminin eşyükseltileri
    Contours,
    /// kazıyı dolguya eşitleyen kırmızı çizgi; `pvi` yoksa bütün çizgi oynar
    Balance { pvi: Option<usize> },
    /// aplikasyon tablosu, `step` aralıkla
    Stakes { step: f64 },
    /// eksen, kenarlar, şevler, km yazıları çizime
    Draw,
}

impl Work {
    pub(crate) fn road(&self, job: Job) -> Result<Value, TaskError> {
        let none = || TaskError::new("road_none", "");
        let t = self.current_terrain();
        let w = t.works().ok_or_else(none)?;
        match job {
            Job::Contours => {
                let plan = |p: &[f64; 3]| [p[0], p[1]];
                let corridor: Vec<[f64; 2]> = w.works.lines.iter().chain(&w.works.toes).flatten().map(plan).collect();
                let pis = &w.design().alignment.pis;
                let b = view(box_of(corridor.iter().filter(|p| !p[0].is_nan()).chain(pis)));
                Ok(json!({ "view": b, "contours": lines(&contours(&around(&w.ground, b), None)) }))
            }
            Job::Balance { pvi } => {
                let (by, pvis) = t.balance_road(pvi).ok_or_else(|| TaskError::new("road_balance", ""))?;
                Ok(json!({ "by": by, "pvis": pvis }))
            }
            Job::Stakes { step } => {
                if !(0.1..=10_000.0).contains(&step) {
                    return Err(TaskError::new("invalid", ""));
                }
                let mut v = stakes(w.design(), step);
                v.iter_mut().for_each(|s| s.s += w.design().start);
                crate::task::value(v)
            }
            Job::Draw => {
                let doc = t.road_document().ok_or_else(none)?;
                let list: Vec<Entity> = doc.entities.iter().map(|e| Entity::of(&doc, &e)).collect();
                let used = |n: &str| list.iter().any(|e| e.layer.as_deref() == Some(n));
                let layers: Vec<(&str, u32)> = doc.layers.iter().filter(|l| used(&l.name)).map(|l| (&l.name[..], l.color as u32)).collect();
                self.editor().commit_on(vec![], &list, &layers)?;
                Ok(json!({ "count": list.len() }))
            }
        }
    }
}

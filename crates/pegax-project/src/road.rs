//! Yol ekranının çizimle bağı. Yol, arazi çalışmasında kuruludur ([`pegax_terrain::Terrain::works`]); burada yeniden hesaplanmaz.

use crate::route::AsBuilt;
use crate::site::{around, contours, lines, view};
use crate::task::TaskError;
use crate::Work;
use pegax_calc::raster::box_of;
use pegax_calc::road::Road;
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
    Balance {
        pvi: Option<usize>,
    },
    /// aplikasyon tablosu, `step` aralıkla
    Stakes {
        step: f64,
    },
    /// eksen, kenarlar, şevler, km yazıları çizime
    Draw,
    /// çizgi ve yaylardan some'ler
    FromLines {
        ids: Vec<u32>,
    },
    /// `a`'dan `b`'ye en çok `grade` (%) eğimle
    Zero {
        a: [f64; 2],
        b: [f64; 2],
        grade: f64,
    },
    /// ölçülmüş noktalardan en uygun eksen
    Fit {
        ids: Vec<u32>,
        tolerance: f64,
    },
    /// Verilen some'lerin ekseni, zemin olmadan: çizilirken görünen önizleme
    Axis {
        road: Box<Road>,
    },
    /// `at`. some'nin kurbunu `q`'dan geçiren yarıçap
    Through {
        road: Box<Road>,
        at: usize,
        q: [f64; 2],
    },
    Split {
        road: Box<Road>,
        s: f64,
    },
    Join {
        roads: Box<[Road; 2]>,
    },
    /// uygunluk bantları; `road` yoksa çalışılan yol
    Bands {
        #[serde(default)]
        road: Option<u32>,
    },
    /// plandaki kenarlardan km aralıklarına tip
    Types {
        road: Box<Road>,
        layer: String,
        step: f64,
        tolerance: f64,
    },
    /// kamulaştırma sınırı ve parsel alanları; `draw`: katmanın ön adı
    Expropriate {
        #[serde(default)]
        road: Option<u32>,
        margin: f64,
        parcels: String,
        #[serde(default)]
        draw: Option<String>,
    },
    AsBuilt {
        from: AsBuilt,
    },
    /// verilen yolun kazı ve dolgusu; çalışılan yol değişmez
    Measure {
        road: Box<Road>,
    },
    /// çalışılmayan yolların planı
    Others,
    /// km'lere göre uygulanan şev kuralları
    Slopes {
        #[serde(default)]
        road: Option<u32>,
    },
}

impl Work {
    pub(crate) fn road(&self, job: Job) -> Result<Value, TaskError> {
        let none = || TaskError::new("road_none", "");
        let t = self.current_terrain();
        // çalışılan yol gerektirmeyenler
        let job = match job {
            Job::FromLines { ids } => return self.route_from(&ids),
            Job::Zero { a, b, grade } => return self.route_zero(a, b, grade),
            Job::Fit { ids, tolerance } => return self.route_fit(&ids, tolerance),
            Job::Through { road, at, q } => return self.route_through(&road, at, q),
            Job::Axis { road } => return crate::route::axis(&road),
            Job::Split { road, s } => return self.route_split(&road, s),
            Job::Join { roads } => return self.route_join([&roads[0], &roads[1]]),
            Job::Bands { road } => return self.route_bands(road),
            Job::Types { road, layer, step, tolerance } => return self.route_types(&road, &layer, step, tolerance),
            Job::Expropriate { road, margin, parcels, draw } => return self.expropriate(road, margin, &parcels, draw.as_deref()),
            Job::AsBuilt { from } => return self.as_built(&from),
            Job::Measure { road } => return self.route_measure(&road),
            Job::Others => return crate::task::value(t.other_roads()),
            Job::Slopes { road } => return crate::task::value(t.slope_strip(road).ok_or_else(none)?),
            job => job,
        };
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
            _ => unreachable!("yukarıda"),
        }
    }
}

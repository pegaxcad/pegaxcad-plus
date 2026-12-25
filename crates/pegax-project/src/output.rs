//! Pafta ve PDF çıktısı: açık çizim, arazi sonuçları ve yol `pegax-plot`'un girdisine çevrilir.

use crate::{TaskError, Work};
use pegax_calc::earthwork::cross_section;
use pegax_calc::station::multiples;
use pegax_plot::pdf::Pdf;
use pegax_plot::section::{Bend, Cross, Profile};
use pegax_plot::{plan, section, Fault, Layered, Settings, Words};
use pegax_terrain::RoadWorks;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum View {
    Plan,
    Profile,
    Cross,
}

/// Çıktı isteği.
#[derive(Clone, Debug, Deserialize)]
pub struct Job {
    pub view: View,
    pub settings: Settings,
    pub words: Words,
    /// katmanların görünürlüğü, çizimin sırasında
    #[serde(default)]
    pub visible: Vec<bool>,
    /// kanal kesiti şablonu için şebeke
    #[serde(default)]
    pub utility: Option<Box<crate::UtilitySettings>>,
    /// plan paftalarının arka plan haritaları, paftaların sırasında
    #[serde(default)]
    pub maps: Vec<Backdrop>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Backdrop {
    /// JPEG, base64
    pub image: String,
    pub credit: String,
}

/// Planda paftanın yeri.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Place {
    pub name: String,
    pub corners: [[f64; 2]; 4],
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Output {
    pub pages: usize,
    /// plan paftaları
    pub sheets: Vec<Place>,
    /// çizimin tek paftaya sığdığı ölçek
    pub fit: Option<f64>,
    /// kâğıda sığmayan en kesit sayısı
    pub large: usize,
}

impl Work {
    /// Çıktıyı kurar; `write` değilse yalnız paftaların yerini ve sayısını bulur.
    pub fn plot(&self, job: &Job, write: bool) -> Result<(Vec<u8>, Output), Fault> {
        let (s, w) = (&job.settings, &job.words);
        if !s.valid() {
            return Err(Fault::Invalid);
        }
        let mut pdf = Pdf::default();
        let terrain = self.current_terrain();
        let road = terrain.works();
        let mut out = Output::default();
        match job.view {
            View::Plan => {
                let d = self.drawing();
                let skip = self.editor().doc().layers.iter().map(|l| l.more.no_plot).collect();
                let contours = terrain.overlay();
                let plan = s.terrain.then(|| terrain.road_document()).flatten().map(|d| pegax_model::tessellate(&d, Default::default()));
                let mut parts = vec![Layered { drawing: &d, visible: &job.visible, skip }];
                if s.terrain {
                    parts.insert(0, Layered { drawing: &contours, visible: &[], skip: vec![] });
                    parts.extend(plan.iter().map(|d| Layered { drawing: d, visible: &[], skip: vec![] }));
                }
                let axis: Vec<_> = road.iter().flat_map(|r| r.works.lines[0].iter().map(|p| [p[0], p[1]])).collect();
                let list = plan::sheets(s, &parts, &axis)?;
                out.fit = plan::bounds(&parts).map(|b| plan::fitting(s, b));
                out.pages = list.len() + (s.key && list.len() > 1) as usize;
                out.sheets = list.iter().map(|s| Place { name: s.name.clone(), corners: s.corners() }).collect();
                if write {
                    use base64::Engine;
                    let maps = job.maps.iter().map(|m| plan::Backdrop {
                        jpeg: base64::engine::general_purpose::STANDARD.decode(&m.image).unwrap_or_default(),
                        credit: m.credit.clone(),
                    });
                    plan::draw(&mut pdf, s, w, &parts, &list, maps.collect());
                }
            }
            View::Profile => {
                let regions = road.as_ref().map(|r| r.design().regions()).unwrap_or_default();
                let data = match &road {
                    Some(r) => road_profile(r),
                    None => {
                        let c = terrain.charts()[0].clone().ok_or(Fault::Empty)?;
                        let line = |z: &[f64]| c.d.iter().zip(z).map(|(d, z)| [*d, *z]).collect();
                        let step = s.profile_scale / 100.0;
                        let end = c.d.last().copied().unwrap_or(0.0);
                        let mut stations: Vec<f64> = (0..=((end / step) as usize).min(100_000)).map(|i| i as f64 * step).collect();
                        stations.extend(&c.breaks);
                        stations.sort_by(f64::total_cmp);
                        Profile { ground: line(&c.z), design: line(&c.reference), stations, ..Default::default() }
                    }
                };
                // bölümler yolun başından ölçülür
                let start = road.as_ref().map_or(0.0, |r| r.design().start);
                let shown = |q: f64| match regions.iter().find(|r| q - start <= r.to + 1e-6).or(regions.last()) {
                    Some(r) => w.km(r.shown(q - start)),
                    None => w.num(q, 2),
                };
                out.pages = section::pages(s, &data)?.len();
                if write {
                    section::profile(&mut pdf, s, w, &data, &shown)?;
                }
            }
            View::Cross => {
                let list = self.crosses(w)?;
                // sayfa sayısı yerleşimden çıkar
                out.large = section::cross(&mut pdf, s, w, &list);
                out.pages = pdf.pages();
            }
        }
        let title = [&s.project, &s.title].into_iter().map(|t| t.trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" — ");
        Ok((if write { pdf.finish(&title) } else { vec![] }, out))
    }

    /// En kesitler: yolun kübaj kesitleri; yol yoksa çizilen kesit çizgisi.
    pub(crate) fn crosses(&self, w: &Words) -> Result<Vec<Cross>, Fault> {
        let terrain = self.current_terrain();
        if let Some(r) = terrain.works() {
            return Ok(road_sections(&r, w));
        }
        let c = terrain.charts()[1].clone().ok_or(Fault::Empty)?;
        let line = |z: &[f64]| c.d.iter().zip(z).map(|(d, z)| [*d, *z]).collect();
        let a = pegax_terrain::section::area(&c).unwrap_or_default();
        Ok(vec![Cross { ground: line(&c.z), design: line(&c.reference), areas: [a.cut, a.fill, 0.0], ..Default::default() }])
    }
    /// Şablonlu en kesit paftaları; PDF ya da uzantısı DWG ise DWG. `path` yoksa yalnız sayılır.
    pub(crate) fn plot_template(&self, job: &Job, path: Option<&Path>) -> Result<Output, TaskError> {
        let (s, w) = (&job.settings, &job.words);
        let Some(t) = s.template.as_deref().filter(|_| s.valid()) else { return Err(TaskError::new("invalid", "")) };
        let list = crate::template::sections(self, t, w, job.utility.as_deref())?;
        let Some(path) = path else {
            let l = pegax_plot::template::layout(t, s, &list);
            return Ok(Output { pages: l.pages, large: l.large, ..Default::default() });
        };
        let mut pdf = Pdf::default();
        let l = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("dwg")) {
            let (pages, l) = pegax_plot::template::sheets(t, s, w, &pdf.font, &list);
            let own = std::fs::canonicalize(&self.origin().path);
            if own.is_ok_and(|p| std::fs::canonicalize(path).is_ok_and(|q| p == q)) {
                return Err(TaskError::new("in_place", ""));
            }
            pegax_io::save(path, &crate::template::document(t, &pages, s.black)).map_err(|e| match e {
                pegax_io::SaveError::Io(e) => TaskError::new("save_io", e),
                pegax_io::SaveError::TooLarge => TaskError::new("too_large", ""),
                pegax_io::SaveError::TooManyLayers(n) => TaskError::new("too_many_layers", n),
            })?;
            l
        } else {
            let l = pegax_plot::template::write(&mut pdf, t, s, w, &list);
            let bytes = pdf.finish(&s.title);
            pegax_io::replace(path, |f| std::io::Write::write_all(f, &bytes)).map_err(|e| TaskError::new("save_io", e))?;
            l
        };
        Ok(Output { pages: l.pages, large: l.large, ..Default::default() })
    }

    pub fn plot_to(&self, job: &Job, path: &Path) -> Result<Output, PlotError> {
        let (bytes, out) = self.plot(job, true).map_err(PlotError::Plot)?;
        pegax_io::replace(path, |f| std::io::Write::write_all(f, &bytes)).map_err(PlotError::Io)?;
        Ok(out)
    }
}

#[derive(Debug)]
pub enum PlotError {
    Plot(Fault),
    Io(std::io::Error),
}

pub(crate) fn road_profile(r: &RoadWorks) -> Profile {
    let (d, w) = (r.design(), &r.works);
    let line = |k: usize| w.profile.iter().map(|p| [p[0] + d.start, p[k]]).collect();
    // çizelgede önce yuvarlak istasyonlar yer tutar
    let mut stations: Vec<f64> = multiples(&d.regions(), d.used.interval).map(|m| m.1 + d.start).collect();
    stations.extend(d.alignment.main_points().iter().map(|s| s + d.start));
    stations.sort_by(f64::total_cmp);
    let bends = d.alignment.curves.iter().map(|c| c.shifted(d.start));
    let bends =
        bends.map(|c| Bend { ts: c.ts, sc: c.sc, cs: c.cs, st: c.st, r: c.r, r2: c.r2, ls: c.ls, ls2: c.ls2, dir: c.dir }).collect();
    let pvis = d.profile.pvis.iter().map(|p| [p.s + d.start, p.z, p.l.unwrap_or(0.0)]).collect();
    Profile { ground: line(1), design: line(2), stations, pvis, bends, ..Default::default() }
}

fn road_sections(r: &RoadWorks, w: &Words) -> Vec<Cross> {
    let d = r.design();
    let regions = d.regions();
    let one = |row: &pegax_calc::earthwork::Row| {
        let c = cross_section(d, &r.ground, row.s);
        let at = row.s;
        // eşitlik yerinde iki istasyon da yazılır
        let mut names: Vec<String> =
            regions.iter().filter(|r| at >= r.from - 1e-6 && at <= r.to + 1e-6).map(|r| w.km(r.shown(at))).collect();
        names.dedup();
        let stations = regions.iter().filter(|r| at >= r.from - 1e-6 && at <= r.to + 1e-6).map(|r| r.shown(at)).collect();
        Cross {
            stations,
            axis: Some(d.profile.z(at)),
            name: names.join(" = "),
            ground: c.ground,
            design: c.design,
            stripped: c.stripped,
            areas: [c.area.cut, c.area.fill, c.area.strip],
            ..Default::default()
        }
    };
    r.works.table.rows.iter().map(one).collect()
}

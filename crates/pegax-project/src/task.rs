//! Modüllerin tek kapısı: arayüzün isteği (`{"module": …}`) açık çalışmada yürütülür, yanıtı JSON'dur.
//! Çizimi değiştiren görevler, değişikliği [`pegax_edit::Editor::commit`] ile tek geri alınabilir adım olarak yapar.

use crate::output::{Job, PlotError, View};
use crate::{
    cadastre, compare, dig, exchange, junction, layers, measure, notes, package, part, points, refs, road, sheets, site, surface, survey,
    tags, template, utility, Work,
};
use pegax_edit::{Fence, FenceMode};
use pegax_plot::Fault;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "module", rename_all = "camelCase")]
pub enum Task {
    /// `path` yoksa yalnız paftaların yeri ve sayısı
    Plot { job: Box<Job>, path: Option<PathBuf> },
    /// en kesit şablonları
    Template { job: Box<template::Job> },
    /// noktaların toplu işleri
    Points { job: Box<points::Job> },
    /// yol, yüzey ve kazının kendi dosyası
    Part { job: Box<part::Job> },
    /// ekran etiketleri
    Tags { job: tags::Job },
    /// adlı yüzeyler
    Surface { job: Box<surface::Job> },
    /// ölçü ve nokta işleri
    Survey { job: Box<survey::Job> },
    /// kadastro ve imar
    Cadastre { job: Box<cadastre::Job> },
    /// atıksu, yağmur suyu ve içme suyu şebekesi
    Utility { job: Box<utility::Job> },
    /// kavşak
    Junction { job: Box<junction::Job> },
    /// kübaj, temel kazısı, arazi düzenleme
    Site { job: Box<site::Job> },
    /// aşamalı kazı
    Dig { job: Box<dig::Job> },
    /// yol ekranı: eşyükselti, denge, aplikasyon, çizime işleme
    Road { job: road::Job },
    /// katman özeti, kot yazılarından kot atama
    Layers { job: layers::Job },
    /// alanlar, blok kütüphanesi, semboller, yazım denetimi
    Notes { job: notes::Job },
    /// alışveriş biçimleri: içe ve dışa aktarma, tablo
    Exchange { job: Box<exchange::Job> },
    /// ölçme ve koordinat araçları
    Measure { job: Box<measure::Job> },
    /// referans dosyalar
    Refs { job: Box<refs::Job> },
    /// pafta seti ve toplu çıktı
    Sheets { job: Box<sheets::Job> },
    /// proje şablonu ve standart paketi
    Package { job: Box<package::Job> },
    /// başka sürümle karşılaştırma
    Compare { job: Box<compare::Job> },
    /// açık olmayan bir çizim dosyasının denetimi
    Check { path: PathBuf },
    /// çitin aldıkları ayrı bir çizim dosyasına
    Fence { fence: Fence, mode: FenceMode, visible: Vec<bool>, path: PathBuf },
    /// PDF hesap raporu
    Report { path: PathBuf, report: Box<pegax_plot::report::Report> },
    /// rapor ya da çizelge; yalnız TXT ve CSV
    Write { path: PathBuf, text: String },
}

/// Arayüzün çevirdiği hata.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TaskError {
    pub code: &'static str,
    pub detail: String,
}

impl TaskError {
    pub(crate) fn new(code: &'static str, detail: impl ToString) -> TaskError {
        TaskError { code, detail: detail.to_string() }
    }
}
/// Düzenleyicinin hatası, arayüzdeki `edit_…` anahtarıyla.
impl From<pegax_edit::Fault> for TaskError {
    fn from(f: pegax_edit::Fault) -> TaskError {
        let name = serde_json::to_value(f).ok().and_then(|v| Some(v.as_str()?.to_owned()));
        TaskError::new("edit", name.unwrap_or_default())
    }
}

/// Panikleyen iş programı düşürmez: `None`. Çizimi değiştiren adımları [`pegax_edit::Editor::commit`] kendisi geri sarar.
pub(crate) fn safely<T>(f: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).ok()
}
pub(crate) fn value(v: impl Serialize) -> Result<Value, TaskError> {
    serde_json::to_value(v).map_err(|e| TaskError { code: "internal", detail: e.to_string() })
}

impl Work {
    pub fn run(&self, task: Task) -> Result<Value, TaskError> {
        safely(|| self.perform(task)).unwrap_or_else(|| Err(TaskError::new("edit", "broken")))
    }
    fn perform(&self, task: Task) -> Result<Value, TaskError> {
        match task {
            Task::Plot { job, path } if job.view == View::Cross && job.settings.template.is_some() => {
                value(self.plot_template(&job, path.as_deref())?)
            }
            Task::Template { job } => self.template(*job),
            Task::Plot { job, path: None } => value(self.plot(&job, false).map_err(fault)?.1),
            Task::Plot { job, path: Some(path) } => value(self.plot_to(&job, &path).map_err(|e| match e {
                PlotError::Plot(f) => fault(f),
                PlotError::Io(e) => TaskError { code: "save_io", detail: e.to_string() },
            })?),
            Task::Points { job } => self.points(*job),
            Task::Part { job } => self.part(*job),
            Task::Tags { job } => self.tags(job),
            Task::Surface { job } => self.surfaces(*job),
            Task::Survey { job } => self.survey(*job),
            Task::Cadastre { job } => self.cadastre(*job),
            Task::Utility { job } => self.utility(*job),
            Task::Junction { job } => self.junction(*job),
            Task::Site { job } => self.site(*job),
            Task::Dig { job } => self.dig(*job),
            Task::Road { job } => self.road(job),
            Task::Layers { job } => self.layers(job),
            Task::Notes { job } => self.note_job(job),
            Task::Exchange { job } => self.exchange(*job),
            Task::Measure { job } => self.measure(*job),
            Task::Refs { job } => self.refs_job(*job),
            Task::Sheets { job } => self.sheets_job(*job),
            Task::Package { job } => self.package(*job),
            Task::Check { path } => {
                let doc = pegax_io::check_file(&path).map_err(|e| TaskError::new("check_unreadable", format!("{e:?}")))?;
                let d = doc.damage;
                value(serde_json::json!({
                    "objects": doc.entities.iter().filter(|e| !e.is_deleted()).count(),
                    "layers": doc.layers.len(),
                    "blocks": doc.blocks().len(),
                    "damage": d.map(|d| serde_json::json!({ "objects": d.objects, "suspect": d.suspect, "scanned": d.scanned, "missing": d.missing })),
                }))
            }
            Task::Compare { job } => self.compare(*job),
            Task::Fence { fence, mode, visible, path } => value(self.export_fence(&fence, mode, &visible, &path)?),
            Task::Report { path, report } => {
                let bytes = pegax_plot::report::write(&report);
                pegax_io::replace(&path, |f| std::io::Write::write_all(f, &bytes)).map_err(|e| TaskError::new("save_io", e))?;
                Ok(Value::Null)
            }
            Task::Write { path, text } => {
                let good = path.extension().is_some_and(|e| ["txt", "csv"].iter().any(|k| e.eq_ignore_ascii_case(k)));
                if !good {
                    return Err(TaskError::new("save_io", path.display()));
                }
                write_text(&path, &text)?;
                Ok(Value::Null)
            }
        }
    }
}

pub(crate) fn fault(f: Fault) -> TaskError {
    let code = match f {
        Fault::Empty => "plot_empty",
        Fault::TooMany => "plot_many",
        Fault::Height => "plot_height",
        Fault::NoRoad => "plot_road",
        Fault::Invalid => "invalid",
    };
    TaskError { code, detail: String::new() }
}

/// CSV, Excel'in Türkçe harfleri tanıması için UTF-8 imiyle yazılır; öteki dosyada im, ilk noktanın adını bozar.
pub(crate) fn write_text(path: &std::path::Path, text: &str) -> Result<(), TaskError> {
    let mark: &[u8] = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) { b"\xEF\xBB\xBF" } else { b"" };
    let bytes = [mark, text.as_bytes()].concat();
    pegax_io::replace(path, |f| std::io::Write::write_all(f, &bytes)).map_err(|e| TaskError::new("save_io", e))
}

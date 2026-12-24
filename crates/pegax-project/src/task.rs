//! Modüllerin tek kapısı: arayüzün isteği (`{"module": …}`) açık çalışmada yürütülür, yanıtı JSON'dur.
//! Çizimi değiştiren görevler, değişikliği [`pegax_edit::Editor::commit`] ile tek geri alınabilir adım olarak yapar.

use crate::output::{Job, PlotError};
use crate::Work;
use pegax_plot::Fault;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "module", rename_all = "camelCase")]
pub enum Task {
    /// `path` yoksa yalnız paftaların yeri ve sayısı
    Plot { job: Job, path: Option<PathBuf> },
}

/// Arayüzün çevirdiği hata.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TaskError {
    pub code: &'static str,
    pub detail: String,
}

fn value(v: impl Serialize) -> Result<Value, TaskError> {
    serde_json::to_value(v).map_err(|e| TaskError { code: "internal", detail: e.to_string() })
}

impl Work {
    pub fn run(&self, task: Task) -> Result<Value, TaskError> {
        match task {
            Task::Plot { job, path: None } => value(self.plot(&job, false).map_err(fault)?.1),
            Task::Plot { job, path: Some(path) } => value(self.plot_to(&job, &path).map_err(|e| match e {
                PlotError::Plot(f) => fault(f),
                PlotError::Io(e) => TaskError { code: "save_io", detail: e.to_string() },
            })?),
        }
    }
}

fn fault(f: Fault) -> TaskError {
    let code = match f {
        Fault::Empty => "plot_empty",
        Fault::TooMany => "plot_many",
        Fault::Height => "plot_height",
        Fault::NoRoad => "plot_road",
        Fault::Invalid => "invalid",
    };
    TaskError { code, detail: String::new() }
}

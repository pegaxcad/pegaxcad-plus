//! Ekran etiketlerinin arayüzle bağı: görünen yerin etiketleri ve seçilenin etiketini çizime yazmak. Hesap [`pegax_edit::Tags`].

use crate::task::TaskError;
use crate::Work;
use pegax_edit::{TagView, Tags};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Job {
    /// Görünen yerdeki etiketler: `[kimlik, tür, x, y, dönüklük, yazı]`
    Seen { show: Tags, seen: [f64; 4], pixel: f64, size: f64, apart: bool, visible: Vec<bool> },
    /// Seçilenlerin açık etiketleri bağlı yazı olur
    Write { show: Tags, ids: Vec<u32>, height: f64, layer: String },
}

impl Work {
    pub(crate) fn tags(&self, job: Job) -> Result<Value, TaskError> {
        match job {
            Job::Seen { show, seen, pixel, size, apart, visible } => {
                let ground = if show.triangle { self.surface(None) } else { None };
                let levels: Vec<[f64; 3]> = ground.map_or(vec![], |t| {
                    let n = t.m.x.len();
                    let on = |p: &[f64; 3]| p[0] >= seen[0] && p[0] <= seen[2] && p[1] >= seen[1] && p[1] <= seen[3];
                    (0..n).map(|v| t.m.world(v)).filter(on).collect()
                });
                let v = TagView { seen, pixel, size, apart, visible: &visible, levels: &levels };
                let list = self.editor().tags(&show, &v);
                Ok(json!(list.iter().map(|t| json!([t.id, t.shown, t.at[0], t.at[1], t.turn, t.text])).collect::<Vec<_>>()))
            }
            Job::Write { show, ids, height, layer } => {
                let made = self.editor().write_tags(&show, &ids, height, &layer)?;
                Ok(json!({ "ids": made }))
            }
        }
    }
}

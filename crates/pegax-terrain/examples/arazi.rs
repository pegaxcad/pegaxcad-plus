//! Arayüz testinin arazi komutları (Tauri kabuğundaki karşılıklarıyla aynı JSON ve ikili biçim).
//!
//! Kullanım: `arazi <çizim> [kurtarma klasörü]`; standart girdide satır başına bir istek (JSON), çıktıda satır başına bir yanıt (JSON):
//! `{"cmd":"open"}`, `{"cmd":"choices"}`, `{"cmd":"update","settings":{…}}`, `{"cmd":"overlay","path":"çıktı.bin"}`, `{"cmd":"sections","path":"çıktı.bin"}`,
//! `{"cmd":"road","path":"çıktı.bin"}`,
//! `{"cmd":"save","path":…,"road":true}`, `{"cmd":"notes"}`, `{"cmd":"routes","path":…}`,
//! `{"cmd":"projectSave","path":…,"work":{…}}`, `{"cmd":"projectOpen","path":…}`, `{"cmd":"projectRestore","project":{…}}`,
//! `{"cmd":"recoveryWrite","file":null,"work":{…}}`, `recoveryList`, `recoveryOpen`, `recoveryDiscard` (`id`), `recoveryRelease`, `recoveryClear`,
//! `{"cmd":"pick","tool":"flip","x":…,"y":…,"max":…}`, `{"cmd":"at","x":…,"y":…}`

use pegax_project::{Origin, Project};
use serde_json::{json, Value};
use std::io::{BufRead, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).ok_or("kullanım: arazi <çizim>")?;
    let (doc, stamp) = Origin::read(path.as_ref())?;
    let mut drawing = pegax_model::tessellate(&doc, Default::default());
    let mut t = pegax_terrain::Terrain::new(&doc, &mut drawing);
    let origin = Origin::new(path.into(), stamp, &drawing);
    let mut recovery = pegax_project::recovery::Recovery::new(std::env::args_os().nth(2).unwrap_or_default().into());
    for line in std::io::stdin().lock().lines() {
        let mut q: Value = serde_json::from_str(&line?)?;
        let out = match q["cmd"].as_str() {
            // çizim yeniden açılınca çalışma da baştan kurulur
            Some("open") => {
                t = pegax_terrain::Terrain::new(&doc, &mut pegax_model::tessellate(&doc, Default::default()));
                json!(true)
            }
            Some("choices") => serde_json::to_value(t.choices())?,
            Some("update") => serde_json::to_value(t.update(&serde_json::from_value(q["settings"].take())?))?,
            Some("overlay") => {
                std::fs::write(q["path"].as_str().ok_or("path")?, pegax_model::wire::encode(&t.overlay()))?;
                json!(true)
            }
            Some("sections") => {
                std::fs::write(q["path"].as_str().ok_or("path")?, t.sections())?;
                json!(true)
            }
            Some("road") => {
                std::fs::write(q["path"].as_str().ok_or("path")?, t.road())?;
                json!(true)
            }
            Some("save") => {
                let s = pegax_project::export(&t, q["path"].as_str().ok_or("path")?.as_ref(), q["road"] == true)
                    .map_err(|e| format!("{e:?}"))?;
                json!({ "written": s.written, "dropped": s.dropped, "outlined": s.outlined })
            }
            Some("notes") => json!(doc.notes.iter().map(|n| json!([n.code, n.args])).collect::<Vec<_>>()),
            Some("routes") => match pegax_io::routes(q["path"].as_str().ok_or("path")?.as_ref()) {
                Ok(r) => serde_json::to_value(r)?,
                Err(_) => json!({ "code": "not_landxml", "detail": "" }),
            },
            Some("projectSave") => {
                let path =
                    pegax_project::save(q["path"].as_str().ok_or("path")?.as_ref(), &origin, serde_json::from_value(q["work"].clone())?)?;
                serde_json::to_value(path)?
            }
            Some("projectOpen") => match pegax_project::open(q["path"].as_str().ok_or("path")?.as_ref()) {
                Ok(p) => serde_json::to_value(p)?,
                Err(e) => json!({ "code": "project_corrupt", "detail": e.to_string() }),
            },
            Some("projectRestore") => serde_json::to_value(serde_json::from_value::<Project>(q["project"].take())?.restore(&origin))?,
            Some("recoveryWrite") => {
                recovery.write(&origin, serde_json::from_value(q["file"].take())?, serde_json::from_value(q["work"].take())?)?;
                json!(true)
            }
            Some("recoveryList") => serde_json::to_value(recovery.list())?,
            Some("recoveryOpen") => match recovery.open(q["id"].as_str().ok_or("id")?) {
                Ok(p) => serde_json::to_value(p)?,
                Err(e) => json!({ "code": "project_corrupt", "detail": e.to_string() }),
            },
            Some("recoveryDiscard") => {
                recovery.discard(q["id"].as_str().ok_or("id")?)?;
                json!(true)
            }
            Some("recoveryRelease") => {
                recovery.release();
                json!(true)
            }
            Some("recoveryClear") => {
                recovery.clear()?;
                json!(true)
            }
            Some("pick") => {
                let n = |k: &str| q[k].as_f64().ok_or("sayı");
                serde_json::to_value(t.pick(serde_json::from_value(q["tool"].clone())?, n("x")?, n("y")?, n("max")?))?
            }
            Some("at") => serde_json::to_value(t.at(q["x"].as_f64().ok_or("x")?, q["y"].as_f64().ok_or("y")?))?,
            _ => return Err("bilinmeyen istek".into()),
        };
        println!("{out}");
        std::io::stdout().flush()?;
    }
    Ok(())
}

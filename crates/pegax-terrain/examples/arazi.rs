//! Arayüz testinin arazi komutları (Tauri kabuğundaki karşılıklarıyla aynı JSON ve ikili biçim).
//!
//! Kullanım: `arazi <çizim> [kurtarma klasörü]`; standart girdide satır başına bir istek (JSON), çıktıda satır başına bir yanıt (JSON):
//! `{"cmd":"open"}`, `{"cmd":"choices"}`, `{"cmd":"update","settings":{…}}`, `{"cmd":"overlay","path":"çıktı.bin"}`, `{"cmd":"sections","path":"çıktı.bin"}`,
//! `{"cmd":"road","path":"çıktı.bin"}`, `{"cmd":"scene","query":{"visible":[…]},"path":"çıktı.bin"}`,
//! `{"cmd":"openFile","drawing":…,"path":…}`, `{"cmd":"blank","path":…}`, `{"cmd":"edit","request":{…}}`, `{"cmd":"view","redraw":false,"path":…}`, `{"cmd":"saveDrawing","path":…}`,
//! `{"cmd":"detail","area":[…],"path":…}`, `{"cmd":"glow","ids":[…],"path":…}`, `{"cmd":"references","path":…}`, `comparison`, `crsPoints` (`epsg`, `inverse`, `points`), `crsConvergence`,
//! `{"cmd":"task","task":{…}}` (`pegax_project::Task`),
//! `{"cmd":"save","path":…,"road":true}`, `{"cmd":"notes"}`, `{"cmd":"routes","path":…}`,
//! `{"cmd":"projectSave","path":…,"work":{…}}`, `{"cmd":"projectOpen","path":…}`, `{"cmd":"projectRestore","project":{…}}`,
//! `{"cmd":"recoveryWrite","file":null,"work":{…}}`, `recoveryList`, `recoveryOpen`, `recoveryDiscard` (`id`), `recoveryRelease`, `recoveryClear`, `backupWrite` (`keep`), `backupList`, `backupOpen`,
//! `{"cmd":"pick","tool":"flip","x":…,"y":…,"max":…}`, `{"cmd":"at","x":…,"y":…}`, `{"cmd":"heights","points":[[x,y],…]}`

use pegax_project::Work;
use serde_json::{json, Value};
use std::io::{BufRead, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).ok_or("kullanım: arazi <çizim>")?;
    let mut tabs = pegax_project::tabs::Tabs::new(std::env::args_os().nth(2).unwrap_or_default().into());
    tabs.put(0, Work::open((&path).into())?.0);
    // arayüz bir çizim açmadan önce sorulanlar
    let first = tabs.current().ok_or("çizim")?;
    for line in std::io::stdin().lock().lines() {
        let mut q: Value = serde_json::from_str(&line?)?;
        let tab = q["tab"].as_u64().unwrap_or(0) as u32;
        let w = tabs.current().unwrap_or_else(|| first.clone());
        let slot = tabs.recovery(tab);
        let mut recovery = slot.lock().map_err(|e| e.to_string())?;
        let out = match q["cmd"].as_str() {
            // çizim yeniden açılınca çalışma da baştan kurulur
            Some("open") => {
                tabs.put(tab, Work::open((&path).into())?.0);
                json!(true)
            }
            Some("openFile") => match Work::open(serde_json::from_value(q["drawing"].take())?) {
                Ok((new, bytes)) => {
                    std::fs::write(q["path"].as_str().ok_or("path")?, bytes)?;
                    tabs.put(tab, new);
                    json!(true)
                }
                Err(e) => json!({ "code": "io", "detail": e.to_string() }),
            },
            Some("blank") => {
                let (new, bytes) = Work::blank();
                std::fs::write(q["path"].as_str().ok_or("path")?, bytes)?;
                tabs.put(tab, new);
                json!(true)
            }
            Some("tabSelect") => json!(tabs.select(tab)),
            Some("tabClose") => {
                tabs.close(tab);
                json!(true)
            }
            Some("tabsReset") => {
                tabs.reset();
                json!(true)
            }
            Some("edit") => match w.edit(serde_json::from_value(q["request"].take())?) {
                Ok(v) => v,
                Err(f) => json!({ "code": "edit", "detail": f }),
            },
            Some("view") => {
                std::fs::write(q["path"].as_str().ok_or("path")?, w.view(q["redraw"] == true))?;
                json!(true)
            }
            Some("detail") => {
                let bytes = w.detail(serde_json::from_value(q["area"].take())?);
                std::fs::write(q["path"].as_str().ok_or("path")?, bytes)?;
                json!(true)
            }
            Some("glow") => {
                let bytes = w.glow(&serde_json::from_value::<Vec<u32>>(q["ids"].take())?);
                std::fs::write(q["path"].as_str().ok_or("path")?, bytes)?;
                json!(true)
            }
            Some("references") => {
                std::fs::write(q["path"].as_str().ok_or("path")?, w.references())?;
                json!(true)
            }
            Some("glimpse") => {
                let drawing: std::path::PathBuf = serde_json::from_value(q["drawing"].take())?;
                std::fs::write(q["path"].as_str().ok_or("path")?, pegax_project::glimpse(&drawing))?;
                json!(true)
            }
            Some("comparison") => {
                std::fs::write(q["path"].as_str().ok_or("path")?, w.comparison())?;
                json!(true)
            }
            Some("crsPoints") => json!(pegax_crs::points(
                q["epsg"].as_i64().unwrap_or(0) as i32,
                q["inverse"] == true,
                &serde_json::from_value::<Vec<f64>>(q["points"].take())?
            )),
            Some("crsConvergence") => {
                let at = |k: &str| q[k].as_f64().unwrap_or(f64::NAN);
                json!(pegax_crs::by_epsg(q["epsg"].as_i64().unwrap_or(0) as i32).map(|c| c.convergence(at("east"), at("north"))))
            }
            Some("saveDrawing") => match w.save(q["path"].as_str().ok_or("path")?.as_ref()) {
                Ok(s) => json!({ "written": s.written, "dropped": s.dropped, "outlined": s.outlined }),
                Err(e) => json!({ "code": "save_io", "detail": format!("{e:?}") }),
            },
            Some("task") => match w.run(serde_json::from_value(q["task"].take())?) {
                Ok(v) => v,
                Err(e) => json!({ "code": e.code, "detail": e.detail }),
            },
            Some("choices") => serde_json::to_value(w.current_terrain().choices())?,
            Some("update") => serde_json::to_value(w.current_terrain().update(&serde_json::from_value(q["settings"].take())?))?,
            Some("overlay") => {
                std::fs::write(q["path"].as_str().ok_or("path")?, pegax_model::wire::encode(&w.terrain().overlay()))?;
                json!(true)
            }
            Some("sections") => {
                std::fs::write(q["path"].as_str().ok_or("path")?, w.terrain().sections())?;
                json!(true)
            }
            Some("road") => {
                std::fs::write(q["path"].as_str().ok_or("path")?, w.terrain().road())?;
                json!(true)
            }
            Some("cross") => {
                std::fs::write(q["path"].as_str().ok_or("path")?, w.terrain().cross_at(q["s"].as_f64().unwrap_or(f64::NAN)))?;
                json!(true)
            }
            Some("scene") => {
                std::fs::write(q["path"].as_str().ok_or("path")?, w.scene(&serde_json::from_value(q["query"].clone())?))?;
                json!(true)
            }
            Some("save") => {
                let s = pegax_project::export(w.terrain(), q["path"].as_str().ok_or("path")?.as_ref(), q["road"] == true)
                    .map_err(|e| format!("{e:?}"))?;
                json!({ "written": s.written, "dropped": s.dropped, "outlined": s.outlined })
            }
            Some("notes") => json!(w.editor().doc().notes.iter().map(|n| json!([n.code, n.args])).collect::<Vec<_>>()),
            Some("routes") => match pegax_io::routes(q["path"].as_str().ok_or("path")?.as_ref()) {
                Ok(r) => serde_json::to_value(r)?,
                Err(_) => json!({ "code": "not_landxml", "detail": "" }),
            },
            Some("projectSave") => {
                let work = serde_json::from_value(q["work"].clone())?;
                let path = w.save_project(q["path"].as_str().ok_or("path")?.as_ref(), work)?;
                serde_json::to_value(path)?
            }
            Some("projectOpen") => match pegax_project::open(q["path"].as_str().ok_or("path")?.as_ref()) {
                Ok(p) => serde_json::to_value(p)?,
                Err(e) => json!({ "code": "project_corrupt", "detail": e.to_string() }),
            },
            Some("projectJson") => serde_json::to_value(pegax_project::file::describe(q["path"].as_str().ok_or("path")?.as_ref())?)?,
            Some("projectRestore") => serde_json::to_value(w.restore(&serde_json::from_value(q["project"].take())?))?,
            Some("recoveryWrite") => {
                recovery.write(
                    &tabs.get(tab).ok_or("sekme")?.origin(),
                    serde_json::from_value(q["file"].take())?,
                    serde_json::from_value(q["work"].take())?,
                )?;
                json!(true)
            }
            Some("recoveryList") => serde_json::to_value(recovery.list())?,
            Some("recoveryOpen") => match recovery.open(q["id"].as_str().ok_or("id")?) {
                Ok(p) => serde_json::to_value(p)?,
                Err(e) => json!({ "code": "project_corrupt", "detail": e.to_string() }),
            },
            Some("backupWrite") => serde_json::to_value(recovery.backup(
                &tabs.get(tab).ok_or("sekme")?.origin(),
                serde_json::from_value(q["file"].take())?,
                serde_json::from_value(q["work"].take())?,
                q["keep"].as_u64().unwrap_or(1) as usize,
            )?)?,
            Some("backupList") => serde_json::to_value(recovery.backup_list())?,
            Some("backupOpen") => match recovery.backup_open(q["id"].as_str().ok_or("id")?) {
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
                serde_json::to_value(w.terrain().pick(serde_json::from_value(q["tool"].clone())?, n("x")?, n("y")?, n("max")?))?
            }
            Some("heights") => serde_json::to_value(w.terrain().heights(&serde_json::from_value::<Vec<[f64; 2]>>(q["points"].take())?))?,
            Some("at") => serde_json::to_value(w.terrain().at(q["x"].as_f64().ok_or("x")?, q["y"].as_f64().ok_or("y")?))?,
            _ => return Err("bilinmeyen istek".into()),
        };
        println!("{out}");
        std::io::stdout().flush()?;
    }
    Ok(())
}

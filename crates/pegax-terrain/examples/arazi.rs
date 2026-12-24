//! Arayüz testinin arazi komutları (Tauri kabuğundaki karşılıklarıyla aynı JSON ve ikili biçim).
//!
//! Kullanım: `arazi <çizim>`; standart girdide satır başına bir istek (JSON), çıktıda satır başına bir yanıt (JSON):
//! `{"cmd":"choices"}`, `{"cmd":"update","settings":{…}}`, `{"cmd":"overlay","path":"çıktı.bin"}`, `{"cmd":"sections","path":"çıktı.bin"}`,
//! `{"cmd":"road","path":"çıktı.bin"}`,
//! `{"cmd":"pick","tool":"flip","x":…,"y":…,"max":…}`, `{"cmd":"at","x":…,"y":…}`

use serde_json::{json, Value};
use std::io::{BufRead, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).ok_or("kullanım: arazi <çizim>")?;
    let doc = pegax_io::read_file(path.as_ref())?;
    let t = pegax_terrain::Terrain::new(&doc, &mut pegax_model::tessellate(&doc, Default::default()));
    for line in std::io::stdin().lock().lines() {
        let mut q: Value = serde_json::from_str(&line?)?;
        let out = match q["cmd"].as_str() {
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

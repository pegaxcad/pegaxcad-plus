// Sürüm derlemesinde Windows'ta ek konsol penceresi açılmasın.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::ipc::Response;

/// Açık belge: kaydederken dosya yeniden okunmaz.
#[derive(Default)]
struct Open(Arc<Mutex<Option<Arc<pegax_model::Document>>>>);

/// Arayüzün çevirdiği hata: kod + ayrıntı.
#[derive(Debug, Serialize)]
struct CommandError {
    code: &'static str,
    detail: String,
}

impl From<pegax_io::Error> for CommandError {
    fn from(e: pegax_io::Error) -> Self {
        use pegax_io::Error::*;
        let (code, detail) = match e {
            Io(e) => ("io", e.to_string()),
            Dxf(pegax_dxf::Error::BinaryDxf) => ("binary_dxf", String::new()),
            Dxf(pegax_dxf::Error::NotDxf) | Dwg(pegax_dwg::Error::NotDwg) | Ncz(pegax_ncz::Error::NotNcz) => ("not_drawing", String::new()),
            Dwg(pegax_dwg::Error::Unsupported(version)) => ("dwg_version", version),
            Dwg(pegax_dwg::Error::Corrupt(what)) => ("dwg_corrupt", what.to_owned()),
            Ncz(pegax_ncz::Error::Truncated) => ("ncz_truncated", String::new()),
        };
        CommandError { code, detail }
    }
}

impl From<pegax_io::SaveError> for CommandError {
    fn from(e: pegax_io::SaveError) -> Self {
        match e {
            pegax_io::SaveError::Io(e) => CommandError { code: "save_io", detail: e.to_string() },
            pegax_io::SaveError::TooLarge => CommandError { code: "too_large", detail: String::new() },
            pegax_io::SaveError::TooManyLayers(n) => CommandError { code: "too_many_layers", detail: n.to_string() },
        }
    }
}

#[derive(Serialize)]
struct Saved {
    written: usize,
    /// seçilen biçime yazılamayan nesne sayısı
    dropped: usize,
    /// NCZ'ye yalnız sınırı yazılan desenli tarama sayısı
    outlined: usize,
}

/// Uzun iş arayüzü durdurmasın.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, CommandError> + Send + 'static) -> Result<T, CommandError> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| CommandError { code: "internal", detail: e.to_string() })?
}

/// Çizimi okur; ekran verisini ikili tampon olarak döndürür (`pegax_model::wire`).
#[tauri::command]
async fn open_drawing(path: PathBuf, state: tauri::State<'_, Open>) -> Result<Response, CommandError> {
    let open = state.0.clone();
    blocking(move || {
        let doc = pegax_io::read_file(&path)?;
        let drawing = pegax_model::tessellate(&doc, Default::default());
        let response = Response::new(pegax_model::wire::encode(&drawing));
        *open.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(doc));
        Ok(response)
    })
    .await
}

/// Açık çizimi uzantısına göre DWG 2000 ya da Netcad NCZ olarak kaydeder.
#[tauri::command]
async fn save_drawing(path: PathBuf, state: tauri::State<'_, Open>) -> Result<Saved, CommandError> {
    let doc = state.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let doc = doc.ok_or(CommandError { code: "internal", detail: "açık çizim yok".into() })?;
    blocking(move || {
        let s = pegax_io::save(&path, &doc)?;
        Ok(Saved { written: s.written, dropped: s.dropped, outlined: s.outlined })
    })
    .await
}

/// Koordinat sistemi listesi: (EPSG, ad, ülke).
#[tauri::command]
async fn crs_list() -> Result<Vec<(i32, &'static str, &'static str)>, CommandError> {
    blocking(|| Ok(pegax_crs::systems().iter().map(|c| (c.epsg, &c.name[..], c.def().map_or("", |d| d.country()))).collect())).await
}

/// İmlecin yeri: WGS84 enlem / boylam, geoit yüksekliği, sistemin geçerlilik alanında mı.
#[derive(Serialize)]
struct Place {
    lat: f64,
    lon: f64,
    inside: bool,
    undulation: Option<f64>,
    model: &'static str,
}

/// Izgara koordinatının yeri; dünya üzerinde değilse `None`.
#[tauri::command]
async fn locate(epsg: i32, east: f64, north: f64) -> Result<Option<Place>, CommandError> {
    blocking(move || {
        let Some(crs) = pegax_crs::by_epsg(epsg) else { return Ok(None) };
        let [lat, lon] = crs.inverse(east, north);
        if !(lat.abs() <= 90.0 && lon.abs() <= 360.0) {
            return Ok(None);
        }
        let lon = if lon > 180.0 {
            lon - 360.0
        } else if lon < -180.0 {
            lon + 360.0
        } else {
            lon
        };
        let geoid = pegax_geoid::undulation(lat, lon);
        Ok(Some(Place {
            lat,
            lon,
            inside: crs.contains(lat, lon),
            undulation: geoid.map(|g| g.0),
            model: geoid.map_or("", |g| g.1.name()),
        }))
    })
    .await
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Open::default())
        .invoke_handler(tauri::generate_handler![open_drawing, save_drawing, crs_list, locate])
        .run(tauri::generate_context!())
        .expect("uygulama başlatılamadı");
}

// Sürüm derlemesinde Windows'ta ek konsol penceresi açılmasın.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use std::path::PathBuf;
use tauri::ipc::Response;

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
            Dxf(pegax_dxf::Error::NotDxf) | Dwg(pegax_dwg::Error::NotDwg) => ("not_drawing", String::new()),
            Dwg(pegax_dwg::Error::Unsupported(version)) => ("dwg_version", version),
            Dwg(pegax_dwg::Error::Corrupt(what)) => ("dwg_corrupt", what.to_owned()),
        };
        CommandError { code, detail }
    }
}

/// Çizimi okur; ekran verisini ikili tampon olarak döndürür (`pegax_model::wire`).
#[tauri::command]
async fn open_drawing(path: PathBuf) -> Result<Response, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        let doc = pegax_io::read_file(&path)?;
        let drawing = pegax_model::tessellate(&doc, Default::default());
        Ok(Response::new(pegax_model::wire::encode(&drawing)))
    })
    .await
    .map_err(|e| CommandError { code: "internal", detail: e.to_string() })?
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![open_drawing])
        .run(tauri::generate_context!())
        .expect("uygulama başlatılamadı");
}

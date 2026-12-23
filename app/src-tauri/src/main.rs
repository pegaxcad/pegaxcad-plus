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

impl From<pegax_dxf::Error> for CommandError {
    fn from(e: pegax_dxf::Error) -> Self {
        use pegax_dxf::Error::*;
        match e {
            Io(e) => CommandError { code: "io", detail: e.to_string() },
            BinaryDxf => CommandError { code: "binary_dxf", detail: String::new() },
            NotDxf => CommandError { code: "not_dxf", detail: String::new() },
        }
    }
}

/// Çizimi okur; ekran verisini ikili tampon olarak döndürür (`pegax_model::wire`).
#[tauri::command]
async fn open_drawing(path: PathBuf) -> Result<Response, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        let doc = pegax_dxf::read_file(&path)?;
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

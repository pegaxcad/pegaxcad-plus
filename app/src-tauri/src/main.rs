// Sürüm derlemesinde Windows'ta ek konsol penceresi açılmasın.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use pegax_project::{Opened, Origin, Project, Restored, State};
use pegax_terrain::{Choice, Pick, Report, Settings, Spot, Terrain, Tool};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::ipc::Response;

/// Açık çizim: kaydederken dosya yeniden okunmaz; arazi hesapları belgeyle birlikte değişir.
struct Work {
    doc: pegax_model::Document,
    terrain: Terrain,
    origin: Origin,
}

#[derive(Default)]
struct Open(Arc<Mutex<Option<Arc<Work>>>>);

impl Open {
    fn get(&self) -> Result<Arc<Work>, CommandError> {
        let work = self.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
        work.ok_or(CommandError { code: "internal", detail: "açık çizim yok".into() })
    }
}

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
            LandXml(pegax_landxml::Error::NotLandXml) => ("not_landxml", String::new()),
            LandXml(pegax_landxml::Error::Truncated) => ("landxml_truncated", String::new()),
            LandXml(pegax_landxml::Error::Corrupt(at, why)) => ("landxml_corrupt", format!("{at}: {why}")),
        };
        CommandError { code, detail }
    }
}

impl From<pegax_project::Error> for CommandError {
    fn from(e: pegax_project::Error) -> Self {
        let (code, detail) = match e {
            pegax_project::Error::Io(e) => ("io", e.to_string()),
            pegax_project::Error::Corrupt(e) => ("project_corrupt", e),
            pegax_project::Error::Newer(v) => ("project_newer", v.to_string()),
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
        let (doc, stamp) = Origin::read(&path)?;
        let mut drawing = pegax_model::tessellate(&doc, Default::default());
        let terrain = Terrain::new(&doc, &mut drawing);
        let response = Response::new(pegax_model::wire::encode(&drawing));
        *open.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(Work { origin: Origin::new(path, stamp, &drawing), terrain, doc }));
        Ok(response)
    })
    .await
}

/// Açık çizimi uzantısına göre DWG 2000 ya da Netcad NCZ olarak kaydeder.
#[tauri::command]
async fn save_drawing(path: PathBuf, state: tauri::State<'_, Open>) -> Result<Saved, CommandError> {
    let work = state.get()?;
    blocking(move || {
        let s = pegax_io::save(&path, &work.doc)?;
        Ok(Saved { written: s.written, dropped: s.dropped, outlined: s.outlined })
    })
    .await
}

/// Proje dosyasını okur, çizimini arar. Açık çizim değişmez: ardından `open_drawing`, sonra `project_restore`.
#[tauri::command]
async fn project_open(path: PathBuf) -> Result<Opened, CommandError> {
    blocking(move || Ok(pegax_project::open(&path)?)).await
}

/// Projedeki çalışmayı açık çizimin katmanlarına bağlar.
#[tauri::command]
async fn project_restore(project: Project, state: tauri::State<'_, Open>) -> Result<Restored, CommandError> {
    Ok(project.restore(&state.get()?.origin))
}

/// Çalışmayı proje dosyasına yazar; yazılan yolu verir.
#[tauri::command]
async fn project_save(path: PathBuf, work: State, state: tauri::State<'_, Open>) -> Result<PathBuf, CommandError> {
    let open = state.get()?;
    blocking(move || pegax_project::save(&path, &open.origin, work).map_err(|e| pegax_io::SaveError::Io(e).into())).await
}

/// Çizimdeki yüzey kaynakları.
#[tauri::command]
fn terrain_choices(state: tauri::State<'_, Open>) -> Result<Vec<Choice>, CommandError> {
    Ok(state.get()?.terrain.choices().to_vec())
}

/// Arazi ayarlarını uygular; yalnız etkilenen sonuçlar yeniden hesaplanır.
#[tauri::command]
async fn terrain_update(settings: Settings, state: tauri::State<'_, Open>) -> Result<Report, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(work.terrain.update(&settings))).await
}

/// Eşyükseltiler ve üçgenler: çizimle aynı ikili biçim.
#[tauri::command]
async fn terrain_overlay(state: tauri::State<'_, Open>) -> Result<Response, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(Response::new(pegax_model::wire::encode(&work.terrain.overlay())))).await
}

/// İmlecin altındaki yüzey kotu, eğimi, bakısı.
#[tauri::command]
fn terrain_at(x: f64, y: f64, state: tauri::State<'_, Open>) -> Result<Option<Spot>, CommandError> {
    Ok(state.get()?.terrain.at(x, y))
}

/// Düzeltme aracının `max` metre içinde bulduğu köşe, kenar ya da üçgen.
#[tauri::command]
async fn terrain_pick(tool: Tool, x: f64, y: f64, max: f64, state: tauri::State<'_, Open>) -> Result<Option<Pick>, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(work.terrain.pick(tool, x, y, max))).await
}

/// Boy ve en kesit (`pegax_terrain::section::encode`).
#[tauri::command]
async fn terrain_sections(state: tauri::State<'_, Open>) -> Result<Response, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(Response::new(work.terrain.sections()))).await
}

/// Yolun planı, boy kesiti, kübajı ve seçili en kesiti (`pegax_terrain::road::encode`).
#[tauri::command]
async fn terrain_road(state: tauri::State<'_, Open>) -> Result<Response, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(Response::new(work.terrain.road()))).await
}

/// Yolu (`road`) ya da zemini ve eşyükseltileri yeni bir dosyaya yazar ([`pegax_project::export`]).
#[tauri::command]
async fn terrain_save(path: PathBuf, road: bool, state: tauri::State<'_, Open>) -> Result<Saved, CommandError> {
    let work = state.get()?;
    blocking(move || {
        let s = pegax_project::export(&work.terrain, &path, road)?;
        Ok(Saved { written: s.written, dropped: s.dropped, outlined: s.outlined })
    })
    .await
}

/// Çizim okunurken çıkan notlar: (kod, metindeki yerler).
#[tauri::command]
fn drawing_notes(state: tauri::State<'_, Open>) -> Result<Vec<(&'static str, Vec<String>)>, CommandError> {
    Ok(state.get()?.doc.notes.iter().map(|n| (n.code, n.args.clone())).collect())
}

/// LandXML dosyasındaki güzergâhlar, yol ayarı olarak.
#[tauri::command]
async fn landxml_routes(path: PathBuf) -> Result<Vec<pegax_landxml::Route>, CommandError> {
    blocking(move || Ok(pegax_io::routes(&path)?)).await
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
        .invoke_handler(tauri::generate_handler![
            open_drawing,
            save_drawing,
            drawing_notes,
            landxml_routes,
            project_open,
            project_restore,
            project_save,
            crs_list,
            locate,
            terrain_choices,
            terrain_update,
            terrain_overlay,
            terrain_at,
            terrain_pick,
            terrain_sections,
            terrain_road,
            terrain_save
        ])
        .run(tauri::generate_context!())
        .expect("uygulama başlatılamadı");
}

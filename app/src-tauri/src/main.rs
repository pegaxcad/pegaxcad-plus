// Sürüm derlemesinde Windows'ta ek konsol penceresi açılmasın.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

use pegax_edit::Request;
use pegax_project::faults::FaultLog;
use pegax_project::recovery::{Backup, Found, Recovered, Recovery};
use pegax_project::tabs::Tabs;
use pegax_project::{Opened, Project, Restored, State, Task, TaskError, Work};
use pegax_terrain::{Choice, Pick, Report, Settings, Spot, Tool};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::ipc::Response;
use tauri::Manager;

/// Pencerede açık çizimler; istekler geçerli sekmeye gider.
struct Open(Arc<Mutex<Tabs>>);

impl Open {
    fn tabs(&self) -> std::sync::MutexGuard<'_, Tabs> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn get(&self) -> Result<Arc<Work>, CommandError> {
        self.tabs().current().ok_or_else(no_drawing)
    }
}
fn no_drawing() -> CommandError {
    CommandError { code: "internal", detail: "açık çizim yok".into() }
}

/// Programın açılması istenen dosya: çift tıklama, "birlikte aç" ya da komut satırı.
struct Startup(Mutex<Option<PathBuf>>);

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
            Exchange(e) => ("exchange", e.to_string()),
        };
        CommandError { code, detail }
    }
}

impl From<pegax_project::Error> for CommandError {
    fn from(e: pegax_project::Error) -> Self {
        let (code, detail) = match e {
            pegax_project::Error::Drawing(e) => return e.into(),
            pegax_project::Error::Io(e) => ("io", e.to_string()),
            pegax_project::Error::Corrupt(e) => ("project_corrupt", e),
            pegax_project::Error::Newer(v) => ("project_newer", v.to_string()),
        };
        CommandError { code, detail }
    }
}

impl From<pegax_project::SaveError> for CommandError {
    fn from(e: pegax_project::SaveError) -> Self {
        match e {
            pegax_project::SaveError::InPlace => CommandError { code: "in_place", detail: String::new() },
            pegax_project::SaveError::Io(e) => e.into(),
        }
    }
}

impl From<TaskError> for CommandError {
    fn from(TaskError { code, detail }: TaskError) -> Self {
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
    tauri::async_runtime::spawn_blocking(f).await.map_err(|_| broken())?
}
/// Panik: ayrıntısı hata günlüğündedir.
fn broken() -> CommandError {
    CommandError { code: "internal", detail: String::new() }
}
/// Arayüzün iş parçacığında çalışan kısa komut: paniği pencereyi kapatmasın.
fn guarded<T>(f: impl FnOnce() -> Result<T, CommandError>) -> Result<T, CommandError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err(broken()))
}

/// Yakalanmamış arayüz hatası.
#[tauri::command]
async fn fault_write(kind: String, message: String, trace: String, log: tauri::State<'_, Arc<FaultLog>>) -> Result<(), CommandError> {
    let log = log.inner().clone();
    blocking(move || log.write(&kind, &message, &trace).map_err(write_error)).await
}
/// Çalışan komutun kimliği.
#[tauri::command]
fn fault_command(id: String, log: tauri::State<'_, Arc<FaultLog>>) {
    log.command(&id);
}
/// Ekran kartı ve tarayıcı bileşeni.
#[tauri::command]
fn fault_screen(text: String, log: tauri::State<'_, Arc<FaultLog>>) {
    log.screen(&text);
}
/// Hata dosyasını sistemin metin görüntüleyicisinde açar.
#[tauri::command]
fn fault_show(log: tauri::State<'_, Arc<FaultLog>>) -> Result<(), CommandError> {
    show_output(log.ensure().map_err(write_error)?)
}
/// Rust paniği de günlüğe yazılır.
fn watch_panics(log: Arc<FaultLog>) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let p = info.payload();
        let text = p.downcast_ref::<String>().map(String::as_str).or_else(|| p.downcast_ref::<&str>().copied()).unwrap_or("?");
        let at = info.location().map(ToString::to_string).unwrap_or_default();
        // yazılamayan günlük, hatanın üstüne ikinci bir hata çıkarmasın
        let _ = log.write("panik", &format!("{at}\n{text}"), &std::backtrace::Backtrace::force_capture().to_string());
        before(info);
    }));
}

/// Programla birlikte açılacak dosya; yalnız ilk soruşta verilir (arayüz yeniden yüklenirse dosya yeniden açılmaz).
#[tauri::command]
fn startup_file(state: tauri::State<'_, Startup>) -> Option<PathBuf> {
    state.0.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Bu pencereye bırakılan parça dosyaları (`pegax_project::Inbox`).
struct Parts(Option<pegax_project::Inbox>);
/// Pencere, parça gelince öne çıkar.
#[tauri::command]
fn parts_waiting(state: tauri::State<'_, Parts>, window: tauri::Window) -> Vec<PathBuf> {
    let list = state.0.as_ref().map(pegax_project::Inbox::take).unwrap_or_default();
    if !list.is_empty() {
        // öne getirilemezse parça yine açılır
        let _ = window.unminimize().and_then(|()| window.set_focus());
    }
    list
}

/// Çizimi okuyup sekmeye koyar (`path` yoksa boş çizim); ekran verisini ikili tampon olarak döndürür (`pegax_model::wire`).
/// Okunamazsa geçerli sekme değişmez.
#[tauri::command]
async fn open_drawing(path: Option<PathBuf>, tab: u32, state: tauri::State<'_, Open>) -> Result<Response, CommandError> {
    let open = state.0.clone();
    blocking(move || {
        let (work, bytes) = match path {
            Some(p) => Work::open(p)?,
            None => Work::blank(),
        };
        open.lock().unwrap_or_else(|e| e.into_inner()).put(tab, work);
        Ok(Response::new(bytes))
    })
    .await
}

/// Büyük çizim açılırken gösterilecek seyrek görüntü; yoksa boş tampon. Açık çizimlere dokunmaz.
#[tauri::command]
async fn drawing_glimpse(path: PathBuf) -> Result<Response, CommandError> {
    blocking(move || Ok(Response::new(pegax_project::glimpse(&path)))).await
}

/// Sekmeye geçer.
#[tauri::command]
fn tab_select(tab: u32, state: tauri::State<'_, Open>) -> Result<(), CommandError> {
    guarded(|| state.tabs().select(tab).then_some(()).ok_or_else(no_drawing))
}

#[tauri::command]
fn tab_close(tab: u32, state: tauri::State<'_, Open>) {
    state.tabs().close(tab);
}

/// Arayüz yüklendi: önceki yüklemeden kalan sekme yoktur.
#[tauri::command]
fn tabs_reset(state: tauri::State<'_, Open>) {
    state.tabs().reset();
}

/// Düzenleme isteği (`pegax_edit::Request`).
#[tauri::command]
async fn edit(request: Request, state: tauri::State<'_, Open>) -> Result<serde_json::Value, CommandError> {
    let work = state.get()?;
    let fault = |f| CommandError {
        code: "edit",
        detail: serde_json::to_value(f).ok().and_then(|v| Some(v.as_str()?.to_owned())).unwrap_or_default(),
    };
    blocking(move || work.edit(request).map_err(fault)).await
}

/// Düzenleme sonrası ekran verisi: eklenenler ya da (`redraw`) bütün çizim.
#[tauri::command]
async fn edit_view(redraw: bool, state: tauri::State<'_, Open>) -> Result<Response, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(Response::new(work.view(redraw)))).await
}

/// Çok yakın bakışta kutunun kesin çizimi (`Work::detail`).
#[tauri::command]
async fn detail(area: [f64; 4], state: tauri::State<'_, Open>) -> Result<Response, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(Response::new(work.detail(area)))).await
}

/// Vurgulanacak nesnelerin çizimi (`Work::glow`).
#[tauri::command]
async fn glow(ids: Vec<u32>, state: tauri::State<'_, Open>) -> Result<Response, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(Response::new(work.glow(&ids)))).await
}

/// Referans çizimler (`Work::references`).
#[tauri::command]
async fn references(state: tauri::State<'_, Open>) -> Result<Response, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(Response::new(work.references()))).await
}

/// Son karşılaştırmanın çizimi (`Work::comparison`).
#[tauri::command]
async fn comparison(state: tauri::State<'_, Open>) -> Result<Response, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(Response::new(work.comparison()))).await
}

/// Modüllerin işleri (`pegax_project::Task`): pafta, ölçü, kadastro, altyapı.
#[tauri::command]
async fn task(task: Task, state: tauri::State<'_, Open>) -> Result<serde_json::Value, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(work.run(task)?)).await
}

/// Yazılan çıktıyı sistemin görüntüleyicisinde açar (yazdırma oradan). Yalnız belge ve metin: komut olabilecek dosya açılmaz.
#[tauri::command]
fn show_output(path: PathBuf) -> Result<(), CommandError> {
    let error = |detail: String| CommandError { code: "show", detail };
    let known = path.extension().is_some_and(|e| ["pdf", "txt", "csv"].iter().any(|k| e.eq_ignore_ascii_case(k)));
    if !known || !path.is_absolute() || !path.is_file() {
        return Err(error(path.to_string_lossy().into_owned()));
    }
    let mut command = if cfg!(windows) {
        let mut c = std::process::Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else {
        std::process::Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" })
    };
    command.arg(&path).spawn().map(drop).map_err(|e| error(e.to_string()))
}

/// Açık çizimi uzantısına göre DWG 2000 ya da Netcad NCZ olarak kaydeder.
#[tauri::command]
async fn save_drawing(path: PathBuf, state: tauri::State<'_, Open>) -> Result<Saved, CommandError> {
    let work = state.get()?;
    blocking(move || {
        let s = work.save(&path)?;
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
    let work = state.get()?;
    blocking(move || Ok(work.restore(&project))).await
}

/// Çalışmayı proje dosyasına yazar; yazılan yolu verir.
#[tauri::command]
async fn project_save(path: PathBuf, work: State, state: tauri::State<'_, Open>) -> Result<PathBuf, CommandError> {
    let open = state.get()?;
    blocking(move || {
        open.save_project(&path, work).map_err(|e| match e {
            pegax_project::Error::Io(e) => write_error(e),
            e => e.into(),
        })
    })
    .await
}

/// Sekmenin kurtarma yuvasında çalışır; istekler sırayla, arayüzü durdurmadan.
async fn in_slot<T: Send + 'static>(
    state: tauri::State<'_, Open>,
    tab: u32,
    f: impl FnOnce(&mut Recovery) -> Result<T, CommandError> + Send + 'static,
) -> Result<T, CommandError> {
    let slot = state.tabs().recovery(tab);
    blocking(move || f(&mut slot.lock().unwrap_or_else(|e| e.into_inner()))).await
}
fn write_error(e: std::io::Error) -> CommandError {
    pegax_io::SaveError::Io(e).into()
}

/// Kaydedilmemiş çalışmanın kurtarma kopyasını yazar. `file`: açık proje dosyası.
#[tauri::command]
async fn recovery_write(file: Option<PathBuf>, work: State, tab: u32, state: tauri::State<'_, Open>) -> Result<(), CommandError> {
    let open = state.tabs().get(tab).ok_or_else(no_drawing)?;
    in_slot(state, tab, move |r| r.write(&open.origin(), file, work).map_err(write_error)).await
}

/// Çalışma kaydedildi ya da bırakıldı.
#[tauri::command]
async fn recovery_clear(tab: u32, state: tauri::State<'_, Open>) -> Result<(), CommandError> {
    in_slot(state, tab, |r| r.clear().map_err(write_error)).await
}

/// Önceki çalışmalardan kalan, sahipsiz kopyalar.
#[tauri::command]
async fn recovery_list(tab: u32, state: tauri::State<'_, Open>) -> Result<Vec<Found>, CommandError> {
    in_slot(state, tab, |r| Ok(r.list())).await
}

/// Kopyayı okur ve üstlenir; ardından `open_drawing`, `project_restore`. Tamamlanamazsa `recovery_release`.
#[tauri::command]
async fn recovery_open(id: String, tab: u32, state: tauri::State<'_, Open>) -> Result<Recovered, CommandError> {
    in_slot(state, tab, move |r| Ok(r.open(&id)?)).await
}

#[tauri::command]
async fn recovery_release(tab: u32, state: tauri::State<'_, Open>) -> Result<(), CommandError> {
    in_slot(state, tab, |r| {
        r.release();
        Ok(())
    })
    .await
}

/// Kullanıcının istemediği kopyayı siler.
#[tauri::command]
async fn recovery_discard(id: String, tab: u32, state: tauri::State<'_, Open>) -> Result<(), CommandError> {
    in_slot(state, tab, move |r| r.discard(&id).map_err(write_error)).await
}

/// Zamanlanmış yedek; son `keep` tanesi kalır.
#[tauri::command]
async fn backup_write(
    file: Option<PathBuf>,
    work: State,
    keep: usize,
    tab: u32,
    state: tauri::State<'_, Open>,
) -> Result<Backup, CommandError> {
    let open = state.tabs().get(tab).ok_or_else(no_drawing)?;
    in_slot(state, tab, move |r| r.backup(&open.origin(), file, work, keep).map_err(write_error)).await
}

#[tauri::command]
async fn backup_list(tab: u32, state: tauri::State<'_, Open>) -> Result<Vec<Backup>, CommandError> {
    in_slot(state, tab, |r| Ok(r.backup_list())).await
}

/// Yedeği okur; yedek yerinde kalır. Ardından `open_drawing`, `project_restore`.
#[tauri::command]
async fn backup_open(id: String, tab: u32, state: tauri::State<'_, Open>) -> Result<Recovered, CommandError> {
    in_slot(state, tab, move |r| Ok(r.backup_open(&id)?)).await
}

/// İşlem günlüğünde görünecek ad: işletim sistemindeki kullanıcı.
#[tauri::command]
fn user_name() -> String {
    ["USERNAME", "USER"].iter().find_map(|k| std::env::var(k).ok()).unwrap_or_default()
}

/// Örnek çizimi kullanıcının klasörüne çıkarır (programın klasörüne yazılamaz) ve yerini verir.
#[tauri::command]
async fn sample_open(name: String, app: tauri::AppHandle) -> Result<PathBuf, CommandError> {
    let fault = |e: &dyn std::fmt::Display| CommandError { code: "io", detail: e.to_string() };
    if !name.bytes().all(|b| b.is_ascii_lowercase()) {
        return Err(fault(&name));
    }
    let file = format!("{name}.dxf");
    let from = app.path().resource_dir().map_err(|e| fault(&e))?.join("ornekler").join(&file);
    let folder = app.path().app_local_data_dir().map_err(|e| fault(&e))?.join("ornekler");
    blocking(move || {
        let to = folder.join(file);
        std::fs::create_dir_all(&folder).and_then(|()| std::fs::copy(from, &to)).map_err(|e| fault(&e))?;
        Ok(to)
    })
    .await
}

/// Çizimdeki yüzey kaynakları.
#[tauri::command]
async fn terrain_choices(state: tauri::State<'_, Open>) -> Result<Vec<Choice>, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(work.current_terrain().choices())).await
}

/// Arazi ayarlarını uygular; yalnız etkilenen sonuçlar yeniden hesaplanır.
#[tauri::command]
async fn terrain_update(settings: Settings, state: tauri::State<'_, Open>) -> Result<Option<Report>, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(work.update_terrain_latest(&settings))).await
}

/// Süren arazi hesabını bıraktırır: ayar değişti, yenisi gelecek.
#[tauri::command]
fn terrain_interrupt(state: tauri::State<'_, Open>) -> Result<(), CommandError> {
    guarded(|| {
        state.get()?.terrain().interrupt();
        Ok(())
    })
}

/// Eşyükseltiler ve üçgenler: çizimle aynı ikili biçim.
#[tauri::command]
async fn terrain_overlay(state: tauri::State<'_, Open>) -> Result<Response, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(Response::new(pegax_model::wire::encode(&work.terrain().overlay())))).await
}

/// İmlecin altındaki yüzey kotu, eğimi, bakısı.
#[tauri::command]
fn terrain_at(x: f64, y: f64, state: tauri::State<'_, Open>) -> Result<Option<Spot>, CommandError> {
    guarded(|| Ok(state.get()?.terrain().at(x, y)))
}

/// Zeminin verilen yerlerdeki kotu.
#[tauri::command]
async fn terrain_heights(points: Vec<[f64; 2]>, state: tauri::State<'_, Open>) -> Result<Vec<Option<f64>>, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(work.terrain().heights(&points))).await
}

/// Düzeltme aracının `max` metre içinde bulduğu köşe, kenar ya da üçgen.
#[tauri::command]
async fn terrain_pick(tool: Tool, x: f64, y: f64, max: f64, state: tauri::State<'_, Open>) -> Result<Option<Pick>, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(work.terrain().pick(tool, x, y, max))).await
}

/// Boy ve en kesit (`pegax_terrain::section::encode`).
#[tauri::command]
async fn terrain_sections(state: tauri::State<'_, Open>) -> Result<Response, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(Response::new(work.terrain().sections()))).await
}

/// Yolun planı, boy kesiti, kübajı ve seçili en kesiti (`pegax_terrain::road::encode`).
#[tauri::command]
async fn terrain_road(state: tauri::State<'_, Open>) -> Result<Response, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(Response::new(work.terrain().road()))).await
}

/// Yolun bir istasyonundaki en kesit (`pegax_terrain::road::encode_cross`): imleç planda gezerken.
#[tauri::command]
async fn terrain_cross(s: f64, state: tauri::State<'_, Open>) -> Result<Response, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(Response::new(work.terrain().cross_at(s)))).await
}

/// Üç boyutlu görünüm ([`pegax_project::Work::scene`]).
#[tauri::command]
async fn scene(query: pegax_project::SceneQuery, state: tauri::State<'_, Open>) -> Result<Response, CommandError> {
    let work = state.get()?;
    blocking(move || Ok(Response::new(work.scene(&query)))).await
}

/// Yolu (`road`) ya da zemini ve eşyükseltileri yeni bir dosyaya yazar ([`pegax_project::export`]).
#[tauri::command]
async fn terrain_save(path: PathBuf, road: bool, state: tauri::State<'_, Open>) -> Result<Saved, CommandError> {
    let work = state.get()?;
    blocking(move || {
        let s = pegax_project::export(work.terrain(), &path, road)?;
        Ok(Saved { written: s.written, dropped: s.dropped, outlined: s.outlined })
    })
    .await
}

/// Çizim okunurken çıkan notlar: (kod, metindeki yerler).
#[tauri::command]
fn drawing_notes(state: tauri::State<'_, Open>) -> Result<Vec<(&'static str, Vec<String>)>, CommandError> {
    guarded(|| Ok(state.get()?.editor().doc().notes.iter().map(|n| (n.code, n.args.clone())).collect()))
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

/// Enlem, boylam → doğu, kuzey (ya da tersi), topluca: arka plan haritasının köşeleri.
#[tauri::command]
async fn crs_points(epsg: i32, inverse: bool, points: Vec<f64>) -> Result<Vec<f64>, CommandError> {
    blocking(move || Ok(pegax_crs::points(epsg, inverse, &points))).await
}

/// Grid kuzeyinin coğrafi kuzeyden farkı, radyan.
#[tauri::command]
async fn crs_convergence(epsg: i32, east: f64, north: f64) -> Result<Option<f64>, CommandError> {
    blocking(move || Ok(pegax_crs::by_epsg(epsg).map(|c| c.convergence(east, north)).filter(|a| a.is_finite()))).await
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

/// Yalnız test derlemesinde: kapı ve ekran ölçeği `PEGAX_DENEME` değişkenindedir.
#[cfg(feature = "deneme")]
fn for_test<'a>(
    b: tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>,
) -> tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle> {
    // ilk üçü wry'nin kendi bayraklarıdır
    let more = std::env::var("PEGAX_DENEME").unwrap_or_default();
    b.additional_browser_args(&format!("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection {more}"))
}
/// Panik denemesi: günlük ve sürdürme, kurulan programda sınanır.
#[cfg(feature = "deneme")]
#[tauri::command]
async fn fault_try(here: bool) -> Result<(), CommandError> {
    if here {
        return guarded(|| panic!("deneme `gizli ad`"));
    }
    blocking(|| panic!("deneme `gizli ad`")).await
}
/// Dağıtılan programda ortam değişkeniyle tarayıcı bileşenine bayrak (hata ayıklama kapısı) verilemez.
#[cfg(not(feature = "deneme"))]
fn shut_doors() {
    for name in ["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", "WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER", "WEBVIEW2_WAIT_FOR_SCRIPT_DEBUGGER"] {
        std::env::remove_var(name);
    }
}

fn main() {
    #[cfg(not(feature = "deneme"))]
    shut_doors(); // başka iş parçacığı başlamadan
    let file = std::env::args_os().nth(1).filter(|a| !a.is_empty()).map(PathBuf::from);
    let file = file.map(|f| std::path::absolute(&f).unwrap_or(f));
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Startup(Mutex::new(file)))
        .setup(|app| {
            let data = app.path().app_local_data_dir()?;
            let system = format!("PegaXCad+ {} · {} {}", app.package_info().version, std::env::consts::OS, std::env::consts::ARCH);
            let log = Arc::new(FaultLog::new(data.join("hata"), &system));
            watch_panics(log.clone());
            app.manage(log);
            // çift tıklanan parça (yol, yüzey, kazı) açık pencereye gider; pencere yoksa burada açılır
            let first = app.state::<Startup>().0.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let inbox = data.join("gelen");
            if first.is_some_and(|p| pegax_project::part::is_part(&p) && pegax_project::Inbox::send(&inbox, &p)) {
                std::process::exit(0);
            }
            app.manage(Parts(pegax_project::Inbox::open(inbox).ok()));
            let folder = data.join("kurtarma");
            app.manage(Open(Arc::new(Mutex::new(Tabs::new(folder)))));
            // panellerin ayrı penceresi boş sayfadır, içini ana pencere doldurur; başka adres açılmaz
            let window = tauri::WebviewWindowBuilder::from_config(app.handle(), &app.config().app.windows[0])?;
            #[cfg(feature = "deneme")]
            let window = for_test(window);
            window
                .on_new_window(|url, _| match url.as_str() {
                    "about:blank" | "" => tauri::webview::NewWindowResponse::Allow,
                    _ => tauri::webview::NewWindowResponse::Deny,
                })
                .build()?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let (tauri::WindowEvent::Focused(true), Some(Parts(Some(inbox)))) = (event, window.try_state::<Parts>().as_deref()) {
                // yazılamazsa parça öteki pencerede açılır
                let _ = inbox.focus();
            }
        })
        .invoke_handler(tauri::generate_handler![
            #[cfg(feature = "deneme")]
            fault_try,
            fault_write,
            fault_command,
            fault_screen,
            fault_show,
            startup_file,
            parts_waiting,
            open_drawing,
            drawing_glimpse,
            tab_select,
            tab_close,
            tabs_reset,
            save_drawing,
            edit,
            edit_view,
            detail,
            glow,
            references,
            crs_points,
            crs_convergence,
            task,
            show_output,
            drawing_notes,
            landxml_routes,
            project_open,
            project_restore,
            project_save,
            recovery_write,
            recovery_clear,
            recovery_list,
            recovery_open,
            recovery_release,
            recovery_discard,
            backup_write,
            backup_list,
            backup_open,
            user_name,
            sample_open,
            comparison,
            crs_list,
            locate,
            terrain_choices,
            terrain_update,
            terrain_interrupt,
            terrain_overlay,
            terrain_at,
            terrain_heights,
            terrain_pick,
            terrain_sections,
            terrain_road,
            terrain_cross,
            scene,
            terrain_save
        ])
        .run(tauri::generate_context!())
        .expect("uygulama başlatılamadı");
}

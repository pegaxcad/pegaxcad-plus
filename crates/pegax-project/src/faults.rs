//! Hata günlüğü: yakalanmamış arayüz hataları ve Rust panikleri uygulamanın veri klasöründeki tek dosyaya yazılır.
//!
//! Satırlarda çizimin içeriği, müşteri adı ve tam dosya yolu bulunmaz ([`clean`]); dosya büyüyünce döner ve yalnız bir eskisi durur.
//! Hiçbir şey başka yere gönderilmez.

use std::collections::VecDeque;
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

/// Günlükte tutulan son komut.
pub const COMMANDS: usize = 50;
/// Dosya bu boyu aşınca eskisinin yerine geçer.
const FULL: u64 = 512 * 1024;
/// Bir kaydın en uzun izi.
const TRACE: usize = 12_000;
/// Aynı oturumda yazılan en çok kayıt: dönüp duran bir hata diski doldurmasın.
const SESSION: usize = 200;

#[derive(Default)]
struct State {
    /// program sürümü ve işletim sistemi
    system: String,
    /// ekran kartı ve tarayıcı bileşeni; arayüz bildirir
    screen: String,
    recent: VecDeque<String>,
    written: usize,
}

pub struct FaultLog {
    folder: PathBuf,
    state: Mutex<State>,
}

impl FaultLog {
    pub fn new(folder: PathBuf, system: &str) -> FaultLog {
        FaultLog { folder, state: Mutex::new(State { system: system.into(), ..Default::default() }) }
    }
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn path(&self) -> PathBuf {
        self.folder.join("hata.txt")
    }
    /// Ekran kartı ve tarayıcı bileşeni.
    pub fn screen(&self, text: &str) {
        self.state().screen = clean(text).chars().take(300).collect();
    }
    /// Çalışan komutun kimliği. Kimlikte kullanıcının verdiği ad varsa (`query:…`) yazılmaz.
    pub fn command(&self, id: &str) {
        let id = id.split(':').next().unwrap_or_default();
        let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(40).collect();
        let mut s = self.state();
        if s.recent.len() == COMMANDS {
            s.recent.pop_front();
        }
        s.recent.push_back(id);
    }
    /// Hatayı yazar. `kind`: nereden geldiği (`arayüz`, `panik`, `söz`).
    pub fn write(&self, kind: &str, message: &str, trace: &str) -> io::Result<()> {
        let mut s = self.state();
        if s.written == SESSION {
            return Ok(());
        }
        s.written += 1;
        let trace: String = clean(trace).chars().take(TRACE).collect();
        let commands = s.recent.iter().map(String::as_str).collect::<Vec<_>>().join(" ");
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let text = format!(
            "==== {} {}\n{}\n{}\nkomutlar: {commands}\n{}\n{trace}\n\n",
            date(now),
            clean(kind),
            s.system,
            s.screen,
            clean(message)
        );
        std::fs::create_dir_all(&self.folder)?;
        let path = self.path();
        if std::fs::metadata(&path).is_ok_and(|m| m.len() > FULL) {
            std::fs::rename(&path, self.folder.join("hata.eski.txt"))?;
        }
        std::fs::File::options().create(true).append(true).open(path)?.write_all(text.as_bytes())
    }
    /// Gösterilecek dosya; hiç hata olmadıysa bunu yazan boş bir günlük açılır.
    pub fn ensure(&self) -> io::Result<PathBuf> {
        let path = self.path();
        if !path.exists() {
            std::fs::create_dir_all(&self.folder)?;
            let s = self.state();
            std::fs::write(&path, format!("{}\n{}\n\n", s.system, s.screen))?;
        }
        Ok(path)
    }
}

/// UTC tarih ve saat (`2026-01-31 08:05:09Z`).
pub fn date(secs: u64) -> String {
    let (days, s) = ((secs / 86_400) as i64, secs % 86_400);
    // gün sayısından tarih (Hinnant)
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

/// Yolları ve tırnak içindeki içeriği siler: orada dosya, katman ya da müşteri adı olabilir. Kaynak dosyanın adı ve kod adları kalır.
pub fn clean(text: &str) -> String {
    text.lines().map(line).collect::<Vec<_>>().join("\n")
}
fn line(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        if matches!(c, '"' | '`' | '“' | '«' | '\'') {
            let close = match c {
                '“' => '”',
                '«' => '»',
                c => c,
            };
            // kesme imi sözcüğün içindeyse tırnak değildir
            let apostrophe = c == '\'' && out.chars().last().is_some_and(char::is_alphanumeric);
            if let (false, Some(end)) = (apostrophe, after.find(close)) {
                let inner = &after[..end];
                out.push(c);
                // tek tırnakta JavaScript alan adını yazar; öteki tırnaklarda içerik de olabilir
                out.push_str(if c == '\'' && code(inner) { inner } else { "…" });
                out.push(close);
                rest = &after[end + close.len_utf8()..];
                continue;
            }
        }
        if let Some(n) = path(rest, out.chars().last()) {
            let whole = &rest[..n];
            let name = whole.rsplit(['/', '\\']).next().unwrap_or_default();
            // yalnız programın kendi kaynak dosyası adıyla kalır
            let source =
                name.split(':').next().is_some_and(|f| [".rs", ".js", ".ts", ".tsx"].iter().any(|e| f.ends_with(e)) && f.is_ascii());
            out.push('…');
            if source {
                out.push('/');
                out.push_str(name);
            }
            rest = &rest[n..];
            continue;
        }
        out.push(c);
        rest = after;
    }
    out
}
/// Alan ya da işlev adı: küçük harfle başlar, boşluksuz ve kısadır.
fn code(s: &str) -> bool {
    s.len() <= 40
        && s.starts_with(|c: char| c.is_ascii_lowercase() || c == '_' || c == '$')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$' | b'.'))
}
/// Burada başlayan dosya yolunun boyu. Yolda boşluk olabilir: uzantısı olan son parçaya ya da satırın sonuna kadar yoldur.
fn path(s: &str, before: Option<char>) -> Option<usize> {
    if before.is_some_and(|c| c.is_alphanumeric() || matches!(c, '/' | '.' | '…' | ':' | '<' | '_' | '-')) {
        return None;
    }
    let b = s.as_bytes();
    let drive = b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/') && b.get(3) != Some(&b'/');
    let starts = drive
        || s.starts_with("\\\\")
        || s.starts_with("file:")
        || (b.first() == Some(&b'/') && b.get(1).is_some_and(|c| c.is_ascii_alphanumeric()) && s[1..].contains('/'));
    if !starts {
        return None;
    }
    let end = s.find([')', '(', '"', '\'', '`', ',', ';', '<', '>', '|']).unwrap_or(s.len());
    Some(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_private_is_written() {
        for (from, to) in [
            (r"okunamadı: C:\Müşteriler\Ak Yapı\proje 3.dwg", "okunamadı: …"),
            (r"\\sunucu\ortak\ada.pegax (os error 2)", "…(os error 2)"),
            ("/home/ali/ada 12.dxf, satır 4", "…, satır 4"),
            (r#"Unexpected token 'A', "AHMET YILMAZ"... is not valid JSON"#, r#"Unexpected token '…', "…"... is not valid JSON"#),
            ("Cannot read properties of undefined (reading 'layers')", "Cannot read properties of undefined (reading 'layers')"),
            (
                "byte index 3 is not a char boundary; it is inside 'ş' of `HACIŞLAR`",
                "byte index 3 is not a char boundary; it is inside '…' of `…`",
            ),
            ("crates/pegax-edit/src/ops.rs:12:3", "crates/pegax-edit/src/ops.rs:12:3"),
            (r"at C:\Users\ali veli\.cargo\registry\rayon\src\job.rs:12:3", "at …/job.rs:12:3"),
            ("at Xe (http://tauri.localhost/assets/index-Ab1.js:12:345)", "at Xe (http://tauri.localhost/assets/index-Ab1.js:12:345)"),
        ] {
            assert_eq!(clean(from), to);
        }
    }

    #[test]
    fn a_record_has_the_commands_and_turns_over() {
        let dir = std::env::temp_dir().join(format!("pegax-hata-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let log = FaultLog::new(dir.clone(), "PegaXCad+ 9.9.9 · Windows 11");
        log.screen("ANGLE (Intel, Intel(R) UHD Graphics)");
        (0..60).for_each(|i| log.command(&format!("komut{i}")));
        log.command("query:AHMET YILMAZ");
        log.write("panik", "bölme: `Ada 12`", "1: main").unwrap();
        let text = std::fs::read_to_string(log.path()).unwrap();
        assert!(text.contains("9.9.9") && text.contains("UHD Graphics") && text.contains("komut59 query\n") && text.contains("1: main"));
        assert!(!text.contains("komut10 ") && !text.contains("AHMET") && !text.contains("Ada 12"), "{text}");
        std::fs::write(log.path(), vec![b'x'; FULL as usize + 1]).unwrap();
        log.write("arayüz", "yeni", "").unwrap();
        assert!(std::fs::metadata(log.path()).unwrap().len() < 2000);
        assert_eq!(std::fs::metadata(dir.join("hata.eski.txt")).unwrap().len(), FULL + 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn dates() {
        assert_eq!(date(0), "1970-01-01 00:00:00Z");
        assert_eq!(date(1_709_210_096), "2024-02-29 12:34:56Z");
    }
}

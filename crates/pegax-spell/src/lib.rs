//! Yazım denetimi. Sözlükler Hunspell biçimindedir: Türkçe `dictionary-tr` (MIT), İngilizce `dictionary-en` (MIT ve BSD); metinleri
//! `third_party/SOZLUK-*.txt`. `data/*.bin`: zlib(aff boyu u32 + aff + dic).
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

use serde::{Deserialize, Serialize};
use spellbook::Dictionary;
use std::sync::OnceLock;

static TR: &[u8] = include_bytes!("../data/tr.bin");
static EN: &[u8] = include_bytes!("../data/en.bin");

/// Sözlüklerde olmayan, haritacılıkta ve çizimlerde geçen sözcükler.
const TERMS: &str = "ada parsel röper nirengi poligon nivelman nivo talveg şev palye şarampol banket bordür tretuvar menfez büz \
    rogar muayene baca bacası cl kot kotu kotlu eşyükselti aplikasyon ifraz tevhit kübaj kırmızıkot rakor aliyman klotoid some sömestr \
    dever istinat hafriyat topoğrafya topografya halihazır hâlihazır pafta paftası hdpe pvc koruge km no";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Tr,
    En,
}

fn load(b: &[u8]) -> Option<Dictionary> {
    let v = miniz_oxide::inflate::decompress_to_vec_zlib(b).ok()?;
    let (n, rest) = v.split_first_chunk::<4>()?;
    let (aff, dic) = rest.split_at_checked(u32::from_le_bytes(*n) as usize)?;
    Dictionary::new(std::str::from_utf8(aff).ok()?, std::str::from_utf8(dic).ok()?).ok()
}
/// İlk kullanımda açılır.
fn dictionary(l: Language) -> Option<&'static Dictionary> {
    static ALL: [OnceLock<Option<Dictionary>>; 2] = [const { OnceLock::new() }; 2];
    let (k, b) = if l == Language::Tr { (0, TR) } else { (1, EN) };
    ALL[k].get_or_init(|| load(b)).as_ref()
}

/// Türkçe küçük harf: I → ı, İ → i.
pub fn lower(s: &str) -> String {
    s.chars()
        .flat_map(|c| {
            if c == 'I' {
                'ı'.to_lowercase()
            } else if c == 'İ' {
                'i'.to_lowercase()
            } else {
                c.to_lowercase()
            }
        })
        .collect()
}
fn title(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| if f == 'i' { "İ".to_owned() } else { f.to_uppercase().collect::<String>() } + c.as_str())
}
fn known_in(l: Language, w: &str) -> bool {
    let Some(d) = dictionary(l) else { return true };
    if d.check(w) {
        return true;
    }
    // baştan sona büyük yazılmış sözcük; Türkçede İ ile I ayrıdır
    let low = if l == Language::Tr { lower(w) } else { w.to_lowercase() };
    low != w && d.check(&low) || d.check(&title(&low))
}

/// Sözcük, dillerden birinde doğru mu?
pub fn check(w: &str, languages: &[Language]) -> bool {
    let w = w.replace('’', "'");
    let low = lower(&w);
    TERMS.split_whitespace().any(|t| t == low) || languages.iter().any(|l| known_in(*l, &w))
}
/// Yazılışı en yakın sözcükler, yazıdaki büyük-küçük düzeniyle; en çok `n`.
pub fn suggest(w: &str, languages: &[Language], n: usize) -> Vec<String> {
    let (low, upper) = (lower(w), w.chars().count() > 1 && w.chars().all(|c| !c.is_lowercase()));
    let first = w.chars().next().is_some_and(char::is_uppercase);
    let mut out: Vec<String> = vec![];
    for l in languages {
        let mut v = vec![];
        if let Some(d) = dictionary(*l) {
            d.suggest(&low, &mut v);
        }
        for s in v {
            let s = match (upper, first) {
                (true, _) if *l == Language::Tr => s.replace('i', "İ").to_uppercase(),
                (true, _) => s.to_uppercase(),
                (_, true) => title(&s),
                _ => s,
            };
            if !out.contains(&s) {
                out.push(s);
            }
        }
    }
    out.truncate(n);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use Language::*;

    #[test]
    fn turkish_and_english() {
        for w in ["yol", "arazi", "çizimde", "ARAZİ", "Kazı", "IŞIK", "ağaçların", "Ankara", "parsel", "MENFEZ"] {
            assert!(check(w, &[Tr]), "{w}");
        }
        for w in ["arzai", "yoll", "çizmi̇de", "agaçlarn"] {
            assert!(!check(w, &[Tr]), "{w}");
        }
        assert!(check("boundary", &[En]) && !check("boundary", &[Tr]) && check("Boundaries", &[Tr, En]) && !check("bondary", &[En]));
    }

    #[test]
    fn suggestions_keep_the_case() {
        assert!(suggest("agaç", &[Tr], 5).contains(&"ağaç".to_owned()), "{:?}", suggest("agaç", &[Tr], 5));
        assert!(suggest("ARAZŞ", &[Tr], 8).iter().all(|s| s.chars().all(|c| !c.is_lowercase())));
        assert!(suggest("Bondary", &[En], 5).contains(&"Boundary".to_owned()));
    }

    #[test]
    fn opens_quickly() {
        let t = std::time::Instant::now();
        check("yol", &[Tr]);
        let open = t.elapsed();
        let t = std::time::Instant::now();
        for _ in 0..2000 {
            check("çizimdekilerin", &[Tr, En]);
        }
        println!("sözlük {open:?}, 2000 sözcük {:?}", t.elapsed());
    }
}

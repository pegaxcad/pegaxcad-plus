//! DWG okuma (R13–2018) ve yazma (R2000) — Aşama 1–4. Şartname: `kaynak/kotlin/Dwg*.kt`.
//!
//! Dosya yapısı kodu ACadSharp'tan (MIT, © 2021 Albert Domenech) uyarlanır; lisans metni
//! [`ACADSHARP_LICENSE`] ile her dağıtıma girer. GPL lisanslı kaynaklara (LibreDWG vb.) bakılmaz.

/// Dağıtılan her sürümde gösterilmesi gereken lisans metni.
pub const ACADSHARP_LICENSE: &str = include_str!("../../../third_party/ACadSharp-LICENSE.txt");

#[cfg(test)]
mod tests {
    #[test]
    fn license_text_is_embedded() {
        assert!(super::ACADSHARP_LICENSE.contains("MIT License"));
        assert!(super::ACADSHARP_LICENSE.contains("Albert Domenech"));
    }
}

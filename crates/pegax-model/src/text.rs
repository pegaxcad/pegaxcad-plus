//! Kotlin/Java metin davranışının karşılıkları (birebir eşleşme için).

/// Kotlin `Char.isWhitespace`: Unicode boşlukları + U+001C–U+001F; U+0085 (NEL) boşluk **değildir**.
pub fn is_space(c: char) -> bool {
    matches!(c, '\u{1c}'..='\u{1f}') || (c.is_whitespace() && c != '\u{85}')
}

/// Kotlin `String.trim()`.
pub fn trim(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// Java `Character.toLowerCase(Character.toUpperCase(c))`: tek harflik eşleme.
fn fold(c: char) -> char {
    let one = |c: char, mut m: Box<dyn Iterator<Item = char>>| match (m.next(), m.next()) {
        (Some(x), None) => x,
        _ => c,
    };
    match one(c, Box::new(c.to_uppercase())) {
        'İ' => 'i',
        u => one(u, Box::new(u.to_lowercase())),
    }
}

/// Kotlin `equals(ignoreCase = true)` için anahtar. Türkçe ı, i, I, İ aynı harf sayılır.
pub fn fold_case(s: &str) -> String {
    s.chars().map(fold).collect()
}
pub fn eq_ignore_case(a: &str, b: &str) -> bool {
    a.chars().map(fold).eq(b.chars().map(fold))
}

/// Tablo adı anahtarı: AutoCAD gibi yalnız ASCII harflerde büyük/küçük ayrımı yoktur ("ARIAL" ile "ARıAL" ayrı).
pub fn sym_key(s: &str) -> String {
    s.to_ascii_uppercase()
}

/// `\U+XXXX` kaçışlarını açar (AutoCAD ve PegaXCAD ASCII dışı harfleri böyle yazabilir). UTF-16 vekil çiftleri birleştirilir.
pub fn unescape_unicode(s: &str) -> std::borrow::Cow<'_, str> {
    if !s.contains("\\U+") {
        return s.into();
    }
    let hex = |s: &str| {
        let h = s.strip_prefix("\\U+")?.get(..4)?;
        h.bytes().all(|b| b.is_ascii_hexdigit()).then(|| u16::from_str_radix(h, 16).ok())?
    };
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(k) = rest.find("\\U+") {
        out.push_str(&rest[..k]);
        rest = &rest[k..];
        let mut units = Vec::new();
        while let Some(u) = hex(rest) {
            units.push(u);
            rest = &rest[7..];
        }
        if units.is_empty() {
            out.push_str("\\U+");
            rest = &rest[3..];
        } else {
            out.push_str(&String::from_utf16_lossy(&units));
        }
    }
    out.push_str(rest);
    out.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_like_kotlin() {
        assert_eq!(trim(" \u{a0}\u{1f}a b\t"), "a b");
        assert_eq!(trim("\u{85}x"), "\u{85}x");
    }

    #[test]
    fn case_rules() {
        assert!(eq_ignore_case("SINIR", "sınır") && eq_ignore_case("SİNİR", "sinir") && eq_ignore_case("SINIR", "SİNİR"));
        assert!(eq_ignore_case("Çığ", "çIĞ") && !eq_ignore_case("STRASSE", "straße"));
        assert_eq!(fold_case("ß"), "ß");
        assert_eq!(sym_key("Arıal çit"), "ARıAL çIT");
    }

    #[test]
    fn unicode_escapes() {
        assert_eq!(unescape_unicode("\\U+0130mar \\U+0131\\U+015F"), "İmar ış");
        assert_eq!(unescape_unicode("\\U+D83D\\U+DE00!"), "😀!");
        assert_eq!(unescape_unicode("a\\U+12\\U+zzzz"), "a\\U+12\\U+zzzz");
        assert_eq!(unescape_unicode("\\U+00f"), "\\U+00f");
    }
}

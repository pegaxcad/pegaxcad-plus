//! Yazıcının hakemi Netcad'in kendi dosyalarıdır: örnek okunup yeniden yazılır, kayıtlar Netcad'inkilerle karşılaştırılır.

use std::collections::HashMap;
use std::io::Cursor;

fn sample(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/../../testdata/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn int(b: &[u8], at: usize) -> usize {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize
}
fn rewrite(b: &[u8]) -> Vec<u8> {
    let mut out = Cursor::new(vec![]);
    pegax_ncz::write::write(&pegax_ncz::read(b).unwrap(), &mut out).unwrap();
    out.into_inner()
}
/// Bölüm ve nesne kayıtları: (önek, içerik).
fn records(b: &[u8]) -> Vec<(u8, &[u8])> {
    let (mut i, mut out) = (0, vec![]);
    while i < b.len() {
        let n = int(b, i + 1);
        out.push((b[i], &b[i + 5..i + 5 + n]));
        i += 5 + n;
    }
    out
}

fn layers(b: &[u8]) -> Vec<Vec<u8>> {
    let at = int(b, 13) + 5;
    let n = u16::from_le_bytes([b[at + 11], b[at + 12]]) as usize;
    (0..n).map(|k| b[at + 17 + 29 * k + 1..][..b[at + 17 + 29 * k] as usize].to_vec()).collect()
}
fn double(r: &[u8], at: usize) -> f64 {
    f64::from_le_bytes(r[at..at + 8].try_into().unwrap())
}

/// Okuyucunun (hakem gibi) belgeye almadığı alanlar ile sınır kutusu eşleşme anahtarından çıkar; kutu ayrıca ölçülür.
fn key(r: &[u8], exact_box: bool) -> Vec<u8> {
    let mut k = r.to_vec();
    k[23..27].fill(0); // kalınlık
    match r[1] {
        7 => k[3..19].fill(0), // Netcad alan etiketinin yerini yazar ya da boş bırakır
        // belge açıyı derece tutar: son bit oynayabilir
        4 => [99, 107].iter().for_each(|at| k[*at..at + 8].copy_from_slice(&((double(r, *at) * 1e12).round() as i64).to_le_bytes())),
        5 => {
            k[27..29].fill(0); // yazıda anlamsız çizgi tipi
            k[41..45].fill(0); // genişlik çarpanı, yazı biçimi ve yazı tipi
            k[89..92].fill(0);
        }
        _ => {}
    }
    if !exact_box {
        k[45..77].fill(0);
    }
    k
}

/// Netcad'in, seçilen her kaydı bizde de var mı? Dönüş: türe göre sayı ve kutu farkının nesne boyuna oranla en büyüğü.
fn compare(name: &str) -> HashMap<u8, (usize, f64)> {
    let theirs = sample(name);
    let ours = rewrite(&theirs);
    let index: HashMap<Vec<u8>, u8> = layers(&ours).into_iter().enumerate().map(|(k, l)| (l, k as u8)).collect();
    let of_theirs: Vec<u8> = layers(&theirs).iter().map(|l| index[l]).collect();
    let turn = 0.0..std::f64::consts::TAU;
    let is_exact = |r: &[u8]| !matches!(r[1], 4 | 5);
    let mut have: HashMap<Vec<u8>, Vec<Vec<u8>>> = HashMap::new();
    for (_, r) in records(&ours).iter().filter(|(p, _)| *p == 0x15) {
        have.entry(key(r, is_exact(r))).or_default().push(r.to_vec());
    }
    let mut out: HashMap<u8, (usize, f64)> = HashMap::new();
    for (_, r) in records(&theirs).iter().filter(|(p, _)| *p == 0x15) {
        let plain = match r[1] {
            1 | 3 | 12 | 14 => true,
            4 => turn.contains(&double(r, 99)) && turn.contains(&double(r, 107)),
            2 => r[27] == 0, // kesik çizgi hakemin okuyucusunda parçalara ayrılır
            // belge yazıyı kırpar; açılar [0, 2π) aralığına alınır
            5 => {
                r.len() > 93
                    && r[93] != b' '
                    && r[r.len() - 1] != b' '
                    && turn.contains(&(f32::from_le_bytes(r[85..89].try_into().unwrap()) as f64))
            }
            7 => r[27] == 0 && r[96] & 2 == 0 && r[81] == 0 && r[96] & 16 == 0, // dolgu ve alan adı ayrı nesnedir
            _ => false,
        };
        if !plain {
            continue;
        }
        let mut r = r.to_vec();
        (r[2], r[30]) = (of_theirs[r[2] as usize], of_theirs[r[2] as usize]);
        let mine = have.get_mut(&key(&r, is_exact(&r))).and_then(Vec::pop);
        let mine = mine.unwrap_or_else(|| panic!("{name}: Netcad'in kaydı bizde yok: {r:02x?}"));
        let size = (double(&r, 61) - double(&r, 45)).max(double(&r, 69) - double(&r, 53));
        let off = [45, 53, 61, 69].iter().map(|k| (double(&r, *k) - double(&mine, *k)).abs()).fold(0.0, f64::max);
        let c = out.entry(r[1]).or_insert((0, 0.0));
        c.0 += 1;
        if off > 0.0 {
            c.1 = c.1.max(off / size);
        }
    }
    out
}

#[test]
fn records_equal_netcads_byte_for_byte() {
    let c = compare("Ucgen_Model.NCZ");
    assert_eq!((c[&12], c[&14]), ((981, 0.0), (1, 0.0)));
    let c = compare("BAKLAN_ÇİZİM_ORT_ITRF_KONTROL.NCZ");
    assert_eq!([1, 2, 3, 12].map(|t| c[&t]), [(2442, 0.0), (2319, 0.0), (69, 0.0), (2374, 0.0)]);
    assert_eq!((c[&5].0, c[&7]), (978, (26, 0.0)));
    // Netcad yayın kutusunu örnekleyerek bulur (hep biraz küçük), biz uçlarından
    assert!(c[&4].0 == 67 && c[&4].1 < 0.01, "{:?}", c[&4]);
}

/// Değişmeyen bölümler ve başlık alanları da Netcad'inkiyle aynı.
#[test]
fn sections_equal_netcads() {
    let theirs = sample("Ucgen_Model.NCZ");
    let ours = rewrite(&theirs);
    let (a, b) = (records(&theirs), records(&ours));
    let find = |v: &[(u8, &[u8])], p: u8| v.iter().find(|x| x.0 == p).unwrap().1.to_vec();
    for p in [0x02, 0x03, 0x0D, 0x17, 0x19] {
        assert_eq!(find(&a, p), find(&b, p), "{p:#x}");
    }
    // küçük resmin başlığı; yazı tipi ve sembol kitaplığı adları
    assert_eq!(find(&a, 0x0E)[..54], find(&b, 0x0E)[..54]);
    assert_eq!(find(&a, 0x0E).len(), find(&b, 0x0E).len());
    for p in [0x0B, 0x0C] {
        assert_eq!(find(&a, p), find(&b, p), "{p:#x}");
    }
    // sürekli çizgi tipinin kaydı, başlık: sınır kutusu ve nesne sayısı
    assert_eq!(find(&a, 0x08)[82..98], find(&b, 0x08)[82..98]);
    assert_eq!(find(&a, 0x01)[44..], find(&b, 0x01)[44..]);
    // yer göstericiler doğru kayıtlara bakıyor
    for (k, p) in [(9, 0x02), (13, 0x06), (17, 0x08), (0x1D, 0x0B), (0x21, 0x0C), (0x25, 0x0E), (0x29, 0x0D), (0x2D, 0x17)] {
        assert_eq!((theirs[int(&theirs, k)], ours[int(&ours, k)]), (p, p));
    }
    assert_eq!(int(&ours, 5), ours.len());
}

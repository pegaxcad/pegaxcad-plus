//! En kesit şablonu, tasarımdaki örnek kesitle: çizelgeye düşen sayılar, kâğıttaki yerleri ve boyanan alanlar.

use pegax_plot::font::Font;
use pegax_plot::section::Cross;
use pegax_plot::template::{layout, preview, regions, sheets, Band, Mark, Template};
use pegax_plot::{Paper, Settings, Words};

/// eksen mesafesi, zemin kotu, proje kotu
const ROWS: [[f64; 3]; 8] = [
    [-6.04, 921.05, 921.05],
    [-4.5, 921.21, 922.07],
    [-3.5, 921.33, 922.11],
    [0.0, 921.80, 922.20],
    [3.5, 922.27, 922.11],
    [4.5, 922.39, 922.07],
    [5.3, 922.48, 921.67],
    [6.2, 922.57, 922.57],
];
fn cross() -> Cross {
    let col = |k: usize| ROWS.iter().map(|r| [r[0], r[k]]).collect::<Vec<_>>();
    let mut ground = vec![[-9.0, 920.79]];
    ground.extend(col(1));
    ground.push([9.0, 922.81]);
    Cross { ground, design: col(2), areas: [1.12, 4.05, 0.0], stations: vec![420.0], ..Default::default() }
}
fn band(title: &str, value: &str) -> Band {
    Band { title: title.into(), value: value.into(), ..Default::default() }
}
fn template() -> Template {
    Template {
        name: "Yol".into(),
        title: "km {KM}".into(),
        note: "Ölçek {OLCEK}".into(),
        boxes: vec!["DOLGU A = {DOLGU_ALANI} m²".into(), "KAZI A = {KAZI_ALANI} m²".into()],
        bands: vec![band("Eksen mesafesi", "{EKSEN_MESAFESI}"), band("Zemin kotu", "{ZEMIN_KOTU}"), band("Proje kotu", "{PROJE_KOTU}")],
        ..Default::default()
    }
}
fn words() -> Words {
    Words { decimal: ".".into(), project: "Proje".into(), ..Default::default() }
}
fn texts(marks: &[Mark]) -> Vec<([f64; 2], &str, &str)> {
    marks
        .iter()
        .filter_map(|m| if let Mark::Text { at, text, layer, .. } = m { Some((*at, &text[..], &layer[..])) } else { None })
        .collect()
}
fn shoelace(r: &[[f64; 2]]) -> f64 {
    (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()])).map(|(p, q)| p[0] * (q[1] - 921.0) - q[0] * (p[1] - 921.0)).sum::<f64>().abs() / 2.0
}

#[test]
fn design_example_on_paper() {
    let (t, c) = (template(), cross());
    let p = preview(&t, &Settings::default(), &words(), &Font::default(), &c);
    let all = texts(&p.marks);
    for s in ["km 0+420.00", "Ölçek 1:100", "DOLGU A = 4.05 m²", "KAZI A = 1.12 m²", "K.D. 920.00", "%2.57", "{PROJE_ADI}", "{PAFTA_NO}"]
    {
        assert!(all.iter().any(|t| t.1 == s), "{s}: {all:?}");
    }
    let axis = all.iter().find(|t| t.1 == "0.00" && t.2 == "KESIT_BANT").unwrap().0[0];
    for (k, b) in p.bands.iter().enumerate() {
        assert!((b[3] - b[1] - 11.0).abs() < 1e-9);
        let row: Vec<_> = all.iter().filter(|t| t.2 == "KESIT_BANT" && t.0[1] > b[1] && t.0[1] < b[3]).collect();
        assert_eq!(row.len(), 8);
        for (t, r) in row.iter().zip(ROWS) {
            assert_eq!(t.1, format!("{:.2}", r[k]));
            // 1:100'de 1 m = 10 mm
            assert!((t.0[0] - axis - r[0] * 10.0).abs() < 1e-9);
        }
    }
    // proje çizgisi, karşılaştırma düzleminden ölçekle yukarıdadır
    let line = |name: &str| {
        p.marks.iter().find_map(|m| if let Mark::Line { points, layer, .. } = m { (layer == name).then_some(points) } else { None })
    };
    let (design, ground) = (line("KESIT_PROJE").unwrap(), line("KESIT_ZEMIN").unwrap());
    let datum = p.bands[0][3] + 8.0;
    for (q, r) in design.iter().zip(ROWS) {
        assert!((q[1] - datum - (r[2] - 920.0) * 10.0).abs() < 1e-9);
    }
    // zemin, şev ucundan 10 mm öteye kadar
    assert!((ground[0][0] - axis + 70.4).abs() < 1e-9 && (ground[ground.len() - 1][0] - axis - 72.0).abs() < 1e-9);
}

/// Boyanan çokgenler: kazı ve dolgu alanı, zemin ile projenin farkının parça parça bulunan integralidir.
#[test]
fn painted_areas_are_the_cut_and_the_fill() {
    let mut c = cross();
    let sum = |c: &Cross, cut: bool| regions(c).iter().filter(|r| r.0 == cut).map(|r| shoelace(&r.1)).sum::<f64>();
    let n = 200_000;
    let numeric = |c: &Cross, cut: bool| {
        let (a, b) = (-6.04, 6.2);
        let h = (b - a) / n as f64;
        let v = |l: &[[f64; 2]], x: f64| pegax_plot::section::value(l, x);
        (0..n)
            .map(|i| a + (i as f64 + 0.5) * h)
            .map(|x| v(&c.design, x) - v(&c.ground, x))
            .map(|d| if cut { (-d).max(0.0) } else { d.max(0.0) })
            .sum::<f64>()
            * h
    };
    for cut in [true, false] {
        assert!((sum(&c, cut) - numeric(&c, cut)).abs() < 1e-6, "{} {}", sum(&c, cut), numeric(&c, cut));
    }
    // tasarımın yazdığı alanlar (zemin orada eğri, burada kırık çizgi)
    assert!((sum(&c, false) - 4.05).abs() < 0.03 && (sum(&c, true) - 1.12).abs() < 0.03, "{} {}", sum(&c, false), sum(&c, true));
    // 0,2 m sıyrılınca dolgu büyür, kazı küçülür: farkları sıyrılan alandır
    c.stripped = c.ground.iter().map(|p| [p[0], p[1] - 0.2]).collect();
    let net = sum(&c, false) - sum(&c, true);
    let before = numeric(&c, false) - numeric(&c, true);
    assert!((net - before - 0.2 * 12.24).abs() < 1e-6);
    // düşey cidarlı hendek
    let trench = Cross {
        ground: vec![[-6.0, 10.0], [6.0, 11.2]],
        design: vec![[-0.5, 10.55], [-0.5, 8.0], [0.5, 8.0], [0.5, 10.65]],
        ..Default::default()
    };
    let r = regions(&trench);
    assert!(r.len() == 1 && r[0].0 && (shoelace(&r[0].1) - 2.6).abs() < 1e-9, "{r:?}");
}

#[test]
fn formats_units_and_points() {
    let mut t = template();
    t.decimal = ",".into();
    t.feet = true;
    t.title = "{KM} · {EKSEN_KOTU:0.000} · {YOK}".into();
    t.bands[1].feet = true;
    t.bands[2] =
        Band { value: "{KOT_FARKI}".into(), format: "+0.0".into(), toes: false, breaks: false, every: Some(3.0), ..Default::default() };
    let p = preview(&t, &Settings::default(), &words(), &Font::default(), &cross());
    let all = texts(&p.marks);
    // 420 m = 1377.95 ft
    assert!(all.iter().any(|t| t.1 == "13+77,95 · 922,200 · {YOK}"), "{all:?}");
    // 921.80 m = 3024.28 ft
    assert!(all.iter().any(|t| t.1 == "3024,28"));
    let b = p.bands[2];
    let row: Vec<_> = all.iter().filter(|t| t.2 == "KESIT_BANT" && t.0[1] > b[1] && t.0[1] < b[3]).map(|t| t.1).collect();
    // −6, −3, 0, 3, 6 m; −6'da 922.07 − … dolgunun ucuna 4 cm kala
    assert_eq!(row, ["0,0", "+0,7", "+0,4", "-0,1", "-0,2"]);
    for bad in ["0.", "0.x", "", "0.00000000"] {
        t.bands[0].format = bad.into();
        assert!(!t.valid(), "{bad}");
    }
}

#[test]
fn sheets_hold_every_section_once() {
    let (mut t, s) = (template(), Settings { project: "Bağlantı yolu".into(), ..Default::default() });
    t.paper = Paper::A1;
    t.bands.iter_mut().for_each(|b| b.height = 8.0);
    let list: Vec<Cross> = (0..23).map(|i| Cross { stations: vec![20.0 * i as f64], ..cross() }).collect();
    let l = layout(&t, &s, &list);
    let (pages, same) = sheets(&t, &s, &words(), &Font::default(), &list);
    assert_eq!((&l, l.pages, l.large), (&same, pages.len(), 0));
    assert_eq!(l.columns * l.rows, l.first);
    for (i, c) in list.iter().enumerate() {
        let name = format!("km 0+{:03}.00", 20 * i);
        let _ = c;
        assert_eq!(pages.iter().flat_map(|p| texts(&p.1)).filter(|t| t.1 == name).count(), 1, "{name}");
    }
    // hiçbir çizgi kâğıdın dışına ve antetin üstüne taşmaz; antet doludur
    for (i, (size, marks)) in pages.iter().enumerate() {
        for m in marks {
            if let Mark::Line { points, .. } = m {
                assert!(points
                    .iter()
                    .all(|p| p[0] >= 8.0 && p[1] >= 8.0 - 1e-9 && p[0] <= size[0] - 8.0 + 1e-9 && p[1] <= size[1] - 8.0 + 1e-9));
            }
        }
        assert!(texts(marks).iter().any(|t| t.1 == format!("{} / {}", i + 1, pages.len())));
        assert!(texts(marks).iter().any(|t| t.1 == "Bağlantı yolu"));
        assert!(!texts(marks).iter().any(|t| t.1.contains('{')));
    }
    // A4 dikeyde 1:20 kesit sığmaz
    t = Template { paper: Paper::A4, landscape: false, scale: 20.0, ..t };
    assert_eq!(layout(&t, &s, &list[..2]).large, 2);
}

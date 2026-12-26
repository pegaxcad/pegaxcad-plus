//! Pafta: kâğıttaki ölçü, bölme, yol boyunca paftalar. Sayfanın içeriği açılıp çizilenler mm olarak geri okunur.

use pegax_model::{Document, Drawing, Entity, Kind};
use pegax_plot::font::Font;
use pegax_plot::pdf::{Label, Pdf};
use pegax_plot::section::{Cross, Profile};
use pegax_plot::{plan, section, Fault, Layered, Paper, Settings, Split, Words};

fn drawing(lines: &[[f64; 4]]) -> Drawing {
    let mut d = Document::default();
    d.ensure_layer0();
    for l in lines {
        d.push(&Entity::new(Kind::Line, vec![l[0], l[1], 0.0, l[2], l[3], 0.0], vec![]));
    }
    pegax_model::tessellate(&d, Default::default())
}
fn words() -> Words {
    Words { decimal: ",".into(), ..Default::default() }
}

/// Sayfaların içeriği: her satır bir işlem.
fn contents(pdf: &[u8]) -> Vec<Vec<String>> {
    let find = |from: usize, t: &[u8]| pdf[from..].windows(t.len()).position(|w| w == t).map(|i| i + from);
    let (mut out, mut at) = (vec![], 0);
    while let Some(s) = find(at, b"stream\n") {
        let e = find(s, b"\nendstream").unwrap();
        // JPEG sıkıştırılmaz
        if pdf[s + 7..].starts_with(&[0xff, 0xd8]) {
            at = e + 10;
            continue;
        }
        let data = miniz_oxide::inflate::decompress_to_vec_zlib(&pdf[s + 7..e]).unwrap();
        if data.starts_with(b"2.834646 0 0 2.834646 0 0 ") {
            out.push(String::from_utf8(data).unwrap().lines().map(String::from).collect());
        }
        at = e + 10;
    }
    out
}
/// Verilen kalınlıkla çizilen kırık çizgiler, mm.
fn lines(page: &[String], width: &str) -> Vec<Vec<[f64; 2]>> {
    let (mut out, mut run, mut on) = (vec![], vec![], false);
    for l in page {
        let t: Vec<&str> = l.split_whitespace().collect();
        let p = || [t[0].parse().unwrap(), t[1].parse().unwrap()];
        match t[t.len() - 1] {
            "w" => on = t[0] == width,
            "m" => run = vec![p()],
            "l" => run.push(p()),
            "S" if on && run.len() > 1 => out.push(std::mem::take(&mut run)),
            _ => {}
        }
    }
    out
}

#[test]
fn a_hundred_meters_at_one_to_a_thousand_is_ten_centimeters() {
    let d = drawing(&[[500_000.0, 4_400_000.0, 500_100.0, 4_400_000.0], [500_000.0, 4_400_000.0, 500_030.0, 4_400_040.0]]);
    for (scale, long) in [(1000.0, 100.0), (500.0, 200.0), (2000.0, 50.0)] {
        // kalınlık, çerçevenin kalınlıklarından ayrı seçildi
        let s = Settings { scale, line_width: 0.77, grid: true, ..Default::default() };
        let parts = [Layered { drawing: &d, visible: &[], skip: vec![] }];
        let list = plan::sheets(&s, &parts, &[]).unwrap();
        let mut pdf = Pdf::default();
        plan::draw(&mut pdf, &s, &words(), &parts, &list, vec![]);
        let bytes = pdf.finish("deneme");
        let l = &lines(&contents(&bytes)[0], "0.77");
        let len = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
        let all: Vec<f64> = l.iter().flat_map(|r| r.windows(2).map(|w| len(w[0], w[1]))).collect();
        assert_eq!(all.len(), 2);
        for (got, want) in all.iter().zip([long, long / 2.0]) {
            assert!((got - want).abs() < 0.02, "1:{scale}: {got} ≠ {want}");
        }
        // çizimin ortası, pencerenin ortasında
        let [x0, y0, x1, y1] = pegax_plot::sheet::room(&s);
        assert!(((l[0][0][0] + l[0][1][0]) / 2.0 - (x0 + x1) / 2.0).abs() < 0.02);
        assert!((l[0][0][1] + 20.0 * 1000.0 / scale - (y0 + y1) / 2.0).abs() < 0.02);
        assert!(bytes.windows(8).any(|w| w == b"/MediaBo"));
    }
}

#[test]
fn file_is_well_formed() {
    let mut pdf = Pdf::default();
    for _ in 0..3 {
        pdf.page([210.0, 297.0], |p| p.text([10.0, 10.0], "Ğüneş (İçme) <1>", Label::new(3.0)));
    }
    let b = pdf.finish("Başlık");
    let text = String::from_utf8_lossy(&b);
    let n = |s: &str| s.trim().parse::<usize>().unwrap();
    let start = n(text.rsplit("startxref").next().unwrap().trim_end_matches("%%EOF\n"));
    assert!(b[start..].starts_with(b"xref\n0 "));
    // çapraz başvuru çizelgesi nesnelerin gerçek yerini gösterir
    let table: Vec<String> =
        String::from_utf8_lossy(&b[start..]).lines().skip(3).take_while(|l| l.ends_with(" n ")).map(String::from).collect();
    assert_eq!(table.len(), 8 + 2 * 3);
    for (i, l) in table.iter().enumerate() {
        assert!(b[n(&l[..10])..].starts_with(format!("{} 0 obj", i + 1).as_bytes()));
    }
    assert!(text.contains("/MediaBox [0 0 595.276 841.89]"));
}

#[test]
fn grid_covers_the_drawing_and_skips_empty_sheets() {
    // iki uzak küme ve aralarında boşluk
    let mut l = vec![];
    for (x, y) in [(500_010.0, 4_400_010.0), (502_300.0, 4_401_900.0)] {
        l.push([x, y, x + 300.0, y + 250.0]);
    }
    let d = drawing(&l);
    let s = Settings { split: Split::Grid, paper: Paper::A1, ..Default::default() };
    let parts = [Layered { drawing: &d, visible: &[], skip: vec![] }];
    let list = plan::sheets(&s, &parts, &[]).unwrap();
    assert!((2..=4).contains(&list.len()), "{}", list.len());
    for s in &list {
        // kenarlar 10 cm'nin (100 m) katı
        for c in s.corners() {
            c.iter().for_each(|v| assert!((v / 100.0 - (v / 100.0).round()).abs() < 1e-9, "{c:?}"));
        }
        assert_eq!(s.window, [700.0, 500.0]);
    }
    // çizginin her noktası bir paftada
    for l in &l {
        for k in 0..=100 {
            let t = k as f64 / 100.0;
            let p = [l[0] + (l[2] - l[0]) * t, l[1] + (l[3] - l[1]) * t];
            let inside = |s: &plan::Sheet| {
                let c = s.corners();
                p[0] >= c[0][0] && p[0] <= c[2][0] && p[1] >= c[0][1] && p[1] <= c[2][1]
            };
            assert!(list.iter().any(inside), "{p:?}");
        }
    }
    // gizli katman sayılmaz
    assert_eq!(plan::sheets(&s, &[Layered { drawing: &d, visible: &[false], skip: vec![] }], &[]), Err(Fault::Empty));
    let small = Settings { scale: 1.0, ..s.clone() };
    assert_eq!(plan::sheets(&small, &parts, &[]), Err(Fault::TooMany));
    assert_eq!(plan::sheets(&Settings { scale: 0.0, ..s }, &parts, &[]), Err(Fault::Invalid));
}

#[test]
fn long_text_and_the_inside_of_a_fill_get_sheets() {
    let mut d = Document::default();
    d.ensure_layer0();
    // 100 m yüksek yazı, 1:200'de paftadan (60 × 40 m) büyüktür; harflerin arası da basılır
    let mut e = Entity::new(Kind::Text, vec![0.0, 0.0, 0.0, 100.0, 0.0, 1.0, 0.0, 0.0, 0.0], vec![0, 0, 0, -1, 0]);
    e.s = vec![Some("PAFTA".into())];
    d.push(&e);
    let d = pegax_model::tessellate(&d, Default::default());
    let parts = [Layered { drawing: &d, visible: &[], skip: vec![] }];
    let font = Font::new();
    let width = font.width("PAFTA") * 100.0 / font.cap;
    let b = plan::bounds(&parts).unwrap();
    assert!((b[2] - b[0] - width).abs() < 1e-6 && (b[3] - 100.0).abs() < 1e-6, "{b:?}");
    let s = Settings { split: Split::Grid, scale: 200.0, ..Default::default() };
    let list = plan::sheets(&s, &parts, &[]).unwrap();
    for i in 0..=50 {
        let p = [width * i as f64 / 50.0, 50.0];
        assert!(
            list.iter().any(|s| (p[0] - s.center[0]).abs() <= s.window[0] / 2.0 && (p[1] - s.center[1]).abs() <= s.window[1] / 2.0),
            "{p:?}"
        );
    }
}

#[test]
fn strip_follows_the_road() {
    // 600 m doğru, 400 m yarıçaplı yarım daire
    let mut axis: Vec<[f64; 2]> = vec![[0.0, 0.0], [600.0, 0.0]];
    axis.extend((1..=200).map(|i| std::f64::consts::PI * i as f64 / 200.0).map(|a| [600.0 + 400.0 * a.sin(), 400.0 - 400.0 * a.cos()]));
    let l: Vec<[f64; 4]> = axis.windows(2).map(|w| [w[0][0], w[0][1], w[1][0], w[1][1]]).collect();
    let d = drawing(&l);
    let parts = [Layered { drawing: &d, visible: &[], skip: vec![] }];
    let s = Settings { split: Split::Strip, ..Default::default() };
    let list = plan::sheets(&s, &parts, &axis).unwrap();
    let length: f64 = l.iter().map(|l| (l[2] - l[0]).hypot(l[3] - l[1])).sum();
    assert!(list.len() as f64 >= length / 380.0 && list.len() < 12, "{}", list.len());
    assert_eq!(list[0].rot, 0.0);
    for w in &l {
        let p = [(w[0] + w[2]) / 2.0, (w[1] + w[3]) / 2.0];
        let inside = |s: &plan::Sheet| {
            let (sin, cos) = s.rot.to_radians().sin_cos();
            let d = [p[0] - s.center[0], p[1] - s.center[1]];
            (d[0] * cos + d[1] * sin).abs() <= s.window[0] / 2.0 && (d[1] * cos - d[0] * sin).abs() <= s.window[1] / 2.0
        };
        assert!(list.iter().any(inside), "{p:?}");
    }
    assert_eq!(plan::sheets(&s, &parts, &[]), Err(Fault::NoRoad));
}

#[test]
fn profile_breaks_where_the_paper_ends() {
    let s = Settings { profile_scale: 1000.0, profile_height: 100.0, ..Default::default() };
    // 2 km, %5 eğim: 100 m kot farkı 1:100'de bir sayfaya sığmaz
    let ground: Vec<[f64; 2]> = (0..=200).map(|i| [i as f64 * 10.0, 1000.0 + i as f64 * 0.5]).collect();
    let d = Profile { stations: ground.iter().map(|p| p[0]).collect(), ground, ..Default::default() };
    let list = section::pages(&s, &d).unwrap();
    assert_eq!((list[0][0], list[list.len() - 1][1]), (0.0, 2000.0));
    assert!(list.windows(2).all(|w| w[0][1] == w[1][0]));
    let mut pdf = Pdf::default();
    section::profile(&mut pdf, &s, &words(), &d, &|q| words().km(q)).unwrap();
    assert_eq!(pdf.pages(), list.len());
    // 100 m'de 300 m yükselen arazi bu ölçekle çizilemez
    let steep = Profile { ground: vec![[0.0, 0.0], [100.0, 300.0]], ..Default::default() };
    assert_eq!(section::pages(&s, &steep), Err(Fault::Height));
    // zemin çizgisinin kâğıttaki eğimi: 10 kat büyütülmüş %5
    let bytes = pdf.finish("");
    for page in contents(&bytes) {
        let g = &lines(&page, "0.3")[0];
        let (a, b) = (g[0], g[g.len() - 1]);
        assert!(((b[1] - a[1]) / (b[0] - a[0]) - 0.5).abs() < 1e-3);
        let [_, y0, _, y1] = pegax_plot::sheet::room(&s);
        assert!(g.iter().all(|p| p[1] > y0 && p[1] < y1));
    }
}

#[test]
fn cross_sections_do_not_overlap() {
    let one = |w: f64, h: f64| Cross {
        name: "0+100".into(),
        ground: vec![[-w - 20.0, 100.0], [w + 20.0, 100.0]],
        design: vec![[-w, 100.0], [-6.0, 100.0 + h], [6.0, 100.0 + h], [w, 100.0]],
        ..Default::default()
    };
    let list: Vec<Cross> = (0..30).map(|i| one(8.0 + (i % 5) as f64, 1.0 + (i % 4) as f64)).collect();
    let s = Settings { cross_scale: 200.0, ..Default::default() };
    let mut pdf = Pdf::default();
    assert_eq!(section::cross(&mut pdf, &s, &words(), &list), 0);
    let n = pdf.pages();
    let bytes = pdf.finish("");
    let mut seen = 0;
    for page in contents(&bytes) {
        let l = lines(&page, "0.4");
        seen += l.len();
        let boxes: Vec<[f64; 4]> = l
            .iter()
            .map(|r| {
                r.iter().fold([1e9, 1e9, -1e9, -1e9], |b: [f64; 4], p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
            })
            .collect();
        for (i, a) in boxes.iter().enumerate() {
            assert!(boxes[..i].iter().all(|b| a[0] >= b[2] || b[0] >= a[2] || a[1] >= b[3] || b[1] >= a[3]));
        }
        // 1:200'de platform 12 m = 60 mm
        assert!(l.iter().all(|r| (r[2][0] - r[1][0] - 60.0).abs() < 0.01));
    }
    assert_eq!(seen, 30);
    assert!(n > 1);
    let wide = section::cross(&mut Pdf::default(), &s, &words(), &[one(60.0, 2.0)]);
    assert_eq!(wide, 1);
}

#[test]
fn stations_are_written_as_kilometers() {
    let w = words();
    for (v, s) in [(0.0, "0+000"), (12345.678, "12+345,68"), (999.996, "1+000"), (1020.0, "1+020"), (-5.5, "-0+005,50"), (-0.001, "0+000")]
    {
        assert_eq!(w.km(v), s);
    }
    assert_eq!((w.num(-0.001, 2), w.num(-0.5, 1)), ("0,00".into(), "-0,5".into()));
}

/// Arka plan haritası, haritanın çerçevesini tam kaplar ve çizimin altında kalır; JPEG dosyaya olduğu gibi girer.
#[test]
fn backdrop_fills_the_map_window() {
    let d = drawing(&[[500_000.0, 4_400_000.0, 500_100.0, 4_400_050.0]]);
    let s = Settings { scale: 1000.0, line_width: 0.77, ..Default::default() };
    let parts = [Layered { drawing: &d, visible: &[], skip: vec![] }];
    let list = plan::sheets(&s, &parts, &[]).unwrap();
    // en küçük geçerli başlık: SOI, SOF0 (boy 48, en 64, üç kanal), EOI
    let jpeg = vec![0xff, 0xd8, 0xff, 0xc0, 0, 17, 8, 0, 48, 0, 64, 3, 1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0, 0xff, 0xd9];
    assert_eq!(pegax_plot::pdf::jpeg_size(&jpeg), Some([64, 48]));
    assert_eq!(pegax_plot::pdf::jpeg_size(b"\x89PNG"), None);
    let mut pdf = Pdf::default();
    let map = plan::Backdrop { jpeg: jpeg.clone(), credit: "© harita".into() };
    plan::draw(&mut pdf, &s, &words(), &parts, &list, vec![map]);
    let bytes = pdf.finish("");
    assert!(bytes.windows(jpeg.len()).any(|w| w == jpeg));
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("/Width 64 /Height 48"));
    let page = &contents(&bytes)[0];
    let at = page.iter().position(|l| l.ends_with("cm /I0 Do Q")).unwrap();
    let m: Vec<f64> = page[at].split_whitespace().take(6).map(|v| v.parse().unwrap()).collect();
    let window = list[0].window;
    assert!((m[0] - window[0]).abs() < 2e-3 && (m[3] - window[1]).abs() < 2e-3 && m[1] == 0.0 && m[2] == 0.0);
    assert!(at < page.iter().position(|l| l.ends_with("0.77 w")).unwrap());
}

/// Taramanın saydamlığı kâğıda da geçer, sonraki çizimi etkilemez.
#[test]
fn transparent_fill_is_transparent_on_paper() {
    let mut d = drawing(&[[0.0, 0.0, 40.0, 40.0]]);
    let argb = |alpha: u32| (alpha << 24 | 0x12_3456) as i32;
    let fill = |alpha| pegax_model::drawing::Fill {
        color: argb(alpha),
        solid: true,
        layer: 0,
        keep: false,
        level: 0,
        source: Default::default(),
        tris: vec![[0.0, 0.0, 40.0, 0.0, 40.0, 40.0]],
    };
    d.fills = vec![fill(102), fill(255)];
    let s = Settings::default();
    let parts = [Layered { drawing: &d, visible: &[], skip: vec![] }];
    let list = plan::sheets(&s, &parts, &[]).unwrap();
    let mut pdf = Pdf::default();
    plan::draw(&mut pdf, &s, &words(), &parts, &list, vec![]);
    let bytes = pdf.finish("deneme");
    let page = contents(&bytes).remove(0);
    assert_eq!(page.iter().filter(|l| l.ends_with(" gs")).collect::<Vec<_>>(), ["/A40 gs", "/A100 gs"]);
    let has = |t: &[u8]| bytes.windows(t.len()).any(|w| w == t);
    assert!(has(b"/ExtGState << /A40 << /ca 0.4 >> /A100 << /ca 1 >> >>"));
}

//! Görüntü: altlık olarak gelen TIFF, PNG, JPEG ve PDF sayfası; çıktı olarak PDF sayfasının PNG, TIFF ve SVG'si.
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use image::{DynamicImage, ImageDecoder, ImageReader, Limits, RgbImage};
use std::io::Cursor;

/// Saklanan altlığın uzun kenarı, piksel; büyüğü küçültülür.
pub const LARGEST: u32 = 8192;
/// Çıktıda en çok piksel.
pub const MOST_PIXELS: f64 = 4e8;
/// PDF altlığın çözünürlüğü, nokta/inç.
const PDF_DPI: f64 = 200.0;

#[derive(Debug)]
pub enum Error {
    /// tanınmayan ya da bozuk görüntü; ayrıntı
    Read(String),
    /// PDF'de o sayfa yok
    Page,
    /// istenen çözünürlükte çok büyük
    TooLarge,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Read(e) => f.write_str(e),
            Error::Page => f.write_str("sayfa yok"),
            Error::TooLarge => f.write_str("görüntü çok büyük"),
        }
    }
}
impl std::error::Error for Error {}
fn bad(e: impl std::fmt::Display) -> Error {
    Error::Read(e.to_string())
}

/// Okunan altlık.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// dosyadaki eni ve boyu, piksel (PDF'te [`PDF_DPI`]'de)
    pub size: [u32; 2],
    pub jpeg: Vec<u8>,
    /// dosyadaki yeri: sol üst köşeden sütun ve satır → x = `[0]·s + [1]·r + [2]`, y = `[3]·s + [4]·r + [5]`
    pub place: Option<[f64; 6]>,
    pub epsg: Option<i32>,
    /// PDF'in sayfa sayısı
    pub pages: usize,
}

pub fn is_pdf(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(1024)].windows(5).any(|w| w == b"%PDF-")
}
/// Görüntü dosyası mı (içeriğine göre).
pub fn is_picture(bytes: &[u8]) -> bool {
    is_pdf(bytes) || matches!(image::guess_format(bytes), Ok(image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::Tiff))
}

/// Altlığı okur. `world`: yanındaki yer dosyasının (`.tfw`, `.jgw`, `.pgw`) metni.
pub fn read(bytes: &[u8], page: usize, world: Option<&str>) -> Result<Picture, Error> {
    let (img, pages, tags) = if is_pdf(bytes) {
        let pdf = Pdf::new(bytes.to_vec()).map_err(|e| bad(format!("{e:?}")))?;
        let img = pixels(&pdf, page, PDF_DPI)?;
        (DynamicImage::ImageRgb8(img), pdf.pages().len(), None)
    } else {
        let mut r = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(bad)?;
        let mut limits = Limits::default();
        limits.max_alloc = Some(4 << 30);
        r.limits(limits);
        let tiff = r.format() == Some(image::ImageFormat::Tiff);
        let mut d = r.into_decoder().map_err(bad)?;
        let turn = d.orientation().ok();
        let mut img = DynamicImage::from_decoder(d).map_err(bad)?;
        let tags = if tiff { geo_tags(bytes) } else { None };
        if let Some(t) = turn.filter(|_| tags.is_none() && world.is_none()) {
            img.apply_orientation(t);
        }
        (img, 1, tags)
    };
    let size = [img.width(), img.height()];
    let img = if size[0].max(size[1]) > LARGEST { img.thumbnail(LARGEST, LARGEST) } else { img };
    let flat = on_white(img);
    let mut jpeg = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 88).encode_image(&flat).map_err(bad)?;
    let (place, epsg) = tags.unwrap_or((None, None));
    Ok(Picture { size, jpeg, place: place.or_else(|| world.and_then(world_file)), epsg, pages })
}
/// Saydam yer kâğıttır.
fn on_white(img: DynamicImage) -> RgbImage {
    if !img.color().has_alpha() {
        return img.into_rgb8();
    }
    let a = img.into_rgba8();
    RgbImage::from_fn(a.width(), a.height(), |x, y| {
        let p = a.get_pixel(x, y).0;
        let k = u32::from(p[3]);
        image::Rgb([0, 1, 2].map(|i| ((u32::from(p[i]) * k + 255 * (255 - k) + 127) / 255) as u8))
    })
}

type Tags = (Option<[f64; 6]>, Option<i32>);
/// GeoTIFF etiketleri (OGC 19-008r4): piksel boyu ve bağ noktası ya da dönüşüm; sistemin EPSG kodu.
fn geo_tags(bytes: &[u8]) -> Option<Tags> {
    use tiff::tags::Tag;
    let mut d = tiff::decoder::Decoder::new(Cursor::new(bytes)).ok()?;
    let mut list =
        |t: u16| d.find_tag(Tag::Unknown(t)).ok().flatten().and_then(|v| v.into_f64_vec().ok()).filter(|v| v.iter().all(|x| x.is_finite()));
    let (scale, tie, full) = (list(33550), list(33922), list(34264));
    let keys = d.find_tag(Tag::Unknown(34735)).ok().flatten().and_then(|v| v.into_u16_vec().ok());
    let key = |id: u16| {
        let k = keys.as_ref()?;
        let mut rows = k.get(4..)?.as_chunks::<4>().0.iter();
        rows.find(|r| r[0] == id && r[1] == 0).map(|r| i32::from(r[3]))
    };
    let mut place = match (&full, &scale, &tie) {
        (Some(m), _, _) if m.len() == 16 => Some([m[0], m[1], m[3], m[4], m[5], m[7]]),
        (_, Some(s), Some(t)) if s.len() >= 2 && t.len() >= 6 => Some([s[0], 0.0, t[3] - t[0] * s[0], 0.0, -s[1], t[4] + t[1] * s[1]]),
        _ => None,
    };
    // 2: koordinat pikselin ortasınındır
    if key(1025) == Some(2) {
        if let Some(p) = &mut place {
            p[2] -= (p[0] + p[1]) / 2.0;
            p[5] -= (p[3] + p[4]) / 2.0;
        }
    }
    let code = |id| key(id).filter(|c| (1024..32767).contains(c));
    // coğrafi sistem yalnız koordinat derece ise geçerlidir
    let epsg = if key(1024) == Some(2) { code(2048) } else { code(3072) };
    (place.is_some() || epsg.is_some()).then_some((place, epsg))
}
/// Yer dosyası: altı satır A, D, B, E, C, F; C ve F sol üst pikselin ortasıdır.
fn world_file(s: &str) -> Option<[f64; 6]> {
    let v: Vec<f64> = s.split_whitespace().map(|t| t.replace(',', ".").parse()).collect::<Result<_, _>>().ok()?;
    let [a, d, b, e, c, f] = v[..] else { return None };
    (v.iter().all(|x: &f64| x.is_finite()) && a * e != b * d).then_some([a, b, c - (a + b) / 2.0, d, e, f - (d + e) / 2.0])
}

fn interpret() -> InterpreterSettings {
    InterpreterSettings::default()
}
fn pixels(pdf: &Pdf, page: usize, dpi: f64) -> Result<RgbImage, Error> {
    let pages = pdf.pages();
    let p = pages.get(page).ok_or(Error::Page)?;
    let (w, h) = p.render_dimensions();
    let k = dpi / 72.0;
    let (pw, ph) = (f64::from(w) * k, f64::from(h) * k);
    if !(pw * ph <= MOST_PIXELS && pw.max(ph) < 65_000.0 && dpi > 0.0) {
        return Err(Error::TooLarge);
    }
    let set = PixmapSettings { x_scale: k as f32, y_scale: k as f32, bg_color: hayro::vello_cpu::color::palette::css::WHITE };
    let map = hayro::render(p, &RenderCache::new(), &interpret(), &RenderSettings::default(), &set);
    let (w, h) = (u32::from(map.width()), u32::from(map.height()));
    let rgb = map.data().iter().flat_map(|c| [c.r, c.g, c.b]).collect();
    RgbImage::from_raw(w, h, rgb).ok_or(Error::TooLarge)
}
fn open(pdf: &[u8]) -> Result<Pdf, Error> {
    Pdf::new(pdf.to_vec()).map_err(|e| bad(format!("{e:?}")))
}
/// Sayfanın PNG'si; çözünürlüğü dosyada yazar.
pub fn png(pdf: &[u8], page: usize, dpi: f64) -> Result<Vec<u8>, Error> {
    let img = pixels(&open(pdf)?, page, dpi)?;
    let mut out = vec![];
    {
        let mut e = png::Encoder::new(&mut out, img.width(), img.height());
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        e.set_compression(png::Compression::Fast);
        let k = (dpi / 0.0254).round() as u32;
        e.set_pixel_dims(Some(png::PixelDimensions { xppu: k, yppu: k, unit: png::Unit::Meter }));
        e.write_header().and_then(|mut w| w.write_image_data(&img)).map_err(bad)?;
    }
    Ok(out)
}
/// Sayfanın TIFF'i.
pub fn tiff(pdf: &[u8], page: usize, dpi: f64) -> Result<Vec<u8>, Error> {
    use tiff::encoder::{colortype::RGB8, Compression, DeflateLevel, Rational, TiffEncoder};
    let img = pixels(&open(pdf)?, page, dpi)?;
    let mut out = Cursor::new(vec![]);
    let mut e = TiffEncoder::new(&mut out).map_err(bad)?.with_compression(Compression::Deflate(DeflateLevel::Fast));
    let mut i = e.new_image::<RGB8>(img.width(), img.height()).map_err(bad)?;
    let r = Rational { n: (dpi * 100.0).round() as u32, d: 100 };
    i.resolution(tiff::tags::ResolutionUnit::Inch, r);
    i.write_data(&img).map_err(bad)?;
    Ok(out.into_inner())
}
/// Sayfanın SVG'si, mm ölçüsünde.
pub fn svg(pdf: &[u8], page: usize) -> Result<String, Error> {
    let pdf = open(pdf)?;
    let p = pdf.pages().get(page).ok_or(Error::Page)?;
    let (w, h) = p.render_dimensions();
    let set = hayro_svg::SvgRenderSettings { bg_color: [255; 4] };
    let s = hayro_svg::convert(p, &hayro_svg::RenderCache::new(), &interpret(), &set);
    let mm = |v: f32| (f64::from(v) * 25.4 / 72.0 * 100.0).round() / 100.0;
    // kök öğenin boyu piksel yazılıdır: kâğıt ölçüsü olsun
    let head = s.find('>').map_or(0, |i| i + 1);
    let (tag, rest) = s.split_at(head);
    Ok(format!("{}{rest}", sized(tag, &format!("{}mm", mm(w)), &format!("{}mm", mm(h)), w, h)))
}
fn sized(tag: &str, w: &str, h: &str, pw: f32, ph: f32) -> String {
    let drop = |t: &str, k: &str| match t.find(&format!(" {k}=\"")) {
        Some(a) => {
            let b = a + k.len() + 3;
            let end = t[b..].find('"').map_or(t.len(), |e| b + e + 1);
            format!("{}{}", &t[..a], &t[end..])
        }
        None => t.to_owned(),
    };
    let t = drop(&drop(tag, "width"), "height");
    let view = if t.contains("viewBox") { String::new() } else { format!(" viewBox=\"0 0 {pw} {ph}\"") };
    t.replacen("<svg", &format!("<svg width=\"{w}\" height=\"{h}\"{view}"), 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_file_speaks_of_pixel_centers() {
        assert_eq!(world_file("0.5\n0\n0\n-0.5\n100.25\n199.75\n"), Some([0.5, 0.0, 100.0, 0.0, -0.5, 200.0]));
        assert_eq!(world_file("1 2 3"), None);
    }
    #[test]
    fn transparent_is_white() {
        let mut a = image::RgbaImage::new(2, 1);
        a.put_pixel(1, 0, image::Rgba([200, 0, 0, 255]));
        let r = on_white(DynamicImage::ImageRgba8(a));
        assert_eq!((r.get_pixel(0, 0).0, r.get_pixel(1, 0).0), ([255; 3], [200, 0, 0]));
    }
    #[test]
    fn svg_is_sized_on_paper() {
        assert_eq!(
            sized("<svg width=\"10\" height=\"5\">", "1mm", "2mm", 10.0, 5.0),
            "<svg width=\"1mm\" height=\"2mm\" viewBox=\"0 0 10 5\">"
        );
    }
}

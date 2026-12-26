//! LandXML dosyalarının özeti: yüzeyler, güzergâhların alınıp alınamadığı, süre. Kullanım: ozet <dosya>…
fn main() -> Result<(), Box<dyn std::error::Error>> {
    for path in std::env::args_os().skip(1) {
        let bytes = std::fs::read(&path)?;
        let t = std::time::Instant::now();
        let x = match pegax_landxml::read(&bytes) {
            Ok(x) => x,
            Err(e) => {
                println!("{}: ✗ {e}", path.to_string_lossy());
                continue;
            }
        };
        let read = t.elapsed();
        let doc = x.document();
        let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
        println!("{}: {} bayt, okuma {:.1} ms, belge {:.1} ms", path.to_string_lossy(), bytes.len(), ms(read), ms(t.elapsed() - read));
        for s in &x.surfaces {
            let lines = [s.breaklines.len(), s.boundaries.len(), s.source.len()];
            println!(
                "  yüzey {:?}: {} nokta, {} yüz, {} eksik, kırıklık/sınır/ölçü {lines:?}",
                s.name,
                s.points.len(),
                s.faces.len(),
                s.missing
            );
        }
        println!("  {} nokta, {} güzergâh, {} çizgi, {} nesne", x.points.len(), x.alignments.len(), x.shapes.len(), doc.entities.len());
        for a in x.alignments.iter().filter(|a| a.sections.len() + a.banking.len() > 0) {
            let of = |what: &str| doc.layers.iter().position(|l| l.name == format!("{}_KESIT{what}", a.name)).is_some();
            println!(
                "  {:?}: {} kesit yüzeyi {:?}, {} dever {:?}",
                a.name,
                a.sections.len(),
                [of(""), of("_TASARIM")],
                a.banking.len(),
                a.banking
            );
        }
        for n in &x.networks {
            let sizes: std::collections::BTreeSet<String> = n.pipes.iter().map(|p| format!("{:?}", p.size)).collect();
            println!("  boru ağı {:?}: {} baca, {} boru {sizes:?}", n.name, n.structures.len(), n.pipes.len());
        }
        doc.notes.iter().for_each(|n| println!("  not {} {:?}", n.code, n.args));
        for r in x.routes() {
            let what = r.obstacle.map_or_else(|| format!("{} some, {} düşey some", r.pis.len(), r.pvis.len()), |o| format!("✗ {o:?}"));
            println!("  güzergâh {:?} / {:?}: {what} {:?}", r.name, r.profile, r.remarks);
        }
    }
    Ok(())
}

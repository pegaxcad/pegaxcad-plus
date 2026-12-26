//! Çizim (DXF, DWG, NCZ) → arayüzün okuduğu ikili tampon (`app/tests` bunu kullanır). Kullanım: ekran <girdi> <çıktı.bin>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = std::env::args_os().collect();
    let doc = pegax_io::read_file(a[1].as_ref())?;
    std::fs::write(&a[2], pegax_model::wire::encode(&pegax_model::tessellate(&doc, Default::default())))?;
    Ok(())
}

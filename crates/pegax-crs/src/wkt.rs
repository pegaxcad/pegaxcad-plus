//! `.prj` dosyasının metni: ESRI adlarıyla WKT 1. Yalnız Transverse Mercator (UTM ve TM dilimleri); ötekilerin yöntem
//! adları programdan programa değiştiği için verilmez.

use crate::{Crs, Kind};

/// Coğrafi WGS84.
pub const GEOGRAPHIC: &str = "GEOGCS[\"GCS_WGS_1984\",DATUM[\"D_WGS_1984\",SPHEROID[\"WGS_1984\",6378137.0,298.257223563]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]]";

impl Crs {
    pub fn wkt(&self) -> Option<String> {
        let code = self.epsg;
        let name = self.name.replace(" / ", "_").replace(' ', "_");
        let (geographic, lon, scale, east, north, lat) = match &self.kind {
            Kind::Builtin(_) => {
                let south = (32701..=32760).contains(&code);
                let zone = code % 100;
                if !(32601..=32660).contains(&code) && !south {
                    // yerleşik TUREF dilimi kütüphanede de vardır
                    let d = crate::library().iter().find(|d| d.epsg == code)?;
                    return Crs { epsg: code, name: self.name.clone(), kind: Kind::Library(d), shift: None }.wkt();
                }
                (GEOGRAPHIC.to_owned(), f64::from(zone * 6 - 183), 0.9996, 500_000.0, if south { 1e7 } else { 0.0 }, 0.0)
            }
            Kind::Library(d) if d.method == "TM" => {
                let of = |k: i32| d.params.iter().find(|p| p.0 == k).map(|p| p.1);
                let (a, rf) = (d.a, d.rf);
                let datum = d.datum.replace(' ', "_");
                let g = format!(
                    "GEOGCS[\"GCS_{datum}\",DATUM[\"D_{datum}\",SPHEROID[\"{datum}\",{a:?},{rf:?}]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]]"
                );
                (g, of(8802)?, of(8805)?, of(8806)?, of(8807)?, of(8801)?)
            }
            Kind::Library(_) => return None,
        };
        Some(format!(
            "PROJCS[\"{name}\",{geographic},PROJECTION[\"Transverse_Mercator\"],PARAMETER[\"False_Easting\",{east:?}],PARAMETER[\"False_Northing\",{north:?}],PARAMETER[\"Central_Meridian\",{lon:?}],PARAMETER[\"Scale_Factor\",{scale:?}],PARAMETER[\"Latitude_Of_Origin\",{lat:?}],UNIT[\"Meter\",1.0],AUTHORITY[\"EPSG\",\"{code}\"]]"
        ))
    }
}

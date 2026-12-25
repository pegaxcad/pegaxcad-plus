//! Ölçme ve koordinat araçlarının hesabı: uzaklık, alan (düzlem ve elipsoit), semt, açı, nokta bilgisi, nesne listesi,
//! aplikasyon listesi, nokta dönüşümü.

use crate::exchange::{sight, system};
use crate::task::{value, TaskError};
use crate::Work;
use pegax_edit::prims::{self, El, Prim, P2};
use pegax_edit::{plain_text, to_track, type_of, Smooth, Track};
use pegax_geom::math::{atan2, hypot, to_degrees};
use pegax_model::Kind;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    /// köşeler: x, y, sonraki kenarın kabarıklığı
    #[serde(default)]
    pub ring: Vec<[f64; 3]>,
    /// çizimdeki kapalı nesneler
    #[serde(default)]
    pub ids: Vec<u32>,
    /// çıkarılır (delik)
    #[serde(default)]
    pub minus: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Job {
    /// Kırık çizgi boyunca: kotu verilmeyen nokta yüzeyden alınır.
    Path {
        points: Vec<(f64, f64, Option<f64>)>,
    },
    Area {
        parts: Vec<Part>,
        crs: i32,
    },
    /// Yerin koordinatı, yüzey kotu, coğrafi konumu, ölçeği ve en yakın adlı nokta.
    At {
        at: P2,
        crs: i32,
        visible: Vec<bool>,
    },
    /// Hızlı ölç: imlecin çevresindeki çizgilere dört yönde ve dik uzaklık, içinde durulan kapalı alan.
    Around {
        at: P2,
        reach: f64,
        visible: Vec<bool>,
    },
    /// Nesnelerin geometri dökümü.
    List {
        ids: Vec<u32>,
        limit: usize,
    },
    /// `P12` ve `P47` arası.
    Inverse {
        from: String,
        to: String,
    },
    /// Durulan noktadan aplikasyon: adlar çizimden bulunur. Nokta verilmezse `ids`, o da boşsa görünen bütün noktalar.
    Stakeout {
        station: String,
        back: Option<String>,
        ids: Vec<u32>,
        visible: Vec<bool>,
    },
    /// Liste dönüşümü: her satır ad, iki koordinat (coğrafide enlem, boylam) ve kot. `geoid`: 1 elipsoitten ortometriğe, −1 tersi.
    Convert {
        points: Vec<(String, f64, f64, Option<f64>)>,
        from: i32,
        to: i32,
        shifts: Vec<i32>,
        geoid: i32,
    },
    /// Sistemin datumu için seçilebilen parametre setleri ve kütüphanenin seçimi.
    Shifts {
        crs: i32,
    },
    /// Bütün çizimi başka sisteme geçirir (dilim değişimi dahil), tek adım.
    Move {
        from: i32,
        to: i32,
        shifts: Vec<i32>,
    },
}

/// Hızlı ölçte bakılan en çok nesne.
const AROUND: usize = 2000;

/// Semt (grad, kuzeyden saat yönünde) ve yatay uzaklık.
pub fn bearing(a: P2, b: P2) -> (f64, f64) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    ((to_degrees(atan2(dx, dy)) / 0.9).rem_euclid(400.0), hypot(dx, dy))
}

/// Halkanın düzlem alanı ve çevresi; yaylar tamdır.
fn plane(t: &Track) -> (f64, f64) {
    (t.area(), t.length())
}
/// Alanın elipsoitteki karşılığı: yaylar kirişle bölünür, aradaki fark yayın kendi alanı kadar düzlemden eklenir.
fn curved(t: &Track, c: &pegax_crs::Crs) -> Option<f64> {
    let mut ring: Vec<P2> = vec![];
    for e in &t.els {
        let n = if matches!(e, El::Arc(_)) { 64 } else { 1 };
        ring.extend((0..n).map(|k| e.at(k as f64 / n as f64)));
    }
    let o = ring[0];
    let s = |(p, q): (&P2, &P2)| (p[0] - o[0]) * (q[1] - o[1]) - (q[0] - o[0]) * (p[1] - o[1]);
    let flat = ring.iter().zip(ring.iter().cycle().skip(1)).map(s).sum::<f64>() / 2.0;
    let e = c.ellipsoid_area(&ring)?;
    // kiriş ile yay arasındaki küçük alan aynı ölçekle büyür
    Some(if flat == 0.0 { 0.0 } else { t.area() * (e / flat) })
}

#[derive(Serialize)]
struct Converted {
    name: String,
    at: P2,
    z: Option<f64>,
    /// noktadaki izdüşüm ölçeği ve kot dahil arazi → çizim düzeltmesi, ppm
    scale: Option<f64>,
    ground: Option<f64>,
    inside: bool,
}

impl Work {
    pub(crate) fn measure(&self, job: Job) -> Result<Value, TaskError> {
        match job {
            Job::Path { points } => {
                let at: Vec<P2> = points.iter().map(|p| [p.0, p.1]).collect();
                let own = self.terrain().heights(&at);
                let z: Vec<Option<f64>> = points.iter().zip(own).map(|(p, s)| p.2.or(s)).collect();
                let mut legs = vec![];
                let (mut flat, mut slope) = (0.0, Some(0.0));
                for k in 1..at.len() {
                    let (g, d) = bearing(at[k - 1], at[k]);
                    let dz = z[k].zip(z[k - 1]).map(|(b, a)| b - a);
                    let s = dz.map(|dz| hypot(d, dz));
                    flat += d;
                    slope = slope.zip(s).map(|(a, b)| a + b);
                    legs.push(
                        json!({ "flat": d, "slope": s, "de": at[k][0] - at[k - 1][0], "dn": at[k][1] - at[k - 1][1], "dz": dz, "azimuth": g,
                        "grade": dz.filter(|_| d > 0.0).map(|dz| dz / d * 100.0) }),
                    );
                }
                Ok(json!({ "legs": legs, "flat": flat, "slope": slope }))
            }
            Job::Area { parts, crs } => {
                let c = if crs == 0 { None } else { Some(system(crs, &[])?) };
                let (mut area, mut round, mut ellipsoid) = (0.0, 0.0, c.as_ref().map(|_| 0.0));
                let mut count = 0;
                for p in &parts {
                    let mut tracks = vec![];
                    if p.ring.len() > 2 {
                        let v: Vec<[f64; 4]> = p.ring.iter().map(|v| [v[0], v[1], 0.0, v[2]]).collect();
                        tracks.extend(pegax_edit::path(&v, true).and_then(|e| to_track(&e)));
                    }
                    for i in &p.ids {
                        let e = self.editor().entity(*i)?;
                        tracks.push(closed(&e).ok_or(TaskError::new("measure_open", ""))?);
                    }
                    for t in tracks {
                        let (a, l) = plane(&t);
                        let k = if p.minus { -1.0 } else { 1.0 };
                        area += k * a.abs();
                        round += l;
                        ellipsoid = ellipsoid.zip(c.as_ref().and_then(|c| curved(&t, c))).map(|(s, e)| s + k * e.abs());
                        count += 1;
                    }
                }
                Ok(json!({ "area": area, "perimeter": round, "ellipsoid": ellipsoid, "count": count }))
            }
            Job::At { at, crs, visible } => {
                let z = self.terrain().heights(&[at])[0];
                let c = if crs == 0 { None } else { Some(system(crs, &[])?) };
                let geo = c.as_ref().map(|c| c.inverse(at[0], at[1])).filter(|g| g[0].is_finite() && g[1].is_finite());
                let far = |p: &pegax_survey::Listed| hypot(p.at[0] - at[0], p.at[1] - at[1]);
                let near = self.listed(&visible).into_iter().filter(|p| !p.name.is_empty()).min_by(|a, b| far(a).total_cmp(&far(b)));
                let near = near.map(|p| json!({ "name": p.name, "at": p.at, "z": p.z, "distance": far(&p) }));
                let scale = c.as_ref().and_then(|c| c.point_scale(at));
                Ok(json!({ "z": z, "geo": geo, "near": near, "scale": scale }))
            }
            Job::Around { at, reach, visible } => {
                let good = at.iter().all(|v| v.is_finite()) && reach.is_finite() && reach > 0.0;
                if !good {
                    return Err(TaskError::new("invalid", ""));
                }
                let mut e = self.editor();
                let found = e.window([at[0] - reach, at[1] - reach], [at[0] + reach, at[1] + reach], true, &visible);
                let rays =
                    [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]].map(|u| El::Seg(at, [at[0] + u[0] * reach, at[1] + u[1] * reach]));
                let mut hits: [Option<f64>; 4] = [None; 4];
                let mut near: Option<(f64, P2, f64)> = None;
                for i in found.into_iter().take(AROUND) {
                    for p in prims::of(e.doc(), i as usize) {
                        let Prim::Curve { el, .. } = p else { continue };
                        for (r, h) in rays.iter().zip(&mut hits) {
                            // `meets` taşıyan doğruları keser: kesişim çizginin kendisinde olmalı
                            let on = |v: &f64| (-1e-9..=1.0 + 1e-9).contains(v);
                            for (t, _) in r.meets(&el).into_iter().filter(|(t, s)| on(t) && on(s)) {
                                let d = t * reach;
                                if d > 1e-9 && h.is_none_or(|h| d < h) {
                                    *h = Some(d);
                                }
                            }
                        }
                        let q = el.at(el.nearest(at));
                        let d = hypot(q[0] - at[0], q[1] - at[1]);
                        if d <= reach && near.is_none_or(|n| d < n.0) {
                            near = Some((d, q, el.length()));
                        }
                    }
                }
                let area = e.around(at, &visible).and_then(|i| e.entity(i).ok()).and_then(|x| closed(&x)).map(|t| t.area().abs());
                Ok(json!({ "sides": hits, "near": near.map(|n| json!({ "distance": n.0, "at": n.1, "length": n.2 })), "area": area }))
            }
            Job::List { ids, limit } => {
                let e = self.editor();
                let mut out = vec![];
                for i in ids.iter().take(limit) {
                    let x = e.entity(*i)?;
                    let r = e.doc().entities.get(*i as usize);
                    let t = closed(&x).or_else(|| to_track(&x));
                    let points: Vec<[f64; 3]> = match &t {
                        Some(t) => {
                            let ends = t.els.iter().zip(&t.z).map(|(e, z)| (e.at(0.0), *z));
                            let last = t.els.last().filter(|_| !t.closed).map(|e| (e.at(1.0), t.z[t.z.len() - 1]));
                            ends.chain(last).map(|(p, z)| [p[0], p[1], z]).collect()
                        }
                        None if x.f.len() >= 3 && x.kind != Kind::Hatch => vec![[x.f[0], x.f[1], x.f[2]]],
                        None => vec![],
                    };
                    let points: Vec<Value> = points.iter().map(|p| json!([p[0], p[1], Some(p[2]).filter(|z| z.is_finite())])).collect();
                    out.push(json!({
                        "type": type_of(&r), "layer": x.layer, "points": points, "text": plain_text(&r).filter(|_| matches!(x.kind, Kind::Text | Kind::MText)),
                        "name": x.s.first().cloned().flatten().filter(|_| matches!(x.kind, Kind::Point | Kind::Insert)),
                        "length": t.as_ref().map(Track::length), "area": t.as_ref().filter(|t| t.closed).map(|t| t.area().abs()), "data": x.data,
                    }));
                }
                Ok(json!(out))
            }
            Job::Inverse { from, to } => {
                let [a, b] = [self.named(&from)?, self.named(&to)?];
                let (g, d) = bearing(a.1, b.1);
                let dz = a.2.zip(b.2).map(|(p, q)| q - p);
                Ok(json!({ "from": a.0, "to": b.0, "azimuth": g, "distance": d, "dz": dz, "slope": dz.map(|z| hypot(d, z)),
                    "de": b.1[0] - a.1[0], "dn": b.1[1] - a.1[1], "at": [a.1, b.1] }))
            }
            Job::Stakeout { station, back, ids, visible } => {
                let s = self.named(&station)?;
                let b = back.filter(|b| !b.trim().is_empty()).map(|b| self.named(&b)).transpose()?;
                let mut list = self.listed(&visible);
                if !ids.is_empty() {
                    let e = self.editor();
                    let wanted: Vec<P2> =
                        ids.iter().filter_map(|i| e.entity(*i).ok()).filter(|e| e.kind == Kind::Point).map(|e| [e.f[0], e.f[1]]).collect();
                    drop(e);
                    list.retain(|p| wanted.contains(&p.at));
                }
                list.retain(|p| p.at != s.1 && b.as_ref().is_none_or(|b| p.at != b.1));
                if list.is_empty() {
                    return Err(TaskError::new("survey_points", ""));
                }
                let row = |p: &pegax_survey::Listed| {
                    let (azimuth, distance, angle) = sight(s.1, b.as_ref().map(|b| b.1), p.at);
                    json!({ "name": p.name, "code": p.code, "at": p.at, "z": p.z, "azimuth": azimuth, "distance": distance, "angle": angle })
                };
                let place = |p: &(String, P2, Option<f64>)| json!({ "name": p.0, "at": p.1, "z": p.2 });
                Ok(json!({ "station": place(&s), "back": b.as_ref().map(place), "rows": list.iter().map(row).collect::<Vec<_>>() }))
            }
            Job::Convert { points, from, to, shifts, geoid } => {
                const GEO: i32 = 4326;
                let of = |e: i32| if e == GEO { Ok(None) } else { system(e, &shifts).map(Some) };
                let (a, b) = (of(from)?, of(to)?);
                let one = |(name, x, y, z): (String, f64, f64, Option<f64>)| {
                    let g = a.as_ref().map_or([x, y], |c| c.inverse(x, y));
                    let at = match (&a, &b) {
                        (_, None) => g,
                        (Some(a), Some(b)) if a.epsg == b.epsg => [x, y],
                        (_, Some(b)) => b.forward(g[0], g[1]),
                    };
                    let n = pegax_geoid::undulation(g[0], g[1]).map(|u| u.0);
                    let z = if geoid == 0 { z } else { z.zip(n).map(|(z, n)| z - f64::from(geoid.signum()) * n) };
                    let c = b.as_ref().or(a.as_ref());
                    let p = if b.is_some() { at } else { [x, y] };
                    let inside = at.iter().all(|v| v.is_finite()) && c.is_none_or(|c| c.contains(g[0], g[1]));
                    Converted {
                        name,
                        at,
                        z,
                        scale: c.filter(|_| inside).and_then(|c| c.point_scale(p)),
                        ground: c.filter(|_| inside).and_then(|c| crate::survey::grid_scale(c, p, z.unwrap_or(0.0))),
                        inside,
                    }
                };
                let list: Vec<Converted> = points.into_iter().map(one).collect();
                let accuracy: Vec<f64> = [&a, &b].into_iter().flatten().filter_map(|c| c.shift()).map(|h| h.accuracy).collect();
                let same = a.as_ref().and_then(|c| c.def()).map(|d| &d.datum) == b.as_ref().and_then(|c| c.def()).map(|d| &d.datum);
                // aynı datumda iki dönüşüm birbirini götürür
                let accuracy = if same || accuracy.is_empty() { None } else { Some(accuracy.iter().map(|a| a * a).sum::<f64>().sqrt()) };
                Ok(json!({ "points": list, "accuracy": accuracy }))
            }
            Job::Shifts { crs } => {
                let c = system(crs, &[])?;
                let own = c.shift().cloned();
                let row = |s: &&pegax_crs::datum::Set| {
                    json!({ "code": s.code, "name": s.name, "area": s.area, "accuracy": Some(s.shift.accuracy).filter(|a| *a >= 0.0),
                        "seven": s.shift.r != [0.0; 3] || s.shift.ds != 0.0, "t": s.shift.t, "r": s.shift.r, "ds": s.shift.ds, "frame": s.shift.frame,
                        "chosen": own.as_ref() == Some(&s.shift) })
                };
                let datum = c.def().map(|d| d.datum.clone());
                Ok(
                    json!({ "datum": datum, "accuracy": own.as_ref().map(|h| h.accuracy), "sets": c.shifts().iter().map(row).collect::<Vec<_>>() }),
                )
            }
            Job::Move { from, to, shifts } => {
                let (a, b) = (system(from, &shifts)?, system(to, &shifts)?);
                let mut e = self.editor();
                let ids = e.on_layers(&[]);
                let mut lost = 0;
                let done = e.edit(&ids, |x| {
                    let ok = pegax_edit::reproject(x, &|p| a.transform(&b, p[0], p[1]));
                    lost += usize::from(!ok);
                    ok
                })?;
                value(json!({ "added": done.len(), "lost": lost }))
            }
        }
    }
    /// Adı verilen nokta: son çizileni, adı yazılmamışsa yanındaki yazıdan.
    fn named(&self, name: &str) -> Result<(String, P2, Option<f64>), TaskError> {
        let mut e = self.editor();
        let id = e.point_named(name).ok_or_else(|| TaskError::new("measure_name", name.trim()))?;
        let x = e.entity(id)?;
        Ok((name.trim().to_owned(), [x.f[0], x.f[1]], Some(x.f[2]).filter(|z| z.is_finite())))
    }
}

/// Kapalı nesnenin sınırı: çoklu çizgi, daire, kapalı eğri ve elips, tarama.
fn closed(e: &pegax_model::Entity) -> Option<Track> {
    if let Some(t) = to_track(e) {
        // uçları çakışan çizgi de alandır
        let shut = t.closed || t.els.len() > 2 && t.els[0].at(0.0) == t.els[t.els.len() - 1].at(1.0);
        return shut.then_some(Track { closed: true, ..t });
    }
    let ring: Vec<P2> = match e.kind {
        Kind::Ellipse | Kind::Spline => {
            let s = Smooth::of(e).filter(Smooth::closed)?;
            s.samples(0.001).into_iter().map(|p| p.1).collect()
        }
        Kind::Hatch => e.hatch.as_ref()?.loops.first()?.as_chunks::<2>().0.iter().map(|p| [p[0], p[1]]).collect(),
        _ => return None,
    };
    let v: Vec<[f64; 4]> = ring.iter().map(|p| [p[0], p[1], 0.0, 0.0]).collect();
    to_track(&pegax_edit::path(&v, true)?)
}

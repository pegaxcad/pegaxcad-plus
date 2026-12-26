//! Rust çıktısının kanonik biçimi. Alanlar ve sıra `referans/src/Referans.kt` ile birebir aynı olmalı
//! (açıklama: docs/kanonik-json.md).

use crate::compare::Compare;
use pegax_model::document::Kind;
use pegax_model::drawing::{Bounds, Runs};
use pegax_model::{Document, Drawing, EntRef, EntityTable, NameId};
use std::io::Read;

pub fn compare<R: Read>(c: &mut Compare<R>, name: &str, doc: &Document, dr: &Drawing) {
    c.obj(None, |c| {
        c.str(Some("bicim"), Some("pegax-kanonik"));
        c.int(Some("surum"), 1);
        c.str(Some("dosya"), Some(name));
        c.obj(Some("belge"), |c| {
            c.arr(Some("nesneler"), |c| entities(c, doc, &doc.entities, 0..doc.entities.len(), true));
            c.arr(Some("bloklar"), |c| {
                for b in doc.blocks() {
                    c.obj(None, |c| {
                        c.str(Some("ad"), Some(&b.name));
                        c.nums(Some("taban"), b.base);
                        let r = b.entities.start as usize..b.entities.end as usize;
                        c.arr(Some("nesneler"), |c| entities(c, doc, &doc.block_entities, r, false));
                    });
                }
            });
        });
        c.obj(Some("cizim"), |c| drawing(c, dr));
    });
}

fn entities<R: Read>(c: &mut Compare<R>, doc: &Document, t: &EntityTable, r: std::ops::Range<usize>, index: bool) {
    for i in r {
        let e = t.get(i);
        c.obj(None, |c| {
            if index {
                c.int(Some("sira"), e.source());
            }
            entity(c, doc, &e);
        });
    }
}

fn entity<R: Read>(c: &mut Compare<R>, doc: &Document, e: &EntRef) {
    let (f, i) = (e.f(), e.ints());
    c.str(Some("tur"), Some(e.type_name()));
    c.str(Some("katman"), doc.name(e.layer()));
    if e.color() != 256 {
        c.int(Some("renk"), e.color());
    }
    if let Some(v) = e.true_color() {
        c.int(Some("gercekRenk"), v);
    }
    if e.linetype() != NameId::NONE {
        c.str(Some("cizgiTipi"), doc.name(e.linetype()).map(str::to_uppercase).as_deref());
    }
    if e.linetype_scale() != 1.0 {
        c.num(Some("cizgiOlcegi"), e.linetype_scale());
    }
    if let Some(v) = e.lineweight() {
        c.int(Some("kalinlik"), v);
    }
    if e.is_paper() {
        c.bool(Some("kagit"), true);
    }
    if e.is_hidden() {
        c.bool(Some("gizli"), true);
    }
    if let Some((n, _)) = e.normal() {
        c.nums(Some("normal"), n);
    }
    let n = Some("n");
    let it = |v: &[f64]| v.to_vec();
    match e.kind() {
        Kind::Line | Kind::Circle | Kind::Arc | Kind::Solid | Kind::Trace | Kind::Ellipse | Kind::Leader | Kind::Ole2Frame => {
            c.nums(n, it(f))
        }
        Kind::LwPolyline => {
            c.int(Some("bayrak"), i[0]);
            c.num(Some("kot"), f[0]);
            c.nums(n, it(&f[1..]));
        }
        Kind::Polyline => {
            let nv = f.len() / 4;
            c.int(Some("bayrak"), i[0]);
            c.ints(Some("ag"), [i[1], i[2]]);
            c.nums(n, it(f));
            c.ints(Some("koseBayrak"), i[3..3 + nv].to_vec());
            if i[0] & 64 != 0 {
                c.ints(Some("yuz"), i[3 + nv..].to_vec());
            }
        }
        Kind::Point => {
            c.nums(n, it(f));
            c.str(Some("ad"), e.str(0));
            c.str(Some("kod"), e.str(1));
        }
        Kind::Face3d => {
            c.nums(n, it(f));
            c.int(Some("bayrak"), i[0]);
        }
        Kind::Text | Kind::Attrib | Kind::MText => {
            c.nums(n, it(f));
            c.ints(Some("hiza"), i[..if e.kind() == Kind::MText { 2 } else { 3 }].to_vec());
            c.str(Some("yazi"), e.str(0));
        }
        Kind::Insert => {
            c.str(Some("blok"), e.str(0));
            c.nums(n, it(f));
            c.ints(Some("dizi"), i.to_vec());
        }
        Kind::Dimension => c.str(Some("blok"), e.str(0)),
        Kind::Spline => {
            let (ctl, rest) = f.split_at(i[1] as usize);
            let fit = &rest[..i[2] as usize];
            c.int(Some("bayrak"), i[0]);
            c.nums(Some("kontrol"), it(ctl));
            c.nums(Some("gecis"), it(fit));
        }
        Kind::Hatch => {
            c.num(Some("kot"), f[0]);
            let Some(h) = e.hatch() else { return c.null(Some("tarama")) };
            c.obj(Some("tarama"), |c| {
                c.bool(Some("dolu"), h.solid);
                if let Some(g) = h.grad_color {
                    c.int(Some("gecisRengi"), g);
                }
                c.ints(Some("donguBayrak"), h.loop_flags.iter().copied());
                c.arr(Some("donguler"), |c| h.loops.iter().for_each(|p| c.nums(None, it(p))));
                c.arr(Some("desen"), |c| h.lines.iter().for_each(|p| c.nums(None, it(p))));
            });
        }
        Kind::Other | Kind::Ray | Kind::Attdef => {}
    }
}

fn runs<R: Read>(c: &mut Compare<R>, k: &'static str, r: &Runs) {
    c.obj(Some(k), |c| {
        c.ints(Some("bas"), r.start.iter().copied());
        c.ints(Some("deger"), r.value.iter().copied());
        c.int(Some("adet"), r.len);
    });
}

fn bbox<R: Read>(c: &mut Compare<R>, k: &'static str, b: &Bounds) {
    c.nums(Some(k), [b.min[0], b.min[1], b.max[0], b.max[1]]);
}

fn drawing<R: Read>(c: &mut Compare<R>, d: &Drawing) {
    let f = |v: f32| v as f64;
    c.nums(Some("baslangic"), d.origin);
    bbox(c, "sinir", &d.bounds);
    bbox(c, "gorunumKutusu", &d.view_box());
    c.int(Some("nesneSayisi"), d.entity_count);
    c.arr(Some("katmanlar"), |c| {
        for l in &d.layers {
            c.obj(None, |c| {
                c.str(Some("ad"), Some(&l.name));
                c.int(Some("renk"), l.color);
                c.bool(Some("gorunur"), l.visible);
                c.int(Some("adet"), l.count);
                c.int(Some("kalinlik"), l.lineweight);
            });
        }
    });
    c.arr(Some("kovalar"), |c| {
        for b in &d.buckets {
            c.obj(None, |c| {
                c.int(Some("katman"), b.layer);
                c.int(Some("renk"), b.color);
                c.int(Some("kalinlik"), b.lineweight);
                c.int(Some("ilk"), b.first);
                c.nums(Some("parcalar"), b.segs.iter().flatten().map(|v| f(*v)));
                c.ints(Some("koseBayrak"), b.flags.iter().copied());
                runs(c, "blok", &b.group);
                runs(c, "nesne", &b.source);
                c.ints(Some("hucreBas"), b.chunks.iter().map(|x| x.start));
                c.ints(Some("hucreAdet"), b.chunks.iter().map(|x| x.count));
                c.nums(Some("hucreKutu"), b.chunks.iter().flat_map(|x| x.bbox).map(f));
            });
        }
    });
    c.arr(Some("yazilar"), |c| {
        for t in &d.texts {
            c.obj(None, |c| {
                c.nums(
                    Some("n"),
                    [t.x, t.y, t.height, t.rot_deg, t.width_factor, t.oblique_deg, t.wrap_width, t.line_spacing, t.fit_width],
                );
                c.str(Some("yazi"), Some(&t.text));
                c.int(Some("renk"), t.color);
                c.int(Some("katman"), t.layer);
                c.int(Some("yatay"), t.h_align);
                c.int(Some("dusey"), t.v_align);
                c.bool(Some("mtext"), t.mtext);
                c.bool(Some("serif"), t.serif);
                c.int(Some("nesne"), t.source);
                for (k, v) in [("ilkSatir", &t.para_first), ("solGirinti", &t.para_left)] {
                    if let Some(v) = v {
                        c.nums(Some(k), v.clone());
                    }
                }
                if let Some(v) = &t.para_align {
                    c.ints(Some("paraHiza"), v.clone());
                }
                if let Some(v) = &t.para_height {
                    c.nums(Some("paraYukseklik"), v.clone());
                }
                if let Some(v) = &t.para_color {
                    c.ints(Some("paraRenk"), v.clone());
                }
            });
        }
    });
    c.obj(Some("noktalar"), |c| {
        let p = &d.points;
        c.nums(Some("xy"), p.xy.iter().flatten().copied());
        c.ints(Some("katman"), p.layer.iter().copied());
        c.nums(Some("z"), p.z.iter().map(|v| f(*v)));
        c.arr(Some("ad"), |c| p.name.iter().for_each(|s| c.str(None, s.as_deref())));
        c.arr(Some("kod"), |c| p.code.iter().for_each(|s| c.str(None, s.as_deref())));
    });
    c.obj(Some("merkezler"), |c| {
        c.nums(Some("xy"), d.centers.iter().flatten().copied());
        c.ints(Some("katman"), d.center_layers.iter().copied());
    });
    c.arr(Some("dolgular"), |c| {
        for x in &d.fills {
            c.obj(None, |c| {
                c.int(Some("katman"), x.layer);
                c.int(Some("renk"), x.color);
                c.bool(Some("dolu"), x.solid);
                c.bool(Some("kalici"), x.keep);
                c.nums(Some("ucgenler"), x.tris.iter().flatten().map(|v| f(*v)));
                runs(c, "nesne", &x.source);
            });
        }
    });
    c.arr(Some("blokYerlesimleri"), |c| {
        for b in &d.block_refs {
            c.obj(None, |c| {
                c.str(Some("ad"), Some(&b.name));
                c.int(Some("katman"), b.layer);
                c.bool(Some("kirpik"), b.clipped);
                c.int(Some("parca"), b.segs);
                c.nums(Some("n"), [b.x, b.y, b.rot_deg, b.sx, b.sy]);
                bbox(c, "kutu", &b.bbox);
            });
        }
    });
    let Some(t) = &d.tin else { return c.null(Some("ucgenModel")) };
    c.obj(Some("ucgenModel"), |c| {
        c.nums(Some("baslangic"), t.origin);
        for (k, v) in [("x", &t.x), ("y", &t.y), ("z", &t.z)] {
            c.nums(Some(k), v.iter().copied());
        }
        c.ints(Some("ucgen"), t.tri.iter().copied());
        c.ints(Some("katman"), t.tri_layer.iter().copied());
    });
}

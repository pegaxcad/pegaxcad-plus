//! Netcad NCZ okuma ve yazma — Aşama 5. Şartname: `kaynak/kotlin/NczReader.kt`.
//!
//! Saha bulgusu (korunacak): Netcad, Z değerini **float32'ye yuvarlanmış double** olarak bekler; yazarken
//! `z as f32 as f64` kullanılmalı.

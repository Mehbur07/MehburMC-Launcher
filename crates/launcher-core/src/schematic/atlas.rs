//! Doku atlası: önizlemede kullanılan bütün dokular tek bir PNG'de.
//! Her dokunun çevresine 1 piksellik kenar kopyası konur (kenar taşmasın).

use std::collections::HashMap;

use image::RgbaImage;

use super::model::MISSING;

/// Atlasın en büyük kenarı.
pub const MAX_SIDE: u32 = 4096;
const PAD: u32 = 1;

/// Atlas PNG'si + her doku için UV dikdörtgeni (`u0, v0, u1, v1`, `v` yukarıdan).
pub struct Atlas {
    pub png: Vec<u8>,
    pub rects: HashMap<String, [f32; 4]>,
}

/// Dokuları raf (shelf) yöntemiyle yerleştirir; 4096'ya sığmazsa hepsini
/// yarıya küçültüp yeniden dener.
pub fn build_atlas(mut textures: Vec<(String, RgbaImage)>) -> Atlas {
    if !textures.iter().any(|(k, _)| k == MISSING) {
        textures.push((
            MISSING.to_owned(),
            RgbaImage::from_pixel(16, 16, image::Rgba([0x8a, 0x8a, 0x8a, 255])),
        ));
    }
    textures
        .sort_by(|a, b| (b.1.height(), b.1.width(), &a.0).cmp(&(a.1.height(), a.1.width(), &b.0)));
    let mut div = 1;
    loop {
        let sizes: Vec<(u32, u32)> = textures
            .iter()
            .map(|(_, i)| ((i.width() / div).max(1), (i.height() / div).max(1)))
            .collect();
        let mut side = 256;
        while side <= MAX_SIDE {
            if let Some(spots) = pack(&sizes, side) {
                return render(&textures, &sizes, &spots, side);
            }
            side *= 2;
        }
        div *= 2;
    }
}

/// Her doku için sol üst köşe (kenar payı dahil); sığmazsa `None`.
fn pack(sizes: &[(u32, u32)], side: u32) -> Option<Vec<(u32, u32)>> {
    let (mut x, mut y, mut row) = (0, 0, 0);
    let mut spots = Vec::with_capacity(sizes.len());
    for &(w, h) in sizes {
        let (pw, ph) = (w + 2 * PAD, h + 2 * PAD);
        if pw > side {
            return None;
        }
        if x + pw > side {
            x = 0;
            y += row;
            row = 0;
        }
        if y + ph > side {
            return None;
        }
        spots.push((x, y));
        x += pw;
        row = row.max(ph);
    }
    Some(spots)
}

fn render(
    textures: &[(String, RgbaImage)],
    sizes: &[(u32, u32)],
    spots: &[(u32, u32)],
    side: u32,
) -> Atlas {
    let mut atlas = RgbaImage::new(side, side);
    let mut rects = HashMap::with_capacity(textures.len());
    for (((name, img), &(w, h)), &(x, y)) in textures.iter().zip(sizes).zip(spots) {
        let img = if (w, h) == img.dimensions() {
            img.clone()
        } else {
            image::imageops::resize(img, w, h, image::imageops::FilterType::Nearest)
        };
        // Kenar payı: en yakın kenar pikseli kopyalanır.
        for py in 0..h + 2 * PAD {
            for px in 0..w + 2 * PAD {
                let sx = px.saturating_sub(PAD).min(w - 1);
                let sy = py.saturating_sub(PAD).min(h - 1);
                atlas.put_pixel(x + px, y + py, *img.get_pixel(sx, sy));
            }
        }
        let s = side as f32;
        rects.insert(
            name.clone(),
            [
                (x + PAD) as f32 / s,
                (y + PAD) as f32 / s,
                (x + PAD + w) as f32 / s,
                (y + PAD + h) as f32 / s,
            ],
        );
    }
    let mut png = Vec::new();
    // Bellekte PNG yazmak yalnız bellek yetmezse başarısız olur.
    let _ = atlas.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png);
    Atlas { png, rects }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn img(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_pixel(w, h, image::Rgba([1, 2, 3, 255]))
    }

    #[test]
    fn atlas_has_rect_for_every_texture() {
        let a = build_atlas(vec![
            ("minecraft:block/stone".into(), img(16, 16)),
            ("minecraft:block/dirt".into(), img(16, 16)),
            ("big:block/x".into(), img(32, 32)),
        ]);
        for k in [
            "minecraft:block/stone",
            "minecraft:block/dirt",
            "big:block/x",
            MISSING,
        ] {
            let r = a.rects[k];
            assert!(r[0] < r[2] && r[1] < r[3], "{k}: {r:?}");
            assert!(r.iter().all(|v| (0.0..=1.0).contains(v)));
        }
        let decoded = image::load_from_memory(&a.png).unwrap();
        assert!(decoded.width().is_power_of_two());
    }

    #[test]
    fn rects_do_not_overlap() {
        let a = build_atlas((0..40).map(|i| (format!("t{i}"), img(16, 16))).collect());
        let rects: Vec<_> = a.rects.values().collect();
        for (i, r) in rects.iter().enumerate() {
            for s in &rects[i + 1..] {
                let apart = r[2] <= s[0] || s[2] <= r[0] || r[3] <= s[1] || s[3] <= r[1];
                assert!(apart, "{r:?} {s:?}");
            }
        }
    }

    #[test]
    fn atlas_never_exceeds_4096() {
        let a = build_atlas(
            (0..80)
                .map(|i| (format!("t{i}"), img(1024, 1024)))
                .collect(),
        );
        let decoded = image::load_from_memory(&a.png).unwrap();
        assert!(decoded.width() <= MAX_SIDE && decoded.height() <= MAX_SIDE);
        assert_eq!(a.rects.len(), 81);
    }
}

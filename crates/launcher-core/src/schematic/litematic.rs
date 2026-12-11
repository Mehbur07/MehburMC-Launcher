//! `.litematic` okuyucu: gzip'li NBT → bölgeler + palet + hücreler.
//! Dosya güvenilmeyen veri sayılır: her uzunluk ve sınır denetlenir, panic yok.

use std::io::Read;
use std::path::Path;

use super::{BlockState, MAX_CELLS, MAX_FILE_BYTES, MAX_NBT_BYTES};
use crate::error::{CoreError, Result};
use crate::servers::nbt::{self, Tag};

/// Şematiğin üst bilgisi (listede gösterilen kısım).
#[derive(Debug, Clone, PartialEq)]
pub struct LitematicMeta {
    pub name: String,
    pub author: String,
    pub description: String,
    pub created_ms: i64,
    pub modified_ms: i64,
    pub enclosing: [u32; 3],
    pub total_blocks: u64,
    pub region_count: u32,
    /// (genişlik, yükseklik, ARGB pikseller) — Litematica kaydettiyse.
    pub preview_argb: Option<(u32, u32, Vec<u32>)>,
}

/// Bir bölge: en küçük köşesi, boyutu, paleti ve hücreleri.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub name: String,
    pub min: [i32; 3],
    pub size: [u32; 3],
    pub palette: Vec<BlockState>,
    /// `cells[y*sx*sz + z*sx + x]` = palet indeksi.
    pub cells: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Litematic {
    pub meta: LitematicMeta,
    pub regions: Vec<Region>,
}

/// Desteklenen en eski Litematica biçimi (blok adlarıyla palet).
const MIN_VERSION: i32 = 4;
/// Bir bölgenin bir eksendeki en büyük boyu.
const MAX_AXIS: u32 = 1 << 20;

/// Yalnız üst bilgi (bölgeler doğrulanmaz, hücreler açılmaz).
pub fn parse_meta(bytes: &[u8]) -> std::result::Result<LitematicMeta, String> {
    let root = decode(bytes)?;
    meta(&root)
}

/// Bütün dosya: üst bilgi + bölgeler.
pub fn parse(bytes: &[u8]) -> std::result::Result<Litematic, String> {
    let root = decode(bytes)?;
    let meta = meta(&root)?;
    let Some(Tag::Compound(regs)) = root.get("Regions") else {
        return Err("Regions missing".into());
    };
    let mut total: u64 = 0;
    let mut regions = Vec::with_capacity(regs.len());
    for (name, tag) in regs {
        let region = region(name, tag, &mut total)?;
        regions.push(region);
    }
    Ok(Litematic { meta, regions })
}

/// Diskten okur (64 MB sınırı).
pub fn read_file(path: &Path) -> Result<Litematic> {
    let bytes = read_bytes(path)?;
    parse(&bytes).map_err(|reason| invalid(path, reason))
}

/// Diskten yalnız üst bilgiyi okur.
pub fn read_meta_file(path: &Path) -> Result<LitematicMeta> {
    let bytes = read_bytes(path)?;
    parse_meta(&bytes).map_err(|reason| invalid(path, reason))
}

fn invalid(path: &Path, reason: String) -> CoreError {
    CoreError::SchematicInvalid {
        path: path.to_path_buf(),
        reason,
    }
}

fn read_bytes(path: &Path) -> Result<Vec<u8>> {
    let len = std::fs::metadata(path)
        .map_err(|e| CoreError::io(path, e))?
        .len();
    if len > MAX_FILE_BYTES {
        return Err(CoreError::SchematicTooLarge {
            path: path.to_path_buf(),
        });
    }
    std::fs::read(path).map_err(|e| CoreError::io(path, e))
}

/// gzip açar (512 MB sınırı) ve kök NBT'yi okur.
fn decode(bytes: &[u8]) -> std::result::Result<Tag, String> {
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(bytes)
        .take(MAX_NBT_BYTES + 1)
        .read_to_end(&mut raw)
        .map_err(|e| format!("not a gzip file: {e}"))?;
    if raw.len() as u64 > MAX_NBT_BYTES {
        return Err("schematic data is too large".into());
    }
    let (_, root) = nbt::read(&raw)?;
    let version = int(root.get("Version")).ok_or("Version missing")?;
    if version < MIN_VERSION {
        return Err(format!("unsupported Litematica version {version}"));
    }
    Ok(root)
}

fn int(tag: Option<&Tag>) -> Option<i32> {
    match tag? {
        Tag::Byte(v) => Some(i32::from(*v)),
        Tag::Short(v) => Some(i32::from(*v)),
        Tag::Int(v) => Some(*v),
        _ => None,
    }
}

fn long(tag: Option<&Tag>) -> Option<i64> {
    match tag? {
        Tag::Long(v) => Some(*v),
        other => int(Some(other)).map(i64::from),
    }
}

fn text(tag: Option<&Tag>) -> String {
    tag.and_then(Tag::as_str).unwrap_or_default().to_owned()
}

fn vec3(tag: Option<&Tag>) -> Option<[i32; 3]> {
    let t = tag?;
    Some([int(t.get("x"))?, int(t.get("y"))?, int(t.get("z"))?])
}

fn meta(root: &Tag) -> std::result::Result<LitematicMeta, String> {
    let m = root.get("Metadata").ok_or("Metadata missing")?;
    let enclosing = vec3(m.get("EnclosingSize"))
        .map(|v| v.map(|n| n.unsigned_abs()))
        .unwrap_or_default();
    let preview_argb = match m.get("PreviewImageData") {
        Some(Tag::IntArray(px)) if !px.is_empty() => {
            // Litematica kare resim kaydeder; kare değilse yok sayılır.
            let side = (px.len() as f64).sqrt() as u32;
            (side as usize * side as usize == px.len())
                .then(|| (side, side, px.iter().map(|&p| p as u32).collect()))
        }
        _ => None,
    };
    Ok(LitematicMeta {
        name: text(m.get("Name")),
        author: text(m.get("Author")),
        description: text(m.get("Description")),
        created_ms: long(m.get("TimeCreated")).unwrap_or_default(),
        modified_ms: long(m.get("TimeModified")).unwrap_or_default(),
        enclosing,
        total_blocks: long(m.get("TotalBlocks")).unwrap_or_default().max(0) as u64,
        region_count: int(m.get("RegionCount")).unwrap_or_default().max(0) as u32,
        preview_argb,
    })
}

fn block_state(tag: &Tag) -> std::result::Result<BlockState, String> {
    let name = tag
        .get("Name")
        .and_then(Tag::as_str)
        .ok_or("palette entry without Name")?
        .to_owned();
    let mut props: Vec<(String, String)> = match tag.get("Properties") {
        Some(Tag::Compound(c)) => c
            .iter()
            .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
            .collect(),
        _ => Vec::new(),
    };
    props.sort();
    Ok(BlockState { name, props })
}

fn region(name: &str, tag: &Tag, total: &mut u64) -> std::result::Result<Region, String> {
    let pos = vec3(tag.get("Position")).ok_or("region Position missing")?;
    let raw = vec3(tag.get("Size")).ok_or("region Size missing")?;
    let size = raw.map(|n| n.unsigned_abs());
    // Eksi boyut: bölge Position'dan geriye doğru uzanır.
    let min = [0, 1, 2].map(|i| pos[i] + if raw[i] < 0 { raw[i] + 1 } else { 0 });
    // Taşma olmasın: her eksen ayrı sınırlı, çarpım denetimli.
    if size.iter().any(|&n| n > MAX_AXIS) {
        return Err("schematic is too large".into());
    }
    let volume = size
        .iter()
        .try_fold(1u64, |a, &n| a.checked_mul(u64::from(n)))
        .ok_or("schematic is too large")?;
    *total = total.saturating_add(volume);
    if *total > MAX_CELLS {
        return Err("schematic is too large".into());
    }
    let Some(Tag::List(_, pal)) = tag.get("BlockStatePalette") else {
        return Err("region palette missing".into());
    };
    if pal.is_empty() {
        return Err("region palette is empty".into());
    }
    let palette = pal
        .iter()
        .map(block_state)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let Some(Tag::LongArray(longs)) = tag.get("BlockStates") else {
        return Err("region block data missing".into());
    };
    let bits = u64::from((usize::BITS - (palette.len().max(2) - 1).leading_zeros()).max(2));
    let needed = volume
        .checked_mul(bits)
        .ok_or("schematic is too large")?
        .div_ceil(64);
    if (longs.len() as u64) < needed {
        return Err("region block data is too short".into());
    }
    let mask = (1u64 << bits) - 1;
    let mut cells = Vec::with_capacity(volume as usize);
    for i in 0..volume {
        // Litematica'nın LitematicaBitArray düzeni: değer iki long'a taşabilir.
        let start = i * bits;
        let s = (start >> 6) as usize;
        let e = (((i + 1) * bits - 1) >> 6) as usize;
        let off = start & 63;
        let v = if s == e {
            (longs[s] as u64 >> off) & mask
        } else {
            ((longs[s] as u64 >> off) | ((longs[e] as u64) << (64 - off))) & mask
        };
        if v as usize >= palette.len() {
            return Err("block outside the palette".into());
        }
        cells.push(v as u32);
    }
    Ok(Region {
        name: name.to_owned(),
        min,
        size,
        palette,
        cells,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    fn s(v: &str) -> Tag {
        Tag::String(v.to_owned())
    }

    fn xyz(v: [i32; 3]) -> Tag {
        Tag::Compound(vec![
            ("x".into(), Tag::Int(v[0])),
            ("y".into(), Tag::Int(v[1])),
            ("z".into(), Tag::Int(v[2])),
        ])
    }

    /// `"minecraft:oak_stairs[facing=east,half=bottom]"` → palet girdisi.
    fn palette_entry(text: &str) -> Tag {
        let (name, props) = match text.split_once('[') {
            Some((n, rest)) => (n, rest.trim_end_matches(']')),
            None => (text, ""),
        };
        let mut c = vec![("Name".to_owned(), s(name))];
        if !props.is_empty() {
            let p = props
                .split(',')
                .filter_map(|kv| kv.split_once('='))
                .map(|(k, v)| (k.to_owned(), s(v)))
                .collect();
            c.push(("Properties".into(), Tag::Compound(p)));
        }
        Tag::Compound(c)
    }

    /// Litematica'nın yazdığı gibi bit paketleme (değerler iki long'a taşabilir).
    fn pack(cells: &[u32], palette_len: usize) -> Vec<i64> {
        let bits = (usize::BITS - (palette_len.max(2) - 1).leading_zeros()).max(2) as u64;
        let len = (cells.len() as u64 * bits).div_ceil(64) as usize;
        let mut a = vec![0u64; len];
        for (i, &v) in cells.iter().enumerate() {
            let start = i as u64 * bits;
            let s = (start >> 6) as usize;
            let off = start & 63;
            a[s] |= (v as u64) << off;
            if off + bits > 64 {
                a[s + 1] |= (v as u64) >> (64 - off);
            }
        }
        a.into_iter().map(|v| v as i64).collect()
    }

    pub(crate) type TestRegion<'a> = (&'a str, [i32; 3], [i32; 3], &'a [&'a str], &'a [u32]);

    /// Testler için gzip'li bir `.litematic` üretir.
    pub(crate) fn test_litematic(name: &str, regions: &[TestRegion]) -> Vec<u8> {
        build(name, regions, Vec::new())
    }

    pub(crate) fn build(
        name: &str,
        regions: &[TestRegion],
        extra_meta: Vec<(String, Tag)>,
    ) -> Vec<u8> {
        let mut meta = vec![
            ("Name".to_owned(), s(name)),
            ("Author".into(), s("Mehbur")),
            ("Description".into(), s("deneme")),
            ("TimeCreated".into(), Tag::Long(1_700_000_000_000)),
            ("TimeModified".into(), Tag::Long(1_700_000_100_000)),
            ("EnclosingSize".into(), xyz([2, 1, 1])),
            ("TotalBlocks".into(), Tag::Int(1)),
            ("TotalVolume".into(), Tag::Int(2)),
            ("RegionCount".into(), Tag::Int(regions.len() as i32)),
        ];
        // Ek alanlar aynı adlı varsayılanların yerine geçer.
        meta.retain(|(k, _)| !extra_meta.iter().any(|(e, _)| e == k));
        meta.extend(extra_meta);
        let regs = regions
            .iter()
            .map(|(rname, pos, size, palette, cells)| {
                let pal = palette.iter().map(|p| palette_entry(p)).collect();
                (
                    (*rname).to_owned(),
                    Tag::Compound(vec![
                        ("Position".into(), xyz(*pos)),
                        ("Size".into(), xyz(*size)),
                        ("BlockStatePalette".into(), Tag::List(10, pal)),
                        (
                            "BlockStates".into(),
                            Tag::LongArray(pack(cells, palette.len())),
                        ),
                        ("TileEntities".into(), Tag::List(10, vec![])),
                        ("Entities".into(), Tag::List(10, vec![])),
                    ]),
                )
            })
            .collect();
        let root = Tag::Compound(vec![
            ("Version".into(), Tag::Int(6)),
            ("SubVersion".into(), Tag::Int(1)),
            ("MinecraftDataVersion".into(), Tag::Int(4189)),
            ("Metadata".into(), Tag::Compound(meta)),
            ("Regions".into(), Tag::Compound(regs)),
        ]);
        let raw = nbt::write("", &root);
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&raw).unwrap();
        gz.finish().unwrap()
    }

    #[test]
    fn parses_metadata_and_single_region() {
        let bytes = test_litematic(
            "Ev",
            &[(
                "ana",
                [0, 0, 0],
                [2, 1, 1],
                &["minecraft:air", "minecraft:stone"],
                &[0, 1],
            )],
        );
        let lit = parse(&bytes).unwrap();
        assert_eq!(lit.meta.name, "Ev");
        assert_eq!(lit.meta.author, "Mehbur");
        assert_eq!(lit.meta.created_ms, 1_700_000_000_000);
        assert_eq!(lit.meta.region_count, 1);
        assert_eq!(lit.regions[0].size, [2, 1, 1]);
        assert_eq!(lit.regions[0].cells, vec![0, 1]);
        assert_eq!(lit.regions[0].palette[1].name, "minecraft:stone");
        assert_eq!(parse_meta(&bytes).unwrap(), lit.meta);
    }

    #[test]
    fn bits_span_two_longs() {
        let palette = [
            "minecraft:air",
            "minecraft:a",
            "minecraft:b",
            "minecraft:c",
            "minecraft:d",
        ];
        let cells: Vec<u32> = (0..30).map(|i| i % 5).collect();
        let bytes = test_litematic("x", &[("r", [0, 0, 0], [30, 1, 1], &palette, &cells)]);
        assert_eq!(parse(&bytes).unwrap().regions[0].cells, cells);
    }

    #[test]
    fn index_order_is_y_z_x() {
        // 2×2×2: x en hızlı, sonra z, sonra y değişir.
        let palette = ["minecraft:air", "minecraft:stone"];
        let mut cells = vec![0; 8];
        cells[4 + 2 + 1] = 1; // x=1, z=1, y=1
        let bytes = test_litematic("x", &[("r", [0, 0, 0], [2, 2, 2], &palette, &cells)]);
        let r = &parse(&bytes).unwrap().regions[0];
        assert_eq!(r.cells[7], 1);
    }

    #[test]
    fn negative_size_moves_min_corner() {
        let cells = vec![0; 12];
        let bytes = test_litematic(
            "x",
            &[("r", [10, 0, 10], [-3, 2, -2], &["minecraft:air"], &cells)],
        );
        let r = &parse(&bytes).unwrap().regions[0];
        assert_eq!(r.min, [8, 0, 9]);
        assert_eq!(r.size, [3, 2, 2]);
    }

    #[test]
    fn properties_are_sorted() {
        let bytes = test_litematic(
            "x",
            &[(
                "r",
                [0, 0, 0],
                [1, 1, 1],
                &["minecraft:oak_stairs[half=bottom,facing=east]"],
                &[0],
            )],
        );
        let st = &parse(&bytes).unwrap().regions[0].palette[0];
        assert_eq!(
            st.props,
            vec![
                ("facing".into(), "east".into()),
                ("half".into(), "bottom".into())
            ]
        );
    }

    #[test]
    fn rejects_not_gzip() {
        assert!(parse(b"hello world").is_err());
    }

    #[test]
    fn rejects_truncated() {
        let bytes = test_litematic(
            "x",
            &[(
                "r",
                [0, 0, 0],
                [2, 1, 1],
                &["minecraft:air", "minecraft:stone"],
                &[0, 1],
            )],
        );
        assert!(parse(&bytes[..bytes.len() / 2]).is_err());
    }

    #[test]
    fn rejects_cells_out_of_palette() {
        let bytes = test_litematic(
            "x",
            &[(
                "r",
                [0, 0, 0],
                [2, 1, 1],
                &["minecraft:air", "minecraft:stone"],
                &[0, 3],
            )],
        );
        assert!(parse(&bytes).is_err());
    }

    #[test]
    fn rejects_volume_over_limit() {
        let bytes = test_litematic(
            "x",
            &[("r", [0, 0, 0], [5000, 5000, 5000], &["minecraft:air"], &[0])],
        );
        assert!(parse(&bytes).is_err());
    }

    #[test]
    fn rejects_overflowing_size() {
        // 2^31-1 üç kez çarpılınca u64 taşar; sınır kontrolü atlanmamalı.
        let big = i32::MAX;
        let bytes = test_litematic(
            "x",
            &[("r", [0, 0, 0], [big, big, big], &["minecraft:air"], &[0])],
        );
        assert!(parse(&bytes).is_err());
        let bytes = test_litematic(
            "x",
            &[("r", [0, 0, 0], [i32::MIN, 2, 2], &["minecraft:air"], &[0])],
        );
        assert!(parse(&bytes).is_err());
    }

    #[test]
    fn rejects_short_block_array() {
        // 4 hücre bekleniyor ama yalnız 1 hücrelik dizi var.
        let bytes = test_litematic(
            "x",
            &[("r", [0, 0, 0], [4, 1, 1], &["minecraft:air"], &[0])],
        );
        // 1 hücre × 2 bit = 1 long; 4 hücre × 2 bit = yine 1 long → geçerli.
        assert!(parse(&bytes).is_ok());
        let bytes = test_litematic(
            "x",
            &[("r", [0, 0, 0], [40, 1, 1], &["minecraft:air"], &[0])],
        );
        assert!(parse(&bytes).is_err());
    }

    #[test]
    fn preview_image_read() {
        let bytes = build(
            "x",
            &[("r", [0, 0, 0], [1, 1, 1], &["minecraft:air"], &[0])],
            vec![(
                "PreviewImageData".into(),
                Tag::IntArray(vec![-1, 0x00ff_0000, 0x0000_ff00, -16_777_216]),
            )],
        );
        let meta = parse_meta(&bytes).unwrap();
        let (w, h, px) = meta.preview_argb.unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(px[0], 0xffff_ffff);
    }
}

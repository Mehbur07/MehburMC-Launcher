//! Şematiğin 3D önizleme mesh'i: bloklar tek bir ızgarada, görünmeyen
//! yüzler atılır, dokular atlasa toplanır, sonuç ikili (binary) pakettir.

use super::litematic::Litematic;

/// Önizleme paketi (bkz. [`encode`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshPacket {
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// Çok büyük olduğu için yalnız dış kabuk çizildi.
    pub simplified: bool,
    pub atlas_png: Vec<u8>,
    /// Opak, kesik, yarı saydam.
    pub layers: [LayerMesh; 3],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LayerMesh {
    pub positions: Vec<f32>,
    pub uvs: Vec<f32>,
    pub colors: Vec<u8>,
    pub indices: Vec<u32>,
}

impl LayerMesh {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }
}

impl MeshPacket {
    pub fn triangles(&self) -> usize {
        self.layers.iter().map(LayerMesh::triangles).sum()
    }
}

use std::collections::HashMap;
use std::rc::Rc;

use super::BlockState;
use super::atlas::build_atlas;
use super::model::{BakedBlock, BlockKind, BlockModels, Dir, Layer, MISSING, Quad};
use super::resources::Resources;

/// Önizlemedeki en çok üçgen sayısı.
pub const MAX_TRIANGLES: u32 = 3_000_000;
/// Önizlenecek en çok görünür blok (ızgara belleği bunun üstünde gigabaytlara çıkar).
pub const MAX_BLOCKS: u64 = 4_000_000;
/// Hiç çizilmeyen hava türleri (ızgaraya hiç girmez).
const AIR: &[&str] = &["air", "cave_air", "void_air", "structure_void"];

/// Havası olmayan hücre sayısı (paletten hızlıca).
pub fn block_count(lit: &Litematic) -> u64 {
    lit.regions
        .iter()
        .map(|r| {
            let mut uses = vec![0u64; r.palette.len()];
            for &c in &r.cells {
                uses[c as usize] += 1;
            }
            r.palette
                .iter()
                .zip(uses)
                .filter(|(s, _)| !AIR.contains(&s.path()))
                .map(|(_, n)| n)
                .sum::<u64>()
        })
        .sum()
}

/// Sabit renkler (biyom yerine "plains" değerleri).
const GRASS: [u8; 3] = [0x91, 0xBD, 0x59];
const FOLIAGE: [u8; 3] = [0x77, 0xAB, 0x2F];
const SPRUCE: [u8; 3] = [0x61, 0x99, 0x61];
const BIRCH: [u8; 3] = [0x80, 0xA7, 0x55];
const WATER: [u8; 3] = [0x3F, 0x76, 0xE4];
const REDSTONE: [u8; 3] = [0xFF, 0x00, 0x00];

pub(crate) fn tint_color(state: &BlockState, kind: BlockKind) -> [u8; 3] {
    let p = state.path();
    if kind == BlockKind::Water || p.contains("water") || p == "bubble_column" {
        WATER
    } else if p == "redstone_wire" {
        REDSTONE
    } else if p == "spruce_leaves" {
        SPRUCE
    } else if p == "birch_leaves" {
        BIRCH
    } else if p.contains("leaves") || p.contains("vine") || p == "lily_pad" {
        FOLIAGE
    } else {
        GRASS
    }
}

fn shade(d: Dir) -> f32 {
    match d {
        Dir::Up => 1.0,
        Dir::Down => 0.5,
        Dir::North | Dir::South => 0.8,
        Dir::West | Dir::East => 0.6,
    }
}

fn add(a: [i32; 3], d: Dir) -> [i32; 3] {
    let v = d.vector();
    [a[0] + v[0], a[1] + v[1], a[2] + v[2]]
}

/// Bir yüz çizilmeli mi (komşu tam opak yüzle kapatmıyorsa).
fn visible(
    q: &Quad,
    pos: [i32; 3],
    me: &BakedBlock,
    grid: &HashMap<[i32; 3], u32>,
    baked: &[Rc<BakedBlock>],
) -> bool {
    let Some(d) = q.cull else { return true };
    let Some(&n) = grid.get(&add(pos, d)) else {
        return true;
    };
    let other = &baked[n as usize];
    if other.full_faces[d.opposite().index()] {
        return false;
    }
    // Su suya, lav lava bakan yüzünü göstermez.
    !(me.kind == other.kind && matches!(me.kind, BlockKind::Water | BlockKind::Lava))
}

/// Mesh'i kurar; `max_triangles` aşılırsa yalnız dış kabuk (ve gerekirse kesik).
pub fn build(lit: &Litematic, res: &Resources, max_triangles: u32) -> MeshPacket {
    // 1) Bütün bölgeler tek ızgarada (aynı hücrede sonraki bölge kazanır).
    let mut states: Vec<BlockState> = Vec::new();
    let mut ids: HashMap<&BlockState, u32> = HashMap::new();
    let mut grid: HashMap<[i32; 3], u32> = HashMap::new();
    for region in &lit.regions {
        let [sx, _, sz] = region.size.map(|n| n as usize);
        let pal: Vec<u32> = region
            .palette
            .iter()
            .map(|s| {
                *ids.entry(s).or_insert_with(|| {
                    states.push(s.clone());
                    states.len() as u32 - 1
                })
            })
            .collect();
        let air: Vec<bool> = region
            .palette
            .iter()
            .map(|s| AIR.contains(&s.path()))
            .collect();
        for (i, &c) in region.cells.iter().enumerate() {
            // Hava ızgaraya girmez: büyük ama boş yapılar belleği doldurmasın.
            if air[c as usize] {
                continue;
            }
            let (x, z, y) = (i % sx, (i / sx) % sz, i / (sx * sz));
            let pos = [
                region.min[0] + x as i32,
                region.min[1] + y as i32,
                region.min[2] + z as i32,
            ];
            grid.insert(pos, pal[c as usize]);
        }
    }
    let mut models = BlockModels::new(res);
    let baked: Vec<Rc<BakedBlock>> = states.iter().map(|s| models.bake(s)).collect();
    grid.retain(|_, id| !baked[*id as usize].quads.is_empty());
    if grid.is_empty() {
        return MeshPacket {
            atlas_png: build_atlas(Vec::new()).png,
            ..MeshPacket::default()
        };
    }

    // 2) Görünen yüzler; sınır aşılırsa yalnız havaya açık bloklar.
    let mut cells: Vec<([i32; 3], u32)> = grid.iter().map(|(p, id)| (*p, *id)).collect();
    cells.sort_unstable_by_key(|(p, _)| (p[1], p[2], p[0]));
    let count = |cells: &[([i32; 3], u32)]| -> u64 {
        cells
            .iter()
            .map(|(p, id)| {
                let b = &baked[*id as usize];
                b.quads
                    .iter()
                    .filter(|q| visible(q, *p, b, &grid, &baked))
                    .count() as u64
                    * 2
            })
            .sum()
    };
    let mut simplified = false;
    if count(&cells) > u64::from(max_triangles) {
        simplified = true;
        cells.retain(|(p, _)| {
            [
                Dir::Down,
                Dir::Up,
                Dir::North,
                Dir::South,
                Dir::West,
                Dir::East,
            ]
            .iter()
            .any(|&d| {
                grid.get(&add(*p, d))
                    .is_none_or(|n| !baked[*n as usize].full_faces[d.opposite().index()])
            })
        });
    }

    // 3) Kullanılan dokular → atlas.
    let mut names: Vec<&str> = baked
        .iter()
        .flat_map(|b| b.quads.iter().map(|q| q.texture.as_str()))
        .collect();
    names.sort_unstable();
    names.dedup();
    let textures = names
        .iter()
        .filter(|n| **n != MISSING)
        .filter_map(|n| Some(((*n).to_owned(), res.texture(n)?)))
        .collect();
    let atlas = build_atlas(textures);
    let missing_rect = atlas.rects[MISSING];

    // 4) Köşeler.
    let mut layers: [LayerMesh; 3] = Default::default();
    let mut tris: u32 = 0;
    // Kamera için sınır kutusu: kesilse bile bütün yapıyı kapsar.
    let mut min = [i32::MAX; 3];
    let mut max = [i32::MIN; 3];
    for (pos, _) in &cells {
        for a in 0..3 {
            min[a] = min[a].min(pos[a]);
            max[a] = max[a].max(pos[a] + 1);
        }
    }
    'cells: for (pos, id) in &cells {
        let b = &baked[*id as usize];
        let state = &states[*id as usize];
        let layer = &mut layers[match b.layer {
            Layer::Opaque => 0,
            Layer::Cutout => 1,
            Layer::Translucent => 2,
        }];
        for q in &b.quads {
            if !visible(q, *pos, b, &grid, &baked) {
                continue;
            }
            if tris + 2 > max_triangles {
                simplified = true;
                break 'cells;
            }
            tris += 2;
            let rect = atlas.rects.get(&q.texture).copied().unwrap_or(missing_rect);
            let base = if q.tint {
                tint_color(state, b.kind)
            } else {
                [255; 3]
            };
            let s = shade(q.shade_dir);
            let color = base.map(|c| (f32::from(c) * s).round() as u8);
            let start = (layer.positions.len() / 3) as u32;
            for (p, uv) in q.pos.iter().zip(&q.uv) {
                layer.positions.extend([
                    pos[0] as f32 + p[0],
                    pos[1] as f32 + p[1],
                    pos[2] as f32 + p[2],
                ]);
                layer.uvs.extend([
                    rect[0] + (rect[2] - rect[0]) * uv[0],
                    rect[1] + (rect[3] - rect[1]) * uv[1],
                ]);
                layer.colors.extend([color[0], color[1], color[2], 255]);
            }
            layer
                .indices
                .extend([start, start + 1, start + 2, start, start + 2, start + 3]);
        }
    }
    MeshPacket {
        min: min.map(|v| v as f32),
        max: max.map(|v| v as f32),
        simplified,
        atlas_png: atlas.png,
        layers,
    }
}

fn pad4(out: &mut Vec<u8>) {
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

/// İkili paket (little endian, her blok 4 bayta hizalı):
/// `"MSCH"`, sürüm=1, min×3, max×3, simplified, atlas uzunluğu + PNG,
/// sonra 3 katman: köşe sayısı, indeks sayısı, konumlar, UV'ler, renkler, indeksler.
pub fn encode(p: &MeshPacket) -> Vec<u8> {
    let mut out = Vec::with_capacity(
        64 + p.atlas_png.len()
            + p.layers
                .iter()
                .map(|l| {
                    (l.positions.len() + l.uvs.len() + l.indices.len()) * 4 + l.colors.len() + 12
                })
                .sum::<usize>(),
    );
    out.extend_from_slice(b"MSCH");
    out.extend_from_slice(&1u32.to_le_bytes());
    for v in p.min.iter().chain(&p.max) {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&u32::from(p.simplified).to_le_bytes());
    out.extend_from_slice(&(p.atlas_png.len() as u32).to_le_bytes());
    out.extend_from_slice(&p.atlas_png);
    pad4(&mut out);
    for l in &p.layers {
        out.extend_from_slice(&((l.positions.len() / 3) as u32).to_le_bytes());
        out.extend_from_slice(&(l.indices.len() as u32).to_le_bytes());
        for v in l.positions.iter().chain(&l.uvs) {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&l.colors);
        pad4(&mut out);
        for i in &l.indices {
            out.extend_from_slice(&i.to_le_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schematic::litematic::{parse, tests::test_litematic};
    use crate::schematic::model::tests::fixture;

    fn lit(regions: &[crate::schematic::litematic::tests::TestRegion]) -> Litematic {
        parse(&test_litematic("m", regions)).unwrap()
    }

    #[test]
    fn hidden_faces_between_full_blocks_culled() {
        let (_d, r) = fixture();
        let l = lit(&[("r", [0, 0, 0], [2, 1, 1], &["minecraft:stone"], &[0, 0])]);
        let p = build(&l, &r, 1_000_000);
        assert_eq!(p.layers[0].triangles(), 10 * 2);
        assert!(!p.simplified);
    }

    #[test]
    fn cutout_neighbour_does_not_cull() {
        let (_d, r) = fixture();
        let l = lit(&[(
            "r",
            [0, 0, 0],
            [2, 1, 1],
            &["minecraft:stone", "minecraft:glass"],
            &[0, 1],
        )]);
        let p = build(&l, &r, 1_000_000);
        // Taş 6 yüzünü korur; camın taşa bakan yüzü gizlenir.
        assert_eq!(p.layers[0].triangles(), 6 * 2);
        assert_eq!(p.layers[1].triangles(), 5 * 2);
    }

    #[test]
    fn water_next_to_water_hides_shared_face() {
        let (_d, r) = fixture();
        let l = lit(&[(
            "r",
            [0, 0, 0],
            [2, 1, 1],
            &["minecraft:water[level=0]"],
            &[0, 0],
        )]);
        let p = build(&l, &r, 1_000_000);
        assert_eq!(p.layers[2].triangles(), 10 * 2);
    }

    #[test]
    fn regions_placed_by_min_corner() {
        let (_d, r) = fixture();
        let l = lit(&[
            ("a", [0, 0, 0], [1, 1, 1], &["minecraft:stone"], &[0]),
            ("b", [5, 2, -3], [1, 1, 1], &["minecraft:stone"], &[0]),
        ]);
        let p = build(&l, &r, 1_000_000);
        assert_eq!(p.min, [0.0, 0.0, -3.0]);
        assert_eq!(p.max, [6.0, 3.0, 1.0]);
    }

    #[test]
    fn air_and_unknown_blocks() {
        let (_d, r) = fixture();
        let l = lit(&[(
            "r",
            [0, 0, 0],
            [2, 1, 1],
            &["minecraft:air", "minecraft:grass"],
            &[0, 1],
        )]);
        let p = build(&l, &r, 1_000_000);
        // Bilinmeyen blok gri küp (opak), hava hiç çizilmez.
        assert_eq!(p.layers[0].triangles(), 6 * 2);
        assert_eq!(p.min, [1.0, 0.0, 0.0]);
    }

    #[test]
    fn over_triangle_limit_keeps_only_shell() {
        let (_d, r) = fixture();
        // 3×3×3 dolu küp: iç blok görünmez; sınır aşılınca yalnız kabuk kalır.
        let l = lit(&[("r", [0, 0, 0], [3, 3, 3], &["minecraft:stone"], &[0; 27])]);
        let full = build(&l, &r, 1_000_000);
        assert_eq!(full.triangles(), 54 * 2);
        let small = build(&l, &r, 50);
        assert!(small.simplified);
        assert!(small.triangles() <= 50);
        // Kesilse de kamera kutusu bütün yapıyı kapsar.
        assert_eq!((small.min, small.max), ([0.0; 3], [3.0; 3]));
    }

    #[test]
    fn colors_have_shade_and_tint() {
        let (_d, r) = fixture();
        let l = lit(&[("r", [0, 0, 0], [1, 1, 1], &["minecraft:short_grass"], &[0])]);
        let p = build(&l, &r, 1_000_000);
        let c = &p.layers[1].colors;
        assert!(!c.is_empty());
        // Çimen rengi (#91BD59) yeşil ağırlıklı.
        assert!(c[1] > c[0] && c[1] > c[2], "{:?}", &c[..4]);
        assert_eq!(c[3], 255);
    }

    /// Rust tarafında küçük bir çözücü: uzunlukları ve hizalamayı denetler.
    fn decode(buf: &[u8]) -> (bool, Vec<u8>, [(u32, u32); 3]) {
        let u32_at = |o: usize| u32::from_le_bytes(buf[o..o + 4].try_into().unwrap());
        assert_eq!(&buf[..4], b"MSCH");
        assert_eq!(u32_at(4), 1);
        let simplified = u32_at(32) == 1;
        let alen = u32_at(36) as usize;
        let png = buf[40..40 + alen].to_vec();
        let mut o = (40 + alen).next_multiple_of(4);
        let mut counts = [(0, 0); 3];
        for c in &mut counts {
            let (v, i) = (u32_at(o), u32_at(o + 4));
            *c = (v, i);
            o += 8;
            o += v as usize * 12 + v as usize * 8;
            o += (v as usize * 4).next_multiple_of(4);
            o += i as usize * 4;
            assert_eq!(o % 4, 0);
        }
        assert_eq!(o, buf.len());
        (simplified, png, counts)
    }

    #[test]
    fn encode_layout_roundtrip() {
        let (_d, r) = fixture();
        let l = lit(&[(
            "r",
            [0, 0, 0],
            [2, 1, 1],
            &["minecraft:stone", "minecraft:glass"],
            &[0, 1],
        )]);
        let p = build(&l, &r, 1_000_000);
        let (simplified, png, counts) = decode(&encode(&p));
        assert!(!simplified);
        assert_eq!(png, p.atlas_png);
        assert_eq!(counts[0], (24, 36));
        assert_eq!(counts[1], (20, 30));
        assert_eq!(counts[2], (0, 0));
    }
}

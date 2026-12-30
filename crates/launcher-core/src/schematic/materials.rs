//! Malzeme listesi: şematiği kurmak için hangi bloktan kaç tane gerekir.
//! Kurallar Litematica'nın oyun içi listesine yakındır.

use super::litematic::Litematic;

/// Bir malzeme satırı (`minecraft:oak_planks` × 214).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialCount {
    pub id: String,
    pub count: u64,
    pub liquid: bool,
}

use std::collections::HashMap;

/// Eşya olarak elde edilemeyen ya da sayılmayan bloklar.
const SKIPPED: &[&str] = &[
    "air",
    "cave_air",
    "void_air",
    "piston_head",
    "moving_piston",
    "fire",
    "soul_fire",
    "nether_portal",
    "end_portal",
    "end_gateway",
    "bubble_column",
    "frosted_ice",
];
const LIQUIDS: &[&str] = &["water", "lava"];

/// Bütün bölgelerdeki blokları sayar; çoktan aza, eşitse kimliğe göre.
pub fn count(lit: &Litematic) -> Vec<MaterialCount> {
    let mut totals: HashMap<&str, u64> = HashMap::new();
    for region in &lit.regions {
        // Önce her palet girdisinin kaç kez geçtiği, sonra kurallar (hızlı).
        let mut uses = vec![0u64; region.palette.len()];
        for &c in &region.cells {
            uses[c as usize] += 1;
        }
        for (state, n) in region.palette.iter().zip(uses) {
            if n == 0 || SKIPPED.contains(&state.path()) {
                continue;
            }
            // İki parçalı bloklar (kapı, uzun bitki, yatak) bir kez sayılır.
            if state.prop("half") == Some("upper") || state.prop("part") == Some("head") {
                continue;
            }
            let per = if state.prop("type") == Some("double") {
                2
            } else {
                1
            };
            *totals.entry(state.name.as_str()).or_default() += n * per;
        }
    }
    let mut out: Vec<MaterialCount> = totals
        .into_iter()
        .map(|(id, count)| MaterialCount {
            liquid: LIQUIDS.contains(&id.split_once(':').map_or(id, |(_, p)| p)),
            id: id.to_owned(),
            count,
        })
        .collect();
    out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.id.cmp(&b.id)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schematic::litematic::{parse, tests::test_litematic};

    fn count_of(palette: &[&str], cells: &[u32]) -> Vec<MaterialCount> {
        let size = [cells.len() as i32, 1, 1];
        let lit = parse(&test_litematic(
            "m",
            &[("r", [0, 0, 0], size, palette, cells)],
        ))
        .unwrap();
        count(&lit)
    }

    fn get(list: &[MaterialCount], id: &str) -> Option<u64> {
        list.iter().find(|m| m.id == id).map(|m| m.count)
    }

    #[test]
    fn skips_air_kinds() {
        let m = count_of(
            &[
                "minecraft:air",
                "minecraft:cave_air",
                "minecraft:void_air",
                "minecraft:stone",
            ],
            &[0, 1, 2, 3, 3],
        );
        assert_eq!(
            m,
            vec![MaterialCount {
                id: "minecraft:stone".into(),
                count: 2,
                liquid: false
            }]
        );
    }

    #[test]
    fn two_part_blocks_count_once() {
        let m = count_of(
            &[
                "minecraft:oak_door[half=upper]",
                "minecraft:oak_door[half=lower]",
                "minecraft:red_bed[part=head]",
                "minecraft:red_bed[part=foot]",
                "minecraft:tall_grass[half=upper]",
                "minecraft:tall_grass[half=lower]",
            ],
            &[0, 1, 2, 3, 4, 5],
        );
        assert_eq!(get(&m, "minecraft:oak_door"), Some(1));
        assert_eq!(get(&m, "minecraft:red_bed"), Some(1));
        assert_eq!(get(&m, "minecraft:tall_grass"), Some(1));
    }

    #[test]
    fn stairs_with_half_are_not_two_part() {
        // Merdivenlerin `half=top/bottom` özelliği iki parçalı blok demek değil.
        let m = count_of(&["minecraft:oak_stairs[half=top]"], &[0, 0]);
        assert_eq!(get(&m, "minecraft:oak_stairs"), Some(2));
    }

    #[test]
    fn double_slab_counts_two() {
        let m = count_of(
            &[
                "minecraft:stone_slab[type=double]",
                "minecraft:stone_slab[type=bottom]",
            ],
            &[0, 1],
        );
        assert_eq!(get(&m, "minecraft:stone_slab"), Some(3));
    }

    #[test]
    fn non_items_skipped() {
        let names = [
            "minecraft:piston_head",
            "minecraft:moving_piston",
            "minecraft:fire",
            "minecraft:soul_fire",
            "minecraft:nether_portal",
            "minecraft:end_portal",
            "minecraft:end_gateway",
            "minecraft:bubble_column",
            "minecraft:frosted_ice",
        ];
        let cells: Vec<u32> = (0..names.len() as u32).collect();
        assert!(count_of(&names, &cells).is_empty());
    }

    #[test]
    fn liquids_flagged() {
        let m = count_of(
            &[
                "minecraft:water",
                "minecraft:lava",
                "minecraft:oak_slab[type=bottom,waterlogged=true]",
            ],
            &[0, 0, 1, 2],
        );
        let water = m.iter().find(|x| x.id == "minecraft:water").unwrap();
        assert!(water.liquid);
        assert_eq!(water.count, 2);
        assert!(m.iter().find(|x| x.id == "minecraft:lava").unwrap().liquid);
        assert!(
            !m.iter()
                .find(|x| x.id == "minecraft:oak_slab")
                .unwrap()
                .liquid
        );
    }

    #[test]
    fn sorted_by_count() {
        let m = count_of(
            &["minecraft:glass", "minecraft:stone", "minecraft:dirt"],
            &[0, 1, 1, 2, 2],
        );
        let ids: Vec<_> = m.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(
            ids,
            ["minecraft:dirt", "minecraft:stone", "minecraft:glass"]
        );
    }
}

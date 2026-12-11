//! Litematica şematikleri (K113): `.litematic` dosyalarını okur, listeler,
//! malzemelerini sayar ve 3D önizleme için mesh üretir. Hiçbir dosyaya yazmaz.

pub mod atlas;
pub mod list;
pub mod litematic;
pub mod materials;
pub mod mesh;
pub mod model;
pub mod resources;

/// Okunacak en büyük `.litematic` dosyası.
pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
/// gzip açıldıktan sonraki en büyük NBT boyutu (64 M hücre × 8 bit + pay).
pub const MAX_NBT_BYTES: u64 = 160 * 1024 * 1024;
/// Bütün bölgelerin toplam hücre sınırı.
pub const MAX_CELLS: u64 = 64 * 1024 * 1024;

/// Bir blok durumu: `minecraft:oak_stairs` + ada göre sıralı özellikler.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BlockState {
    pub name: String,
    pub props: Vec<(String, String)>,
}

impl BlockState {
    /// Bir özelliğin değeri (`facing` → `east`).
    pub fn prop(&self, key: &str) -> Option<&str> {
        self.props
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Ad alanı olmadan blok adı (`minecraft:stone` → `stone`).
    pub fn path(&self) -> &str {
        self.name.split_once(':').map_or(&self.name, |(_, p)| p)
    }
}

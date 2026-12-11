//! Blok durumu → dörtgenler (quads): oyunun blockstate ve model JSON'larını
//! çözer (varyant, multipart, parent zinciri, eleman dönüşü, varyant dönüşü).
//! Bulunamayan bloklar gri küp olur; sayfa asla çökmez.

use std::collections::HashMap;
use std::rc::Rc;

use serde_json::Value;

use super::BlockState;
use super::resources::Resources;

/// Bir yüzün yönü. Sıra `full_faces` dizisinin sırasıdır.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dir {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

/// Çizim grubu: opak, kesik (alfa testi), yarı saydam (harmanlama).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    Opaque,
    Cutout,
    Translucent,
}

/// Bulunamayan doku/blok için atlas anahtarı (düz gri).
pub const MISSING: &str = "mehbur:missing";

/// Bir blok içindeki dörtgen; konumlar 0..1, UV'ler doku içinde 0..1.
#[derive(Debug, Clone, PartialEq)]
pub struct Quad {
    pub pos: [[f32; 3]; 4],
    pub uv: [[f32; 2]; 4],
    pub texture: String,
    pub tint: bool,
    /// Bu yönde tam opak komşu varsa çizilmez.
    pub cull: Option<Dir>,
    /// Basit gölgelendirme için yüzün baktığı yön.
    pub shade_dir: Dir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Normal,
    Water,
    Lava,
    Missing,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BakedBlock {
    pub quads: Vec<Quad>,
    /// Yön sırası [`Dir`] ile aynı: o taraf tam kare ve opak mı.
    pub full_faces: [bool; 6],
    pub layer: Layer,
    pub kind: BlockKind,
}

/// Görünmeyen bloklar: hiç çizilmez.
const INVISIBLE: &[&str] = &[
    "air",
    "cave_air",
    "void_air",
    "barrier",
    "light",
    "structure_void",
    "moving_piston",
];
/// Bozuk bir jar'da sonsuz parent döngüsüne karşı.
const MAX_PARENTS: usize = 32;
const MAX_TEX_REFS: usize = 16;

const DIRS: [Dir; 6] = [
    Dir::Down,
    Dir::Up,
    Dir::North,
    Dir::South,
    Dir::West,
    Dir::East,
];

impl Dir {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "down" | "bottom" => Self::Down,
            "up" | "top" => Self::Up,
            "north" => Self::North,
            "south" => Self::South,
            "west" => Self::West,
            "east" => Self::East,
            _ => return None,
        })
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn vector(self) -> [i32; 3] {
        match self {
            Self::Down => [0, -1, 0],
            Self::Up => [0, 1, 0],
            Self::North => [0, 0, -1],
            Self::South => [0, 0, 1],
            Self::West => [-1, 0, 0],
            Self::East => [1, 0, 0],
        }
    }

    fn from_vector(v: [f32; 3]) -> Self {
        let r = v.map(|c| c.round() as i32);
        DIRS.into_iter()
            .find(|d| d.vector() == r)
            .unwrap_or(Self::Up)
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Down => Self::Up,
            Self::Up => Self::Down,
            Self::North => Self::South,
            Self::South => Self::North,
            Self::West => Self::East,
            Self::East => Self::West,
        }
    }
}

/// Blockstate'in seçtiği bir model + dönüşü.
#[derive(Debug, Clone)]
struct ModelRef {
    model: String,
    x: i32,
    y: i32,
    uvlock: bool,
}

/// Parent zinciri çözülmüş model.
struct Resolved {
    elements: Vec<Value>,
    textures: HashMap<String, String>,
}

/// Blok durumlarını bir kez çözer ve önbellekte tutar.
pub struct BlockModels<'a> {
    res: &'a Resources,
    cache: HashMap<BlockState, Rc<BakedBlock>>,
    layers: HashMap<String, Layer>,
}

impl<'a> BlockModels<'a> {
    pub fn new(res: &'a Resources) -> Self {
        Self {
            res,
            cache: HashMap::new(),
            layers: HashMap::new(),
        }
    }

    pub fn bake(&mut self, state: &BlockState) -> Rc<BakedBlock> {
        if let Some(b) = self.cache.get(state) {
            return b.clone();
        }
        let b = Rc::new(self.compute(state));
        self.cache.insert(state.clone(), b.clone());
        b
    }

    fn compute(&mut self, state: &BlockState) -> BakedBlock {
        let path = state.path();
        if INVISIBLE.contains(&path) {
            return BakedBlock {
                quads: Vec::new(),
                full_faces: [false; 6],
                layer: Layer::Opaque,
                kind: BlockKind::Normal,
            };
        }
        match path {
            "water" => return fluid(BlockKind::Water),
            "lava" => return fluid(BlockKind::Lava),
            _ => {}
        }
        let Some(bs) = self.res.blockstate(&state.name) else {
            return missing();
        };
        let refs = select(&bs, state);
        let mut quads = Vec::new();
        let mut particle = None;
        for r in &refs {
            let Some(m) = self.resolve(&r.model) else {
                continue;
            };
            if particle.is_none() {
                particle = texture_ref(&m.textures, "#particle");
            }
            for el in &m.elements {
                quads.extend(element_quads(el, &m.textures, r));
            }
        }
        if quads.is_empty() {
            // Oyunun kodla çizdiği bloklar (sandık, tabela, yatak…): dokulu kutu.
            let Some(tex) = particle else {
                return missing();
            };
            quads = cube_quads(1.0, 15.0, 15.0, &tex, false, false);
        }
        let layer = quads
            .iter()
            .map(|q| self.texture_layer(&q.texture))
            .max()
            .unwrap_or(Layer::Opaque);
        let full_faces = if layer == Layer::Opaque {
            DIRS.map(|d| quads.iter().any(|q| covers_face(q, d)))
        } else {
            [false; 6]
        };
        BakedBlock {
            quads,
            full_faces,
            layer,
            kind: BlockKind::Normal,
        }
    }

    /// Parent zincirini izler: dokular çocuktan ebeveyne, elemanlar ilk bulunandan.
    fn resolve(&self, id: &str) -> Option<Resolved> {
        let mut textures = HashMap::new();
        let mut elements = None;
        let mut next = Some(id.to_owned());
        let mut first = true;
        for _ in 0..MAX_PARENTS {
            let Some(cur) = next.take() else { break };
            if cur.starts_with("builtin/") || cur.contains(":builtin/") {
                break;
            }
            let Some(json) = self.res.model(&cur) else {
                if first {
                    return None;
                }
                break;
            };
            first = false;
            if let Some(Value::Object(t)) = json.get("textures") {
                for (k, v) in t {
                    if let Some(s) = v.as_str() {
                        textures.entry(k.clone()).or_insert_with(|| s.to_owned());
                    }
                }
            }
            if elements.is_none()
                && let Some(Value::Array(e)) = json.get("elements")
            {
                elements = Some(e.clone());
            }
            next = json
                .get("parent")
                .and_then(Value::as_str)
                .map(str::to_owned);
        }
        Some(Resolved {
            elements: elements.unwrap_or_default(),
            textures,
        })
    }

    fn texture_layer(&mut self, id: &str) -> Layer {
        if let Some(l) = self.layers.get(id) {
            return *l;
        }
        let layer = match self.res.texture(id) {
            Some(img) => {
                let mut layer = Layer::Opaque;
                for p in img.pixels() {
                    match p.0[3] {
                        255 => {}
                        0 => layer = layer.max(Layer::Cutout),
                        _ => {
                            layer = Layer::Translucent;
                            break;
                        }
                    }
                }
                layer
            }
            None => Layer::Opaque,
        };
        self.layers.insert(id.to_owned(), layer);
        layer
    }
}

fn missing() -> BakedBlock {
    BakedBlock {
        quads: cube_quads(0.0, 16.0, 16.0, MISSING, true, false),
        full_faces: [true; 6],
        layer: Layer::Opaque,
        kind: BlockKind::Missing,
    }
}

/// Su/lava: üstü biraz alçak küp.
fn fluid(kind: BlockKind) -> BakedBlock {
    let (tex, tint, layer) = match kind {
        BlockKind::Water => ("minecraft:block/water_still", true, Layer::Translucent),
        _ => ("minecraft:block/lava_still", false, Layer::Opaque),
    };
    BakedBlock {
        quads: cube_quads(0.0, 16.0, 14.0, tex, true, tint),
        full_faces: [kind == BlockKind::Lava, false, false, false, false, false],
        layer,
        kind,
    }
}

/// `from`..`to` (x,z) ve `0`..`top` (y) küpü, 0..16 biriminde.
fn cube_quads(from: f32, to: f32, top: f32, tex: &str, cull: bool, tint: bool) -> Vec<Quad> {
    let (f, t) = (
        [from, if from > 0.0 { from } else { 0.0 }, from],
        [to, top, to],
    );
    DIRS.iter()
        .map(|&d| {
            let uv = default_uv(d, f, t);
            make_quad(d, f, t, uv, 0, tex.to_owned(), tint, cull.then_some(d))
        })
        .collect()
}

/// Bir yüzün o yöndeki tam kareyi kaplayıp kaplamadığı.
fn covers_face(q: &Quad, d: Dir) -> bool {
    if q.cull != Some(d) {
        return false;
    }
    let axis = match d {
        Dir::Down | Dir::Up => 1,
        Dir::North | Dir::South => 2,
        Dir::West | Dir::East => 0,
    };
    let plane = if matches!(d, Dir::Down | Dir::North | Dir::West) {
        0.0
    } else {
        1.0
    };
    let eps = 1e-3;
    if q.pos.iter().any(|p| (p[axis] - plane).abs() > eps) {
        return false;
    }
    (0..3).filter(|&a| a != axis).all(|a| {
        let lo = q.pos.iter().map(|p| p[a]).fold(f32::MAX, f32::min);
        let hi = q.pos.iter().map(|p| p[a]).fold(f32::MIN, f32::max);
        lo <= eps && hi >= 1.0 - eps
    })
}

fn texture_ref(textures: &HashMap<String, String>, value: &str) -> Option<String> {
    let mut cur = value.to_owned();
    for _ in 0..MAX_TEX_REFS {
        match cur.strip_prefix('#') {
            Some(key) => cur = textures.get(key)?.clone(),
            None => {
                return Some(if cur.contains(':') {
                    cur
                } else {
                    format!("minecraft:{cur}")
                });
            }
        }
    }
    None
}

fn model_ref(v: &Value) -> Option<ModelRef> {
    let v = match v {
        Value::Array(a) => a.first()?,
        other => other,
    };
    Some(ModelRef {
        model: v.get("model")?.as_str()?.to_owned(),
        x: v.get("x").and_then(Value::as_i64).unwrap_or(0) as i32,
        y: v.get("y").and_then(Value::as_i64).unwrap_or(0) as i32,
        uvlock: v.get("uvlock").and_then(Value::as_bool).unwrap_or(false),
    })
}

/// Blockstate'ten bu duruma uyan modeller.
fn select(bs: &Value, state: &BlockState) -> Vec<ModelRef> {
    if let Some(Value::Object(vars)) = bs.get("variants") {
        return vars
            .iter()
            .find(|(key, _)| variant_matches(key, state))
            .and_then(|(_, v)| model_ref(v))
            .into_iter()
            .collect();
    }
    if let Some(Value::Array(parts)) = bs.get("multipart") {
        return parts
            .iter()
            .filter(|p| p.get("when").is_none_or(|w| when_matches(w, state)))
            .filter_map(|p| model_ref(p.get("apply")?))
            .collect();
    }
    Vec::new()
}

fn variant_matches(key: &str, state: &BlockState) -> bool {
    key.split(',')
        .filter(|kv| !kv.is_empty())
        .all(|kv| match kv.split_once('=') {
            Some((k, v)) => state.prop(k) == Some(v),
            None => false,
        })
}

fn when_matches(w: &Value, state: &BlockState) -> bool {
    let Value::Object(map) = w else {
        return false;
    };
    if let Some(Value::Array(any)) = map.get("OR") {
        return any.iter().any(|c| when_matches(c, state));
    }
    if let Some(Value::Array(all)) = map.get("AND") {
        return all.iter().all(|c| when_matches(c, state));
    }
    map.iter().all(|(k, v)| {
        let want = match v {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        let have = state.prop(k).unwrap_or_default();
        want.split('|').any(|w| w == have)
    })
}

fn vec3(v: Option<&Value>) -> Option<[f32; 3]> {
    let a = v?.as_array()?;
    Some([
        a.first()?.as_f64()? as f32,
        a.get(1)?.as_f64()? as f32,
        a.get(2)?.as_f64()? as f32,
    ])
}

/// Yüzün varsayılan UV'si (`uv` yazılmamışsa), 0..16 biriminde.
fn default_uv(d: Dir, f: [f32; 3], t: [f32; 3]) -> [f32; 4] {
    match d {
        Dir::Up => [f[0], f[2], t[0], t[2]],
        Dir::Down => [f[0], 16.0 - t[2], t[0], 16.0 - f[2]],
        Dir::North => [16.0 - t[0], 16.0 - t[1], 16.0 - f[0], 16.0 - f[1]],
        Dir::South => [f[0], 16.0 - t[1], t[0], 16.0 - f[1]],
        Dir::West => [f[2], 16.0 - t[1], t[2], 16.0 - f[1]],
        Dir::East => [16.0 - t[2], 16.0 - t[1], 16.0 - f[2], 16.0 - f[1]],
    }
}

fn lerp(a: f32, b: f32, s: f32) -> f32 {
    a + (b - a) * s
}

/// UV köşesi (s,t) için yüzdeki nokta; köşe sırası (0,0),(0,1),(1,1),(1,0).
fn face_point(d: Dir, f: [f32; 3], t: [f32; 3], s: f32, v: f32) -> [f32; 3] {
    match d {
        Dir::Up => [lerp(f[0], t[0], s), t[1], lerp(f[2], t[2], v)],
        Dir::Down => [lerp(f[0], t[0], s), f[1], lerp(t[2], f[2], v)],
        Dir::North => [lerp(t[0], f[0], s), lerp(t[1], f[1], v), f[2]],
        Dir::South => [lerp(f[0], t[0], s), lerp(t[1], f[1], v), t[2]],
        Dir::West => [f[0], lerp(t[1], f[1], v), lerp(f[2], t[2], s)],
        Dir::East => [t[0], lerp(t[1], f[1], v), lerp(t[2], f[2], s)],
    }
}

const CORNERS: [(f32, f32); 4] = [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)];

#[allow(clippy::too_many_arguments)]
fn make_quad(
    d: Dir,
    f: [f32; 3],
    t: [f32; 3],
    uv: [f32; 4],
    rotation: i32,
    texture: String,
    tint: bool,
    cull: Option<Dir>,
) -> Quad {
    let base = CORNERS.map(|(s, v)| [lerp(uv[0], uv[2], s) / 16.0, lerp(uv[1], uv[3], v) / 16.0]);
    let k = (rotation.rem_euclid(360) / 90) as usize;
    let uv = std::array::from_fn(|i| base[(i + k) % 4]);
    Quad {
        pos: CORNERS.map(|(s, v)| face_point(d, f, t, s, v).map(|c| c / 16.0)),
        uv,
        texture,
        tint,
        cull,
        shade_dir: d,
    }
}

/// Eleman dönüşü (`rotation`: origin + axis + angle + rescale), 0..16 biriminde.
fn rotate_element(p: [f32; 3], rot: &Value) -> [f32; 3] {
    let Some(origin) = vec3(rot.get("origin")) else {
        return p;
    };
    let angle = rot.get("angle").and_then(Value::as_f64).unwrap_or(0.0) as f32;
    if angle == 0.0 {
        return p;
    }
    let (a, b) = match rot.get("axis").and_then(Value::as_str) {
        Some("x") => (1, 2),
        Some("y") => (2, 0),
        Some("z") => (0, 1),
        _ => return p,
    };
    let rad = angle.to_radians();
    let (sin, cos) = rad.sin_cos();
    let mut d = [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
    let (da, db) = (d[a], d[b]);
    d[a] = da * cos - db * sin;
    d[b] = da * sin + db * cos;
    if rot.get("rescale").and_then(Value::as_bool).unwrap_or(false) {
        let scale = 1.0 / cos.abs().max(1e-3);
        d[a] *= scale;
        d[b] *= scale;
    }
    [d[0] + origin[0], d[1] + origin[1], d[2] + origin[2]]
}

/// Varyant dönüşü: önce x, sonra y (90° adımlarla), blok merkezi etrafında.
fn rotate_variant(p: [f32; 3], x: i32, y: i32, center: f32) -> [f32; 3] {
    let mut d = [p[0] - center, p[1] - center, p[2] - center];
    for _ in 0..(x.rem_euclid(360) / 90) {
        d = [d[0], d[2], -d[1]];
    }
    for _ in 0..(y.rem_euclid(360) / 90) {
        d = [-d[2], d[1], d[0]];
    }
    [d[0] + center, d[1] + center, d[2] + center]
}

fn rotate_dir(d: Dir, r: &ModelRef) -> Dir {
    let v = d.vector().map(|c| c as f32);
    Dir::from_vector(rotate_variant(v, r.x, r.y, 0.0))
}

fn element_quads(el: &Value, textures: &HashMap<String, String>, r: &ModelRef) -> Vec<Quad> {
    let (Some(f), Some(t)) = (vec3(el.get("from")), vec3(el.get("to"))) else {
        return Vec::new();
    };
    let Some(Value::Object(faces)) = el.get("faces") else {
        return Vec::new();
    };
    let rot = el.get("rotation");
    let mut out = Vec::new();
    for (name, face) in faces {
        let Some(d) = Dir::parse(name) else { continue };
        let tex = face
            .get("texture")
            .and_then(Value::as_str)
            .and_then(|v| texture_ref(textures, v))
            .unwrap_or_else(|| MISSING.to_owned());
        let uv = face
            .get("uv")
            .and_then(Value::as_array)
            .filter(|a| a.len() == 4)
            .and_then(|a| {
                Some([
                    a[0].as_f64()? as f32,
                    a[1].as_f64()? as f32,
                    a[2].as_f64()? as f32,
                    a[3].as_f64()? as f32,
                ])
            })
            .unwrap_or_else(|| default_uv(d, f, t));
        let face_rot = face.get("rotation").and_then(Value::as_i64).unwrap_or(0) as i32;
        let cull = face
            .get("cullface")
            .and_then(Value::as_str)
            .and_then(Dir::parse);
        let tint = face.get("tintindex").is_some();
        let mut q = make_quad(d, f, t, uv, face_rot, tex, tint, cull);
        // Konumlar şu an 0..1; dönüşler 0..16 biriminde yapılır.
        for p in &mut q.pos {
            let mut v = p.map(|c| c * 16.0);
            if let Some(rot) = rot {
                v = rotate_element(v, rot);
            }
            v = rotate_variant(v, r.x, r.y, 8.0);
            *p = v.map(|c| c / 16.0);
        }
        q.shade_dir = rotate_dir(d, r);
        q.cull = q.cull.map(|c| rotate_dir(c, r));
        if r.uvlock && (r.x != 0 || r.y != 0) {
            // Yaklaşık uvlock: doku dünyaya göre hizalı kalsın diye UV, dönmüş
            // yüzün konumundan yeniden hesaplanır.
            let pts = q.pos.map(|p| p.map(|c| c * 16.0));
            let lo = std::array::from_fn(|a| pts.iter().map(|p| p[a]).fold(f32::MAX, f32::min));
            let hi = std::array::from_fn(|a| pts.iter().map(|p| p[a]).fold(f32::MIN, f32::max));
            let uv = default_uv(q.shade_dir, lo, hi);
            q.uv =
                CORNERS.map(|(s, v)| [lerp(uv[0], uv[2], s) / 16.0, lerp(uv[1], uv[3], v) / 16.0]);
        }
        out.push(q);
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::schematic::resources::tests::{jar, png};

    pub(crate) fn st(text: &str) -> BlockState {
        let (name, props) = match text.split_once('[') {
            Some((n, rest)) => (n, rest.trim_end_matches(']')),
            None => (text, ""),
        };
        let mut props: Vec<(String, String)> = props
            .split(',')
            .filter_map(|kv| kv.split_once('='))
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect();
        props.sort();
        BlockState {
            name: name.to_owned(),
            props,
        }
    }

    const CUBE: &str = r##"{"parent":"block/block","elements":[{"from":[0,0,0],"to":[16,16,16],"faces":{
        "down":{"texture":"#down","cullface":"down"},"up":{"texture":"#up","cullface":"up"},
        "north":{"texture":"#north","cullface":"north"},"south":{"texture":"#south","cullface":"south"},
        "west":{"texture":"#west","cullface":"west"},"east":{"texture":"#east","cullface":"east"}}}]}"##;
    const CUBE_ALL: &str = r##"{"parent":"block/cube","textures":{"particle":"#all","down":"#all","up":"#all",
        "north":"#all","south":"#all","west":"#all","east":"#all"}}"##;
    /// Alt yarım blok + kuzeyde üst yarım (basit merdiven).
    const STAIRS: &str = r##"{"textures":{"particle":"#side"},"elements":[
        {"from":[0,0,0],"to":[16,8,16],"faces":{"down":{"texture":"#bottom","cullface":"down"},
          "up":{"texture":"#top"},"north":{"texture":"#side","cullface":"north"}}},
        {"from":[0,8,0],"to":[16,16,8],"faces":{"up":{"texture":"#top","cullface":"up"},
          "north":{"texture":"#side","cullface":"north"}}}]}"##;
    const POST: &str = r##"{"textures":{"t":"block/oak_planks"},"elements":[{"from":[6,0,6],"to":[10,16,10],
        "faces":{"up":{"texture":"#t"}}}]}"##;
    const SIDE: &str = r##"{"textures":{"t":"block/oak_planks"},"elements":[{"from":[7,12,10],"to":[9,15,16],
        "faces":{"east":{"texture":"#t"}}}]}"##;
    const CROSS: &str = r##"{"textures":{"t":"block/grass"},"elements":[{"from":[0.8,0,8],"to":[15.2,16,8],
        "rotation":{"origin":[8,8,8],"axis":"y","angle":45,"rescale":true},
        "faces":{"north":{"texture":"#t","tintindex":0}}}]}"##;

    pub(crate) fn fixture() -> (tempfile::TempDir, Resources) {
        let d = tempfile::tempdir().unwrap();
        let opaque = png(16, 16, [120, 120, 120, 255]);
        let holes = {
            let mut img = image::RgbaImage::from_pixel(16, 16, image::Rgba([200, 200, 255, 255]));
            img.put_pixel(3, 3, image::Rgba([0, 0, 0, 0]));
            let mut out = Vec::new();
            img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
                .unwrap();
            out
        };
        let tinted = png(16, 16, [255, 0, 0, 128]);
        let j = jar(
            &d.path().join("client.jar"),
            &[
                ("assets/minecraft/models/block/block.json", br#"{}"#),
                ("assets/minecraft/models/block/cube.json", CUBE.as_bytes()),
                ("assets/minecraft/models/block/cube_all.json", CUBE_ALL.as_bytes()),
                ("assets/minecraft/models/block/stone.json", br#"{"parent":"minecraft:block/cube_all","textures":{"all":"minecraft:block/stone"}}"#),
                ("assets/minecraft/models/block/glass.json", br#"{"parent":"block/cube_all","textures":{"all":"block/glass"}}"#),
                ("assets/minecraft/models/block/red_stained_glass.json", br#"{"parent":"block/cube_all","textures":{"all":"block/red_stained_glass"}}"#),
                ("assets/minecraft/models/block/oak_stairs.json", STAIRS.as_bytes()),
                ("assets/minecraft/models/block/fence_post.json", POST.as_bytes()),
                ("assets/minecraft/models/block/fence_side.json", SIDE.as_bytes()),
                ("assets/minecraft/models/block/grass_cross.json", CROSS.as_bytes()),
                ("assets/minecraft/models/block/chest.json", br#"{"textures":{"particle":"block/oak_planks"}}"#),
                ("assets/minecraft/blockstates/stone.json", br#"{"variants":{"":{"model":"minecraft:block/stone"}}}"#),
                ("assets/minecraft/blockstates/glass.json", br#"{"variants":{"":{"model":"block/glass"}}}"#),
                ("assets/minecraft/blockstates/red_stained_glass.json", br#"{"variants":{"":{"model":"block/red_stained_glass"}}}"#),
                ("assets/minecraft/blockstates/oak_stairs.json", br#"{"variants":{
                    "facing=north,half=bottom":{"model":"block/oak_stairs"},
                    "facing=east,half=bottom":{"model":"block/oak_stairs","y":90},
                    "facing=south,half=bottom":[{"model":"block/oak_stairs","y":180},{"model":"block/stone"}]}}"#),
                ("assets/minecraft/blockstates/oak_fence.json", br#"{"multipart":[
                    {"apply":{"model":"block/fence_post"}},
                    {"when":{"east":"true"},"apply":{"model":"block/fence_side"}},
                    {"when":{"west":"true"},"apply":{"model":"block/fence_side","y":180}},
                    {"when":{"OR":[{"north":"true"},{"south":"low|tall"}]},"apply":{"model":"block/fence_side","y":270}}]}"#),
                ("assets/minecraft/blockstates/short_grass.json", br#"{"variants":{"":{"model":"block/grass_cross"}}}"#),
                ("assets/minecraft/blockstates/chest.json", br#"{"variants":{"facing=north":{"model":"block/chest"}}}"#),
                ("assets/minecraft/textures/block/stone.png", &opaque),
                ("assets/minecraft/textures/block/oak_planks.png", &opaque),
                ("assets/minecraft/textures/block/grass.png", &holes),
                ("assets/minecraft/textures/block/glass.png", &holes),
                ("assets/minecraft/textures/block/red_stained_glass.png", &tinted),
                ("assets/minecraft/textures/block/water_still.png", &tinted),
            ],
        );
        let r = Resources::open(&[j]).unwrap();
        (d, r)
    }

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn cube_all_has_six_full_faces() {
        let (_d, r) = fixture();
        let mut m = BlockModels::new(&r);
        let b = m.bake(&st("minecraft:stone"));
        assert_eq!(b.kind, BlockKind::Normal);
        assert_eq!(b.quads.len(), 6);
        assert_eq!(b.full_faces, [true; 6]);
        assert_eq!(b.layer, Layer::Opaque);
    }

    #[test]
    fn parent_chain_and_texture_refs_resolve() {
        let (_d, r) = fixture();
        let mut m = BlockModels::new(&r);
        let b = m.bake(&st("minecraft:stone"));
        assert!(b.quads.iter().all(|q| q.texture == "minecraft:block/stone"));
    }

    #[test]
    fn variant_y_rotation_turns_stairs() {
        let (_d, r) = fixture();
        let mut m = BlockModels::new(&r);
        let north = m.bake(&st("minecraft:oak_stairs[facing=north,half=bottom]"));
        let east = m.bake(&st("minecraft:oak_stairs[facing=east,half=bottom]"));
        // Üst yarım kuzeyde (z < 0.5) → doğuya dönünce x > 0.5 tarafında.
        let top = |b: &BakedBlock| {
            b.quads
                .iter()
                .find(|q| q.pos.iter().all(|p| approx(p[1], 1.0)))
                .cloned()
                .unwrap()
        };
        assert!(top(&north).pos.iter().all(|p| p[2] <= 0.5 + 1e-4));
        assert!(top(&east).pos.iter().all(|p| p[0] >= 0.5 - 1e-4));
        // Kuzeye bakan cullface de doğuya döner.
        assert!(east.quads.iter().any(|q| q.cull == Some(Dir::East)));
        assert!(!east.quads.iter().any(|q| q.cull == Some(Dir::North)));
        // Varyant listesi: ilki kullanılır.
        let south = m.bake(&st("minecraft:oak_stairs[facing=south,half=bottom]"));
        assert_eq!(south.quads.len(), north.quads.len());
    }

    #[test]
    fn multipart_when_and_or() {
        let (_d, r) = fixture();
        let mut m = BlockModels::new(&r);
        let post_only = m.bake(&st(
            "minecraft:oak_fence[east=false,north=false,south=none,west=false]",
        ));
        assert_eq!(post_only.quads.len(), 1);
        let east = m.bake(&st(
            "minecraft:oak_fence[east=true,north=false,south=none,west=false]",
        ));
        assert_eq!(east.quads.len(), 2);
        let or = m.bake(&st(
            "minecraft:oak_fence[east=false,north=false,south=low,west=false]",
        ));
        assert_eq!(or.quads.len(), 2);
        assert_eq!(post_only.full_faces, [false; 6]);
    }

    #[test]
    fn element_rotation_rescale() {
        let (_d, r) = fixture();
        let mut m = BlockModels::new(&r);
        let b = m.bake(&st("minecraft:short_grass"));
        let q = &b.quads[0];
        assert!(q.tint);
        // 45° dönmüş + ölçeklenmiş çapraz yüz oyundaki gibi 0.05..0.95 arasını
        // kaplar (ölçeklenmeseydi yalnız ~0.64).
        let xs: Vec<f32> = q.pos.iter().map(|p| p[0]).collect();
        let zs: Vec<f32> = q.pos.iter().map(|p| p[2]).collect();
        let span = |v: &[f32]| {
            v.iter().cloned().fold(f32::MIN, f32::max) - v.iter().cloned().fold(f32::MAX, f32::min)
        };
        assert!(span(&xs) > 0.85 && span(&zs) > 0.85, "{xs:?} {zs:?}");
        assert_eq!(b.layer, Layer::Cutout);
    }

    #[test]
    fn renamed_block_becomes_gray_cube() {
        let (_d, r) = fixture();
        let mut m = BlockModels::new(&r);
        let b = m.bake(&st("minecraft:grass"));
        assert_eq!(b.kind, BlockKind::Missing);
        assert_eq!(b.quads.len(), 6);
        assert!(b.quads.iter().all(|q| q.texture == MISSING));
        assert_eq!(b.full_faces, [true; 6]);
    }

    #[test]
    fn builtin_entity_block_is_textured_box() {
        let (_d, r) = fixture();
        let mut m = BlockModels::new(&r);
        let b = m.bake(&st("minecraft:chest[facing=north]"));
        assert_eq!(b.kind, BlockKind::Normal);
        assert_eq!(b.quads.len(), 6);
        assert!(
            b.quads
                .iter()
                .all(|q| q.texture == "minecraft:block/oak_planks")
        );
        // İçeri çekik kutu: tam yüz yok, komşuları gizlemez.
        assert_eq!(b.full_faces, [false; 6]);
    }

    #[test]
    fn water_is_translucent_lowered() {
        let (_d, r) = fixture();
        let mut m = BlockModels::new(&r);
        let b = m.bake(&st("minecraft:water[level=0]"));
        assert_eq!(b.kind, BlockKind::Water);
        assert_eq!(b.layer, Layer::Translucent);
        let top = b.quads.iter().find(|q| q.shade_dir == Dir::Up).unwrap();
        assert!(top.pos.iter().all(|p| approx(p[1], 14.0 / 16.0)));
        assert!(top.tint);
    }

    #[test]
    fn layer_from_texture_alpha() {
        let (_d, r) = fixture();
        let mut m = BlockModels::new(&r);
        assert_eq!(m.bake(&st("minecraft:stone")).layer, Layer::Opaque);
        let glass = m.bake(&st("minecraft:glass"));
        assert_eq!(glass.layer, Layer::Cutout);
        // Saydam dokulu küp komşusunu gizlemez.
        assert_eq!(glass.full_faces, [false; 6]);
        assert_eq!(
            m.bake(&st("minecraft:red_stained_glass")).layer,
            Layer::Translucent
        );
    }

    #[test]
    fn invisible_blocks_have_no_quads() {
        let (_d, r) = fixture();
        let mut m = BlockModels::new(&r);
        for name in [
            "minecraft:air",
            "minecraft:barrier",
            "minecraft:light",
            "minecraft:structure_void",
        ] {
            assert!(m.bake(&st(name)).quads.is_empty(), "{name}");
        }
    }
}

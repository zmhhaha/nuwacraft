//! Self-contained glTF 2.0 with a fixed body primitive and fitted facial details.
use crate::geometry::Mesh;
use serde_json::{json, Value};

#[derive(Default)]
struct Buffers {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}
impl Buffers {
    fn view(&mut self, offset: usize, target: u32, mut accessor: Value) -> usize {
        let index = self.views.len();
        self.views.push(json!({
            "buffer":0, "byteOffset":offset, "byteLength":self.bin.len()-offset, "target":target
        }));
        accessor["bufferView"] = json!(index);
        self.accessors.push(accessor);
        index
    }
    fn vectors(&mut self, semantic: &str, values: &[[f32; 3]]) -> usize {
        let offset = self.bin.len();
        let mut accessor = json!({"componentType":5126, "count":values.len(), "type":"VEC3"});
        if semantic == "POSITION" {
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for p in values {
                for k in 0..3 {
                    min[k] = min[k].min(p[k]);
                    max[k] = max[k].max(p[k]);
                }
            }
            accessor["min"] = json!(min);
            accessor["max"] = json!(max);
        }
        for &channel in values.iter().flatten() {
            let value = if semantic == "COLOR_0" {
                channel.powf(2.2)
            } else {
                channel
            };
            self.bin.extend(value.to_le_bytes());
        }
        self.view(offset, 34962, accessor)
    }
    fn indices(&mut self, triangles: &[[u32; 3]]) -> usize {
        let offset = self.bin.len();
        for id in triangles.iter().flatten() {
            self.bin.extend(id.to_le_bytes());
        }
        self.view(
            offset,
            34963,
            json!({"componentType":5125,"count":triangles.len()*3,"type":"SCALAR"}),
        )
    }
}
pub fn export(mesh: &Mesh) -> Vec<u8> {
    encode(mesh, &crate::surface::refine(mesh))
}
/// Editable source topology for the offline evaluator.
pub fn template(mesh: &Mesh) -> Vec<u8> {
    encode(mesh, mesh)
}
fn encode(mesh: &Mesh, body: &Mesh) -> Vec<u8> {
    let mut b = Buffers::default();
    let positions = b.vectors("POSITION", &body.positions);
    let normals = b.vectors("NORMAL", &body.normals);
    let indices = b.indices(&body.triangles);
    let details = crate::eyes::fit(mesh);
    let detail_positions = b.vectors("POSITION", &details.points);
    let detail_normals = b.vectors("NORMAL", &details.normals);
    let detail_colors = b.vectors("COLOR_0", &details.colors);
    let detail_indices = b.indices(&details.triangles);
    let colors = b.vectors("COLOR_0", &body.colors);
    let hair = crate::hair::fit(mesh);
    let extra = if !hair.positions.is_empty() {
        let p = b.vectors("POSITION", &hair.positions);
        let n = b.vectors("NORMAL", &hair.normals);
        let c = b.vectors("COLOR_0", &hair.colors);
        let i = b.indices(&hair.triangles);
        Some(json!({"attributes":{"POSITION":p,"NORMAL":n,"COLOR_0":c},"indices":i,"material":2}))
    } else {
        None
    };
    let mut bin = b.bin;
    let mut doc = json!({
        "asset":{"version":"2.0","generator":concat!("NuwaCraft v",env!("CARGO_PKG_VERSION"))},
        "scene":0, "scenes":[{"nodes":[0]}], "nodes":[{"mesh":0,"name":"NuwaCraft body"}],
        "meshes":[{"primitives":[
            {"attributes":{"POSITION":positions,"NORMAL":normals,"COLOR_0":colors},"indices":indices,"material":0},
            {"attributes":{"POSITION":detail_positions,"NORMAL":detail_normals,"COLOR_0":detail_colors},"indices":detail_indices,"material":1}
        ]}],
        "materials":[
            {"name":"Tinted porcelain","pbrMetallicRoughness":{"metallicFactor":0.0,"roughnessFactor":0.78}},
            {"name":"Eyes, brows and lashes","doubleSided":true,"pbrMetallicRoughness":{"metallicFactor":0.0,"roughnessFactor":0.55}}
        ],
        "buffers":[{"byteLength":bin.len()}], "bufferViews":b.views,"accessors":b.accessors
    });
    if let Some(primitive) = extra {
        doc["meshes"][0]["primitives"]
            .as_array_mut()
            .unwrap()
            .push(primitive);
        doc["materials"].as_array_mut().unwrap().push(json!({"name":"Sculpted hair","doubleSided":true,"pbrMetallicRoughness":{"metallicFactor":0.0,"roughnessFactor":0.52}}));
    }
    let mut json = serde_json::to_vec(&doc).expect("finite evaluated mesh");
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let mut out = Vec::new();
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend(((12 + 8 + json.len() + 8 + bin.len()) as u32).to_le_bytes());
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(json);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(bin);
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn valid_chunk_structure_and_vertex_colors() {
        let mesh = crate::geometry::Pack::load()
            .unwrap()
            .evaluate(0., 0.)
            .unwrap();
        let data = export(&mesh);
        assert_eq!(&data[..4], b"glTF");
        assert_eq!(
            u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize,
            data.len()
        );
        let len = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
        let doc: serde_json::Value = serde_json::from_slice(&data[20..20 + len]).unwrap();
        assert!(doc["accessors"][0]["count"].as_u64().unwrap() > 13380);
        assert!(doc.get("skins").is_none());
        for primitive in doc["meshes"][0]["primitives"].as_array().unwrap() {
            let attrs = &primitive["attributes"];
            let count = |name: &str| {
                doc["accessors"][attrs[name].as_u64().unwrap() as usize]["count"]
                    .as_u64()
                    .unwrap()
            };
            assert_eq!(count("POSITION"), count("COLOR_0"));
            assert_eq!(count("POSITION"), count("NORMAL"));
        }
        assert_eq!(doc["nodes"].as_array().unwrap().len(), 1);
    }
}

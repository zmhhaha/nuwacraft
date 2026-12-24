//! Self-contained static glTF 2.0, containing only the evaluated body.
use crate::geometry::Mesh;
use serde_json::json;
pub fn export(mesh: &Mesh) -> Vec<u8> {
    let mut bin = Vec::new();
    for p in &mesh.positions {
        for v in p {
            bin.extend(v.to_le_bytes());
        }
    }
    let normal_offset = bin.len();
    for n in &mesh.normals {
        for v in n {
            bin.extend(v.to_le_bytes());
        }
    }
    let index_offset = bin.len();
    for t in &mesh.triangles {
        for i in t {
            bin.extend(i.to_le_bytes());
        }
    }
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in &mesh.positions {
        for i in 0..3 {
            min[i] = min[i].min(p[i]);
            max[i] = max[i].max(p[i]);
        }
    }
    let mut doc = json!({"asset":{"version":"2.0","generator":"NuwaCraft v0.2.1"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0,"name":"NuwaCraft body"}],"meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1},"indices":2,"material":0}]}],"materials":[{"name":"Matte jade clay","pbrMetallicRoughness":{"baseColorFactor":[0.22,0.53,0.43,1.0],"metallicFactor":0.0,"roughnessFactor":0.86}}],"buffers":[{"byteLength":bin.len()}],"bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":normal_offset,"target":34962},{"buffer":0,"byteOffset":normal_offset,"byteLength":index_offset-normal_offset,"target":34962},{"buffer":0,"byteOffset":index_offset,"byteLength":bin.len()-index_offset,"target":34963}],"accessors":[{"bufferView":0,"componentType":5126,"count":mesh.positions.len(),"type":"VEC3","min":min,"max":max},{"bufferView":1,"componentType":5126,"count":mesh.normals.len(),"type":"VEC3"},{"bufferView":2,"componentType":5125,"count":mesh.triangles.len()*3,"type":"SCALAR"}]});
    let eyes = crate::eyes::fit(mesh);
    for (k, attribute) in [&eyes.points, &eyes.normals, &eyes.colors]
        .iter()
        .enumerate()
    {
        let offset = bin.len();
        for &component in attribute.iter().flatten() {
            let f = if k == 2 {
                component.powf(2.2)
            } else {
                component
            };
            bin.extend(f.to_le_bytes());
        }
        doc["bufferViews"].as_array_mut().unwrap().push(
            json!({"buffer":0,"byteOffset":offset,"byteLength":bin.len()-offset,"target":34962}),
        );
        let mut accessor =
            json!({"bufferView":k+3,"componentType":5126,"count":attribute.len(),"type":"VEC3"});
        if k == 0 {
            let mut lo = [f32::INFINITY; 3];
            let mut hi = [f32::NEG_INFINITY; 3];
            for point in *attribute {
                for j in 0..3 {
                    lo[j] = lo[j].min(point[j]);
                    hi[j] = hi[j].max(point[j]);
                }
            }
            accessor["min"] = json!(lo);
            accessor["max"] = json!(hi);
        }
        doc["accessors"].as_array_mut().unwrap().push(accessor);
    }
    let offset = bin.len();
    for i in eyes.triangles.iter().flatten() {
        bin.extend(i.to_le_bytes());
    }
    doc["buffers"][0]["byteLength"] = json!(bin.len());
    doc["bufferViews"]
        .as_array_mut()
        .unwrap()
        .push(json!({"buffer":0,"byteOffset":offset,"byteLength":bin.len()-offset,"target":34963}));
    doc["accessors"].as_array_mut().unwrap().push(
        json!({"bufferView":6,"componentType":5125,"count":eyes.triangles.len()*3,"type":"SCALAR"}),
    );
    doc["materials"].as_array_mut().unwrap().push(json!({"name":"Jade eyes","doubleSided":true,"pbrMetallicRoughness":{"metallicFactor":0.0,"roughnessFactor":0.55}}));
    doc["meshes"][0]["primitives"]
        .as_array_mut()
        .unwrap()
        .push(json!({"attributes":{"POSITION":3,"NORMAL":4,"COLOR_0":5},"indices":6,"material":1}));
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
    fn valid_chunk_structure_and_body_only() {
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
        assert_eq!(doc["accessors"][0]["count"], 13380);
        assert!(doc.get("skins").is_none());
        assert_eq!(doc["nodes"].as_array().unwrap().len(), 1);
    }
}

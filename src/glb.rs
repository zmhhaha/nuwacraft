//! glTF 2.0 skin, orthographic camera and sampled skeletal motion.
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
        if target == 0 {
            self.views[index].as_object_mut().unwrap().remove("target");
        }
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

impl Buffers {
    fn floats<const N: usize>(&mut self, values: &[[f32; N]], kind: &str, target: u32) -> usize {
        let start = self.bin.len();
        for v in values.iter().flatten() {
            self.bin.extend(v.to_le_bytes());
        }
        self.view(
            start,
            target,
            json!({"componentType":5126,"count":values.len(),"type":kind}),
        )
    }
    fn joints(&mut self, values: &[[u16; 4]]) -> usize {
        let start = self.bin.len();
        for v in values.iter().flatten() {
            self.bin.extend(v.to_le_bytes());
        }
        self.view(
            start,
            34962,
            json!({"componentType":5123,"count":values.len(),"type":"VEC4"}),
        )
    }
}
pub fn export(mesh: &Mesh) -> Vec<u8> {
    encode(mesh, false, &[mesh.look.pose])
}
pub fn template(mesh: &Mesh) -> Vec<u8> {
    encode(mesh, true, &[])
}

/// A sequence uses a single character, a common mirror setting and full-strength poses.
/// Its default scene shows the first peak. Adjacent clips share their neutral frame.
pub fn sequence(mesh: &Mesh, poses: &[u8]) -> Result<Vec<u8>, String> {
    if !(1..=8).contains(&poses.len()) || poses.iter().any(|p| !(1..=8).contains(p)) {
        return Err("Expected 1 to 8 pose IDs in the range 1..8".into());
    }
    let mut first = mesh.clone();
    first.look.pose = poses[0];
    first.look.pose_amount = 1.;
    Ok(encode(&first, false, poses))
}

fn bind(doc: &mut Value, b: &mut Buffers, scene: &crate::scene::Scene, mesh: &Mesh, poses: &[u8]) {
    let bones = &scene.rig.bones;
    let mut inverse = vec![];
    let mut roots = vec![0];
    for (i, bone) in bones.iter().enumerate() {
        if bone.parent.is_none() {
            roots.push(i + 1);
        }
        let (offset, rotation) = crate::scene::local(bone, bones);
        let [x, y, z] = bone.rest;
        inverse.push([
            1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., -x, -y, -z, 1.,
        ]);
        let mut node = json!({"name":bone.name,"translation":offset,"rotation":rotation});
        let children: Vec<_> = bones
            .iter()
            .enumerate()
            .filter(|(_, child)| child.parent == Some(i))
            .map(|(id, _)| id + 1)
            .collect();
        if !children.is_empty() {
            node["children"] = json!(children);
        }
        doc["nodes"].as_array_mut().unwrap().push(node);
    }
    let ibm = b.floats(&inverse, "MAT4", 0);
    doc["skins"] = json!([{"name":"NuwaCraft","inverseBindMatrices":ibm,"joints":(1..=bones.len()).collect::<Vec<_>>()}]);
    doc["nodes"][0]["skin"] = json!(0);
    doc["cameras"] = json!([{"name":"InkPose front","type":"orthographic","orthographic":{"xmag":1.2,"ymag":1.2,"znear":0.01,"zfar":10.0}}]);
    roots.push(bones.len() + 1);
    doc["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"Front","camera":0,"translation":[0,1.02,4]}));
    doc["scenes"][0]["nodes"] = json!(roots);
    doc["extras"]["nuwacraft"] = scene.exchange();
    if mesh.look.pose == 0 || mesh.look.pose_amount == 0. {
        return;
    }
    doc["extras"]["nuwacraft"]["sequence"] = json!(poses);
    let mut frames = Vec::with_capacity(poses.len() * 9);
    let mut order = vec![0];
    for &pose in poses {
        let offset = frames.len();
        for i in 0..=8 {
            frames.push(crate::rig::solve(mesh, pose, mesh.look.pose_amount * i as f32 / 8.).bones);
        }
        order.extend([1, 2, 3, 4, 5, 6, 7, 8, 8, 7, 6, 5, 4, 3, 2, 1, 0].map(|i| offset + i));
    }
    let times: Vec<_> = (0..order.len()).map(|i| [i as f32 * 0.125]).collect();
    let input = b.floats(&times, "SCALAR", 0);
    b.accessors[input]["min"] = json!([0.]);
    b.accessors[input]["max"] = json!([times.last().unwrap()[0]]);
    let mut channels = vec![];
    let mut samplers = vec![];
    for i in 0..bones.len() {
        let transforms: Vec<_> = order
            .iter()
            .map(|&k| crate::scene::local(&frames[k][i], &frames[k]))
            .collect();
        let (pos, rot): (Vec<_>, Vec<_>) = transforms.into_iter().unzip();
        for (path, output) in [
            ("translation", b.floats(&pos, "VEC3", 0)),
            ("rotation", b.floats(&rot, "VEC4", 0)),
        ] {
            channels.push(json!({"sampler":samplers.len(),"target":{"node":i+1,"path":path}}));
            samplers.push(json!({"input":input,"output":output,"interpolation":"LINEAR"}));
        }
    }
    doc["animations"] =
        json!([{"name":"NuwaCraft motion","channels":channels,"samplers":samplers}]);
}

fn encode(mesh: &Mesh, template: bool, poses: &[u8]) -> Vec<u8> {
    let scene = crate::scene::Scene::new(mesh, template);
    let mut b = Buffers::default();
    let mut primitives = vec![];
    let mut materials = vec![];
    let mut body_color = None;
    for (i, part) in scene.parts.iter().enumerate() {
        let r = part.start..part.end;
        let p = b.vectors("POSITION", &scene.body.positions[r.clone()]);
        let n = b.vectors("NORMAL", &scene.body.normals[r.clone()]);
        let c = if i == 0 {
            0
        } else {
            b.vectors("COLOR_0", &scene.body.colors[r.clone()])
        };
        let t = b.indices(&part.triangles);
        primitives.push(
            json!({"attributes":{"POSITION":p,"NORMAL":n,"COLOR_0":c},"indices":t,"material":i}),
        );
        let roughness = match part.name {
            "hair" => 0.52,
            "eyes" => 0.55,
            "garment" => 0.92,
            _ => 0.78,
        };
        materials.push(json!({"name":part.name,"doubleSided":i!=0,"pbrMetallicRoughness":{"metallicFactor":0.,"roughnessFactor":roughness}}));
        if i == 1 {
            body_color = Some(b.vectors("COLOR_0", &scene.body.colors[..scene.parts[0].end]));
        }
    }
    primitives[0]["attributes"]["COLOR_0"] = json!(body_color.unwrap());
    if !template {
        for (part, primitive) in scene.parts.iter().zip(&mut primitives) {
            let r = part.start..part.end;
            primitive["attributes"]["JOINTS_0"] = json!(b.joints(&scene.joints[r.clone()]));
            primitive["attributes"]["WEIGHTS_0"] =
                json!(b.floats(&scene.weights[r], "VEC4", 34962));
        }
    }
    let mut doc = json!({
        "asset":{"version":"2.0","generator":concat!("NuwaCraft v",env!("CARGO_PKG_VERSION"))},
        "scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0,"name":"NuwaCraft body"}],
        "meshes":[{"primitives":primitives}],"materials":materials
    });
    if !template {
        bind(&mut doc, &mut b, &scene, mesh, poses);
    }
    let mut bin = b.bin;
    doc["buffers"] = json!([{"byteLength":bin.len()}]);
    doc["bufferViews"] = Value::Array(b.views);
    doc["accessors"] = Value::Array(b.accessors);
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
        assert_eq!(doc["skins"][0]["joints"].as_array().unwrap().len(), 163);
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
        assert_eq!(doc["nodes"].as_array().unwrap().len(), 165);
    }
}

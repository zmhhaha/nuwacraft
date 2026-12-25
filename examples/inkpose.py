"""Read a NuwaCraft 0.5 or 1.0 GLB and render its selected pose with InkPose's 3D experiment.

Python 3.10+, numpy, scipy, Pillow. Only load InkPose from a trusted checkout.
This example intentionally handles just the packed accessors emitted by NuwaCraft.
"""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import struct
import sys

import numpy as np
from scipy.spatial.transform import Rotation


def read_glb(path):
    raw = path.read_bytes()
    magic, version, total, size, kind = struct.unpack_from("<4sIII4s", raw)
    if (magic, version, total, kind) != (b"glTF", 2, len(raw), b"JSON"):
        raise ValueError("Invalid GLB header")
    doc = json.loads(raw[20:20+size])
    start = 28 + size
    if raw[start-4:start] != b"BIN\0" or doc["extras"]["nuwacraft"]["version"] not in ("0.5.0", "1.0.0"):
        raise ValueError("Expected NuwaCraft 0.5 or 1.0 GLB")

    def read(index):
        entry = doc["accessors"][index]
        view = doc["bufferViews"][entry["bufferView"]]
        n = {"SCALAR": 1, "VEC3": 3, "VEC4": 4, "MAT4": 16}[entry["type"]]
        dtype = np.dtype({5123: "<u2", 5125: "<u4", 5126: "<f4"}[entry["componentType"]])
        if "byteStride" in view or entry["count"] * n * dtype.itemsize != view["byteLength"]:
            raise ValueError("Expected packed accessor")
        off = start + view.get("byteOffset", 0)
        return np.frombuffer(raw, dtype, entry["count"]*n, off).reshape(-1, n)

    return doc, read


def matrices(doc, read, frame):
    nodes = [dict(n) for n in doc["nodes"]]
    time = 0.
    if frame is not None:
        if not doc.get("animations"):
            raise ValueError("This GLB contains a static pose only")
        animation = doc["animations"][0]
        count = len(read(animation["samplers"][0]["input"]))
        if not 0 <= frame < count:
            raise ValueError(f"Frame must be in 0..{count-1}")
        for channel in animation["channels"]:
            sampler = animation["samplers"][channel["sampler"]]
            target = channel["target"]
            time = float(read(sampler["input"])[frame, 0])
            nodes[target["node"]][target["path"]] = read(sampler["output"])[frame]
    world = np.zeros((len(nodes), 4, 4))

    def visit(index, parent):
        node = nodes[index]
        local = np.eye(4)
        local[:3, :3] = Rotation.from_quat(node.get("rotation", [0, 0, 0, 1])).as_matrix()
        local[:3, 3] = node.get("translation", [0, 0, 0])
        world[index] = parent @ local
        for child in node.get("children", []):
            visit(child, world[index])

    for root in doc["scenes"][doc["scene"]]["nodes"]:
        visit(root, np.eye(4))
    return world, time


def project(vertices, camera):
    # GLB matrices are column-major. NDC has y up, SVG has y down.
    view = np.array(camera["view"]).reshape(4, 4).T
    projection = np.array(camera["projection"]).reshape(4, 4).T
    eye = vertices @ view[:3, :3].T + view[:3, 3]
    ndc = eye @ projection[:3, :3].T + projection[:3, 3]
    pixels = (ndc[:, :2]*[1, -1]+1) * [camera["width"]/2, camera["height"]/2]
    # Adapt to the fixed screen transform in experiments/pose3d/project.py.
    return np.column_stack(((pixels[:, 0]-500)/450, (924-pixels[:, 1])/450, eye[:, 2]))


def component(material, name):
    if material in ("hair", "eyes"):
        return material
    side = "left-" if name.endswith(".L") else "right-"
    if name.startswith(("upperarm", "lowerarm", "shoulder")):
        return side + ("sleeve" if material == "garment" else "arm")
    if name.startswith(("finger", "metacarpal", "wrist")):
        return side+"hand"
    if name.startswith(("upperleg", "lowerleg")):
        return side+"trousers"
    if name.startswith(("toe", "foot")):
        return side+"shoe"
    if material == "garment":
        return "jacket"
    if name.startswith(("root", "pelvis", "spine", "breast", "clavicle")):
        return "torso"
    return "face"


def garment_panels(vertices, faces, colors, palette):
    # These are solid sRGB panel colors, stored in linear form in COLOR_0.
    # Distinguishing the actual seams avoids outlining the jagged bone-weight
    # transitions at the pelvis and shoulder.
    delta = colors[:, None, :] - np.asarray(palette)[None, :, :]**2.2
    ids = np.argmin(np.sum(delta*delta, axis=2), axis=1)[faces]
    mat = np.where(ids[:, 1] == ids[:, 2], ids[:, 1], ids[:, 0])
    x, y, _ = vertices[faces].mean(axis=1).T
    side = np.where(x >= 0, "left-", "right-")
    leg = np.char.add(side, "trousers")
    trim = np.where(y < .4*vertices[:, 1].max(), "gaiter", "cuff")
    straps = np.where((np.abs(x) < .24*vertices[:, 1].max()) & (y > .4*vertices[:, 1].max()),
                       "belt", np.char.add(side, trim))
    return np.choose(mat, ["jacket", leg, "piping", straps, "detail", np.char.add(side, "shoe")])


def prepare(doc, read, frame=None):
    meta = doc["extras"]["nuwacraft"]
    camera, skin = meta["camera"], doc["skins"][0]
    if camera["width"] != 1000 or camera["height"] != 1000:
        raise ValueError("InkPose example expects 1000 by 1000")
    world, time = matrices(doc, read, frame)
    joints = world[skin["joints"]]
    pos = joints[:, :3, 3]
    named = [doc["nodes"][i]["name"] for i in skin["joints"]]
    if named != [b["name"] for b in meta["joints"]]:
        raise ValueError("Joint order differs from extras")
    camera_node = next(i for i, n in enumerate(doc["nodes"]) if "camera" in n)
    np.testing.assert_allclose(np.linalg.inv(world[camera_node]), np.array(camera["view"]).reshape(4, 4).T)
    inverse = read(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
    palette = joints @ inverse
    signature = hashlib.sha256()
    parts, floor, outside = {}, {}, False
    for prim in doc["meshes"][0]["primitives"]:
        attrs = prim["attributes"]
        material = doc["materials"][prim["material"]]["name"]
        v = read(attrs["POSITION"])
        signature.update(v.tobytes())
        signature.update(read(attrs["COLOR_0"]).tobytes())
        f = read(prim["indices"]).reshape(-1, 3)
        j, w = read(attrs["JOINTS_0"]), read(attrs["WEIGHTS_0"])
        transform = np.einsum("vi,vijk->vjk", w, palette[j])
        posed = np.einsum("vij,vj->vi", transform[:, :3, :3], v)+transform[:, :3, 3]
        outside |= bool(np.any(np.abs(posed[:, 0]) > 1.2) or np.any(np.abs(posed[:, 1]-1.02) > 1.2))
        points = project(posed, camera)
        # Majority vote on the three corners avoids an arbitrary dependence on winding.
        labels = np.array([component(material, name) for name in named])
        primary = labels[j[np.arange(len(j)), w.argmax(axis=1)]]
        a, b, c = primary[f].T
        names = np.where(b == c, b, a)
        if material == "garment":
            names = garment_panels(v, f, read(attrs["COLOR_0"]), meta["garmentPaletteSrgb"])
        for name in np.unique(names):
            faces = f[names == name]
            used, index = np.unique(faces.ravel(), return_inverse=True)
            part = parts.setdefault(str(name), ([], []))
            part[1].append(index.reshape(-1, 3)+sum(map(len, part[0])))
            part[0].append(points[used])
            if name.endswith("-shoe"):
                side = "L" if name.startswith("left") else "R"
                low = posed[used, 1].min()
                floor[side] = min(floor.get(side, np.inf), float(low))
    scene = {name: (np.vstack(v), np.vstack(f)) for name, (v, f) in parts.items()}
    projected = project(pos, camera)[:, :2]*[450, -450]+[500, 924]
    sequence = meta.get("sequence", [meta["pose"]])
    pose = meta["pose"] if frame is None else sequence[min(frame//17, len(sequence)-1)]
    report = dict(version=meta["version"], pose=pose, bindSha256=signature.hexdigest(),
                  frame=meta["frame"] if frame is None else frame,
                  seconds=meta["seconds"] if frame is None else time,
                  jointsPx=dict(zip(named, projected.tolist())), floorMeters=floor, outside=outside)
    if frame is None or frame == meta["frame"]:
        expected = np.array([b["position"] for b in meta["joints"]])
        xy = (expected[:, :2]-camera["center"][:2])*[1, -1]*1000/camera["span"]+500
        report["jointErrorPx"] = float(np.linalg.norm(xy-projected, axis=1).max())
        if report["jointErrorPx"] > .01 or outside != camera["outside"]:
            raise ValueError("Inconsistent projection")
        for foot in meta["feet"]:
            if abs(floor[foot["side"]]-foot["position"][1]) > .015:
                raise ValueError("Shoe and foot disagree by more than 15 mm")
            if foot["support"] and abs(floor[foot["side"]]) > .004:
                raise ValueError("Support foot is off the ground")
    return scene, report


def render(renderer, path, frame=None, scale=1):
    scene, report = prepare(*read_glb(path), frame)
    data = renderer.render(scene, scale=scale)
    valid = data.ids >= 0
    if not np.isfinite(data.depth[valid]).all() or not valid.any():
        raise ValueError("Invalid depth buffer")
    report["visiblePixels"] = {name: int((data.ids == i).sum()) for i, name in enumerate(data.names)}
    # Sample projected vertices at the nearest pixel. A different, nearer component
    # is evidence of a hidden point, not a second visible outline at that pixel.
    hidden = {}
    for i, (name, (vertices, _)) in enumerate(scene.items()):
        xy = (vertices[:, :2]*[450, -450]+[500, 924])*scale
        x, y = xy.astype(int).clip(0, data.ids.shape[0]-1).T
        ids = data.ids[y, x]
        mask = (ids != i) & (data.depth[y, x] > vertices[:, 2] + .01)
        if mask.any():
            hidden[name] = int(mask.sum())
    report["occludedVertices"] = hidden
    stem = path.stem + "-inkpose" + ("" if frame is None else f"-{frame:02}")
    target = path.with_name(stem+".svg")
    target.write_text(data.svg, encoding="utf-8")
    target.with_suffix(".json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    data.image.save(target.with_suffix(".png"))
    print(target, report["floorMeters"], "outside", report["outside"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ink-pose", type=Path, required=True, help="Trusted InkPose checkout")
    parser.add_argument("--scale", type=int, choices=(1, 2), default=1)
    parser.add_argument("--frame", type=int, help="Optional sample of an animated GLB")
    parser.add_argument("models", type=Path, nargs="+")
    args = parser.parse_args()
    path = args.ink_pose / "experiments/pose3d/project.py"
    if not path.is_file():
        parser.error(f"Missing InkPose 3D renderer at {path}")
    spec = importlib.util.spec_from_file_location("inkpose_project", path)
    renderer = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = renderer
    spec.loader.exec_module(renderer)
    for model in args.models:
        render(renderer, model, args.frame, args.scale)


if __name__ == "__main__":
    main()

"""Optional NuwaCraft/InkPose integration test, using the real downstream renderer."""
import json
from pathlib import Path
import subprocess
import sys
from xml.etree import ElementTree as ET

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/"examples"))
from inkpose import matrices, prepare, read_glb  # noqa: E402


def verify(folder):
    digests = []
    for name in ["pose4", "pose5", "pose6", "second"]:
        path = folder/name/"model.glb"
        doc, read = read_glb(path)
        meta = doc["extras"]["nuwacraft"]
        assert meta["frame"] == 8 and meta["seconds"] == 1
        scene, report = prepare(doc, read)
        peak, sample = prepare(doc, read, frame=8)
        assert sample["seconds"] == 1 and not report["outside"]
        for key, (points, faces) in scene.items():
            np.testing.assert_allclose(peak[key][0], points, rtol=0, atol=1e-5)
            np.testing.assert_array_equal(peak[key][1], faces)
        digests.append(report["bindSha256"])
        trajectory = np.stack([matrices(doc, read, i)[0] for i in range(18)])
        np.testing.assert_allclose(trajectory, trajectory[::-1], rtol=0, atol=1e-6)
        if meta["pose"] in (5, 6):
            support = next(i for i, n in enumerate(doc["nodes"]) if n["name"] == "foot.R")
            assert np.max(np.abs(trajectory[:, support] - trajectory[0, support])) < 1e-5
        saved = json.loads(path.with_name("model-inkpose.json").read_text("utf-8"))
        assert saved["bindSha256"] == report["bindSha256"]
        assert saved["jointsPx"] == report["jointsPx"]
        assert saved["visiblePixels"]["jacket"] > 100 and saved["occludedVertices"]["jacket"] > 0
        svg = ET.parse(path.with_name("model-inkpose.svg")).getroot()
        assert svg.attrib["viewBox"] == "0 0 1000 1000"
        paths = svg.findall(".//{http://www.w3.org/2000/svg}path")
        assert any(p.get("id") == "silhouette" and p.get("d") for p in paths)
        assert {"jacket", "hair", "belt"} <= {p.get("data-name") for p in paths}
        print(name, "joint error (px)", report["jointErrorPx"], "soles (m)", report["floorMeters"])
    assert len(set(digests[:3])) == 1 and digests[3] != digests[0]


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit("usage: python tests/handoff.py EXE INKPOSE_CHECKOUT OUTPUT_DIR")
    exe, checkout, output = map(Path, sys.argv[1:])
    models = []
    for key, preset, pose in [("pose4", "willow", 4), ("pose5", "willow", 5),
                              ("pose6", "willow", 6), ("second", "stone", 4)]:
        subprocess.run([exe.resolve(), "render", output/key, "--preset", preset, f"pose={pose}"], check=True)
        models.append(output/key/"model.glb")
    subprocess.run([sys.executable, Path(__file__).resolve().parents[1]/"examples/inkpose.py",
                    "--ink-pose", checkout, *models], check=True)
    verify(output)
    # The third peak of a multi-pose file must coincide with the single kick,
    # including the nonzero sample offset used by the InkPose adapter.
    combined = output/"combo"
    subprocess.run([exe.resolve(), "sequence", combined, "4,7,6", "--preset", "willow"], check=True)
    doc, read = read_glb(combined/"model.glb")
    assert doc["extras"]["nuwacraft"]["sequence"] == [4, 7, 6]
    assert len(read(doc["animations"][0]["samplers"][0]["input"])) == 52
    _, kick = prepare(doc, read, frame=42)
    _, single = prepare(*read_glb(output/"pose6"/"model.glb"))
    assert kick["pose"] == 6 and kick["seconds"] == 5.25
    for key, point in single["jointsPx"].items():
        np.testing.assert_allclose(kick["jointsPx"][key], point, atol=.001, rtol=0)
    for mirrored in (0, 1):
        folder = output/f"empty-{mirrored}"
        subprocess.run([exe.resolve(), "render", folder, "--preset", "willow", "pose=8",
                        f"pose_mirror={mirrored}"], check=True)
        _, stance = prepare(*read_glb(folder/"model.glb"))
        assert not stance["outside"]
        assert max(abs(v) for v in stance["floorMeters"].values()) < .004
        assert abs(stance["floorMeters"]["L" if mirrored else "R"]) < 1e-5

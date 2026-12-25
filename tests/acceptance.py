"""Offline black-box acceptance: python tests/acceptance.py PATH_TO_BINARY."""
import base64
import hashlib
import json
import pathlib
import queue
import struct
import subprocess
import sys
import tempfile
import threading
import unittest
from urllib.parse import urlsplit
from urllib.request import url2pathname


BINARY = pathlib.Path(sys.argv.pop(1)).resolve() if len(sys.argv) > 1 else None
QA_DIR = pathlib.Path(__file__).resolve().parent.parent / "output" / "qa023"
QA_DIR.mkdir(parents=True, exist_ok=True)
tempfile.tempdir = str(QA_DIR)
OLD_KEYS = "face_shape face_width cheeks eye_spacing jaw_width chin_depth nose_width nose_depth mouth_width height_cm shoulder_width arm_length leg_length eye_size eye_y eye_opening eye_inner eye_outer eyelid_height eyelid_curve eye_bag eye_bag_height brow_height brow_depth brow_angle temple forehead_depth cheekbones cheek_volume cheek_height chin_height chin_cleft jaw_depth nose_tip_angle nose_tip_width nose_flare nostril_width nostril_angle nose_bridge nose_height nose_length mouth_y mouth_depth lip_upper lip_lower mouth_corners cupid_bow cupid_width philtrum ear_size".split()
NEW_KEYS = "gaze_x gaze_y iris_size iris_hue brow_thickness lash_length skin_tone skin_warmth lip_tint".split()
V023_KEYS = "hair_style hair_volume hair_color skin_softness".split()
ACTION_KEYS = "blink jaw_open smile brow_mood pose pose_amount outfit cloth_color".split()
BODY_KEYS = "neck_width chest_width waist_width hip_width arm_girth thigh_girth calf_girth torso_depth".split()
DIRECTION_KEYS = "pose_mirror head_yaw head_pitch hand_left hand_right".split()
V12_KEYS = "orbital_rim malar_arch cheek_hollow jaw_angle chin_taper nasal_root".split()
MORPH_FACE = "midface_length orbital_depth cheek_lift nose_profile lip_profile jaw_contour".split()
MORPH_BODY = "shoulder_slope deltoids upper_arm_shape pectorals back_v core_definition quadriceps calf_shape".split()
MORPH_KEYS = MORPH_FACE + MORPH_BODY
PACK_DIGEST = "cc06e51f227b2d5dd06f66806dcbf3314bfd49536348849e3c3f3b4b80124a02"


def glb_accessors(data):
    size = struct.unpack_from("<I", data, 12)[0]
    doc = json.loads(data[20:20 + size])
    blob = data[28 + size:]
    def read(index):
        a = doc["accessors"][index]
        v = doc["bufferViews"][a["bufferView"]]
        assert a["componentType"] == 5126 and a["type"] == "VEC3"
        start = v.get("byteOffset", 0) + a.get("byteOffset", 0)
        stride = v.get("byteStride", 12)
        return [struct.unpack_from("<3f", blob, start + i * stride) for i in range(a["count"])]
    return doc, read


def glb_positions(data):
    """Extract float POSITION accessors, preserving primitive and vertex order."""
    if data[:4] != b"glTF" or struct.unpack_from("<I", data, 8)[0] != len(data):
        raise AssertionError("Invalid GLB header")
    chunks = {}
    offset = 12
    while offset < len(data):
        size, kind = struct.unpack_from("<I4s", data, offset)
        offset += 8
        chunks[kind] = data[offset:offset + size]
        offset += size
    doc = json.loads(chunks[b"JSON"])
    blob = chunks[b"BIN\x00"]
    points = []
    for mesh in doc["meshes"]:
        for primitive in mesh["primitives"]:
            accessor = doc["accessors"][primitive["attributes"]["POSITION"]]
            assert accessor["componentType"] == 5126 and accessor["type"] == "VEC3"
            view = doc["bufferViews"][accessor["bufferView"]]
            assert view.get("buffer", 0) == 0
            start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
            stride = view.get("byteStride", 12)
            points.extend(struct.unpack_from("<3f", blob, start + i * stride)
                          for i in range(accessor["count"]))
    assert points, "GLB contains no positions"
    return points


class Client:
    def __init__(self, binary, directory):
        self.log = tempfile.TemporaryFile(mode="w+t", encoding="utf-8")
        self.proc = subprocess.Popen(
            [str(binary), "mcp", "--data-dir", str(directory)],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.log,
            text=True, encoding="utf-8", bufsize=1,
        )
        self.lines = queue.Queue()
        threading.Thread(target=self._read, daemon=True).start()
        self.serial = 0
        init = self.request("initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
                                           "clientInfo": {"name": "acceptance", "version": "1"}})
        assert init["protocolVersion"] == "2025-11-25", init
        self.server_info = init["serverInfo"]
        self.notify("notifications/initialized")

    def _read(self):
        for line in self.proc.stdout:
            self.lines.put(line)
        self.lines.put(None)

    def send(self, message):
        self.proc.stdin.write(json.dumps(message, ensure_ascii=False, allow_nan=False) + "\n")
        self.proc.stdin.flush()

    def notify(self, method):
        self.send({"jsonrpc": "2.0", "method": method})

    def request(self, method, params):
        self.serial += 1
        self.send({"jsonrpc": "2.0", "id": self.serial, "method": method, "params": params})
        try:
            line = self.lines.get(timeout=120)
        except queue.Empty:
            raise AssertionError("MCP response timed out: " + method)
        if line is None:
            self.log.seek(0)
            raise AssertionError("MCP exited: " + self.log.read())
        response = json.loads(line)
        assert response.get("jsonrpc") == "2.0" and response.get("id") == self.serial, response
        assert "error" not in response, response
        return response["result"]

    def call(self, tool_name, **arguments):
        return self.request("tools/call", {"name": tool_name, "arguments": arguments})

    def ok(self, tool_name, **arguments):
        result = self.call(tool_name, **arguments)
        assert not result.get("isError", False), (tool_name, result)
        assert isinstance(result.get("structuredContent"), dict), (tool_name, result)
        return result["structuredContent"]

    def error(self, tool_name, code=None, **arguments):
        result = self.call(tool_name, **arguments)
        assert result.get("isError") is True, (tool_name, result)
        details = result.get("structuredContent")
        assert isinstance(details, dict) and details.get("code"), result
        if code is not None:
            assert details["code"] == code, details
        return details

    def close(self):
        self.proc.stdin.close()
        try:
            self.proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait()
        self.proc.stdout.close()
        self.log.close()


class Acceptance(unittest.TestCase):
    def test_v021_controls_and_migration(self):
        groups = {
            "face": {"face_width", "face_shape", "cheeks", "jaw_width", "chin_depth", "cheekbones", "cheek_volume", "cheek_height", "chin_height", "chin_cleft", "jaw_depth", "ear_size"},
            "eyes": {"eye_spacing", "eye_size", "eye_y", "eye_opening", "eye_inner", "eye_outer", "eyelid_height", "eyelid_curve", "eye_bag", "eye_bag_height"},
            "brow": {"brow_height", "brow_depth", "brow_angle", "temple", "forehead_depth"},
            "nose": {"nose_width", "nose_depth", "nose_tip_angle", "nose_tip_width", "nose_flare", "nostril_width", "nostril_angle", "nose_bridge", "nose_height", "nose_length"},
            "mouth": {"mouth_width", "mouth_y", "mouth_depth", "lip_upper", "lip_lower", "mouth_corners", "cupid_bow", "cupid_width", "philtrum"},
            "body": {"shoulder_width", "arm_length", "leg_length", "height_cm"},
        }
        old_keys = set().union(*groups.values())
        self.assertEqual(len(old_keys), 50)
        groups["body"].update(BODY_KEYS)
        groups["face"].update(V12_KEYS + MORPH_FACE)
        groups["body"].update(MORPH_BODY)
        all_keys = old_keys | set(NEW_KEYS) | set(V023_KEYS) | set(ACTION_KEYS) | set(BODY_KEYS) | set(DIRECTION_KEYS) | set(V12_KEYS) | set(MORPH_KEYS)
        with tempfile.TemporaryDirectory(prefix="nuwacraft-v021-") as tmp:
            root = pathlib.Path(tmp).resolve()
            client = Client(BINARY, root)
            try:
                listing = client.ok("list_parameters", pack_id="mh-reference")
                all_params = {p["name"]: p for p in listing["parameters"]}
                self.assertEqual(set(all_params), all_keys)
                self.assertEqual([p["name"] for p in listing["parameters"]], OLD_KEYS + NEW_KEYS + V023_KEYS + ACTION_KEYS + BODY_KEYS + DIRECTION_KEYS + V12_KEYS + MORPH_KEYS)
                self.assertEqual(listing["digest"], PACK_DIGEST)
                for key in MORPH_KEYS:
                    p = all_params[key]
                    self.assertEqual((p["group"], p["min"], p["max"], p["default"]), ("face" if key in MORPH_FACE else "body", -1, 1, 0), key)
                    self.assertFalse(p["morph"]["external"], key)
                for key in V12_KEYS:
                    p = all_params[key]
                    self.assertEqual((p["group"], p["min"], p["max"], p["default"]), ("face", -1, 1, 0), key)
                for key in NEW_KEYS:
                    p = all_params[key]
                    self.assertEqual((p["min"], p["max"], p["default"]), (-1, 1, 0), key)
                    self.assertEqual(p["group"], "look" if key in NEW_KEYS[:6] else "skin")
                for key in V023_KEYS:
                    p = all_params[key]
                    self.assertEqual((p["min"], p["max"], p["default"]), (0, 4, 0) if key == "hair_style" else (-1, 1, 0), key)
                    self.assertEqual(p["group"], "skin" if key == "skin_softness" else "hair")
                for group, keys in (("look", NEW_KEYS[:6]), ("skin", NEW_KEYS[6:] + ["skin_softness"]), ("hair", V023_KEYS[:3])):
                    result = client.ok("list_parameters", pack_id="mh-reference", group=group)
                    self.assertEqual([p["name"] for p in result["parameters"]], keys)
                for group, expected in groups.items():
                    result = client.ok("list_parameters", pack_id="mh-reference", group=group)
                    self.assertEqual({p["name"] for p in result["parameters"]}, expected, group)
                state = client.ok("create_character", pack_id="mh-reference", name="control checks")
                cid = state["character_id"]

                def get():
                    return client.ok("get_character", character_id=cid)

                def edit(values):
                    client.ok("edit_character", character_id=cid, if_revision=get()["revision"], values=values)

                def positions():
                    result = client.ok("export_character", character_id=cid, revision=get()["revision"], format="glb")
                    uri = urlsplit(result["uri"])
                    self.assertEqual(uri.scheme, "file")
                    path = pathlib.Path(url2pathname(uri.path)).resolve()
                    self.assertTrue(path.is_relative_to(root))
                    return glb_positions(path.read_bytes())

                neutral = positions()
                cutoff = min(p[1] for p in neutral) + 0.7 * (max(p[1] for p in neutral) - min(p[1] for p in neutral))
                below = [i for i, point in enumerate(neutral) if point[1] < cutoff]
                self.assertTrue(below)
                for group, names in groups.items():
                    for key in sorted(names):
                        with self.subTest(group=group, parameter=key):
                            info = all_params[key]
                            edit({key: info["min"]})
                            min_points = positions()
                            min_height = get()["measurements"]["height_cm"]
                            edit({key: info["max"]})
                            max_points = positions()
                            max_height = get()["measurements"]["height_cm"]
                            self.assertEqual(len(min_points), len(max_points))
                            displacement = max(abs(a - b) for p, q in zip(min_points, max_points) for a, b in zip(p, q))
                            self.assertGreater(displacement, 1e-6, key)
                            if group != "body":
                                self.assertAlmostEqual(min_height, max_height, delta=0.00001, msg=key)
                                for index in below:
                                    for a, b in zip(min_points[index], max_points[index]):
                                        self.assertAlmostEqual(a, b, delta=1e-6, msg=key)
                            edit({key: info["default"]})

                combo = dict(zip(V12_KEYS, (0.7, -0.5, 0.6, -0.4, 0.8, -0.3)))
                edit(combo)
                self.assertNotEqual(positions(), neutral)
                locked = client.ok("edit_character", character_id=cid, if_revision=get()["revision"], values={}, locked=[V12_KEYS[0]])
                before = get()
                client.error("edit_character", character_id=cid, if_revision=locked["revision"], values={V12_KEYS[0]: -0.7})
                self.assertEqual(get(), before)
                client.ok("edit_character", character_id=cid, if_revision=before["revision"], values={}, locked=[])
                edit({key: 0 for key in V12_KEYS})
                self.assertEqual(positions(), neutral)
                morph_combo = {key: (0.7 if i % 2 else -0.6) for i, key in enumerate(MORPH_KEYS)}
                edit(morph_combo)
                self.assertNotEqual(positions(), neutral)
                edit({key: 0 for key in MORPH_KEYS})
                self.assertEqual(positions(), neutral)
                saved = client.ok("save_character", character_id=cid, revision=get()["revision"])
                cards = root / "cards"
                card = json.loads((cards / (saved["card_id"] + ".json")).read_bytes())
                self.assertEqual(card["schema_version"], 9)
                self.assertEqual(card["evaluator_version"], "2.0.0")
                self.assertEqual(card["asset_pack"]["digest"], PACK_DIGEST)
                self.assertEqual(set(card["values"]), all_keys)
                source = pathlib.Path(__file__).resolve().parent.parent / "docs" / "samples" / "card.json"
                legacy01 = json.loads(source.read_bytes())
                legacy02_values = {key: (166.589 if key == "height_cm" else 0.0)
                                   for key in {"shoulder_width", "nose_width", "face_width", "face_shape", "cheeks", "eye_spacing", "jaw_width", "chin_depth", "nose_depth", "mouth_width", "arm_length", "leg_length", "height_cm"}}
                legacy02_values.update({"face_width": 0.4, "leg_length": -0.3})
                legacy02 = {"schema_version": 2, "evaluator_version": "0.2", "name": "v02 migration",
                            "asset_pack": {"id": "mh-reference", "digest": "5ebc57cabe3fbade4a6fdfa581b3b55dab287ce51ebe4e208a1d414f2c1fb797"},
                            "values": legacy02_values, "locked": ["face_width"]}
                legacy03 = dict(card, schema_version=3, evaluator_version="0.2.1",
                                values={k: card["values"][k] for k in OLD_KEYS}, locked=["face_width"])
                legacy03["values"].update(face_width=0.4, brow_angle=-0.3)
                legacy04 = dict(card, schema_version=4, evaluator_version="0.2.2",
                                values={k: card["values"][k] for k in OLD_KEYS + NEW_KEYS}, locked=["face_width"])
                legacy04["values"].update(face_width=0.4, iris_hue=-0.3)
                legacy05 = dict(card, schema_version=5, evaluator_version="0.2.3", values={k: card["values"][k] for k in OLD_KEYS + NEW_KEYS + V023_KEYS}, locked=["hair_style"])
                legacy06 = dict(card, schema_version=6, evaluator_version="0.5.0", values={k: card["values"][k] for k in OLD_KEYS + NEW_KEYS + V023_KEYS + ACTION_KEYS}, locked=["pose"])
                legacy07 = dict(card, schema_version=7, evaluator_version="1.0.0", values={k: v for k, v in card["values"].items() if k not in V12_KEYS + MORPH_KEYS}, locked=["face_width"])
                legacy07["values"].update(face_width=0.4)
                legacy08 = dict(card, schema_version=8, evaluator_version="1.2.0", values={k: v for k, v in card["values"].items() if k not in MORPH_KEYS}, locked=["orbital_rim"])
                legacy08["values"].update(orbital_rim=0.4)
                for bad_key, bad_value in (("hair_style", 4), ("pose", 7)):
                    invalid = dict(legacy06, values=dict(legacy06["values"], **{bad_key: bad_value}))
                    (cards / "invalid-v05.json").write_text(json.dumps(invalid), encoding="utf-8")
                    client.error("load_character", card_id="invalid-v05")
                for label, old in (("v12", legacy08), ("v10", legacy07), ("v05", legacy06), ("v01", legacy01), ("v02", legacy02), ("v021", legacy03), ("v022", legacy04), ("v023", legacy05)):
                    path = cards / (label + ".json")
                    raw = json.dumps(old, ensure_ascii=False).encode("utf-8")
                    path.write_bytes(raw)
                    loaded = client.ok("load_character", card_id=label)
                    self.assertEqual(set(loaded["values"]), all_keys)
                    for key, value in old["values"].items():
                        self.assertEqual(loaded["values"][key], value, (label, key))
                    self.assertEqual(loaded["locked"], old["locked"])
                    for key in all_keys - set(old["values"]):
                        self.assertEqual(loaded["values"][key], all_params[key]["default"], (label, key))
                    self.assertEqual(path.read_bytes(), raw)
                    cid = loaded["character_id"]
                    migrated_geometry = positions()
                    equivalent = client.ok("create_character", pack_id="mh-reference", name="migration comparison", values=old["values"])
                    cid = equivalent["character_id"]
                    self.assertEqual(positions(), migrated_geometry, label)
            finally:
                client.close()

    def test_v20_external_morphs(self):
        with tempfile.TemporaryDirectory(prefix="nuwacraft-morphs-") as tmp:
            root = pathlib.Path(tmp).resolve()
            morph_dir = root / "morphs"
            morph_dir.mkdir()
            def spec(name, vertex):
                return {"version": 1, "topology": "mh-reference-13380", "id": name,
                        "label": "Custom " + name, "description": "Acceptance morph " + name,
                        "group": "face", "deltas": [[vertex, 3, -2, 1]]}
            files = {}
            for name, vertex in (("custom_active", 5), ("custom_locked", 6), ("custom_unused", 7)):
                raw = (json.dumps(spec(name, vertex), ensure_ascii=False, indent=2) + "\n").encode("utf-8")
                path = morph_dir / (name + ".morph.json")
                path.write_bytes(raw)
                files[name] = (path, raw)

            client = Client(BINARY, root)
            try:
                catalog = client.ok("list_parameters", pack_id="mh-reference")
                parameters = {p["name"]: p for p in catalog["parameters"]}
                self.assertEqual(len(parameters), 107)
                for name, (_, raw) in files.items():
                    p = parameters[name]
                    self.assertEqual((p["group"], p["min"], p["max"], p["default"]), ("face", -1, 1, 0))
                    self.assertEqual(p["morph"], {"sha256": hashlib.sha256(raw).hexdigest(), "vertices": 1, "external": True})
                    found = client.ok("search_parameters", query=name)
                    self.assertIn(name, [item["name"] for item in found["parameters"]])
                state = client.ok("create_character", pack_id="mh-reference", name="external")
                cid = state["character_id"]
                def geometry(rev):
                    result = client.ok("export_character", character_id=cid, revision=rev, format="glb")
                    return glb_positions(pathlib.Path(url2pathname(urlsplit(result["uri"]).path)).read_bytes())
                neutral = geometry(state["revision"])
                changed = client.ok("edit_character", character_id=cid, if_revision=state["revision"],
                                    values={"custom_active": 1}, locked=["custom_locked"])
                moved = geometry(changed["revision"])
                self.assertNotEqual(neutral, moved)
                self.assertGreater(max(abs(a-b) for a,b in zip(neutral[5], moved[5])), 0.0001)
                before = client.ok("get_character", character_id=cid)
                client.error("edit_character", character_id=cid, if_revision=before["revision"], values={"custom_locked": .5})
                self.assertEqual(client.ok("get_character", character_id=cid), before)
                client.error("edit_character", character_id=cid, if_revision=before["revision"], values={"custom_active": 1.01})
                saved = client.ok("save_character", character_id=cid, revision=before["revision"])
                card_id = saved["card_id"]
                card = json.loads((root / "cards" / (card_id + ".json")).read_bytes())
                self.assertEqual(card["schema_version"], 9)
                self.assertEqual(card["evaluator_version"], "2.0.0")
                self.assertEqual(card["values"]["custom_active"], 1)
                self.assertEqual(card["values"]["custom_locked"], 0)
                self.assertNotIn("custom_unused", card["values"])
                self.assertEqual(card["asset_pack"]["morphs"], {name: hashlib.sha256(files[name][1]).hexdigest() for name in ("custom_active", "custom_locked")})
                clean = client.ok("create_character", pack_id="mh-reference", name="unused external")
                clean_id = client.ok("save_character", character_id=clean["character_id"], revision=clean["revision"])["card_id"]
                clean_card = json.loads((root / "cards" / (clean_id + ".json")).read_bytes())
                self.assertFalse(set(files) & set(clean_card["values"]))
                self.assertFalse(clean_card["asset_pack"].get("morphs"))
            finally:
                client.close()
            client = Client(BINARY, root)
            try:
                restored = client.ok("load_character", card_id=card_id)
                self.assertEqual(restored["values"]["custom_active"], 1)
                self.assertIn("custom_locked", restored["locked"])
                cid = restored["character_id"]
                result = client.ok("export_character", character_id=cid, revision=restored["revision"], format="glb")
                self.assertEqual(glb_positions(pathlib.Path(url2pathname(urlsplit(result["uri"]).path)).read_bytes()), moved)
            finally:
                client.close()
            path, raw = files["custom_active"]
            path.write_bytes(raw + b" ")
            client = Client(BINARY, root)
            try:
                client.error("load_character", card_id=card_id)
                client.ok("load_character", card_id=clean_id)
            finally:
                client.close()
            path.unlink()
            client = Client(BINARY, root)
            try:
                client.error("load_character", card_id=card_id)
                client.ok("load_character", card_id=clean_id)
            finally:
                client.close()

        invalid_specs = [dict(spec("custom_bad", 5), version=2),
                         dict(spec("custom_bad", 5), topology="other"),
                         dict(spec("custom_bad", 5), id="nose_width"),
                         dict(spec("custom_bad", 5), group="eyes"),
                         dict(spec("custom_bad", 5), deltas=[[13380, 1, 0, 0]]),
                         dict(spec("custom_bad", 5), deltas=[[5, 0, 0, 0]]),
                         dict(spec("custom_bad", 5), deltas=[[5, 15, 15, 0]]),
                         dict(spec("custom_bad", 5), deltas=[[5, 1, 0, 0], [5, 1, 0, 0]]),
                         dict(spec("custom_bad", 5), extra=True)]
        for invalid in invalid_specs:
            with self.subTest(invalid=invalid), tempfile.TemporaryDirectory(prefix="nuwacraft-invalid-morph-") as tmp:
                root = pathlib.Path(tmp).resolve()
                (root / "morphs").mkdir()
                (root / "morphs" / "invalid.morph.json").write_text(json.dumps(invalid), encoding="utf-8")
                result = subprocess.run([str(BINARY), "mcp", "--data-dir", str(root)], input="", capture_output=True, text=True, timeout=30)
                self.assertNotEqual(result.returncode, 0, invalid)

    def test_v10_sequence(self):
        with tempfile.TemporaryDirectory(prefix="nuwacraft-v10-") as tmp:
            root = pathlib.Path(tmp).resolve()
            client = Client(BINARY, root)
            try:
                params = {p["name"]: p for p in client.ok("list_parameters", pack_id="mh-reference")["parameters"]}
                for key in BODY_KEYS + DIRECTION_KEYS:
                    p = params[key]
                    self.assertEqual((p["min"], p["max"], p["default"]), (0, 1, 0) if key == "pose_mirror" else (-1, 1, 0), key)
                self.assertEqual(params["pose"]["max"], 8)
                state = client.ok("create_character", pack_id="mh-reference", name="sequence", values={"pose_mirror": 1, "head_yaw": .4, "hand_left": .6, "hand_right": -.3})
                args = dict(character_id=state["character_id"], revision=state["revision"], format="glb")
                for sequence in ([], [0], [9], [1.5], [1]*9, "4"):
                    client.error("export_character", sequence=sequence, **args)
                out = client.ok("export_character", sequence=[4, 7, 6], **args)
                doc, _ = glb_accessors(pathlib.Path(url2pathname(urlsplit(out["uri"]).path)).read_bytes())
                self.assertEqual(len(doc["animations"]), 1)
                for sampler in doc["animations"][0]["samplers"]:
                    self.assertEqual(doc["accessors"][sampler["input"]]["count"], 52)
                    self.assertEqual(doc["accessors"][sampler["output"]]["count"], 52)
                for key, value in (("pose", 4), ("mirror", 1), ("headYaw", .4), ("handLeft", .6), ("handRight", -.3)):
                    self.assertAlmostEqual(doc["extras"]["nuwacraft"][key], value, places=6)
                first = client.ok("edit_character", character_id=state["character_id"], if_revision=state["revision"], values={"pose": 4, "pose_amount": 1})
                reference = client.ok("export_character", character_id=state["character_id"], revision=first["revision"], format="glb")
                first_doc, _ = glb_accessors(pathlib.Path(url2pathname(urlsplit(reference["uri"]).path)).read_bytes())
                self.assertEqual(doc["nodes"], first_doc["nodes"], "sequence scene must freeze the first pose")
            finally:
                client.close()

    def test_v05_action_skin_and_animation(self):
        with tempfile.TemporaryDirectory(prefix="nuwacraft-v05-") as tmp:
            root = pathlib.Path(tmp).resolve()
            client = Client(BINARY, root)
            try:
                state = client.ok("create_character", pack_id="mh-reference", name="v05")
                cid = state["character_id"]
                def get():
                    return client.ok("get_character", character_id=cid)
                def edit(values):
                    return client.ok("edit_character", character_id=cid, if_revision=get()["revision"], values=values)
                def export():
                    result = client.ok("export_character", character_id=cid, revision=get()["revision"], format="glb")
                    return glb_accessors(pathlib.Path(url2pathname(urlsplit(result["uri"]).path)).read_bytes())
                self.assertEqual(state["values"]["pose_amount"], 1)
                for values in ({"pose": -1}, {"pose": 9}, {"pose": 0.5}, {"outfit": 3}, {"outfit": 0.5}, {"blink": -0.1}, {"jaw_open": 1.1}, {"pose_amount": 1.1}, {"smile": -1.1}, {"brow_mood": 1.1}, {"cloth_color": 1.1}):
                    before = get()
                    client.error("edit_character", character_id=cid, if_revision=before["revision"], values=values)
                    self.assertEqual(get(), before)
                neutral, read = export()
                self.assertEqual(len(neutral["skins"][0]["joints"]), 163)
                self.assertEqual(len(neutral["nodes"]), 165)
                self.assertEqual(len(neutral["cameras"]), 1)
                self.assertNotIn("animations", neutral)
                self.assertEqual(neutral["extras"]["nuwacraft"]["version"], "1.0.0")
                for prim in neutral["meshes"][0]["primitives"]:
                    a = prim["attributes"]
                    self.assertTrue({"POSITION", "NORMAL", "COLOR_0", "JOINTS_0", "WEIGHTS_0"} <= a.keys())
                    for key in ("NORMAL", "COLOR_0", "JOINTS_0", "WEIGHTS_0"):
                        self.assertEqual(neutral["accessors"][a[key]]["count"], neutral["accessors"][a["POSITION"]]["count"])
                for key in ("blink", "jaw_open", "smile", "brow_mood"):
                    edit({key: 1})
                    doc, changed = export()
                    self.assertNotEqual(changed(0), read(0), key)
                    edit({key: 0})
                for outfit in (1, 2):
                    edit({"outfit": outfit})
                    doc, _ = export()
                    self.assertEqual(len(doc["meshes"][0]["primitives"]), 3)
                    self.assertEqual(doc["materials"][-1]["name"], "garment")
                edit({"outfit": 1, "hair_style": 1, "pose": 4})
                doc, _ = export()
                self.assertEqual(len(doc["meshes"][0]["primitives"]), 4)
                self.assertEqual(doc["extras"]["nuwacraft"]["pose"], 4)
                animation = doc["animations"][0]
                self.assertEqual(len(animation["channels"]), 326)
                for sampler in animation["samplers"]:
                    self.assertEqual(doc["accessors"][sampler["input"]]["count"], 18)
                    self.assertEqual(doc["accessors"][sampler["output"]]["count"], 18)
                edit({"pose_amount": 0})
                doc, _ = export()
                self.assertNotIn("animations", doc)
            finally:
                client.close()

    def test_v023_hair_and_softness(self):
        with tempfile.TemporaryDirectory(prefix="nuwacraft-v023-") as tmp:
            root = pathlib.Path(tmp).resolve()
            client = Client(BINARY, root)
            try:
                state = client.ok("create_character", pack_id="mh-reference", name="v023")
                cid = state["character_id"]
                def get():
                    return client.ok("get_character", character_id=cid)
                def edit(values):
                    return client.ok("edit_character", character_id=cid, if_revision=get()["revision"], values=values)
                def export():
                    result = client.ok("export_character", character_id=cid, revision=get()["revision"], format="glb")
                    uri = urlsplit(result["uri"])
                    self.assertEqual(uri.scheme, "file")
                    path = pathlib.Path(url2pathname(uri.path)).resolve()
                    self.assertTrue(path.is_relative_to(root))
                    doc, read = glb_accessors(path.read_bytes())
                    prim = doc["meshes"][0]["primitives"]
                    self.assertEqual({k: v for k, v in prim[0]["attributes"].items() if k not in ("JOINTS_0", "WEIGHTS_0")}, {"POSITION": 0, "NORMAL": 1, "COLOR_0": 7})
                    self.assertTrue({"JOINTS_0", "WEIGHTS_0"} <= prim[0]["attributes"].keys())
                    self.assertEqual(prim[0]["indices"], 2)
                    self.assertEqual({k: v for k, v in prim[1]["attributes"].items() if k not in ("JOINTS_0", "WEIGHTS_0")}, {"POSITION": 3, "NORMAL": 4, "COLOR_0": 5})
                    self.assertTrue({"JOINTS_0", "WEIGHTS_0"} <= prim[1]["attributes"].keys())
                    self.assertEqual(prim[1]["indices"], 6)
                    return doc, read
                for key in V023_KEYS:
                    self.assertEqual(state["values"][key], 0)
                for invalid in ({"hair_style": -1}, {"hair_style": 5}, {"hair_style": 0.5},
                                {"hair_style": 2.5}, {"hair_volume": 1.01},
                                {"hair_color": -1.01}, {"skin_softness": 1.01}):
                    before = get()
                    client.error("edit_character", character_id=cid, if_revision=before["revision"], values=invalid)
                    self.assertEqual(get(), before)
                doc, read = export()
                self.assertEqual(len(doc["meshes"][0]["primitives"]), 2)
                body, eyes = read(0), read(3)
                self.assertGreater(len(body), 13380)
                for style in (1, 2, 3, 4):
                    edit({"hair_style": style})
                    doc, read = export()
                    prim = doc["meshes"][0]["primitives"]
                    self.assertEqual(len(prim), 3)
                    self.assertEqual({k: v for k, v in prim[2]["attributes"].items() if k not in ("JOINTS_0", "WEIGHTS_0")}, {"POSITION": 8, "NORMAL": 9, "COLOR_0": 10})
                    self.assertTrue({"JOINTS_0", "WEIGHTS_0"} <= prim[2]["attributes"].keys())
                    self.assertEqual(prim[2]["indices"], 11)
                    self.assertTrue(read(8))
                    self.assertEqual(read(0), body)
                    self.assertEqual(read(3), eyes)
                    hair = read(8)
                    edit({"hair_volume": 1})
                    _, read = export()
                    self.assertNotEqual(read(8), hair)
                    self.assertEqual(read(0), body)
                    edit({"hair_volume": 0, "hair_color": -1})
                    _, read = export()
                    low_color = read(10)
                    edit({"hair_color": 1})
                    _, read = export()
                    self.assertNotEqual(read(10), low_color)
                    self.assertEqual(read(0), body)
                    edit({"hair_color": 0})
                edit({"hair_style": 0, "skin_softness": -1})
                _, read = export()
                low_pos, low_norm, low_color = read(0), read(1), read(7)
                edit({"skin_softness": 1})
                _, read = export()
                high_pos = read(0)
                self.assertEqual(low_pos[:13380], body[:13380])
                self.assertEqual(high_pos[:13380], body[:13380])
                self.assertNotEqual(low_norm, read(1))
                self.assertNotEqual(low_color, read(7))
            finally:
                client.close()

    def test_v022_glb_controls(self):
        with tempfile.TemporaryDirectory(prefix="nuwacraft-v022-") as tmp:
            root = pathlib.Path(tmp).resolve()
            client = Client(BINARY, root)
            try:
                state = client.ok("create_character", pack_id="mh-reference", name="v022 controls")
                cid = state["character_id"]
                def export():
                    state = client.ok("get_character", character_id=cid)
                    result = client.ok("export_character", character_id=cid, revision=state["revision"], format="glb")
                    uri = urlsplit(result["uri"])
                    self.assertEqual(uri.scheme, "file")
                    path = pathlib.Path(url2pathname(uri.path)).resolve()
                    self.assertTrue(path.is_relative_to(root))
                    return glb_accessors(path.read_bytes())
                for key in NEW_KEYS:
                    samples = []
                    for value in (-1, 1):
                        state = client.ok("get_character", character_id=cid)
                        client.ok("edit_character", character_id=cid, if_revision=state["revision"], values={key: value})
                        doc, read = export()
                        primitives = doc["meshes"][0]["primitives"]
                        self.assertEqual(len(primitives), 2)
                        self.assertEqual({k: v for k, v in primitives[0]["attributes"].items() if k not in ("JOINTS_0", "WEIGHTS_0")}, {"POSITION": 0, "NORMAL": 1, "COLOR_0": 7})
                        self.assertTrue({"JOINTS_0", "WEIGHTS_0"} <= primitives[0]["attributes"].keys())
                        self.assertEqual(primitives[0]["indices"], 2)
                        self.assertEqual({k: v for k, v in primitives[1]["attributes"].items() if k not in ("JOINTS_0", "WEIGHTS_0")}, {"POSITION": 3, "NORMAL": 4, "COLOR_0": 5})
                        self.assertTrue({"JOINTS_0", "WEIGHTS_0"} <= primitives[1]["attributes"].keys())
                        self.assertEqual(primitives[1]["indices"], 6)
                        samples.append([read(i) for i in (0, 3, 4, 5, 7)])
                    low, high = samples
                    self.assertEqual(low[0], high[0], key + " must not move body vertices")
                    affected = 1 if key in ("gaze_x", "gaze_y", "iris_size", "brow_thickness", "lash_length") else (3 if key == "iris_hue" else 4)
                    self.assertNotEqual(low[affected], high[affected], key)
                    state = client.ok("get_character", character_id=cid)
                    client.ok("edit_character", character_id=cid, if_revision=state["revision"], values={key: 0})
            finally:
                client.close()

    def test_v022_gaze_and_pupil_shape(self):
        with tempfile.TemporaryDirectory(prefix="nuwacraft-gaze-") as tmp:
            root = pathlib.Path(tmp).resolve()
            client = Client(BINARY, root)
            try:
                state = client.ok("create_character", pack_id="mh-reference", name="gaze checks")
                cid = state["character_id"]
                def pupils(values):
                    state = client.ok("get_character", character_id=cid)
                    client.ok("edit_character", character_id=cid, if_revision=state["revision"], values=values)
                    state = client.ok("get_character", character_id=cid)
                    result = client.ok("export_character", character_id=cid, revision=state["revision"], format="glb")
                    path = pathlib.Path(url2pathname(urlsplit(result["uri"]).path)).resolve()
                    self.assertTrue(path.is_relative_to(root))
                    _, read = glb_accessors(path.read_bytes())
                    positions, colors = read(3), read(5)
                    # The uniformly dark pupil identifies the inner polar disc,
                    # independently of the number of triangles or brow hairs.
                    color = tuple(c ** 2.2 for c in (0.012, 0.019, 0.021))
                    groups = [[], []]
                    for p, c in zip(positions, colors):
                        if max(abs(a-b) for a, b in zip(c, color)) < 1e-8:
                            groups[p[0] > 0].append(p)
                    result = []
                    for points in groups:
                        self.assertGreater(len(points), 10, "pupil vertices not found")
                        bounds = [(min(p[i] for p in points), max(p[i] for p in points)) for i in (0, 1)]
                        center = tuple((lo + hi) / 2 for lo, hi in bounds)
                        diameter = tuple(hi - lo for lo, hi in bounds)
                        self.assertGreater(min(diameter), 0.001)
                        self.assertAlmostEqual(diameter[0] / diameter[1], 1, delta=0.03)
                        result.append((center, diameter))
                    return result
                base = {"gaze_x": 0, "gaze_y": 0, "eye_opening": 0}
                xneg = pupils(dict(base, gaze_x=-1))
                xpos = pupils(dict(base, gaze_x=1))
                yneg = pupils(dict(base, gaze_y=-1))
                ypos = pupils(dict(base, gaze_y=1))
                for i in range(2):
                    self.assertGreater(xpos[i][0][0] - xneg[i][0][0], 0.001)
                    self.assertGreater(ypos[i][0][1] - yneg[i][0][1], 0.001)
                openings = [pupils(dict(base, eye_opening=v)) for v in (-1, 0, 1)]
                for i in range(2):
                    for axis in range(2):
                        diameters = [sample[i][1][axis] for sample in openings]
                        self.assertLess(max(diameters) / min(diameters), 1.03, (i, axis, diameters))
            finally:
                client.close()

    def test_v02_presets_geometry_and_compatibility(self):
        parameters = {"shoulder_width", "nose_width", "face_width", "face_shape", "cheeks",
                      "eye_spacing", "jaw_width", "chin_depth", "nose_depth", "mouth_width",
                      "arm_length", "leg_length", "height_cm"}
        body_parameters = {"shoulder_width", "arm_length", "leg_length", "height_cm"} | set(BODY_KEYS)
        with tempfile.TemporaryDirectory(prefix="nuwacraft-v02-") as tmp:
            root = pathlib.Path(tmp).resolve()
            client = Client(BINARY, root)
            try:
                def create(**kwargs):
                    return client.ok("create_character", pack_id="mh-reference", name="v02 test", **kwargs)

                def get(cid):
                    return client.ok("get_character", character_id=cid)

                def edit(cid, values, **kwargs):
                    return client.ok("edit_character", character_id=cid,
                                     if_revision=get(cid)["revision"], values=values, **kwargs)

                def positions(cid):
                    state = get(cid)
                    exported = client.ok("export_character", character_id=cid, revision=state["revision"], format="glb")
                    uri = urlsplit(exported["uri"])
                    self.assertEqual(uri.scheme, "file")
                    path = pathlib.Path(url2pathname(uri.path)).resolve()
                    self.assertTrue(path.is_relative_to(root))
                    return glb_positions(path.read_bytes())

                neutral = create()
                self.assertTrue(parameters <= set(neutral["values"]))
                self.assertAlmostEqual(neutral["values"]["height_cm"], 166.589, delta=0.001)
                for key in parameters - {"height_cm"}:
                    self.assertEqual(neutral["values"][key], 0, key)
                self.assertAlmostEqual(neutral["measurements"]["height_cm"], 166.589, delta=0.01)

                presets = {}
                for name in ("willow", "ember", "stone"):
                    state = create(preset=name)
                    presets[name] = state
                    self.assertTrue(parameters <= set(state["values"]))
                    overridden = create(preset=name, values={"nose_width": 0.123})
                    self.assertAlmostEqual(overridden["values"]["nose_width"], 0.123)
                    for key in parameters - {"nose_width"}:
                        self.assertEqual(overridden["values"][key], state["values"][key], (name, key))
                self.assertEqual(len({tuple(s["values"][k] for k in sorted(parameters))
                                      for s in presets.values()}), 3)
                self.assertEqual(len({tuple(positions(s["character_id"])) for s in presets.values()}), 3)
                for name in ("lark", "peak"):
                    state = create(preset=name)
                    self.assertNotEqual(positions(state["character_id"]), positions(neutral["character_id"]), name)
                jade = create(preset="jade")
                self.assertNotIn(tuple(positions(jade["character_id"])), {tuple(positions(s["character_id"])) for s in presets.values()})
                client.error("create_character", pack_id="mh-reference", name="invalid", preset="jade_face")
                jade_key = next(k for k in jade["values"] if jade["values"][k] != neutral["values"][k])
                locked_jade = edit(neutral["character_id"], {}, locked=[jade_key])
                before_jade = get(neutral["character_id"])
                client.error("edit_character", character_id=neutral["character_id"], if_revision=locked_jade["revision"], values={}, preset="jade")
                self.assertEqual(get(neutral["character_id"]), before_jade)
                edit(neutral["character_id"], {}, locked=[])

                cid = neutral["character_id"]
                edit(cid, {"shoulder_width": 0.2, "arm_length": 0.3, "leg_length": -0.3, "height_cm": 170})
                edit(cid, {"hair_style": 2, "hair_volume": 0.4, "hair_color": -0.5})
                for preset in ("willow_face", "ember_face", "stone_face"):
                    before = get(cid)
                    old_points = positions(cid)
                    edit(cid, {}, preset=preset)
                    after = get(cid)
                    new_points = positions(cid)
                    for key in body_parameters | set(V023_KEYS[:3]):
                        self.assertEqual(after["values"][key], before["values"][key], (preset, key))
                    self.assertEqual(len(old_points), len(new_points))
                    low = min(p[1] for p in old_points)
                    high = max(p[1] for p in old_points)
                    cutoff = low + 0.7 * (high - low)
                    below = [(a, b) for a, b in zip(old_points, new_points) if a[1] < cutoff]
                    self.assertTrue(below)
                    for a, b in below:
                        for x, y in zip(a, b):
                            self.assertAlmostEqual(x, y, delta=0.00001, msg=preset)

                edit(cid, {"hair_style": 0})
                for leg in (-1, 0, 1):
                    edit(cid, {"height_cm": 175, "leg_length": leg})
                    state = get(cid)
                    self.assertAlmostEqual(state["measurements"]["height_cm"], 175, delta=0.01)
                    points = positions(cid)
                    extent = max(p[1] for p in points) - min(p[1] for p in points)
                    if leg == -1:
                        first_extent = extent
                    else:
                        self.assertAlmostEqual(extent, first_extent, delta=0.0001)
                before = get(cid)
                for invalid in ({"height_cm": 144.99}, {"height_cm": 192.01}, {"arm_length": 1.01},
                                {"face_shape": -1.01}):
                    client.error("edit_character", character_id=cid, if_revision=before["revision"], values=invalid)
                    self.assertEqual(get(cid), before)
                client.error("edit_character", character_id=cid, if_revision=before["revision"], values={}, preset="unknown")
                self.assertEqual(get(cid), before)

                # Lock a parameter that the chosen preset would actually change.
                changed_key = next(k for k in parameters if before["values"][k] != presets["stone"]["values"][k])
                edit(cid, {}, locked=[changed_key])
                locked = get(cid)
                client.error("edit_character", character_id=cid, if_revision=locked["revision"], values={}, preset="stone")
                self.assertEqual(get(cid), locked)
                client.error("edit_character", character_id=cid, if_revision=locked["revision"],
                             values={changed_key: presets["stone"]["values"][changed_key]}, locked=[])
                self.assertEqual(get(cid), locked)

                card_source = pathlib.Path(__file__).resolve().parent.parent / "docs" / "samples" / "card.json"
                original = card_source.read_bytes()
                card = json.loads(original)
                cards = root / "cards"
                cards.mkdir(exist_ok=True)
                (cards / "legacy.json").write_bytes(original)
                legacy = client.ok("load_character", card_id="legacy")
                self.assertEqual(legacy["values"]["shoulder_width"], card["values"]["shoulder_width"])
                self.assertEqual(legacy["values"]["nose_width"], card["values"]["nose_width"])
                self.assertTrue(parameters <= set(legacy["values"]))
                same = create(values=card["values"])
                self.assertEqual(positions(legacy["character_id"]), positions(same["character_id"]))
                for key, value in (("schema_version", 999), ("evaluator_version", "999.0")):
                    bad = dict(card, **{key: value})
                    path = cards / ("bad-" + key + ".json")
                    raw = json.dumps(bad).encode("utf-8")
                    path.write_bytes(raw)
                    client.error("load_character", card_id=path.stem)
                    self.assertEqual(path.read_bytes(), raw)
                self.assertEqual((cards / "legacy.json").read_bytes(), original)
            finally:
                client.close()

    def test_v11_tools_and_traits(self):
        with tempfile.TemporaryDirectory(prefix="nuwacraft-v11-") as tmp:
            client = Client(BINARY, pathlib.Path(tmp).resolve())
            try:
                self.assertEqual(client.server_info["version"], "2.0.0")
                catalog = client.ok("list_parameters", pack_id="mh-reference")
                self.assertEqual([p["id"] for p in catalog["presets"]], ["willow", "ember", "stone", "willow_face", "ember_face", "stone_face", "jade", "lark", "peak"])
                self.assertTrue(all(p["scope"] == "full" for p in catalog["presets"][-2:]))
                self.assertEqual(catalog["frames"], ["body", "head", "clay"])
                names = {p["name"] for p in catalog["parameters"]}
                search = client.ok("search_parameters", query="nose", limit=3)
                self.assertEqual(search["pack_id"], "mh-reference")
                self.assertGreaterEqual(search["total"], len(search["parameters"]))
                self.assertGreater(len(search["parameters"]), 0)
                self.assertLessEqual(len(search["parameters"]), 3)
                self.assertTrue({p["name"] for p in search["parameters"]} <= names)
                grouped = client.ok("search_parameters", group="nose")
                self.assertTrue(grouped["parameters"])
                self.assertTrue(all(p["group"] == "nose" for p in grouped["parameters"]))
                filtered = client.ok("list_parameters", pack_id="mh-reference", group="nose")
                self.assertEqual({p["name"] for p in filtered["parameters"]},
                                 {p["name"] for p in catalog["parameters"] if p["group"] == "nose"})
                self.assertTrue(all("values" not in p for p in filtered["presets"]))
                full = client.ok("list_parameters", group="nose", preset_mode="full")
                self.assertEqual(full["presets"], catalog["presets"])
                self.assertEqual(client.ok("list_parameters", preset_mode="none")["presets"], [])
                waist = client.ok("search_parameters", query="腰围")
                self.assertEqual(waist["parameters"][0]["name"], "waist_width")

                state = client.ok("create_character", pack_id="mh-reference", name="traits",
                                  preset="stone", traits={"shoulder": "broad", "nose": "delicate"},
                                  values={"nose_width": 0.25})
                self.assertAlmostEqual(state["values"]["shoulder_width"], 0.72)
                self.assertAlmostEqual(state["values"]["nose_width"], 0.25)
                cid, rev = state["character_id"], state["revision"]
                locked = client.ok("edit_character", character_id=cid, if_revision=rev,
                                   values={}, locked=["nose_width"])
                rev = locked["revision"]
                locked = client.ok("get_character", character_id=cid)
                client.error("edit_character", character_id=cid, if_revision=rev,
                             traits={"nose": "broad"}, values={})
                self.assertEqual(client.ok("get_character", character_id=cid), locked)
                client.error("create_character", pack_id="mh-reference", name="invalid trait",
                             traits={"nose": "unknown"})

                def image(result):
                    self.assertFalse(result.get("isError", False), result)
                    pictures = [c for c in result["content"] if c.get("type") == "image"]
                    self.assertTrue(pictures, result)
                    for picture in pictures:
                        self.assertEqual(picture["mimeType"], "image/png")
                        self.assertEqual(base64.b64decode(picture["data"], validate=True)[:8],
                                         b"\x89PNG\r\n\x1a\n")
                    return result["structuredContent"]

                args = dict(character_id=cid, revision=rev, scope="both", count=3,
                            seed=42, strength=0.8, framing="head", angle=45)
                first = image(client.call("generate_variants", **args))["candidates"]
                second = image(client.call("generate_variants", **args))["candidates"]
                self.assertEqual([c["index"] for c in first], [1, 2, 3])
                self.assertEqual(len({c["character_id"] for c in first}), 3)
                def get(candidate):
                    return client.ok("get_character", character_id=candidate["character_id"])
                first_states = [get(c) for c in first]
                second_states = [get(c) for c in second]
                self.assertEqual(first_states[0]["values"], locked["values"])
                for a, b in zip(first_states, second_states):
                    self.assertEqual(a["values"], b["values"])
                    self.assertEqual(a["locked"], locked["locked"])
                    self.assertEqual(a["values"]["nose_width"], locked["values"]["nose_width"])
                other_before = get(first[1])
                client.ok("edit_character", character_id=first[0]["character_id"],
                          if_revision=first[0]["revision"], values={"shoulder_width": -0.2})
                self.assertEqual(get(first[1]), other_before)
                self.assertEqual(client.ok("get_character", character_id=cid), locked)
                for invalid in ({"count": 1}, {"count": 10}, {"scope": "bad"},
                                {"seed": -1}, {"seed": 4294967296},
                                {"strength": -0.01}, {"strength": 1.01},
                                {"framing": "bad"}, {"angle": 30}):
                    client.error("generate_variants", character_id=cid, revision=rev, **invalid)
                image(client.call("compare_characters", character_id=cid, revision=rev,
                                  others=[{"character_id": first[1]["character_id"],
                                           "revision": first[1]["revision"]}],
                                  framing="body", angle=90))
                blended = client.ok("blend_characters", character_id=cid, revision=rev,
                                    other={"character_id": first[1]["character_id"],
                                           "revision": first[1]["revision"]},
                                    scope="both", amount=0.5)
                self.assertNotIn(blended["character_id"], {cid, first[1]["character_id"]})
                blend_state = client.ok("get_character", character_id=blended["character_id"])
                self.assertEqual(blend_state["locked"], locked["locked"])
                self.assertEqual(blend_state["values"]["nose_width"], locked["values"]["nose_width"])
                client.ok("edit_character", character_id=blended["character_id"],
                          if_revision=blend_state["revision"], values={"shoulder_width": -0.3})
                self.assertEqual(client.ok("get_character", character_id=cid), locked)
                saved = client.ok("save_character", character_id=blended["character_id"],
                                  revision=blend_state["revision"] + 1)
                loaded = client.ok("load_character", card_id=saved["card_id"])
                edited_blend = client.ok("get_character", character_id=blended["character_id"])
                self.assertEqual(loaded["values"], edited_blend["values"])
                self.assertEqual(loaded["locked"], locked["locked"])
                for amount in (-0.01, 1.01):
                    client.error("blend_characters", character_id=cid, revision=rev,
                                 other={"character_id": first[1]["character_id"],
                                        "revision": first[1]["revision"]}, amount=amount)
                measured = client.ok("measure_character", character_id=cid, revision=rev)
                self.assertIsInstance(measured["measurements"], dict)
                suggested = client.ok("measure_character", character_id=cid, revision=rev,
                                      targets_cm={"waist_cm": 75})
                self.assertEqual(suggested["measurements"], measured["measurements"])
                self.assertIn("waist_width", suggested["values"])
                self.assertAlmostEqual(suggested["residual_cm"]["waist_cm"],
                                       suggested["fitted"]["waist_cm"] - 75, places=6)
                self.assertTrue(suggested["within_half_cm"])
                self.assertLess(abs(suggested["residual_cm"]["waist_cm"]), 0.5)
                too_large = client.ok("measure_character", character_id=cid, revision=rev,
                                      targets_cm={"waist_cm": 255})
                self.assertFalse(too_large["within_half_cm"])
                self.assertLess(too_large["residual_cm"]["waist_cm"], -100)
                probe = client.ok("create_character", name="sizes", pack_id="mh-reference",
                                  preset="stone", values={"shoulder_width": 0.72,
                                                          "nose_width": 0.25})
                applied = client.ok("edit_character", character_id=probe["character_id"],
                                    if_revision=1, values=suggested["values"])
                frozen = client.ok("edit_character", character_id=applied["character_id"],
                                   if_revision=applied["revision"], locked=["waist_width"])
                fixed = client.ok("measure_character", character_id=frozen["character_id"],
                                  revision=frozen["revision"], targets_cm={"waist_cm": 80})
                self.assertEqual(fixed["locked_fields"], ["waist_width"])
                self.assertFalse(fixed["values"])
                self.assertEqual(fixed["measurements"], suggested["fitted"])
                evaluated = client.ok("evaluate_character", character_id=cid, revision=rev)
                self.assertIsInstance(evaluated["warnings"], list)
                solved = client.ok("solve_pose", character_id=cid, revision=rev,
                                   targets=[{"joint": "wrist.L", "x": 0.3, "y": 1.2, "z": 0.1}])
                self.assertIsInstance(solved["values"], dict)
                self.assertIsInstance(solved["residual_cm"], (int, float))
                actual = solved["joints"]["wrist.L"]["actual_m"]
                reachable = client.ok("solve_pose", character_id=cid, revision=rev,
                                      targets=[dict(joint="wrist.L", x=actual[0], y=actual[1], z=actual[2])])
                self.assertLess(reachable["residual_cm"], 0.5)
                unreachable = client.ok("solve_pose", character_id=cid, revision=rev,
                                        targets=[dict(joint="wrist.L", x=5, y=5, z=5)])
                self.assertGreater(unreachable["residual_cm"], 100)
                self.assertEqual(client.ok("get_character", character_id=cid), locked)
                operations = {
                    "generate_variants": {},
                    "compare_characters": {"others": [{"character_id": first[1]["character_id"], "revision": first[1]["revision"]}]},
                    "blend_characters": {"other": {"character_id": first[1]["character_id"], "revision": first[1]["revision"]}},
                    "measure_character": {}, "evaluate_character": {},
                    "solve_pose": {"targets": [{"joint": "wrist.L", "x": 0.3, "y": 1.2, "z": 0.1}]},
                }
                for operation, extra in operations.items():
                    client.error(operation, character_id=cid, revision=rev + 100, **extra)
                    client.error(operation, revision=rev, **extra)
                    client.error(operation, character_id=cid, **extra)
                self.assertEqual(client.ok("get_character", character_id=cid), locked)
            finally:
                client.close()

    def test_protocol_errors(self):
        with tempfile.TemporaryDirectory() as tmp:
            client = Client(BINARY, tmp)
            try:
                for method, params, code in [
                    ("bogus", {}, -32601),
                    ("tools/call", {"name": "no_such_tool"}, -32602),
                    ("tools/call", {}, -32602),
                ]:
                    client.send({"jsonrpc": "2.0", "id": "err", "method": method, "params": params})
                    reply = json.loads(client.lines.get(timeout=10))
                    self.assertEqual(reply["error"]["code"], code)
                    self.assertEqual(reply["id"], "err")
                client.proc.stdin.write("invalid json\n")
                client.proc.stdin.flush()
                reply = json.loads(client.lines.get(timeout=10))
                self.assertEqual(reply["error"]["code"], -32700)
                self.assertEqual(client.request("ping", {}), {})
            finally:
                client.close()

    def test_offline_lifecycle(self):
        self.assertTrue(BINARY and BINARY.is_file(), "Pass an existing binary as the first argument")
        with tempfile.TemporaryDirectory(prefix="nuwacraft-acceptance-") as tmp:
            root = pathlib.Path(tmp).resolve()
            client = Client(BINARY, root)
            try:
                tools = client.request("tools/list", {})["tools"]
                expected = {"list_parameters", "create_character", "get_character", "edit_character",
                            "preview_character", "save_character", "load_character", "export_character",
                            "search_parameters", "generate_variants", "compare_characters",
                            "blend_characters", "measure_character", "evaluate_character", "solve_pose"}
                self.assertEqual(expected, {t["name"] for t in tools})
                for tool in tools:
                    self.assertIn("inputSchema", tool)
                    self.assertIn("outputSchema", tool)
                client.ok("list_parameters", pack_id="mh-reference")
                a = client.ok("create_character", pack_id="mh-reference", name="角色 A")
                b = client.ok("create_character", pack_id="mh-reference", name="角色 B")
                aid, bid = a["character_id"], b["character_id"]
                self.assertNotEqual(aid, bid)
                self.assertEqual(a["revision"], 1)
                self.assertEqual(b["revision"], 1)

                def get(cid=None):
                    return client.ok("get_character", character_id=cid or aid)

                def edit(values, locked=None):
                    state = get()
                    args = dict(character_id=aid, if_revision=state["revision"], values=values)
                    if locked is not None:
                        args["locked"] = locked
                    return client.ok("edit_character", **args)

                def export(cid=None):
                    cid = cid or aid
                    state = get(cid)
                    out = client.ok("export_character", character_id=cid, revision=state["revision"], format="glb")
                    uri = urlsplit(out["uri"])
                    self.assertEqual(uri.scheme, "file")
                    self.assertIn(uri.netloc, ("", "localhost"))
                    path = pathlib.Path(url2pathname(uri.path)).resolve()
                    self.assertTrue(path.is_relative_to(root), path)
                    data = path.read_bytes()
                    self.assertEqual(len(data), out["bytes"])
                    self.assertEqual(data[:4], b"glTF")
                    self.assertEqual(struct.unpack_from("<I", data, 8)[0], len(data))
                    return data

                def preview(cid, framing):
                    state = get(cid)
                    result = client.call("preview_character", character_id=cid, revision=state["revision"], framing=framing)
                    self.assertFalse(result.get("isError", False), result)
                    self.assertEqual(result["structuredContent"]["revision"], state["revision"])
                    images = [c for c in result["content"] if c.get("type") == "image"]
                    self.assertEqual(len(images), 1)
                    self.assertEqual(images[0]["mimeType"], "image/png")
                    png = base64.b64decode(images[0]["data"], validate=True)
                    self.assertEqual(png[:8], b"\x89PNG\r\n\x1a\n")
                    self.assertEqual(png[12:16], b"IHDR")
                    width, height = struct.unpack(">II", png[16:24])
                    self.assertGreaterEqual(width, 2)
                    self.assertGreaterEqual(height, 2)
                    if framing == "clay":
                        self.assertEqual((width, height), (1536, 1024))
                    self.assertEqual(width % 2, 0)
                    self.assertEqual(height % 2, 0)

                for cid in (aid, bid):
                    for framing in ("body", "head", "clay"):
                        preview(cid, framing)
                baseline = export()
                b_before = get(bid)
                b_geometry = export(bid)
                changed = edit({"shoulder_width": 0.5}, ["nose_width"])
                self.assertEqual(changed["revision"], 2)
                self.assertEqual(get(bid), b_before)
                self.assertEqual(export(bid), b_geometry)
                locked_state = get()
                client.error("edit_character", character_id=aid, if_revision=locked_state["revision"],
                             values={"shoulder_width": -0.5, "nose_width": 0.5})
                self.assertEqual(get(), locked_state)
                client.error("edit_character", "revision_conflict", character_id=aid,
                             if_revision=1, values={"shoulder_width": -0.5})
                self.assertEqual(get(), locked_state)
                for operation, args in (("preview_character", {"framing": "body"}),
                                        ("export_character", {"format": "glb"}),
                                        ("save_character", {})):
                    client.error(operation, "revision_conflict", character_id=aid, revision=1, **args)
                edit({}, [])
                edit({"nose_width": -0.5})
                measured = get()["measurements"]
                self.assertAlmostEqual(measured["shoulder_joint_span"], 3.60325, delta=0.00001)
                self.assertAlmostEqual(measured["nose_probe_span"], 0.13340, delta=0.00001)

                shoulders = {-1: 3.08625, -0.5: 3.22025, 0: 3.35425, 0.5: 3.60325, 1: 3.85225}
                noses = {-1: 0.11540, -0.5: 0.13340, 0: 0.15140, 0.5: 0.17040, 1: 0.18940}
                for shoulder, shoulder_span in shoulders.items():
                    for nose, nose_span in noses.items():
                        edit({"shoulder_width": shoulder, "nose_width": nose})
                        measurements = get()["measurements"]
                        self.assertAlmostEqual(measurements["shoulder_joint_span"], shoulder_span, delta=0.00001)
                        self.assertAlmostEqual(measurements["nose_probe_span"], nose_span, delta=0.00001)
                edit({"shoulder_width": 0, "nose_width": 0})
                self.assertEqual(export(), baseline)
                for _ in range(100):
                    edit({"shoulder_width": 0.5, "nose_width": -0.5})
                    edit({"shoulder_width": 0, "nose_width": 0})
                    self.assertEqual(export(), baseline)
                stable = get()
                edit({"shoulder_width": 0, "nose_width": 0})
                self.assertEqual(get(), stable)
                for values in ({"shoulder_width": 1.01}, {"nose_width": -1.01}, {"unknown": 0}):
                    client.error("edit_character", character_id=aid, if_revision=stable["revision"], values=values)
                    self.assertEqual(get(), stable)
                client.error("preview_character", character_id=aid, revision=stable["revision"], framing="invalid")
                client.error("export_character", character_id=aid, revision=stable["revision"], format="obj")
                client.error("load_character", card_id="../outside")

                edit({"shoulder_width": 0.5, "nose_width": -0.5})
                edit({}, ["nose_width"])
                saved_state = get()
                saved_geometry = export()
                saved = client.ok("save_character", character_id=aid, revision=saved_state["revision"])
                card_id = saved["card_id"]
                card_path = root / "cards" / (card_id + ".json")
                original = card_path.read_bytes()
                card = json.loads(original)
                self.assertNotIn("character_id", card)
                self.assertNotIn("revision", card)
                self.assertEqual(card["values"], saved_state["values"])
                self.assertEqual(card["locked"], saved_state["locked"])
                client.close()
                client = Client(BINARY, root)
                loaded = client.ok("load_character", card_id=card_id)
                self.assertNotEqual(loaded["character_id"], aid)
                client.error("get_character", "unknown_character", character_id=aid)
                aid = loaded["character_id"]
                self.assertEqual(loaded["revision"], 1)
                self.assertEqual(get()["values"], saved_state["values"])
                self.assertEqual(get()["locked"], saved_state["locked"])
                self.assertEqual(export(), saved_geometry)
                preview(aid, "body")
                bad = dict(card)
                bad["asset_pack"] = dict(card["asset_pack"], digest="0" * 64)
                mismatch_id = "mismatch-acceptance"
                (root / "cards" / (mismatch_id + ".json")).write_text(json.dumps(bad), encoding="utf-8")
                client.error("load_character", card_id=mismatch_id)
                self.assertEqual(card_path.read_bytes(), original)
                client.ok("load_character", card_id=card_id)
            finally:
                client.close()


if __name__ == "__main__":
    unittest.main()

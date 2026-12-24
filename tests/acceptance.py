"""Offline black-box v0.1 acceptance: python tests/acceptance.py PATH_TO_BINARY."""
import base64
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
                            "preview_character", "save_character", "load_character", "export_character"}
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
                    self.assertEqual(width % 2, 0)
                    self.assertEqual(height % 2, 0)

                for cid in (aid, bid):
                    for framing in ("body", "head"):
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

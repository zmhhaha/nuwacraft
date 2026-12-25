"""Generate an editable martial artist and contact sheets using native stdio MCP.

python examples/design_character.py target/release/nuwacraft.exe output/study --pick 5
"""
import argparse
import base64
import json
from pathlib import Path
import shutil
import subprocess
import tempfile


def ref(actor):
    return {key: actor[key] for key in ("character_id", "revision")}


def design(process, data, out, pick):
    serial = 0

    def request(method, params, notify=False):
        nonlocal serial
        message = {"jsonrpc": "2.0", "method": method, "params": params}
        if not notify:
            serial += 1
            message["id"] = serial
        process.stdin.write(json.dumps(message) + "\n")
        process.stdin.flush()
        if notify:
            return
        line = process.stdout.readline()
        if not line:
            raise RuntimeError("NuwaCraft closed the MCP stream")
        reply = json.loads(line)
        if "error" in reply or reply["id"] != serial:
            raise RuntimeError(reply)
        return reply["result"]

    def call(tool, image=None, **args):
        result = request("tools/call", {"name": tool, "arguments": args})
        if result.get("isError"):
            raise RuntimeError(result["content"])
        if image:
            png = next(block for block in result["content"] if block["type"] == "image")
            (out / image).write_bytes(base64.b64decode(png["data"], validate=True))
        return result["structuredContent"]

    request("initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
                           "clientInfo": {"name": "design-example", "version": "1"}})
    request("notifications/initialized", {}, notify=True)

    # The client translates the brief into supported traits. Keep the same styling
    # for all nine candidates so the face and silhouette can be judged separately.
    base = call("create_character", pack_id="mh-reference", name="青岑",
                traits={"height_cm": 178, "build": "lean_athletic", "muscularity": 0.7,
                        "shoulder": "broad", "waist": "narrow", "limbs": "long"},
                values={"hair_style": 3, "outfit": 2, "pose": 0})
    batch = call("generate_variants", "variants.png", **ref(base), scope="both",
                 seed=0, strength=1, count=9, framing="head", angle=45)
    choices = [ref(c) for c in batch["candidates"]]
    for image, framing in [("bodies.png", "body"), ("faces.png", "head")]:
        call("compare_characters", image, **choices[0], others=choices[1:], framing=framing)
    sizes = call("measure_character", **choices[pick - 1])["measurements"]
    (out / "cards").mkdir(exist_ok=True)
    actions, card_ids = [], []
    for index, choice in enumerate(choices, 1):
        action = call("edit_character", character_id=choice["character_id"],
                      if_revision=choice["revision"], values={"pose": 4, "pose_amount": 1},
                      locked=["height_cm", "nose_width"])
        actions.append(action)
        card_id = call("save_character", **ref(action))["card_id"]
        card_ids.append(card_id)
        shutil.copyfile(data / "cards" / (card_id + ".json"), out / "cards" / f"{index}.json")
    call("compare_characters", "punches.png", **ref(actions[0]),
         others=[ref(a) for a in actions[1:]], framing="body")
    action = actions[pick - 1]
    assessment = call("evaluate_character", **ref(action))
    call("preview_character", "action.png", **ref(action), framing="body")
    loaded = call("load_character", card_id=card_ids[pick - 1])
    if any(loaded[k] != action[k] for k in ("values", "locked")):
        raise RuntimeError("Card round trip changed the character")
    call("export_character", **ref(loaded), format="glb", sequence=[4, 7, 6])
    shutil.copyfile(out / "cards" / f"{pick}.json", out / "selected.json")
    shutil.copyfile(next((data / "exports").glob("*.glb")), out / "selected.glb")
    review = {"pick": pick, "measurements": sizes, "sequence": [4, 7, 6],
              "action": {k: v for k, v in assessment.items() if k not in ref(action)}}
    (out / "review.json").write_text(json.dumps(review, indent=2) + "\n", encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--pick", type=int, choices=range(1, 10), default=5)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as directory:
        with subprocess.Popen([str(args.binary.resolve()), "mcp", "--data-dir", directory],
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              encoding="utf-8") as process:
            design(process, Path(directory), args.output, args.pick)
    if process.returncode:
        raise SystemExit(process.returncode)
    template = Path(__file__).with_name("selection.html").read_text(encoding="utf-8")
    page = template.replace('data-pick="5"', f'data-pick="{args.pick}"')
    (args.output / "selection.html").write_text(page, encoding="utf-8")
    print(f"Candidate {args.pick} saved in {args.output}")


if __name__ == "__main__":
    main()

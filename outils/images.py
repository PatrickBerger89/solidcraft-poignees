"""Fait les images du plugin avec de vraies pièces construites par lui et rendues par SolidCraft :

- les images des listes (plugins/poignees/pictures/*.png), posées sur une carte claire (512 × 384,
  carte #f4f6f9, bord #c3cdd9) : la pièce en bleu ; pour la tenue de la vis et du bouton de
  serrage, un quart de la pièce ôté pour montrer l'intérieur, la vis, l'écrou ou la tête en gris,
  l'insert couleur laiton ;
  aucun texte, elles servent dans les deux langues ; toutes sans les traits des arêtes ;
- l'image de présentation (images/couverture.png) : des poignées et des boutons de couleurs
  différentes.

    python outils/images.py <solidcraft-cli> <paquet du plugin (dossier)> <dossier de travail>
"""
import json
import math
import shutil
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw

CLI, PACKAGE, WORK = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
ROOT = Path(__file__).resolve().parent.parent
W, H = 512, 384
CARD, EDGE = (0xF4, 0xF6, 0xF9), (0xC3, 0xCD, 0xD9)
GREY, BLUE, BRASS = "#b4bec9", "#5aa8e6", "#d4a63a"
THREADS = {"M3": (3.0, 5.5, 2.4, 2.0), "M4": (4.0, 7.0, 3.2, 2.8), "M5": (5.0, 8.0, 4.7, 3.5), "M6": (6.0, 10.0, 5.2, 4.0), "M8": (8.0, 13.0, 6.8, 5.3), "M10": (10.0, 16.0, 8.4, 6.4)}
PLAY, NUT_Z = 0.3, 4.0
INSERTS = {"M3": (4.6, 5.7), "M4": (6.3, 8.1), "M5": (7.1, 9.5)}  # diamètre, longueur

# Chaque liste : ses images, la caméra, et si toutes ont la même échelle.
LISTS = [
    ({"type-poignee": {"spacing": 64}, "type-bouton": {"kind": "knob"}, "type-serrage": {"kind": "clamp"}, "type-axe": {"kind": "dial"}},
     None, {"yaw": -0.6, "pitch": 0.55}, False),
    ({"section-plate": {"spacing": 64, "section": "flat"}, "section-arrondie": {"spacing": 64}}, None, {"yaw": -0.45, "pitch": 0.6}, True),
    ({"tenue-plastique": {"kind": "knob", "knob_d": 26, "knob_h": 22}, "tenue-ecrou": {"kind": "knob", "knob_d": 26, "knob_h": 22, "hold": "nut"},
      "tenue-insert": {"kind": "knob", "knob_d": 26, "knob_h": 22, "hold": "insert"}},
     "knob", {"yaw": -0.85, "pitch": 0.3}, True),
    ({"bouton-rond": {"kind": "knob"}, "bouton-champignon": {"kind": "knob", "knob_shape": "mushroom"}}, None, {"yaw": -0.6, "pitch": 0.35}, True),
    ({"serrage-tete": {"kind": "clamp", "clamp_grip": "plain"}, "serrage-ecrou": {"kind": "clamp", "clamp_grip": "plain", "clamp_hold": "nut"}},
     "clamp", {"yaw": -0.85, "pitch": 0.4}, True),
    ({"prise-lobes": {"kind": "clamp"}, "prise-moletee": {"kind": "clamp", "clamp_grip": "knurl"}, "prise-ronde": {"kind": "clamp", "clamp_grip": "plain"}},
     None, {"yaw": -0.6, "pitch": 0.75}, True),
    ({"axe-molete": {"kind": "dial"}, "axe-lisse": {"kind": "dial", "dial_grip": "plain"}}, None, {"yaw": -0.6, "pitch": 0.6}, True),
    ({"axe-rond": {"kind": "dial", "shaft": "round", "dial_grip": "plain"}, "axe-en-d": {"kind": "dial", "dial_grip": "plain"}}, None, {"yaw": -0.6, "pitch": -1.1}, True),
]

# La présentation : chaque pièce, sa place (x, y) sur la table, sa couleur.
SCENE = [
    ({"spacing": 128, "room": 28, "width": 14}, -40, 70, 0),
    ({"spacing": 64, "section": "flat", "width": 10}, 110, 70, 1),
    ({"kind": "knob", "knob_d": 34, "knob_h": 28}, -120, -10, 2),
    ({"kind": "knob", "knob_shape": "mushroom", "knob_d": 30, "knob_h": 26}, -60, -20, 3),
    ({"kind": "clamp", "clamp_d": 40, "clamp_h": 16}, 5, -10, 4),
    ({"kind": "clamp", "clamp_grip": "knurl", "clamp_size": "M8", "clamp_d": 32}, 65, -20, 5),
    ({"kind": "clamp", "lobes": 3, "clamp_size": "M5", "clamp_d": 30, "clamp_h": 12}, 125, -10, 6),
    ({"kind": "dial", "dial_d": 22, "dial_h": 16}, -30, -75, 7),
    ({"kind": "dial", "dial_grip": "plain", "shaft": "round", "shaft_d": 4, "dial_d": 26, "dial_h": 14}, 40, -80, 8),
]
COLOURS = ["#3a6fc4", "#c8372d", "#5aa469", "#f2c14e", "#f28c38", "#7b5ea7", "#2f9c95", "#3b3b3b", "#d9548f"]
DEFAULTS = {"kind": "pull", "spacing": 96.0, "room": 25.0, "width": 12.0, "screw": "M4", "hold": "plastic", "knob_d": 30.0, "knob_h": 25.0,
            "clamp_size": "M6", "clamp_hold": "head", "clamp_d": 35.0, "clamp_h": 14.0, "dial_d": 20.0, "dial_h": 15.0}


def darker(colour, f=0.82):
    v = [int(colour[i:i + 2], 16) for i in (1, 3, 5)]
    return "#" + "".join(f"{round(c * f):02x}" for c in v)


def cli(*args):
    r = subprocess.run([CLI, *map(str, args)], capture_output=True, text=True, encoding="utf-8")
    if r.returncode:
        raise SystemExit(f"{args[:3]}: {r.stderr or r.stdout}")
    return r.stdout


def colour_of(name, colour):
    return BRASS if name.startswith("Laiton") else GREY if name.startswith("Objet") else colour


def snapshot(design, raw, args, colours):
    """Rend le dessin sans les traits des arêtes : le moteur de capture les dessine toujours. Un
    second rendu, tout blanc, les montre seuls (un trait plus sombre que ce qui l'entoure) ; ces
    points prennent la couleur voisine dans le rendu en couleurs."""
    from PIL import ImageChops, ImageFilter
    cli("snapshot", design, "--out", raw, *args, *colours)
    white = raw.with_name(raw.stem + "-blanc.png")
    names = [c.split(":color=")[0] for c in colours[1::2]]
    cli("snapshot", design, "--out", white, *args, *sum((["--body", f"{n}:color=#ffffff"] for n in names), []))
    img = Image.open(raw).convert("RGBA")
    lum = Image.open(white).convert("RGBA")
    grey = lum.convert("L")
    around = grey.filter(ImageFilter.MaxFilter(5))
    edges = ImageChops.subtract(around, grey).point(lambda v: 255 if v > 28 else 0)
    edges = ImageChops.multiply(edges, img.getchannel("A").point(lambda v: 255 if v > 250 else 0))
    edges = edges.filter(ImageFilter.MaxFilter(3))
    # La couleur voisine : le rendu en couleurs dont les traits sont effacés, puis étalé.
    rgb = img.convert("RGB")
    fill = rgb.filter(ImageFilter.MedianFilter(7))
    rgb.paste(fill, (0, 0), edges)
    out = rgb.convert("RGBA")
    out.putalpha(img.getchannel("A"))
    out.save(raw)


def card(raw, out, scale):
    """Pose le rendu sur la carte, à l'échelle donnée."""
    img = Image.open(raw).convert("RGBA")
    img = img.crop(img.getbbox())
    img = img.resize((round(img.width * scale), round(img.height * scale)), Image.LANCZOS)
    s = 3  # carte dessinée en grand puis réduite, pour des bords nets
    big = Image.new("RGBA", (W * s, H * s), (0, 0, 0, 0))
    d = ImageDraw.Draw(big)
    d.rounded_rectangle((3 * s, 3 * s, (W - 3) * s, (H - 3) * s), radius=26 * s, fill=CARD + (255,), outline=EDGE + (255,), width=3 * s)
    base = big.resize((W, H), Image.LANCZOS)
    base.alpha_composite(img, ((W - img.width) // 2, (H - img.height) // 2))
    base.save(out)


def build(cases):
    """Construit les pièces avec le plugin (ses essais servent de recettes)."""
    plugin = WORK / "plugin"
    shutil.rmtree(plugin, ignore_errors=True)
    shutil.copytree(PACKAGE, plugin)
    tests = plugin / "tests"
    shutil.rmtree(tests, ignore_errors=True)
    tests.mkdir()
    for name, params in cases.items():
        (tests / f"{name}.json").write_text(json.dumps({"entry": "poignee", "description": name, "params": params, "expect": {}}), encoding="utf-8")
    out = WORK / "dessins"
    shutil.rmtree(out, ignore_errors=True)
    cli("plugin", "test", plugin, "--out", out)
    return out


def bodies(design):
    ev = design.with_suffix(".eval.json")
    cli("eval", design, "--json-out", ev, "--quiet")
    return [b["name"] for b in json.loads(ev.read_text(encoding="utf-8"))["bodies"]]


def threads(d, z, name="filets"):
    """Les filets d'une tige grise, pris à la hauteur z, pour qu'elle se lise comme une vis."""
    a = math.radians(-120)
    return {"command": "solid.thread", "params": {"face": [round(d / 2 * math.cos(a), 4), round(d / 2 * math.sin(a), 4), z],
                                                   "designation": f"M{d:g}", "modeled": True, "name": name}}


def hexprism(name, s, z, height):
    """Un écrou ou une tête : un hexagone de s sur plat, deux côtés parallèles à X."""
    return [
        {"command": "sketch.create", "params": {"plane": "XY", "name": name}},
        {"command": "sketch.polygon.circumscribed", "params": {"sketch": name, "center": [0, 0], "diameter": s, "sides": 6, "angle": 0}},
        {"command": "solid.extrude", "params": {"sketch": name, "distance": height, "start_offset": z, "operation": "new", "body_name": f"Objet {name}"}},
    ]


def cylinder(name, d, z0, z1):
    return {"command": "solid.cylinder", "params": {"diameter": d, "height": z1 - z0, "axis": "Z", "base": [0, 0, z0], "operation": "new", "body_name": f"Objet {name}"}}


def cutaway(design, params, kind):
    """Le même dessin, un quart de la pièce ôté (x > 0, y < 0), avec la vis, l'écrou ou la tête en gris."""
    p = {**DEFAULTS, **params}
    part = bodies(design)[0]
    commands = [{"command": "solid.box", "params": {"length": 200, "width": 200, "height": 200, "corner": [0, -200, -50],
                 "operation": "cut", "targets": [part], "name": "quart"}}]
    if kind == "knob":
        d, s, m, _ = THREADS[p["screw"]]
        Hk = p["knob_h"]
        if p["hold"] == "nut":
            depth = min(NUT_Z + m + PLAY + 3.0, Hk - 2.0)
            commands += hexprism("ecrou", s, NUT_Z + 0.15, m)
        elif p["hold"] == "insert":
            depth = min(Hk - 2.0, 4 * d)
            od, il = INSERTS[p["screw"]]
            # L'insert, entier, couleur laiton, au ras du dessous : un fût et trois crans, percé
            # au diamètre de la vis.
            body = "Laiton insert"
            commands.append({"command": "solid.cylinder", "params": {"diameter": od - 0.9, "height": il, "axis": "Z", "base": [0, 0, 0], "operation": "new", "body_name": body}})
            for i, z in enumerate((0.0, il / 2 - 0.9, il - 1.8)):
                commands.append({"command": "solid.cylinder", "params": {"diameter": od, "height": 1.8, "axis": "Z", "base": [0, 0, round(z, 4)], "operation": "join", "targets": [body], "name": f"cran {i + 1}"}})
            commands.append({"command": "solid.cylinder", "params": {"diameter": d, "height": il + 2, "axis": "Z", "base": [0, 0, -1], "operation": "cut", "targets": [body], "name": "alésage"}})
        else:
            depth = min(Hk - 2.0, 4 * d)
        commands += [cylinder("vis", d, -8, depth - 0.5), cylinder("tete", 2 * d, -11, -8), threads(d, -4)]
        if p["hold"] == "insert":
            # La vis s'arrête sous l'insert, pour le laisser voir.
            commands[-3] = cylinder("vis", d, -8, -1.5)
            commands[-2] = cylinder("tete", 2 * d, -11, -8)
            commands[-1] = threads(d, -4)
    else:
        d, s, m, k = THREADS[p["clamp_size"]]
        Hc = p["clamp_h"]
        if p["clamp_hold"] == "nut":
            commands += hexprism("ecrou", s, Hc - m - 0.15, m)
            commands += [cylinder("vis", d, -14, Hc + 6), threads(d, -7)]
        else:
            commands += hexprism("tete", s, Hc - k - 0.15, k)
            commands += [cylinder("vis", d, -14, Hc - k - 0.15), threads(d, -7)]
    script = WORK / f"{design.stem}-coupe.json"
    script.write_text(json.dumps({"commands": commands}), encoding="utf-8")
    out = design.with_name(f"{design.stem}-coupe.sc")
    cli("run", script, "--in", design, "--save", out, "--quiet")
    return out


def pictures(only=None):
    for cases, cut, camera, same in LISTS:
        if only and not any(n.startswith(only) for n in cases):
            continue
        render(cases, cut, camera, same)


def render(cases, cut, camera, same):
    """Les images d'une liste ; à la même échelle si `same`, chacune à sa taille sinon."""
    designs = build(cases)
    raws = {}
    for name, params in cases.items():
        design = designs / f"{name}.sc"
        if cut:
            design = cutaway(design, params, cut)
        colours = []
        for b in bodies(design):
            colours += ["--body", f"{b}:color={colour_of(b, BLUE)}"]
        raw = WORK / f"{name}-brut.png"
        snapshot(design, raw, ["--width", 1200, "--height", 1200, "--camera", json.dumps(fit(design, camera)), "--no-grid", "--no-axes", "--transparent", "--quality", "fine"], colours)
        raws[name] = raw
    boxes = {n: Image.open(r).getbbox() for n, r in raws.items()}
    each = {n: min((W - 60) / (b[2] - b[0]), (H - 50) / (b[3] - b[1])) for n, b in boxes.items()}
    scale = min(each.values())
    for name, raw in raws.items():
        out = ROOT / "plugins" / "poignees" / "pictures" / f"{name}.png"
        card(raw, out, scale if same else each[name])
        print(out)


def fit(design, camera):
    """La caméra visant le centre de la pièce, assez loin pour la voir entière."""
    ev = design.with_suffix(".eval.json")
    cli("eval", design, "--json-out", ev, "--quiet")
    bs = json.loads(ev.read_text(encoding="utf-8"))["bodies"]
    lo = [min(b["bbox"]["min"][i] for b in bs) for i in range(3)]
    hi = [max(b["bbox"]["max"][i] for b in bs) for i in range(3)]
    centre = [(a + b) / 2 for a, b in zip(lo, hi)]
    size = max(b - a for a, b in zip(lo, hi))
    return {"target": centre, "distance": size * 3.2, **camera}


def cover():
    cases = {f"piece-{n + 1}": params for n, (params, *_) in enumerate(SCENE)}
    designs = build(cases)
    colours, inserts, prints, seen = [], [], [], set()
    for n, (params, x, y, colour) in enumerate(SCENE):
        name = f"piece-{n + 1}"
        design = designs / f"{name}.sc"
        p = {**DEFAULTS, **params}
        if p["kind"] == "pull":
            # Debout sur ses pieds, la barre en haut : (x, y, z) devient (x, -z, y).
            w = p["width"]
            matrix = [1, 0, 0, x, 0, 0, -1, y + w / 2, 0, 1, 0, 0]
            foot = 12.0
            for sx in (-p["spacing"] / 2, p["spacing"] / 2):
                prints.append({"command": "solid.box", "params": {"length": foot, "width": w, "height": 0.05, "center": [x + sx, y, 0.025], "operation": "new", "body_name": f"Ombre {len(prints) + 1}"}})
        else:
            matrix = [1, 0, 0, x, 0, 1, 0, y, 0, 0, 1, 0]
            dd = p["knob_d"] if p["kind"] == "knob" else p["clamp_d"] if p["kind"] == "clamp" else p["dial_d"]
            prints.append({"command": "solid.cylinder", "params": {"diameter": dd, "height": 0.05, "axis": "Z", "base": [x, y, 0], "operation": "new", "body_name": f"Ombre {len(prints) + 1}"}})
        inserts.append({"command": "component.insert_design", "params": {"path": str(design), "name": name, "to_matrix": matrix}})
        for b in bodies(design):
            assert b not in seen, f"deux corps s'appellent {b} : changez une cote"
            seen.add(b)
            colours += ["--body", f"{b}:color={colour_of(b, COLOURS[colour])}"]
    scene = WORK / "scene.json"
    scene.write_text(json.dumps({"commands": inserts}), encoding="utf-8")
    saved = WORK / "scene.sc"
    cli("run", scene, "--save", saved, "--quiet")
    camera = {"target": [0, 0, 10], "yaw": -0.3, "pitch": 0.6, "distance": 420}
    size = ["--width", 3200, "--height", 2000, "--camera", json.dumps(camera), "--no-grid", "--no-axes", "--transparent"]
    raw = WORK / "scene.png"
    snapshot(saved, raw, [*size, "--quality", "ultra"], colours)
    shadows = WORK / "ombres.json"
    shadows.write_text(json.dumps({"commands": prints}), encoding="utf-8")
    shade = WORK / "ombres.png"
    cli("snapshot", shadows, "--out", shade, *size, *sum((["--body", f"{f['params']['body_name']}:color=#000000"] for f in prints), []))
    # Les ombres : les empreintes, floues, sous les pièces.
    from PIL import ImageFilter
    img = Image.open(raw).convert("RGBA")
    mask = Image.open(shade).convert("RGBA").getchannel("A").filter(ImageFilter.GaussianBlur(22))
    shadow = Image.new("RGBA", img.size, (40, 50, 65, 0))
    shadow.putalpha(mask.point(lambda v: round(v * 0.42)))
    layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
    layer.alpha_composite(shadow)
    layer.alpha_composite(img)
    # Serrée sur les pièces, avec une marge, sur un fond clair dégradé, en 1600 × 1000.
    layer = layer.crop(layer.getbbox())
    cw, chh = 1600, 1000
    k = min((cw * 0.9) / layer.width, (chh * 0.86) / layer.height)
    layer = layer.resize((round(layer.width * k), round(layer.height * k)), Image.LANCZOS)
    bg = Image.new("RGBA", (cw, chh))
    d = ImageDraw.Draw(bg)
    top, bottom = (0xF4, 0xF6, 0xF9), (0xD6, 0xDD, 0xE6)
    for y in range(chh):
        f = y / (chh - 1)
        d.line([(0, y), (cw, y)], fill=tuple(round(a + (b - a) * f) for a, b in zip(top, bottom)) + (255,))
    bg.alpha_composite(layer, ((cw - layer.width) // 2, (chh - layer.height) // 2))
    out = ROOT / "images" / "couverture.png"
    bg.convert("RGB").save(out)
    print(out)


if __name__ == "__main__":
    WORK.mkdir(parents=True, exist_ok=True)
    if "--seules" in sys.argv:
        pictures(sys.argv[sys.argv.index("--seules") + 1])
    elif "--couverture" not in sys.argv:
        pictures()
        cover()
    else:
        cover()

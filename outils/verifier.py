"""Vérifie les pièces des essais (solidcraft-cli plugin test --out DIR) contre un calcul à part :
le volume (l'arche et ses arrondis, le profil tourné, le disque et ses creux, moins les trous, les
fentes et les logements), l'encombrement, et la place laissée : une vis, un écrou, une tête, un axe
un peu plus petits que leur logement n'y touchent rien ; un écrou tourné ou un axe rond dans un
trou en D le heurtent.

    python outils/verifier.py <cli> <dossier des essais>
"""
import json
import math
import subprocess
import sys
from pathlib import Path

import numpy as np

CLI, DIR = sys.argv[1], Path(sys.argv[2])
TESTS = Path(__file__).resolve().parent.parent / "plugins" / "poignees" / "tests"
DEFAULTS = {"kind": "pull", "spacing": 96.0, "room": 25.0, "width": 12.0, "section": "round", "screw": "M4", "hold": "plastic",
            "knob_shape": "round", "knob_d": 30.0, "knob_h": 25.0, "clamp_size": "M6", "clamp_hold": "head", "clamp_grip": "lobes", "lobes": 5,
            "clamp_d": 35.0, "clamp_h": 14.0, "shaft": "d", "shaft_d": 6.0, "depth": 10.0, "dial_grip": "knurl", "dial_d": 20.0, "dial_h": 15.0}
# Les règles du plugin, redites ici.
THREADS = {"M3": (3.0, 0.5, 5.5, 2.4, 2.0), "M4": (4.0, 0.7, 7.0, 3.2, 2.8), "M5": (5.0, 0.8, 8.0, 4.7, 3.5),
           "M6": (6.0, 1.0, 10.0, 5.2, 4.0), "M8": (8.0, 1.25, 13.0, 6.8, 5.3), "M10": (10.0, 1.5, 16.0, 8.4, 6.4)}
PLAY, SHAFT_PLAY, WALL, BAR, BEFORE_NUT, NUT_Z = 0.3, 0.1, 2.0, 8.0, 4.0, 4.0
MARK_W, MARK_D, FLUTE, FLUTE_PITCH = 1.2, 0.8, 0.9, 3.5
INSERTS = {"M3": (4.6, 5.7, 4.0), "M4": (6.3, 8.1, 5.6), "M5": (7.1, 9.5, 6.4)}  # diamètre, longueur, trou
INSERT_ROOM = 1.0
COS30 = math.cos(math.radians(30))
DELTA = (10 - 3 * math.pi) / (3 * (4 - math.pi))  # le centre du copeau d'un arrondi, en rayons


def case(name):
    c = json.loads((TESTS / f"{name}.json").read_text(encoding="utf-8"))
    p = {k[:-3] if k.endswith("_en") else k: v for k, v in c["params"].items() if k != "lang"}
    return {**DEFAULTS, **p}


fails = 0


def check(label, got, want, tol):
    global fails
    ok = abs(got - want) <= tol
    fails += not ok
    print(f"  {'ok ' if ok else 'ÉCHEC'} {label} : {got:.3f} (attendu {want:.3f} ± {tol:.3f})")


def overlaps(design, objects, tag):
    """Pour chaque objet ajouté seul au dessin, le volume qu'il partage avec la pièce, en mm³."""
    found = []
    for i, cmds in enumerate(objects):
        path = DIR / f"_{tag}{i}.json"
        path.write_text(json.dumps({"commands": cmds + [{"command": "inspect.interference", "params": {}}]}), encoding="utf-8")
        out = DIR / f"_{tag}{i}.out.json"
        r = subprocess.run([CLI, "run", str(path), "--in", str(design), "--results", "--quiet", "--json-out", str(out)], capture_output=True, text=True, encoding="utf-8")
        if r.returncode:
            raise SystemExit(f"{design}: {r.stderr}")
        res = json.loads(out.read_text(encoding="utf-8"))
        steps = res if isinstance(res, list) else res["results"]
        total = 0.0
        for s in steps:
            s = s.get("result", s) if isinstance(s, dict) else s
            if isinstance(s, dict) and "interferences" in s:
                total = sum(x["volume_mm3"] for x in s["interferences"])
        found.append(total)
    return found


def rod(r, base, axis, length, name="objet", op="new"):
    params = {"radius": r, "height": length, "base": base, "axis": axis, "operation": op}
    if op == "new":
        params["body_name"] = name
    else:
        params["targets"] = [name]
    return [{"command": "solid.cylinder", "params": params}]


# --- Poignée -------------------------------------------------------------------------------

def pull(p):
    d, pitch, s, m, _ = THREADS[p["screw"]]
    nut, ins = p["hold"] == "nut", p["hold"] == "insert"
    od, il, ih = INSERTS[p["screw"]]
    foot = max((s + PLAY + 2 * WALL) if nut else (od + 2 * WALL) if ins else (d + 6.0), 12.0)
    c, w, room = p["spacing"] / 2, p["width"], p["room"]
    reach = room + BAR
    xo, xi = c + foot / 2, c - foot / 2
    ri = min(room / 3, (p["spacing"] - foot) / 4, 5.0)
    ro = min(BAR, foot) * 0.8
    k = 1 - math.pi / 4
    area = 2 * xo * reach - 2 * xi * room + 2 * ri * ri * k - 2 * ro * ro * k
    v = area * w
    r = min(w * 0.5, BAR * 0.5 - 0.3, foot * 0.5 - 0.3)
    hole = d + PLAY if nut or ins else d - pitch
    rh = hole / 2
    wide = ih / 2 if ins else rh
    if p["section"] == "round":
        a = r * r * k
        straight = 2 * (reach - ro) + 2 * (xo - ro) + 2 * (room - ri) + 2 * (xi - ri)
        v -= a * straight + 2 * a * (math.pi / 2) * (ro - DELTA * r) + 2 * a * (math.pi / 2) * (ri + DELTA * r)
        # Le trou ne touche pas les arrondis : il n'entre pas dans le coin qu'un arrondi ôte
        # (au-delà de foot/2 − r en largeur et de w − r en hauteur), ou il y reste dans son cercle.
        corner = math.hypot(max(foot / 2 - r, 0), max(w / 2 - r, 0))
        assert wide < corner or corner + wide <= r, "le trou touche un arrondi"
    depth = min(BEFORE_NUT + m + PLAY + 3.0, reach - 1.5) if nut else reach - 2.0
    v -= 2 * math.pi * rh * rh * depth
    idepth = il + INSERT_ROOM
    if ins:
        v -= 2 * math.pi * (ih * ih / 4 - rh * rh) * idepth
    info = {"c": c, "w": w, "depth": depth, "hole": hole, "d": d, "s": s, "m": m, "nut": nut, "ins": ins, "ih": ih, "idepth": idepth}
    if nut:
        flats, corners = s + PLAY, (s + PLAY) / COS30
        floor = w / 2 - corners / 2
        mm = m + PLAY
        slot = flats * mm * (w - floor) - math.pi * rh * rh * mm
        if p["section"] == "round":
            # Les arrondis du dessus déjà ôtés là où passe la fente, de chaque côté du pied.
            g0 = foot / 2 - flats / 2
            u = np.linspace(g0, r, 20001) if g0 < r else np.array([r, r])
            drop = r - np.sqrt(np.maximum(r * r - (r - u) ** 2, 0))
            slot -= 2 * np.trapezoid(drop, u) * mm
        v -= 2 * slot
        info.update(floor=floor, flats=flats, corners=corners)
    return v, (p["spacing"] + foot, reach, w), info


def pull_tests(p, info):
    c, w, depth = info["c"], info["w"], info["depth"]
    tests, labels = [], []
    for x in (-c, c):
        if info["nut"]:
            tests.append(rod(info["d"] / 2, [x, -5, w / 2], [0, 1, 0], depth + 5 - 0.1))
            labels.append("la vis passe sans toucher")
            tests.append(rod(info["s"] / 2, [x, BEFORE_NUT + 0.01, w / 2], [0, 1, 0], info["m"]))
            labels.append("l'écrou (son cercle sur plat) entre sans toucher")
        elif info["ins"]:
            tests.append(rod(info["ih"] / 2 - 0.01, [x, -5, w / 2], [0, 1, 0], info["idepth"] + 5 - 0.1))
            labels.append("le trou de l'insert est libre")
            tests.append(rod(info["d"] / 2, [x, -5, w / 2], [0, 1, 0], depth + 5 - 0.1))
            labels.append("la vis passe sans toucher")
        else:
            tests.append(rod(info["hole"] / 2 - 0.01, [x, -5, w / 2], [0, 1, 0], depth + 5 - 0.1))
            labels.append("le trou est libre sur toute sa profondeur")
    return tests, labels


# --- Bouton de meuble ----------------------------------------------------------------------

def knob(p):
    d, pitch, s, m, _ = THREADS[p["screw"]]
    nut, ins = p["hold"] == "nut", p["hold"] == "insert"
    od, il, ih = INSERTS[p["screw"]]
    R, H = p["knob_d"] / 2, p["knob_h"]
    rt = min(R * 0.35, H / 3, 5.0)
    pts = [(0.0, 0.0)]
    if p["knob_shape"] == "mushroom":
        need = ((s + PLAY) / COS30 / 2 + WALL) if nut else (od / 2 + WALL) if ins else (d / 2 + 3.0)
        n = max(2 * R * 0.3, need)
        z1 = H - rt - 2.0 - (R - n)
        pts += [(n + 2.0, 0.0), (n, 2.0), (n, z1), (R, z1 + R - n)]
    else:
        pts.append((R, 0.0))
    pts.append((R, H - rt))
    for t in np.linspace(0, math.pi / 2, 4001)[1:]:
        pts.append((R - rt + rt * math.cos(t), H - rt + rt * math.sin(t)))
    pts += [(0.0, H)]
    xs, ys = np.array([q[0] for q in pts]), np.array([q[1] for q in pts])
    x2, y2 = np.roll(xs, -1), np.roll(ys, -1)
    cross = xs * y2 - x2 * ys
    v = 2 * math.pi * abs(np.sum((xs + x2) * cross) / 6)
    hole = d + PLAY if nut or ins else d - pitch
    depth = min(NUT_Z + m + PLAY + 3.0, H - 2.0) if nut else min(H - 2.0, 4 * d)
    v -= math.pi * (hole / 2) ** 2 * depth
    idepth = il + INSERT_ROOM
    if ins:
        v -= math.pi * (ih * ih / 4 - hole * hole / 4) * idepth
    info = {"H": H, "hole": hole, "depth": depth, "nut": nut, "d": d, "s": s, "m": m, "ins": ins, "ih": ih, "idepth": idepth}
    if nut:
        flats, corners, mm = s + PLAY, (s + PLAY) / COS30, m + PLAY
        # La fente, tranche par tranche : le rectangle dans le profil, moins le trou.
        step = 0.01
        X, Y = np.meshgrid(np.arange(-corners / 2 + step / 2, R + 1, step), np.arange(-flats / 2 + step / 2, flats / 2, step))
        rr = np.hypot(X, Y)
        prof = lambda z: np.interp(z, [q[1] for q in pts[:-1]], [q[0] for q in pts[:-1]]) if p["knob_shape"] == "mushroom" else R
        zs = np.linspace(NUT_Z, NUT_Z + mm, 41)
        areas = [np.count_nonzero((rr <= prof(z)) & (rr > hole / 2)) * step * step for z in zs]
        v -= np.trapezoid(areas, zs)
        info.update(flats=flats, corners=corners)
    return v, (2 * R, 2 * R, H), info


def knob_tests(p, info):
    tests, labels = [], []
    if info["nut"]:
        tests += [rod(info["d"] / 2, [0, 0, -5], [0, 0, 1], info["depth"] + 5 - 0.1), rod(info["s"] / 2, [0, 0, NUT_Z + 0.01], [0, 0, 1], info["m"])]
        labels += ["la vis passe sans toucher", "l'écrou (son cercle sur plat) entre sans toucher"]
    elif info["ins"]:
        tests += [rod(info["ih"] / 2 - 0.01, [0, 0, -5], [0, 0, 1], info["idepth"] + 5 - 0.1), rod(info["d"] / 2, [0, 0, -5], [0, 0, 1], info["depth"] + 5 - 0.1)]
        labels += ["le trou de l'insert est libre", "la vis passe sans toucher"]
    else:
        tests.append(rod(info["hole"] / 2 - 0.01, [0, 0, -5], [0, 0, 1], info["depth"] + 5 - 0.1))
        labels.append("le trou est libre sur toute sa profondeur")
    return tests, labels


# --- Boutons de serrage et d'axe -----------------------------------------------------------

def disc(p):
    clamp = p["kind"] == "clamp"
    R = (p["clamp_d"] if clamp else p["dial_d"]) / 2
    H = p["clamp_h"] if clamp else p["dial_h"]
    grip = p["clamp_grip"] if clamp else p["dial_grip"]
    c = min(H / 5, 1.5)
    apex = H - c + R
    step = 0.02
    g = np.arange(-R - 1 + step / 2, R + 1, step)
    X, Y = np.meshgrid(g, g)
    rho = np.hypot(X, Y)
    ang = np.arctan2(Y, X)
    top = np.minimum(H, apex - rho)
    top[rho > R] = 0
    if grip == "lobes":
        n = p["lobes"]
        rs = R * math.sin(math.pi / n) * 0.6
        cuts = [(R + 0.25 * rs, rs, 2 * math.pi * i / n) for i in range(n)]
    elif grip == "knurl":
        n = max(math.floor(math.pi * 2 * R / FLUTE_PITCH + 0.5), 12)
        cuts = [(R + 0.2, FLUTE, 2 * math.pi * i / n) for i in range(n)]
    else:
        cuts = []
    for at, rs, a in cuts:
        top[np.hypot(X - at * math.cos(a), Y - at * math.sin(a)) < rs] = 0
    bottom = np.zeros_like(top)
    info = {"R": R, "H": H, "clamp": clamp}
    if clamp:
        d, pitch, s, m, k = THREADS[p["clamp_size"]]
        pocket = (m if p["clamp_hold"] == "nut" else k) + PLAY
        flats = s + PLAY
        u = np.abs(Y)
        inhex = (u <= flats / 2) & (np.abs(X) * COS30 + u * 0.5 <= flats / 2)
        top = np.where(inhex, np.minimum(top, H - pocket), top)
        top[rho < (d + PLAY) / 2] = 0
        info.update(d=d, s=s, pocket=pocket, flats=flats)
    else:
        sd = p["shaft_d"]
        r = (sd + SHAFT_PLAY) / 2
        hole = rho < r
        if p["shaft"] == "d":
            hole &= X < sd / 4 + SHAFT_PLAY / 2
        bottom = np.where(hole, p["depth"], 0)
        mark = (X >= R * 0.3) & (np.abs(Y) <= MARK_W / 2)
        top = np.where(mark, np.minimum(top, H - MARK_D), top)
        info.update(sd=sd, depth=p["depth"], d_shaft=p["shaft"] == "d")
    h = np.maximum(top - bottom, 0)
    v = float(h.sum() * step * step)
    solid = h > 0
    xs, ys = X[solid], Y[solid]
    size = (xs.max() - xs.min() + step, ys.max() - ys.min() + step, H)
    return v, size, info


def disc_tests(p, info):
    H = info["H"]
    tests, labels = [], []
    if info["clamp"]:
        tests += [rod(info["d"] / 2, [0, 0, -5], [0, 0, 1], H + 10), rod(info["s"] / 2, [0, 0, H - info["pocket"] + 0.01], [0, 0, 1], 5)]
        labels += ["la vis passe sans toucher", "la tête ou l'écrou (son cercle sur plat) entre sans toucher"]
    else:
        sd, depth = info["sd"], info["depth"]
        if info["d_shaft"]:
            # L'axe en D : un cylindre de son diamètre, coupé d'un plat à un quart du diamètre.
            big = 1000.0
            tests.append(rod(sd / 2, [0, 0, -5], [0, 0, 1], depth + 5 - 0.01)
                         + rod(big, [sd / 4 - big, 0, -6], [0, 0, 1], depth + 10, op="intersect"))
        else:
            tests.append(rod(sd / 2, [0, 0, -5], [0, 0, 1], depth + 5 - 0.01))
        labels.append("l'axe entre sans toucher")
    return tests, labels


def turned(p, info):
    """Un objet qui doit heurter la pièce : l'écrou tourné (son cercle sur angles), ou un axe rond
    dans un trou en D."""
    if p["kind"] == "pull" and info["nut"]:
        return rod(info["corners"] / 2 - 0.05, [info["c"], BEFORE_NUT + 0.01, info["w"] / 2], [0, 1, 0], info["m"]), "l'écrou ne peut pas tourner dans sa fente"
    if p["kind"] == "knob" and info["nut"]:
        return rod(info["corners"] / 2 - 0.05, [0, 0, NUT_Z + 0.01], [0, 0, 1], info["m"]), "l'écrou ne peut pas tourner dans sa fente"
    if p["kind"] == "clamp":
        return rod(info["flats"] / COS30 / 2 - 0.05, [0, 0, info["H"] - info["pocket"] + 0.01], [0, 0, 1], 5), "la tête ou l'écrou ne peut pas tourner"
    if p["kind"] == "dial" and info["d_shaft"]:
        return rod(info["sd"] / 2, [0, 0, -5], [0, 0, 1], info["depth"] + 5 - 0.01), "un axe rond heurte le plat"
    return None, None


for design in sorted(DIR.glob("*.sc")):
    p = case(design.stem)
    print(design.stem)
    kind = p["kind"]
    if kind == "pull":
        want, size, info = pull(p)
        tests, labels = pull_tests(p, info)
    elif kind == "knob":
        want, size, info = knob(p)
        tests, labels = knob_tests(p, info)
    else:
        want, size, info = disc(p)
        tests, labels = disc_tests(p, info)
    ev = DIR / f"{design.stem}.eval.json"
    r = subprocess.run([CLI, "eval", str(design), "--json-out", str(ev), "--quiet"], capture_output=True, text=True, encoding="utf-8")
    if r.returncode:
        raise SystemExit(f"{design.stem}: {r.stderr}")
    bodies = json.loads(ev.read_text(encoding="utf-8"))["bodies"]
    check("nombre de corps", len(bodies), 1, 0)
    b = bodies[0]
    tol = max(want * (2e-3 if kind in ("clamp", "dial") else 5e-4), 0.5)
    check("volume (mm³)", b["volume_mm3"], want, tol)
    lo, hi = b["bbox"]["min"], b["bbox"]["max"]
    bt = 0.06 if kind in ("clamp", "dial") else 0.02
    check("encombrement en X", hi[0] - lo[0], size[0], bt)
    check("encombrement en Y", hi[1] - lo[1], size[1], bt)
    check("posée à z = 0", lo[2], 0.0, 0.001)
    check("hauteur", hi[2], size[2], 0.01)
    got = overlaps(design, tests, "place")
    for label, g in zip(labels, got):
        check(label, g, 0.0, 1e-6)
    obj, label = turned(p, info)
    if obj:
        got = overlaps(design, [obj], "tourne")
        check(label, float(got[0] > 0.001), 1.0, 0)

print("Tout est bon." if not fails else f"{fails} échec(s).")
sys.exit(1 if fails else 0)

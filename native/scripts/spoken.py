"""What VoiceOver has to go on, on every screen: fails when something to press has no name, is too small to hit, shares
its name with another thing to press, or is read before what's above it. `--say SCREEN` prints a screen as it's read."""
import concurrent.futures as pool
import collections, json, os, subprocess, sys, tempfile

from texts import APP, screens

PRESSED = ("button", "tab", "link", "checkbox", "radio", "switch", "textbox", "text_input", "searchbox")
SIZES = [("375x667", "1"), ("402x874", "1"), ("375x667", "1.9")]


def read(screen, size, scale):
    env = {**os.environ, "BUDGY_SAFE": "1", "BUDGY_SCREEN": screen}
    with tempfile.TemporaryDirectory() as d:
        run = subprocess.run([APP, "--size", size, "--text-scale", scale, "--snap", d + "/a.png", "--tree", d + "/a.json", "--at", "2"], env=env, capture_output=True, text=True)
        if run.returncode:
            sys.exit(run.stderr[-500:])
        return json.load(open(d + "/a.json"))["accessibility"]


def said(x, inside=(), modal=None):
    """Everything with a name or to press, in order."""
    name, role = (x.get("name") or "").strip(), x["role"]
    press = role in PRESSED or "click" in x.get("actions", [])
    if name or press:
        yield {**x, "name": name, "press": press, "inside": inside}
    for c in x.get("children", []):
        yield from said(c, inside + (x.get("key") or "",))


def check(job):
    screen, size, scale = job
    all, bad = list(said(read(*job))), []
    where = f"{screen} {size} x{scale}"
    names = collections.Counter()
    for x in all:
        if not x["press"]:
            continue
        if not x["name"]:
            bad.append(f"{where}: {x['role']} {x.get('key')!r} has no name")
        w, h = x["bounds"][2:]
        zoom = float(scale)
        # A tab's word can be short: there's room beside it, and a near miss lands on it.
        least = [30 if x["role"] == "tab" else 43.5, 43.5]
        # Spending's bars are a row each, edge to edge, and a second tap takes one back.
        if (x.get("key") or "").startswith("by-"):
            least = [22, 33.5]
        if "disabled" not in x.get("states", []) and any(a < b / max(1, min(zoom, 1.4)) - 0.5 for a, b in zip((w, h), least)) and w > 0 and h > 0:
            bad.append(f"{where}: {x['name']!r} is {w:.0f} by {h:.0f}")
        if x["role"] != "tab":
            names[(x["role"], x["name"])] += 1
    for a, b in zip(all, all[1:]):
        # The bar at the bottom and a sheet float: they're read after what's under them.
        if b["role"] == "menu":
            continue
        # What's scrolled out of sight is under the next thing only on paper.
        if {k for k in a["inside"] if k.endswith("-scroll")} != {k for k in b["inside"] if k.endswith("-scroll")}:
            continue
        if a["inside"][:5] == b["inside"][:5] and b["bounds"][1] + b["bounds"][3] < a["bounds"][1] + 1 and b["bounds"][0] < a["bounds"][0] + a["bounds"][2]:
            bad.append(f"{where}: {b['name']!r} is read after {a['name']!r}, under it")
    bad += [f"{where}: {n} are all {name!r}" for (role, name), n in names.items() if n > 1 and name]
    return bad


if __name__ == "__main__":
    if sys.argv[1:2] == ["--say"]:
        for x in said(read(sys.argv[2], "402x874", "1")):
            print(f"{x['role']:9} {x['name'][:110]}{'  <' + ','.join(x['states']) + '>' if x.get('states') else ''}{'  (' + x['description'] + ')' if x.get('description') else ''}")
        sys.exit()
    jobs = [(s, z, t) for s in sys.argv[1:] or screens() for z, t in SIZES]
    with pool.ThreadPoolExecutor(os.cpu_count()) as p:
        bad = [x for found in p.map(check, jobs) for x in found]
    print("\n".join(bad))
    print(f"{len(jobs)} screens read, {len(bad)} faults")
    sys.exit(bool(bad))

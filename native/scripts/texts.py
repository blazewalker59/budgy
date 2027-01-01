"""Every screen, with the demo's own data, with awkward data and on the days a date reads differently, at each phone and
text size: fails when a text is drawn over another, over an icon, a button or a bar that isn't its own, touches one, or
is cut off at the side. Run by check.sh."""
import concurrent.futures as pool
import json, os, re, subprocess, sys, tempfile

APP = "./target/debug/budgy-phone"
# The smallest phone, the usual one and the largest; text as it comes, large, and larger still.
SIZES = ["375x667", "402x874", "440x956"]
TEXTS = ["1", "1.35", "1.9"]
# The demo is on Dec 18, mid-month. These are it on a year's first and last day, a month's last and a leap day.
MENU = re.compile(r"/(months-menu|orders|periods|only|whose)(/|$)")
NEW = ["overview", "setup-card", "spending", "budget", "bills", "bills-by-date", "accounts", "money-in", "pay", "worth", "updates", "first-targets", "filter", "search"]
DAYS = sorted(os.listdir("scripts/days"))


def screens():
    src = open("src/screens.rs").read()
    return re.findall(r'^    \("([a-z-]+)", \|', src, re.M)


def boxes(tree):
    """Each text that shows, where it's drawn, and what it floats on."""
    clips, out = {}, []
    for e in tree["elements"]:
        if e.get("clips"):
            clips[e["path"]] = e["rect"]
        # What's typed in a field scrolls inside it.
        if "textStyle" not in e or e["role"] in ("textbox", "text_input", "textfield") or not e["text"].strip() or e["opacity"] * e["layerOpacity"] < 0.05:
            continue
        x, y, w, h = e["rect"]
        # What's drawn can be wider than the room it was given.
        w = max(w if e.get("truncate") else 0, e["textSize"][0]) if not e.get("textCut") else w
        h = max(h, e["textSize"][1])
        # Letters, not the lines' space above and below.
        air = (e["textStyle"]["lineHeight"] - e["textStyle"]["size"]) / 2 + 1
        box = [x, y + air, x + w, y + h - air]
        up, cut = e["path"], False
        while "/" in up:
            up = up.rsplit("/", 1)[0]
            if up in clips:
                cx, cy, cw, ch = clips[up]
                # A list's own height isn't a cut: what's further down is scrolled to.
                cut = cut or (box[2] > cx + cw + 1 and box[0] < cx + cw)
                box = [max(box[0], cx), box[1], min(box[2], cx + cw), box[3]]
        if box[2] - box[0] > 1:
            out.append((e["path"], e["text"], box, cut))
    return out


def things(tree):
    """Icons, and whatever is painted: a button, a bar, a chip."""
    wide, clips, out = tree["viewport"][0] if isinstance(tree["viewport"], list) else 9999, {}, []
    for e in tree["elements"]:
        if e.get("clips"):
            clips[e["path"]] = e["rect"]
        x, y, w, h = e["rect"]
        painted = e.get("fill", "#00000000")[7:] not in ("", "00")
        # Everyone's bar, that a figure is written on.
        if e.get("key") == "ground":
            continue
        # A hairline is a rule, and something as wide as the phone is the ground.
        if e["opacity"] * e["layerOpacity"] < 0.05 or not (e["role"] == "icon" or painted) or min(w, h) < 3 or w > wide - 2:
            continue
        box, up = [x, y, x + w, y + h], e["path"]
        while "/" in up:
            up = up.rsplit("/", 1)[0]
            if up in clips:
                cx, _, cw, _ = clips[up]
                box[0], box[2] = max(box[0], cx), min(box[2], cx + cw)
        if box[2] - box[0] > 1:
            out.append((e["path"], e["role"] == "icon", e.get("label") or e.get("key") or e["role"], box))
    return out


def layer(path):
    """The bar floats over the page, a page over the one it came from, and a menu or a sheet over all of them."""
    if MENU.search(path):
        return "menu"
    parts = path.split("/")
    page = max([i for i, p in enumerate(parts) if p.startswith("nav-page-")], default=1)
    feed = max([i for i, p in enumerate(parts) if p.endswith("-scroll")], default=0)
    return "/".join(parts[: max(page, feed) + 1])


def check(job):
    screen, size, scale, awkward, day = job
    env = {**os.environ, "BUDGY_SAFE": "1", "BUDGY_SCREEN": screen, **({"BUDGY_AWKWARD": "1"} if awkward else {}), **({"BUDGY_DEMO": "scripts/days/" + day} if day else {})}
    with tempfile.TemporaryDirectory() as d:
        run = subprocess.run([APP, "--size", size, "--text-scale", scale, "--snap", d + "/a.png", "--tree", d + "/a.json", "--at", "2"], env=env, capture_output=True, text=True)
        if run.returncode or not os.path.exists(d + "/a.json"):
            return [f"{screen} {size} x{scale}{' awkward' if awkward else ''}{' ' + day if day else ''}: {run.stderr.strip()[-300:]}"]
        tree = json.load(open(d + "/a.json"))
    wide, all, paint, bad = float(size.split("x")[0]), boxes(tree), things(tree), []
    where = f"{screen} {size} x{scale}{' awkward' if awkward else ''}{' ' + day if day else ''}"
    for i, (p, a, x, cut) in enumerate(all):
        if cut or x[2] > wide + 1 or x[0] < -1:
            bad.append(f"{where}: {a!r} goes off the side")
        for q, b, y, _ in all[i + 1 :]:
            if layer(p) != layer(q):
                continue
            over = min(x[2], y[2]) - max(x[0], y[0]), min(x[3], y[3]) - max(x[1], y[1])
            if over[0] > 1 and over[1] > 1:
                bad.append(f"{where}: {a!r} over {b!r}")
            # A figure is set a digit at a time.
            elif over[0] > -3 and over[1] > 1 and min(len(a), len(b)) > 1:
                bad.append(f"{where}: {a!r} touches {b!r}")
        for q, glyph, name, y in paint:
            if p == q or layer(p) != layer(q) or p.startswith(q + "/") or q.startswith(p + "/"):
                continue
            over = min(x[2], y[2]) - max(x[0], y[0]), min(x[3], y[3]) - max(x[1], y[1])
            if over[1] > 1 and over[0] > (0 if glyph else 1):
                bad.append(f"{where}: {a!r} over {'the icon ' if glyph else ''}{name!r}")
    return bad


if __name__ == "__main__":
    only = sys.argv[1:]
    some = only or screens()
    jobs = [(s, z, t, a, None) for s in some for z in SIZES for t in TEXTS for a in (False, True)]
    # Dates are at their tightest on the two smaller phones, before large text moves them under the names.
    jobs += [(s, z, t, False, d) for s in some for z in SIZES[:2] for t in TEXTS[:2] for d in DAYS]
    # A Household just started has nothing in it.
    jobs += [(s, z, t, False, "../new") for s in some if s in NEW for z in SIZES for t in TEXTS]
    # GitHub's Mac is slow: there, where it's tightest. All of it runs here before each build.
    if os.environ.get("CI"):
        jobs = [j for j in jobs if j[1] == SIZES[0] and j[4] in (None, "2027-01-01", "../new")]
    with pool.ThreadPoolExecutor(os.cpu_count()) as p:
        bad = [x for found in p.map(check, jobs) for x in found]
    print("\n".join(bad))
    print(f"{len(jobs)} layouts, {len(bad)} texts where they shouldn't be")
    sys.exit(bool(bad))

"""Collects the licences of everything inside the Windows app into docs/THIRD-PARTY.txt and stops on a licence that would restrict selling it.
Run: python3 scripts/third_party.py   (after cargo fetch and npm install)"""
import json, pathlib, re, subprocess, sys
R = pathlib.Path(__file__).resolve().parent.parent
meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc", "--manifest-path", str(R / "src-tauri/Cargo.toml")]))
pk = {p["id"]: p for p in meta["packages"]}; nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
seen, todo = set(), [meta["resolve"]["root"]]
while todo:
    i = todo.pop()
    if i in seen: continue
    seen.add(i)
    todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] in (None, "build") for k in d["dep_kinds"])]
items = []
def texts(d):
    out = []
    for f in sorted(pathlib.Path(d).glob("*")):
        if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|notice|unlicense)", f.name): out.append(f.read_text("utf-8", "replace").strip())
    return out
for i in seen:
    p = pk[i]
    if i == meta["resolve"]["root"]: continue
    here = pathlib.Path(p["manifest_path"]).parent
    extra = [f.read_text('utf-8', 'replace').strip() for g in ('vendor/COPYING', 'whisper.cpp/LICENSE') for f in here.glob(g)]
    items.append((p["name"], p["version"], p.get("license") or "see text", p.get("repository") or "", texts(here) + extra))
lock = json.loads((R / "package-lock.json").read_text())
for k, v in lock["packages"].items():
    if not k or v.get("dev"): continue
    d = R / k; j = json.loads((d / "package.json").read_text())
    items.append((j["name"], j["version"], str(j.get("license")), str((j.get("repository") or {}).get("url", "") if isinstance(j.get("repository"), dict) else j.get("repository") or ""), texts(d)))
bad = []
for n, v, l, *_ in items:
    alts = re.split(r"\s+OR\s+|/", l.replace("(", "").replace(")", ""))
    if all(re.search(r"GPL|AGPL|SSPL|BUSL|CC-BY-NC|Commons Clause", a) for a in alts): bad.append(f"{n} {v}: {l}")
items.sort(key=lambda x: x[0].lower())
o = ["Third-party software and data in My Desktop Hub / MyDesktop Ultra", "",
     "Weather: data from MET Norway (https://api.met.no), CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/). Highs and lows are worked out by this app.",
     "City names and positions: GeoNames (https://www.geonames.org), CC BY 4.0, shortened to larger places.",
     "WebP pictures: libwebp, Copyright (c) 2010 Google Inc., BSD 3-Clause licence.",
     "Sound recognition: whisper.cpp and ggml, Copyright (c) The ggml authors, MIT licence.", ""]
uniq = {}
for n, v, l, r, t in items:
    o.append(f"{n} {v} - {l} {r}".rstrip())
    for x in t: uniq.setdefault(re.sub(r"\s+", " ", x), (x, []))[1].append(f"{n} {v}")
o += ["", "=" * 70, "Licence texts", ""]
for x, who in uniq.values(): o += ["-" * 70, "Used by: " + ", ".join(sorted(set(who))), "", x, ""]
(R / "docs/THIRD-PARTY.txt").write_text("\n".join(o), encoding="utf-8")
print(len(items), "components;", "copyleft problem: " + "; ".join(bad) if bad else "no GPL-type licence found")
print("weak copyleft (file-level, allowed):", sorted({f"{n} {l}" for n, v, l, *_ in items if "MPL" in l and " OR " not in l}))
print("no licence text:", [n for n, v, l, r, t in items if not t][:40])
sys.exit(1 if bad else 0)

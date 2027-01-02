"""Security watch: looks up every component in docs/security/components.json in OSV.dev and in CISA's list of holes that
attackers already use (KEV). Runs daily in GitHub Actions. Standard library only.
  python3 scripts/security_watch.py            check, write report.md, print result
  python3 scripts/security_watch.py --collect A/ B/   rebuild components.json from the lock files of app folders
Exit code: 0 nothing urgent, 2 a component is on the KEV list (GitHub then e-mails the owner)."""
import datetime as dt, json, pathlib, re, sys, urllib.request
R = pathlib.Path(__file__).resolve().parent.parent
LIST, KEV, OSV = R / "docs/security/components.json", "https://www.cisa.gov/sites/default/files/feeds/known_exploited_vulnerabilities.json", "https://api.osv.dev/v1/"
def collect(dirs):
    s = set()
    for d in map(pathlib.Path, dirs):
        for k, v in json.loads((d / "package-lock.json").read_text())["packages"].items():
            if k and not v.get("dev") and v.get("version"): s.add(("npm", k.split("node_modules/")[-1], v["version"]))
        for m in re.finditer(r'name = "([^"]+)"\nversion = "([^"]+)"\nsource = "registry', (d / "src-tauri/Cargo.lock").read_text()): s.add(("crates.io", m[1], m[2]))
    LIST.parent.mkdir(parents=True, exist_ok=True); LIST.write_text(json.dumps([list(x) for x in sorted(s)], indent=0) + "\n"); return s
def get(url, body=None):
    q = urllib.request.Request(url, data=json.dumps(body).encode() if body is not None else None, headers={"Content-Type": "application/json", "User-Agent": "streamic-security-watch"})
    with urllib.request.urlopen(q, timeout=60) as r: return json.load(r)
def check(comps, get=get):
    found = {}
    for i in range(0, len(comps), 500):
        part = comps[i:i + 500]
        res = get(OSV + "querybatch", {"queries": [{"package": {"ecosystem": e, "name": n}, "version": v} for e, n, v in part]})["results"]
        for c, r in zip(part, res):
            for v in r.get("vulns") or []: found.setdefault(v["id"], []).append(c)
    kev = {v["cveID"]: v for v in get(KEV)["vulnerabilities"]}; out = []
    for vid, cs in sorted(found.items()):
        d = get(OSV + "vulns/" + vid); ids = [vid, *d.get("aliases", [])]
        if d.get("withdrawn") or (d.get("database_specific") or {}).get("informational") or any((a.get("database_specific") or {}).get("informational") for a in d.get("affected", [])): continue
        fixed = sorted({e["fixed"] for a in d.get("affected", []) for r in a.get("ranges", []) for e in r.get("events", []) if "fixed" in e})
        cve = next((x for x in ids if x.startswith("CVE-")), vid); out.append({"id": vid, "cve": cve, "used": cve in kev, "parts": [f"{n} {v}" for _, n, v in cs], "what": (d.get("summary") or d.get("details") or "")[:160].replace("\n", " "), "fixed": fixed})
    return out
def report(l, now=None):
    now = now or dt.datetime.now(dt.timezone.utc); t = lambda h: (now + dt.timedelta(hours=h)).strftime("%d %b %Y %H:%M UTC"); u = [x for x in l if x["used"]]
    row = lambda x: f"| {x['cve']} | {', '.join(x['parts'])} | {x['what'].replace('|', '/')} | {', '.join(x['fixed'][-3:]) or 'no fix listed'} |"
    o = [f"Checked {now:%d %b %Y %H:%M} UTC.", ""]
    if u: o += ["## Act today", "A component has a hole that attackers already use somewhere. Check if it can be reached in the app. If it can, EU law sets these limits, counted from now:", "", f"1. Early warning: **{t(24)}**", f"2. Full notification: **{t(72)}**", "3. Final report: 14 days after the fix is out", "", "Steps and ready text: docs/SECURITY-REPORTING.md. Report at https://portal.cra-srp.enisa.europa.eu", "", "| CVE | Component | What | Fixed in |", "|---|---|---|---|", *map(row, u), ""]
    r = [x for x in l if not x["used"]]
    o += ["## Update when you can", "| ID | Component | What | Fixed in |", "|---|---|---|---|", *map(row, r)] if r else ["No other known holes in the components."]
    return "\n".join(o) + "\n"
if __name__ == "__main__":
    if sys.argv[1:2] == ["--collect"]: print(len(collect(sys.argv[2:])), "components"); sys.exit()
    l = check(json.loads(LIST.read_text())); (R / "report.md").write_text(report(l)); u = sum(x["used"] for x in l)
    print(f"{len(l)} known, {u} used by attackers"); pathlib.Path(R / "result.txt").write_text("urgent" if u else "known" if l else "clean"); sys.exit(2 if u else 0)

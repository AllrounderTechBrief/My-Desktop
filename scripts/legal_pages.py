"""Builds the installer licence text and the website legal pages from docs/*.md.
Run: python3 scripts/legal_pages.py   (needs: pip install markdown)"""
import pathlib, re, markdown
R = pathlib.Path(__file__).resolve().parent.parent
docs = {"eula": "EULA.md", "privacy": "PRIVACY.md", "ai-notice": "AI-NOTICE.md"}
src = {k: (R / "docs" / v).read_text(encoding="utf-8") for k, v in docs.items()}
# Installer licence page: all three documents, so "I Agree" covers them together.
(R / "src-tauri" / "EULA.txt").write_text("\n\n----------------------------------------\n\n".join(src[k] for k in docs), encoding="utf-8-sig", newline="\r\n")
NAV = '<nav class="nav" aria-label="Main"><div class="w"><a class="brand" href="./"><img src="img/icon.png" alt="" width="26" height="26">My Desktop Hub</a><div class="links"><a href="eula.html">Licence</a><a href="privacy.html">Privacy</a><a href="ai-notice.html">AI notice</a><a href="help.html">Help</a></div><a class="btn p sm" href="./#get">Download</a></div></nav>'
for k, text in src.items():
    title = re.search(r"^# (.+)$", text, re.M).group(1)
    body = markdown.markdown(text, extensions=["tables"])
    html = f'''<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title}</title><meta name="description" content="{title} for My Desktop Hub, a free Windows desktop app by The Streamic.">
<link rel="canonical" href="https://mydesktophub.thestreamic.in/{k}.html"><link rel="icon" href="img/icon.png"><link rel="stylesheet" href="s.css">
<style>.legal h1{{font-size:clamp(32px,4.5vw,48px);margin:56px 0 12px}}.legal h2{{font-size:24px;margin:36px 0 10px}}.legal h3{{font-size:19px;margin:24px 0 8px}}.legal p,.legal li{{color:var(--ink2)}}.legal ul,.legal ol{{padding-left:22px}}.legal blockquote{{margin:16px 0;padding:12px 16px;border-radius:14px;background:#fff7e6;border:1px solid #f5d79a}}.legal table{{border-collapse:collapse;width:100%;font-size:15px;margin:12px 0;display:block;overflow-x:auto}}.legal th,.legal td{{border:1px solid var(--line);padding:8px 10px;text-align:left;vertical-align:top}}.legal th{{background:var(--soft)}}</style>
</head><body>{NAV}<main class="w narrow legal">{body}<p style="margin:48px 0 80px"><a href="./">Back to My Desktop Hub</a></p></main></body></html>
'''
    (R / "site" / f"{k}.html").write_text(html, encoding="utf-8")
print("ok", ", ".join(docs))

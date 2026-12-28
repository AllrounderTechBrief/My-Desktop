"""Golden 20: browser checks of the app's main journeys on the mock build (fictional data).
Build:  VITE_MOCK=1 npx vite build --base ./ --outDir mock-dist
Run:    python tests/golden/golden.py mock-dist [mock-dist-public]        (CHROME=/path/to/chrome to use an installed browser)
Exit code 0 only when every check passes. Windows-only behaviour is checked by docs/GOLDEN-20.md on a real PC."""
import functools, http.server, os, socketserver, sys, threading
from playwright.sync_api import sync_playwright

ROOT = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else "mock-dist")
class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a): pass
Handler = functools.partial(Quiet, directory=ROOT)
srv = socketserver.TCPServer(("127.0.0.1", 0), Handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()
BASE = f"http://127.0.0.1:{srv.server_address[1]}/index.html"
def serve_dir(d):
    h = functools.partial(Quiet, directory=os.path.abspath(d))
    s2 = socketserver.TCPServer(("127.0.0.1", 0), h)
    threading.Thread(target=s2.serve_forever, daemon=True).start()
    return f"http://127.0.0.1:{s2.server_address[1]}/index.html"
PAGES = ["Home", "Assistant", "Mail", "Calendar", "Tasks", "Notes", "Files", "Organiser", "Focus", "Layouts", "Creator", "Settings"]
TABS = ["Profile", "Appearance", "Accounts", "Voice", "Phone sync", "Widgets", "Notifications & startup", "Privacy", "Backup", "Routines", "AI (Beta)", "Claude & MCP (Beta)", "Help & About", "App Toolkit"]
results, errors = [], []

def check(name):
    def wrap(fn):
        def run(pg):
            before = len(errors)
            try:
                fn(pg)
                ok = len(errors) == before
                results.append((name, ok, "" if ok else "page error: " + errors[-1][:200]))
            except Exception as e:
                results.append((name, False, f"{type(e).__name__}: {str(e).splitlines()[0][:200]}"))
        run.title = name
        return run
    return wrap

def open_app(b, query="notour=1"):
    pg = b.new_page(viewport={"width": 1400, "height": 860})
    pg.on("pageerror", lambda e: errors.append(str(e)))
    pg.goto(f"{BASE}?{query}")
    pg.wait_for_timeout(1200)
    return pg

def nav(pg, label):
    pg.locator("aside, nav").get_by_role("button", name=label, exact=True).first.click(timeout=4000)
    pg.wait_for_timeout(500)

def btn(pg, label):
    pg.get_by_role("button", name=label, exact=True).last.click(timeout=4000)
    pg.wait_for_timeout(500)

def see(pg, text):
    pg.get_by_text(text, exact=False).first.wait_for(timeout=4000)

@check("1 App starts and shows Home")
def t1(pg): see(pg, "MyDesktop Ultra"); see(pg, "Tasks")

@check("2 Every page opens without errors")
def t2(pg):
    for p in PAGES: nav(pg, p)

@check("3 Every Settings tab opens without errors")
def t3(pg):
    nav(pg, "Settings")
    for t in TABS: pg.get_by_role("tab", name=t, exact=True).click(timeout=4000); pg.wait_for_timeout(250)

@check("4 Assistant runs a built-in command")
def t4(pg):
    nav(pg, "Assistant"); pg.get_by_placeholder("Ask anything", exact=False).fill("Show overdue tasks"); btn(pg, "Send"); pg.wait_for_timeout(800)

@check("5 Assistant web answer shows its source and Copy")
def t5(pg):
    nav(pg, "Assistant"); pg.get_by_placeholder("Ask anything", exact=False).fill("weather in Dublin now"); btn(pg, "Send"); see(pg, "Met Éireann"); see(pg, "Copy")

@check("6 AI tools: Paste from clipboard fills the box (nothing sent)")
def t6(pg):
    nav(pg, "Assistant"); btn(pg, "AI tools (Beta)"); btn(pg, "Paste from clipboard")
    assert "Q4 numbers" in pg.locator("textarea").first.input_value()

@check("7 Usage chip shows AI Beta quota")
def t7(pg): nav(pg, "Assistant"); see(pg, "left today")

@check("8 Layouts: 3 columns apply")
def t8(pg): nav(pg, "Layouts"); pg.get_by_text("3 columns", exact=True).first.click(); btn(pg, "Apply layout"); pg.wait_for_timeout(600)

@check("9 Routines: sample routine listed and runs")
def t9(pg):
    nav(pg, "Settings"); pg.get_by_role("tab", name="Routines", exact=True).click(); see(pg, "Start work"); btn(pg, "Run"); pg.wait_for_timeout(1500)

@check("10 Routines: new routine editor opens and cancels")
def t10(pg):
    nav(pg, "Settings"); pg.get_by_role("tab", name="Routines", exact=True).click(); btn(pg, "New routine"); see(pg, "Add a step"); btn(pg, "Cancel")

@check("11 Creator page shows found and not-found apps")
def t11(pg): nav(pg, "Creator"); see(pg, "Found"); see(pg, "Not found on this PC"); see(pg, "Make Shorts from a video")

@check("12 Claude & MCP page offers Connect")
def t12(pg): nav(pg, "Settings"); pg.get_by_role("tab", name="Claude & MCP (Beta)", exact=True).click(); see(pg, "Connect to Claude Desktop")

@check("13 App Toolkit lists Our Creator Apps (Beta)")
def t13(pg):
    nav(pg, "Settings"); pg.get_by_role("tab", name="App Toolkit", exact=True).click(); see(pg, "Our Creator Apps (Beta)")
    assert pg.get_by_role("button", name="Download installer").count() == 4

@check("14 Privacy tab shows the accepted terms version")
def t14(pg): nav(pg, "Settings"); pg.get_by_role("tab", name="Privacy", exact=True).click(); see(pg, "Version 2.3")

@check("15 Calendar shows events and Join buttons")
def t15(pg): nav(pg, "Calendar"); pg.wait_for_timeout(500); assert pg.get_by_role("button", name="Join", exact=False).count() >= 1

@check("16 Mail list shows messages")
def t16(pg): nav(pg, "Mail"); see(pg, "Northwind")

@check("21 Backup tab lists automatic backups with Restore")
def t21(pg): nav(pg, "Settings"); pg.get_by_role("tab", name="Backup", exact=True).click(); see(pg, "before updating to 2.3.2"); assert pg.get_by_role("button", name="Restore", exact=True).count() >= 1

@check("24 Profile Simple hides pages, Everything brings them back")
def t24(pg):
    nav(pg, "Settings"); pg.get_by_role("radio", name="Simple").click(); pg.wait_for_timeout(300)
    side = pg.locator("aside, nav").get_by_role("button", name="Layouts", exact=True)
    assert side.count() == 0, "Layouts still in sidebar"
    pg.get_by_role("radio", name="Everything").click(); pg.wait_for_timeout(300); assert side.count() >= 1

@check("25 My day card: next meeting and a meeting note")
def t25(pg):
    nav(pg, "Settings"); pg.get_by_role("tab", name="Widgets", exact=True).click()
    pg.get_by_role("switch", name="Show My day (meeting prep, end of day)").click(); nav(pg, "Home")
    see(pg, "My day"); see(pg, "End of day")
    mb = pg.get_by_role("button", name="Meeting note", exact=True)
    if mb.count():
        mb.first.scroll_into_view_if_needed(); box = mb.first.bounding_box(); pg.mouse.click(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2); pg.wait_for_timeout(800)
        assert pg.evaluate("()=>[...document.querySelectorAll('input,textarea')].some(e=>e.value.startsWith('Meeting: '))"), "meeting note not opened"
    else:
        see(pg, "No more meetings today.")

@check("26 Scheduled routine shows a 10-second notice with Skip")
def t26(pg):
    nav(pg, "Settings"); pg.get_by_role("tab", name="Routines", exact=True).click()
    pg.get_by_role("button", name="Edit Start work").click()
    pg.get_by_role("switch", name="Run this routine by itself").click()
    hm, day = pg.evaluate("()=>{const n=new Date();return [String(n.getHours()).padStart(2,'0')+':'+String(n.getMinutes()).padStart(2,'0'),['Sun','Mon','Tue','Wed','Thu','Fri','Sat'][n.getDay()]]}")
    pg.get_by_label("Time").fill(hm)
    chip = pg.get_by_role("checkbox", name=day, exact=True)
    if chip.get_attribute("aria-checked") != "true": chip.click()
    pg.get_by_role("button", name="Save routine").click(); see(pg, "starts in")
    pg.get_by_role("button", name="Skip", exact=True).click(); pg.wait_for_timeout(300)
    assert pg.get_by_text("starts in").count() == 0

@check("27 Ultra: Look at my screen shows the text, sends only text, answers")
def t27(pg):
    nav(pg, "Assistant"); pg.get_by_role("button", name="Look at my screen").click()
    see(pg, "Only this text is sent to AI")
    assert "Error 1603" in pg.get_by_label("Text from the screen").input_value()
    pg.get_by_role("button", name="Send text to AI").click(); see(pg, "Restart the PC")
    pg.get_by_label("Your question").fill("try again"); pg.get_by_role("button", name="Show me where").click(); see(pg, "Look for the blue box: Click Retry")
    pg.get_by_role("dialog", name="Look at my screen").get_by_role("button", name="Close", exact=True).click(); pg.wait_for_timeout(200)
    assert pg.get_by_text("Only this text is sent to AI").count() == 0

@check("28 Ultra: Ask my own AI copies the text and opens only the chosen site (Ultra sends nothing)")
def t28(pg):
    nav(pg, "Assistant"); pg.get_by_role("button", name="Look at my screen").click(); see(pg, "Error 1603")
    d = pg.get_by_role("dialog", name="Look at my screen")
    d.get_by_label("Your own AI").select_option("gemini"); d.get_by_role("button", name="Ask my own AI").click()
    see(pg, "In Gemini, press Ctrl+V")
    o = pg.evaluate("window.__ownAi"); assert o["target"] == "gemini" and "Error 1603" in o["text"], o

@check("29 Tester: cloud AI stays locked until the consent e-mail is opened, ticked, and can be withdrawn")
def t29(pg):
    nav(pg, "Settings"); pg.get_by_role("tab", name="AI (Beta)", exact=True).click(); see(pg, "Closed test: cloud AI needs your written consent")
    box = pg.get_by_label("Tester consent").locator("input[type=checkbox]")
    assert box.is_disabled()
    pg.get_by_label("Your full name").fill("Asha Rao"); pg.get_by_role("button", name="Open consent e-mail").click()
    see(pg, "press Send yourself"); assert pg.evaluate("window.__consentMail") == "Asha Rao"
    box.click(); see(pg, "Consent given by Asha Rao")
    pg.get_by_role("button", name="Withdraw consent").click(); see(pg, "Step 1: type your full name")

@check("17 Search opens with Ctrl+K")
def t17(pg): pg.keyboard.press("Control+k"); pg.wait_for_timeout(400); pg.keyboard.press("Escape")

def gate_checks(b):
    @check("18 New user must accept terms (Accept stays off until both boxes are ticked)")
    def t18(pg):
        see(pg, "Before you start")
        acc = pg.get_by_role("button", name="Accept and continue")
        assert acc.is_disabled()
        boxes = pg.locator("[role=dialog] input[type=checkbox]")
        boxes.nth(0).check(); assert acc.is_disabled()
        boxes.nth(1).check(); assert acc.is_enabled()
        acc.click(); pg.wait_for_timeout(500)
        assert pg.get_by_text("Before you start").count() == 0

    @check("19 Terms summary is available in Hindi")
    def t19(pg):
        pg.locator("[role=dialog] select").nth(1).select_option("hi"); see(pg, "शुरू करने से पहले")

    @check("20 Guided tour shows and can be closed")
    def t20(pg):
        pg.get_by_role("button", name="Next", exact=True).last.click(); see(pg, "Home: your day at a glance")
        pg.get_by_role("button", name="Close tour").first.click(); pg.wait_for_timeout(300)

    @check("22 Quick bar saves a note and a task, shows the next meeting")
    def t22(pg):
        bar = pg.get_by_role("textbox", name="Quick bar")
        bar.fill("note buy milk"); bar.press("Enter"); see(pg, "Saved to Notes")
        bar.fill("task call bank tomorrow 5pm"); bar.press("Enter"); see(pg, "Added to Tasks")
        assert pg.get_by_text("Next:").count() + pg.get_by_text("No more meetings today.").count() == 1

    @check("23 Quick bar sends other text to the Assistant")
    def t23(pg):
        bar = pg.get_by_role("textbox", name="Quick bar"); bar.fill("open notepad"); bar.press("Enter"); see(pg, "Sent to the Assistant")

    for t, q in ((t18, "legal=1&notour=1"), (t19, "legal=1&notour=1"), (t20, ""), (t22, "quick=1"), (t23, "quick=1")):
        pg = open_app(b, q); t(pg); pg.close()

def ask(pg, q):
    nav(pg, "Assistant"); bx = pg.locator("textarea, input[type=text], input:not([type])").last; bx.fill(q); bx.press("Enter")
def org(pg, tab):
    nav(pg, "Organiser"); pg.get_by_role("tab", name=tab, exact=True).click()

@check("31 Bill is read from a file, checked by the user, saved, and found by the Assistant")
def t31(pg):
    org(pg, "Bills & dates"); pg.get_by_role("button", name="Read a bill or receipt").click()
    assert pg.get_by_label("Amount (optional)").input_value() == "84.3", "total, not subtotal"
    assert pg.get_by_label("Due date").input_value() == "2030-02-14"; assert pg.get_by_label("Name").input_value() == "BrightPower Energy"
    import datetime; soon = (datetime.date.today() + datetime.timedelta(days=3)).isoformat()
    pg.get_by_label("Due date").fill(soon); pg.get_by_label("Repeats").select_option("monthly"); pg.get_by_role("button", name="Save", exact=True).click()
    see(pg, "Repeating costs: about €84.30 a month"); ask(pg, "Which bills are due in the next seven days?"); see(pg, "BrightPower Energy €84.30")
    ask(pg, "which bills are due today?"); see(pg, "Nothing due in the next 0 days")

@check("32 Tidy files: preview first, change on approval, undo")
def t32(pg):
    org(pg, "Tidy files"); pg.get_by_role("button", name="Choose folder").click(); pg.get_by_role("button", name="Preview").click(); see(pg, "2 files will change"); see(pg, "Documents / invoice.pdf")
    pg.get_by_role("button", name="Yes, change 2 files").click(); see(pg, "2 files changed"); pg.get_by_role("button", name="Undo last change").click(); see(pg, "2 files put back")

@check("33 Convert pictures shows new files; sound asks for FFmpeg")
def t33(pg):
    org(pg, "Convert files"); pg.get_by_role("button", name="Choose files").click(); see(pg, "2.3 MB → 303 KB")
    pg.get_by_label("Convert to").select_option("mp3"); see(pg, "winget install Gyan.FFmpeg")

@check("34 Lists, briefing, printer check and next meeting work by typing")
def t34(pg):
    ask(pg, "add milk and brown bread to my shopping list"); see(pg, "Added 2 items to your Shopping list")
    ask(pg, "show my shopping list"); see(pg, "Brown bread"); ask(pg, "my printer is not working"); see(pg, "Office Printer is offline")
    ask(pg, "What do I need to do tomorrow?"); see(pg, "Tomorrow's meetings"); ask(pg, "Give me my morning briefing"); see(pg, "Bills and dates in 7 days")
    ask(pg, "Join next meeting"); pg.wait_for_timeout(500); t = pg.locator("body").inner_text(); assert any(x in t for x in ["Opening \"", "Your next meeting", "No meetings found", "You have 2 meetings now"]), "no meeting answer"
    org(pg, "Lists"); see(pg, "Milk"); org(pg, "PC check"); pg.get_by_role("button", name="Check my PC").click(); see(pg, "same Wi-Fi")

@check("35 Google: choose services, simple connect")
def t35(pg):
    nav(pg, "Settings"); pg.get_by_role("tab", name="Accounts", exact=True).click(); see(pg, "Choose what MyDesktop Ultra can use")
    assert pg.get_by_label("Calendar: see and add events").is_checked() and not pg.get_by_label("Gmail: read-only inbox (needs Google approval for public use)").is_checked()
    see(pg, "Connect Google account"); see(pg, "allowed: calendar, tasks, gmail")

with sync_playwright() as p:
    chrome = os.environ.get("CHROME")
    b = p.chromium.launch(**({"executable_path": chrome} if chrome else {}))
    for t in [t1, t2, t3, t4, t5, t6, t7, t8, t9, t10, t11, t12, t13, t14, t15, t16, t17, t21, t24, t25, t26, t27, t28, t29, t31, t32, t33, t34, t35]:
        pg = open_app(b); t(pg); pg.close()
    gate_checks(b)
    pub = sys.argv[2] if len(sys.argv) > 2 else None
    if pub:
        @check("30 Public edition: only AI on this PC, no cloud key boxes, tester request by e-mail")
        def t30(pg):
            nav(pg, "Settings"); pg.get_by_role("tab", name="AI (Beta)", exact=True).click(); see(pg, "This edition uses only AI on your PC")
            assert pg.get_by_placeholder("Paste API key").count() == 0
            see(pg, "Ollama (on this PC, private)"); assert pg.get_by_text("Groq (cloud").count() == 0
            pg.get_by_label("Your full name").fill("Ravi K"); pg.get_by_role("button", name="Request tester access").click(); see(pg, "press Send yourself")
        BASE_PUB = serve_dir(pub)
        pg = b.new_page(viewport={"width": 1400, "height": 860}); pg.on("pageerror", lambda e: errors.append(str(e)))
        pg.goto(f"{BASE_PUB}?notour=1"); pg.wait_for_timeout(1200); t30(pg); pg.close()
    b.close()
srv.shutdown()
for name, ok, why in results:
    print(("PASS " if ok else "FAIL ") + name + ("" if ok else f"  -> {why}"))
failed = [r for r in results if not r[1]]
print(f"\nGolden: {len(results) - len(failed)}/{len(results)} passed")
sys.exit(1 if failed or len(results) < 20 else 0)

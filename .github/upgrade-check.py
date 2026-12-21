"""CI helper: `seed` adds a task to the old version's data, `verify` checks the new version kept it."""
import json, os, sqlite3, sys
c = sqlite3.connect(os.path.join(os.environ["WORKDESK_DATA_DIR"], "workdesk.sqlite"))
if sys.argv[1] == "seed":
    c.execute("insert into items(id,kind,data,updated_at,dirty) values(?,?,?,?,1)", ("00000000-0000-4000-8000-000000000001", "task", json.dumps({"title": "Keep me", "priority": "M", "done": False}), "2026-12-01T00:00:00.000Z"))
    c.commit()
else:
    assert c.execute("select count(*) from items where data like '%Keep me%'").fetchone()[0] == 1, "task lost"
    c.execute("select count(*) from calendars")
    print("DESK upgrade kept the data and added calendars")

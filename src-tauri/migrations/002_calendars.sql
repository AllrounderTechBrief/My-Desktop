CREATE TABLE accounts_v2(id TEXT PRIMARY KEY, provider TEXT NOT NULL DEFAULT 'google', email TEXT NOT NULL, label TEXT NOT NULL, color TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'ok', error TEXT, last_sync TEXT, unread INTEGER NOT NULL DEFAULT 0, cal_status TEXT NOT NULL DEFAULT 'ok', cal_error TEXT, cal_last_sync TEXT, UNIQUE(provider, email));
INSERT INTO accounts_v2(id,provider,email,label,color,status,error,last_sync,unread) SELECT id,'google',email,label,color,status,error,last_sync,unread FROM accounts;
DROP TABLE accounts;
ALTER TABLE accounts_v2 RENAME TO accounts;
CREATE TABLE calendars(account_id TEXT NOT NULL, id TEXT NOT NULL, name TEXT NOT NULL, pcolor TEXT, color TEXT, editable INTEGER NOT NULL DEFAULT 0, visible INTEGER NOT NULL DEFAULT 1, is_primary INTEGER NOT NULL DEFAULT 0, sync TEXT, last_full TEXT, last_sync TEXT, error TEXT, PRIMARY KEY(account_id, id));
DROP TABLE events;
CREATE TABLE events(account_id TEXT NOT NULL, calendar_id TEXT NOT NULL, id TEXT NOT NULL, data TEXT NOT NULL, s TEXT NOT NULL, e TEXT NOT NULL, hidden INTEGER NOT NULL DEFAULT 0, ical_uid TEXT, mine INTEGER NOT NULL DEFAULT 1, PRIMARY KEY(account_id, calendar_id, id));
CREATE INDEX events_s ON events(s);

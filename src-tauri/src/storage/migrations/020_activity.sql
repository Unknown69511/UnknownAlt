CREATE TABLE app_activity (
    id INTEGER PRIMARY KEY,
    at INTEGER NOT NULL,
    kind TEXT NOT NULL,
    account_id INTEGER,
    place_id INTEGER
);
CREATE INDEX app_activity_by_time ON app_activity(at DESC, id DESC);

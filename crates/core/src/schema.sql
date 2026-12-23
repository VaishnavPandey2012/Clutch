CREATE TABLE settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    value TEXT NOT NULL
) STRICT;

CREATE TABLE sessions (
    id INTEGER PRIMARY KEY,
    game TEXT NOT NULL,
    started_at INTEGER NOT NULL,
    duration_secs INTEGER NOT NULL DEFAULT 0 CHECK (duration_secs >= 0),
    focus_secs INTEGER NOT NULL DEFAULT 0 CHECK (focus_secs BETWEEN 0 AND duration_secs),
    manual INTEGER NOT NULL CHECK (manual IN (0, 1)),
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    recovered INTEGER NOT NULL DEFAULT 0 CHECK (recovered IN (0, 1))
) STRICT;

CREATE UNIQUE INDEX one_active_session ON sessions(active) WHERE active = 1;
PRAGMA user_version = 1;

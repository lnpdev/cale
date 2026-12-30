-- Other machines, each one runs an agent that connects to this server.
CREATE TABLE agents (
    -- Never reused, the address of a removed machine must not lead to another one.
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    name         TEXT    NOT NULL UNIQUE COLLATE NOCASE,
    -- Only a hash, like for sessions.
    token_hash   BLOB    NOT NULL UNIQUE,
    created_at   INTEGER NOT NULL DEFAULT (unixepoch()),
    -- Missing until its first connection.
    last_seen_at INTEGER
) STRICT;

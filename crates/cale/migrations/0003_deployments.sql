CREATE TABLE deployments (
    id          INTEGER PRIMARY KEY,
    stack       TEXT    NOT NULL,
    action      TEXT    NOT NULL,
    -- Copied, so the history stays readable if the account is deleted.
    username    TEXT    NOT NULL,
    status      TEXT    NOT NULL,
    log         TEXT    NOT NULL DEFAULT '',
    started_at  INTEGER NOT NULL DEFAULT (unixepoch()),
    finished_at INTEGER
) STRICT;

CREATE INDEX deployments_stack ON deployments (stack);

-- Files as they were when the deployment started.
CREATE TABLE deployment_files (
    deployment_id INTEGER NOT NULL REFERENCES deployments (id) ON DELETE CASCADE,
    kind          TEXT    NOT NULL CHECK (kind IN ('compose', 'env')),
    path          TEXT    NOT NULL,
    -- Encrypted for .env files.
    content       BLOB    NOT NULL
) STRICT;

CREATE INDEX deployment_files_deployment_id ON deployment_files (deployment_id);

-- Images the containers really used. A tag like "latest" does not always mean the same one.
CREATE TABLE deployment_images (
    deployment_id INTEGER NOT NULL REFERENCES deployments (id) ON DELETE CASCADE,
    service       TEXT    NOT NULL,
    image         TEXT    NOT NULL,
    image_id      TEXT    NOT NULL,
    -- Missing for images built on the host.
    digest        TEXT
) STRICT;

CREATE INDEX deployment_images_deployment_id ON deployment_images (deployment_id);

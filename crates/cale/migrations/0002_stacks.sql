-- Where the files of each stack are, so a stack without containers can still be deployed.
-- Lists of files are comma separated, like in the labels set by Compose.
CREATE TABLE stacks (
    name         TEXT PRIMARY KEY NOT NULL,
    working_dir  TEXT NOT NULL,
    config_files TEXT NOT NULL,
    env_files    TEXT NOT NULL
) STRICT;

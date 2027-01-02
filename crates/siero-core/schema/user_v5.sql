-- SIERO user database, migration 5.
-- Missing rows mean ownership is unknown.
CREATE TABLE account_class_equipment (
    id TEXT PRIMARY KEY NOT NULL CHECK (id <> ''),
    owned INTEGER NOT NULL CHECK (owned IN (0,1))
) STRICT;

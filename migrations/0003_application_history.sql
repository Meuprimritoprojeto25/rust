CREATE TABLE IF NOT EXISTS application_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    application_id INTEGER NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    stage TEXT NOT NULL
        CHECK (stage IN ('Triagem', 'Entrevista', 'Proposta', 'Contratado', 'Recusado')),
    event_type TEXT NOT NULL
        CHECK (event_type IN ('Criado', 'Etapa alterada')),
    details TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_application_events_application_id
    ON application_events(application_id, id DESC);
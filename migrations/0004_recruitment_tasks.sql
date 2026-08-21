CREATE TABLE IF NOT EXISTS recruitment_tasks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    application_id INTEGER NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    due_date TEXT NOT NULL
        CHECK (due_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    owner TEXT NOT NULL,
    priority TEXT NOT NULL DEFAULT 'Média'
        CHECK (priority IN ('Baixa', 'Média', 'Alta')),
    status TEXT NOT NULL DEFAULT 'Pendente'
        CHECK (status IN ('Pendente', 'Em andamento', 'Concluída', 'Cancelada')),
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_recruitment_tasks_status_due_date
    ON recruitment_tasks(status, due_date);

CREATE INDEX IF NOT EXISTS idx_recruitment_tasks_application_id
    ON recruitment_tasks(application_id);

CREATE TRIGGER IF NOT EXISTS recruitment_tasks_set_updated_at
AFTER UPDATE OF application_id, title, due_date, owner, priority, status, notes ON recruitment_tasks FOR EACH ROW
BEGIN
    UPDATE recruitment_tasks SET updated_at = CURRENT_TIMESTAMP WHERE id = OLD.id;
END;
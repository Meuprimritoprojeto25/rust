PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS employers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company_name TEXT NOT NULL,
    contact_name TEXT NOT NULL,
    email TEXT NOT NULL UNIQUE,
    phone TEXT NOT NULL,
    city TEXT NOT NULL,
    industry TEXT NOT NULL,
    cnpj TEXT UNIQUE,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS candidates (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    full_name TEXT NOT NULL,
    email TEXT NOT NULL UNIQUE,
    phone TEXT NOT NULL,
    city TEXT NOT NULL,
    specialty TEXT NOT NULL,
    experience_years INTEGER NOT NULL DEFAULT 0 CHECK (experience_years >= 0),
    status TEXT NOT NULL DEFAULT 'Disponível'
        CHECK (status IN ('Disponível', 'Em processo', 'Contratado', 'Inativo')),
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS jobs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    employer_id INTEGER NOT NULL REFERENCES employers(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    location TEXT NOT NULL,
    contract_type TEXT NOT NULL,
    salary_range TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'Aberta'
        CHECK (status IN ('Aberta', 'Pausada', 'Preenchida', 'Cancelada')),
    description TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS applications (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    candidate_id INTEGER NOT NULL REFERENCES candidates(id) ON DELETE CASCADE,
    job_id INTEGER NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
    stage TEXT NOT NULL DEFAULT 'Triagem'
        CHECK (stage IN ('Triagem', 'Entrevista', 'Proposta', 'Contratado', 'Recusado')),
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(candidate_id, job_id)
);

CREATE TABLE IF NOT EXISTS interviews (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    application_id INTEGER NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    scheduled_at TEXT NOT NULL,
    interview_type TEXT NOT NULL,
    interviewer TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'Agendada'
        CHECK (status IN ('Agendada', 'Realizada', 'Cancelada')),
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TRIGGER IF NOT EXISTS employers_set_updated_at
AFTER UPDATE OF company_name, contact_name, email, phone, city, industry, cnpj, notes ON employers FOR EACH ROW
BEGIN
    UPDATE employers SET updated_at = CURRENT_TIMESTAMP WHERE id = OLD.id;
END;

CREATE TRIGGER IF NOT EXISTS candidates_set_updated_at
AFTER UPDATE OF full_name, email, phone, city, specialty, experience_years, status, notes ON candidates FOR EACH ROW
BEGIN
    UPDATE candidates SET updated_at = CURRENT_TIMESTAMP WHERE id = OLD.id;
END;

CREATE TRIGGER IF NOT EXISTS jobs_set_updated_at
AFTER UPDATE OF employer_id, title, location, contract_type, salary_range, status, description ON jobs FOR EACH ROW
BEGIN
    UPDATE jobs SET updated_at = CURRENT_TIMESTAMP WHERE id = OLD.id;
END;

CREATE TRIGGER IF NOT EXISTS applications_set_updated_at
AFTER UPDATE OF candidate_id, job_id, stage, notes ON applications FOR EACH ROW
BEGIN
    UPDATE applications SET updated_at = CURRENT_TIMESTAMP WHERE id = OLD.id;
END;

CREATE TRIGGER IF NOT EXISTS interviews_set_updated_at
AFTER UPDATE OF application_id, scheduled_at, interview_type, interviewer, status, notes ON interviews FOR EACH ROW
BEGIN
    UPDATE interviews SET updated_at = CURRENT_TIMESTAMP WHERE id = OLD.id;
END;

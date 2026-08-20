CREATE INDEX IF NOT EXISTS idx_candidates_status ON candidates(status);
CREATE INDEX IF NOT EXISTS idx_jobs_employer_status ON jobs(employer_id, status);
CREATE INDEX IF NOT EXISTS idx_applications_candidate ON applications(candidate_id);
CREATE INDEX IF NOT EXISTS idx_applications_job_stage ON applications(job_id, stage);
CREATE INDEX IF NOT EXISTS idx_interviews_application_date ON interviews(application_id, scheduled_at);

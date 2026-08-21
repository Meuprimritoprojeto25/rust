use std::{env, str::FromStr};

use axum::{
    extract::{Form, Path, State},
    http::StatusCode,
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    FromRow, SqliteConnection, SqlitePool,
};

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

#[derive(Clone)]
struct AppState {
    pool: SqlitePool,
}

#[derive(FromRow)]
struct Candidate {
    id: i64,
    full_name: String,
    email: String,
    phone: String,
    city: String,
    specialty: String,
    experience_years: i64,
    status: String,
    notes: String,
    created_at: String,
}

#[derive(FromRow)]
struct Employer {
    id: i64,
    company_name: String,
    contact_name: String,
    email: String,
    phone: String,
    city: String,
    industry: String,
    cnpj: Option<String>,
    notes: String,
    created_at: String,
}

#[derive(FromRow)]
struct Job {
    id: i64,
    employer_id: i64,
    employer_name: String,
    title: String,
    location: String,
    contract_type: String,
    salary_range: String,
    status: String,
    description: String,
    created_at: String,
}

#[derive(FromRow)]
struct Application {
    id: i64,
    candidate_id: i64,
    job_id: i64,
    candidate_name: String,
    job_title: String,
    employer_name: String,
    stage: String,
    notes: String,
    created_at: String,
}

#[derive(FromRow)]
struct Interview {
    id: i64,
    application_id: i64,
    candidate_name: String,
    job_title: String,
    scheduled_at: String,
    interview_type: String,
    interviewer: String,
    status: String,
    notes: String,
}

#[derive(FromRow)]
struct ApplicationEvent {
    stage: String,
    event_type: String,
    details: String,
    created_at: String,
}

#[derive(FromRow)]
struct RecruitmentTask {
    id: i64,
    application_id: i64,
    candidate_name: String,
    job_title: String,
    title: String,
    due_date: String,
    owner: String,
    priority: String,
    status: String,
    notes: String,
}

#[derive(FromRow)]
struct StageMetric {
    label: String,
    total: i64,
}

#[derive(Deserialize)]
struct CandidateForm {
    full_name: String,
    email: String,
    phone: String,
    city: String,
    specialty: String,
    experience_years: i64,
    status: String,
    notes: String,
}

#[derive(Deserialize)]
struct EmployerForm {
    company_name: String,
    contact_name: String,
    email: String,
    phone: String,
    city: String,
    industry: String,
    cnpj: String,
    notes: String,
}

#[derive(Deserialize)]
struct JobForm {
    employer_id: i64,
    title: String,
    location: String,
    contract_type: String,
    salary_range: String,
    status: String,
    description: String,
}

#[derive(Deserialize)]
struct ApplicationForm {
    candidate_id: i64,
    job_id: i64,
    stage: String,
    notes: String,
}

#[derive(Deserialize)]
struct InterviewForm {
    application_id: i64,
    scheduled_at: String,
    interview_type: String,
    interviewer: String,
    status: String,
    notes: String,
}

#[derive(Deserialize)]
struct RecruitmentTaskForm {
    application_id: i64,
    title: String,
    due_date: String,
    owner: String,
    priority: String,
    status: String,
    notes: String,
}

#[derive(Debug)]
enum AppError {
    Database(sqlx::Error),
    Validation(String),
    NotFound,
}

impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        if matches!(&error, sqlx::Error::RowNotFound) {
            Self::NotFound
        } else {
            Self::Database(error)
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let message = match self {
            Self::Database(error) => {
                let is_constraint_error = error.as_database_error().is_some();
                eprintln!("database error: {error}");
                if is_constraint_error {
                    return (
                        StatusCode::CONFLICT,
                        Html(layout(
                            "Conflito de dados",
                            "<section class=\"empty\"><h1>Não foi possível salvar</h1><p>Já existe um cadastro com estes dados ou a operação viola uma regra de relacionamento. Revise as informações e tente novamente.</p><a class=\"button\" href=\"/\">Voltar ao painel</a></section>",
                        )),
                    )
                        .into_response();
                }
                "Não foi possível concluir a operação. Verifique os dados informados e tente novamente."
            }
            Self::Validation(message) => return (
                StatusCode::BAD_REQUEST,
                Html(layout(
                    "Dados inválidos",
                    &format!("<section class=\"empty\"><h1>Revise o cadastro</h1><p>{}</p><a class=\"button\" href=\"/\">Voltar ao painel</a></section>", esc(&message)),
                )),
            ).into_response(),
            Self::NotFound => return (
                StatusCode::NOT_FOUND,
                Html(layout(
                    "Registro não encontrado",
                    "<section class=\"empty\"><h1>Registro não encontrado</h1><p>O item solicitado não existe mais ou foi removido.</p><a class=\"button\" href=\"/\">Voltar ao painel</a></section>",
                )),
            )
                .into_response(),
        };
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Html(layout(
                "Erro interno",
                &format!("<section class=\"empty\"><h1>Não foi possível concluir a operação</h1><p>{message}</p><a class=\"button\" href=\"/\">Voltar ao painel</a></section>"),
            )),
        )
            .into_response()
    }
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    let database_url =
        env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite:agencia_empregos.db".to_string());
    let options = SqliteConnectOptions::from_str(&database_url)
        .expect("DATABASE_URL deve usar o formato sqlite:caminho/arquivo.db")
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await
        .expect("não foi possível abrir o banco de dados");

    MIGRATOR
        .run(&pool)
        .await
        .expect("não foi possível aplicar as migrações");
    seed_demo_data(&pool)
        .await
        .expect("não foi possível criar os dados demonstrativos");

    let app = Router::new()
        .route("/", get(dashboard))
        .route("/health", get(health))
        .route("/candidates", get(candidates).post(create_candidate))
        .route("/candidates/new", get(new_candidate))
        .route("/candidates/:id/edit", get(edit_candidate))
        .route("/candidates/:id", post(update_candidate))
        .route("/candidates/:id/delete", post(delete_candidate))
        .route("/employers", get(employers).post(create_employer))
        .route("/employers/new", get(new_employer))
        .route("/employers/:id/edit", get(edit_employer))
        .route("/employers/:id", post(update_employer))
        .route("/employers/:id/delete", post(delete_employer))
        .route("/jobs", get(jobs).post(create_job))
        .route("/jobs/new", get(new_job))
        .route("/jobs/:id/edit", get(edit_job))
        .route("/jobs/:id", post(update_job))
        .route("/jobs/:id/delete", post(delete_job))
        .route("/applications", get(applications).post(create_application))
        .route("/applications/new", get(new_application))
        .route("/applications/:id/edit", get(edit_application))
        .route("/applications/:id", post(update_application))
        .route("/applications/:id/delete", post(delete_application))
        .route("/interviews", get(interviews).post(create_interview))
        .route("/interviews/new", get(new_interview))
        .route("/interviews/:id/edit", get(edit_interview))
        .route("/interviews/:id", post(update_interview))
        .route("/interviews/:id/delete", post(delete_interview))
        .route("/tasks", get(tasks).post(create_task))
        .route("/tasks/new", get(new_task))
        .route("/tasks/:id/edit", get(edit_task))
        .route("/tasks/:id", post(update_task))
        .route("/tasks/:id/delete", post(delete_task))
        .route("/reports", get(reports))
        .with_state(AppState { pool });

    let host = env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
    let port = env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let listener = tokio::net::TcpListener::bind(format!("{host}:{port}"))
        .await
        .expect("não foi possível iniciar o servidor HTTP");
    println!("Agência de Empregos disponível em http://{host}:{port}");
    axum::serve(listener, app).await.expect("servidor interrompido");
}

async fn health(State(state): State<AppState>) -> Result<StatusCode, AppError> {
    let _: i64 = sqlx::query_scalar("SELECT 1").fetch_one(&state.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn dashboard(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let candidates: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM candidates")
        .fetch_one(&state.pool)
        .await?;
    let open_jobs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM jobs WHERE status = 'Aberta'")
        .fetch_one(&state.pool)
        .await?;
    let active_processes: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM applications WHERE stage NOT IN ('Contratado', 'Recusado')",
    )
    .fetch_one(&state.pool)
    .await?;
    let interviews: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM interviews WHERE status = 'Agendada'")
            .fetch_one(&state.pool)
            .await?;
    let pending_tasks: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM recruitment_tasks WHERE status IN ('Pendente', 'Em andamento')",
    )
    .fetch_one(&state.pool)
    .await?;
    let recent = sqlx::query_as::<_, Application>(
        "SELECT a.id, a.candidate_id, a.job_id, c.full_name AS candidate_name, j.title AS job_title,
                e.company_name AS employer_name, a.stage, a.notes, a.created_at
         FROM applications a
         JOIN candidates c ON c.id = a.candidate_id
         JOIN jobs j ON j.id = a.job_id
         JOIN employers e ON e.id = j.employer_id
         ORDER BY a.updated_at DESC LIMIT 5",
    )
    .fetch_all(&state.pool)
    .await?;

    let mut rows = String::new();
    for item in recent {
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}<small>{}</small></td><td>{}</td><td>{}</td></tr>",
            esc(&item.candidate_name),
            esc(&item.job_title),
            esc(&item.employer_name),
            badge(&item.stage),
            esc(&item.created_at)
        ));
    }
    if rows.is_empty() {
        rows.push_str("<tr><td colspan=\"4\" class=\"muted\">Ainda não há processos seletivos.</td></tr>");
    }
    Ok(Html(layout(
        "Painel",
        &format!(
            "<section class=\"hero\"><div><p class=\"eyebrow\">OPERAÇÃO DE RECRUTAMENTO</p><h1>Visão geral da agência</h1><p>Centralize empresas, talentos, vagas e cada etapa da contratação.</p></div><a class=\"button\" href=\"/applications/new\">+ Novo processo</a></section>
             <section class=\"metrics\">
               <article><span>Candidatos</span><strong>{candidates}</strong><a href=\"/candidates\">Gerenciar base →</a></article>
               <article><span>Vagas abertas</span><strong>{open_jobs}</strong><a href=\"/jobs\">Ver oportunidades →</a></article>
               <article><span>Em andamento</span><strong>{active_processes}</strong><a href=\"/applications\">Acompanhar etapas →</a></article>
               <article><span>Entrevistas</span><strong>{interviews}</strong><a href=\"/interviews\">Ver agenda →</a></article>
               <article><span>Próximas ações</span><strong>{pending_tasks}</strong><a href=\"/tasks\">Organizar tarefas →</a></article>
             </section>
             <section class=\"panel\"><div class=\"section-heading\"><div><h2>Processos recentes</h2><p>Últimas movimentações registradas</p></div><a href=\"/applications\">Ver todos</a></div>
             <div class=\"table-wrap\"><table><thead><tr><th>Candidato</th><th>Vaga / Empresa</th><th>Etapa</th><th>Registro</th></tr></thead><tbody>{rows}</tbody></table></div></section>"
        ),
    )))
}

async fn candidates(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let list = sqlx::query_as::<_, Candidate>(
        "SELECT id, full_name, email, phone, city, specialty, experience_years, status, notes, created_at
         FROM candidates ORDER BY full_name",
    )
    .fetch_all(&state.pool)
    .await?;
    let mut rows = String::new();
    for c in list {
        rows.push_str(&format!(
            "<tr><td><strong>{}</strong><small>{}</small></td><td>{}<small>{} anos de experiência</small></td><td>{}</td><td>{}</td><td class=\"actions\"><a href=\"/candidates/{}/edit\">Editar</a>{}</td></tr>",
            esc(&c.full_name), esc(&c.email), esc(&c.specialty), c.experience_years, esc(&c.city),
            badge(&c.status), c.id, delete_form(&format!("/candidates/{}/delete", c.id))
        ));
    }
    Ok(Html(list_page(
        "Candidatos",
        "Talentos cadastrados e disponíveis para oportunidades.",
        "/candidates/new",
        "Novo candidato",
        &["Nome / contato", "Especialidade", "Cidade", "Status", ""],
        &rows,
        5,
    )))
}

async fn new_candidate() -> Html<String> {
    Html(candidate_form(None))
}

async fn edit_candidate(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Html<String>, AppError> {
    let item = sqlx::query_as::<_, Candidate>(
        "SELECT id, full_name, email, phone, city, specialty, experience_years, status, notes, created_at FROM candidates WHERE id = ?",
    ).bind(id).fetch_one(&state.pool).await?;
    Ok(Html(candidate_form(Some(&item))))
}

async fn create_candidate(
    State(state): State<AppState>,
    Form(form): Form<CandidateForm>,
) -> Result<Redirect, AppError> {
    validate_candidate(&form)?;
    sqlx::query("INSERT INTO candidates (full_name, email, phone, city, specialty, experience_years, status, notes) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(clean(&form.full_name)).bind(clean(&form.email)).bind(clean(&form.phone)).bind(clean(&form.city))
        .bind(clean(&form.specialty)).bind(form.experience_years).bind(form.status).bind(clean(&form.notes))
        .execute(&state.pool).await?;
    Ok(Redirect::to("/candidates"))
}

async fn update_candidate(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Form(form): Form<CandidateForm>,
) -> Result<Redirect, AppError> {
    validate_candidate(&form)?;
    ensure_entity(&state.pool, "candidate", id).await?;
    sqlx::query("UPDATE candidates SET full_name=?, email=?, phone=?, city=?, specialty=?, experience_years=?, status=?, notes=? WHERE id=?")
        .bind(clean(&form.full_name)).bind(clean(&form.email)).bind(clean(&form.phone)).bind(clean(&form.city))
        .bind(clean(&form.specialty)).bind(form.experience_years).bind(form.status).bind(clean(&form.notes)).bind(id)
        .execute(&state.pool).await?;
    Ok(Redirect::to("/candidates"))
}

async fn delete_candidate(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Redirect, AppError> {
    sqlx::query("DELETE FROM candidates WHERE id = ?").bind(id).execute(&state.pool).await?;
    Ok(Redirect::to("/candidates"))
}

async fn employers(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let list = sqlx::query_as::<_, Employer>(
        "SELECT id, company_name, contact_name, email, phone, city, industry, cnpj, notes, created_at FROM employers ORDER BY company_name",
    ).fetch_all(&state.pool).await?;
    let mut rows = String::new();
    for e in list {
        let cnpj = e.cnpj.as_deref().unwrap_or("Não informado");
        rows.push_str(&format!(
            "<tr><td><strong>{}</strong><small>{}</small></td><td>{}</td><td>{}<small>{}</small></td><td>{}</td><td class=\"actions\"><a href=\"/employers/{}/edit\">Editar</a>{}</td></tr>",
            esc(&e.company_name), esc(&e.contact_name), esc(&e.industry), esc(&e.email), esc(&e.phone),
            esc(cnpj), e.id, delete_form(&format!("/employers/{}/delete", e.id))
        ));
    }
    Ok(Html(list_page("Empresas", "Clientes e contatos contratantes da agência.", "/employers/new", "Nova empresa",
        &["Empresa / contato", "Segmento", "Contato", "CNPJ", ""], &rows, 5)))
}

async fn new_employer() -> Html<String> { Html(employer_form(None)) }

async fn edit_employer(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Html<String>, AppError> {
    let item = sqlx::query_as::<_, Employer>(
        "SELECT id, company_name, contact_name, email, phone, city, industry, cnpj, notes, created_at FROM employers WHERE id = ?",
    ).bind(id).fetch_one(&state.pool).await?;
    Ok(Html(employer_form(Some(&item))))
}

async fn create_employer(State(state): State<AppState>, Form(form): Form<EmployerForm>) -> Result<Redirect, AppError> {
    validate_employer(&form)?;
    sqlx::query("INSERT INTO employers (company_name, contact_name, email, phone, city, industry, cnpj, notes) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(clean(&form.company_name)).bind(clean(&form.contact_name)).bind(clean(&form.email)).bind(clean(&form.phone))
        .bind(clean(&form.city)).bind(clean(&form.industry)).bind(nullable(&form.cnpj)).bind(clean(&form.notes))
        .execute(&state.pool).await?;
    Ok(Redirect::to("/employers"))
}

async fn update_employer(State(state): State<AppState>, Path(id): Path<i64>, Form(form): Form<EmployerForm>) -> Result<Redirect, AppError> {
    validate_employer(&form)?;
    ensure_entity(&state.pool, "employer", id).await?;
    sqlx::query("UPDATE employers SET company_name=?, contact_name=?, email=?, phone=?, city=?, industry=?, cnpj=?, notes=? WHERE id=?")
        .bind(clean(&form.company_name)).bind(clean(&form.contact_name)).bind(clean(&form.email)).bind(clean(&form.phone))
        .bind(clean(&form.city)).bind(clean(&form.industry)).bind(nullable(&form.cnpj)).bind(clean(&form.notes)).bind(id)
        .execute(&state.pool).await?;
    Ok(Redirect::to("/employers"))
}

async fn delete_employer(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Redirect, AppError> {
    sqlx::query("DELETE FROM employers WHERE id = ?").bind(id).execute(&state.pool).await?;
    Ok(Redirect::to("/employers"))
}

async fn jobs(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let list = job_list(&state.pool).await?;
    let mut rows = String::new();
    for j in list {
        rows.push_str(&format!(
            "<tr><td><strong>{}</strong><small>{}</small></td><td>{}</td><td>{}</td><td>{}<small>{}</small></td><td class=\"actions\"><a href=\"/jobs/{}/edit\">Editar</a>{}</td></tr>",
            esc(&j.title), esc(&j.employer_name), esc(&j.location), esc(&j.contract_type), badge(&j.status),
            esc(&j.salary_range), j.id, delete_form(&format!("/jobs/{}/delete", j.id))
        ));
    }
    Ok(Html(list_page("Vagas", "Oportunidades abertas e carteira de posições da agência.", "/jobs/new", "Nova vaga",
        &["Vaga / empresa", "Local", "Contrato", "Status / faixa", ""], &rows, 5)))
}

async fn new_job(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    Ok(Html(job_form(&state.pool, None).await?))
}

async fn edit_job(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Html<String>, AppError> {
    let item = sqlx::query_as::<_, Job>(
        "SELECT j.id, j.employer_id, e.company_name AS employer_name, j.title, j.location, j.contract_type, j.salary_range, j.status, j.description, j.created_at
         FROM jobs j JOIN employers e ON e.id = j.employer_id WHERE j.id = ?",
    ).bind(id).fetch_one(&state.pool).await?;
    Ok(Html(job_form(&state.pool, Some(&item)).await?))
}

async fn create_job(State(state): State<AppState>, Form(form): Form<JobForm>) -> Result<Redirect, AppError> {
    validate_job(&form)?;
    ensure_entity(&state.pool, "employer", form.employer_id).await?;
    sqlx::query("INSERT INTO jobs (employer_id, title, location, contract_type, salary_range, status, description) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(form.employer_id).bind(clean(&form.title)).bind(clean(&form.location)).bind(clean(&form.contract_type))
        .bind(clean(&form.salary_range)).bind(form.status).bind(clean(&form.description)).execute(&state.pool).await?;
    Ok(Redirect::to("/jobs"))
}

async fn update_job(State(state): State<AppState>, Path(id): Path<i64>, Form(form): Form<JobForm>) -> Result<Redirect, AppError> {
    validate_job(&form)?;
    ensure_entity(&state.pool, "job", id).await?;
    ensure_entity(&state.pool, "employer", form.employer_id).await?;
    sqlx::query("UPDATE jobs SET employer_id=?, title=?, location=?, contract_type=?, salary_range=?, status=?, description=? WHERE id=?")
        .bind(form.employer_id).bind(clean(&form.title)).bind(clean(&form.location)).bind(clean(&form.contract_type))
        .bind(clean(&form.salary_range)).bind(form.status).bind(clean(&form.description)).bind(id).execute(&state.pool).await?;
    Ok(Redirect::to("/jobs"))
}

async fn delete_job(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Redirect, AppError> {
    sqlx::query("DELETE FROM jobs WHERE id = ?").bind(id).execute(&state.pool).await?;
    Ok(Redirect::to("/jobs"))
}

async fn applications(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let list = application_list(&state.pool).await?;
    let mut rows = String::new();
    for a in list {
        rows.push_str(&format!(
            "<tr><td><strong>{}</strong><small>{}</small></td><td>{}<small>{}</small></td><td><form class=\"inline-form\" method=\"post\" action=\"/applications/{}\"><select name=\"stage\">{}</select><input type=\"hidden\" name=\"candidate_id\" value=\"{}\"><input type=\"hidden\" name=\"job_id\" value=\"{}\"><input type=\"hidden\" name=\"notes\" value=\"{}\"><button class=\"link-button\">Salvar</button></form></td><td class=\"actions\"><a href=\"/applications/{}/edit\">Editar</a>{}</td></tr>",
            esc(&a.candidate_name), esc(&a.created_at), esc(&a.job_title), esc(&a.employer_name), a.id,
            options(&["Triagem", "Entrevista", "Proposta", "Contratado", "Recusado"], &a.stage),
            a.candidate_id, a.job_id, esc(&a.notes), a.id, delete_form(&format!("/applications/{}/delete", a.id))
        ));
    }
    Ok(Html(list_page("Processos seletivos", "Acompanhe cada candidato em relação a uma vaga.", "/applications/new", "Novo processo",
        &["Candidato", "Vaga / empresa", "Etapa", ""], &rows, 4)))
}

async fn new_application(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    Ok(Html(application_form(&state.pool, None).await?))
}

async fn edit_application(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Html<String>, AppError> {
    let item = sqlx::query_as::<_, Application>(
        "SELECT a.id, a.candidate_id, a.job_id, c.full_name AS candidate_name, j.title AS job_title, e.company_name AS employer_name, a.stage, a.notes, a.created_at
         FROM applications a JOIN candidates c ON c.id=a.candidate_id JOIN jobs j ON j.id=a.job_id JOIN employers e ON e.id=j.employer_id
         WHERE a.id = ?",
    ).bind(id).fetch_one(&state.pool).await?;
    Ok(Html(application_form(&state.pool, Some(&item)).await?))
}

async fn create_application(State(state): State<AppState>, Form(form): Form<ApplicationForm>) -> Result<Redirect, AppError> {
    validate_application(&form)?;
    ensure_entity(&state.pool, "candidate", form.candidate_id).await?;
    ensure_entity(&state.pool, "job", form.job_id).await?;
    let mut transaction = state.pool.begin().await?;
    let result = sqlx::query("INSERT INTO applications (candidate_id, job_id, stage, notes) VALUES (?, ?, ?, ?)")
        .bind(form.candidate_id).bind(form.job_id).bind(&form.stage).bind(clean(&form.notes))
        .execute(&mut *transaction).await?;
    add_application_event(
        &mut *transaction,
        result.last_insert_rowid(),
        &form.stage,
        "Criado",
        "Processo seletivo criado.",
    ).await?;
    transaction.commit().await?;
    Ok(Redirect::to("/applications"))
}

async fn update_application(State(state): State<AppState>, Path(id): Path<i64>, Form(form): Form<ApplicationForm>) -> Result<Redirect, AppError> {
    validate_application(&form)?;
    ensure_entity(&state.pool, "application", id).await?;
    ensure_entity(&state.pool, "candidate", form.candidate_id).await?;
    ensure_entity(&state.pool, "job", form.job_id).await?;
    let mut transaction = state.pool.begin().await?;
    let previous_stage: String = sqlx::query_scalar("SELECT stage FROM applications WHERE id = ?")
        .bind(id).fetch_one(&mut *transaction).await?;
    sqlx::query("UPDATE applications SET candidate_id=?, job_id=?, stage=?, notes=? WHERE id=?")
        .bind(form.candidate_id).bind(form.job_id).bind(&form.stage).bind(clean(&form.notes)).bind(id)
        .execute(&mut *transaction).await?;
    if previous_stage != form.stage {
        add_application_event(
            &mut *transaction,
            id,
            &form.stage,
            "Etapa alterada",
            &format!("Etapa alterada de {previous_stage} para {}.", form.stage),
        ).await?;
    }
    transaction.commit().await?;
    Ok(Redirect::to("/applications"))
}

async fn delete_application(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Redirect, AppError> {
    sqlx::query("DELETE FROM applications WHERE id = ?").bind(id).execute(&state.pool).await?;
    Ok(Redirect::to("/applications"))
}

async fn interviews(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let list = interview_list(&state.pool).await?;
    let mut rows = String::new();
    for i in list {
        rows.push_str(&format!(
            "<tr><td><strong>{}</strong><small>{}</small></td><td>{}</td><td>{}<small>{}</small></td><td><form class=\"inline-form\" method=\"post\" action=\"/interviews/{}\"><input type=\"hidden\" name=\"application_id\" value=\"{}\"><input type=\"hidden\" name=\"scheduled_at\" value=\"{}\"><input type=\"hidden\" name=\"interview_type\" value=\"{}\"><input type=\"hidden\" name=\"interviewer\" value=\"{}\"><input type=\"hidden\" name=\"notes\" value=\"{}\"><select name=\"status\">{}</select><button class=\"link-button\">Salvar</button></form></td><td class=\"actions\"><a href=\"/interviews/{}/edit\">Editar</a>{}</td></tr>",
            esc(&i.candidate_name), esc(&i.job_title), esc(&i.scheduled_at), esc(&i.interview_type), esc(&i.interviewer),
            i.id, i.application_id, esc(&i.scheduled_at), esc(&i.interview_type), esc(&i.interviewer), esc(&i.notes),
            options(&["Agendada", "Realizada", "Cancelada"], &i.status), i.id, delete_form(&format!("/interviews/{}/delete", i.id))
        ));
    }
    Ok(Html(list_page("Entrevistas", "Agenda e resultado das conversas com os candidatos.", "/interviews/new", "Agendar entrevista",
        &["Candidato / vaga", "Data", "Formato / responsável", "Situação", ""], &rows, 5)))
}

async fn new_interview(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    Ok(Html(interview_form(&state.pool, None).await?))
}

async fn edit_interview(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Html<String>, AppError> {
    let item = sqlx::query_as::<_, Interview>(
        "SELECT i.id, i.application_id, c.full_name AS candidate_name, j.title AS job_title, i.scheduled_at, i.interview_type, i.interviewer, i.status, i.notes
         FROM interviews i JOIN applications a ON a.id=i.application_id JOIN candidates c ON c.id=a.candidate_id JOIN jobs j ON j.id=a.job_id
         WHERE i.id = ?",
    ).bind(id).fetch_one(&state.pool).await?;
    Ok(Html(interview_form(&state.pool, Some(&item)).await?))
}

async fn create_interview(State(state): State<AppState>, Form(form): Form<InterviewForm>) -> Result<Redirect, AppError> {
    validate_interview(&form)?;
    ensure_entity(&state.pool, "application", form.application_id).await?;
    sqlx::query("INSERT INTO interviews (application_id, scheduled_at, interview_type, interviewer, status, notes) VALUES (?, ?, ?, ?, ?, ?)")
        .bind(form.application_id).bind(clean(&form.scheduled_at)).bind(clean(&form.interview_type)).bind(clean(&form.interviewer))
        .bind(form.status).bind(clean(&form.notes)).execute(&state.pool).await?;
    Ok(Redirect::to("/interviews"))
}

async fn update_interview(State(state): State<AppState>, Path(id): Path<i64>, Form(form): Form<InterviewForm>) -> Result<Redirect, AppError> {
    validate_interview(&form)?;
    ensure_entity(&state.pool, "interview", id).await?;
    ensure_entity(&state.pool, "application", form.application_id).await?;
    sqlx::query("UPDATE interviews SET application_id=?, scheduled_at=?, interview_type=?, interviewer=?, status=?, notes=? WHERE id=?")
        .bind(form.application_id).bind(clean(&form.scheduled_at)).bind(clean(&form.interview_type)).bind(clean(&form.interviewer))
        .bind(form.status).bind(clean(&form.notes)).bind(id).execute(&state.pool).await?;
    Ok(Redirect::to("/interviews"))
}

async fn delete_interview(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Redirect, AppError> {
    sqlx::query("DELETE FROM interviews WHERE id = ?").bind(id).execute(&state.pool).await?;
    Ok(Redirect::to("/interviews"))
}

async fn tasks(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let list = task_list(&state.pool).await?;
    let mut rows = String::new();
    for task in list {
        rows.push_str(&format!(
            "<tr><td><strong>{}</strong><small>{} — {}</small></td><td>{}<small>Responsável: {}</small></td><td>{}</td><td>{}</td><td class=\"actions\"><a href=\"/tasks/{}/edit\">Editar</a>{}</td></tr>",
            esc(&task.title), esc(&task.candidate_name), esc(&task.job_title), esc(&task.due_date),
            esc(&task.owner), badge(&task.priority), badge(&task.status), task.id,
            delete_form(&format!("/tasks/{}/delete", task.id))
        ));
    }
    Ok(Html(list_page(
        "Tarefas de recrutamento",
        "Organize retornos, pareceres e próximos passos vinculados a cada processo.",
        "/tasks/new",
        "Nova tarefa",
        &["Tarefa / processo", "Prazo / responsável", "Prioridade", "Situação", ""],
        &rows,
        5,
    )))
}

async fn new_task(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    Ok(Html(task_form(&state.pool, None).await?))
}

async fn edit_task(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Html<String>, AppError> {
    let item = sqlx::query_as::<_, RecruitmentTask>(
        "SELECT t.id, t.application_id, c.full_name AS candidate_name, j.title AS job_title,
                t.title, t.due_date, t.owner, t.priority, t.status, t.notes
         FROM recruitment_tasks t
         JOIN applications a ON a.id = t.application_id
         JOIN candidates c ON c.id = a.candidate_id
         JOIN jobs j ON j.id = a.job_id
         WHERE t.id = ?",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Html(task_form(&state.pool, Some(&item)).await?))
}

async fn create_task(
    State(state): State<AppState>,
    Form(form): Form<RecruitmentTaskForm>,
) -> Result<Redirect, AppError> {
    validate_task(&form)?;
    ensure_entity(&state.pool, "application", form.application_id).await?;
    sqlx::query(
        "INSERT INTO recruitment_tasks (application_id, title, due_date, owner, priority, status, notes)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(form.application_id)
    .bind(clean(&form.title))
    .bind(clean(&form.due_date))
    .bind(clean(&form.owner))
    .bind(&form.priority)
    .bind(&form.status)
    .bind(clean(&form.notes))
    .execute(&state.pool)
    .await?;
    Ok(Redirect::to("/tasks"))
}

async fn update_task(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Form(form): Form<RecruitmentTaskForm>,
) -> Result<Redirect, AppError> {
    validate_task(&form)?;
    ensure_entity(&state.pool, "task", id).await?;
    ensure_entity(&state.pool, "application", form.application_id).await?;
    sqlx::query(
        "UPDATE recruitment_tasks
         SET application_id=?, title=?, due_date=?, owner=?, priority=?, status=?, notes=?
         WHERE id=?",
    )
    .bind(form.application_id)
    .bind(clean(&form.title))
    .bind(clean(&form.due_date))
    .bind(clean(&form.owner))
    .bind(&form.priority)
    .bind(&form.status)
    .bind(clean(&form.notes))
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(Redirect::to("/tasks"))
}

async fn delete_task(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Redirect, AppError> {
    sqlx::query("DELETE FROM recruitment_tasks WHERE id = ?")
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Redirect::to("/tasks"))
}

async fn reports(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let stages = sqlx::query_as::<_, StageMetric>(
        "SELECT stage AS label, COUNT(*) AS total FROM applications GROUP BY stage ORDER BY total DESC, stage",
    )
    .fetch_all(&state.pool)
    .await?;
    let candidate_statuses = sqlx::query_as::<_, StageMetric>(
        "SELECT status AS label, COUNT(*) AS total FROM candidates GROUP BY status ORDER BY total DESC, status",
    )
    .fetch_all(&state.pool)
    .await?;
    let total_processes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM applications")
        .fetch_one(&state.pool)
        .await?;
    let hired: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM applications WHERE stage = 'Contratado'",
    )
    .fetch_one(&state.pool)
    .await?;
    let completed_tasks: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM recruitment_tasks WHERE status = 'Concluída'",
    )
    .fetch_one(&state.pool)
    .await?;
    let conversion = if total_processes == 0 {
        "0".to_string()
    } else {
        format!("{:.1}", hired as f64 * 100.0 / total_processes as f64)
    };
    let stage_rows = metric_rows(&stages);
    let candidate_rows = metric_rows(&candidate_statuses);
    Ok(Html(layout(
        "Relatórios",
        &format!(
            "<section class=\"page-title\"><div><p class=\"eyebrow\">INDICADORES DA OPERAÇÃO</p><h1>Relatórios de recrutamento</h1><p>Acompanhe o funil de seleção, disponibilidade da base e execução do time.</p></div><a class=\"button\" href=\"/tasks/new\">+ Registrar tarefa</a></section>
             <section class=\"metrics\"><article><span>Processos cadastrados</span><strong>{total_processes}</strong><a href=\"/applications\">Ver processos →</a></article><article><span>Contratações</span><strong>{hired}</strong><a href=\"/applications\">Ver resultados →</a></article><article><span>Conversão</span><strong>{conversion}%</strong><a href=\"/applications\">Analisar funil →</a></article><article><span>Tarefas concluídas</span><strong>{completed_tasks}</strong><a href=\"/tasks\">Ver tarefas →</a></article></section>
             <section class=\"report-grid\"><section class=\"panel\"><div class=\"section-heading\"><div><h2>Funil por etapa</h2><p>Distribuição atual dos processos seletivos.</p></div></div>{stage_rows}</section><section class=\"panel\"><div class=\"section-heading\"><div><h2>Disponibilidade de talentos</h2><p>Composição da base de candidatos.</p></div></div>{candidate_rows}</section></section>"
        ),
    )))
}

async fn job_list(pool: &SqlitePool) -> Result<Vec<Job>, AppError> {
    Ok(sqlx::query_as::<_, Job>(
        "SELECT j.id, j.employer_id, e.company_name AS employer_name, j.title, j.location, j.contract_type, j.salary_range, j.status, j.description, j.created_at
         FROM jobs j JOIN employers e ON e.id = j.employer_id ORDER BY j.created_at DESC",
    ).fetch_all(pool).await?)
}

async fn application_list(pool: &SqlitePool) -> Result<Vec<Application>, AppError> {
    Ok(sqlx::query_as::<_, Application>(
        "SELECT a.id, a.candidate_id, a.job_id, c.full_name AS candidate_name, j.title AS job_title, e.company_name AS employer_name, a.stage, a.notes, a.created_at
         FROM applications a JOIN candidates c ON c.id=a.candidate_id JOIN jobs j ON j.id=a.job_id JOIN employers e ON e.id=j.employer_id
         ORDER BY a.updated_at DESC",
    ).fetch_all(pool).await?)
}

async fn interview_list(pool: &SqlitePool) -> Result<Vec<Interview>, AppError> {
    Ok(sqlx::query_as::<_, Interview>(
        "SELECT i.id, i.application_id, c.full_name AS candidate_name, j.title AS job_title, i.scheduled_at, i.interview_type, i.interviewer, i.status, i.notes
         FROM interviews i JOIN applications a ON a.id=i.application_id JOIN candidates c ON c.id=a.candidate_id JOIN jobs j ON j.id=a.job_id
         ORDER BY i.scheduled_at",
    ).fetch_all(pool).await?)
}

async fn task_list(pool: &SqlitePool) -> Result<Vec<RecruitmentTask>, AppError> {
    Ok(sqlx::query_as::<_, RecruitmentTask>(
        "SELECT t.id, t.application_id, c.full_name AS candidate_name, j.title AS job_title,
                t.title, t.due_date, t.owner, t.priority, t.status, t.notes
         FROM recruitment_tasks t
         JOIN applications a ON a.id = t.application_id
         JOIN candidates c ON c.id = a.candidate_id
         JOIN jobs j ON j.id = a.job_id
         ORDER BY CASE t.status WHEN 'Pendente' THEN 0 WHEN 'Em andamento' THEN 1 ELSE 2 END,
                  t.due_date, t.id",
    )
    .fetch_all(pool)
    .await?)
}

fn candidate_form(item: Option<&Candidate>) -> String {
    let (action, title, submit) = match item { Some(c) => (format!("/candidates/{}", c.id), "Editar candidato", "Salvar alterações"), None => ("/candidates".into(), "Novo candidato", "Cadastrar candidato") };
    let value = |f: fn(&Candidate) -> &str| item.map(f).unwrap_or("");
    let years = item.map(|c| c.experience_years.to_string()).unwrap_or_else(|| "0".into());
    let selected = item.map(|c| c.status.as_str()).unwrap_or("Disponível");
    form_page(&title, "/candidates", &format!(
        "<form method=\"post\" action=\"{action}\" class=\"form-grid\">
        <label class=\"wide\">Nome completo<input required name=\"full_name\" value=\"{}\"></label>
        <label>E-mail<input required type=\"email\" name=\"email\" value=\"{}\"></label><label>Telefone<input required name=\"phone\" value=\"{}\"></label>
        <label>Cidade<input required name=\"city\" value=\"{}\"></label><label>Especialidade / cargo alvo<input required name=\"specialty\" value=\"{}\"></label>
        <label>Anos de experiência<input required min=\"0\" type=\"number\" name=\"experience_years\" value=\"{years}\"></label>
        <label>Status<select name=\"status\">{}</select></label>
        <label class=\"wide\">Observações<textarea name=\"notes\">{}</textarea></label>
        <div class=\"form-actions wide\"><a href=\"/candidates\">Cancelar</a><button class=\"button\">{submit}</button></div></form>",
        esc(value(|c| &c.full_name)), esc(value(|c| &c.email)), esc(value(|c| &c.phone)), esc(value(|c| &c.city)),
        esc(value(|c| &c.specialty)), options(&["Disponível", "Em processo", "Contratado", "Inativo"], selected), esc(value(|c| &c.notes))
    ))
}

fn employer_form(item: Option<&Employer>) -> String {
    let (action, title, submit) = match item { Some(e) => (format!("/employers/{}", e.id), "Editar empresa", "Salvar alterações"), None => ("/employers".into(), "Nova empresa", "Cadastrar empresa") };
    let value = |f: fn(&Employer) -> &str| item.map(f).unwrap_or("");
    let cnpj = item.and_then(|e| e.cnpj.as_deref()).unwrap_or("");
    form_page(&title, "/employers", &format!(
        "<form method=\"post\" action=\"{action}\" class=\"form-grid\"><label class=\"wide\">Razão social / empresa<input required name=\"company_name\" value=\"{}\"></label>
        <label>Contato responsável<input required name=\"contact_name\" value=\"{}\"></label><label>E-mail<input required type=\"email\" name=\"email\" value=\"{}\"></label>
        <label>Telefone<input required name=\"phone\" value=\"{}\"></label><label>Cidade<input required name=\"city\" value=\"{}\"></label>
        <label>Segmento<input required name=\"industry\" value=\"{}\"></label><label>CNPJ (opcional)<input name=\"cnpj\" value=\"{}\"></label>
        <label class=\"wide\">Observações<textarea name=\"notes\">{}</textarea></label><div class=\"form-actions wide\"><a href=\"/employers\">Cancelar</a><button class=\"button\">{submit}</button></div></form>",
        esc(value(|e| &e.company_name)), esc(value(|e| &e.contact_name)), esc(value(|e| &e.email)), esc(value(|e| &e.phone)),
        esc(value(|e| &e.city)), esc(value(|e| &e.industry)), esc(cnpj), esc(value(|e| &e.notes))
    ))
}

async fn job_form(pool: &SqlitePool, item: Option<&Job>) -> Result<String, AppError> {
    let companies = sqlx::query_as::<_, Employer>("SELECT id, company_name, contact_name, email, phone, city, industry, cnpj, notes, created_at FROM employers ORDER BY company_name").fetch_all(pool).await?;
    let (action, title, submit) = match item { Some(j) => (format!("/jobs/{}", j.id), "Editar vaga", "Salvar alterações"), None => ("/jobs".into(), "Nova vaga", "Cadastrar vaga") };
    let val = |f: fn(&Job) -> &str| item.map(f).unwrap_or("");
    let selected_company = item.map(|j| j.employer_id).unwrap_or(0);
    let company_options = companies.iter().map(|e| format!("<option value=\"{}\" {}>{}</option>", e.id, if e.id == selected_company {"selected"} else {""}, esc(&e.company_name))).collect::<String>();
    let status = item.map(|j| j.status.as_str()).unwrap_or("Aberta");
    Ok(form_page(&title, "/jobs", &format!(
        "<form method=\"post\" action=\"{action}\" class=\"form-grid\"><label class=\"wide\">Empresa<select required name=\"employer_id\"><option value=\"\" disabled {}>Selecione uma empresa</option>{company_options}</select></label>
        <label class=\"wide\">Título da vaga<input required name=\"title\" value=\"{}\"></label><label>Localidade<input required name=\"location\" value=\"{}\"></label>
        <label>Tipo de contrato<input required name=\"contract_type\" placeholder=\"CLT, PJ, Temporário\" value=\"{}\"></label><label>Faixa salarial<input required name=\"salary_range\" value=\"{}\"></label>
        <label>Status<select name=\"status\">{}</select></label><label class=\"wide\">Descrição e requisitos<textarea required name=\"description\">{}</textarea></label>
        <div class=\"form-actions wide\"><a href=\"/jobs\">Cancelar</a><button class=\"button\">{submit}</button></div></form>",
        if selected_company == 0 {"selected"} else {""}, esc(val(|j| &j.title)), esc(val(|j| &j.location)), esc(val(|j| &j.contract_type)),
        esc(val(|j| &j.salary_range)), options(&["Aberta", "Pausada", "Preenchida", "Cancelada"], status), esc(val(|j| &j.description))
    )))
}

async fn application_form(pool: &SqlitePool, item: Option<&Application>) -> Result<String, AppError> {
    let candidates = sqlx::query_as::<_, Candidate>("SELECT id, full_name, email, phone, city, specialty, experience_years, status, notes, created_at FROM candidates ORDER BY full_name").fetch_all(pool).await?;
    let jobs = job_list(pool).await?;
    let selected_candidate = item.map(|a| a.candidate_id).unwrap_or(0);
    let selected_job = item.map(|a| a.job_id).unwrap_or(0);
    let candidate_options = candidates.iter().map(|c| format!("<option value=\"{}\" {}>{} — {}</option>", c.id, if c.id == selected_candidate {"selected"} else {""}, esc(&c.full_name), esc(&c.specialty))).collect::<String>();
    let job_options = jobs.iter().map(|j| format!("<option value=\"{}\" {}>{} — {}</option>", j.id, if j.id == selected_job {"selected"} else {""}, esc(&j.title), esc(&j.employer_name))).collect::<String>();
    let (action, title, submit) = match item {
        Some(a) => (format!("/applications/{}", a.id), "Editar processo seletivo", "Salvar alterações"),
        None => ("/applications".to_string(), "Novo processo seletivo", "Criar processo"),
    };
    let stage = item.map(|a| a.stage.as_str()).unwrap_or("Triagem");
    let notes = item.map(|a| a.notes.as_str()).unwrap_or("");
    let history = match item {
        Some(application) => application_history(pool, application.id).await?,
        None => String::new(),
    };
    Ok(form_page(&title, "/applications", &format!(
        "<form method=\"post\" action=\"{action}\" class=\"form-grid\"><label class=\"wide\">Candidato<select required name=\"candidate_id\"><option value=\"\" disabled {}>Selecione um candidato</option>{candidate_options}</select></label>
        <label class=\"wide\">Vaga<select required name=\"job_id\"><option value=\"\" disabled {}>Selecione uma vaga</option>{job_options}</select></label>
        <label>Etapa inicial<select name=\"stage\">{}</select></label><label class=\"wide\">Observações<textarea name=\"notes\">{}</textarea></label>
        <div class=\"form-actions wide\"><a href=\"/applications\">Cancelar</a><button class=\"button\">{submit}</button></div></form>{history}",
        if selected_candidate == 0 {"selected"} else {""},
        if selected_job == 0 {"selected"} else {""},
        options(&["Triagem", "Entrevista", "Proposta", "Contratado", "Recusado"], stage),
        esc(notes)
    )))
}

async fn application_history(pool: &SqlitePool, application_id: i64) -> Result<String, AppError> {
    let events = sqlx::query_as::<_, ApplicationEvent>(
        "SELECT stage, event_type, details, created_at
         FROM application_events WHERE application_id = ? ORDER BY id DESC",
    )
    .bind(application_id)
    .fetch_all(pool)
    .await?;

    if events.is_empty() {
        return Ok("<section class=\"history\"><h2>Histórico do processo</h2><p>Nenhuma movimentação registrada para este processo.</p></section>".to_string());
    }

    let items = events
        .iter()
        .map(|event| {
            format!(
                "<li><div><strong>{}</strong><p>{}</p></div><div><span class=\"badge\">{}</span><small>{}</small></div></li>",
                esc(&event.event_type),
                esc(&event.details),
                esc(&event.stage),
                esc(&event.created_at),
            )
        })
        .collect::<String>();
    Ok(format!(
        "<section class=\"history\"><div class=\"section-heading\"><div><h2>Histórico do processo</h2><p>Etapas registradas de forma auditável.</p></div></div><ul>{items}</ul></section>"
    ))
}

async fn interview_form(pool: &SqlitePool, item: Option<&Interview>) -> Result<String, AppError> {
    let processes = application_list(pool).await?;
    let selected_process = item.map(|i| i.application_id).unwrap_or(0);
    let process_options = processes.iter().map(|a| format!("<option value=\"{}\" {}>{} — {} ({})</option>", a.id, if a.id == selected_process {"selected"} else {""}, esc(&a.candidate_name), esc(&a.job_title), esc(&a.stage))).collect::<String>();
    let (action, title, submit) = match item {
        Some(i) => (format!("/interviews/{}", i.id), "Editar entrevista", "Salvar alterações"),
        None => ("/interviews".to_string(), "Agendar entrevista", "Agendar entrevista"),
    };
    let scheduled_at = item.map(|i| i.scheduled_at.as_str()).unwrap_or("");
    let interview_type = item.map(|i| i.interview_type.as_str()).unwrap_or("");
    let interviewer = item.map(|i| i.interviewer.as_str()).unwrap_or("");
    let status = item.map(|i| i.status.as_str()).unwrap_or("Agendada");
    let notes = item.map(|i| i.notes.as_str()).unwrap_or("");
    Ok(form_page(&title, "/interviews", &format!(
        "<form method=\"post\" action=\"{action}\" class=\"form-grid\"><label class=\"wide\">Processo seletivo<select required name=\"application_id\"><option value=\"\" disabled {}>Selecione um processo</option>{process_options}</select></label>
        <label>Data e horário<input required type=\"datetime-local\" name=\"scheduled_at\" value=\"{}\"></label><label>Formato<input required name=\"interview_type\" placeholder=\"Online, presencial...\" value=\"{}\"></label>
        <label>Entrevistador(a)<input required name=\"interviewer\" value=\"{}\"></label><label>Status<select name=\"status\">{}</select></label>
        <label class=\"wide\">Orientações / observações<textarea name=\"notes\">{}</textarea></label><div class=\"form-actions wide\"><a href=\"/interviews\">Cancelar</a><button class=\"button\">{submit}</button></div></form>",
        if selected_process == 0 {"selected"} else {""},
        esc(scheduled_at),
        esc(interview_type),
        esc(interviewer),
        options(&["Agendada", "Realizada", "Cancelada"], status),
        esc(notes)
    )))
}

async fn task_form(
    pool: &SqlitePool,
    item: Option<&RecruitmentTask>,
) -> Result<String, AppError> {
    let processes = application_list(pool).await?;
    let selected_process = item.map(|task| task.application_id).unwrap_or(0);
    let process_options = processes
        .iter()
        .map(|application| {
            format!(
                "<option value=\"{}\" {}>{} — {} ({})</option>",
                application.id,
                if application.id == selected_process {
                    "selected"
                } else {
                    ""
                },
                esc(&application.candidate_name),
                esc(&application.job_title),
                esc(&application.stage)
            )
        })
        .collect::<String>();
    let (action, title, submit) = match item {
        Some(task) => (
            format!("/tasks/{}", task.id),
            "Editar tarefa de recrutamento",
            "Salvar alterações",
        ),
        None => (
            "/tasks".to_string(),
            "Nova tarefa de recrutamento",
            "Criar tarefa",
        ),
    };
    let title_value = item.map(|task| task.title.as_str()).unwrap_or("");
    let due_date = item.map(|task| task.due_date.as_str()).unwrap_or("");
    let owner = item.map(|task| task.owner.as_str()).unwrap_or("");
    let priority = item.map(|task| task.priority.as_str()).unwrap_or("Média");
    let status = item.map(|task| task.status.as_str()).unwrap_or("Pendente");
    let notes = item.map(|task| task.notes.as_str()).unwrap_or("");
    Ok(form_page(
        title,
        "/tasks",
        &format!(
            "<form method=\"post\" action=\"{action}\" class=\"form-grid\"><label class=\"wide\">Processo seletivo<select required name=\"application_id\"><option value=\"\" disabled {}>Selecione um processo</option>{process_options}</select></label>
            <label class=\"wide\">Tarefa<input required name=\"title\" maxlength=\"220\" placeholder=\"Ex.: Retornar para o candidato\" value=\"{}\"></label>
            <label>Prazo<input required type=\"date\" name=\"due_date\" value=\"{}\"></label><label>Responsável<input required name=\"owner\" maxlength=\"160\" value=\"{}\"></label>
            <label>Prioridade<select name=\"priority\">{}</select></label><label>Situação<select name=\"status\">{}</select></label>
            <label class=\"wide\">Contexto / observações<textarea name=\"notes\">{}</textarea></label>
            <div class=\"form-actions wide\"><a href=\"/tasks\">Cancelar</a><button class=\"button\">{submit}</button></div></form>",
            if selected_process == 0 { "selected" } else { "" },
            esc(title_value),
            esc(due_date),
            esc(owner),
            options(&["Baixa", "Média", "Alta"], priority),
            options(&["Pendente", "Em andamento", "Concluída", "Cancelada"], status),
            esc(notes)
        ),
    ))
}

fn metric_rows(metrics: &[StageMetric]) -> String {
    if metrics.is_empty() {
        return "<p class=\"muted\">Ainda não há dados suficientes para este indicador.</p>".to_string();
    }
    let total = metrics.iter().map(|metric| metric.total).sum::<i64>().max(1);
    let rows = metrics
        .iter()
        .map(|metric| {
            let percent = metric.total * 100 / total;
            format!(
                "<div class=\"metric-row\"><div><strong>{}</strong><small>{} registros</small></div><div class=\"progress\"><span style=\"width:{percent}%\"></span></div><b>{percent}%</b></div>",
                esc(&metric.label),
                metric.total
            )
        })
        .collect::<String>();
    format!("<div class=\"metric-rows\">{rows}</div>")
}

fn list_page(title: &str, description: &str, add_url: &str, add_label: &str, headers: &[&str], rows: &str, colspan: usize) -> String {
    let table_headers = headers.iter().map(|h| format!("<th>{h}</th>")).collect::<String>();
    let content = if rows.is_empty() { format!("<tr><td colspan=\"{colspan}\" class=\"muted\">Nenhum registro encontrado. Use o botão acima para começar.</td></tr>") } else { rows.to_string() };
    layout(title, &format!("<section class=\"page-title\"><div><p class=\"eyebrow\">CADASTRO E GESTÃO</p><h1>{title}</h1><p>{description}</p></div><a class=\"button\" href=\"{add_url}\">+ {add_label}</a></section><section class=\"panel\"><div class=\"table-wrap\"><table><thead><tr>{table_headers}</tr></thead><tbody>{content}</tbody></table></div></section>"))
}

fn form_page(title: &str, back: &str, form: &str) -> String {
    layout(title, &format!("<section class=\"page-title\"><div><p class=\"eyebrow\">CADASTRO E GESTÃO</p><h1>{title}</h1><p>Preencha as informações abaixo para manter a base da agência atualizada.</p></div><a class=\"subtle-link\" href=\"{back}\">← Voltar à lista</a></section><section class=\"panel form-panel\">{form}</section>"))
}

fn layout(title: &str, content: &str) -> String {
    format!("<!doctype html><html lang=\"pt-BR\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{title} | TalentFlow</title><style>
    :root{{--navy:#102a43;--blue:#1368ce;--sky:#eaf4ff;--ink:#1f2937;--muted:#6b7280;--line:#e5eaf0;--bg:#f6f8fb;--green:#e7f7ee;--amber:#fff4dd}}*{{box-sizing:border-box}}body{{margin:0;background:var(--bg);color:var(--ink);font-family:Inter,ui-sans-serif,system-ui,-apple-system,BlinkMacSystemFont,\"Segoe UI\",sans-serif}}.shell{{display:grid;grid-template-columns:244px 1fr;min-height:100vh}}aside{{background:var(--navy);color:#dbeafe;padding:28px 16px;display:flex;flex-direction:column}}.brand{{display:flex;gap:10px;align-items:center;font-size:20px;font-weight:800;color:white;padding:0 10px 30px}}.brand b{{display:grid;place-items:center;background:#38bdf8;color:#082f49;border-radius:8px;width:30px;height:30px}}.brand small{{display:block;color:#91a8c2;font-size:10px;letter-spacing:1px;font-weight:700}}nav{{display:grid;gap:5px}}nav a{{color:#c5d5e8;text-decoration:none;padding:11px 12px;border-radius:7px;font-size:14px}}nav a:hover{{background:#1d4269;color:white}}.side-note{{margin-top:auto;border-top:1px solid #284969;padding:20px 10px 0;font-size:12px;color:#91a8c2;line-height:1.5}}main{{padding:42px;max-width:1500px;width:100%;margin:auto}}h1,h2,p{{margin-top:0}}h1{{font-size:29px;letter-spacing:-.6px;margin-bottom:8px;color:#172b4d}}h2{{font-size:18px;margin-bottom:4px}}p{{color:var(--muted);line-height:1.55}}.eyebrow{{font-size:11px;font-weight:800;letter-spacing:1.25px;color:var(--blue);margin-bottom:7px}}.hero,.page-title{{display:flex;justify-content:space-between;gap:24px;align-items:flex-start;margin-bottom:28px}}.hero{{background:linear-gradient(115deg,#e7f3ff,#f9fcff);border:1px solid #d9eafd;border-radius:14px;padding:28px 30px}}.hero h1{{font-size:28px}}.button{{display:inline-block;align-self:center;white-space:nowrap;border:0;border-radius:7px;background:var(--blue);color:white;text-decoration:none;padding:10px 15px;font-size:14px;font-weight:700;cursor:pointer}}.button:hover{{background:#0d56aa}}.metrics{{display:grid;grid-template-columns:repeat(4,1fr);gap:16px;margin-bottom:26px}}.metrics article,.panel{{background:white;border:1px solid var(--line);border-radius:10px}}.metrics article{{padding:19px}}.metrics span{{display:block;color:var(--muted);font-size:13px}}.metrics strong{{display:block;font-size:30px;color:#172b4d;margin:5px 0 10px}}.metrics a,.section-heading a,.actions a,.subtle-link{{color:var(--blue);font-size:13px;text-decoration:none;font-weight:650}}.panel{{padding:22px}}.section-heading{{display:flex;justify-content:space-between;align-items:center;margin-bottom:18px}}.section-heading p{{font-size:13px;margin:0}}.table-wrap{{overflow:auto}}table{{border-collapse:collapse;width:100%;font-size:13px;min-width:680px}}th{{color:#667085;text-align:left;background:#f8fafc;font-size:11px;letter-spacing:.4px;text-transform:uppercase;padding:11px 12px;border-bottom:1px solid var(--line)}}td{{padding:13px 12px;border-bottom:1px solid #edf0f4;vertical-align:middle}}tbody tr:last-child td{{border-bottom:0}}td strong{{display:block;color:#27364d;font-size:13px}}td small{{display:block;color:var(--muted);font-size:12px;margin-top:3px}}.badge{{display:inline-block;padding:4px 8px;border-radius:20px;background:var(--sky);color:#1253a0;font-size:11px;font-weight:750}}.actions{{white-space:nowrap}}.delete-form{{display:inline}}.delete-form button,.link-button{{border:0;background:transparent;color:#c2413b;cursor:pointer;font:inherit;font-size:13px;margin-left:10px;padding:0}}.inline-form{{display:flex;align-items:center;gap:4px}}.inline-form select{{min-width:95px;padding:5px;font-size:12px}}.link-button{{color:var(--blue);margin:0;font-weight:650}}.muted{{color:var(--muted);text-align:center;padding:30px}}.form-panel{{max-width:850px}}.form-grid{{display:grid;grid-template-columns:1fr 1fr;gap:17px}}label{{font-size:13px;font-weight:700;color:#374151;display:grid;gap:7px}}label.wide,.wide{{grid-column:1 / -1}}input,select,textarea{{width:100%;border:1px solid #cfd8e3;border-radius:6px;padding:10px 11px;font:inherit;font-size:14px;color:#1f2937;background:white}}textarea{{min-height:100px;resize:vertical}}input:focus,select:focus,textarea:focus{{outline:2px solid #b9dcff;border-color:#4a9af0}}.form-actions{{display:flex;align-items:center;justify-content:flex-end;gap:18px;margin-top:5px}}.form-actions a{{color:var(--muted);font-size:14px;text-decoration:none}}.history{{border-top:1px solid var(--line);margin-top:28px;padding-top:24px}}.history ul{{list-style:none;padding:0;margin:0;display:grid;gap:10px}}.history li{{display:flex;justify-content:space-between;gap:16px;background:#f8fafc;border:1px solid #edf0f4;border-radius:8px;padding:12px 14px}}.history li p{{margin:4px 0 0;font-size:13px}}.history li small{{display:block;color:var(--muted);font-size:11px;margin-top:5px;text-align:right}}.report-grid{{display:grid;grid-template-columns:1fr 1fr;gap:20px}}.metric-rows{{display:grid;gap:16px}}.metric-row{{display:grid;grid-template-columns:145px 1fr 38px;gap:12px;align-items:center;font-size:12px}}.metric-row strong{{display:block;font-size:13px;color:#27364d}}.metric-row small{{color:var(--muted)}}.metric-row b{{text-align:right;color:#475467}}.progress{{height:8px;border-radius:8px;background:#edf3fa;overflow:hidden}}.progress span{{display:block;height:100%;border-radius:inherit;background:#2f80d9}}.empty{{max-width:620px;background:white;border:1px solid var(--line);margin:80px auto;padding:35px;border-radius:10px}}@media(max-width:900px){{.shell{{display:block}}aside{{padding:14px;display:block}}.brand{{padding:0 0 12px}}nav{{display:flex;overflow:auto}}nav a{{white-space:nowrap}}.side-note{{display:none}}main{{padding:24px 16px}}.metrics{{grid-template-columns:repeat(2,1fr)}}.report-grid{{grid-template-columns:1fr}}}}@media(max-width:560px){{.metrics{{grid-template-columns:1fr}}.hero,.page-title{{display:block}}.hero .button,.page-title .button,.subtle-link{{margin-top:12px}}.form-grid{{grid-template-columns:1fr}}label.wide,.wide{{grid-column:auto}}.panel{{padding:14px}}.history li{{display:block}}.history li small{{text-align:left}}.metric-row{{grid-template-columns:110px 1fr 34px}}}}</style></head><body><div class=\"shell\"><aside><div class=\"brand\"><b>TF</b><div>TalentFlow<small>AGÊNCIA DE EMPREGOS</small></div></div><nav><a href=\"/\">▦ &nbsp; Painel</a><a href=\"/candidates\">♙ &nbsp; Candidatos</a><a href=\"/employers\">▣ &nbsp; Empresas</a><a href=\"/jobs\">▤ &nbsp; Vagas</a><a href=\"/applications\">◎ &nbsp; Processos seletivos</a><a href=\"/interviews\">◷ &nbsp; Entrevistas</a><a href=\"/tasks\">✓ &nbsp; Tarefas</a><a href=\"/reports\">◫ &nbsp; Relatórios</a></nav><div class=\"side-note\">Gestão integrada de talentos<br>e oportunidades.</div></aside><main>{content}</main></div></body></html>")
}

fn required(values: &[&str]) -> Result<(), AppError> {
    if values.iter().any(|value| value.trim().is_empty()) {
        return Err(AppError::Validation(
            "Todos os campos obrigatórios precisam ser preenchidos.".to_string(),
        ));
    }
    Ok(())
}

fn limited(value: &str, field: &str, maximum: usize) -> Result<(), AppError> {
    if value.trim().chars().count() > maximum {
        return Err(AppError::Validation(format!(
            "O campo {field} deve ter no máximo {maximum} caracteres."
        )));
    }
    Ok(())
}

fn validate_email(value: &str) -> Result<(), AppError> {
    let email = value.trim();
    let mut parts = email.split('@');
    let local = parts.next().unwrap_or_default();
    let domain = parts.next().unwrap_or_default();
    if local.is_empty() || domain.is_empty() || !domain.contains('.') || parts.next().is_some() {
        return Err(AppError::Validation(
            "Informe um endereço de e-mail válido.".to_string(),
        ));
    }
    limited(email, "e-mail", 254)
}

fn validate_text_limits(values: &[(&str, &str, usize)]) -> Result<(), AppError> {
    for (value, field, maximum) in values {
        limited(value, field, *maximum)?;
    }
    Ok(())
}

fn choice(value: &str, allowed: &[&str]) -> Result<(), AppError> {
    if allowed.contains(&value) {
        Ok(())
    } else {
        Err(AppError::Validation(
            "Uma opção de status ou etapa informada é inválida.".to_string(),
        ))
    }
}

fn validate_candidate(form: &CandidateForm) -> Result<(), AppError> {
    required(&[
        &form.full_name,
        &form.email,
        &form.phone,
        &form.city,
        &form.specialty,
    ])?;
    validate_email(&form.email)?;
    validate_text_limits(&[
        (&form.full_name, "nome", 160),
        (&form.phone, "telefone", 40),
        (&form.city, "cidade", 120),
        (&form.specialty, "especialidade", 160),
        (&form.notes, "observações", 4_000),
    ])?;
    if form.experience_years < 0 {
        return Err(AppError::Validation(
            "Os anos de experiência não podem ser negativos.".to_string(),
        ));
    }
    choice(
        &form.status,
        &["Disponível", "Em processo", "Contratado", "Inativo"],
    )
}

fn validate_employer(form: &EmployerForm) -> Result<(), AppError> {
    required(&[
        &form.company_name,
        &form.contact_name,
        &form.email,
        &form.phone,
        &form.city,
        &form.industry,
    ])?;
    validate_email(&form.email)?;
    validate_text_limits(&[
        (&form.company_name, "empresa", 180),
        (&form.contact_name, "contato", 160),
        (&form.phone, "telefone", 40),
        (&form.city, "cidade", 120),
        (&form.industry, "segmento", 120),
        (&form.cnpj, "CNPJ", 32),
        (&form.notes, "observações", 4_000),
    ])
}

fn validate_job(form: &JobForm) -> Result<(), AppError> {
    if form.employer_id <= 0 {
        return Err(AppError::Validation(
            "Selecione uma empresa válida para a vaga.".to_string(),
        ));
    }
    required(&[
        &form.title,
        &form.location,
        &form.contract_type,
        &form.salary_range,
        &form.description,
    ])?;
    validate_text_limits(&[
        (&form.title, "título da vaga", 180),
        (&form.location, "localidade", 160),
        (&form.contract_type, "tipo de contrato", 80),
        (&form.salary_range, "faixa salarial", 100),
        (&form.description, "descrição", 8_000),
    ])?;
    choice(
        &form.status,
        &["Aberta", "Pausada", "Preenchida", "Cancelada"],
    )
}

fn validate_application(form: &ApplicationForm) -> Result<(), AppError> {
    if form.candidate_id <= 0 || form.job_id <= 0 {
        return Err(AppError::Validation(
            "Selecione um candidato e uma vaga válidos.".to_string(),
        ));
    }
    limited(&form.notes, "observações", 4_000)?;
    choice(
        &form.stage,
        &["Triagem", "Entrevista", "Proposta", "Contratado", "Recusado"],
    )
}

fn validate_interview(form: &InterviewForm) -> Result<(), AppError> {
    if form.application_id <= 0 {
        return Err(AppError::Validation(
            "Selecione um processo seletivo válido.".to_string(),
        ));
    }
    required(&[
        &form.scheduled_at,
        &form.interview_type,
        &form.interviewer,
    ])?;
    if !form.scheduled_at.contains('T') || form.scheduled_at.len() > 32 {
        return Err(AppError::Validation(
            "Informe uma data e horário de entrevista válidos.".to_string(),
        ));
    }
    validate_text_limits(&[
        (&form.interview_type, "formato", 100),
        (&form.interviewer, "entrevistador(a)", 160),
        (&form.notes, "observações", 4_000),
    ])?;
    choice(&form.status, &["Agendada", "Realizada", "Cancelada"])
}

fn validate_task(form: &RecruitmentTaskForm) -> Result<(), AppError> {
    if form.application_id <= 0 {
        return Err(AppError::Validation(
            "Selecione um processo seletivo válido para a tarefa.".to_string(),
        ));
    }
    required(&[&form.title, &form.due_date, &form.owner])?;
    if !is_valid_date(&form.due_date) {
        return Err(AppError::Validation(
            "Informe uma data de prazo válida.".to_string(),
        ));
    }
    validate_text_limits(&[
        (&form.title, "tarefa", 220),
        (&form.owner, "responsável", 160),
        (&form.notes, "observações", 4_000),
    ])?;
    choice(&form.priority, &["Baixa", "Média", "Alta"])?;
    choice(
        &form.status,
        &["Pendente", "Em andamento", "Concluída", "Cancelada"],
    )
}

fn is_valid_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
}

async fn ensure_entity(pool: &SqlitePool, entity: &str, id: i64) -> Result<(), AppError> {
    if id <= 0 {
        return Err(AppError::Validation("Registro inválido.".to_string()));
    }
    let statement = match entity {
        "candidate" => "SELECT EXISTS(SELECT 1 FROM candidates WHERE id = ?)",
        "employer" => "SELECT EXISTS(SELECT 1 FROM employers WHERE id = ?)",
        "job" => "SELECT EXISTS(SELECT 1 FROM jobs WHERE id = ?)",
        "application" => "SELECT EXISTS(SELECT 1 FROM applications WHERE id = ?)",
        "interview" => "SELECT EXISTS(SELECT 1 FROM interviews WHERE id = ?)",
        "task" => "SELECT EXISTS(SELECT 1 FROM recruitment_tasks WHERE id = ?)",
        _ => return Err(AppError::Validation("Tipo de registro inválido.".to_string())),
    };
    let exists: i64 = sqlx::query_scalar(statement).bind(id).fetch_one(pool).await?;
    if exists == 1 {
        Ok(())
    } else {
        Err(AppError::Validation(
            "O registro relacionado não foi encontrado.".to_string(),
        ))
    }
}

fn esc(value: &str) -> String {
    value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('\"', "&quot;").replace('\'', "&#x27;")
}

fn clean(value: &str) -> String { value.trim().to_string() }
fn nullable(value: &str) -> Option<String> { let v = clean(value); (!v.is_empty()).then_some(v) }
fn options(values: &[&str], selected: &str) -> String {
    values.iter().map(|value| format!("<option value=\"{}\" {}>{}</option>", esc(value), if *value == selected {"selected"} else {""}, esc(value))).collect()
}
fn badge(value: &str) -> String { format!("<span class=\"badge\">{}</span>", esc(value)) }
fn delete_form(action: &str) -> String { format!("<form class=\"delete-form\" method=\"post\" action=\"{action}\"><button type=\"submit\">Excluir</button></form>") }

async fn add_application_event(
    connection: &mut SqliteConnection,
    application_id: i64,
    stage: &str,
    event_type: &str,
    details: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO application_events (application_id, stage, event_type, details) VALUES (?, ?, ?, ?)",
    )
    .bind(application_id)
    .bind(stage)
    .bind(event_type)
    .bind(details)
    .execute(connection)
    .await?;
    Ok(())
}

async fn seed_demo_data(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT OR IGNORE INTO employers (company_name, contact_name, email, phone, city, industry, cnpj, notes) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
        .bind("Inova Tecnologia").bind("Marina Costa").bind("contato@inovatecnologia.demo").bind("(11) 3333-1000").bind("São Paulo, SP").bind("Tecnologia").bind("12.345.678/0001-90").bind("Cliente demonstrativo com vagas de tecnologia.").execute(pool).await?;
    sqlx::query("INSERT OR IGNORE INTO employers (company_name, contact_name, email, phone, city, industry, cnpj, notes) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
        .bind("Grupo Horizonte").bind("Rafael Lima").bind("rh@grupohorizonte.demo").bind("(21) 3222-2000").bind("Rio de Janeiro, RJ").bind("Serviços").bind("98.765.432/0001-10").bind("Cliente demonstrativo para posições comerciais.").execute(pool).await?;
    let inova: i64 = sqlx::query_scalar("SELECT id FROM employers WHERE email = ?").bind("contato@inovatecnologia.demo").fetch_one(pool).await?;
    let horizonte: i64 = sqlx::query_scalar("SELECT id FROM employers WHERE email = ?").bind("rh@grupohorizonte.demo").fetch_one(pool).await?;
    sqlx::query("INSERT OR IGNORE INTO candidates (full_name, email, phone, city, specialty, experience_years, status, notes) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
        .bind("Ana Beatriz Souza").bind("ana.souza@talentos.demo").bind("(11) 98888-1234").bind("São Paulo, SP").bind("Desenvolvedora Full Stack").bind(5).bind("Em processo").bind("Experiência com Rust, TypeScript e produtos SaaS.").execute(pool).await?;
    sqlx::query("INSERT OR IGNORE INTO candidates (full_name, email, phone, city, specialty, experience_years, status, notes) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
        .bind("Carlos Eduardo Mendes").bind("carlos.mendes@talentos.demo").bind("(21) 97777-4567").bind("Rio de Janeiro, RJ").bind("Executivo de Vendas").bind(7).bind("Disponível").bind("Carteira B2B e experiência em CRM.").execute(pool).await?;
    let ana: i64 = sqlx::query_scalar("SELECT id FROM candidates WHERE email = ?").bind("ana.souza@talentos.demo").fetch_one(pool).await?;
    let carlos: i64 = sqlx::query_scalar("SELECT id FROM candidates WHERE email = ?").bind("carlos.mendes@talentos.demo").fetch_one(pool).await?;
    sqlx::query("INSERT OR IGNORE INTO jobs (employer_id, title, location, contract_type, salary_range, status, description) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(inova).bind("Desenvolvedor(a) Rust").bind("Híbrido — São Paulo, SP").bind("CLT").bind("R$ 9.000 a R$ 12.000").bind("Aberta").bind("Desenvolvimento de serviços de alta performance e integrações.").execute(pool).await?;
    sqlx::query("INSERT OR IGNORE INTO jobs (employer_id, title, location, contract_type, salary_range, status, description) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(horizonte).bind("Executivo(a) Comercial").bind("Rio de Janeiro, RJ").bind("CLT").bind("R$ 5.000 + variável").bind("Aberta").bind("Prospecção e gestão de contas corporativas.").execute(pool).await?;
    let rust_job: i64 = sqlx::query_scalar("SELECT id FROM jobs WHERE employer_id = ? AND title = ?").bind(inova).bind("Desenvolvedor(a) Rust").fetch_one(pool).await?;
    let sales_job: i64 = sqlx::query_scalar("SELECT id FROM jobs WHERE employer_id = ? AND title = ?").bind(horizonte).bind("Executivo(a) Comercial").fetch_one(pool).await?;
    sqlx::query("INSERT OR IGNORE INTO applications (candidate_id, job_id, stage, notes) VALUES (?, ?, ?, ?)")
        .bind(ana).bind(rust_job).bind("Entrevista").bind("Perfil técnico validado pela recrutadora.").execute(pool).await?;
    sqlx::query("INSERT OR IGNORE INTO applications (candidate_id, job_id, stage, notes) VALUES (?, ?, ?, ?)")
        .bind(carlos).bind(sales_job).bind("Triagem").bind("Aguardando retorno sobre disponibilidade.").execute(pool).await?;
    let ana_application: i64 = sqlx::query_scalar("SELECT id FROM applications WHERE candidate_id = ? AND job_id = ?").bind(ana).bind(rust_job).fetch_one(pool).await?;
    let carlos_application: i64 = sqlx::query_scalar("SELECT id FROM applications WHERE candidate_id = ? AND job_id = ?").bind(carlos).bind(sales_job).fetch_one(pool).await?;
    sqlx::query(
        "INSERT INTO application_events (application_id, stage, event_type, details)
         SELECT id, stage, 'Criado', 'Processo demonstrativo criado.'
         FROM applications
         WHERE id = ? AND NOT EXISTS (
             SELECT 1 FROM application_events
             WHERE application_id = ? AND event_type = 'Criado'
         )",
    )
    .bind(ana_application)
    .bind(ana_application)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO application_events (application_id, stage, event_type, details)
         SELECT id, stage, 'Criado', 'Processo demonstrativo criado.'
         FROM applications
         WHERE id = ? AND NOT EXISTS (
             SELECT 1 FROM application_events
             WHERE application_id = ? AND event_type = 'Criado'
         )",
    )
    .bind(carlos_application)
    .bind(carlos_application)
    .execute(pool)
    .await?;
    sqlx::query("INSERT OR IGNORE INTO interviews (application_id, scheduled_at, interview_type, interviewer, status, notes) VALUES (?, ?, ?, ?, ?, ?)")
        .bind(ana_application).bind("2025-01-15T14:30").bind("Entrevista online").bind("Marina Costa").bind("Agendada").bind("Enviar convite de videochamada antes da reunião.").execute(pool).await?;
    sqlx::query(
        "INSERT INTO recruitment_tasks (application_id, title, due_date, owner, priority, status, notes)
         SELECT ?, ?, ?, ?, ?, ?, ?
         WHERE NOT EXISTS (
             SELECT 1 FROM recruitment_tasks WHERE application_id = ? AND title = ?
         )",
    )
    .bind(ana_application)
    .bind("Confirmar presença na entrevista")
    .bind("2025-01-14")
    .bind("Marina Costa")
    .bind("Alta")
    .bind("Pendente")
    .bind("Confirmar o recebimento do convite e a disponibilidade da candidata.")
    .bind(ana_application)
    .bind("Confirmar presença na entrevista")
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO recruitment_tasks (application_id, title, due_date, owner, priority, status, notes)
         SELECT ?, ?, ?, ?, ?, ?, ?
         WHERE NOT EXISTS (
             SELECT 1 FROM recruitment_tasks WHERE application_id = ? AND title = ?
         )",
    )
    .bind(carlos_application)
    .bind("Retornar sobre disponibilidade")
    .bind("2025-01-13")
    .bind("Rafael Lima")
    .bind("Média")
    .bind("Em andamento")
    .bind("Registrar a data possível para a primeira conversa com o cliente.")
    .bind(carlos_application)
    .bind("Retornar sobre disponibilidade")
    .execute(pool)
    .await?;
    Ok(())
}

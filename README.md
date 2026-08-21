# TalentFlow — Agência de Empregos

Aplicação web em Rust para a operação diária de uma agência de empregos. Ela concentra os cadastros de empresas e candidatos, vagas, processos seletivos e entrevistas em uma interface responsiva em português.

## Funcionalidades

- Painel com indicadores de candidatos, vagas abertas, processos em andamento e entrevistas.
- Cadastro, edição e exclusão de **candidatos**, incluindo experiência, especialidade e disponibilidade.
- Cadastro, edição e exclusão de **empresas** e seus contatos.
- Cadastro, edição e exclusão de **vagas**, associadas obrigatoriamente a uma empresa.
- Criação e acompanhamento de **processos seletivos**, com etapas de triagem a contratação.
- Histórico auditável de cada mudança de etapa do processo seletivo.
- Agenda de **entrevistas** e atualização de sua situação.
- Gestão de **tarefas de recrutamento** com prazo, responsável, prioridade, situação e vínculo obrigatório com o processo seletivo.
- Página de **relatórios** com funil por etapa, disponibilidade de talentos, contratações, conversão e tarefas concluídas.
- Integridade referencial no banco: exclusões em cascata preservam a consistência dos processos relacionados.
- Auditoria centralizada: `created_at` é preenchido pelo banco e `updated_at` é atualizado por gatilhos SQLite.
- Validações no servidor para campos obrigatórios, tamanho de dados, e-mail, status e relacionamentos.
- Endpoint de disponibilidade `GET /health`, que retorna `204` apenas quando a conexão com o banco está operacional.

## Stack

- Rust 2021
- Axum (servidor HTTP e rotas)
- SQLx + SQLite (persistência e migrações)
- HTML/CSS renderizado no servidor, sem dependência de frontend externo

## Inicialização

É necessário ter o toolchain estável do Rust instalado.

```bash
cargo run
```

Abra [http://localhost:3000](http://localhost:3000). A rota `/` é o painel principal e contém navegação para todos os módulos.

Na primeira inicialização, o arquivo SQLite `agencia_empregos.db` é criado automaticamente, as migrações em `migrations/` são aplicadas e uma massa demonstrativa idempotente é inserida: duas empresas, dois candidatos, duas vagas, dois processos, uma entrevista e duas tarefas de acompanhamento.

> Ao usar um caminho em subdiretório para `DATABASE_URL`, crie o diretório pai antes de iniciar a aplicação. O SQLite cria o arquivo do banco, mas não cria diretórios intermediários.

## Configuração

As configurações abaixo são opcionais:

| Variável | Padrão | Descrição |
| --- | --- | --- |
| `DATABASE_URL` | `sqlite:agencia_empregos.db` | URL/caminho do banco SQLite. O arquivo é criado se não existir. |
| `HOST` | `0.0.0.0` | Interface HTTP. |
| `PORT` | `3000` | Porta HTTP. |

Exemplo:

```bash
DATABASE_URL=sqlite:data/agencia.db PORT=8080 cargo run
```

## Modelo de dados e consistência

`employers`, `candidates`, `jobs`, `applications`, `interviews`, `application_events` e `recruitment_tasks` são criadas pelas migrações versionadas. E-mails de empresas e candidatos são únicos; uma candidatura só pode existir uma vez para o mesmo candidato e vaga; os valores de status, etapas e prioridades, assim como o formato do prazo da tarefa, são protegidos por `CHECK`; relações obrigatórias possuem chaves estrangeiras ativas em todas as conexões SQLite. Toda tarefa pertence a um processo e é removida automaticamente se o processo for removido. Alterações de etapa são gravadas junto com o processo em uma transação, mantendo o histórico consistente mesmo em caso de falha.

Os dados de demonstração são criados no bootstrap por comandos `INSERT OR IGNORE`, portanto reiniciar a aplicação não duplica a massa e o banco vazio inicia sem intervenção manual.

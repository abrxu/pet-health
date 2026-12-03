mod audio;
mod names;

use std::{env, time::Duration};

use anyhow::{Context, Result};
use sqlx::{PgPool, postgres::PgPoolOptions};
use uuid::Uuid;

use audio::Backend;

#[derive(sqlx::FromRow)]
struct Job {
    consultation_id: Uuid,
    attempts: i32,
}

async fn claim(db: &PgPool, lease: Uuid) -> sqlx::Result<Option<Job>> {
    sqlx::query_as(
        "WITH candidate AS (
            SELECT consultation_id FROM transcription_jobs
            WHERE state = 'queued' OR (state = 'processing' AND lease_until < now())
            ORDER BY updated_at LIMIT 1 FOR UPDATE SKIP LOCKED
         )
         UPDATE transcription_jobs j SET state = 'processing', lease_until = now() + interval '3 minutes',
            lease_token = $1, attempts = j.attempts + 1, updated_at = now()
         FROM candidate WHERE j.consultation_id = candidate.consultation_id
         RETURNING j.consultation_id, j.attempts"
    ).bind(lease).fetch_optional(db).await
}

async fn renew(db: &PgPool, id: Uuid, lease: Uuid) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE transcription_jobs SET lease_until = now() + interval '3 minutes'
         WHERE consultation_id = $1 AND lease_token = $2 AND lease_until > now()",
    )
    .bind(id)
    .bind(lease)
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

async fn finish(db: &PgPool, id: Uuid, lease: Uuid, result: Result<String>) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query("SELECT id FROM consultations WHERE id = $1 FOR UPDATE")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let updated = sqlx::query(
        "UPDATE transcription_jobs SET state = $3, lease_token = NULL, lease_until = NULL, updated_at = now()
         WHERE consultation_id = $1 AND lease_token = $2 AND lease_until > now()"
    ).bind(id).bind(lease).bind(if result.is_ok() { "ready" } else { "failed" }).execute(&mut *tx).await?;

    if updated.rows_affected() == 1 {
        match result {
            Ok(text) => {
                let suggestion = names::suggest(&text);
                sqlx::query(
                    "UPDATE consultations SET original_text = $2, suggested_name = $3
                     WHERE id = $1 AND reviewed_text IS NULL",
                )
                .bind(id)
                .bind(text)
                .bind(suggestion)
                .execute(&mut *tx)
                .await?;
            }
            Err(_) => {
                eprintln!("Transcrição falhou. O áudio permanece disponível para nova tentativa.")
            }
        }
    }
    tx.commit().await
}

async fn process(db: &PgPool, backend: &Backend, job: Job, lease: Uuid) -> sqlx::Result<()> {
    let id = job.consultation_id;
    let processing = async {
        let (mime, payload): (String, Vec<u8>) = sqlx::query_as(
            "SELECT mime, payload FROM consultation_audio WHERE consultation_id = $1",
        )
        .bind(id)
        .fetch_one(db)
        .await?;
        backend.transcribe(&mime, payload, job.attempts).await
    };
    tokio::pin!(processing);
    loop {
        tokio::select! {
            result = &mut processing => return finish(db, id, lease, result).await,
            _ = tokio::time::sleep(Duration::from_secs(20)) => {
                if !renew(db, id, lease).await? {
                    return Ok(());
                }
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();
    let backend = Backend::from_env()?;
    let db = PgPoolOptions::new()
        .max_connections(4)
        .connect(&env::var("DATABASE_URL").context("Defina DATABASE_URL")?)
        .await?;
    sqlx::migrate!("../../migrations").run(&db).await?;
    println!("Worker de transcrição ativo");
    let shutdown = tokio::signal::ctrl_c();
    tokio::pin!(shutdown);
    loop {
        let tick = async {
            let lease = Uuid::new_v4();
            if let Some(job) = claim(&db, lease).await? {
                process(&db, &backend, job, lease).await?;
            } else {
                tokio::time::sleep(Duration::from_millis(350)).await;
            }
            Ok::<_, sqlx::Error>(())
        };
        tokio::select! {
            _ = &mut shutdown => return Ok(()),
            result = tick => if result.is_err() {
                eprintln!("Worker aguardando o banco de dados");
                tokio::time::sleep(Duration::from_secs(2)).await;
            },
        }
    }
}

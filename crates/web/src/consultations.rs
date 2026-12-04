use axum::{
    Json,
    body::Bytes,
    extract::{FromRequest, Path, Request, State},
    http::{HeaderMap, StatusCode, header},
};
use chrono::{DateTime, Utc};
use pethealth_common::{
    Consent, Consultation, ConsultationSummary, Created, MAX_TRANSCRIPT, NOTICE_VERSION, Recipient,
    Review, Status, audio_format,
};
use sqlx::{PgPool, Postgres, Transaction};
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::{
    ApiError, ApiResult, AppState,
    auth::{digest, session, token},
};

pub fn parse_id(id: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(id).map_err(|_| ApiError::missing())
}

async fn lock(tx: &mut Transaction<'_, Postgres>, id: Uuid, clinic: Uuid) -> ApiResult<()> {
    sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM consultations WHERE id = $1 AND clinic_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(clinic)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(ApiError::missing)?;
    Ok(())
}

const STATUS_SQL: &str = "CASE
    WHEN NOT c.consent THEN 'refused'
    WHEN s.revision = c.revision THEN 'shared'
    WHEN c.reviewed_text IS NOT NULL THEN 'reviewed'
    WHEN j.state IS NOT NULL THEN j.state
    WHEN a.consultation_id IS NOT NULL THEN 'uploaded'
    ELSE 'awaiting_audio'
END";

const STATUS_JOINS: &str = "
    LEFT JOIN consultation_audio a ON a.consultation_id = c.id
    LEFT JOIN transcription_jobs j ON j.consultation_id = c.id
    LEFT JOIN LATERAL (
        SELECT max(revision) AS revision FROM consultation_shares WHERE consultation_id = c.id
    ) s ON true";

fn status(value: &str) -> ApiResult<Status> {
    Ok(match value {
        "refused" => Status::Refused,
        "awaiting_audio" => Status::AwaitingAudio,
        "uploaded" => Status::Uploaded,
        "queued" => Status::Queued,
        "processing" => Status::Processing,
        "failed" => Status::Failed,
        "ready" => Status::Ready,
        "reviewed" => Status::Reviewed,
        "shared" => Status::Shared,
        _ => return Err(ApiError::internal()),
    })
}

#[derive(sqlx::FromRow)]
struct DetailRow {
    consent_at: DateTime<Utc>,
    pet_name: Option<String>,
    suggested_name: Option<String>,
    original_text: Option<String>,
    reviewed_text: Option<String>,
    revision: i32,
    status: String,
}

async fn load_detail(db: &PgPool, id: Uuid, clinic: Uuid) -> ApiResult<Consultation> {
    let row = sqlx::query_as::<_, DetailRow>(&format!(
        "SELECT c.consent_at, c.pet_name, c.suggested_name, c.original_text, c.reviewed_text, c.revision,
         {STATUS_SQL} AS status FROM consultations c {STATUS_JOINS} WHERE c.id = $1 AND c.clinic_id = $2"
    )).bind(id).bind(clinic).fetch_optional(db).await?.ok_or_else(ApiError::missing)?;
    let shared_with = sqlx::query_as::<_, (Uuid, String, String)>(
        "SELECT u.id, u.name, u.email FROM consultation_shares s JOIN users u ON u.id = s.tutor_id
         WHERE s.consultation_id = $1 AND s.clinic_id = $2 AND s.revision = $3 ORDER BY u.name",
    )
    .bind(id)
    .bind(clinic)
    .bind(row.revision)
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|(id, name, email)| Recipient {
        id: id.to_string(),
        name,
        email,
    })
    .collect();
    Ok(Consultation {
        id: id.to_string(),
        status: status(&row.status)?,
        consent_at: row.consent_at.to_rfc3339(),
        pet_name: row.pet_name,
        suggested_name: row.suggested_name,
        original_text: row.original_text,
        reviewed_text: row.reviewed_text,
        revision: row.revision,
        shared_with,
    })
}

pub async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<ConsultationSummary>>> {
    let clinic = session(&state, &headers).await?.clinic()?;
    let rows = sqlx::query_as::<_, (Uuid, String, DateTime<Utc>, Option<String>)>(&format!(
        "SELECT c.id, {STATUS_SQL}, c.consent_at, c.pet_name FROM consultations c {STATUS_JOINS}
         WHERE c.clinic_id = $1 ORDER BY c.consent_at DESC LIMIT 100"
    ))
    .bind(clinic)
    .fetch_all(&state.db)
    .await?;
    let items: ApiResult<Vec<_>> = rows
        .into_iter()
        .map(|(id, label, consent_at, pet_name)| {
            Ok(ConsultationSummary {
                id: id.to_string(),
                status: status(&label)?,
                consent_at: consent_at.to_rfc3339(),
                pet_name,
            })
        })
        .collect();
    Ok(Json(items?))
}

pub async fn detail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Consultation>> {
    let clinic = session(&state, &headers).await?.clinic()?;
    Ok(Json(load_detail(&state.db, id, clinic).await?))
}

fn upload_url(id: Uuid, token: &str) -> String {
    format!("/api/consultations/{id}/audio/{token}")
}

pub async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Consent>,
) -> ApiResult<(StatusCode, Json<Created>)> {
    let auth = session(&state, &headers).await?;
    let clinic = auth.clinic()?;
    if input.notice_version != NOTICE_VERSION {
        return Err(ApiError::bad(
            "Reabra a tela para ler a versão atual do aviso.",
        ));
    }
    let id = Uuid::new_v4();
    let token = input.authorized.then(token);
    sqlx::query(
        "INSERT INTO consultations (id, clinic_id, author_id, consent, notice_version, upload_hash, upload_expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, CASE WHEN $4 THEN now() + interval '2 hours' END)"
    ).bind(id).bind(clinic).bind(auth.user_id).bind(input.authorized).bind(input.notice_version)
        .bind(token.as_deref().map(digest)).execute(&state.db).await?;
    Ok((
        StatusCode::CREATED,
        Json(Created {
            id: id.to_string(),
            upload_url: token.as_deref().map(|token| upload_url(id, token)),
        }),
    ))
}

pub async fn renew_upload(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Created>> {
    let clinic = session(&state, &headers).await?.clinic()?;
    let mut tx = state.db.begin().await?;
    lock(&mut tx, id, clinic).await?;
    let token = token();
    let result = sqlx::query(
        "UPDATE consultations c SET upload_hash = $3, upload_expires_at = now() + interval '2 hours'
         WHERE c.id = $1 AND c.clinic_id = $2 AND c.consent
         AND NOT EXISTS (SELECT 1 FROM consultation_audio WHERE consultation_id = c.id)"
    ).bind(id).bind(clinic).bind(digest(&token)).execute(&mut *tx).await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::conflict(
            "O envio de áudio está indisponível para este atendimento.",
        ));
    }
    tx.commit().await?;
    Ok(Json(Created {
        id: id.to_string(),
        upload_url: Some(upload_url(id, &token)),
    }))
}

static UPLOAD_SLOTS: Semaphore = Semaphore::const_new(2);

pub async fn upload(
    State(state): State<AppState>,
    Path((id, token)): Path<(Uuid, String)>,
    request: Request,
) -> ApiResult<StatusCode> {
    let headers = request.headers();
    let clinic = session(&state, headers).await?.clinic()?;
    let token_hash = digest(&token);
    let upload_authorized: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM consultations
             WHERE id = $1 AND clinic_id = $2 AND consent AND upload_hash = $3
             AND upload_expires_at > now()
         )",
    )
    .bind(id)
    .bind(clinic)
    .bind(&token_hash)
    .fetch_one(&state.db)
    .await?;
    if !upload_authorized {
        return Err(ApiError::missing());
    }

    let (mime, _) = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(audio_format)
        .ok_or(ApiError(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Formato de áudio incompatível.",
        ))?;
    let _permit = UPLOAD_SLOTS.try_acquire().map_err(|_| {
        ApiError(
            StatusCode::SERVICE_UNAVAILABLE,
            "Há muitos envios em andamento. Tente novamente.",
        )
    })?;
    let body = Bytes::from_request(request, &state).await.map_err(|error| {
        ApiError(error.status(), "Não foi possível ler o áudio enviado.")
    })?;
    if body.is_empty() {
        return Err(ApiError::bad("O arquivo de áudio está vazio."));
    }

    let mut tx = state.db.begin().await?;
    lock(&mut tx, id, clinic).await?;
    let result = sqlx::query(
        "UPDATE consultations SET upload_hash = NULL, upload_expires_at = NULL
         WHERE id = $1 AND clinic_id = $2 AND consent AND upload_hash = $3 AND upload_expires_at > now()"
    ).bind(id).bind(clinic).bind(token_hash).execute(&mut *tx).await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::missing());
    }
    sqlx::query(
        "INSERT INTO consultation_audio (consultation_id, mime, payload) VALUES ($1, $2, $3)",
    )
    .bind(id)
    .bind(mime)
    .bind(body.as_ref())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn transcribe(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let clinic = session(&state, &headers).await?.clinic()?;
    let mut tx = state.db.begin().await?;
    lock(&mut tx, id, clinic).await?;
    let (uploaded, reviewed): (bool, bool) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM consultation_audio WHERE consultation_id = c.id), c.reviewed_text IS NOT NULL
         FROM consultations c WHERE c.id = $1"
    ).bind(id).fetch_one(&mut *tx).await?;
    if !uploaded || reviewed {
        return Err(ApiError::conflict(
            "É preciso ter um áudio enviado e uma transcrição ainda sem revisão.",
        ));
    }
    sqlx::query(
        "INSERT INTO transcription_jobs (consultation_id) VALUES ($1)
         ON CONFLICT (consultation_id) DO UPDATE SET state = 'queued', updated_at = now()
         WHERE transcription_jobs.state = 'failed'",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::ACCEPTED)
}

pub async fn review(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<Review>,
) -> ApiResult<Json<Consultation>> {
    let clinic = session(&state, &headers).await?.clinic()?;
    let pet = input.pet_name.trim();
    let text = input.reviewed_text.trim();
    if pet.is_empty() || pet.chars().count() > 80 || pet.chars().any(char::is_control) {
        return Err(ApiError::bad(
            "Confirme o nome do pet com até 80 caracteres.",
        ));
    }
    if text.is_empty() || text.len() > MAX_TRANSCRIPT || text.contains('\0') {
        return Err(ApiError::bad(
            "Preencha a transcrição revisada com um texto válido.",
        ));
    }
    let mut tx = state.db.begin().await?;
    lock(&mut tx, id, clinic).await?;
    let result = sqlx::query(
        "UPDATE consultations SET pet_name = $3, reviewed_text = $4, revision = revision + 1
         WHERE id = $1 AND clinic_id = $2 AND revision = $5 AND original_text IS NOT NULL",
    )
    .bind(id)
    .bind(clinic)
    .bind(pet)
    .bind(text)
    .bind(input.revision)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::conflict(
            "A versão mudou ou ainda não está pronta. Reabra o atendimento.",
        ));
    }
    tx.commit().await?;
    Ok(Json(load_detail(&state.db, id, clinic).await?))
}

#[cfg(test)]
mod tests {
    use axum::{body::Body, extract::DefaultBodyLimit};
    use sqlx::postgres::PgPoolOptions;

    use super::*;

    fn oversized_upload() -> Request {
        let mut request = Request::new(Body::from("audio"));
        DefaultBodyLimit::max(1).apply(&mut request);
        request
    }

    #[tokio::test]
    async fn unauthenticated_upload_is_rejected_before_body_limit() {
        let state = AppState {
            db: PgPoolOptions::new()
                .connect_lazy("postgres://localhost/pethealth")
                .unwrap(),
            origin: "http://localhost:3000".into(),
            secure_cookie: false,
            demo: false,
        };
        let body_error = Bytes::from_request(oversized_upload(), &state)
            .await
            .unwrap_err();
        assert_eq!(body_error.status(), StatusCode::PAYLOAD_TOO_LARGE);

        let upload_error = upload(
            State(state),
            Path((Uuid::nil(), String::new())),
            oversized_upload(),
        )
        .await
        .unwrap_err();
        assert_eq!(upload_error.0, StatusCode::UNAUTHORIZED);
    }
}

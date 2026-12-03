use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use chrono::{DateTime, Utc};
use pethealth_common::{
    HistoryItem, Invite, Pet, Recipient, Redeemed, ShareRequest, Shared, SharedConsultation,
};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::{
    ApiError, ApiResult, AppState,
    auth::{digest, session, token},
    consultations::parse_id,
};

pub async fn recipients(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<Recipient>>> {
    let clinic = session(&state, &headers).await?.clinic()?;
    let rows = sqlx::query_as::<_, (Uuid, String, String)>(
        "SELECT u.id, u.name, u.email FROM clinic_tutors ct JOIN users u ON u.id = ct.tutor_id
         WHERE ct.clinic_id = $1 AND u.role = 'tutor' ORDER BY u.name",
    )
    .bind(clinic)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(id, name, email)| Recipient {
                id: id.to_string(),
                name,
                email,
            })
            .collect(),
    ))
}

pub async fn pets(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(tutor): Path<Uuid>,
) -> ApiResult<Json<Vec<Pet>>> {
    let clinic = session(&state, &headers).await?.clinic()?;
    let rows = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT id, name FROM pets WHERE clinic_id = $1 AND tutor_id = $2 ORDER BY name, id",
    )
    .bind(clinic)
    .bind(tutor)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(id, name)| Pet {
                id: id.to_string(),
                name,
            })
            .collect(),
    ))
}

async fn get_pet(
    tx: &mut Transaction<'_, Postgres>,
    clinic: Uuid,
    tutor: Uuid,
    consultation: Uuid,
    chosen_pet: Option<Uuid>,
    name: &str,
) -> ApiResult<Uuid> {
    if let Some(id) = chosen_pet {
        return sqlx::query_scalar(
            "SELECT id FROM pets WHERE id = $1 AND clinic_id = $2 AND tutor_id = $3 AND lower(name) = lower($4)",
        )
        .bind(id)
        .bind(clinic)
        .bind(tutor)
        .bind(name)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(ApiError::missing);
    }

    let existing = sqlx::query_scalar(
        "SELECT pet_id FROM consultation_shares
         WHERE consultation_id = $1 AND clinic_id = $2 AND tutor_id = $3 AND pet_name = $4",
    )
    .bind(consultation)
    .bind(clinic)
    .bind(tutor)
    .bind(name)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some(id) = existing {
        return Ok(id);
    }

    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO pets (id, clinic_id, tutor_id, name) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(clinic)
        .bind(tutor)
        .bind(name)
        .execute(&mut **tx)
        .await?;
    Ok(id)
}

pub async fn share(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<ShareRequest>,
) -> ApiResult<(StatusCode, Json<Shared>)> {
    let clinic = session(&state, &headers).await?.clinic()?;
    let tutor = parse_id(&input.tutor_id)?;
    let chosen_pet = input.pet_id.as_deref().map(parse_id).transpose()?;
    let mut tx = state.db.begin().await?;
    let (name, text, revision) = sqlx::query_as::<_, (Option<String>, Option<String>, i32)>(
        "SELECT pet_name, reviewed_text, revision FROM consultations WHERE id = $1 AND clinic_id = $2 FOR UPDATE"
    ).bind(id).bind(clinic).fetch_optional(&mut *tx).await?.ok_or_else(ApiError::missing)?;
    let Some((name, text)) = name
        .zip(text)
        .filter(|(name, _)| *name == input.pet_name && revision == input.revision)
    else {
        return Err(ApiError::conflict(
            "Confira o nome e salve a versão atual antes de compartilhar.",
        ));
    };
    let linked = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM clinic_tutors t JOIN users u ON u.id = t.tutor_id
         WHERE t.clinic_id = $1 AND t.tutor_id = $2 AND u.role = 'tutor')",
    )
    .bind(clinic)
    .bind(tutor)
    .fetch_one(&mut *tx)
    .await?;
    if !linked {
        return Err(ApiError::missing());
    }

    let pet = get_pet(&mut tx, clinic, tutor, id, chosen_pet, &name).await?;
    let share_id = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO consultation_shares (id, consultation_id, clinic_id, tutor_id, pet_id, pet_name, reviewed_text, revision)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (consultation_id, tutor_id) DO UPDATE
         SET pet_id = EXCLUDED.pet_id, pet_name = EXCLUDED.pet_name, reviewed_text = EXCLUDED.reviewed_text,
             revision = EXCLUDED.revision, shared_at = now()
         RETURNING id"
    ).bind(Uuid::new_v4()).bind(id).bind(clinic).bind(tutor).bind(pet).bind(name).bind(text).bind(revision)
        .fetch_one(&mut *tx).await?;
    let invite = token();
    sqlx::query("INSERT INTO invitations (token_hash, share_id, expires_at) VALUES ($1, $2, now() + interval '48 hours')")
        .bind(digest(&invite)).bind(share_id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(Shared {
            invite_url: format!("{}/convite#{invite}", state.origin),
        }),
    ))
}

#[derive(sqlx::FromRow)]
struct HistoryRow {
    id: Uuid,
    pet_id: Uuid,
    pet_name: String,
    clinic: String,
    shared_at: DateTime<Utc>,
}

impl From<HistoryRow> for HistoryItem {
    fn from(row: HistoryRow) -> Self {
        Self {
            id: row.id.to_string(),
            pet_id: row.pet_id.to_string(),
            pet_name: row.pet_name,
            clinic: row.clinic,
            shared_at: row.shared_at.to_rfc3339(),
        }
    }
}

pub async fn history(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<HistoryItem>>> {
    let tutor = session(&state, &headers).await?.tutor()?;
    let rows = sqlx::query_as::<_, HistoryRow>(
        "SELECT s.id, s.pet_id, s.pet_name, c.name AS clinic, s.shared_at
         FROM consultation_shares s JOIN clinics c ON c.id = s.clinic_id
         WHERE s.tutor_id = $1 ORDER BY s.shared_at DESC",
    )
    .bind(tutor)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

#[derive(sqlx::FromRow)]
struct SharedRow {
    #[sqlx(flatten)]
    summary: HistoryRow,
    reviewed_text: String,
}

pub async fn shared_detail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<SharedConsultation>> {
    let tutor = session(&state, &headers).await?.tutor()?;
    let row = sqlx::query_as::<_, SharedRow>(
        "SELECT s.id, s.pet_id, s.pet_name, c.name AS clinic, s.shared_at, s.reviewed_text
         FROM consultation_shares s JOIN clinics c ON c.id = s.clinic_id
         WHERE s.id = $1 AND s.tutor_id = $2",
    )
    .bind(id)
    .bind(tutor)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(ApiError::missing)?;
    Ok(Json(SharedConsultation {
        summary: row.summary.into(),
        reviewed_text: row.reviewed_text,
    }))
}

pub async fn redeem(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Invite>,
) -> ApiResult<Json<Redeemed>> {
    let tutor = session(&state, &headers).await?.tutor()?;
    if input.token.len() != 64 {
        return Err(ApiError::missing());
    }
    let share_id = sqlx::query_scalar::<_, Uuid>(
        "UPDATE invitations i SET used_at = now() FROM consultation_shares s
         WHERE i.token_hash = $1 AND i.share_id = s.id AND s.tutor_id = $2
           AND i.used_at IS NULL AND i.expires_at > now()
         RETURNING s.id",
    )
    .bind(digest(&input.token))
    .bind(tutor)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(ApiError::missing)?;
    Ok(Json(Redeemed {
        share_id: share_id.to_string(),
    }))
}

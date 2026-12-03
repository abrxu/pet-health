use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng},
};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
};
use pethealth_common::{Account, Clinic, ClinicSelection, Login};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{ApiError, ApiResult, AppState};

const COOKIE: &str = "pethealth_session";

#[derive(sqlx::FromRow)]
pub struct Session {
    pub user_id: Uuid,
    pub active_clinic_id: Option<Uuid>,
    pub role: String,
    name: String,
}

impl Session {
    pub fn clinic(&self) -> ApiResult<Uuid> {
        if self.role != "vet" {
            return Err(ApiError::forbidden());
        }
        self.active_clinic_id.ok_or_else(ApiError::forbidden)
    }

    pub fn tutor(&self) -> ApiResult<Uuid> {
        if self.role != "tutor" {
            return Err(ApiError::forbidden());
        }
        Ok(self.user_id)
    }
}

pub fn token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

pub fn digest(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

fn session_hash(headers: &HeaderMap) -> Option<Vec<u8>> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|entry| entry.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE)
        .map(|(_, value)| digest(value))
}

pub async fn session(state: &AppState, headers: &HeaderMap) -> ApiResult<Session> {
    let token_hash = session_hash(headers).ok_or_else(ApiError::unauthorized)?;
    sqlx::query_as(
        "SELECT u.id AS user_id, u.name, u.role, m.clinic_id AS active_clinic_id
         FROM sessions s JOIN users u ON u.id = s.user_id
         LEFT JOIN clinic_memberships m ON m.user_id = u.id AND m.clinic_id = s.active_clinic_id
         WHERE s.token_hash = $1 AND s.expires_at > now()",
    )
    .bind(token_hash)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(ApiError::unauthorized)
}

async fn profile(db: &PgPool, session: Session) -> ApiResult<Account> {
    let clinics: Vec<Clinic> = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT c.id, c.name FROM clinics c JOIN clinic_memberships m ON c.id = m.clinic_id
         WHERE m.user_id = $1 ORDER BY c.name",
    )
    .bind(session.user_id)
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|(id, name)| Clinic {
        id: id.to_string(),
        name,
    })
    .collect();
    let clinic = session.active_clinic_id.and_then(|id| {
        clinics
            .iter()
            .find(|clinic| clinic.id == id.to_string())
            .cloned()
    });
    Ok(Account {
        name: session.name,
        role: session.role,
        clinic,
        clinics,
    })
}

fn cookie(value: &str, age: u32, secure: bool) -> HeaderMap {
    let mut headers = HeaderMap::new();
    let secure = if secure { "; Secure" } else { "" };
    let value =
        format!("{COOKIE}={value}; Path=/; Max-Age={age}; HttpOnly; SameSite=Strict{secure}");
    headers.insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&value).expect("valid cookie"),
    );
    headers
}

pub async fn account(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Account>> {
    Ok(Json(
        profile(&state.db, session(&state, &headers).await?).await?,
    ))
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Login>,
) -> ApiResult<(HeaderMap, Json<Account>)> {
    if input.email.len() > 254 || input.password.len() > 256 {
        return Err(ApiError::bad("Confira o e-mail e a senha."));
    }

    let row: Option<(Uuid, String, String, String)> =
        sqlx::query_as("SELECT id, name, role, password_hash FROM users WHERE email = $1")
            .bind(input.email.trim().to_lowercase())
            .fetch_optional(&state.db)
            .await?;
    const DUMMY_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$cGV0aGVhbHRoLWR1bW15$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    let hash = row
        .as_ref()
        .map_or(DUMMY_HASH, |row| row.3.as_str())
        .to_owned();
    let password_ok = tokio::task::spawn_blocking(move || {
        PasswordHash::new(&hash).is_ok_and(|hash| {
            Argon2::default()
                .verify_password(input.password.as_bytes(), &hash)
                .is_ok()
        })
    })
    .await
    .map_err(|_| ApiError::internal())?;
    let Some((user_id, name, role, _)) = row.filter(|_| password_ok) else {
        return Err(ApiError(
            StatusCode::UNAUTHORIZED,
            "E-mail ou senha inválidos.",
        ));
    };

    let active_clinic_id = if role == "vet" {
        sqlx::query_scalar::<_, Uuid>(
            "SELECT clinic_id FROM clinic_memberships WHERE user_id = $1 ORDER BY clinic_id LIMIT 1"
        ).bind(user_id).fetch_optional(&state.db).await?
    } else {
        None
    };
    let account = profile(
        &state.db,
        Session {
            user_id,
            name,
            role,
            active_clinic_id,
        },
    )
    .await?;
    let token = token();
    let mut tx = state.db.begin().await?;
    if let Some(previous) = session_hash(&headers) {
        sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
            .bind(previous)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("INSERT INTO sessions VALUES ($1, $2, $3, now() + interval '12 hours')")
        .bind(digest(&token))
        .bind(user_id)
        .bind(active_clinic_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((cookie(&token, 43200, state.secure_cookie), Json(account)))
}

pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<(StatusCode, HeaderMap)> {
    if let Some(hash) = session_hash(&headers) {
        sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
            .bind(hash)
            .execute(&state.db)
            .await?;
    }
    Ok((StatusCode::NO_CONTENT, cookie("", 0, state.secure_cookie)))
}

pub async fn select_clinic(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ClinicSelection>,
) -> ApiResult<Json<Account>> {
    let mut session = session(&state, &headers).await?;
    if session.role != "vet" {
        return Err(ApiError::forbidden());
    }
    let clinic_id = Uuid::parse_str(&input.clinic_id).map_err(|_| ApiError::missing())?;
    let result = sqlx::query(
        "UPDATE sessions SET active_clinic_id = $1 WHERE token_hash = $2 AND user_id = $3
         AND EXISTS (SELECT 1 FROM clinic_memberships WHERE clinic_id = $1 AND user_id = $3)",
    )
    .bind(clinic_id)
    .bind(session_hash(&headers))
    .bind(session.user_id)
    .execute(&state.db)
    .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::missing());
    }
    session.active_clinic_id = Some(clinic_id);
    Ok(Json(profile(&state.db, session).await?))
}

pub async fn seed(db: &PgPool) -> anyhow::Result<()> {
    let mut tx = db.begin().await?;
    let mut clinics = Vec::new();
    for (number, name) in [(1, "Clínica Patas & Afeto"), (2, "Clínica Horizonte")] {
        let id = Uuid::from_u128(number);
        sqlx::query("INSERT INTO clinics (id, name) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(id)
            .bind(name)
            .execute(&mut *tx)
            .await?;
        clinics.push(id);
    }

    for (number, email, name, role, indexes) in [
        (11, "vet@demo.test", "Dra. Marina Costa", "vet", &[0][..]),
        (12, "vet2@demo.test", "Dr. Rafael Dias", "vet", &[1][..]),
        (21, "tutor@demo.test", "Camila Almeida", "tutor", &[0][..]),
        (
            22,
            "tutor2@demo.test",
            "Lucas Martins",
            "tutor",
            &[0, 1][..],
        ),
    ] {
        let id = Uuid::from_u128(number);
        let salt = SaltString::generate(&mut OsRng);
        let hash = Argon2::default()
            .hash_password(b"pethealth-demo", &salt)
            .map_err(|_| anyhow::anyhow!("Falha ao gerar credencial de demonstração"))?
            .to_string();
        sqlx::query("INSERT INTO users (id, email, name, role, password_hash) VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING")
            .bind(id).bind(email).bind(name).bind(role).bind(hash).execute(&mut *tx).await?;
        let membership = if role == "vet" {
            "INSERT INTO clinic_memberships VALUES ($1, $2) ON CONFLICT DO NOTHING"
        } else {
            "INSERT INTO clinic_tutors VALUES ($1, $2) ON CONFLICT DO NOTHING"
        };
        for &index in indexes {
            sqlx::query(membership)
                .bind(clinics[index])
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    println!("Contas de demonstração configuradas");
    Ok(())
}

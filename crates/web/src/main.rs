mod auth;
mod consultations;
mod sharing;

use std::{env, net::SocketAddr, path::PathBuf};

use anyhow::Context;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use pethealth_common::{ApiMessage, Config, UPLOAD_LIMIT};
use sqlx::{PgPool, postgres::PgPoolOptions};
use tower_http::{
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
};

#[derive(Clone)]
struct AppState {
    db: PgPool,
    origin: String,
    secure_cookie: bool,
    demo: bool,
}

type ApiResult<T> = Result<T, ApiError>;

#[derive(Debug)]
struct ApiError(StatusCode, &'static str);

impl ApiError {
    fn bad(message: &'static str) -> Self {
        Self(StatusCode::BAD_REQUEST, message)
    }
    fn unauthorized() -> Self {
        Self(
            StatusCode::UNAUTHORIZED,
            "Entre na sua conta para continuar.",
        )
    }
    fn forbidden() -> Self {
        Self(
            StatusCode::FORBIDDEN,
            "Sua conta não tem acesso a esta área.",
        )
    }
    fn missing() -> Self {
        Self(StatusCode::NOT_FOUND, "Registro não encontrado.")
    }
    fn conflict(message: &'static str) -> Self {
        Self(StatusCode::CONFLICT, message)
    }
    fn internal() -> Self {
        Self(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Ocorreu um erro. Tente novamente.",
        )
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        eprintln!(
            "Falha de banco ({})",
            match error {
                sqlx::Error::Database(_) => "consulta",
                sqlx::Error::PoolTimedOut => "pool",
                _ => "conexão ou dados",
            }
        );
        Self::internal()
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.0,
            Json(ApiMessage {
                error: self.1.into(),
            }),
        )
            .into_response()
    }
}

async fn same_origin(State(state): State<AppState>, request: Request, next: Next) -> Response {
    if !matches!(*request.method(), Method::GET | Method::HEAD)
        && (request.headers().get("x-pethealth-request") != Some(&HeaderValue::from_static("1"))
            || request
                .headers()
                .get(header::ORIGIN)
                .is_some_and(|origin| origin.as_bytes() != state.origin.as_bytes()))
    {
        return ApiError::forbidden().into_response();
    }
    next.run(request).await
}

async fn config(State(state): State<AppState>) -> Json<Config> {
    Json(Config { demo: state.demo })
}

fn app(state: AppState) -> Router {
    let api = Router::new()
        .route("/config", get(config))
        .route(
            "/session",
            get(auth::account).post(auth::login).delete(auth::logout),
        )
        .route("/session/clinic", put(auth::select_clinic))
        .route(
            "/consultations",
            get(consultations::list).post(consultations::create),
        )
        .route(
            "/consultations/{id}",
            get(consultations::detail).patch(consultations::review),
        )
        .route(
            "/consultations/{id}/upload-url",
            post(consultations::renew_upload),
        )
        .route(
            "/consultations/{id}/audio/{token}",
            put(consultations::upload).layer(DefaultBodyLimit::max(UPLOAD_LIMIT)),
        )
        .route(
            "/consultations/{id}/transcribe",
            post(consultations::transcribe),
        )
        .route("/consultations/{id}/shares", post(sharing::share))
        .route("/recipients", get(sharing::recipients))
        .route("/recipients/{id}/pets", get(sharing::pets))
        .route("/tutor/consultations", get(sharing::history))
        .route("/tutor/consultations/{id}", get(sharing::shared_detail))
        .route("/tutor/invitations", post(sharing::redeem))
        .fallback(|| async { ApiError::missing() })
        .route_layer(middleware::from_fn_with_state(state.clone(), same_origin))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .with_state(state.clone());

    let static_dir =
        PathBuf::from(env::var("APP_STATIC_DIR").unwrap_or_else(|_| "crates/web/static".into()));
    let assets_dir = env::var("APP_WASM_DIR").unwrap_or_else(|_| "target/web".into());
    let shell = ServeFile::new(static_dir.join("index.html"));
    let router = Router::new()
        .nest("/api", api.clone())
        .merge(api)
        .route_service("/", shell.clone())
        .route_service("/vet", shell.clone())
        .route_service("/vet/{id}", shell.clone())
        .route_service("/tutor", shell.clone())
        .route_service("/tutor/", shell.clone())
        .route_service("/tutor/atendimentos/{id}", shell.clone())
        .route_service("/convite", shell.clone())
        .route_service("/privacidade", shell)
        .nest_service("/assets", ServeDir::new(static_dir.join("assets")))
        .nest_service("/pkg", ServeDir::new(assets_dir))
        .route_service(
            "/tutor.webmanifest",
            ServeFile::new(static_dir.join("tutor.webmanifest")),
        )
        .route_service("/sw.js", ServeFile::new(static_dir.join("sw.js")));
    let router = if state.demo {
        router
            .route_service(
                "/demo/nome-claro.mp3",
                ServeFile::new("fixtures/nome-claro.mp3"),
            )
            .route_service(
                "/demo/nome-ambiguo.mp3",
                ServeFile::new("fixtures/nome-ambiguo.mp3"),
            )
    } else {
        router
    };

    router
        .layer(SetResponseHeaderLayer::if_not_present(header::CACHE_CONTROL, HeaderValue::from_static("no-cache")))
        .layer(SetResponseHeaderLayer::overriding(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer")))
        .layer(SetResponseHeaderLayer::overriding(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")))
        .layer(SetResponseHeaderLayer::overriding(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(
            "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'"
        )))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let origin = env::var("APP_ORIGIN").unwrap_or_else(|_| "http://localhost:3000".into());
    let secure_cookie =
        env::var("COOKIE_SECURE").map_or(origin.starts_with("https://"), |value| value == "true");
    let demo = env::var("DEMO_MODE").is_ok_and(|value| value == "true");
    let db = PgPoolOptions::new()
        .max_connections(12)
        .connect(&env::var("DATABASE_URL").context("Defina DATABASE_URL")?)
        .await?;
    sqlx::migrate!("../../migrations").run(&db).await?;
    if env::args().nth(1).as_deref() == Some("seed-demo") {
        anyhow::ensure!(
            demo,
            "Defina DEMO_MODE=true para popular o banco de demonstração"
        );
        return auth::seed(&db).await;
    }
    let bind: SocketAddr = env::var("APP_BIND")
        .unwrap_or_else(|_| "127.0.0.1:3000".into())
        .parse()?;
    let listener = tokio::net::TcpListener::bind(bind).await?;
    println!("pethealth.ai disponível em {origin}");
    axum::serve(
        listener,
        app(AppState {
            db,
            origin,
            secure_cookie,
            demo,
        }),
    )
    .with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await?;
    Ok(())
}

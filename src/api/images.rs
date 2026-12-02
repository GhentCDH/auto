use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use serde::Deserialize;

use crate::api::complete_id_of_type;
use crate::models::{
    CreateImage, Image, ImageUsage, ImageWithRelations, PaginationParams, PollStatus, UpdateImage,
    VulnerabilityHit,
};
use crate::service::image;
use crate::{AppState, Result};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/poll", post(poll_all))
        .route("/poll/status", get(poll_status))
        .route("/overview", get(overview))
        .route("/vulnerabilities", get(vulnerabilities))
        .route("/{id}/poll", post(poll_one))
        .route("/{id}", get(get_one).put(update).delete(delete_one))
}

#[utoipa::path(
    get,
    path = "/api/images",
    tag = "images",
    params(
        ("page" = Option<u32>, Query, description = "Page number"),
        ("per_page" = Option<u32>, Query, description = "Items per page (max 100)"),
        ("search" = Option<String>, Query, description = "Search in name, description and source repository"),
    ),
    responses(
        (status = 200, description = "List of images", body = inline(crate::models::PaginatedResponse<Image>)),
        (status = 500, description = "Internal server error")
    )
)]
async fn list(
    State(state): State<AppState>,
    Query(params): Query<PaginationParams>,
) -> Result<impl axum::response::IntoResponse> {
    Ok(Json(image::list(&state.pool, &params).await?))
}

#[utoipa::path(
    get,
    path = "/api/images/{id}",
    tag = "images",
    params(("id" = String, Path, description = "Image ID (prefix or full)")),
    responses(
        (status = 200, description = "Image found", body = ImageWithRelations),
        (status = 404, description = "Image not found"),
        (status = 500, description = "Internal server error")
    )
)]
async fn get_one(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl axum::response::IntoResponse> {
    let id = complete_id_of_type(&state, &id, "image").await?;
    Ok(Json(image::get_with_relations(&state.pool, &id).await?))
}

#[utoipa::path(
    post,
    path = "/api/images",
    tag = "images",
    request_body = CreateImage,
    responses(
        (status = 201, description = "Image created", body = Image),
        (status = 400, description = "Invalid input"),
        (status = 409, description = "An image with this name exists"),
        (status = 500, description = "Internal server error")
    )
)]
async fn create(
    State(state): State<AppState>,
    Json(input): Json<CreateImage>,
) -> Result<impl axum::response::IntoResponse> {
    let result = image::create(&state.pool, input).await?;
    Ok((axum::http::StatusCode::CREATED, Json(result)))
}

#[utoipa::path(
    put,
    path = "/api/images/{id}",
    tag = "images",
    params(("id" = String, Path, description = "Image ID (prefix or full)")),
    request_body = UpdateImage,
    responses(
        (status = 200, description = "Image updated", body = Image),
        (status = 404, description = "Image not found"),
        (status = 400, description = "Invalid input"),
        (status = 500, description = "Internal server error")
    )
)]
async fn update(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<UpdateImage>,
) -> Result<impl axum::response::IntoResponse> {
    let id = complete_id_of_type(&state, &id, "image").await?;
    Ok(Json(image::update(&state.pool, &id, input).await?))
}

#[utoipa::path(
    delete,
    path = "/api/images/{id}",
    tag = "images",
    params(("id" = String, Path, description = "Image ID (prefix or full)")),
    responses(
        (status = 204, description = "Image deleted"),
        (status = 404, description = "Image not found"),
        (status = 500, description = "Internal server error")
    )
)]
async fn delete_one(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl axum::response::IntoResponse> {
    let id = complete_id_of_type(&state, &id, "image").await?;
    image::delete(&state.pool, &id).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

fn tracking_on(state: &AppState) -> Result<()> {
    match state.config.images_enabled {
        true => Ok(()),
        false => Err(crate::Error::ValidationError(
            "image tracking is off on this server (IMAGES_ENABLED)".to_string(),
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/images/poll",
    tag = "images",
    responses(
        (status = 202, description = "Poll of every followed tag started; the status before it", body = PollStatus),
        (status = 400, description = "Image tracking is off")
    )
)]
async fn poll_all(State(state): State<AppState>) -> Result<impl axum::response::IntoResponse> {
    tracking_on(&state)?;
    let before = state.images_poll_state.status();
    let _ = state.images_poll_tx.send(());
    Ok((axum::http::StatusCode::ACCEPTED, Json(before)))
}

#[utoipa::path(
    get,
    path = "/api/images/poll/status",
    tag = "images",
    responses((status = 200, description = "Whether a poll runs, and how many finished", body = PollStatus))
)]
async fn poll_status(State(state): State<AppState>) -> Result<impl axum::response::IntoResponse> {
    Ok(Json(state.images_poll_state.status()))
}

#[utoipa::path(
    post,
    path = "/api/images/{id}/poll",
    tag = "images",
    params(("id" = String, Path, description = "Image ID (prefix or full)")),
    responses(
        (status = 202, description = "Poll of this image's tags started; the status before it", body = PollStatus),
        (status = 400, description = "Image tracking is off"),
        (status = 404, description = "Image not found")
    )
)]
async fn poll_one(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl axum::response::IntoResponse> {
    tracking_on(&state)?;
    let id = complete_id_of_type(&state, &id, "image").await?;
    image::get(&state.pool, &id).await?;
    let before = state.images_poll_state.status();
    tokio::spawn(async move {
        crate::images::poller::run_cycle(&state, Some(&id)).await;
    });
    Ok((axum::http::StatusCode::ACCEPTED, Json(before)))
}

#[derive(Debug, Deserialize, Default)]
pub struct OverviewFilters {
    pub application_id: Option<String>,
    pub service_id: Option<String>,
    pub fixable: Option<bool>,
    pub kev: Option<bool>,
}

#[utoipa::path(
    get,
    path = "/api/images/overview",
    tag = "images",
    params(
        ("application_id" = Option<String>, Query, description = "Only this application (id or prefix)"),
        ("service_id" = Option<String>, Query, description = "Only this service (id or prefix)"),
        ("fixable" = Option<bool>, Query, description = "Only images with a vulnerability that has a fix"),
        ("kev" = Option<bool>, Query, description = "Only images with a known exploited vulnerability"),
    ),
    responses(
        (status = 200, description = "Every application/service image with the state of its build", body = Vec<ImageUsage>),
        (status = 500, description = "Internal server error")
    )
)]
async fn overview(
    State(state): State<AppState>,
    Query(filters): Query<OverviewFilters>,
) -> Result<impl axum::response::IntoResponse> {
    let application_id = match filters.application_id.as_deref() {
        Some(id) => Some(complete_id_of_type(&state, id, "application").await?),
        None => None,
    };
    let service_id = match filters.service_id.as_deref() {
        Some(id) => Some(complete_id_of_type(&state, id, "service").await?),
        None => None,
    };
    Ok(Json(
        image::overview(
            &state.pool,
            application_id.as_deref(),
            service_id.as_deref(),
            filters.fixable.unwrap_or(false),
            filters.kev.unwrap_or(false),
        )
        .await?,
    ))
}

#[derive(Debug, Deserialize, Default)]
pub struct LookupQuery {
    pub id: Option<String>,
    pub package: Option<String>,
}

#[utoipa::path(
    get,
    path = "/api/images/vulnerabilities",
    tag = "images",
    params(
        ("id" = Option<String>, Query, description = "Vulnerability id, e.g. CVE-2026-115560 or GHSA-..."),
        ("package" = Option<String>, Query, description = "Part of a package name, e.g. php or openssl"),
    ),
    responses(
        (status = 200, description = "Per application/service: affected, not affected or not scanned", body = Vec<VulnerabilityHit>),
        (status = 400, description = "Neither id nor package given"),
        (status = 500, description = "Internal server error")
    )
)]
async fn vulnerabilities(
    State(state): State<AppState>,
    Query(query): Query<LookupQuery>,
) -> Result<impl axum::response::IntoResponse> {
    Ok(Json(
        image::lookup(&state.pool, query.id.as_deref(), query.package.as_deref()).await?,
    ))
}

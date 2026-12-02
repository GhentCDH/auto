use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use serde::Deserialize;
use tracing::info;

use crate::api::complete_id_of_type;
use crate::models::{
    CreateService, LinkImage, LinkInfra, PaginationParams, Service, ServiceWithRelations,
    UpdateService,
};
use crate::overview::Overview as _;
use crate::service::service;
use crate::{AppState, Result};

#[derive(Debug, Deserialize, Default)]
pub struct ServiceFilters {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub search: Option<String>,
    pub status: Option<String>,
    pub environment: Option<String>,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(get_one).put(update).delete(delete_one))
        .route("/{id}/overview.md", get(get_overview_md))
        .route("/{id}/sync-outline", post(sync_outline))
        .route(
            "/{id}/infra/{infra_id}",
            post(link_infra).delete(unlink_infra),
        )
        .route(
            "/{id}/images/{image_id}",
            post(link_image).delete(unlink_image),
        )
}

#[utoipa::path(
    get,
    path = "/api/services",
    tag = "services",
    params(
        ("page" = Option<u32>, Query, description = "Page number"),
        ("per_page" = Option<u32>, Query, description = "Items per page (max 100)"),
        ("search" = Option<String>, Query, description = "Search query"),
        ("status" = Option<String>, Query, description = "Filter by status"),
        ("environment" = Option<String>, Query, description = "Filter by environment"),
    ),
    responses(
        (status = 200, description = "List of services", body = inline(crate::models::PaginatedResponse<ServiceWithRelations>)),
        (status = 500, description = "Internal server error")
    )
)]
async fn list(
    State(state): State<AppState>,
    Query(filters): Query<ServiceFilters>,
) -> Result<impl axum::response::IntoResponse> {
    info!("filters.environment: {:?}", filters.status);
    let params = PaginationParams {
        page: filters.page,
        per_page: filters.per_page,
        search: filters.search,
    };
    let result = service::list(
        &state.pool,
        &params,
        filters.status.as_deref(),
        filters.environment.as_deref(),
    )
    .await?;
    Ok(Json(result))
}

#[utoipa::path(
    get,
    path = "/api/services/{id}",
    tag = "services",
    params(
        ("id" = String, Path, description = "Service ID")
    ),
    responses(
        (status = 200, description = "Service found", body = ServiceWithRelations),
        (status = 404, description = "Service not found"),
        (status = 500, description = "Internal server error")
    )
)]
async fn get_one(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl axum::response::IntoResponse> {
    let result = service::get_with_relations(&state.pool, &id).await?;
    Ok(Json(result))
}

#[utoipa::path(
    get,
    path = "/api/services/{id}/overview.md",
    tag = "services",
    params(
        ("id" = String, Path, description = "Service ID")
    ),
    responses(
        (status = 200, description = "Markdown overview", content_type = "text/markdown", body = String),
        (status = 404, description = "Service not found"),
        (status = 500, description = "Internal server error")
    )
)]
async fn get_overview_md(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl axum::response::IntoResponse> {
    let svc = service::get_with_relations(&state.pool, &id).await?;
    let md = svc.body_md(&state);
    Ok(([(axum::http::header::CONTENT_TYPE, "text/markdown")], md))
}

#[utoipa::path(
    post,
    path = "/api/services",
    tag = "services",
    request_body = CreateService,
    responses(
        (status = 201, description = "Service created", body = Service),
        (status = 400, description = "Invalid input"),
        (status = 500, description = "Internal server error")
    )
)]
async fn create(
    State(state): State<AppState>,
    Json(mut input): Json<CreateService>,
) -> Result<impl axum::response::IntoResponse> {
    input.apply_defaults(&state.config.defaults.service);
    let result = service::create(&state.pool, input).await?;
    Ok((axum::http::StatusCode::CREATED, Json(result)))
}

#[utoipa::path(
    put,
    path = "/api/services/{id}",
    tag = "services",
    params(
        ("id" = String, Path, description = "Service ID")
    ),
    request_body = UpdateService,
    responses(
        (status = 200, description = "Service updated", body = Service),
        (status = 404, description = "Service not found"),
        (status = 400, description = "Invalid input"),
        (status = 500, description = "Internal server error")
    )
)]
async fn update(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<UpdateService>,
) -> Result<impl axum::response::IntoResponse> {
    let result = service::update(&state.pool, &id, input).await?;
    Ok(Json(result))
}

#[utoipa::path(
    delete,
    path = "/api/services/{id}",
    tag = "services",
    params(
        ("id" = String, Path, description = "Service ID")
    ),
    responses(
        (status = 204, description = "Service deleted"),
        (status = 404, description = "Service not found"),
        (status = 500, description = "Internal server error")
    )
)]
async fn delete_one(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl axum::response::IntoResponse> {
    service::delete(&state.pool, &id).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

// Relationship handlers

#[utoipa::path(
    post,
    path = "/api/services/{id}/infra/{infra_id}",
    tag = "services",
    params(
        ("id" = String, Path, description = "Service ID"),
        ("infra_id" = String, Path, description = "Infrastructure ID")
    ),
    request_body = LinkInfra,
    responses(
        (status = 204, description = "Infrastructure linked successfully"),
        (status = 404, description = "Service or infrastructure not found"),
        (status = 500, description = "Internal server error")
    )
)]
async fn link_infra(
    State(state): State<AppState>,
    Path((service_id, infra_id)): Path<(String, String)>,
    Json(input): Json<LinkInfra>,
) -> Result<impl axum::response::IntoResponse> {
    service::link_infra(&state.pool, &service_id, &infra_id, input.notes.as_deref()).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

#[utoipa::path(
    delete,
    path = "/api/services/{id}/infra/{infra_id}",
    tag = "services",
    params(
        ("id" = String, Path, description = "Service ID"),
        ("infra_id" = String, Path, description = "Infrastructure ID")
    ),
    responses(
        (status = 204, description = "Infrastructure unlinked successfully"),
        (status = 404, description = "Service or infrastructure not found"),
        (status = 500, description = "Internal server error")
    )
)]
async fn unlink_infra(
    State(state): State<AppState>,
    Path((service_id, infra_id)): Path<(String, String)>,
) -> Result<impl axum::response::IntoResponse> {
    service::unlink_infra(&state.pool, &service_id, &infra_id).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/services/{id}/images/{image_id}",
    tag = "services",
    params(
        ("id" = String, Path, description = "Service ID"),
        ("image_id" = String, Path, description = "Image ID")
    ),
    request_body = LinkImage,
    responses(
        (status = 204, description = "Image linked successfully"),
        (status = 404, description = "Service or image not found"),
        (status = 500, description = "Internal server error")
    )
)]
async fn link_image(
    State(state): State<AppState>,
    Path((service_id, image_id)): Path<(String, String)>,
    Json(input): Json<LinkImage>,
) -> Result<impl axum::response::IntoResponse> {
    let service_id = complete_id_of_type(&state, &service_id, "service").await?;
    let image_id = complete_id_of_type(&state, &image_id, "image").await?;
    crate::service::image::link_service(
        &state.pool,
        &service_id,
        &image_id,
        input.tag.as_deref(),
        input.notes.as_deref(),
    )
    .await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

#[utoipa::path(
    delete,
    path = "/api/services/{id}/images/{image_id}",
    tag = "services",
    params(
        ("id" = String, Path, description = "Service ID"),
        ("image_id" = String, Path, description = "Image ID")
    ),
    responses(
        (status = 204, description = "Image unlinked successfully"),
        (status = 404, description = "Service or image not found"),
        (status = 500, description = "Internal server error")
    )
)]
async fn unlink_image(
    State(state): State<AppState>,
    Path((service_id, image_id)): Path<(String, String)>,
) -> Result<impl axum::response::IntoResponse> {
    let service_id = complete_id_of_type(&state, &service_id, "service").await?;
    let image_id = complete_id_of_type(&state, &image_id, "image").await?;
    crate::service::image::unlink_service(&state.pool, &service_id, &image_id).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/services/{id}/sync-outline",
    tag = "services",
    params(
        ("id" = String, Path, description = "Service ID")
    ),
    responses(
        (status = 200, description = "Overview synced to Outline"),
        (status = 400, description = "Outline not configured or no outline_url set"),
        (status = 404, description = "Service not found"),
        (status = 500, description = "Internal server error")
    )
)]
async fn sync_outline(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl axum::response::IntoResponse> {
    let (Some(outline_url), Some(outline_api_key)) =
        (&state.config.outline_url, &state.config.outline_api_key)
    else {
        return Err(crate::Error::ValidationError(
            "Outline not configured (set OUTLINE_URL and OUTLINE_API_KEY)".to_string(),
        ));
    };

    let svc = service::get_with_relations(&state.pool, &id).await?;

    let entity_outline_url = svc.service.outline_url.as_deref().ok_or_else(|| {
        crate::Error::ValidationError("No Outline document linked to this service".to_string())
    })?;

    let doc_id = crate::outline::OutlineClient::extract_doc_id(entity_outline_url)?;
    let client = crate::outline::OutlineClient::new(outline_url, outline_api_key);

    let doc = client.get_document(&doc_id).await?;
    let new_text = svc.splice_overview(&state, &doc.text);
    client.update_document(&doc_id, &new_text).await?;

    Ok(axum::http::StatusCode::NO_CONTENT)
}

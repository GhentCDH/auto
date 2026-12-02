use utoipa::openapi::security::{ApiKey, ApiKeyValue, SecurityScheme};
use utoipa::{Modify, OpenApi};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Auto API",
        version = "1.0.1",
        description = "Digital assets management system API\n\n**Authentication:** Session-cookie based. Obtain a session via `POST /api/auth/login` (or the OIDC flow); the server sets an `HttpOnly` `auto_session` cookie that authenticates subsequent requests. Public endpoints (login, config, version, health) need no session.",
    ),
    paths(
        // Health endpoints
        crate::api::healthcheck,
        crate::api::version,
        crate::api::config,
        crate::api::resolve_id,

        // Authentication
        crate::api::auth::login,
        crate::api::auth::logout,
        crate::api::auth::me,
        crate::api::auth::set_password,
        crate::api::auth::change_password,
        crate::api::auth::reset_request,
        crate::api::auth::oidc_start,
        crate::api::auth::oidc_callback,
        crate::api::auth::link,
        crate::api::auth::list_tokens,
        crate::api::auth::create_token,
        crate::api::auth::delete_token,
        crate::api::auth::cli_start,
        crate::api::auth::cli_authorize,
        crate::api::auth::cli_exchange,

        // Admin user management
        crate::api::users::list_users,
        crate::api::users::create_user,
        crate::api::users::delete_user,
        crate::api::users::update_role,
        crate::api::users::create_setup_link,
        crate::api::users::revoke_sessions,
        crate::api::users::list_reset_requests,

        // Applications
        crate::api::applications::list,
        crate::api::applications::get_one,
        crate::api::applications::get_overview_md,
        crate::api::applications::create,
        crate::api::applications::update,
        crate::api::applications::delete_one,
        crate::api::applications::link_infra,
        crate::api::applications::unlink_infra,
        crate::api::applications::link_service,
        crate::api::applications::unlink_service,
        crate::api::applications::link_domain,
        crate::api::applications::unlink_domain,
        crate::api::applications::link_person,
        crate::api::applications::unlink_person,
        crate::api::applications::link_share,
        crate::api::applications::unlink_share,
        crate::api::applications::link_stack,
        crate::api::applications::unlink_stack,
        crate::api::applications::link_image,
        crate::api::applications::unlink_image,
        crate::api::applications::sync_outline,

        // Services
        crate::api::services::list,
        crate::api::services::get_one,
        crate::api::services::get_overview_md,
        crate::api::services::create,
        crate::api::services::update,
        crate::api::services::delete_one,
        crate::api::services::link_infra,
        crate::api::services::unlink_infra,
        crate::api::services::link_image,
        crate::api::services::unlink_image,
        crate::api::services::sync_outline,

        // Images
        crate::api::images::list,
        crate::api::images::get_one,
        crate::api::images::create,
        crate::api::images::update,
        crate::api::images::delete_one,
        crate::api::images::poll_all,
        crate::api::images::poll_status,
        crate::api::images::poll_one,
        crate::api::images::overview,
        crate::api::images::vulnerabilities,

        // Infrastructure
        crate::api::infra::list,
        crate::api::infra::get_one,
        crate::api::infra::create,
        crate::api::infra::update,
        crate::api::infra::delete_one,
        crate::api::infra::sync_all,
        crate::api::infra::sync_one,
        crate::api::infra::loads,
        crate::api::infra::load_history,

        // Domains
        crate::api::domains::list,
        crate::api::domains::get_one,
        crate::api::domains::create,
        crate::api::domains::update,
        crate::api::domains::delete_one,
        crate::api::domains::dns_records,
        crate::api::domains::dns_records_all,
        crate::api::domains::sync_all,

        // People
        crate::api::people::list,
        crate::api::people::get_one,
        crate::api::people::create,
        crate::api::people::update,
        crate::api::people::delete_one,

        // Network shares
        crate::api::shares::list,
        crate::api::shares::get_one,
        crate::api::shares::create,
        crate::api::shares::update,
        crate::api::shares::delete_one,

        // Notes
        crate::api::notes::list,
        crate::api::notes::get_one,
        crate::api::notes::create,
        crate::api::notes::update,
        crate::api::notes::delete_one,

        // Stacks
        crate::api::stacks::list,
        crate::api::stacks::get_one,
        crate::api::stacks::create,
        crate::api::stacks::update,
        crate::api::stacks::delete_one,

        // Healthchecks
        crate::api::healthchecks::list,
        crate::api::healthchecks::get_one,
        crate::api::healthchecks::create,
        crate::api::healthchecks::update,
        crate::api::healthchecks::delete_one,
        crate::api::healthchecks::execute,
        crate::api::healthchecks::export_kuma,
        crate::api::healthchecks::kuma_endpoint,
        crate::api::healthchecks::sync_kuma_one,
        crate::api::healthchecks::sync_kuma_all,
        crate::api::healthchecks::status,

        // Dashboard
        crate::api::dashboard::stats,

        // Search
        crate::api::search::global_search,
    ),
    components(
        schemas(
            // Config
            crate::config::PublicConfig,
            crate::config::PublicAuthConfig,
            crate::auth::AuthUser,
            crate::auth::AuthMethod,
            crate::auth::Role,
            crate::api::auth::LoginBody,
            crate::api::auth::SetPasswordBody,
            crate::api::auth::ChangePasswordBody,
            crate::api::auth::ResetRequestBody,
            crate::api::auth::LinkBody,
            crate::models::ApiToken,
            crate::models::CreateApiToken,
            crate::models::CreatedApiToken,
            crate::api::auth::CliStartBody,
            crate::api::auth::CliStartResponse,
            crate::api::auth::CliExchangeBody,
            crate::api::auth::CliExchangeResponse,
            crate::api::users::CreateUserBody,
            crate::api::users::UpdateRoleBody,
            crate::api::users::SetupLink,
            crate::service::user::UserSummary,
            crate::service::user::ResetRequestSummary,
            crate::config::Defaults,
            crate::config::ApplicationDefaults,
            crate::config::ServiceDefaults,
            crate::config::HealthcheckDefaults,
            crate::config::NoteDefaults,
            crate::config::PersonDefaults,
            crate::config::ShareDefaults,
            crate::config::InfraDefaults,
            crate::config::DomainDefaults,
            crate::config::Options,

            // Common models
            crate::models::PaginationParams,
            crate::models::PaginatedResponse<crate::models::Application>,
            crate::models::PaginatedResponse<crate::models::Service>,
            crate::models::PaginatedResponse<crate::models::InfraListItem>,
            crate::models::PaginatedResponse<crate::models::Domain>,
            crate::models::PaginatedResponse<crate::models::Person>,
            crate::models::PaginatedResponse<crate::models::NetworkShare>,
            crate::models::PaginatedResponse<crate::models::Note>,
            crate::models::PaginatedResponse<crate::models::Stack>,
            crate::models::PaginatedResponse<crate::models::Healthcheck>,

            // Applications
            crate::models::Application,
            crate::models::CreateApplication,
            crate::models::UpdateApplication,
            crate::models::ApplicationWithRelations,

            // Services
            crate::models::Service,
            crate::models::CreateService,
            crate::models::UpdateService,
            crate::models::ServiceRelation,
            crate::models::LinkService,
            crate::models::ServiceWithRelations,
            crate::models::ApplicationServiceRelation,

            // Images
            crate::models::Image,
            crate::models::CreateImage,
            crate::models::UpdateImage,
            crate::models::ImageWithRelations,
            crate::models::ImageRelation,
            crate::models::LinkImage,
            crate::models::ImageUser,
            crate::models::ImageVulnerability,
            crate::models::BuildDetail,
            crate::models::BuildRef,
            crate::models::BaseStep,
            crate::models::ImageDependent,
            crate::models::PollStatus,
            crate::models::TagDetail,
            crate::models::ImageUsage,
            crate::models::VulnerabilityHit,

            // Infrastructure
            crate::models::Infra,
            crate::models::CreateInfra,
            crate::models::UpdateInfra,
            crate::models::InfraRelation,
            crate::models::LinkInfra,
            crate::models::InfraWithRelations,
            crate::models::InfraListItem,
            crate::zabbix::Load,
            crate::zabbix::LoadPoint,
            crate::models::InfraHealthcheckRelation,
            crate::models::ApplicationInfraRelation,
            crate::models::ServiceInfraRelation,
            crate::models::InfraIp,
            crate::models::InfraDomainRef,
            crate::models::NewInfraDomain,

            // Domains
            crate::models::Domain,
            crate::models::CreateDomain,
            crate::models::UpdateDomain,
            crate::models::DomainRelation,
            crate::models::LinkDomain,
            crate::models::DomainTarget,
            crate::models::TargetName,
            crate::models::DomainWithRelations,
            crate::models::DomainIp,
            crate::models::InfraPointingDomain,
            crate::models::ApplicationDomainRelation,
            crate::models::DnsRecord,
            crate::models::DnsLookup,
            crate::models::InfraMatch,

            // People
            crate::models::Person,
            crate::models::CreatePerson,
            crate::models::UpdatePerson,
            crate::models::PersonRelation,
            crate::models::LinkPerson,
            crate::models::PersonWithRelations,
            crate::models::ApplicationPersonRelation,

            // Network shares
            crate::models::NetworkShare,
            crate::models::CreateNetworkShare,
            crate::models::UpdateNetworkShare,
            crate::models::NetworkShareRelation,
            crate::models::LinkNetworkShare,
            crate::models::NetworkShareWithRelations,
            crate::models::ApplicationNetworkShareRelation,

            // Notes
            crate::models::Note,
            crate::models::CreateNote,
            crate::models::UpdateNote,

            // Stacks
            crate::models::Stack,
            crate::models::CreateStack,
            crate::models::UpdateStack,
            crate::models::StackRelation,
            crate::models::StackWithRelations,
            crate::models::ApplicationStackRelation,

            // Healthchecks
            crate::models::Healthcheck,
            crate::models::CreateHealthcheck,
            crate::models::UpdateHealthcheck,
            crate::models::HealthcheckWithRelations,
            crate::models::HealthcheckRelation,
            crate::models::HealthcheckExecuteResult,
            crate::models::KumaMonitor,
            crate::models::KumaEndpoint,

            // Uptime
            crate::models::HeartbeatEntry,
            crate::models::MonitorUptime,
            crate::models::UptimeEvent,
            crate::models::CheckState,
            crate::models::HealthcheckStatus,

            // Service layer
            crate::service::search::ResolvedEntity,
            crate::service::dashboard::DashboardStats,
            crate::service::dashboard::EntityStats,
            crate::service::dashboard::ExpiringDomain,
            crate::service::dashboard::HealthcheckStats,
            crate::service::dashboard::RecentActivity,
            crate::service::search::SearchResults,
            crate::service::search::SearchResult,
        )
    ),
    tags(
        (name = "health", description = "Health check endpoints"),
        (name = "config", description = "Configurable defaults and options"),
        (name = "applications", description = "Application management"),
        (name = "services", description = "Service management"),
        (name = "images", description = "Container images and their vulnerabilities"),
        (name = "infra", description = "Infrastructure management"),
        (name = "domains", description = "Domain management"),
        (name = "people", description = "People management"),
        (name = "shares", description = "Network shares management"),
        (name = "notes", description = "Notes management"),
        (name = "stacks", description = "Technology stacks management"),
        (name = "healthchecks", description = "Health checks management"),
        (name = "dashboard", description = "Dashboard statistics"),
        (name = "search", description = "Global search"),
    ),
    modifiers(&SecurityAddon)
)]
pub struct ApiDoc;

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "session_cookie",
                SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::new("auto_session"))),
            );
        }

        // Apply session security globally; public endpoints simply ignore it.
        openapi.security = Some(vec![utoipa::openapi::security::SecurityRequirement::new(
            "session_cookie",
            Vec::<String>::new(),
        )]);
    }
}

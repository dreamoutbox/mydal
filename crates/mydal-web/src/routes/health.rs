use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::route;

/// Unauthenticated health check endpoint for Docker `HEALTHCHECK` and load
/// balancers.
#[route(GET "/healthz")]
pub async fn healthz(cx: &Cx) -> Result<&'static str> {
    let _ = cx; // Unused; required by Topcoat's #[route] signature.
    Ok("ok")
}

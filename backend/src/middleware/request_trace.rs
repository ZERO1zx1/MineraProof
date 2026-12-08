// Request IDs and structured tracing are installed by `build_router` using
// tower-http's SetRequestIdLayer / PropagateRequestIdLayer and TraceLayer.
// This module documents the header contract used by clients and log queries.
pub const REQUEST_ID_HEADER: &str = "x-request-id";

pub fn request_id_header() -> &'static str {
    REQUEST_ID_HEADER
}

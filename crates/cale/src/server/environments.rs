use axum::{Json, extract::Path};

use super::error::ApiError;
use crate::docker::{self, Listing};

/// The Docker host Cale itself runs on, the only environment until agents exist.
const LOCAL: &str = "local";

pub async fn stacks(Path(environment): Path<String>) -> Result<Json<Listing>, ApiError> {
    if environment != LOCAL {
        return Err(ApiError::NotFound);
    }
    let listing = docker::list_stacks().await.map_err(ApiError::Docker)?;
    Ok(Json(listing))
}

//! `GET /dashboard/stats` (Agent D, Phase 1D). FROZEN signature in Phase 0.
//!
//! 200 `{"data":{"vehicles":n,"refuels":n,"services":n,"service_types":n,
//! "service_reminders":n}}` — five `count_*` calls; any store failure →
//! 500 `internal_error`.

use std::sync::Arc;

use actix_web::{HttpResponse, web};

use crate::error::ApiError;
use crate::store::Store;

pub async fn stats(store: web::Data<Arc<dyn Store>>) -> Result<HttpResponse, ApiError> {
    let _ = store;
    todo!("Phase 1D")
}

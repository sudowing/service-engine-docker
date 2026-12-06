//! Search middleware: per-resource transforms applied to every search payload
//! (REST, GraphQL and gRPC) before it is validated and turned into SQL.
//!
//! Middleware is code, so unlike the JSON files in `config/` it is compiled
//! into the image. Edit this file and rebuild the image to change it.
//!
//! Keys are resource names as `/resources` lists them (for example
//! `public_accounts` on Postgres). A payload maps `field.operator` keys to
//! values, the same as a REST query string: `{ "state.in": "CA,OR" }`.

use indexmap::IndexMap;
#[allow(unused_imports)]
use service_engine::{JsValue, SearchMiddleware, SearchPayload, search_middleware};

/// The middleware passed to `ignite()`.
pub fn resource_search_middleware() -> IndexMap<String, SearchMiddleware> {
    #[allow(unused_mut)]
    let mut middleware: IndexMap<String, SearchMiddleware> = IndexMap::new();

    // Example: callers of `public_accounts` only ever see active accounts.
    //
    // middleware.insert(
    //     "public_accounts".into(),
    //     search_middleware(|mut payload: SearchPayload| {
    //         payload.insert("active".into(), JsValue::Bool(true));
    //         payload
    //     }),
    // );

    middleware
}

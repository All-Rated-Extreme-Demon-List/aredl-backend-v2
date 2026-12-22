mod model;
mod routes;

#[cfg(test)]
mod tests;

pub use model::*;
pub use routes::{ApiDoc, init_routes};

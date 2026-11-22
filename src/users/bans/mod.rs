mod model;
mod routes;

pub use model::*;
pub use routes::{init_routes, ApiDoc};

#[cfg(test)]
pub mod test_utils;
#[cfg(test)]
mod tests;

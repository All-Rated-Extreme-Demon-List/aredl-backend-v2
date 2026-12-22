mod model;
mod routes;

pub use model::*;
pub use routes::{ApiDoc, init_routes};

#[cfg(test)]
pub mod test_utils;
#[cfg(test)]
mod tests;

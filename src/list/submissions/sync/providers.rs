use std::{collections::HashMap, sync::Arc};

use serde::Deserialize;
use strum_macros::Display;
use utoipa::ToSchema;

use super::model::RecordToSync;
use super::pemonlist::Pemonlist;
use crate::{error_handler::ApiError, list::List, users::User};

#[derive(Display, Clone, Copy, PartialEq, Eq, Hash, ToSchema, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecordsSyncProvider {
    Pemonlist,
}

pub(crate) trait RecordsProvider: Send + Sync {
    fn id(&self) -> RecordsSyncProvider;
    fn list(&self) -> List;
    fn fetch_records(&self, user: &User) -> Result<Vec<RecordToSync>, ApiError>;
}

pub(crate) struct RecordsProviders {
    providers: HashMap<(RecordsSyncProvider, List), Arc<dyn RecordsProvider>>,
}

impl RecordsProviders {
    pub(crate) fn new(providers: Vec<Arc<dyn RecordsProvider>>) -> Self {
        Self {
            providers: providers
                .into_iter()
                .map(|provider| ((provider.id(), provider.list()), provider))
                .collect(),
        }
    }

    pub(crate) fn get(
        &self,
        id: RecordsSyncProvider,
        list: List,
    ) -> Option<Arc<dyn RecordsProvider>> {
        self.providers.get(&(id, list)).cloned()
    }
}

pub(crate) fn init_app_state() -> Arc<RecordsProviders> {
    Arc::new(RecordsProviders::new(vec![Arc::new(Pemonlist::from_env())]))
}

use bizmoune_application::queries::identify_account::IdentifyAccountQuery;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct IdentifyAccountHttpRequest {
    pub identify: String,
}

impl From<IdentifyAccountHttpRequest> for IdentifyAccountQuery {
    fn from(req: IdentifyAccountHttpRequest) -> Self {
        IdentifyAccountQuery {
            identify: req.identify,
        }
    }
}

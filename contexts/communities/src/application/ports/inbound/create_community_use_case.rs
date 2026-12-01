use super::super::super::commands::create_community::{
    CreateCommunityCommand, CreateCommunityError, CreateCommunityResponse,
};
use shared::{BoxFuture, Failure};

pub trait CreateCommunityUseCase: Send + Sync {
    fn execute(
        &self,
        command: CreateCommunityCommand,
    ) -> BoxFuture<'_, Result<CreateCommunityResponse, Failure<CreateCommunityError>>>;
}

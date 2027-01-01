use super::super::super::commands::register_village::{
    RegisterVillageCommand, RegisterVillageError, RegisterVillageResponse,
};
use kernel::{BoxFuture, Failure};

pub trait RegisterVillageUseCase: Send + Sync {
    fn execute(
        &self,
        command: RegisterVillageCommand,
    ) -> BoxFuture<'_, Result<RegisterVillageResponse, Failure<RegisterVillageError>>>;
}

//! ユースケースと、状態を保存するリポジトリの境界。

use super::Shop;
use crate::DomainError;

pub type DomainResult<T> = Result<T, DomainError>;

pub trait ShopRepository {
    fn transact<T>(
        &self,
        change: impl FnOnce(&mut Shop) -> DomainResult<T>,
    ) -> Result<DomainResult<T>, RepositoryError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositoryError {
    Unavailable,
    Failed,
}

#[derive(Debug)]
pub enum UseCaseError {
    Domain(DomainError),
    Repository(RepositoryError),
    DuplicateProduct,
    Internal,
}

#[derive(Clone)]
pub struct PersistentShop<R>(R);

impl<R: ShopRepository> PersistentShop<R> {
    pub fn new(repository: R) -> Self {
        Self(repository)
    }

    pub fn execute<T>(
        &self,
        change: impl FnOnce(&mut Shop) -> DomainResult<T>,
    ) -> Result<T, UseCaseError> {
        self.0
            .transact(change)
            .map_err(UseCaseError::Repository)?
            .map_err(UseCaseError::Domain)
    }
}

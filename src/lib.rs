//! 外部向けの入口。内部のモジュール構成に依存せず、ここから注文や配送の型を使う。

pub mod api;
mod application;
mod domain;
pub mod infrastructure;

pub use application::{
    CheckoutService, CheckoutView, DomainResult, PersistentShop, RepositoryError, Shop,
    ShopRepository, UseCaseError,
};
pub use domain::{
    Cart, CheckoutId, CheckoutState, DomainError, Fulfilment, PaymentOutcome, ProductId, SlotId,
    HOLD_SECONDS,
};

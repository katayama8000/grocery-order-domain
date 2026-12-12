//! 注文、仮押さえ、出荷の業務ルールと、共通のエラーをまとめる。

pub(crate) mod cart;
pub(crate) mod fulfilment;
#[cfg(test)]
mod lean_tests;
pub use cart::CartId;
pub(crate) mod ordering;
pub(crate) mod reservation;

pub use fulfilment::Fulfilment;
pub use ordering::{Cart, CheckoutId, CheckoutState, PaymentOutcome, ProductId};
pub use reservation::{SlotId, HOLD_SECONDS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainError {
    EmptyCart,
    UnknownCart,
    SlotNotSelected,
    OutOfStock(ProductId),
    SlotUnavailable,
    CheckoutConflict,
    UnknownCheckout,
    InvalidTransition,
    ClockOverflow,
}

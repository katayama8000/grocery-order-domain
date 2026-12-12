//! カートと購入手続きを扱い、決済結果から注文を確定できるかを判断する。

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use super::reservation::{Hold, SlotId};
use super::DomainError;

#[derive(
    serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord,
)]
pub struct ProductId(pub u64);

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct Cart(BTreeMap<ProductId, NonZeroU32>);

impl Cart {
    pub fn set_quantity(&mut self, product: ProductId, quantity: NonZeroU32) {
        self.0.insert(product, quantity);
    }

    pub(crate) fn remove(&mut self, product: ProductId) {
        self.0.remove(&product);
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn items(&self) -> impl Iterator<Item = (&ProductId, &NonZeroU32)> {
        self.0.iter()
    }
}

#[derive(
    serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord,
)]
pub struct CheckoutId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaymentOutcome {
    Unknown,
    Declined,
    Succeeded,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckoutState {
    Held,
    AwaitingPayment,
    Confirmed,
    Declined,
    Expired { payment_started: bool },
    RefundRequired,
}

impl CheckoutState {
    pub(crate) fn expire(self) -> Self {
        match self {
            Self::Held => Self::Expired {
                payment_started: false,
            },
            Self::AwaitingPayment => Self::Expired {
                payment_started: true,
            },
            state => state,
        }
    }

    pub(crate) fn apply_payment(self, outcome: PaymentOutcome) -> Result<Self, DomainError> {
        use CheckoutState::*;
        use PaymentOutcome::{Succeeded, Unknown};
        // 応答が不明なら結果待ちのまま。仮押さえ失効後の成功は確定せず返金対象にする。
        match (self, outcome) {
            (AwaitingPayment, Unknown) => Ok(AwaitingPayment),
            (AwaitingPayment, PaymentOutcome::Declined) => Ok(CheckoutState::Declined),
            (AwaitingPayment, Succeeded) => Ok(Confirmed),
            (
                Expired {
                    payment_started: true,
                },
                Succeeded,
            ) => Ok(RefundRequired),
            (
                Expired {
                    payment_started: true,
                },
                _,
            ) => Ok(self),
            (Confirmed | RefundRequired, Succeeded)
            | (CheckoutState::Declined, PaymentOutcome::Declined) => Ok(self),
            _ => Err(DomainError::InvalidTransition),
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Debug)]
pub(crate) struct Checkout {
    hold: Hold,
    state: CheckoutState,
}

// この型は、決済成功で注文が確定したときしか作らない。出荷を始める条件に使う。
pub(crate) struct ConfirmedOrder(());

pub(crate) enum CheckoutChange<'a> {
    None,
    ReleaseHold(&'a Hold),
    OrderConfirmed(ConfirmedOrder),
}

impl Checkout {
    pub(crate) fn new(hold: Hold) -> Self {
        Self {
            hold,
            state: CheckoutState::Held,
        }
    }

    pub(crate) fn state(&self) -> CheckoutState {
        self.state
    }

    pub(crate) fn retry(&self, cart: &Cart, slot: SlotId) -> Result<CheckoutState, DomainError> {
        if self.hold.matches(cart, slot) {
            Ok(self.state)
        } else {
            Err(DomainError::CheckoutConflict)
        }
    }

    pub(crate) fn begin_payment(&mut self) -> CheckoutState {
        if self.state == CheckoutState::Held {
            self.state = CheckoutState::AwaitingPayment;
        }
        self.state
    }

    pub(crate) fn record_payment(
        &mut self,
        outcome: PaymentOutcome,
    ) -> Result<CheckoutChange<'_>, DomainError> {
        let previous = self.state;
        self.state = previous.apply_payment(outcome)?;
        let change = match (previous, self.state) {
            (CheckoutState::AwaitingPayment, CheckoutState::Confirmed) => {
                CheckoutChange::OrderConfirmed(ConfirmedOrder(()))
            }
            (CheckoutState::AwaitingPayment, CheckoutState::Declined) => {
                CheckoutChange::ReleaseHold(&self.hold)
            }
            _ => CheckoutChange::None,
        };
        Ok(change)
    }

    pub(crate) fn expire(&mut self, now: u64) -> Option<&Hold> {
        if !self.hold.has_expired(now) {
            return None;
        }
        let next = self.state.expire();
        if next == self.state {
            return None;
        }
        self.state = next;
        Some(&self.hold)
    }
}

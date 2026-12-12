//! 支払いを開始し、結果に応じて仮押さえの解放や出荷開始につなぐ。

use super::Shop;

use crate::domain::fulfilment::Shipment;
use crate::domain::ordering::{Checkout, CheckoutChange};
use crate::{CheckoutId, CheckoutState, DomainError, PaymentOutcome};

impl Shop {
    pub fn begin_payment(
        &mut self,
        id: CheckoutId,
        now: u64,
    ) -> Result<CheckoutState, DomainError> {
        self.expire_holds(now);
        Ok(self.checkout_mut(id)?.begin_payment())
    }

    pub fn record_payment(
        &mut self,
        id: CheckoutId,
        outcome: PaymentOutcome,
        now: u64,
    ) -> Result<CheckoutState, DomainError> {
        self.expire_holds(now);
        let checkout = self
            .checkouts
            .get_mut(&id)
            .ok_or(DomainError::UnknownCheckout)?;
        // 注文側が確定や解放を判断し、ここで在庫・配送側に結果をつなぐ。
        match checkout.record_payment(outcome)? {
            CheckoutChange::None => {}
            CheckoutChange::ReleaseHold(hold) => self.availability.release(hold),
            CheckoutChange::OrderConfirmed(order) => {
                self.shipments.insert(id, Shipment::start(order));
            }
        }
        Ok(checkout.state())
    }

    fn checkout_mut(&mut self, id: CheckoutId) -> Result<&mut Checkout, DomainError> {
        self.checkouts
            .get_mut(&id)
            .ok_or(DomainError::UnknownCheckout)
    }
}

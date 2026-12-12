//! 倉庫と配送の操作を受け付け、荷物の状態を更新する。

use super::Shop;

use crate::domain::fulfilment::Shipment;
use crate::{CheckoutId, DomainError, Fulfilment};

impl Shop {
    pub fn fulfilment(&self, id: CheckoutId) -> Result<Option<Fulfilment>, DomainError> {
        if !self.checkouts.contains_key(&id) {
            return Err(DomainError::UnknownCheckout);
        }
        Ok(self.shipments.get(&id).map(Shipment::state))
    }

    pub fn pack(&mut self, id: CheckoutId) -> Result<(), DomainError> {
        self.shipment_mut(id)?.pack()
    }

    pub fn hand_off(&mut self, id: CheckoutId) -> Result<(), DomainError> {
        self.shipment_mut(id)?.hand_off()
    }

    pub fn deliver(&mut self, id: CheckoutId) -> Result<(), DomainError> {
        self.shipment_mut(id)?.deliver()
    }

    fn shipment_mut(&mut self, id: CheckoutId) -> Result<&mut Shipment, DomainError> {
        if !self.checkouts.contains_key(&id) {
            return Err(DomainError::UnknownCheckout);
        }
        self.shipments
            .get_mut(&id)
            .ok_or(DomainError::InvalidTransition)
    }
}

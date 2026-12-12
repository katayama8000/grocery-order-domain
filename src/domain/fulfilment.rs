//! フルフィルメント（fulfilment）は、確定した注文の商品を倉庫で揃え、梱包し、お客さんに届けるまでの業務。
//!
//! この試作では一注文につき一荷物。決済や配送枠の確保はここでは行わない。

use super::ordering::ConfirmedOrder;
use super::DomainError;

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fulfilment {
    /// 倉庫に作業が渡り、注文どおりの商品と数量を揃える段階。
    Picking,
    /// 商品を揃えて梱包済み。荷物はまだ配送担当に渡していない。
    Packed,
    /// 荷物を配送担当に引き渡した。お客さんへの配達はまだ完了していない。
    InTransit,
    /// 荷物がお客さんに届き、配達完了を記録した。
    Delivered,
}

#[derive(serde::Serialize, serde::Deserialize, Debug)]
pub(crate) struct Shipment(Fulfilment);

impl Shipment {
    // 決済結果待ちの購入手続きからは開始できない。確定注文を受け取って初めて倉庫作業を始める。
    pub(crate) fn start(_order: ConfirmedOrder) -> Self {
        Self(Fulfilment::Picking)
    }

    pub(crate) fn state(&self) -> Fulfilment {
        self.0
    }

    pub(crate) fn pack(&mut self) -> Result<(), DomainError> {
        self.advance(Fulfilment::Picking, Fulfilment::Packed)
    }

    pub(crate) fn hand_off(&mut self) -> Result<(), DomainError> {
        self.advance(Fulfilment::Packed, Fulfilment::InTransit)
    }

    pub(crate) fn deliver(&mut self) -> Result<(), DomainError> {
        self.advance(Fulfilment::InTransit, Fulfilment::Delivered)
    }

    fn advance(&mut self, from: Fulfilment, to: Fulfilment) -> Result<(), DomainError> {
        // 未梱包のまま配送するなど、工程の飛ばしを許可しない。
        if self.0 != from {
            return Err(DomainError::InvalidTransition);
        }
        self.0 = to;
        Ok(())
    }
}

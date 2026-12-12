//! 期限切れになった購入手続きの在庫と配送枠を解放する。

use super::Shop;

impl Shop {
    pub fn expire_holds(&mut self, now: u64) {
        for checkout in self.checkouts.values_mut() {
            if let Some(hold) = checkout.expire(now) {
                self.availability.release(hold);
            }
        }
    }
}

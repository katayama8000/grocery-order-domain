use grocery_order_domain::*;
use std::num::NonZeroU32;

const ITEM: ProductId = ProductId(1);
const SLOT: SlotId = SlotId(1);
const FIRST: CheckoutId = CheckoutId(1);
const ADD_ON: CheckoutId = CheckoutId(2);

fn cart(quantity: u32) -> Cart {
    let mut cart = Cart::default();
    cart.set_quantity(ITEM, NonZeroU32::new(quantity).unwrap());
    cart
}

#[test]
fn delivers_a_paid_order() {
    let mut shop = Shop::new([(ITEM, 1)], [(SLOT, 1)]);
    assert_eq!(
        shop.start_checkout(FIRST, cart(1), SLOT, 0),
        Ok(CheckoutState::Held)
    );
    assert_eq!(shop.pack(FIRST), Err(DomainError::InvalidTransition));
    assert_eq!(
        shop.begin_payment(FIRST, 1),
        Ok(CheckoutState::AwaitingPayment)
    );
    assert_eq!(
        shop.record_payment(FIRST, PaymentOutcome::Succeeded, 2),
        Ok(CheckoutState::Confirmed)
    );
    assert_eq!(shop.deliver(FIRST), Err(DomainError::InvalidTransition));
    shop.pack(FIRST).unwrap();
    shop.record_payment(FIRST, PaymentOutcome::Succeeded, 3)
        .unwrap();
    assert_eq!(shop.fulfilment(FIRST), Ok(Some(Fulfilment::Packed)));
    shop.hand_off(FIRST).unwrap();
    shop.deliver(FIRST).unwrap();
    assert_eq!(shop.fulfilment(FIRST), Ok(Some(Fulfilment::Delivered)));
    shop.expire_holds(HOLD_SECONDS);
    assert_eq!(shop.available_stock(ITEM), 0);
    assert_eq!(shop.available_slots(SLOT), 0);
}

#[test]
fn retries_do_not_reserve_again_or_extend_the_hold() {
    let mut shop = Shop::new([(ITEM, 2)], [(SLOT, 2)]);
    shop.start_checkout(FIRST, cart(1), SLOT, 10).unwrap();
    shop.begin_payment(FIRST, 11).unwrap();
    shop.record_payment(FIRST, PaymentOutcome::Unknown, 12)
        .unwrap();
    assert_eq!(
        shop.start_checkout(FIRST, cart(1), SLOT, 500),
        Ok(CheckoutState::AwaitingPayment)
    );
    assert_eq!(
        shop.start_checkout(FIRST, cart(2), SLOT, 501),
        Err(DomainError::CheckoutConflict)
    );
    assert_eq!(shop.available_stock(ITEM), 1);
    assert_eq!(shop.available_slots(SLOT), 1);
    assert_eq!(
        shop.record_payment(FIRST, PaymentOutcome::Succeeded, 610),
        Ok(CheckoutState::RefundRequired)
    );
    assert_eq!(
        shop.record_payment(FIRST, PaymentOutcome::Succeeded, 611),
        Ok(CheckoutState::RefundRequired)
    );
    assert_eq!(shop.fulfilment(FIRST), Ok(None));
    assert_eq!(shop.available_stock(ITEM), 2);
    assert_eq!(shop.available_slots(SLOT), 2);
}

#[test]
fn a_deliberate_add_on_gets_a_new_checkout_for_the_same_slot() {
    let mut shop = Shop::new([(ITEM, 2)], [(SLOT, 2)]);
    shop.start_checkout(FIRST, cart(1), SLOT, 0).unwrap();
    shop.begin_payment(FIRST, 1).unwrap();
    shop.record_payment(FIRST, PaymentOutcome::Succeeded, 2)
        .unwrap();
    assert_eq!(
        shop.start_checkout(ADD_ON, cart(1), SLOT, 3),
        Ok(CheckoutState::Held)
    );
    assert_eq!(shop.available_stock(ITEM), 0);
    assert_eq!(shop.available_slots(SLOT), 0);
}

#[test]
fn only_one_checkout_holds_the_last_item() {
    let mut shop = Shop::new([(ITEM, 1)], [(SLOT, 2)]);
    shop.start_checkout(FIRST, cart(1), SLOT, 0).unwrap();
    assert_eq!(
        shop.start_checkout(ADD_ON, cart(1), SLOT, 1),
        Err(DomainError::OutOfStock(ITEM))
    );
    assert_eq!(shop.available_slots(SLOT), 1);
    shop.expire_holds(HOLD_SECONDS);
    assert_eq!(
        shop.start_checkout(ADD_ON, cart(1), SLOT, HOLD_SECONDS),
        Ok(CheckoutState::Held)
    );
}

#[test]
fn a_declined_payment_releases_the_hold_only_once() {
    let mut shop = Shop::new([(ITEM, 1)], [(SLOT, 1)]);
    shop.start_checkout(FIRST, cart(1), SLOT, 0).unwrap();
    assert_eq!(
        shop.record_payment(FIRST, PaymentOutcome::Succeeded, 1),
        Err(DomainError::InvalidTransition)
    );
    shop.begin_payment(FIRST, 2).unwrap();
    assert_eq!(
        shop.record_payment(FIRST, PaymentOutcome::Declined, 3),
        Ok(CheckoutState::Declined)
    );
    shop.record_payment(FIRST, PaymentOutcome::Declined, 4)
        .unwrap();
    shop.expire_holds(HOLD_SECONDS);
    assert_eq!(shop.available_stock(ITEM), 1);
    assert_eq!(shop.available_slots(SLOT), 1);
}

#[test]
fn a_missing_slot_does_not_consume_stock() {
    let mut shop = Shop::new([(ITEM, 1)], []);
    assert_eq!(
        shop.start_checkout(FIRST, cart(1), SLOT, 0),
        Err(DomainError::SlotUnavailable)
    );
    assert_eq!(shop.available_stock(ITEM), 1);
}

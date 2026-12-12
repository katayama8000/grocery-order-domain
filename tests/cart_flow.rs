use grocery_order_domain::{
    CartId, CheckoutId, CheckoutState, DomainError, ProductId, Shop, SlotId,
};
use std::num::NonZeroU32;

const CART: CartId = CartId(1);
const CHECKOUT: CheckoutId = CheckoutId(2);
const PRODUCT: ProductId = ProductId(1);
const SLOT: SlotId = SlotId(1);

#[test]
fn editing_the_cart_does_not_hold_inventory_or_the_delivery_slot() {
    let mut shop = Shop::new([(PRODUCT, 2)], [(SLOT, 1)]);
    shop.create_cart(CART).unwrap();
    shop.change_cart_quantity(CART, PRODUCT, NonZeroU32::new(2).unwrap())
        .unwrap();
    assert!(shop
        .remove_cart_item(CART, PRODUCT)
        .unwrap()
        .items
        .is_empty());
    shop.change_cart_quantity(CART, PRODUCT, NonZeroU32::MIN)
        .unwrap();

    assert_eq!(
        shop.start_checkout_from_cart(CART, CHECKOUT, 0),
        Err(DomainError::SlotNotSelected)
    );
    shop.select_cart_slot(CART, SLOT).unwrap();
    assert_eq!(shop.available_stock(PRODUCT), 2);
    assert_eq!(shop.available_slots(SLOT), 1);

    assert_eq!(
        shop.start_checkout_from_cart(CART, CHECKOUT, 1),
        Ok(CheckoutState::Held)
    );
    assert_eq!(shop.available_stock(PRODUCT), 1);
    assert_eq!(shop.available_slots(SLOT), 0);
}

#[test]
fn checkout_retry_uses_the_original_hold_after_cart_edits() {
    let mut shop = Shop::new([(PRODUCT, 2)], [(SLOT, 1)]);
    shop.create_cart(CART).unwrap();
    shop.change_cart_quantity(CART, PRODUCT, NonZeroU32::MIN)
        .unwrap();
    shop.select_cart_slot(CART, SLOT).unwrap();
    shop.start_checkout_from_cart(CART, CHECKOUT, 0).unwrap();
    shop.remove_cart_item(CART, PRODUCT).unwrap();
    shop.select_cart_slot(CART, SlotId(99)).unwrap();

    assert_eq!(
        shop.start_checkout_from_cart(CART, CHECKOUT, 1),
        Ok(CheckoutState::Held)
    );
    assert_eq!(
        shop.start_checkout_from_cart(CartId(99), CHECKOUT, 1),
        Err(DomainError::CheckoutConflict)
    );
    assert_eq!(shop.available_stock(PRODUCT), 1);
    shop.expire_holds(600);
    assert_eq!(shop.available_stock(PRODUCT), 2);
}

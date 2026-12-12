use std::{
    num::NonZeroU32,
    sync::{Arc, Barrier},
    thread,
};

use grocery_order_domain::{
    infrastructure::SqliteShopRepository, Cart, CheckoutId, CheckoutState, DomainError, Fulfilment,
    PaymentOutcome, PersistentShop, ProductId, Shop, SlotId, UseCaseError,
};

const PRODUCT: ProductId = ProductId(1);
const SLOT: SlotId = SlotId(1);

fn cart() -> Cart {
    let mut cart = Cart::default();
    cart.set_quantity(PRODUCT, NonZeroU32::MIN);
    cart
}

#[test]
fn reopening_the_database_preserves_orders_and_retries() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shop.sqlite3");
    let seed = Shop::new([(PRODUCT, 2)], [(SLOT, 2)]);
    let shop = PersistentShop::new(SqliteShopRepository::open(&path, &seed).unwrap());
    let id = CheckoutId(1);
    shop.execute(|s| s.start_checkout(id, cart(), SLOT, 0))
        .unwrap();
    shop.execute(|s| s.begin_payment(id, 1)).unwrap();
    shop.execute(|s| s.record_payment(id, PaymentOutcome::Succeeded, 2))
        .unwrap();
    shop.execute(|s| s.pack(id)).unwrap();
    drop(shop);

    let reopened = PersistentShop::new(SqliteShopRepository::open(&path, &seed).unwrap());
    let state = reopened
        .execute(|s| s.start_checkout(id, cart(), SLOT, 5))
        .unwrap();
    assert_eq!(state, CheckoutState::Confirmed);
    reopened
        .execute(|s| s.record_payment(id, PaymentOutcome::Succeeded, 6))
        .unwrap();
    assert_eq!(
        reopened.execute(|s| s.fulfilment(id)).unwrap(),
        Some(Fulfilment::Packed)
    );
    assert_eq!(
        reopened
            .execute(|s| Ok(s.available_stock(PRODUCT)))
            .unwrap(),
        1
    );
}

#[test]
fn concurrent_connections_cannot_both_hold_the_last_unit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shop.sqlite3");
    let seed = Shop::new([(PRODUCT, 1)], [(SLOT, 2)]);
    let repository = SqliteShopRepository::open(&path, &seed).unwrap();
    let ready = Arc::new(Barrier::new(2));
    let jobs: Vec<_> = (1..=2)
        .map(|id| {
            let repo = repository.clone();
            let ready = ready.clone();
            thread::spawn(move || {
                ready.wait();
                PersistentShop::new(repo)
                    .execute(|s| s.start_checkout(CheckoutId(id), cart(), SLOT, 0))
            })
        })
        .collect();
    let outcomes: Vec<_> = jobs.into_iter().map(|job| job.join().unwrap()).collect();
    assert_eq!(
        outcomes
            .iter()
            .filter(|r| matches!(r, Ok(CheckoutState::Held)))
            .count(),
        1
    );
    assert_eq!(
        outcomes
            .iter()
            .filter(|r| matches!(
                r,
                Err(UseCaseError::Domain(DomainError::OutOfStock(PRODUCT)))
            ))
            .count(),
        1
    );
}

#[test]
fn a_checkout_snapshot_from_before_carts_can_still_be_loaded() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shop.sqlite3");
    let seed = Shop::new([(PRODUCT, 2)], [(SLOT, 2)]);
    let id = CheckoutId(1);
    let service = PersistentShop::new(SqliteShopRepository::open(&path, &seed).unwrap());
    service
        .execute(|shop| shop.start_checkout(id, cart(), SLOT, 0))
        .unwrap();
    drop(service);

    let db = rusqlite::Connection::open(&path).unwrap();
    let saved: String = db
        .query_row("SELECT snapshot FROM shop_state", [], |row| row.get(0))
        .unwrap();
    let mut before_carts: serde_json::Value = serde_json::from_str(&saved).unwrap();
    let object = before_carts.as_object_mut().unwrap();
    assert!(object.remove("carts").is_some());
    assert!(object.remove("cart_checkouts").is_some());
    db.execute(
        "UPDATE shop_state SET snapshot = ?1",
        [before_carts.to_string()],
    )
    .unwrap();
    drop(db);

    let reopened = PersistentShop::new(SqliteShopRepository::open(&path, &seed).unwrap());
    assert_eq!(
        reopened.execute(|shop| shop.checkout_state(id)).unwrap(),
        CheckoutState::Held
    );
    let cart_id = grocery_order_domain::CartId(1);
    assert!(reopened
        .execute(|shop| shop.create_cart(cart_id))
        .unwrap()
        .items
        .is_empty());
}

# Grocery Order Domain

A local Rust prototype for an online grocery store, inspired by WASO's public workflows. It does not reproduce WASO's internal implementation.

## Run

```sh
cargo run
```

The API listens on `127.0.0.1:3000` by default and stores data in `waso.sqlite3`. Set `WASO_PORT` or `WASO_DB_PATH` to override either value. A new database starts with products 1 and 2 and delivery slot 1.

## Cart before checkout

```sh
cart=http://127.0.0.1:3000/carts/1
curl -fsS -X PUT "$cart"
curl -fsS -X PUT "$cart/items/1" -H 'Content-Type: application/json' -d '{"quantity":2}'
curl -fsS -X PUT "$cart/items/2" -H 'Content-Type: application/json' -d '{"quantity":1}'
curl -fsS -X DELETE "$cart/items/2"
curl -fsS -X PUT "$cart/delivery-slot" -H 'Content-Type: application/json' -d '{"slot_id":1}'
curl -fsS "$cart"
curl -fsS -X PUT "$cart/checkout/101"
```

Setting an item replaces its quantity. A cart and its preferred slot survive a restart, but they reserve nothing. Starting checkout validates availability and creates the hold. Retrying with the same cart and checkout IDs returns the original checkout, even after editing the cart. Use a new checkout ID to start a new purchase. The direct checkout endpoint below still works; use a different checkout ID if running both examples against the same database.

## Direct checkout example

```sh
base=http://127.0.0.1:3000/checkouts/101
curl -fsS -X PUT "$base" -H 'Content-Type: application/json' \
  -d '{"slot_id":1,"items":[{"product_id":1,"quantity":1}]}'
curl -fsS -X POST "$base/actions/begin_payment"
curl -fsS -X POST "$base/payment/result" -H 'Content-Type: application/json' \
  -d '{"outcome":"succeeded"}'
curl -fsS -X POST "$base/actions/pack"
curl -fsS -X POST "$base/actions/hand_off"
curl -fsS -X POST "$base/actions/deliver"
curl -fsS "$base"
```

Repeat the same PUT to retry a checkout, or use a new ID to place another order. Reusing an ID with different items or a different slot returns a conflict. The payment-result endpoint simulates provider responses: `unknown`, `declined`, or `succeeded`. It is not an authenticated payment callback.

## Scope and layout

- `src/api.rs` handles HTTP. `src/application/` coordinates use cases and defines the repository interface. `src/domain/` owns the rules. `src/infrastructure.rs` implements the SQLite repository.
- The repository keeps a single JSON snapshot in SQLite and loads and saves it in one transaction. This favors a small, runnable prototype over per-order queries or high throughput.
- Inventory and a delivery slot are held for 600 seconds. Purchase and payment use cases reconcile expired holds, and `POST /holds/expire` runs the same cleanup on demand. A late successful payment records `refund_required` without starting shipment or issuing a real refund.
- The prototype uses one parcel per order. It has no frontend, authentication, live payments, or background scheduler.

Run `cargo test --offline` after dependencies are cached. See [the Japanese design notes](domain-modeling.md) for the event flow and candidate boundaries.

## Lean verification

Run `sh proofs/check.sh` to prove the checkout specification and compare its generated cases with the Rust domain functions. See the [Japanese guide](proofs/README.md).

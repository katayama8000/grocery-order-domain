//! Leanが出力する期待値を、実装で使っているRustのドメイン関数と照合する。

use super::reservation::Availability;
use crate::{Cart, CheckoutState, DomainError, PaymentOutcome, ProductId, SlotId};
use std::{collections::BTreeSet, fs, num::NonZeroU32};

fn state(name: &str) -> CheckoutState {
    match name {
        "held" => CheckoutState::Held,
        "awaiting" => CheckoutState::AwaitingPayment,
        "confirmed" => CheckoutState::Confirmed,
        "declined" => CheckoutState::Declined,
        "expired_before" => CheckoutState::Expired {
            payment_started: false,
        },
        "expired_during" => CheckoutState::Expired {
            payment_started: true,
        },
        "refund" => CheckoutState::RefundRequired,
        _ => panic!("unknown state: {name}"),
    }
}

fn payment(name: &str) -> PaymentOutcome {
    match name {
        "unknown" => PaymentOutcome::Unknown,
        "declined" => PaymentOutcome::Declined,
        "succeeded" => PaymentOutcome::Succeeded,
        _ => panic!("unknown payment: {name}"),
    }
}

#[test]
#[ignore = "run sh proofs/check.sh to generate the cases with Lean"]
fn lean_cases_match_rust() {
    let path = std::env::var_os("WASO_LEAN_CASES").expect("run sh proofs/check.sh");
    let cases = fs::read_to_string(path).unwrap();
    let mut seen = BTreeSet::new();
    let mut counts = [0; 3];
    for line in cases.lines() {
        let columns: Vec<_> = line.split(',').collect();
        match columns.as_slice() {
            ["payment", prior, outcome, result] => {
                assert!(
                    seen.insert(("payment", *prior, *outcome)),
                    "duplicate: {line}"
                );
                let expected = if *result == "invalid" {
                    Err(DomainError::InvalidTransition)
                } else {
                    Ok(state(result))
                };
                assert_eq!(
                    state(prior).apply_payment(payment(outcome)),
                    expected,
                    "{line}"
                );
                counts[0] += 1;
            }
            ["expire", prior, result] => {
                assert!(seen.insert(("expire", *prior, "")), "duplicate: {line}");
                assert_eq!(state(prior).expire(), state(result), "{line}");
                counts[1] += 1;
            }
            ["deadline", start, now, expired] => {
                assert!(seen.insert(("deadline", *start, *now)), "duplicate: {line}");
                let product = ProductId(1);
                let slot = SlotId(1);
                let mut availability = Availability::new([(product, 1)], [(slot, 1)]);
                let mut cart = Cart::default();
                cart.set_quantity(product, NonZeroU32::MIN);
                let hold = availability
                    .reserve(cart, slot, start.parse().unwrap())
                    .unwrap();
                assert_eq!(
                    hold.has_expired(now.parse().unwrap()),
                    expired.parse::<bool>().unwrap(),
                    "{line}"
                );
                counts[2] += 1;
            }
            _ => panic!("unknown Lean output: {line}"),
        }
    }
    assert_eq!(counts, [21, 7, 6]);
}

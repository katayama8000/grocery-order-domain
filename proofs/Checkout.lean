import Lean

namespace Checkout

inductive State where
  | held | awaitingPayment | confirmed | declined
  | expiredBeforePayment | expiredDuringPayment | refundRequired
  deriving DecidableEq

inductive Payment where
  | unknown | declined | succeeded
  deriving DecidableEq

def applyPayment : State → Payment → Option State
  | .awaitingPayment, .unknown => some .awaitingPayment
  | .awaitingPayment, .declined => some .declined
  | .awaitingPayment, .succeeded => some .confirmed
  | .expiredDuringPayment, .succeeded => some .refundRequired
  | .expiredDuringPayment, _ => some .expiredDuringPayment
  | .confirmed, .succeeded => some .confirmed
  | .refundRequired, .succeeded => some .refundRequired
  | .declined, .declined => some .declined
  | _, _ => none

def expire : State → State
  | .held => .expiredBeforePayment
  | .awaitingPayment => .expiredDuringPayment
  | state => state

def holdExpired (start now : Nat) : Bool :=
  decide (start + 600 ≤ now)

-- 新しく注文が確定するのは、結果待ちの決済が成功したときだけ。
theorem new_confirmation (before : State) (payment : Payment)
    (fresh : before ≠ .confirmed) (confirmed : applyPayment before payment = some .confirmed) :
    before = .awaitingPayment ∧ payment = .succeeded := by
  cases before <;> cases payment <;> simp_all [applyPayment]

-- 仮押さえの失効後は、遅れて成功しても注文を確定しない。
theorem late_success_requires_refund :
    applyPayment .expiredDuringPayment .succeeded = some .refundRequired := by
  rfl

theorem expire_twice (state : State) : expire (expire state) = expire state := by
  cases state <;> rfl

theorem live_before_deadline (start now : Nat) (before : now < start + 600) :
    holdExpired start now = false := by
  simp [holdExpired, Nat.not_le_of_lt before]

theorem expires_at_deadline (start : Nat) : holdExpired start (start + 600) = true := by
  simp [holdExpired]

def states : List State :=
  [.held, .awaitingPayment, .confirmed, .declined, .expiredBeforePayment,
   .expiredDuringPayment, .refundRequired]

def payments : List Payment := [.unknown, .declined, .succeeded]

def stateName : State → String
  | .held => "held"
  | .awaitingPayment => "awaiting"
  | .confirmed => "confirmed"
  | .declined => "declined"
  | .expiredBeforePayment => "expired_before"
  | .expiredDuringPayment => "expired_during"
  | .refundRequired => "refund"

def paymentName : Payment → String
  | .unknown => "unknown"
  | .declined => "declined"
  | .succeeded => "succeeded"

def emitCases : IO Unit := do
  for state in states do
    for payment in payments do
      let result := ((applyPayment state payment).map stateName).getD "invalid"
      IO.println s!"payment,{stateName state},{paymentName payment},{result}"
    IO.println s!"expire,{stateName state},{stateName (expire state)}"
  for start in ([0, 1000] : List Nat) do
    for offset in ([599, 600, 601] : List Nat) do
      let now := start + offset
      IO.println s!"deadline,{start},{now},{holdExpired start now}"

end Checkout

def main : IO Unit := Checkout.emitCases

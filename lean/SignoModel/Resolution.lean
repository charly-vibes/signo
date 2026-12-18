/-!
# Local-time resolution (design §3, laws L5, L6, L10, decision D1)

Purpose: machine-checked statement of the central claim of the design:
resolving a civil (local) time to an instant is NOT a function. The true
preimage (the *fiber*) has 0, 1 or 2 instants, and a policy is the only way
to pick one.

Two notions are kept apart on purpose:

* `fiber`  — instants whose local projection IS the wall time (the relation).
             A skipped wall time has an EMPTY fiber.
* `interpretations` — instants a policy may assign to a wall time that has no
             real instant (gap): the offsets before and after the transition (Temporal).

The Rust `resolve` returns the same three shapes; `tests/conformance.rs` checks
it against an independent zoneinfo oracle (`evals/`), and the kind names below
(`unique` / `ambiguous` / `nonexistent`) are the fixture vocabulary.

Sources: Temporal `disambiguation` (compatible/earlier/later/reject);
RFC 5545 §3.3.5 (fold -> first occurrence, gap -> offset before the gap).
-/

namespace SignoModel

/-- `earlier`/`later` are in time order. -/
inductive Resolution (α : Type) where
  | unique      (t : α)
  | ambiguous   (earlier later : α)   -- DST fold: wall time occurs twice
  | nonexistent (earlier later : α)   -- DST gap: wall time is skipped
  deriving Repr

/-- Temporal's disambiguation vocabulary. Signo's default is `reject` (D1). -/
inductive Policy where
  | reject | earlier | later | compatible
  deriving Repr, DecidableEq

inductive Refusal where
  | ambiguous | nonexistent
  deriving Repr, DecidableEq

/-- The true preimage of the wall time: size 1 (unique), 2 (fold), 0 (gap). -/
def Resolution.fiber {α : Type} : Resolution α → List α
  | .unique t          => [t]
  | .ambiguous e l     => [e, l]
  | .nonexistent _ _   => []

/-- Instants a policy may select from (fiber, or gap interpretations). -/
def Resolution.interpretations {α : Type} : Resolution α → List α
  | .unique t          => [t]
  | .ambiguous e l     => [e, l]
  | .nonexistent e l   => [e, l]

def apply {α : Type} : Policy → Resolution α → Except Refusal α
  | _,           .unique t        => .ok t
  | .reject,     .ambiguous _ _   => .error .ambiguous
  | .reject,     .nonexistent _ _ => .error .nonexistent
  | .earlier,    .ambiguous e _   => .ok e
  | .earlier,    .nonexistent e _ => .ok e
  | .later,      .ambiguous _ l   => .ok l
  | .later,      .nonexistent _ l => .ok l
  | .compatible, .ambiguous e _   => .ok e   -- fold: first occurrence (RFC 5545)
  | .compatible, .nonexistent _ l => .ok l   -- gap: pre-gap offset (RFC 5545)

/-! ## Laws -/

/-- L5: the fiber has size 0, 1 or 2 — and all three sizes occur. -/
theorem fiber_size_cases {α : Type} (r : Resolution α) :
    r.fiber.length = 0 ∨ r.fiber.length = 1 ∨ r.fiber.length = 2 := by
  cases r <;> simp [Resolution.fiber]

theorem fiber_empty_iff_nonexistent {α : Type} (r : Resolution α) :
    r.fiber = [] ↔ ∃ e l, r = .nonexistent e l := by
  cases r <;> simp [Resolution.fiber]

/-- Every size is realised, so the bound is not an artefact of the type. -/
theorem fiber_sizes_realised {α : Type} (a b : α) :
    (Resolution.nonexistent a b).fiber.length = 0 ∧
    (Resolution.unique a).fiber.length = 1 ∧
    (Resolution.ambiguous a b).fiber.length = 2 := by
  simp [Resolution.fiber]

/-- L10 / D1: `reject` succeeds exactly when the fiber is a single instant. -/
theorem reject_ok_iff_fiber_singleton {α : Type} (r : Resolution α) (t : α) :
    apply .reject r = .ok t ↔ r.fiber = [t] := by
  cases r <;> simp [apply, Resolution.fiber]

/-- A unique resolution is policy-independent. -/
theorem unique_any_policy {α : Type} (p : Policy) (t : α) :
    apply p (.unique t) = .ok t := by
  cases p <;> rfl

/-- Soundness: a policy selects among the interpretations; it never invents. -/
theorem apply_sound {α : Type} (p : Policy) (r : Resolution α) (t : α)
    (h : apply p r = .ok t) : t ∈ r.interpretations := by
  cases p <;> cases r <;> simp_all [apply, Resolution.interpretations]

/-- On a real fold, every successful policy picks a member of the TRUE fiber:
    only gaps ever require an interpretation outside the preimage. -/
theorem ambiguous_policies_stay_in_fiber {α : Type} (p : Policy) (e l t : α)
    (h : apply p (.ambiguous e l) = .ok t) : t ∈ (Resolution.ambiguous e l).fiber := by
  cases p <;> simp_all [apply, Resolution.fiber]

/-- L6: `compatible` agrees with RFC 5545 on folds (first occurrence)... -/
theorem compatible_fold_is_earlier {α : Type} (e l : α) :
    apply .compatible (.ambiguous e l) = apply .earlier (.ambiguous e l) := rfl

/-- ...and on gaps (pre-gap offset = the later instant). -/
theorem compatible_gap_is_later {α : Type} (e l : α) :
    apply .compatible (.nonexistent e l) = apply .later (.nonexistent e l) := rfl

/-- Every non-reject policy is total. -/
theorem non_reject_total {α : Type} (p : Policy) (hp : p ≠ .reject) (r : Resolution α) :
    ∃ t, apply p r = .ok t := by
  cases p <;> cases r <;> simp_all [apply]

end SignoModel

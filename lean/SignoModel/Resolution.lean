/-!
# Local-time resolution (design §3, laws L5, L6, L10, decision D1)

Purpose: machine-checked statement of the central claim of the design:
resolving a civil (local) time to an instant is NOT a function. It has 0, 1 or
2 candidate instants, and a policy is the only way to pick one.

Instants are abstract (`α`); this layer models the *shape* of resolution, not
the tz database. The Rust implementation is tested against these shapes by
Hegel properties and checked against an independent oracle (Python zoneinfo).

Sources: Temporal `disambiguation` (compatible/earlier/later/reject);
RFC 5545 §3.3.5 (fold -> first occurrence, gap -> offset before the gap).
-/

namespace SignoModel

/-- Outcome of resolving a local datetime in a zone. `earlier`/`later` are the
    candidate instants in time order. In a gap both exist as *interpretations*
    (post-transition offset gives the earlier instant, pre-transition offset
    the later one), exactly as Temporal specifies. -/
inductive Resolution (α : Type) where
  | unique      (t : α)
  | ambiguous   (earlier later : α)   -- DST fold: wall time occurs twice
  | nonexistent (earlier later : α)   -- DST gap: wall time is skipped
  deriving Repr

/-- Temporal's disambiguation vocabulary. Signo's default is `reject` (D1). -/
inductive Policy where
  | reject | earlier | later | compatible
  deriving Repr, DecidableEq

/-- Why resolution refused. -/
inductive Refusal where
  | ambiguous | nonexistent
  deriving Repr, DecidableEq

/-- Candidate instants of a resolution (the fiber of the relation). -/
def Resolution.candidates {α : Type} : Resolution α → List α
  | .unique t          => [t]
  | .ambiguous e l     => [e, l]
  | .nonexistent e l   => [e, l]

/-- Apply a policy. -/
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

/-- The fiber has size 1 or 2 here, so the 0-case is "no resolution at all";
    in every case the fiber never exceeds 2 (L5). -/
theorem fiber_le_two {α : Type} (r : Resolution α) : r.candidates.length ≤ 2 := by
  cases r <;> simp [Resolution.candidates]

/-- L10 / D1: `reject` never guesses — success means the input was already unique. -/
theorem reject_never_guesses {α : Type} (r : Resolution α) (t : α)
    (h : apply .reject r = .ok t) : r = .unique t := by
  cases r <;> simp_all [apply]

/-- A unique resolution is policy-independent. -/
theorem unique_any_policy {α : Type} (p : Policy) (t : α) :
    apply p (.unique t) = .ok t := by
  cases p <;> rfl

/-- Soundness: whatever a policy returns is one of the real candidates —
    a policy can select, never invent. -/
theorem apply_sound {α : Type} (p : Policy) (r : Resolution α) (t : α)
    (h : apply p r = .ok t) : t ∈ r.candidates := by
  cases p <;> cases r <;> simp_all [apply, Resolution.candidates]

/-- L6: `compatible` agrees with the RFC 5545 rule on folds (first occurrence). -/
theorem compatible_fold_is_earlier {α : Type} (e l : α) :
    apply .compatible (.ambiguous e l) = apply .earlier (.ambiguous e l) := rfl

/-- L6: ...and on gaps (pre-gap offset = the later instant). -/
theorem compatible_gap_is_later {α : Type} (e l : α) :
    apply .compatible (.nonexistent e l) = apply .later (.nonexistent e l) := rfl

/-- Every non-reject policy is total: it always yields an instant. -/
theorem non_reject_total {α : Type} (p : Policy) (hp : p ≠ .reject) (r : Resolution α) :
    ∃ t, apply p r = .ok t := by
  cases p <;> cases r <;> simp_all [apply]

end SignoModel

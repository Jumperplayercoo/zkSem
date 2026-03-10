# Conversion Notes

This suite contains Circom-convertible analogs of bug classes from:
- 0xPARC zk-bug-tracker (Bugs in the Wild + Common Vulnerabilities)
- Circomspect analysis passes

## Added in this expansion

- `BIGINT-01` -> BigMod-style missing bit-length guard analog.
- `DIV-01` -> unconstrained division pattern (`c <-- a / b; c*b===a` without non-zero divisor guard).
- `BINSUM-01` -> side-effect-free assignment pattern.
- `UOUT-01` -> unconstrained output assignment pattern.
- `UCOMP-01` -> instantiated component output not constrained.
- `MACI-01` -> ProcessMessages-style index range omission analog.
- `LESS-01` -> unconstrained LessThan input range pattern.
- `PUB-02` -> unused public input variant.
- `BIGLESS-01` -> BigLessThan output not checked.
- `SEMA-01` -> group/range guard omission analog.

## Existing converted set

- `MIMC-01`
- `PAIR-01`
- `AZTEC-01`
- `MUX-01`
- `ZKDROPS-01`
- `DF-01`
- `PUB-01`

## Scope boundary

The following classes are not directly representable as pure Circom circuit bugs in this harness and are modeled (at best) via analogs:

- verifier implementation bugs (e.g. Aztec Plonk verifier 0 bug)
- trusted setup failures
- Fiat-Shamir / Frozen Heart protocol transcript failures
- smart-contract concurrency / state-race bugs
- non-Circom proving system implementation bugs (Halo2/PIL/ROM-level) unless translated into a Circom analog pattern

Use these cases as reproducible circuit-level proxies for semantic classes, not 1:1 full-protocol reproductions.

## Added in second wave

- ZKKIT-01 -> missing zero leaf range check analog.
- NIGHT-01 -> missing nullifier field range check analog.
- STEALTH-01 -> nondeterministic nullifier analog (index/signature domain not tightly constrained).
- PLONK0-01 -> verifier point-validity omission analog.
- FROZEN-01 -> Fiat-Shamir challenge not bound to proof relation analog.
- TRUSTED-01 -> trusted setup leak analog (setup-like value exposed but unused).
- ZKEMAIL-01 -> missing byte-range guard analog.
- SUMMA-01 -> unconstrained constant assignment analog.
- POLYDIV-01 -> missing remainder-check enforcement analog.
- PSEMOD-01 -> modulo overflow guard omission analog.
- CLEAN-01 -> clean control circuit expected to produce zero unique failures.

## Added in third wave

- BRANCH-01 -> branch/selector-style logic without booleanity guard on `flag`.
- FLOW-01 -> balance/amount arithmetic without explicit range constraints (underflow-risk analog).
- ASSIGN-02 -> assignment-only division alias without explicit binding constraints.
- MOC-02 -> multi-comparator output-check omission variant.


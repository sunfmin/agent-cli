Every function of every pure package is checked by a prover of refinement types.

A pure package opts in to the prover, and the gate requires every function of every such package proved, none exempted. A tool that does not use the prover yet is moved onto it by a change of its own, never as a side effect of another.

## What to refine

- Refine two kinds of rule: **bounds** (never negative, never past a limit) and **order** (this step only after that one; this step last).
- Know its edge. The prover proves what a call requires, not that the call happens: make the last step the only thing that can produce the return value.
- The proof starts at what the effect package reports, not at the world: refine what crosses into the pure package, and let the effect package refuse what does not fit.
- Let the type that knows a limit make what depends on it: an index refined by a row's width, made only by the header that has that width, needs no bounds check where it is used; a conversion that takes a value refined by its kind cannot be written across kinds.
- State a struct's rule as its invariant (an id below the next id, a version that moves up by exactly one) and let only one method change it.
- What the prover cannot say, say with a property test, its strategy started at the edges random input rarely reaches (a bound, a DST transition found from the zone's offsets), or a broken rule stays green.
- Write the refinement before the body that meets it, and run the prover to see it refuse the code as it stands, or a broken body (a limit one past, an empty value let through, swapped arms, a missing item answered `Ok`): a refinement never seen to fail proves nothing new.
- Refine the tool's own decisions, not only the skeleton's exit code: a pure package whose every refinement is the skeleton's is drift, `refinement`, which the generator's `doctor` names with the package's public functions. "Every function checked" then proves only that nothing overflows. Refine what the tool decides: a limit, a count, a transition, a refusal. A tool that keeps this rule otherwise declares it as a `[[departure]]` ([alignment](help:alignment)).
- Where the prover knows no length of a text, bound the text by a type whose only constructor checks it, refined by its length.
- The prover may not infer a relation between two counters a loop moves (`open + done == i`): keep one counter and derive the other (`len - finished`).

## When a function does not verify

No exemptions. Never exempt a function from the prover, never move a function out of a pure package to escape the check, and never edit the gate or the prover's run to accept an exemption: an exempted function is unproved while the gate says otherwise. Never hide code from the prover behind a condition of its own either.

- Read the failing obligation: which refinement, at which call.
- Strengthen the precondition the caller can prove, split the function so each part states what it needs, or change the type so the bad case cannot be built.
- Where the prover cannot see through a library's test of a range, state the bound as a pattern, or as a helper refined to answer the comparison.
- Under strict overflow checking, prefer saturating arithmetic and splitting a text at a separator to index arithmetic in loop and string code: they pass with no refinement work and loosen nothing.
- Where the prover crashes or cannot read a construct, write it plainly: a loop, an insert, a hand-written implementation.
- A query past its timeout is split or re-stated, never given more time.

## The toolchain

- The prover is the one installed on the machine, never one the tool builds itself. A missing or older prover is refused, naming the line that installs it, and is never a reason to skip the proof.
- The prover's flags are written once, the same for a run by hand as for the gate ([gate](help:gate)).
- A run of the prover ends, green or red, with each pure package's own verdict, one line each, or why it has none.

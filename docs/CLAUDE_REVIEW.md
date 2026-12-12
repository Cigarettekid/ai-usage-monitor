# P-004a · Independent review before implementation

Claude Opus, review Astra's V1.0 proposal as the engineer who would build and maintain it. Give the owner a candid assessment before any coding. No plan approval has been given.

Follow [CLAUDE.md](../CLAUDE.md) and the shared session protocol. Verify the planning branch and exact HEAD. Inspect the diff against dev. Use the [index](INDEX.md) to compare the latest decisions, requirements, design, evidence, security controls, budgets, acceptance cases and task order. Form your own view before comparing it with Astra's self-review.

## Questions to investigate

- Which provider claims hold up against current official documentation? Check subscription detection, identity, quota scope, reset semantics and freshness. Explain what the accepted passive Claude fallback can realistically deliver if identity or observation time is missing.
- Can the proposed Windows stack meet the total resource budget including helper processes? Assess gaming, training, fullscreen behavior and smooth popup motion. Identify what only a later prototype could prove.
- Where could data mix across accounts, leak, be lost or appear more current than it is? Examine the tradeoffs of indefinite local history and deletion.
- What would you simplify, keep or change? Compare a credible alternative if it improves a concrete tradeoff. Identify missing tests, conflicting requirements, unnecessary complexity and work that should change order.

## Report and stop

Lead with your recommendation for the owner and the reasons behind it. Prioritize blockers, important risks and optional refinements. For each material finding cite the file and section, evidence, user impact, proposed correction and smallest useful verification. Distinguish verified facts, assumptions and unknowns. Cite dated primary sources for external claims, or flag what you could not verify. Include strengths and explain disagreements with Astra. Ask only questions that would change a decision.

Use read-only inspection of the plan and public documentation. Preserve the review in project/reviews/ and update only the shared session records required by [workflow](../PROJECT_WORKFLOW.md). Record the reviewed commit, checks actually run and limitations. Leave the proposed design unchanged for discussion.

No implementation, prototypes, dependency installation, provider execution, account access, settings changes, branch integration or push. Present the findings to the owner and stop, even if you recommend proceeding. A recommendation does not authorize the next task.

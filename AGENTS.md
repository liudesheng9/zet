Owner: Xingtong Chen

## Agent skills

### Issue tracker

Issues and PRDs are tracked in GitHub Issues for `liudesheng9/zet` using the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Use the canonical triage label vocabulary configured for this repository. See `docs/agents/triage-labels.md`.

### Domain docs

This is a single-context repository with one root `CONTEXT.md`. See `docs/agents/domain.md`.

## Wiki

The developer wiki is `docs/wiki/`: one doc per functional block, listed in `docs/wiki/README.md`. Read the block doc before you change a block. When you change code, update its block doc in the same commit (project-wiki skill); `node ~/.claude/skills/project-wiki/scripts/wiki.mjs check` lists stale blocks.

## Workflows

**★ RESTART POINT: read `docs/agents/digest-job-map.md` first. ★** It is the job map of the digest and idea-grow workflows: every DeepSeek job, what one subagent covers, how many messages it gets, and which rows have a proposed change waiting. Keep it true in the same commit as any job change.

**★ SWARM RESTART POINT: read `docs/agents/zt-econ-digest-swarm-job-map.md` first for `/zt-econ-digest-swarm`. ★** It is the job map of the Antigravity swarm economics digest workflow (`C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\`): every stage (Steps 0–7d), model & effort assignment (`gemini-4-hydrogen-high` default workers; `gemini-4-neon-medium` for Step 2.5 `model-map`), fixed job unit sizes, wave patterns, and commit gates. Keep it true alongside `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\references\job-map.md`.

**★ MATH SWARM RESTART POINT: read `docs/agents/zt-math-digest-swarm-job-map.md` first for `/zt-math-digest-swarm`. ★**

**★ HISTORY SWARM RESTART POINT: read `docs/agents/zt-history-digest-swarm-job-map.md` first for `/zt-history-digest-swarm`. ★**

Before you change or run a digest or idea-grow workflow, read `docs/agents/workflow-principles.md`: the user's working rules, the failure classes met on live runs, and the release discipline.

Before you lower a workflow's token cost, resize its jobs, or change what a DeepSeek job is told, read `docs/digest-cost-experience.md`: the measuring method, the cost evidence, and the next candidates.

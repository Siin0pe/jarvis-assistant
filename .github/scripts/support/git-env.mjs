// Environment for tests that run `git` in a temporary repository.
//
// Inside a `pre-push` hook (especially in a git worktree), git exports
// `GIT_DIR` and sibling `GIT_*` variables pointing at the caller's repository.
// Without clearing them, `git init` / `git add` / `git commit` / `git config`
// inside a temporary directory operate on the caller's real worktree instead.
// Shared leaf for the CI script tests (docs/rules/code.md, « Module layout »).

/**
 * Returns a copy of `base` with every `GIT_*` variable removed, plus `extra`.
 *
 * @param {Record<string, string | undefined>} [extra] Variables to set on top.
 * @param {Record<string, string | undefined>} [base] Source environment.
 * @returns {Record<string, string | undefined>}
 */
export function cleanGitEnv(extra = {}, base = process.env) {
  const env = {};
  for (const [key, value] of Object.entries(base)) {
    if (!/^GIT_/i.test(key)) {
      env[key] = value;
    }
  }
  return { ...env, ...extra };
}

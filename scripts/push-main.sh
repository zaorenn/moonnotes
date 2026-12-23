#!/bin/sh
# Push this worktree's branch to main, however many others push at the same time:
#   scripts/push-main.sh            (commit first; untracked files may stay)
# 1. Rebase onto origin/main and have the pre-push hook check the result, outside the push queue.
# 2. Queue for the push lock (/tmp/moonnotes-push.lock, the one the hook takes); inside it fetch, rebase
#    again if main moved meanwhile and push. The hook reuses step 1's result when the commits that came
#    in touched none of the same files, so the queue holds each push for seconds, not a check.
# A push turned away because main moved is rebased and tried again; a conflict, or a check that fails
# on an unmoved main, stops with the reason. A branch that already merged main merges it again instead
# of rebasing. Exit 0 pushed, 1 check failed, 2 conflict or other trouble.
set -u
# MOONNOTES_PUSH_REMOTE / MOONNOTES_PUSH_LOCK: another remote and lock, for trying the script out.
remote="${MOONNOTES_PUSH_REMOTE:-origin}"; lock="${MOONNOTES_PUSH_LOCK:-/tmp/moonnotes-push.lock}"
self="$(cd "$(dirname "$0")" && pwd)/$(basename "$0")"
cd "$(git rev-parse --show-toplevel)" || exit 2
say() { printf 'push-main: %s\n' "$*" >&2; }
[ -z "$(git status --porcelain --untracked-files=no)" ] || { say "Uncommitted changes: commit them first, then push."; exit 2; }
[ -d "$(git rev-parse --git-path rebase-merge)" ] || [ -d "$(git rev-parse --git-path rebase-apply)" ] && { say "This worktree has an unfinished rebase: finish it first."; exit 2; }
# fetch and rebase onto origin/main; a conflict aborts the rebase and lists the files
sync() {
  git fetch -q "$remote" main || { say "fetch failed"; return 2; }
  git merge-base --is-ancestor "$remote/main" HEAD && return 0
  # A branch that already merged main (a long-lived one) takes main by merging again: a rebase would replay its history.
  if [ -n "$(git rev-list --merges -n 1 "$remote/main..HEAD")" ]; then
    if ! git merge -q --no-edit "$remote/main" >/dev/null 2>&1; then
      files="$(git diff --name-only --diff-filter=U | tr '\n' ' ')"; git merge --abort
      say "merging $(git rev-parse --short "$remote/main") conflicts: $files. Put back; resolve by hand and run again."; return 2
    fi
    say "already merged $(git rev-parse --short "$remote/main")"; return 0
  fi
  if ! git rebase -q "$remote/main" >/dev/null 2>&1; then
    files="$(git diff --name-only --diff-filter=U | tr '\n' ' ')"; git rebase --abort
    say "rebasing onto $(git rev-parse --short "$remote/main") conflicts: $files. Put back; resolve by hand and run again."; return 2
  fi
  say "already on $(git rev-parse --short "$remote/main")"
}
hook="$(git rev-parse --git-path hooks/pre-push)"
if [ -z "${MOONNOTES_PUSH_LOCKED:-}" ]; then
  sync || exit $?
  [ "$(git rev-list --count "$remote/main..HEAD")" -gt 0 ] || { say "Nothing to push."; exit 0; }
  if [ -x "$hook" ]; then
    say "Checking $(git rev-parse --short HEAD) first (without holding the push queue)…"
    printf 'HEAD %s refs/heads/main %s\n' "$(git rev-parse HEAD)" "$(git rev-parse "$remote/main")" |
      MOONNOTES_PUSH_LOCKED=1 MOONNOTES_PRECHECK=1 "$hook" "$remote" "$(git remote get-url "$remote")" || { say "The checks failed: not pushed."; exit 1; }
  fi
  say "Waiting for the push lock…"
  MOONNOTES_PUSH_LOCKED=1 exec lockf -k "$lock" "$self" "$@"
fi
# Inside the lock (the hook sees MOONNOTES_PUSH_LOCKED and doesn't queue again).
n=0
while :; do
  n=$((n + 1))
  sync || exit $?
  [ "$(git rev-list --count "$remote/main..HEAD")" -gt 0 ] || { say "Nothing to push."; exit 0; }
  seen="$(git rev-parse "$remote/main")"
  if git push -q "$remote" HEAD:main; then say "Pushed main: $(git rev-parse HEAD) (try $n)"; exit 0; fi
  git fetch -q "$remote" main
  if [ "$(git rev-parse "$remote/main")" = "$seen" ]; then say "The push failed and main has not moved: see the output above."; exit 1; fi
  [ $n -lt 20 ] || { say "main moved on each of $n tries: stopping."; exit 2; }
  say "main has moved on: rebasing and pushing again…"
done

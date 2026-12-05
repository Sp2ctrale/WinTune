#!/bin/sh
# pre-push: refuses any push to main (the free plan does not protect it on
# the GitHub side). Changes go through a branch and a PR.
# git passes one line per ref: <local ref> <local sha> <remote ref> <remote sha>
while read -r _local_ref _local_sha remote_ref _remote_sha; do
  case "$remote_ref" in
    refs/heads/main|refs/heads/master)
      echo "Push to ${remote_ref#refs/heads/} refused: go through a branch and a PR." >&2
      exit 1
      ;;
  esac
done
exit 0

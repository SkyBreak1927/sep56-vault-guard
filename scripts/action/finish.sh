#!/usr/bin/env bash
# The last step of action.yml: ends with the exit code of the checker.
set -euo pipefail

case "$EXIT_CODE" in
  0) echo 'No check failed and none was inconclusive.' ;;
  1)
    if [[ $INPUT_FAIL_ON_FAIL == false ]]; then
      echo '::warning::At least one check is FAIL. fail-on-fail is false, so the job goes on.'
      exit 0
    fi
    echo '::error::At least one check is FAIL. See the job summary.'
    ;;
  2) echo '::error::The checks did not run. See the job summary for the reason and the fix.' ;;
  3) echo '::error::No check is FAIL, but at least one is INCONCLUSIVE. See the job summary.' ;;
  *) echo '::error::Unexpected exit code.'; exit 2 ;;
esac
exit "$EXIT_CODE"

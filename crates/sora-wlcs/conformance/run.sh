#!/usr/bin/env bash
#
# Run the WLCS conformance subset against sora's integration module and
# compare the result to the expected-failures allowlist.
#
# Usage:
#   run.sh <path-to-wlcs-binary> [path-to-libsora_wlcs.so]
#
# Environment overrides:
#   WLCS_BIN      — wlcs binary (overrides arg 1)
#   SORA_WLCS_SO  — cdylib path (overrides arg 2)
#   SORA_BIN      — sora binary the module spawns (default: repo target/debug/sora)
#   SORA_WLCS_HEADLESS — 1 (default) runs the whole gate inside a headless
#                  cage instance (wlroots) so test windows never pop up on
#                  the user's session; 0 runs against the current session.
#                  Requires `cage` on PATH; falls back with a warning.
#
# The wlcs runner is a separate C++ binary (https://github.com/canonical/wlcs);
# pass its path in. The cdylib defaults to target/debug/libsora_wlcs.so.
#
# Exit status:
#   0  every non-allowlisted test passed (allowlisted ones may fail)
#   1  a non-allowlisted test failed (regression), OR an allowlisted test
#      passed (stale entry — promote it out of expected-failures.txt)
#   2  usage / environment error

set -uo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$here/../../.." && pwd)"

wlcs_bin="${WLCS_BIN:-${1:-}}"
cdylib="${SORA_WLCS_SO:-${2:-$repo_root/target/debug/libsora_wlcs.so}}"
sora_bin="${SORA_BIN:-$repo_root/target/debug/sora}"

if [[ -z "$wlcs_bin" || ! -x "$wlcs_bin" ]]; then
    echo "error: wlcs binary not found/executable: '${wlcs_bin:-<unset>}'" >&2
    echo "usage: run.sh <path-to-wlcs-binary> [path-to-libsora_wlcs.so]" >&2
    exit 2
fi
if [[ ! -f "$cdylib" ]]; then
    echo "error: cdylib not found: '$cdylib' (build with: cargo build -p sora-wlcs)" >&2
    exit 2
fi
if [[ ! -x "$sora_bin" ]]; then
    echo "error: sora binary not found: '$sora_bin' (build with: cargo build -p sora)" >&2
    exit 2
fi
export SORA_BIN="$sora_bin"

# Headless parent compositor: the gate spawns one sora per test; on a real
# session those windows pop up and steal focus. When `cage` is available
# (and SORA_WLCS_HEADLESS != 0) run everything inside a headless cage
# instance instead — the integration module symlinks the parent socket from
# WAYLAND_DISPLAY/XDG_RUNTIME_DIR, so exporting those two variables here is
# enough to redirect every spawned sora at cage.
cage_pid=""
cage_dir=""
if [[ "${SORA_WLCS_HEADLESS:-1}" != "0" ]] && command -v cage > /dev/null 2>&1; then
    cage_dir="$(mktemp -d)"
    WLR_BACKENDS=headless WLR_RENDERER_ALLOW_SOFTWARE=1 \
        XDG_RUNTIME_DIR="$cage_dir" cage -d > "$cage_dir/cage.log" 2>&1 &
    cage_pid=$!
    for _ in $(seq 1 50); do
        [[ -S "$cage_dir/wayland-0" ]] && break
        sleep 0.1
    done
    if [[ ! -S "$cage_dir/wayland-0" ]]; then
        echo "error: headless cage did not create a socket in $cage_dir" >&2
        exit 2
    fi
    export XDG_RUNTIME_DIR="$cage_dir"
    export WAYLAND_DISPLAY=wayland-0
    echo ">> headless cage parent: pid $cage_pid ($cage_dir)"
else
    echo ">> note: no headless cage (SORA_WLCS_HEADLESS=0 or cage missing); running on the current session"
fi

filter="$(grep -vE '^\s*(#|$)' "$here/test-filter.txt" | head -n1)"

# Normalize the allowlist to sorted, comment-stripped test names.
expected="$(grep -vE '^\s*(#|$)' "$here/expected-failures.txt" | sort -u)"

log="$(mktemp)"
trap 'rm -f "$log"; [[ -n "$cage_pid" ]] && kill "$cage_pid" 2>/dev/null; [[ -n "$cage_dir" ]] && rm -rf "$cage_dir"' EXIT

args=("$cdylib")
[[ -n "$filter" ]] && args+=("--gtest_filter=$filter")

echo ">> wlcs $cdylib ${filter:+--gtest_filter=$filter}"
"$wlcs_bin" "${args[@]}" >"$log" 2>&1
echo ">> wlcs exited $?"

# Distinct failing test names. gtest prints `[  FAILED  ] Suite.Test/0`
# both inline (with a " (N ms)" suffix) and again in the trailing summary
# (with ", where GetParam()..."); strip either suffix and dedup. The
# summary also contains count lines like `[  FAILED  ] 3 tests failed:` —
# test names never contain spaces or commas, so those get dropped here.
actual="$(grep -E '^\[  FAILED  \] ' "$log" \
    | sed -E 's/^\[  FAILED  \] //; s/,? where.*//; s/ \([0-9]+ ms\)//' \
    | grep -E '^[^[:space:],]+$' \
    | sort -u)"

passed_count="$(grep -cE '^\[       OK \] ' "$log")"

# regressions = failed but not allowlisted; stale = allowlisted but didn't fail.
regressions="$(comm -23 <(printf '%s\n' "$actual") <(printf '%s\n' "$expected"))"
stale="$(comm -13 <(printf '%s\n' "$actual") <(printf '%s\n' "$expected"))"

# `stale` includes allowlisted tests that PASSED *or* were filtered/SKIPPED.
# Only flag ones that actually ran and passed, to avoid false alarms when
# the filter doesn't select an allowlisted test.
unexpected_pass=""
while IFS= read -r t; do
    [[ -z "$t" ]] && continue
    if grep -qE "^\[       OK \] ${t//\//\\/}( |\$)" "$log"; then
        unexpected_pass+="$t"$'\n'
    fi
done <<<"$stale"

echo
echo "== WLCS conformance =="
echo "passed:            $passed_count"
echo "expected failures: $(grep -cvE '^\s*(#|$)' "$here/expected-failures.txt")"

status=0
if [[ -n "${regressions//[$'\n']/}" ]]; then
    echo
    echo "REGRESSIONS (failed, not in allowlist):"
    printf '  %s\n' $regressions
    status=1
fi
if [[ -n "${unexpected_pass//[$'\n']/}" ]]; then
    echo
    echo "UNEXPECTED PASSES (in allowlist but now passing — remove them):"
    printf '  %s\n' $unexpected_pass
    status=1
fi

if [[ $status -eq 0 ]]; then
    echo
    echo "OK: all non-allowlisted tests passed."
fi
exit $status
#!/usr/bin/env bash
# usage: run-step.sh <logname> <crate-dir> <cmd...>
# Tees the command, toolchain, timestamps and exit code into logs/<logname>.log.
# Timestamps use Asia/Shanghai (UTC+8).
set -o pipefail
root="$(cd "$(dirname "$0")" && pwd)"
log="$root/logs/$1.log"
dir="$2"
shift 2
mkdir -p "$(dirname "$log")"

if [ -z "${RUSTUP_TOOLCHAIN:-}" ] && rustup toolchain list 2>/dev/null | grep -q '^1.99.0'; then
  export RUSTUP_TOOLCHAIN=1.99.0
fi
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
export CARGO_TARGET_DIR="$root/target"
export TZ=Asia/Shanghai
export RUST_BACKTRACE="${RUST_BACKTRACE:-1}"
export DISPLAY="${DISPLAY:-:1}"
# Do not pin a Vulkan ICD or force software GL. A machine with a hardware GPU
# should be free to pick it. Set INLINE_SOFTWARE=1 to reproduce the lavapipe run.
if [ "${INLINE_SOFTWARE:-}" = "1" ]; then
  export LIBGL_ALWAYS_SOFTWARE=1
  export WGPU_BACKEND="${WGPU_BACKEND:-vulkan}"
  if [ -z "${VK_DRIVER_FILES:-}" ] && [ -f /usr/share/vulkan/icd.d/lvp_icd.json ]; then
    export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
  fi
fi

{
  echo "# start: $(date '+%F %T %Z %z')"
  echo "# tz_note: Asia/Shanghai (UTC+8)"
  echo "# cwd: $dir"
  echo "# toolchain: $(rustc -V) | $(cargo -V)"
  echo "# env: RUSTUP_TOOLCHAIN=${RUSTUP_TOOLCHAIN:-<unset>} CARGO_BUILD_JOBS=$CARGO_BUILD_JOBS RUST_BACKTRACE=$RUST_BACKTRACE"
  echo "# display: DISPLAY=${DISPLAY:-<unset>} WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-<unset>}"
  echo "# gpu: WGPU_BACKEND=${WGPU_BACKEND:-<unset>} LIBGL_ALWAYS_SOFTWARE=${LIBGL_ALWAYS_SOFTWARE:-<unset>} VK_DRIVER_FILES=${VK_DRIVER_FILES:-<unset>} INLINE_SOFTWARE=${INLINE_SOFTWARE:-<unset>}"
  if [ -e /dev/dri ]; then
    echo "# dri: $(ls /dev/dri | tr '\n' ' ')"
  else
    echo "# dri: absent"
  fi
  echo "\$ $*"
  (cd "$dir" && "$@") 2>&1
  rc=$?
  echo "# exit_code: $rc"
  echo "# end: $(date '+%F %T %Z %z')"
  exit "$rc"
} 2>&1 | tee "$log"

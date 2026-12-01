#!/usr/bin/env bash
# Run the §6 checks. Each step is its own tee log. A non-zero exit does not stop the rest.
set +e
root="$(cd "$(dirname "$0")" && pwd)"
cd "$root"
chmod +x "$root/run-step.sh" "$root/citation-lock.sh"

failed=0
run() {
  local name="$1"
  shift
  echo "===== $name ====="
  bash "$root/run-step.sh" "$name" "$root" "$@"
  local rc=$?
  echo "===== $name exit=$rc ====="
  if [ "$rc" -ne 0 ]; then
    failed=$((failed + 1))
  fi
}

run 01-cargo-tree-bevy cargo tree -i bevy
run 02-cargo-tree-parley cargo tree -i parley
run 03-item12-citation bash ./citation-lock.sh
run 04-cargo-build-examples cargo build --examples

# --no-pipeline: on this VM's lavapipe, DefaultPlugins' pipelined rendering returned an
# all-zero Screenshot while the same scene without PipelinedRenderingPlugin showed the
# text glyphs. The official example is still run unmodified, with pipelined rendering on.
probe() {
  local name="$1"
  shift
  run "$name" cargo run --example probe -- --no-pipeline "$@"
}

probe 05-item1-official-metrics --item 1 --frames 18 --case default
# xwininfo only lists X11 windows. Force the X11 backend so a Wayland session
# does not open a native window this loop cannot see. Needs DISPLAY.
run 06-item1-official-example bash -c '
  set +e
  export WINIT_UNIX_BACKEND=x11
  echo "OBS official_backend=WINIT_UNIX_BACKEND=x11 reason=xwininfo only sees X11 windows"
  cargo run --example inline_image &
  pid=$!
  echo "OBS official_example_pid=$pid"
  for i in $(seq 1 45); do
    if ! kill -0 "$pid" 2>/dev/null; then
      wait "$pid"
      status=$?
      echo "OBS official_example_exited_early status=$status"
      exit "$status"
    fi
    tree="$(xwininfo -root -tree 2>/dev/null || true)"
    if printf "%s" "$tree" | grep -E -q "inline_image|\"inline_image\""; then
      echo "OBS official_window_seen iteration=$i"
      printf "%s\n" "$tree" | head -100
      sleep 2
      if command -v xwd >/dev/null; then
        xwd -display "${DISPLAY:-:1}" -root -silent -out logs/item01-official-root.xwd \
          && echo "OBS official_xwd logs/item01-official-root.xwd" \
          || echo "OBS official_xwd_failed"
      else
        echo "OBS official_xwd not_installed"
      fi
      kill -TERM "$pid" 2>/dev/null || true
      sleep 2
      kill -KILL "$pid" 2>/dev/null || true
      wait "$pid"
      echo "OBS official_example_stopped_after_window"
      exit 0
    fi
    sleep 2
  done
  echo "OBS official_example_timeout_without_matching_window"
  xwininfo -root -tree 2>/dev/null | head -80 || true
  kill -TERM "$pid" 2>/dev/null || true
  sleep 2
  kill -KILL "$pid" 2>/dev/null || true
  wait "$pid"
  exit 124
'

probe 07-item2-load --item 2 --frames 24 --case load
probe 08-item2-transparent-mutated --item 2 --frames 18 --case mutated
probe 09-item3-sizes-and-zero --item 3 --frames 12 --case all
probe 10-item3-both-screenshot --item 3 --frames 16 --case both
probe 11-item4-tint-flip --item 4 --frames 16 --case tint-flip
probe 12-item5-default-vs-inflow --item 5 --frames 14 --case default
probe 13-item6-text2d-box-sprite --item 6 --frames 16 --case with-sprite --with-sprite
probe 14-item6-text2d-box-no-sprite --item 6 --frames 12 --case no-sprite --no-sprite
probe 15-item7-text2d-image --item 7 --frames 18 --case with-sprite --with-sprite
probe 16-item8-scale1 --item 8 --frames 14 --case scale1 --window-scale 1 --ui-scale 1
probe 17-item8-window-scale2 --item 8 --frames 14 --case window-scale2 --window-scale 2 --ui-scale 1
probe 18-item8-ui-scale2 --item 8 --frames 14 --case ui-scale2 --window-scale 1 --ui-scale 2
probe 19-item8-both-scale2 --item 8 --frames 14 --case both-scale2 --window-scale 2 --ui-scale 2
probe 20-item9-schedule --item 9 --frames 10 --case schedule
probe 21-item10-textspan-child --item 10 --frames 14 --case child --with-sprite
probe 22-item11-pick-box --item 11 --frames 14 --case box
probe 23-item11-pick-glyph --item 11 --frames 14 --case glyph

echo "OBS run_experiments_finished failed=$failed"
if [ "$failed" -ne 0 ]; then
  exit 1
fi
exit 0

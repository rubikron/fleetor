#!/usr/bin/env bash
# A fake pane that can act (docs/ui-testing.md, layer 3). It runs
# $FLEETOR_PANE_SCRIPTS/<pane>.sh once, inside the pane, so the hub accepts the
# fleet verbs it calls (#94); then it echoes like fake-pane.sh. Test-only.
echo "fake-pane ${FLEETOR_PANE:-unnamed} ready"
printf '\033]7501;state=idle:app=codex\033\\'
script="${FLEETOR_PANE_SCRIPTS:-$(dirname "$0")/scripts}/${FLEETOR_PANE:-none}.sh"
if [ -f "$script" ]; then
  for _ in 1 2 3 4 5 6 7 8 9 10; do [ -S "${FLEET_SOCKET:-}" ] && break; sleep 0.5; done
  bash "$script"
fi
while IFS= read -r line; do
  echo "echo: $line"
done

#!/usr/bin/env bash
# Sequential native grove A/B handoff. See grove-integration.md.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
usage() {
  cat <<'USAGE'
usage: profiling/grove-integration.sh [--dry-run] [--collector tracy|metal]
       [--current /absolute/maybraid] [--baseline /absolute/maybraid-ad49bf2]
       [--repeats N] [--full-shadows] [--out /absolute/captures]
Runs canopy-noon and biome-traverse, forward then reverse arms, shadows off
and optionally full. Current binary supplies both legacy and current GPU arms.
USAGE
}
dry=0; collector="${GROVE_BENCH_COLLECTOR:-tracy}"; current="${GROVE_BENCH_CURRENT:-${MAYBRAID_BIN:-$root/target/release/maybraid}}"
baseline="${GROVE_BENCH_BASELINE:-}"; repeats="${GROVE_BENCH_REPEATS:-3}"; full="${GROVE_BENCH_FULL:-0}"
out="${GROVE_BENCH_OUT:-${MAYBRAID_TRACY_CAPTURES:-$root/profiling/captures/grove-integration-$(date -u +%Y%m%dT%H%M%SZ)}}"
while (($#)); do
  case "$1" in
    --dry-run) dry=1; shift ;;
    --full-shadows) full=1; shift ;;
    --collector|--current|--baseline|--repeats|--out)
      (($# >= 2)) || { usage >&2; exit 2; }
      case "$1" in
        --collector) collector="$2" ;; --current) current="$2" ;;
        --baseline) baseline="$2" ;; --repeats) repeats="$2" ;; --out) out="$2" ;;
      esac
      shift 2 ;;
    --help|-h) usage; exit 0 ;;
    *) usage >&2; exit 2 ;;
  esac
done
[[ "$collector" == tracy || "$collector" == metal ]] || { usage >&2; exit 2; }
[[ "$repeats" =~ ^[1-9][0-9]*$ ]] || { echo 'repeats must be positive' >&2; exit 2; }
for path in "$current" "$out"; do
  [[ "$path" == /* ]] || { echo 'binary/output paths must be absolute' >&2; exit 2; }
done
[[ -z "$baseline" || "$baseline" == /* ]] || { echo 'baseline must be absolute' >&2; exit 2; }
source "$root/profiling/resolve-script.sh"
for scenario_name in canopy-noon biome-traverse; do resolve_script "$scenario_name"; done
cd "$root"
if (( ! dry )) && [[ "${GROVE_BENCH_REEXEC:-}" != 1 ]]; then
  # metal-flight's existing full-argv guard also inspects parents. Keep binary
  # paths out of this wrapper's argv so --current cannot look like a live game.
  export GROVE_BENCH_REEXEC=1 GROVE_BENCH_COLLECTOR="$collector"
  export GROVE_BENCH_CURRENT="$current" GROVE_BENCH_BASELINE="$baseline"
  export GROVE_BENCH_REPEATS="$repeats" GROVE_BENCH_FULL="$full" GROVE_BENCH_OUT="$out"
  exec bash "$root/profiling/grove-integration.sh"
fi
if (( ! dry )); then
  # Atomic, machine-wide lock, shared by Tracy/Metal and all checkouts.
  lock="/tmp/maybraid-grove-integration.lock"
  if ! mkdir "$lock" 2>/dev/null; then
    echo "refusing concurrent run: $lock (inspect its pid before removing a stale lock)" >&2
    exit 3
  fi
  printf '%s\n' "$$" > "$lock/pid"
  trap 'rm -f "$lock/pid"; rmdir "$lock"' EXIT
  for bin in "$current" ${baseline:+"$baseline"}; do
    [[ -x "$bin" ]] || { echo "missing executable: $bin" >&2; exit 2; }
  done
  command -v python3 >/dev/null
  command -v tracy-capture >/dev/null || { echo 'enter nix develop (tracy-capture missing)' >&2; exit 2; }
  if [[ "$collector" == tracy ]]; then
    command -v tracy-csvexport >/dev/null
  else
    [[ "$(uname -s)" == Darwin && -x /usr/bin/xctrace ]] || { echo 'Metal needs native macOS + Xcode' >&2; exit 2; }
  fi
  mkdir -p "$out"
  # Flight launcher commit metadata describes this checkout, not a saved binary.
  python3 - "$current" "$baseline" "$out/benchmark-binaries.json" <<'PY'
import hashlib, json, pathlib, subprocess, sys
current, baseline, output = sys.argv[1:]
rows = []
for arm, name in [('legacy/current-gpu', current), ('baseline-ad49bf2-gpu', baseline)]:
    if name:
        path = pathlib.Path(name)
        with path.open('rb') as stream:
            hasher = hashlib.sha256()
            for block in iter(lambda: stream.read(1024 * 1024), b''):
                hasher.update(block)
            digest = hasher.hexdigest()
        rows.append(dict(arm=arm, path=str(path.resolve()), sha256=digest))
pathlib.Path(output).write_text(json.dumps(dict(binaries=rows,
    checkout=subprocess.check_output(['git', 'rev-parse', 'HEAD'], text=True).strip(),
    dirty=bool(subprocess.check_output(['git', 'status', '--porcelain'], text=True))), indent=2)+'\n')
PY
fi
check_idle() {
  # Inspect executable names, not argv: this wrapper's --baseline argument must
  # not be mistaken for a running baseline game. Also recognize arbitrary saved names.
  python3 - "$current" "$baseline" <<'PYIDLE'
import pathlib, subprocess, sys
names = {pathlib.Path(path).name for path in sys.argv[1:] if path}
names.update(('tracy', 'tracy-profiler', 'tracy-capture', 'xctrace'))
live = []
for line in subprocess.check_output(['ps', '-axo', 'pid=,comm='], text=True).splitlines():
    parts = line.strip().split(None, 1)
    if len(parts) == 2:
        name = pathlib.Path(parts[1]).name
        if name in names or name.startswith('maybraid'):
            live.append(line.strip())
if live:
    print('refusing concurrent game/profiler processes:\n'+'\n'.join(live), file=sys.stderr)
    sys.exit(3)
PYIDLE
}

shadows=(off)
if ((full)); then shadows+=(full); fi
forward=(legacy)
if [[ -n "$baseline" ]]; then forward+=(baseline-ad49bf2-gpu); fi
forward+=(current-gpu)
for shadow in "${shadows[@]}"; do
  quality=off; canopy=off
  if [[ "$shadow" == full ]]; then quality=high; canopy=full; fi
  for scenario_name in canopy-noon biome-traverse; do
    limit=25
    [[ "$scenario_name" != biome-traverse ]] || limit=400
    for ((repeat=1; repeat<=repeats; repeat++)); do
      for order in forward reverse; do
        for ((position=0; position<${#forward[@]}; position++)); do
          index=$position
          [[ "$order" != reverse ]] || index=$((${#forward[@]} - 1 - position))
          arm="${forward[$index]}"; bin="$current"; mode=gpu
          [[ "$arm" != legacy ]] || mode=legacy
          [[ "$arm" != baseline-ad49bf2-gpu ]] || bin="$baseline"
          phase="grove-${shadow}-${order}-${arm}"
          # Explicitly override native-default ownership and remove stale trial overrides.
          command_line=(env -u MAYBRAID_EXPERIMENT_TREE_FIELD_TILE -u MAYBRAID_EXPERIMENT_TREE_FIELD_SCOUT
            -u MAYBRAID_EXPERIMENT_TREE_FIELD_AREA -u MAYBRAID_NO_START_AT
            -u MAYBRAID_TREE_DIAGNOSTICS -u MAYBRAID_GRASS_DIAGNOSTICS -u MAYBRAID_BUSH_DIAGNOSTICS
            "MAYBRAID_BIN=$bin" "MAYBRAID_TRACY_CAPTURES=$out"
            "MAYBRAID_EXPERIMENT_TREE_FIELD=$mode" "MAYBRAID_SHADOWS=$quality"
            "MAYBRAID_CANOPY_SHADOWS=$canopy" MAYBRAID_VSYNC=off
            MAYBRAID_FLIGHT_TIMEOUT=420 "MAYBRAID_GPU_TRACE_LIMIT=$limit"
            bash "$root/profiling/${collector}-flight.sh" "$scenario_name" "$phase" "$repeat")
          printf '%q ' "${command_line[@]}"; printf '\n'
          if ((!dry)); then
            check_idle
            "${command_line[@]}"
          fi
        done
      done
    done
  done
done

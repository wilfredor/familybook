#!/usr/bin/env bash
set -u
set -o pipefail

ROOT_DIR="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT_DIR"

LOG_DIR="$ROOT_DIR/.build-logs"
mkdir -p "$LOG_DIR"

TIMESTAMP="$(date +"%Y%m%d-%H%M%S")"
LOG_FILE="$LOG_DIR/compile-and-run-$TIMESTAMP.log"

FAILED_STEPS=()
DEBUG_MODE=0
RUN_ARGS=()

while [[ $# -gt 0 ]]; do
  case "$1" in
    --debug)
      DEBUG_MODE=1
      shift
      ;;
    --)
      shift
      while [[ $# -gt 0 ]]; do
        RUN_ARGS+=("$1")
        shift
      done
      ;;
    *)
      RUN_ARGS+=("$1")
      shift
      ;;
  esac
done

run_step() {
  local label="$1"
  shift

  echo
  echo "============================================================" | tee -a "$LOG_FILE"
  echo "[STEP] $label" | tee -a "$LOG_FILE"
  echo "[CMD ] $*" | tee -a "$LOG_FILE"
  echo "============================================================" | tee -a "$LOG_FILE"

  "$@" 2>&1 | tee -a "$LOG_FILE"
  local cmd_status=${PIPESTATUS[0]}

  if [[ $cmd_status -ne 0 ]]; then
    FAILED_STEPS+=("$label")
    echo "[FAIL] $label (exit $cmd_status)" | tee -a "$LOG_FILE"
  else
    echo "[ OK ] $label" | tee -a "$LOG_FILE"
  fi

  return "$cmd_status"
}

echo "Logs: $LOG_FILE"

if ! command -v cargo >/dev/null 2>&1; then
  echo "[FAIL] Falta 'cargo' en PATH. Instala Rust con rustup y reinicia la terminal." | tee -a "$LOG_FILE"
  exit 127
fi

# ---------------------------------------------------------------------------
# Cargar configuración FamilySearch beta si existe.
# Prioridad: env.familysearch.beta > .env.familysearch.beta
# ---------------------------------------------------------------------------
_FS_ENV_FILE=""
for _candidate in "env.familysearch.beta" ".env.familysearch.beta"; do
  if [[ -f "$ROOT_DIR/$_candidate" ]]; then
    _FS_ENV_FILE="$ROOT_DIR/$_candidate"
    break
  fi
done

if [[ -n "$_FS_ENV_FILE" ]]; then
  # shellcheck source=/dev/null
  set +u
  # `source` the file; export-prefixed lines work in bash natively.
  source "$_FS_ENV_FILE"
  set -u
  echo "FamilySearch env cargado: $_FS_ENV_FILE" | tee -a "$LOG_FILE"
else
  echo "FamilySearch env: no se encontro env.familysearch.beta ni .env.familysearch.beta" | tee -a "$LOG_FILE"
fi

if [[ $DEBUG_MODE -eq 1 ]]; then
  echo "Modo debug: ACTIVADO" | tee -a "$LOG_FILE"
  echo "Variables debug: FAMILYBOOK_DEBUG=1 RUST_BACKTRACE=full" | tee -a "$LOG_FILE"
fi

if [[ ${#RUN_ARGS[@]} -gt 0 ]]; then
  echo "Argumentos para cargo run: ${RUN_ARGS[*]}" | tee -a "$LOG_FILE"
fi

run_step "Format check" cargo fmt --all --check
fmt_status=$?

run_step "Tests" cargo test
test_status=$?

run_step "Build" cargo build
build_status=$?

run_status=0
if [[ $build_status -eq 0 ]]; then
  # Bash (especialmente en macOS con versiones antiguas) puede lanzar
  # "unbound variable" al expandir arrays vacíos con nounset (-u).
  set +u
  if [[ $DEBUG_MODE -eq 1 ]]; then
    run_step "Run app (debug)" env FAMILYBOOK_DEBUG=1 RUST_BACKTRACE=full cargo run -- "${RUN_ARGS[@]}"
  else
    run_step "Run app" cargo run -- "${RUN_ARGS[@]}"
  fi
  run_status=$?
  set -u
else
  FAILED_STEPS+=("Run app (omitido por fallo en build)")
  echo "[SKIP] Run app: se omite porque build falló." | tee -a "$LOG_FILE"
  run_status=1
fi

echo

echo "====================== RESUMEN ======================" | tee -a "$LOG_FILE"
if [[ ${#FAILED_STEPS[@]} -eq 0 ]]; then
  echo "Resultado final: OK" | tee -a "$LOG_FILE"
  exit 0
fi

echo "Resultado final: con errores" | tee -a "$LOG_FILE"
for step in "${FAILED_STEPS[@]}"; do
  echo "- $step" | tee -a "$LOG_FILE"
done

echo "Fmt exit:  $fmt_status" | tee -a "$LOG_FILE"
echo "Test exit: $test_status" | tee -a "$LOG_FILE"
echo "Build exit:$build_status" | tee -a "$LOG_FILE"
echo "Run exit:  $run_status" | tee -a "$LOG_FILE"
echo "Log: $LOG_FILE" | tee -a "$LOG_FILE"

exit 1

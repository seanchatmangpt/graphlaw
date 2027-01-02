#!/opt/homebrew/bin/python3.13 -I
"""Autonomic cron guard, atomic build_ceiling = 1 mutex, and 1800s TOML lease manager.

Invoke with: /opt/homebrew/bin/python3.13 -I -B /Users/sac/graphlaw/scripts/mapek_cron_guard.py
Pure Python 3.13 stdlib, zero external deps, zero mocks, zero time.sleep.
"""

from __future__ import annotations

import argparse
import base64
import contextlib
import datetime
import hashlib
import json
import os
import pathlib
import re
import sys
import tempfile
import tomllib
from typing import Iterator

DEFAULT_MUTEX_PATH = pathlib.Path("/Users/sac/sjira/receipts/v26.12.29/.mapek_build_ceiling_1.lock")
DEFAULT_LEASE_DIR = pathlib.Path("/Users/sac/sjira/receipts/leases")
DEFAULT_BREAKER_RECEIPT = pathlib.Path("/Users/sac/sjira/receipts/v26.12.29/mapek_s3star_s5_audit_receipt.toml")
DEFAULT_OCEL_HISTORY = pathlib.Path("/Users/sac/sjira/exports/sjira_history.ocel.json")
DEFAULT_ORDER_FILE = pathlib.Path(
    "/Users/sac/graphlaw/receipts/v26.12.22/dfcm_2027_logic/IMPLEMENTATION_EXECUTION_ORDER.toml"
)
DEFAULT_REFUSAL_REGISTRY = pathlib.Path("/Users/sac/sjira/rules/graphlaw/refusal_registry.toml")
DEFAULT_DISK_PATH = pathlib.Path("/Users/sac")

DEFAULT_TTL_SEC = 1800
DEFAULT_MUTEX_STALE_SEC = 3600
DISK_FLOOR_GIB = 110.0

ROLES = ("monitor_analyze", "plan", "execute", "breaker", "crystal_edge")
ACTUATOR_ROLES = ("monitor_analyze", "plan", "execute", "crystal_edge")
RUNNABLE_BREAKER_MODES = frozenset({"NOMINAL", "OPEN", "ARMED", "RUNNING", "WARN_STAGNANT_1"})

REPO_NAME_RE = re.compile(r"\A[A-Za-z0-9._-]+\Z")
HEX_CODE_RE = re.compile(r"\A0x[0-9A-F]{4}\Z")
DONE_ITEM_STATUSES = frozenset({"DONE", "SEALED", "WAVE_SEALED_PASS", "COMPLETED", "PASS", "CLOSED", "SKIPPED"})
BLOCKED_ITEM_STATUSES = frozenset({"BLOCKED", "HALTED", "REFUSED"})

EXIT_OK = 0
EXIT_INVALID = 2
EXIT_BREAKER_HALTED = 3
EXIT_DISK_FLOOR = 4
EXIT_LEASE_HELD = 5
EXIT_PUSH_ACK_REQUIRED = 6


class MutexHeldSkip(Exception):
    """Raised when the shared build_ceiling = 1 mkdir mutex is already held."""


class GuardError(RuntimeError):
    """Typed fail-closed guard error with explicit exit code and refusal token."""

    def __init__(self, code: str, message: str, exit_code: int) -> None:
        super().__init__(f"{code}: {message}")
        self.code = code
        self.exit_code = exit_code


class LeaseHeldError(GuardError):
    def __init__(self, message: str) -> None:
        super().__init__("0xE605", message, EXIT_LEASE_HELD)


class PushAckError(GuardError):
    def __init__(self, message: str) -> None:
        super().__init__("0xE541", message, EXIT_PUSH_ACK_REQUIRED)


def _utc_now() -> datetime.datetime:
    return datetime.datetime.now(datetime.timezone.utc)


def _parse_utc(raw: str) -> datetime.datetime:
    dt = datetime.datetime.fromisoformat(raw)
    if dt.tzinfo is None:
        dt = dt.replace(tzinfo=datetime.timezone.utc)
    return dt.astimezone(datetime.timezone.utc)


def _validate_repo_name(repo_name: str) -> None:
    if not isinstance(repo_name, str) or repo_name in (".", "..") or not REPO_NAME_RE.fullmatch(repo_name):
        raise GuardError("0xE101", f"INVALID_LEASE_REPO ({repo_name!r})", EXIT_INVALID)


def _pid_alive(pid: int) -> bool:
    if pid <= 0:
        return False
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    except OSError:
        return False
    return True


def _is_mutex_stale(mutex_path: pathlib.Path, stale_sec: int = DEFAULT_MUTEX_STALE_SEC) -> bool:
    try:
        st = mutex_path.stat()
    except OSError:
        return False
    age_sec = _utc_now().timestamp() - st.st_mtime
    if age_sec < stale_sec:
        return False
    owner_file = mutex_path / "owner.toml"
    if not owner_file.is_file():
        return not any(mutex_path.iterdir())
    try:
        owner_data = _load_toml_file(owner_file, "mutex_owner")
    except GuardError:
        return True
    pid = owner_data.get("pid")
    if isinstance(pid, bool) or not isinstance(pid, int):
        return True
    return not _pid_alive(pid)


def _reap_stale_mutex_dir(mutex_path: pathlib.Path) -> None:
    owner_file = mutex_path / "owner.toml"
    if owner_file.is_file():
        owner_file.unlink(missing_ok=True)
    mutex_path.rmdir()


@contextlib.contextmanager
def build_ceiling_mutex(mutex_path: pathlib.Path = DEFAULT_MUTEX_PATH) -> Iterator[pathlib.Path]:
    """Acquire atomic mkdir/rmdir build_ceiling = 1 mutex; skip cleanly if already held."""
    mutex_path.parent.mkdir(parents=True, exist_ok=True)
    try:
        mutex_path.mkdir(exist_ok=False)
    except FileExistsError as exc:
        raise MutexHeldSkip("build_ceiling_mutex: LOCK_HELD_SKIP (mutex directory already exists)") from exc
    owner_file = mutex_path / "owner.toml"
    try:
        owner_file.write_text(
            f"pid = {os.getpid()}\nacquired_utc = {json.dumps(_utc_now().isoformat())}\n",
            encoding="utf-8",
        )
        yield mutex_path
    finally:
        try:
            owner_file.unlink(missing_ok=True)
        except OSError:
            pass
        try:
            mutex_path.rmdir()
        except FileNotFoundError:
            pass


def _load_toml_file(path: pathlib.Path, context: str) -> dict:
    """Parse a TOML file fail-closed, converting TOMLDecodeError into GuardError 0xE101."""
    try:
        data = tomllib.loads(path.read_text(encoding="utf-8"))
    except (tomllib.TOMLDecodeError, UnicodeDecodeError, OSError) as exc:
        msg = f"ERR_WIRE_GRAMMAR_INVALID ({context}: {exc})"
        raise GuardError("0xE101", msg, EXIT_INVALID) from exc
    if not isinstance(data, dict):
        msg = f"ERR_WIRE_GRAMMAR_INVALID ({context}: root is not table)"
        raise GuardError("0xE101", msg, EXIT_INVALID)
    return data


def _append_ocel_lease_event(
    ocel_path: pathlib.Path,
    event_type: str,
    repo_name: str,
    owner: str,
    prev_owner: str,
    now: datetime.datetime,
) -> None:
    ocel_path.parent.mkdir(parents=True, exist_ok=True)
    if ocel_path.is_file():
        try:
            doc = json.loads(ocel_path.read_text(encoding="utf-8"))
        except (json.JSONDecodeError, UnicodeDecodeError, OSError) as exc:
            raise GuardError("0xE101", f"INVALID_OCEL2_JSON ({exc})", EXIT_INVALID) from exc
        if not isinstance(doc, dict):
            raise GuardError("0xE101", "INVALID_OCEL2_SCHEMA (root)", EXIT_INVALID)
        for key in ("eventTypes", "objectTypes", "events", "objects"):
            if key not in doc or not isinstance(doc[key], list):
                raise GuardError("0xE101", f"INVALID_OCEL2_SCHEMA ({key})", EXIT_INVALID)
    else:
        doc = {"eventTypes": [], "objectTypes": [], "events": [], "objects": []}

    if not any(et.get("name") == event_type for et in doc["eventTypes"]):
        doc["eventTypes"].append(
            {
                "name": event_type,
                "attributes": [
                    {"name": "repo", "type": "string"},
                    {"name": "owner", "type": "string"},
                    {"name": "prev_owner", "type": "string"},
                ],
            }
        )

    ts = now.isoformat()
    ev_raw = hashlib.sha512(
        f"{event_type}|{repo_name}|{owner}|{ts}|{len(doc['events'])}".encode("utf-8")
    ).digest()
    ev_b64 = base64.urlsafe_b64encode(ev_raw).rstrip(b"=").decode("ascii")
    ni_sha512_prefix = "ni:///sha-512;"
    obj_suffix = hashlib.sha512(repo_name.encode("utf-8")).hexdigest()[:12]
    doc["events"].append(
        {
            "id": f"{ni_sha512_prefix}{ev_b64}",
            "type": event_type,
            "time": ts,
            "attributes": [
                {"name": "repo", "value": repo_name},
                {"name": "owner", "value": owner},
                {"name": "prev_owner", "value": prev_owner},
            ],
            "relationships": [
                {
                    "objectId": f"urn:uuid:00000000-0000-4000-8000-{obj_suffix}",
                    "qualifier": "lease_repo",
                }
            ],
        }
    )
    tmp = ocel_path.with_suffix(".json.tmp")
    tmp.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")
    os.replace(tmp, ocel_path)


def _parse_lease_table(lease_path: pathlib.Path, context: str) -> tuple[str, datetime.datetime]:
    raw_doc = _load_toml_file(lease_path, context)
    existing = raw_doc.get("lease")
    if not isinstance(existing, dict):
        raise GuardError("0xE101", f"ERR_WIRE_GRAMMAR_INVALID ({context}: missing [lease] table)", EXIT_INVALID)
    exp_raw = existing.get("lease_expires_utc")
    if not isinstance(exp_raw, str) or not exp_raw.strip():
        raise GuardError("0xE101", f"ERR_WIRE_GRAMMAR_INVALID ({context}: missing lease_expires_utc)", EXIT_INVALID)
    try:
        exp_dt = _parse_utc(exp_raw.strip())
    except ValueError as exc:
        raise GuardError("0xE101", f"ERR_WIRE_GRAMMAR_INVALID ({context}: invalid lease_expires_utc)", EXIT_INVALID) from exc
    prev_owner = existing.get("owner", "")
    if not isinstance(prev_owner, str):
        raise GuardError("0xE101", f"ERR_WIRE_GRAMMAR_INVALID ({context}: invalid owner)", EXIT_INVALID)
    return prev_owner.strip(), exp_dt


def acquire_repo_lease(
    repo_name: str,
    owner: str,
    lease_dir: pathlib.Path = DEFAULT_LEASE_DIR,
    ttl_sec: int = DEFAULT_TTL_SEC,
    *,
    now_utc: datetime.datetime | None = None,
    ocel_path: pathlib.Path | None = None,
) -> tuple[pathlib.Path, list[str]]:
    """Acquire an atomic file-backed TOML lease for repo_name with TTL reaping."""
    _validate_repo_name(repo_name)
    if not isinstance(owner, str) or not owner.strip():
        raise GuardError("0xE101", "INVALID_LEASE_OWNER (empty)", EXIT_INVALID)
    if isinstance(ttl_sec, bool) or not isinstance(ttl_sec, int) or ttl_sec <= 0:
        raise GuardError("0xE101", f"INVALID_LEASE_TTL ({ttl_sec!r})", EXIT_INVALID)

    lease_dir.mkdir(parents=True, exist_ok=True)
    lock_dir = lease_dir / f".{repo_name}.lock"
    try:
        lock_dir.mkdir(exist_ok=False)
    except FileExistsError as exc:
        raise LeaseHeldError("acquire_repo_lease: LEASE_LOCK_CONTENDED (lock directory exists)") from exc

    events: list[str] = []
    try:
        lease_path = lease_dir / f"{repo_name}.toml"
        now = (now_utc or _utc_now()).astimezone(datetime.timezone.utc)
        if lease_path.is_file():
            prev_owner, exp_dt = _parse_lease_table(lease_path, "acquire_repo_lease")
            if exp_dt > now:
                raise LeaseHeldError("LEASE_HELD (acquire_repo_lease: active non-expired lease)")
            events.append(f"LEASE_EXPIRED_REAPED repo={repo_name} prev_owner={prev_owner}")
            if ocel_path is not None:
                _append_ocel_lease_event(ocel_path, "LEASE_EXPIRED_REAPED", repo_name, owner, prev_owner, now)

        exp_dt = now + datetime.timedelta(seconds=int(ttl_sec))
        body = (
            "[lease]\n"
            f"repo = {json.dumps(repo_name)}\n"
            f"owner = {json.dumps(owner)}\n"
            f"acquired_utc = {json.dumps(now.isoformat())}\n"
            f"lease_expires_utc = {json.dumps(exp_dt.isoformat())}\n"
            f"ttl_sec = {int(ttl_sec)}\n"
        )
        tmp = lease_dir / f".{repo_name}.toml.tmp"
        tmp.write_text(body, encoding="utf-8")
        os.replace(tmp, lease_path)
        return lease_path, events
    finally:
        try:
            lock_dir.rmdir()
        except FileNotFoundError:
            pass


def release_repo_lease(
    repo_name: str,
    owner: str,
    lease_dir: pathlib.Path = DEFAULT_LEASE_DIR,
) -> None:
    """Release an owned repo lease atomically."""
    _validate_repo_name(repo_name)
    lease_path = lease_dir / f"{repo_name}.toml"
    if not lease_path.is_file():
        return
    lease_dir.mkdir(parents=True, exist_ok=True)
    lock_dir = lease_dir / f".{repo_name}.lock"
    try:
        lock_dir.mkdir(exist_ok=False)
    except FileExistsError as exc:
        raise LeaseHeldError("release_repo_lease: LEASE_LOCK_CONTENDED (lock directory exists)") from exc
    try:
        if not lease_path.is_file():
            return
        raw_doc = _load_toml_file(lease_path, "release_repo_lease")
        existing = raw_doc.get("lease")
        if not isinstance(existing, dict):
            raise GuardError("0xE101", "ERR_WIRE_GRAMMAR_INVALID (release_repo_lease: missing [lease])", EXIT_INVALID)
        if existing.get("owner") != owner:
            raise LeaseHeldError("release_repo_lease: LEASE_OWNER_MISMATCH (owner differs)")
        lease_path.unlink(missing_ok=True)
    finally:
        try:
            lock_dir.rmdir()
        except FileNotFoundError:
            pass


def inspect_repo_lease(
    repo_name: str,
    owner: str | None = None,
    lease_dir: pathlib.Path = DEFAULT_LEASE_DIR,
    *,
    now_utc: datetime.datetime | None = None,
) -> tuple[bool, str]:
    """Read-only lease inspection: returns (is_available, status_line)."""
    _validate_repo_name(repo_name)
    lease_path = lease_dir / f"{repo_name}.toml"
    if not lease_path.is_file():
        return True, "LEASE_CLEAR"
    prev_owner, exp_dt = _parse_lease_table(lease_path, "inspect_repo_lease")
    now = (now_utc or _utc_now()).astimezone(datetime.timezone.utc)
    if exp_dt > now:
        if owner and prev_owner == owner:
            return True, f"LEASE_OWNED_BY_SELF ({repo_name})"
        return False, f"0xE605: LEASE_HELD ({repo_name} by {prev_owner})"
    return True, f"LEASE_EXPIRED_REAPABLE ({repo_name} prev_owner={prev_owner})"


def read_breaker_mode(breaker_receipt: pathlib.Path = DEFAULT_BREAKER_RECEIPT) -> str:
    if not breaker_receipt.is_file():
        raise GuardError("0xE816", f"BREAKER_RECEIPT_MISSING ({breaker_receipt})", EXIT_BREAKER_HALTED)
    data = _load_toml_file(breaker_receipt, "breaker_receipt")
    meta = data.get("receipt_meta")
    if meta is not None and not isinstance(meta, dict):
        raise GuardError("0xE101", "ERR_WIRE_GRAMMAR_INVALID (breaker_receipt: [receipt_meta] not table)", EXIT_INVALID)
    mode = meta.get("breaker_mode") if isinstance(meta, dict) else data.get("breaker_mode")
    if not isinstance(mode, str) or not mode.strip():
        raise GuardError("0xE816", "BREAKER_MODE_MISSING_OR_INVALID", EXIT_BREAKER_HALTED)
    return mode.strip()


def measure_free_gib(disk_path: pathlib.Path = DEFAULT_DISK_PATH) -> float:
    target = disk_path if disk_path.exists() else pathlib.Path("/")
    st = os.statvfs(target)
    return (st.f_bavail * st.f_frsize) / float(1024**3)


def _is_wave_sealed(order_dir: pathlib.Path, wave: str, cache: dict[str, bool]) -> bool:
    """Check whether a sibling WAVE_<wave>_RECEIPT.toml seals the wave."""
    if wave in cache:
        return cache[wave]
    receipt_path = order_dir / f"WAVE_{wave}_RECEIPT.toml"
    if not receipt_path.is_file():
        cache[wave] = False
        return False
    rdoc = _load_toml_file(receipt_path, f"wave_receipt:{wave}")
    meta = rdoc.get("receipt_meta")
    meta_dict = meta if isinstance(meta, dict) else {}
    sealed = any(
        isinstance(val, str) and val.strip().upper() in DONE_ITEM_STATUSES
        for val in (
            meta_dict.get("verdict"),
            meta_dict.get("status"),
            rdoc.get("verdict"),
            rdoc.get("status"),
        )
    )
    cache[wave] = sealed
    return sealed


def count_unblocked_work(order_file: pathlib.Path) -> int:
    if not order_file.is_file():
        return 0
    data = _load_toml_file(order_file, "order_file")
    if "work_items" in data:
        items = [it for it in data.get("work_items", []) if isinstance(it, dict)]
        wave_cache: dict[str, bool] = {}
        eff_statuses: list[str] = []
        status_by_id: dict[str, str] = {}
        for it in items:
            wave = it.get("wave")
            sealed_by_wave = (
                isinstance(wave, str)
                and bool(wave.strip())
                and _is_wave_sealed(order_file.parent, wave.strip(), wave_cache)
            )
            eff = "SEALED" if sealed_by_wave else str(it.get("status", "PENDING")).strip().upper()
            eff_statuses.append(eff)
            if it.get("id"):
                status_by_id[str(it.get("id", ""))] = eff
        ready = 0
        for it, status in zip(items, eff_statuses):
            if status in DONE_ITEM_STATUSES or status in BLOCKED_ITEM_STATUSES:
                continue
            deps = it.get("depends_on", [])
            if all(status_by_id.get(str(dep), "PENDING") in DONE_ITEM_STATUSES for dep in deps):
                ready += 1
        return ready
    if "work_order" in data:
        orders = [o for o in data.get("work_order", []) if isinstance(o, dict)]
        ready = 0
        for o in orders:
            blockers = o.get("blocker_count", 1)
            state = str(o.get("order_state", "READY")).strip().upper()
            if (
                not isinstance(blockers, bool)
                and isinstance(blockers, int)
                and blockers == 0
                and state not in DONE_ITEM_STATUSES
                and state not in BLOCKED_ITEM_STATUSES
            ):
                ready += 1
        return ready
    return 0


def validate_refusal_registry(registry_path: pathlib.Path = DEFAULT_REFUSAL_REGISTRY) -> tuple[int, list[str]]:
    """Validate that every entry in refusal_registry.toml uses ^0x[0-9A-F]{4}$ hex grammar."""
    if not registry_path.is_file():
        raise GuardError("0xE101", f"REFUSAL_REGISTRY_MISSING ({registry_path})", EXIT_INVALID)
    data = _load_toml_file(registry_path, "refusal_registry")
    entries = data.get("code") if "code" in data else data.get("refusal")
    if not isinstance(entries, list):
        raise GuardError("0xE101", "ERR_WIRE_GRAMMAR_INVALID (refusal_registry: missing [[code]] list)", EXIT_INVALID)
    valid_count = 0
    bad_entries: list[str] = []
    for idx, entry in enumerate(entries):
        if not isinstance(entry, dict):
            bad_entries.append(f"non-dict#{idx}")
            continue
        raw_code = entry.get("code")
        if not isinstance(raw_code, str) or not HEX_CODE_RE.fullmatch(raw_code):
            bad_entries.append(repr(raw_code))
        else:
            valid_count += 1
    if bad_entries:
        raise GuardError(
            "0xE101",
            f"ERR_WIRE_GRAMMAR_INVALID (refusal_registry bad_hex={len(bad_entries)}: {bad_entries[:5]})",
            EXIT_INVALID,
        )
    return valid_count, bad_entries


def enforce_outbound_ack_gate(
    outbound_requested: bool,
    env: dict[str, str] | None = None,
    ocel_path: pathlib.Path | None = None,
) -> None:
    """Enforce SAC_MANUAL_PUSH_ACK=1 before any outbound remote sync, with OCEL audit logging."""
    if not outbound_requested:
        return
    source = env if env is not None else os.environ
    ack_ok = source.get("SAC_MANUAL_PUSH_ACK", "").strip() == "1"
    if ocel_path is not None:
        _append_ocel_lease_event(
            ocel_path,
            "OUTBOUND_ACK_GRANTED" if ack_ok else "OUTBOUND_ACK_REFUSED_0xE541",
            "outbound_sync",
            "operator" if ack_ok else "unacknowledged",
            "",
            _utc_now(),
        )
    if not ack_ok:
        raise PushAckError("git push refused without SAC_MANUAL_PUSH_ACK=1")


def run_guard_check(
    *,
    role: str,
    mutex_path: pathlib.Path = DEFAULT_MUTEX_PATH,
    lease_dir: pathlib.Path = DEFAULT_LEASE_DIR,
    breaker_receipt: pathlib.Path = DEFAULT_BREAKER_RECEIPT,
    order_file: pathlib.Path | None = None,
    disk_path: pathlib.Path = DEFAULT_DISK_PATH,
    free_gib_override: float | None = None,
    acquire_mutex: bool = False,
    repo: str | None = None,
    owner: str | None = None,
    claim_lease: bool = False,
    ttl_sec: int = DEFAULT_TTL_SEC,
    ocel_path: pathlib.Path | None = None,
    push_requested: bool = False,
    env: dict[str, str] | None = None,
    state_changed: bool = True,
    source_changed: bool = True,
) -> tuple[int, list[str]]:
    if role not in ROLES:
        return EXIT_INVALID, [f"REFUSED 0xE101: unknown role {role!r} (expected one of {ROLES})"]

    try:
        enforce_outbound_ack_gate(push_requested, env=env, ocel_path=ocel_path)
        breaker_mode = read_breaker_mode(breaker_receipt)
    except GuardError as exc:
        if role == "breaker" and exc.exit_code == EXIT_BREAKER_HALTED:
            breaker_mode = "UNKNOWN"
        else:
            return exc.exit_code, [f"REFUSED {exc}"]

    if breaker_mode not in RUNNABLE_BREAKER_MODES and role != "breaker":
        return EXIT_BREAKER_HALTED, [
            f"REFUSED 0xE816: BREAKER_NOT_RUNNABLE role={role} breaker_mode={breaker_mode}"
        ]

    free_gib = free_gib_override if free_gib_override is not None else measure_free_gib(disk_path)
    if free_gib < DISK_FLOOR_GIB and role != "breaker":
        return EXIT_DISK_FLOOR, [
            f"REFUSED 0xE816: DISK_FLOOR_BREACH role={role} free_gib={free_gib:.2f} < {DISK_FLOOR_GIB:.2f}"
        ]

    def _inside_guard() -> tuple[int, list[str]]:
        messages: list[str] = []
        if role == "monitor_analyze" and not state_changed:
            return EXIT_OK, ["NO_STATE_CHANGE"]
        if role == "crystal_edge" and not source_changed:
            return EXIT_OK, ["NO_SOURCE_CHANGE"]

        if order_file is not None and role in ("plan", "execute"):
            try:
                unblocked = count_unblocked_work(order_file)
            except GuardError as exc:
                return exc.exit_code, [f"REFUSED {exc}"]
            if unblocked == 0:
                return EXIT_OK, ["NO_UNBLOCKED_WORK"]
            messages.append(f"UNBLOCKED_WORK_COUNT={unblocked}")

        if repo is not None:
            eff_owner = owner or f"mapek-{role}"
            if claim_lease:
                try:
                    lease_path, lease_events = acquire_repo_lease(
                        repo,
                        eff_owner,
                        lease_dir=lease_dir,
                        ttl_sec=ttl_sec,
                        ocel_path=ocel_path,
                    )
                except GuardError as exc:
                    return exc.exit_code, [f"REFUSED {exc}"]
                messages.extend(lease_events)
                messages.append(f"LEASE_ACQUIRED={lease_path}")
            else:
                try:
                    ok, lease_msg = inspect_repo_lease(repo, owner=eff_owner, lease_dir=lease_dir)
                except GuardError as exc:
                    return exc.exit_code, [f"REFUSED {exc}"]
                if not ok:
                    return EXIT_LEASE_HELD, [f"REFUSED {lease_msg}"]
                messages.append(lease_msg)

        if free_gib < DISK_FLOOR_GIB and role == "breaker":
            messages.append(f"DISK_FLOOR_BREACH_AUDIT_REQUIRED free_gib={free_gib:.2f}")
        messages.append(f"GUARD_OK role={role} breaker_mode={breaker_mode} free_gib={free_gib:.2f}")
        return EXIT_OK, messages

    if acquire_mutex:
        if mutex_path.exists() and _is_mutex_stale(mutex_path):
            if role == "breaker":
                _reap_stale_mutex_dir(mutex_path)
            else:
                return EXIT_OK, ["LOCK_HELD_SKIP", "STALE_LOCK_DETECTED"]
        try:
            with build_ceiling_mutex(mutex_path):
                return _inside_guard()
        except MutexHeldSkip:
            return EXIT_OK, ["LOCK_HELD_SKIP"]
    else:
        if mutex_path.exists():
            if _is_mutex_stale(mutex_path):
                return EXIT_OK, ["LOCK_HELD_SKIP", "STALE_LOCK_DETECTED"]
            return EXIT_OK, ["LOCK_HELD_SKIP"]
        return _inside_guard()


def run_self_test() -> int:
    """Run 5+ hermetic checks strictly inside an isolated TemporaryDirectory()."""
    with tempfile.TemporaryDirectory(prefix="mapek_cron_guard_test_") as tmp_dir:
        root = pathlib.Path(tmp_dir)
        mutex = root / ".mapek_build_ceiling_1.lock"
        lease_dir = root / "leases"
        ocel_path = root / "sjira_history.ocel.json"
        clean_breaker = root / "breaker_running.toml"
        clean_breaker.write_text('[receipt_meta]\nbreaker_mode = "RUNNING"\n', encoding="utf-8")

        # 1. Contending mutex skips cleanly with exit 0 LOCK_HELD_SKIP
        with build_ceiling_mutex(mutex):
            code1, lines1 = run_guard_check(
                role="execute",
                mutex_path=mutex,
                lease_dir=lease_dir,
                breaker_receipt=clean_breaker,
                free_gib_override=200.0,
                acquire_mutex=True,
            )
            assert code1 == EXIT_OK, f"Expected exit 0 on held mutex, got {code1}: {lines1}"
            assert "LOCK_HELD_SKIP" in lines1, f"Expected LOCK_HELD_SKIP, got {lines1}"
        assert not mutex.exists(), "Mutex directory was not cleaned up by rmdir on exit"

        # 2. Contending active lease fails closed with 0xE605: LEASE_HELD
        lease_path, events2a = acquire_repo_lease(
            "graphlaw", "worker-a", lease_dir=lease_dir, ttl_sec=DEFAULT_TTL_SEC, ocel_path=ocel_path
        )
        assert lease_path.is_file() and not events2a
        parsed_lease = tomllib.loads(lease_path.read_text(encoding="utf-8"))["lease"]
        assert parsed_lease["ttl_sec"] == 1800
        assert "acquired_utc" in parsed_lease and "lease_expires_utc" in parsed_lease

        try:
            acquire_repo_lease("graphlaw", "worker-b", lease_dir=lease_dir, ttl_sec=DEFAULT_TTL_SEC)
        except LeaseHeldError as exc:
            assert "0xE605: LEASE_HELD" in str(exc), f"Unexpected lease error: {exc}"
        else:
            raise AssertionError("Expected contending active lease to raise LeaseHeldError")

        code2b, lines2b = run_guard_check(
            role="execute",
            mutex_path=mutex,
            lease_dir=lease_dir,
            breaker_receipt=clean_breaker,
            free_gib_override=200.0,
            acquire_mutex=True,
            repo="graphlaw",
            owner="worker-b",
            claim_lease=True,
        )
        assert code2b == EXIT_LEASE_HELD, f"Expected EXIT_LEASE_HELD, got {code2b}: {lines2b}"
        assert any("0xE605: LEASE_HELD" in ln for ln in lines2b), lines2b
        release_repo_lease("graphlaw", "worker-a", lease_dir=lease_dir)

        # 3. Expired lease reaps and logs LEASE_EXPIRED_REAPED
        past = _utc_now() - datetime.timedelta(seconds=3600)
        acquire_repo_lease(
            "sjira", "stale-worker", lease_dir=lease_dir, ttl_sec=60, now_utc=past, ocel_path=ocel_path
        )
        reaped_path, events3 = acquire_repo_lease(
            "sjira", "fresh-worker", lease_dir=lease_dir, ttl_sec=DEFAULT_TTL_SEC, ocel_path=ocel_path
        )
        assert any("LEASE_EXPIRED_REAPED" in ev for ev in events3), f"Missing reap log: {events3}"
        reaped_lease = tomllib.loads(reaped_path.read_text(encoding="utf-8"))["lease"]
        assert reaped_lease["owner"] == "fresh-worker" and reaped_lease["ttl_sec"] == 1800
        ocel_doc = json.loads(ocel_path.read_text(encoding="utf-8"))
        assert any(ev.get("type") == "LEASE_EXPIRED_REAPED" for ev in ocel_doc["events"])

        # 4. Empty queue exits 0 with NO_UNBLOCKED_WORK
        empty_order = root / "empty_order.toml"
        empty_order.write_text("work_items = []\n", encoding="utf-8")
        code4, lines4 = run_guard_check(
            role="execute",
            mutex_path=mutex,
            lease_dir=lease_dir,
            breaker_receipt=clean_breaker,
            order_file=empty_order,
            free_gib_override=200.0,
            acquire_mutex=True,
        )
        assert code4 == EXIT_OK and "NO_UNBLOCKED_WORK" in lines4, f"Unexpected empty-queue result: {code4} {lines4}"

        # 5. TRIPPED_HALTED blocks actuator roles while allowing breaker audit
        tripped_breaker = root / "breaker_tripped.toml"
        tripped_breaker.write_text('[receipt_meta]\nbreaker_mode = "TRIPPED_HALTED"\n', encoding="utf-8")
        for act_role in ACTUATOR_ROLES:
            code5a, lines5a = run_guard_check(
                role=act_role,
                mutex_path=mutex,
                lease_dir=lease_dir,
                breaker_receipt=tripped_breaker,
                free_gib_override=200.0,
                acquire_mutex=True,
            )
            assert code5a == EXIT_BREAKER_HALTED, f"Expected halt for {act_role}, got {code5a}: {lines5a}"
            assert any("BREAKER_NOT_RUNNABLE" in ln for ln in lines5a), lines5a

        code5b, lines5b = run_guard_check(
            role="breaker",
            mutex_path=mutex,
            lease_dir=lease_dir,
            breaker_receipt=tripped_breaker,
            free_gib_override=200.0,
            acquire_mutex=True,
        )
        assert code5b == EXIT_OK and any("GUARD_OK role=breaker" in ln for ln in lines5b), (code5b, lines5b)

        # 6. Zero git push without SAC_MANUAL_PUSH_ACK=1
        code6a, lines6a = run_guard_check(
            role="execute",
            mutex_path=mutex,
            lease_dir=lease_dir,
            breaker_receipt=clean_breaker,
            free_gib_override=200.0,
            acquire_mutex=True,
            push_requested=True,
            env={},
        )
        assert code6a == EXIT_PUSH_ACK_REQUIRED and any("0xE541" in ln for ln in lines6a), (code6a, lines6a)

        code6b, _ = run_guard_check(
            role="execute",
            mutex_path=mutex,
            lease_dir=lease_dir,
            breaker_receipt=clean_breaker,
            free_gib_override=200.0,
            acquire_mutex=True,
            push_requested=True,
            env={"SAC_MANUAL_PUSH_ACK": "1"},
        )
        assert code6b == EXIT_OK

        # 7. Malformed TOML fails closed with 0xE101: ERR_WIRE_GRAMMAR_INVALID (no traceback)
        bad_order = root / "bad_order.toml"
        bad_order.write_text("work_items = [\n", encoding="utf-8")
        code7, lines7 = run_guard_check(
            role="execute",
            mutex_path=mutex,
            lease_dir=lease_dir,
            breaker_receipt=clean_breaker,
            order_file=bad_order,
            free_gib_override=200.0,
            acquire_mutex=True,
        )
        assert code7 == EXIT_INVALID and any("0xE101: ERR_WIRE_GRAMMAR_INVALID" in ln for ln in lines7), (
            code7,
            lines7,
        )

        # 8. Bool as int for ttl_sec and dot-only repo names fail closed with 0xE101
        for bad_fn in (
            lambda: acquire_repo_lease("graphlaw", "w", lease_dir=lease_dir, ttl_sec=True),  # type: ignore[arg-type]
            lambda: acquire_repo_lease("..", "w", lease_dir=lease_dir, ttl_sec=60),
        ):
            try:
                bad_fn()
            except GuardError as exc:
                assert exc.code == "0xE101", f"Expected 0xE101, got {exc}"
            else:
                raise AssertionError("Expected GuardError 0xE101")

        # 9. Missing lease_expires_utc fails closed (0xE101, never reaped)
        corrupt_lease = lease_dir / "corrupt.toml"
        corrupt_lease.write_text('[lease]\nrepo = "corrupt"\nowner = "x"\n', encoding="utf-8")
        try:
            acquire_repo_lease("corrupt", "y", lease_dir=lease_dir, ttl_sec=60)
        except GuardError as exc:
            assert exc.code == "0xE101", f"Expected 0xE101 on missing lease_expires_utc, got {exc}"
        else:
            raise AssertionError("Expected GuardError 0xE101 on missing lease_expires_utc")
        corrupt_lease.unlink(missing_ok=True)

        # 10. Unknown/missing breaker_mode fails closed for actuators
        unknown_breaker = root / "breaker_unknown.toml"
        unknown_breaker.write_text('[receipt_meta]\nbreaker_mode = "HALTED_TYPO"\n', encoding="utf-8")
        code10, lines10 = run_guard_check(
            role="execute",
            mutex_path=mutex,
            lease_dir=lease_dir,
            breaker_receipt=unknown_breaker,
            free_gib_override=200.0,
            acquire_mutex=True,
        )
        assert code10 == EXIT_BREAKER_HALTED and any("BREAKER_NOT_RUNNABLE" in ln for ln in lines10), (
            code10,
            lines10,
        )

        # 11. Wrong-owner release_repo_lease fails closed with 0xE605
        acquire_repo_lease("ggen", "owner-1", lease_dir=lease_dir, ttl_sec=60)
        try:
            release_repo_lease("ggen", "owner-2", lease_dir=lease_dir)
        except LeaseHeldError as exc:
            assert exc.code == "0xE605", f"Expected 0xE605, got {exc}"
        else:
            raise AssertionError("Expected LeaseHeldError on wrong-owner release")
        release_repo_lease("ggen", "owner-1", lease_dir=lease_dir)

        # 12. Disk floor breach (< 110 GiB) halts actuators with EXIT_DISK_FLOOR
        code12, lines12 = run_guard_check(
            role="execute",
            mutex_path=mutex,
            lease_dir=lease_dir,
            breaker_receipt=clean_breaker,
            free_gib_override=50.0,
            acquire_mutex=True,
        )
        assert code12 == EXIT_DISK_FLOOR and any("DISK_FLOOR_BREACH" in ln for ln in lines12), (
            code12,
            lines12,
        )

        # 13. WARN_STAGNANT_1 admits actuator roles while TRIPPED_HALTED (#5) and HALTED_TYPO (#10) halt them
        warn_breaker = root / "breaker_warn_stagnant_1.toml"
        warn_breaker.write_text('[receipt_meta]\nbreaker_mode = "WARN_STAGNANT_1"\n', encoding="utf-8")
        for act_role in ACTUATOR_ROLES:
            code13, lines13 = run_guard_check(
                role=act_role,
                mutex_path=mutex,
                lease_dir=lease_dir,
                breaker_receipt=warn_breaker,
                free_gib_override=200.0,
                acquire_mutex=True,
            )
            assert code13 == EXIT_OK, f"Expected EXIT_OK for {act_role} under WARN_STAGNANT_1, got {code13}: {lines13}"
            assert any(
                f"GUARD_OK role={act_role} breaker_mode=WARN_STAGNANT_1" in ln for ln in lines13
            ), lines13

        # 14. Stale mutex detection and breaker-only reaping
        stale_mutex = root / ".stale_mutex.lock"
        stale_mutex.mkdir()
        (stale_mutex / "owner.toml").write_text('pid = -1\nacquired_utc = "2020-01-01T00:00:00+00:00"\n', encoding="utf-8")
        os.utime(stale_mutex, (1000, 1000))
        code14a, lines14a = run_guard_check(
            role="execute",
            mutex_path=stale_mutex,
            lease_dir=lease_dir,
            breaker_receipt=clean_breaker,
            free_gib_override=200.0,
            acquire_mutex=True,
        )
        assert code14a == EXIT_OK and "LOCK_HELD_SKIP" in lines14a and "STALE_LOCK_DETECTED" in lines14a, (
            code14a,
            lines14a,
        )
        assert stale_mutex.exists(), "Non-breaker role must not reap stale mutex"

        code14b, lines14b = run_guard_check(
            role="breaker",
            mutex_path=stale_mutex,
            lease_dir=lease_dir,
            breaker_receipt=clean_breaker,
            free_gib_override=200.0,
            acquire_mutex=True,
        )
        assert code14b == EXIT_OK and any("GUARD_OK role=breaker" in ln for ln in lines14b), (code14b, lines14b)
        assert not stale_mutex.exists(), "Breaker role should have reaped stale mutex"

        # 15. validate_refusal_registry positive and Red Witness negative check
        good_reg = root / "good_registry.toml"
        good_reg.write_text('[[code]]\ncode = "0xE101"\n', encoding="utf-8")
        v_count, bad_list = validate_refusal_registry(good_reg)
        assert v_count == 1 and not bad_list, (v_count, bad_list)

        bad_reg = root / "bad_registry.toml"
        bad_reg.write_text('[[code]]\ncode = "0xZZZZ"\n', encoding="utf-8")
        try:
            validate_refusal_registry(bad_reg)
        except GuardError as exc:
            assert exc.code == "0xE101", f"Expected 0xE101 on bad hex, got {exc}"
        else:
            raise AssertionError("Expected GuardError 0xE101 on malformed refusal code")

        # 16. Sibling WAVE_<wave>_RECEIPT.toml seals PARTIAL_ALIVE items -> NO_UNBLOCKED_WORK
        sealed_dir = root / "sealed_wave"
        sealed_dir.mkdir()
        (sealed_dir / "WAVE_W0_RECEIPT.toml").write_text(
            '[receipt_meta]\nstatus = "PARTIAL_ALIVE"\nverdict = "WAVE_SEALED_PASS"\n',
            encoding="utf-8",
        )
        sealed_order = sealed_dir / "ORDER.toml"
        sealed_order.write_text(
            '[[work_items]]\nid = "WI-1"\nwave = "W0"\nstatus = "PARTIAL_ALIVE"\ndepends_on = []\n',
            encoding="utf-8",
        )
        code16, lines16 = run_guard_check(
            role="execute",
            mutex_path=mutex,
            lease_dir=lease_dir,
            breaker_receipt=clean_breaker,
            order_file=sealed_order,
            free_gib_override=200.0,
            acquire_mutex=True,
        )
        assert code16 == EXIT_OK and "NO_UNBLOCKED_WORK" in lines16, (code16, lines16)

    print(
        "SELF_TEST_PASS checks=16 "
        "[1:mutex_skip, 2:lease_held_0xE605, 3:lease_reaped, 4:noop_empty_queue, "
        "5:tripped_halted_vs_breaker, 6:push_lock_0xE541, 7:malformed_toml_0xE101, "
        "8:bool_ttl_dot_repo_0xE101, 9:missing_expiry_0xE101, 10:unknown_breaker_halt, "
        "11:wrong_owner_release_0xE605, 12:disk_floor_breach, 13:warn_stagnant_1_runnable, "
        "14:stale_mutex_reap, 15:registry_hex_audit, 16:sealed_wave_receipt_noop]"
    )
    return EXIT_OK


def _add_guard_args(sub: argparse.ArgumentParser) -> None:
    sub.add_argument("--role", required=True, choices=ROLES)
    sub.add_argument("--mutex-path", type=pathlib.Path, default=DEFAULT_MUTEX_PATH)
    sub.add_argument("--lease-dir", type=pathlib.Path, default=DEFAULT_LEASE_DIR)
    sub.add_argument("--breaker-receipt", type=pathlib.Path, default=DEFAULT_BREAKER_RECEIPT)
    sub.add_argument("--order-file", type=pathlib.Path, default=None)
    sub.add_argument("--disk-path", type=pathlib.Path, default=DEFAULT_DISK_PATH)
    sub.add_argument("--free-gib-override", type=float, default=None)
    sub.add_argument("--repo", default=None)
    sub.add_argument("--owner", default=None)
    sub.add_argument("--claim-lease", action="store_true")
    sub.add_argument("--ttl-sec", type=int, default=DEFAULT_TTL_SEC)
    sub.add_argument("--ocel-path", type=pathlib.Path, default=None)
    sub.add_argument("--push-requested", action="store_true")
    sub.add_argument("--no-state-change", action="store_true")
    sub.add_argument("--no-source-change", action="store_true")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="MAPE-K 5-daemon autonomic cron guard and TOML lease manager.")
    parser.add_argument("--self-test", action="store_true", help="Run isolated mkdtemp self-test suite.")
    subparsers = parser.add_subparsers(dest="command")

    p_status = subparsers.add_parser("check-status", help="Read-only preflight check for a cron role.")
    _add_guard_args(p_status)

    p_tick = subparsers.add_parser("pre-tick", help="Acquire/release build_ceiling=1 mutex and run role guards.")
    _add_guard_args(p_tick)

    p_acq = subparsers.add_parser("acquire-lease", help="Acquire atomic 30m TTL TOML repo lease.")
    p_acq.add_argument("--repo", required=True)
    p_acq.add_argument("--owner", required=True)
    p_acq.add_argument("--lease-dir", type=pathlib.Path, default=DEFAULT_LEASE_DIR)
    p_acq.add_argument("--ttl-sec", type=int, default=DEFAULT_TTL_SEC)
    p_acq.add_argument("--ocel-path", type=pathlib.Path, default=DEFAULT_OCEL_HISTORY)

    p_rel = subparsers.add_parser("release-lease", help="Release owned TOML repo lease.")
    p_rel.add_argument("--repo", required=True)
    p_rel.add_argument("--owner", required=True)
    p_rel.add_argument("--lease-dir", type=pathlib.Path, default=DEFAULT_LEASE_DIR)

    p_reg = subparsers.add_parser("audit-registry", help="Validate refusal_registry.toml 0x[0-9A-F]{4} hex codes.")
    p_reg.add_argument("--registry-path", type=pathlib.Path, default=DEFAULT_REFUSAL_REGISTRY)

    args = parser.parse_args(argv)
    if args.self_test:
        return run_self_test()

    if args.command in ("check-status", "pre-tick"):
        code, lines = run_guard_check(
            role=args.role,
            mutex_path=args.mutex_path,
            lease_dir=args.lease_dir,
            breaker_receipt=args.breaker_receipt,
            order_file=args.order_file,
            disk_path=args.disk_path,
            free_gib_override=args.free_gib_override,
            acquire_mutex=(args.command == "pre-tick"),
            repo=args.repo,
            owner=args.owner,
            claim_lease=args.claim_lease,
            ttl_sec=args.ttl_sec,
            ocel_path=args.ocel_path,
            push_requested=args.push_requested,
            state_changed=not args.no_state_change,
            source_changed=not args.no_source_change,
        )
        stream = sys.stdout if code == EXIT_OK else sys.stderr
        for line in lines:
            print(line, file=stream)
        return code

    if args.command == "acquire-lease":
        try:
            lease_path, events = acquire_repo_lease(
                args.repo,
                args.owner,
                lease_dir=args.lease_dir,
                ttl_sec=args.ttl_sec,
                ocel_path=args.ocel_path,
            )
        except GuardError as exc:
            print(f"REFUSED {exc}", file=sys.stderr)
            return exc.exit_code
        for ev in events:
            print(ev)
        print(f"LEASE_ACQUIRED={lease_path}")
        return EXIT_OK

    if args.command == "release-lease":
        try:
            release_repo_lease(args.repo, args.owner, lease_dir=args.lease_dir)
        except GuardError as exc:
            print(f"REFUSED {exc}", file=sys.stderr)
            return exc.exit_code
        print(f"LEASE_RELEASED={args.repo}")
        return EXIT_OK

    if args.command == "audit-registry":
        try:
            valid_count, _ = validate_refusal_registry(args.registry_path)
        except GuardError as exc:
            print(f"REFUSED {exc}", file=sys.stderr)
            return exc.exit_code
        print(f"REGISTRY_OK valid={valid_count} bad_hex=0")
        return EXIT_OK

    parser.print_help(sys.stderr)
    return EXIT_INVALID


if __name__ == "__main__":
    raise SystemExit(main())

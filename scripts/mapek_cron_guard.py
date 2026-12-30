#!/opt/homebrew/bin/python3.13 -I
"""Autonomic cron guard, atomic build_ceiling = 1 mutex, and 1800s TOML lease manager.

Invoke with: /opt/homebrew/bin/python3.13 -I -B /Users/sac/graphlaw/scripts/mapek_cron_guard.py
Pure Python 3.13 stdlib, zero external deps, zero mocks, zero time.sleep.
"""

from __future__ import annotations

import argparse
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

DEFAULT_MUTEX_PATH = pathlib.Path("/Users/sac/sjira/receipts/v26.12.27/.mapek_build_ceiling_1.lock")
DEFAULT_LEASE_DIR = pathlib.Path("/Users/sac/sjira/receipts/leases")
DEFAULT_BREAKER_RECEIPT = pathlib.Path("/Users/sac/sjira/receipts/v26.12.29/mapek_s3star_s5_audit_receipt.toml")
DEFAULT_OCEL_HISTORY = pathlib.Path("/Users/sac/sjira/exports/sjira_history.ocel.json")
DEFAULT_ORDER_FILE = pathlib.Path(
    "/Users/sac/graphlaw/receipts/v26.12.22/dfcm_2027_logic/IMPLEMENTATION_EXECUTION_ORDER.toml"
)
DEFAULT_DISK_PATH = pathlib.Path("/Users/sac")

DEFAULT_TTL_SEC = 1800
DISK_FLOOR_GIB = 110.0

ROLES = ("monitor_analyze", "plan", "execute", "breaker", "crystal_edge")
ACTUATOR_ROLES = ("monitor_analyze", "plan", "execute", "crystal_edge")

REPO_NAME_RE = re.compile(r"\A[A-Za-z0-9._-]+\Z")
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


@contextlib.contextmanager
def build_ceiling_mutex(mutex_path: pathlib.Path = DEFAULT_MUTEX_PATH) -> Iterator[pathlib.Path]:
    """Acquire atomic mkdir/rmdir build_ceiling = 1 mutex; skip cleanly if already held."""
    mutex_path.parent.mkdir(parents=True, exist_ok=True)
    try:
        mutex_path.mkdir(exist_ok=False)
    except FileExistsError as exc:
        raise MutexHeldSkip("build_ceiling_mutex: LOCK_HELD_SKIP (mutex directory already exists)") from exc
    try:
        yield mutex_path
    finally:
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
        doc = json.loads(ocel_path.read_text(encoding="utf-8"))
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
    ev_digest = hashlib.sha512(
        f"{event_type}|{repo_name}|{owner}|{ts}|{len(doc['events'])}".encode("utf-8")
    ).hexdigest()
    obj_suffix = hashlib.sha512(repo_name.encode("utf-8")).hexdigest()[:12]
    doc["events"].append(
        {
            "id": f"ni:///sha-512;{ev_digest}",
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
    if not REPO_NAME_RE.fullmatch(repo_name):
        raise GuardError("0xE101", f"INVALID_LEASE_REPO ({repo_name})", EXIT_INVALID)
    if not owner.strip():
        raise GuardError("0xE101", "INVALID_LEASE_OWNER (empty)", EXIT_INVALID)
    if ttl_sec <= 0:
        raise GuardError("0xE101", f"INVALID_LEASE_TTL ({ttl_sec})", EXIT_INVALID)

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
            existing = _load_toml_file(lease_path, "acquire_repo_lease").get("lease", {})
            exp_raw = str(existing.get("lease_expires_utc", "")).strip()
            prev_owner = str(existing.get("owner", "")).strip()
            if exp_raw:
                exp_dt = _parse_utc(exp_raw)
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
    if not REPO_NAME_RE.fullmatch(repo_name):
        raise GuardError("0xE101", f"INVALID_LEASE_REPO ({repo_name})", EXIT_INVALID)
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
        existing = _load_toml_file(lease_path, "release_repo_lease").get("lease", {})
        if str(existing.get("owner", "")) != owner:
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
    if not REPO_NAME_RE.fullmatch(repo_name):
        raise GuardError("0xE101", f"INVALID_LEASE_REPO ({repo_name})", EXIT_INVALID)
    lease_path = lease_dir / f"{repo_name}.toml"
    if not lease_path.is_file():
        return True, "LEASE_CLEAR"
    existing = _load_toml_file(lease_path, "inspect_repo_lease").get("lease", {})
    exp_raw = str(existing.get("lease_expires_utc", "")).strip()
    prev_owner = str(existing.get("owner", "")).strip()
    now = (now_utc or _utc_now()).astimezone(datetime.timezone.utc)
    if exp_raw and _parse_utc(exp_raw) > now:
        if owner and prev_owner == owner:
            return True, f"LEASE_OWNED_BY_SELF ({repo_name})"
        return False, f"0xE605: LEASE_HELD ({repo_name} by {prev_owner})"
    return True, f"LEASE_EXPIRED_REAPABLE ({repo_name} prev_owner={prev_owner})"


def read_breaker_mode(breaker_receipt: pathlib.Path = DEFAULT_BREAKER_RECEIPT) -> str:
    if not breaker_receipt.is_file():
        return "UNKNOWN"
    data = _load_toml_file(breaker_receipt, "breaker_receipt")
    meta = data.get("receipt_meta", {})
    mode = meta.get("breaker_mode", data.get("breaker_mode", "UNKNOWN"))
    return str(mode).strip() or "UNKNOWN"


def measure_free_gib(disk_path: pathlib.Path = DEFAULT_DISK_PATH) -> float:
    target = disk_path if disk_path.exists() else pathlib.Path("/")
    st = os.statvfs(target)
    return (st.f_bavail * st.f_frsize) / float(1024**3)


def count_unblocked_work(order_file: pathlib.Path) -> int:
    if not order_file.is_file():
        return 0
    data = _load_toml_file(order_file, "order_file")
    if "work_items" in data:
        items = [it for it in data.get("work_items", []) if isinstance(it, dict)]
        status_by_id = {
            str(it.get("id", "")): str(it.get("status", "PENDING")).strip().upper()
            for it in items
            if it.get("id")
        }
        ready = 0
        for it in items:
            status = str(it.get("status", "PENDING")).strip().upper()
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
        return exc.exit_code, [f"REFUSED {exc}"]

    if breaker_mode == "TRIPPED_HALTED" and role != "breaker":
        return EXIT_BREAKER_HALTED, [
            f"REFUSED 0xE816: BREAKER_TRIPPED_HALTED role={role} breaker_mode={breaker_mode}"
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
        try:
            with build_ceiling_mutex(mutex_path):
                return _inside_guard()
        except MutexHeldSkip:
            return EXIT_OK, ["LOCK_HELD_SKIP"]
    else:
        if mutex_path.exists():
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
            assert any("BREAKER_TRIPPED_HALTED" in ln for ln in lines5a), lines5a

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

    print(
        "SELF_TEST_PASS checks=7 "
        "[1:mutex_skip, 2:lease_held_0xE605, 3:lease_reaped, 4:noop_empty_queue, "
        "5:tripped_halted_vs_breaker, 6:push_lock_0xE541, 7:malformed_toml_0xE101]"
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

    parser.print_help(sys.stderr)
    return EXIT_INVALID


if __name__ == "__main__":
    raise SystemExit(main())

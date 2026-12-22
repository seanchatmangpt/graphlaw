# PCCF v2 Wire-Frame Layout Map (`graphlaw` vs `planlaw`)

Authoritative byte-offset comparison between the two reconciled `768`-byte (`12 x 64`-byte cache-line aligned, `#[repr(C, align(64))]`) `PCCF` wire-frame representations:

- **`graphlaw`** ([`src/pccf.rs`](../src/pccf.rs#L41)): `Pccf` (`PCCFV2\0\0` header at `0x200`, Little-Endian, `OFF_ROOT_SEAL = 0x2C0`, refusal `0xE112`)
- **`planlaw`** ([`../../planlaw/src/dmedi.rs`](../../planlaw/src/dmedi.rs#L45)): `PccfV2Envelope` (`PCCF0002` header at `0x000`, Big-Endian, `OFF_PCCF_ROOT_SEAL = 0x2C0`, refusal `0xE812`)

---

## 1. High-Level Alignment & Invariants

| Property | `graphlaw::pccf::Pccf` | `planlaw::dmedi::PccfV2Envelope` |
| --- | --- | --- |
| Total frame length | `PCCF_LEN = 768` (`12 x 64 B`) | `PCCF_V2_LEN = 768` (`12 x 64 B`) |
| Struct alignment | `#[repr(C, align(64))]` | `#[repr(C, align(64))]` |
| Retired draft length | `RETIRED_PCCF_V1_LEN = 736` (rejected `0xE112`) | `PCCF_RETIRED_DRAFT_LEN = 736` (rejected `0xE812`) |
| Magic bytes | `"PCCFV2\0\0"` (`PCCF_V2_MAGIC`) | `"PCCF0002"` (`PCCF_MAGIC`) |
| Magic byte offset | `0x200` (Line 8, `OFF_MAGIC`) | `0x000` (Line 0, `0..8`) |
| Integer endianness | **Little-Endian (LE)** | **Big-Endian (BE)** |
| 8-rung / 8-lane ladder span | `0x000..0x200` (Lines `0..=7`, `512 B`) | `0x080..0x280` (Lines `2..=9`, `512 B`) |
| Shared envelope root seal span | **`[0x2C0..0x300]`** (Line 11, `OFF_ROOT_SEAL = 0x2C0`) | **`[0x2C0..0x300]`** (Line 11, `OFF_PCCF_ROOT_SEAL = 0x2C0`) |
| Line 11 root seal formula | `SHA-512(raw[0x000..0x2C0])` | `SHA-512(bytes[0x000..0x2C0])` |
| Verification refusal code | `PccfRefusal::*` (`"0xE112"`) | `GHexRefusal::E812_EnvelopeOrIfrCorrupted` (`0xE812`) |

> **Compatibility boundary:** Both formats share the `768`-byte size, `736`-byte retired-draft rejection, `64`-byte cache-line alignment, and Line 11 `[0x2C0..0x300]` full-envelope `SHA-512` root seal. Regions `[0x000..0x2C0]` are **not** wire-interoperable across the two parsers because magic offset (`0x200` vs `0x000`), magic value (`PCCFV2\0\0` vs `PCCF0002`), and endianness (`LE` vs `BE`) differ; cross-feeding frames fails closed (`0xE112` / `0xE812`).

---

## 2. Cache-Line Overview (`0x000..0x300`)

| Cache Line | Byte Range | Size | `graphlaw/src/pccf.rs` (`PCCFV2`, LE) | `planlaw/src/dmedi.rs` (`PCCF0002`, BE) |
| --- | --- | ---: | --- | --- |
| Line 0 | `0x000..0x040` | 64 B | Ladder Rung 0 (`OFF_LADDER`) | Header (`PCCF0002`, suite ID, version word, `upper_nte`, `header_fold`) |
| Line 1 | `0x040..0x080` | 64 B | Ladder Rung 1 | Ladder `root` (`SHA-512("affidavit.pccf.v2.root" \|\| binding \|\| ladder)`) |
| Line 2 | `0x080..0x0C0` | 64 B | Ladder Rung 2 | Radix-256 Ladder Lane 0 (`PCCF_LADDER_OFFSET = 128 = 0x080`) |
| Line 3 | `0x0C0..0x100` | 64 B | Ladder Rung 3 | Radix-256 Ladder Lane 1 |
| Line 4 | `0x100..0x140` | 64 B | Ladder Rung 4 | Radix-256 Ladder Lane 2 |
| Line 5 | `0x140..0x180` | 64 B | Ladder Rung 5 | Radix-256 Ladder Lane 3 |
| Line 6 | `0x180..0x1C0` | 64 B | Ladder Rung 6 | Radix-256 Ladder Lane 4 |
| Line 7 | `0x1C0..0x200` | 64 B | Ladder Rung 7 | Radix-256 Ladder Lane 5 |
| Line 8 | `0x200..0x240` | 64 B | Header & Envelope Identity (`OFF_HEADER = 0x200`) | Radix-256 Ladder Lane 6 |
| Line 9 | `0x240..0x280` | 64 B | Integer-Cent Range & Statutory Bounds (`OFF_BOUNDS = 0x240`) | Radix-256 Ladder Lane 7 |
| Line 10 | `0x280..0x2C0` | 64 B | Deontic Lease & Timing Binding (`OFF_DEONTIC = 0x280`) | Lease Binding (`pccf_lease_binding`, `640..704`) |
| **Line 11** | **`0x2C0..0x300`** | **64 B** | **Shared Root Seal (`OFF_ROOT_SEAL = 0x2C0`)** | **Shared Root Seal (`OFF_PCCF_ROOT_SEAL = 0x2C0`)** |

---

## 3. Exact Field-Level Byte Offset Tables

### 3.1 `graphlaw/src/pccf.rs` (`PCCFV2`, Little-Endian)

| Offset Range | Size | Constant | Field / Meaning | Type / Encoding |
| --- | ---: | --- | --- | --- |
| `0x000..0x200` | 512 B | `OFF_LADDER` (`PCCF_LADDER_LEN`) | 8-rung `SHA-512` causal proof ladder (`8 x 64 B`) | `[ [u8; 64]; 8 ]` |
| `0x200..0x208` | 8 B | `OFF_HEADER`, `OFF_MAGIC` | `magic` = `PCCF_V2_MAGIC` | `[u8; 8]` (`b"PCCFV2\0\0"`) |
| `0x208..0x20A` | 2 B | `OFF_VERSION` | `version` = `PCCF_V2_VERSION` (`2`) | `u16` LE |
| `0x20A..0x20B` | 1 B | `OFF_ENGINE_PROFILE` | `engine_profile` (`0x01` commercial, `0x02` charitable direct) | `u8` |
| `0x20B..0x20C` | 1 B | `OFF_RECEIPT_PROFILE` | `receipt_profile` (`0x01` Phase0, `0x02` CNSA2-NSS, `0x03` EU-NATO-Hybrid) | `u8` |
| `0x20C..0x20E` | 2 B | `OFF_REFUSAL_CODE` | `refusal_code` | `u16` LE |
| `0x20E..0x210` | 2 B | `OFF_STATUTORY_FLAGS` | `statutory_flags` (bits `0..=4` defined; bits `5..=15` must be `0`) | `u16` LE |
| `0x210..0x220` | 16 B | `OFF_OID_ARC_TAIL` | `oid_arc_tail` | `[u8; 16]` |
| `0x220..0x228` | 8 B | `OFF_CALVER_ORDINAL` | `calver_epoch_ordinal` | `u64` LE |
| `0x228..0x240` | 24 B | `OFF_CRON_TZDB_PREFIX` | `cron_tzdb_pin_prefix` | `[u8; 24]` |
| `0x240..0x250` | 16 B | `OFF_BOUNDS`, `OFF_ORIGINATED_CENTS` | `originated_cents` | `u128` LE |
| `0x250..0x260` | 16 B | `OFF_SETTLED_CENTS` | `settled_cents` | `u128` LE |
| `0x260..0x268` | 8 B | `OFF_PLATFORM_FEE_CENTS` | `platform_fee_cents` | `u64` LE |
| `0x268..0x270` | 8 B | `OFF_FLOOR_HAIRCUT_CENTS` | `floor_haircut_cents` | `u64` LE |
| `0x270..0x278` | 8 B | `OFF_ADMISSIBLE_DEDUCTION_CENTS` | `admissible_deduction_cents` | `u64` LE |
| `0x278..0x280` | 8 B | `OFF_CARRYFORWARD_CENTS` | `carryforward_cents` | `u64` LE |
| `0x280..0x288` | 8 B | `OFF_DEONTIC`, `OFF_CWA_ISSUED_EPOCH` | `cwa_issued_epoch_sec` | `i64` LE |
| `0x288..0x290` | 8 B | `OFF_RETURN_CUTOFF_EPOCH` | `return_cutoff_epoch_sec` (enforced `>= cwa_issued_epoch_sec`) | `i64` LE |
| `0x290..0x2A0` | 16 B | `OFF_P28_SIL_LEASE_ID` | `p28_sil_lease_id` | `u128` LE |
| `0x2A0..0x2C0` | 32 B | `OFF_ODRL_POLICY_HASH` | `odrl_policy_oid_hash` | `[u8; 32]` |
| `0x2C0..0x300` | 64 B | `OFF_ROOT_SEAL` | `envelope_sha512_root` = `SHA-512(raw[0x000..0x2C0])` | `[u8; 64]` |

### 3.2 `planlaw/src/dmedi.rs` (`PCCF0002`, Big-Endian)

| Offset Range | Size | Constant / Slice | Field / Meaning | Type / Encoding |
| --- | ---: | --- | --- | --- |
| `0x000..0x008` | 8 B | `0..8` (`PCCF_MAGIC`) | `magic` = `b"PCCF0002"` | `[u8; 8]` |
| `0x008..0x00C` | 4 B | `8..12` (`PCCF_SUITE_ID`) | Suite identifier = `0x0512_0768` | `u32` BE |
| `0x00C..0x010` | 4 B | `12..16` | Version / mode word = `1` (covered by Line 11 `env_hash`) | `u32` BE |
| `0x010..0x018` | 8 B | `16..24` | `upper_nte` (proven `0 <= metric_v <= upper_nte`) | `u64` BE |
| `0x018..0x040` | 40 B | `24..64` | `pccf_header_fold` = `SHA-512("affidavit.pccf.v2.hdr" \|\| lease_id_BE \|\| epoch_BE \|\| binding \|\| root)[..40]` | `[u8; 40]` |
| `0x040..0x080` | 64 B | `64..PCCF_LADDER_OFFSET` | `root` = `SHA-512("affidavit.pccf.v2.root" \|\| binding \|\| bytes[0x080..0x280])` | `[u8; 64]` |
| `0x080..0x280` | 512 B | `PCCF_LADDER_OFFSET..640` | 8 radix-256 `SHA-512` ladder lanes (`8 x 64 B`), lane `l` at `0x080 + l * 64` | `[ [u8; 64]; 8 ]` |
| `0x280..0x2C0` | 64 B | `640..OFF_PCCF_ROOT_SEAL` | `binding` = `SHA-512("affidavit.pccf.v2.lease-bind" \|\| base_bind \|\| lease_id_BE \|\| epoch_BE)` | `[u8; 64]` |
| `0x2C0..0x300` | 64 B | `OFF_PCCF_ROOT_SEAL..PCCF_V2_LEN` | `env_hash` = `SHA-512(bytes[0x000..0x2C0])` | `[u8; 64]` |

---

## 4. Convergence Item: `AoQ` 192-Byte Wire Prefix Magic (`b"AOQ1"` → `b"AOQ\0"`)

Separate from the `768`-byte `PCCF` frame above, the companion `192`-byte (`3 x 64 B`, `0xC0`) `AoQ` wire prefix magic has been cut over from `b"AOQ1"` to `b"AOQ\0"` in `planlaw @ 3a6365f` (`courts dmedi_dflss_l16` `3/3` PASS; domain separator `b"AOQ1-V4-HDR-TAG!"` retained):

| Crate / File | Symbol | Magic (`0x00..0x04`) | Length / Max Payload | Header Auth / Status |
| --- | --- | --- | --- | --- |
| `planlaw` ([`../../planlaw/src/dmedi.rs`](../../planlaw/src/dmedi.rs#L49-L60)) | `Aoq1V4Prefix` (`AOQ1_MAGIC`) | `b"AOQ\0"` (version `0x0004` BE) | `192 B` / `65_536 B` | Keyed `SHA-512` tag (domain separator `b"AOQ1-V4-HDR-TAG!"` retained: `b"AOQ1-V4-HDR-TAG!" \|\| auth_key \|\| bytes[0..128]`); **converged** in `planlaw @ 3a6365f` (`courts dmedi_dflss_l16` `3/3` PASS) |
| `smalt` ([`../../smalt/crates/aoq-wire/src/lib.rs`](../../smalt/crates/aoq-wire/src/lib.rs#L21-L25)) | `AOQ_MAGIC` (`AoQ v26.12.21`) | `b"AOQ\0"` (`AOQ_CALVER_BCD = 0x2612_2100` BE) | `192 B` / `65_536 B` | Canonical; AES-256-GMAC `prefix_tag` over `176 B` AAD (`aoq_wire_fuzz.rs:189` rejects `b"AOQ1"`) |

> **Status:** `OFF_PCCF_ROOT_SEAL = 0x2C0` is reconciled with `graphlaw::pccf::OFF_ROOT_SEAL = 0x2C0`. In `planlaw @ 3a6365f`, `AOQ1_MAGIC` cut over to `b"AOQ\0"` (`courts dmedi_dflss_l16` `3/3` PASS; domain separator `b"AOQ1-V4-HDR-TAG!"` retained). The remaining header layout (`version`/`epoch`/`seq` LE vs `calver`/`lease_epoch`/`frame_seq` BE + `AES-256-GMAC`) remains open for wire convergence; cross-feeding `planlaw::dmedi::Aoq1V4Prefix` into `aoq-wire` is not yet wire-interoperable.

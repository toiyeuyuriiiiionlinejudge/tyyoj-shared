# `tyyoj-shared` Wire Protocol, Verdicts, Scoring & Ordering

This document is the normative reference for the shared Rust crate used by
Toi Yêu Yuri Online Judge (`TYYOJ` / `toiyeuyuriiiiionlinejudge`). It describes
the exact TCP judge-bridge framing, the canonical verdict vocabulary, the six
contest scoring formats, the Elo/MMR rating kernel, and the natural-sort
comparator implemented in `src/`.

| Source module | Normative surface |
| --- | --- |
| `src/bridge.rs` | `!I` + zlib + JSON framing, bridge envelopes, job/result schemas |
| `src/verdict.rs` | 14 canonical verdict codes |
| `src/scoring.rs` | 6 contest formats and score aggregation |
| `src/rating.rs` | Elo expected-win and MMR-style delta math |
| `src/safety.rs` | natural ordering, SSRF, Zip-Slip, constant-time comparison |
| `src/problem_manifest.rs` | `init.yml` test-data manifest schema |

---

## 1. TCP Judge Bridge Framing (`src/bridge.rs`)

`tyyoj-backend` listens on the judge bridge at `0.0.0.0:9999`. Every message in
both directions uses one framing rule: a 4-byte unsigned big-endian length
prefix followed by a zlib-compressed UTF-8 JSON body.

### 1.1 Exact frame layout

```text
 byte 0                       byte 3 byte 4                       byte 4 + N - 1
+-------------------------------+-----------------------------------------------+
| N = compressed body length    | N bytes: zlib stream wrapping UTF-8 JSON      |
| u32, big-endian (`!I`)        | (RFC 1950 zlib header + DEFLATE payload)      |
+-------------------------------+-----------------------------------------------+
```

- The prefix is exactly 4 bytes, unsigned, big-endian. It is the Python
  `struct` format `!I` and the Rust `write_u32::<BigEndian>` /
  `read_u32::<BigEndian>` representation.
- `N` counts the **compressed** body only. It never includes the 4-byte prefix.
- The body is a standard zlib stream (not raw DEFLATE, not gzip). It
  decompresses to a UTF-8 JSON document.
- There is no magic byte, version field, checksum, or padding. A frame is
  self-delimiting solely through `N`.

### 1.2 Encoding algorithm

`encode_packet<T: Serialize>(value)` performs exactly these steps:

1. `serde_json::to_vec(value)` produces compact UTF-8 JSON.
2. The JSON bytes are written through `flate2::write::ZlibEncoder` using
   `Compression::default()`.
3. The compressed bytes are length-prefixed with `compressed.len()` as a
   big-endian `u32`.
4. The returned `Vec<u8>` is `4 + compressed.len()` bytes and is ready to write
   to the TCP stream.

Decoding reverses the process with `flate2::read::ZlibDecoder` followed by
`serde_json::from_slice`.

### 1.3 Stream reassembly

TCP may split or coalesce frames. `read_packet_from_slice(buffer)` carves at most
one frame from the front of an accumulated buffer:

1. If `buffer.len() < 4`, return `Ok(None)` and read more bytes.
2. Read `N` as big-endian `u32`.
3. If `N > MAX_PACKET_SIZE`, return `BridgeError::PacketTooLarge(N)` and close
   the connection.
4. If `buffer.len() < 4 + N`, return `Ok(None)` and read more bytes.
5. Otherwise return `Ok(Some((4 + N, buffer[4..4 + N].to_vec())))`; the caller
   must discard exactly `4 + N` consumed bytes before parsing the next frame.

### 1.4 Hard limits

| Constant | Value | Meaning |
| --- | --- | --- |
| `MAX_PACKET_SIZE` | `64 * 1024 * 1024` = `67,108,864` bytes | Maximum compressed body length |
| Prefix width | 4 bytes | Big-endian `u32` |
| Compression | zlib, default level | `flate2` default |

The shared helper caps the **compressed** frame only. It does not impose a
separate decompressed-size cap, because zlib expansion is payload-dependent.
Every service that calls `decode_packet` MUST enforce its own decompressed JSON
ceiling and a read deadline before deserialization, and MUST treat a malformed
zlib stream or invalid JSON as a protocol violation.

### 1.5 Message envelope

`BridgeMessage` is an internally tagged enum using the JSON field `type`:

| `type` | Direction | Payload |
| --- | --- | --- |
| `handshake` | judge → backend | `name`, `key`, `problems[]` |
| `handshake_response` | backend → judge | `status`, `message` |
| `dispatch_job` | backend → judge | `SubmissionJob` |
| `job_result` | judge → backend | `SubmissionResult` |
| `problem_updated` | backend → judge | `problem_code` |

Example handshake JSON before compression:

```json
{
  "type": "handshake",
  "name": "judge-1",
  "key": "<shared bridge secret>",
  "problems": ["aplusb", "fibonacci"]
}
```

The backend verifies `key` with `tyyoj_shared::safety::constant_time_str_eq`
before accepting the worker or dispatching any job. A rejected handshake
returns `handshake_response` with a non-`ok` status and the connection is
closed. `problems` lists only slugs physically present in that judge's data
directory; the backend uses it for dispatch eligibility, not as proof of
test-data freshness.

### 1.6 `dispatch_job` — `SubmissionJob`

| Field | Type | Default | Meaning |
| --- | --- | --- | --- |
| `submission_id` | `i32` | required | Submission primary key |
| `problem_code` | `String` | required | Problem slug / test-data directory |
| `language` | `String` | required | Language key (`CPP14`, `PY3`, `JAVA`, …) |
| `source_code` | `String` | required | Submitted source text |
| `time_limit_ms` | `u64` | required | Per-case time limit in milliseconds |
| `memory_limit_kb` | `u64` | required | Memory cap in kibibytes |
| `testcases` | `TestCaseJob[]` | required | Ordered cases to evaluate |
| `grader` | `String` | `"standard"` | Grader strategy |
| `io_method` | `String` | `"standard"` | `"standard"` or `"file"` |
| `io_input_file` | `String` | `""` | Sandbox input filename for file I/O |
| `io_output_file` | `String` | `""` | Sandbox output filename for file I/O |
| `checker` | `String` | `"standard"` | `standard`, `floats`, `bridged`, … |
| `checker_args` | `String` | `""` | Checker flags / tolerance |
| `custom_checker_file` | `String` | `""` | Relative custom checker path |
| `output_limit_length` | `u64?` | `None` | Per-case stdout byte ceiling (OLE) |
| `short_circuit` | `bool` | `false` | Stop after first failing case/batch |
| `partial_points` | `bool` | `true` | Preserve points from passing cases |
| `use_problem_dir` | `bool` | `false` | Read test data from the mounted problem directory |

Each `TestCaseJob` carries `id`, inline `input_data` / `output_data`, `points`,
`case_type` (`"normal"`, `"pretest"`, …), optional `input_file` / `output_file`,
`batch_number` (`0` = unbatched), `batch_points`, and `is_pretest`.

### 1.7 `job_result` — `SubmissionResult`

| Field | Type | Meaning |
| --- | --- | --- |
| `submission_id` | `i32` | Evaluated submission |
| `verdict` | `String` | Overall canonical verdict code |
| `points` | `f64` | Total earned points |
| `time_taken_ms` | `u64` | Cumulative runtime |
| `memory_taken_kb` | `u64` | Peak memory |
| `testcases` | `TestCaseResult[]` | Per-case breakdown in execution order |
| `compile_error` | `String?` | Compiler stderr when `CE` |

Each `TestCaseResult` carries `testcase_id`, `verdict`, `points`,
`time_taken_ms`, `memory_taken_kb`, `stdout`, and `stderr`.

### 1.8 `problem_updated`

When a problem archive, `init.yml`, or test-data file changes, the backend sends
`{ "type": "problem_updated", "problem_code": "<slug>" }`. The judge MUST treat
its cached copy of that slug as stale and reload it before the next dispatch.

---

## 2. Canonical Verdicts — 14 Codes (`src/verdict.rs`)

`Verdict` is a `Copy` enum serialized by its exact uppercase code. The full set
is exactly 14 values:

| # | Code | Display label | Final? | Meaning |
| --- | --- | --- | --- | --- |
| 1 | `AC` | Accepted | yes | All required cases/batches passed |
| 2 | `WA` | Wrong Answer | yes | Checker rejected the output |
| 3 | `TLE` | Time Limit Exceeded | yes | Per-case time limit exceeded |
| 4 | `MLE` | Memory Limit Exceeded | yes | Memory cap exceeded |
| 5 | `OLE` | Output Limit Exceeded | yes | Captured stdout exceeded the limit |
| 6 | `IR` | Invalid Return | yes | Non-zero exit or invalid checker status |
| 7 | `RTE` | Runtime Error | yes | Signal termination / runtime fault |
| 8 | `CE` | Compile Error | yes | Compilation failed |
| 9 | `IE` | Internal Error | yes | Judge or infrastructure failure |
| 10 | `SC` | Short-Circuited | yes | Skipped after an earlier failure |
| 11 | `AB` | Aborted | yes | Cancelled by an administrator or request |
| 12 | `QU` | Queued | no | Waiting for an available judge worker |
| 13 | `P` | Pending | no | Awaiting initial dispatch |
| 14 | `D` | Judging | no | Currently executing |

Rules:

- `is_final()` is `true` for every code except `QU`, `P`, and `D`.
- `is_accepted()` is `true` only for `AC`.
- `Display` emits the short code (`"AC"`, `"TLE"`, …), never the display label.
- The numeric table order is presentation order only; wire values are strings,
  not ordinals. Never persist an enum discriminant as the verdict.

---

## 3. Contest Scoring Formats (`src/scoring.rs`)

`ContestFormat` has exactly six variants. Input is a slice of best-per-problem
`ProblemAttempt` records: `points`, `max_points`, `solved`,
`submission_time_seconds`, and `failed_attempts` (penalized failures before the
scoring submission). Output is `ContestScore { total_points, penalty_seconds,
solved_count }`.

Notation: `S` is the number of attempts with `solved == true`; `t_i` is
`submission_time_seconds`; `f_i` is `failed_attempts`.

| Format | `total_points` | `penalty_seconds` | `solved_count` |
| --- | --- | --- | --- |
| `TYYOJ` | `Σ points_i` over **all** attempts | `Σ_{solved} (t_i + 600·f_i)` | `S` |
| `ICPC` | `S` (binary solve count) | `Σ_{solved} (t_i + 1200·f_i)` | `S` |
| `IOI` | `Σ points_i` over **all** attempts | `max_i t_i` over all attempts | `S` |
| `LegacyIOI` | identical to `IOI` | identical to `IOI` | `S` |
| `AtCoder` | `Σ_{solved} points_i` | `Σ_{solved} (t_i + 300·f_i)` | `S` |
| `ECOO` | `Σ_{solved} max(points_i − min(0.05·t_i, 0.4·points_i), 0)` | `0` | `S` |

Per-format notes:

- **`TYYOJ` (default):** partial points count because every attempt contributes
  `points_i`. Only solved problems add time and a 10-minute (`600 s`) penalty
  per failed attempt.
- **`ICPC`:** ranking is by solved count first, then ascending penalty. Each
  solved problem adds its solve time plus 20 minutes (`1200 s`) per failed
  attempt. Unsolved problems contribute nothing.
- **`IOI` / `LegacyIOI`:** total is the sum of best scores, including partial
  scores on unsolved problems. The tie-breaker is the latest score-improving
  submission time, represented here as the maximum `t_i`. The two variants share
  one aggregation path.
- **`AtCoder`:** only solved problems contribute points; each solved problem
  adds its solve time plus 5 minutes (`300 s`) per failed attempt.
- **`ECOO`:** binary points with linear time decay. The decay is
  `min(0.05·t_i, 0.4·points_i)`, so a solve can lose at most 40% of its points,
  and the score floors at `0`. `penalty_seconds` is always `0`.

`ProblemAttempt` is expected to already be the best result per problem. The
aggregator does not deduplicate, sort, or filter attempts; callers must pass one
record per contest problem in the intended order.

---

## 4. Elo / MMR Rating Math (`src/rating.rs`)

The rating kernel consumes `ParticipantRating { user_id, current_rating,
current_volatility, rank }` with 1-based `rank`, and returns one
`RatingChange { user_id, old_rating, new_rating, delta }` per input in the same
order.

### 4.1 Expected pairwise win probability

For players A and B:

```text
E(A, B) = 1 / (1 + 10^((R_B − R_A) / 400))
```

`E(A, B)` lies strictly between `0` and `1`. Equal ratings yield `0.5`. A
400-point advantage yields approximately `0.909`.

### 4.2 Expected rank

For participant `p`, the expected rank is one plus the sum of pairwise win
probabilities of every **other** participant over `p`:

```text
E_rank(p) = 1 + Σ_{o ≠ p} E(o, p)
```

This is the expected number of opponents who finish ahead of `p`, plus one.

### 4.3 Delta and new rating

```text
raw_delta = (E_rank(p) − rank(p)) · 16
delta     = clamp(raw_delta, −150, 150)
new       = max(round(current_rating + delta), 0)
reported  = new − old
```

Properties:

- Deltas are hard-clamped to `[−150.0, 150.0]` before rounding.
- Final ratings are rounded to the nearest integer and floored at `0.0`.
- `RatingChange.delta` is recomputed as `new_rating − old_rating`, so it
  reflects rounding and the zero floor, not the raw clamped value.
- A contest with `n <= 1` participants returns zero change for every entry,
  preserving the input rating.
- `current_volatility` is carried in the input schema for future use but is not
  read by this Elo kernel. It must not be interpreted as a K-factor.

### 4.4 Worked example

Two participants, both rated `1500`, ranks `1` and `2`:

```text
E(1, 2) = E(2, 1) = 0.5
E_rank(1) = 1 + 0.5 = 1.5
E_rank(2) = 1 + 0.5 = 1.5

delta(1) = (1.5 − 1) · 16 = +8
delta(2) = (1.5 − 2) · 16 = −8
```

The winner gains `8`, the loser loses `8`, before rounding.

---

## 5. Natural Ordering (`src/safety.rs::natural_cmp`)

`natural_cmp(a, b)` provides deterministic, case-insensitive natural ordering so
that `TEST2` sorts before `TEST10`. It compares byte-by-byte with these rules:

1. **Digit runs are numeric.** When both current bytes are ASCII digits, consume
   the maximal digit run on each side. Strip leading `0` bytes, then compare
   trimmed length first and lexicographically second. This orders by numeric
   magnitude without integer overflow.
2. **Leading zeros break numeric ties.** If the numeric values are equal, the
   run with fewer original digits sorts first. Therefore `TEST2 < TEST02`.
3. **Non-digit bytes are ASCII-lowercased.** If the lowercased bytes differ,
   that byte order decides. If they match, advance both sides.
4. **Prefix exhaustion.** If one string ends first, the shorter byte length sorts
   first.
5. **Final tie-break is case-sensitive.** When lengths are equal, compare the
   original strings with `a.cmp(b)` so the comparator remains a total order and
   never reports equality for distinct case variants.

Examples:

```text
natural_cmp("TEST2",  "TEST10")  == Less
natural_cmp("test2",  "TEST10")  == Less
natural_cmp("TEST02", "TEST2")   == Greater
natural_cmp("a1b",    "a01b")    == Greater
natural_cmp("A",      "a")       == Less      // case-sensitive final tie-break
```

Use `natural_cmp` for test-case filenames, archive entries, batch labels, and
any user-visible ordered list that contains embedded numbers. Do not use plain
lexicographic sorting for these surfaces.

---

## 6. Safety Primitives Cross-Reference

The exact SSRF allow/deny matrix, Zip-Slip normalization rules, filename
validation, archive extraction requirements, and constant-time secret
comparison are specified in [`../SECURITY.md`](../SECURITY.md). In summary:

- `validate_safe_http_url_syntax` enforces `http`/`https`, rejects credentials,
  control characters, obfuscated numeric hosts, loopback/private/link-local/
  metadata targets, CGNAT, benchmark, and IPv6 ULA/link-local ranges.
- `sanitize_relative_path` rejects absolute paths, Windows drive prefixes,
  `..`, NUL/control bytes, and reserved `.archive*` / `.staging*` segments.
- `sanitize_single_filename` accepts exactly one normal path component.
- `sanitize_identifier_slug` accepts only ASCII alphanumerics, `_`, and `-`.
- `constant_time_str_eq` compares SHA-256 digests plus lengths in constant time.

---

## 7. `init.yml` Manifest (`src/problem_manifest.rs`)

`ProblemInitManifest` is the serializable test-data contract shared by the
backend and judge:

| Field | Default | Meaning |
| --- | --- | --- |
| `archive` | `""` | Source archive filename |
| `grader` | `"standard"` | Grader type |
| `io_method` | `"standard"` | `standard` or `file` |
| `io_input_file` | `""` | Input filename for file I/O |
| `io_output_file` | `""` | Output filename for file I/O |
| `checker` | `"standard"` | Checker strategy |
| `checker_args` | `""` | Checker arguments / tolerance |
| `custom_checker_file` | `""` | Relative custom checker path |
| `output_limit_length` | `None` | Per-case stdout ceiling; shared default is 20 MiB |
| `short_circuit` | `false` | Stop after first failure |
| `partial_points` | `true` | Award partial points |
| `test_cases` | `[]` | Ordered singles and batches |

`InitTestCaseEntry` is untagged and accepts either:

- a single case: `{ in, out, points, is_pretest? }`; or
- a batch: `{ batched: [{ in, out, is_pretest? }], points, batch_number?,
  is_pretest? }`, where the batch points are awarded only if every subcase
  passes.

`DEFAULT_OUTPUT_LIMIT_BYTES` is `20 * 1024 * 1024` (20 MiB). YAML round-trips
through `to_yaml()` / `from_yaml()` and every path inside the manifest must be
validated with `sanitize_relative_path` before it is joined to a filesystem
root.

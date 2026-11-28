# Security Policy

## Supported Versions

| Version | Supported          |
| ------- | ------------------ |
| 0.1.x   | :white_check_mark: |

## Security Architecture & Runbooks

Toi Yêu Yuri Online Judge (`TYYOJ` / `toiyeuyuriiiiionlinejudge`) enforces
defense-in-depth controls across edge rate limiting (Nginx + Redis sliding
window), strict sandbox isolation (Podman rootless containers with
`--network=none`, `--read-only`, `--cap-drop=ALL`, `--pids-limit=32`), Argon2id +
`HttpOnly`/`SameSite=Lax` sessions, TOTP anti-replay, WebAuthn monotonic
`sign_count`, SSRF filtering, and integrity-verified chunked uploads:

- Threat Model & Security Architecture: `/docs/#/security/THREAT_MODEL_AND_ARCHITECTURE.md` (`tyyoj-docs`)
- Rate Limiting & Abuse Prevention: `/docs/#/security/RATE_LIMITING_AND_ABUSE_PREVENTION.md`
- Podman & Host Hardening Guide: `/docs/#/security/PODMAN_AND_HOST_HARDENING.md`
- Incident Response Runbook: `/docs/#/security/INCIDENT_RESPONSE_RUNBOOK.md`

`tyyoj-shared` is the single source of truth for the cross-service security
primitives described below. Backend, judge, media, and realtime services MUST
call these helpers instead of re-implementing local variants.

---

## 1. SSRF Guard (`src/safety.rs::validate_safe_http_url_syntax`)

Any user-supplied or manifest-supplied URL that may cause an outbound HTTP(S)
request passes through `validate_safe_http_url_syntax(raw,
allow_relative_prefix)` before any socket is opened.

### 1.1 Input rejection order

The validator fails closed in this order:

1. **Control characters.** Any `char::is_control()` in the raw string is
   rejected before trimming.
2. **Empty input.** After trimming, an empty string returns `("", None)`.
3. **Unsafe characters.** Any whitespace, `"`, `'`, `<`, or `>` is rejected.
4. **Optional relative paths.** When `allow_relative_prefix` is `Some(prefix)`
   and the trimmed value starts with that prefix and does **not** start with
   `//`, it is accepted as an internal site-relative path and returned without
   host resolution. This is the only non-absolute form allowed.
5. **WHATWG parse.** The value must parse as an absolute URL.
6. **Scheme allowlist.** Only `http` and `https` are accepted. `javascript:`,
   `data:`, `file:`, `ftp:`, and every other scheme are rejected.
7. **Credential rejection.** `parsed.username()` must be empty and
   `parsed.password()` must be `None`; embedded `user:pass@host` is rejected.
8. **Obfuscated numeric hosts.** The raw authority host is extracted before
   WHATWG normalization and rejected if it is all decimal digits, starts with
   `0x`, or has a dot-segment that starts with `0x` or is a multi-character
   all-digit segment starting with `0`. This blocks integer, hex, and octal IP
   encodings such as `0x7f000001`, `2130706433`, and `0177.0.0.1`.
9. **Host classification** (see below).
10. **Port selection.** For DNS domains the port is
    `parsed.port_or_known_default().unwrap_or(80)`; the pair is returned for
    runtime resolution.

### 1.2 Host and address denylist

**DNS hostnames** are lowercased and rejected when empty or when they match:

- `localhost`, `*.localhost`
- `*.local`
- `*.internal`
- `metadata`
- `metadata.google.internal`

**IPv4 literals** are rejected when any of the following is true:

| Range / property | Examples |
| --- | --- |
| Loopback `127.0.0.0/8` | `127.0.0.1`, `127.1.2.3` |
| RFC 1918 private | `10/8`, `172.16/12`, `192.168/16` |
| Link-local `169.254.0.0/16` | `169.254.169.254` |
| Multicast `224.0.0.0/4` | `224.0.0.1` |
| Broadcast | `255.255.255.255` |
| Unspecified `0.0.0.0` | `0.0.0.0` |
| This-network `0.0.0.0/8` | `0.1.2.3` |
| CGNAT `100.64.0.0/10` | `100.64.0.1` |
| Benchmark `198.18.0.0/15` | `198.18.0.1`, `198.19.255.255` |

**IPv6 literals** are rejected when any of the following is true:

- Loopback `::1`, unspecified `::`
- Multicast `ff00::/8`
- Unique Local Address `fc00::/7`
- Link-local `fe80::/10`
- IPv4-mapped `::ffff:a.b.c.d` whose embedded IPv4 address is forbidden; the
  mapped address is unwrapped and re-checked with the IPv4 table above.

### 1.3 Return contract and DNS rebinding

The function returns `(normalized_url, Option<(hostname, port)>)`:

- A DNS hostname returns `Some((lowercase_host, port))`. The caller MUST resolve
  the hostname at connect time and re-check **every** resolved address with
  `is_forbidden_ip` before connecting. A hostname that passed syntax validation
  is not trusted to resolve to a public address, and a previously resolved
  public address is not trusted after a DNS change.
- An IP literal returns `None` because no separate resolution step is needed;
  the literal has already been checked.
- A safe relative path returns `None`.

Callers MUST also disable automatic redirect following or re-validate every
redirect target with the same function, because a public URL can redirect to a
blocked literal or hostname.

### 1.4 Administrator base URL exception

`validate_http_base_url` is intentionally different. It validates the
administrator-configured public media base URL and permits local/intranet hosts
(for example a local Nginx origin) while still enforcing:

- Maximum length `512` characters.
- Empty input resets to an empty string.
- Trailing slashes are stripped.
- No control characters, whitespace, `?`, `#`, `"`, `'`, `<`, or `>`.
- Scheme must be `http` or `https`.
- A host is required.
- No embedded credentials, query string, or fragment.

This exception is only for operator-controlled configuration. It MUST NOT be
used to validate end-user-supplied media URLs.

### 1.5 Constant-time secret comparison

`constant_time_str_eq(a, b)` compares `SHA-256(a)` and `SHA-256(b)` with
`subtle::ConstantTimeEq`, then separately compares the two length values as
little-endian `u64` in constant time. Both the digest equality and the length
equality must hold. This avoids length- and content-dependent early exits for
the bridge handshake key, webhook tokens, and similar shared secrets.

---

## 2. Path and Archive Guards (Zip-Slip)

Archive entry names are attacker-controlled. Never join a raw entry name to a
destination directory.

### 2.1 `sanitize_relative_path` — archive-relative paths

The function normalizes and validates one archive-relative path:

1. Reject empty input.
2. Reject NUL (`\0`) and any control character.
3. Reject a leading `/` or `\` (absolute paths).
4. Reject a Windows drive prefix: two or more bytes where byte 0 is ASCII
   alphabetic and byte 1 is `:`.
5. Normalize every `\` to `/`.
6. Split on `/`:
   - Skip empty segments and `.` segments.
   - Reject `..` segments (directory traversal).
   - Reject any segment containing `:`.
   - Reject segments starting with `.archive` or `.staging` (reserved internal
     directories).
7. Rejoin with `/`; an input consisting only of directory markers returns an
   empty string.
8. Re-parse the joined path and require every component to be
   `Component::Normal`.

Accepted example:

```text
"TEST01\trappingrain.INP" -> "TEST01/trappingrain.INP"
```

Rejected examples:

```text
"../etc/passwd"
"/etc/passwd"
"C:\Windows\win.ini"
".staging/foo"
".archive/tmp"
"a/../../b"
```

### 2.2 `sanitize_single_filename` — one flat filename

For I/O filenames that must live directly inside one directory, the validator:

- Trims the input.
- Allows an empty string only when `allow_empty` is `true`.
- Rejects length above `max_len`.
- Rejects `/`, `\`, `:`, `..`, NUL, and control characters.
- Requires exactly one `Component::Normal` and nothing else.

Use this for `io_input_file`, `io_output_file`, and any filename that must not
contain a directory component.

### 2.3 `sanitize_identifier_slug` — problem codes and keys

Identifiers are trimmed and must be non-empty, at most `max_len` bytes, and
contain only ASCII alphanumerics, `_`, or `-`. This blocks path separators,
Unicode confusables, whitespace, and shell metacharacters in slugs.

### 2.4 Extraction requirements for callers

`tyyoj-shared` validates names; the extractor must still enforce these
defense-in-depth rules:

1. Validate **every** entry name with `sanitize_relative_path` before writing.
2. Reject absolute paths, `..`, and drive prefixes even if a library claims to
   sanitize them already.
3. Reject symlink and hardlink entries, or resolve them only inside the staging
   root and verify the final canonical path remains under that root.
4. Create the destination with a canonicalized prefix check:
   `canonical(dest).starts_with(canonical(staging_root))`.
5. Enforce per-entry and total uncompressed size limits to prevent zip bombs.
6. Enforce a maximum entry count and reject duplicate normalized names.
7. Extract into a fresh `.staging*` directory, validate the completed tree, then
   atomically rename into place. Never extract directly over live problem data.
8. Delete the staging directory on any validation or extraction failure.

The reserved `.archive*` and `.staging*` prefixes exist so user archives cannot
collide with these internal directories.

---

## 3. Judge Bridge Transport Hardening

The bridge framing is specified in [`docs/PROTOCOL.md`](docs/PROTOCOL.md).
Security requirements:

- **Frame cap.** `MAX_PACKET_SIZE` is 64 MiB of compressed body. A declared
  length above it raises `BridgeError::PacketTooLarge` and the connection MUST
  be closed.
- **Decompression cap.** The shared decoder does not cap decompressed output.
  Each service MUST enforce a decompressed JSON limit before deserialization to
  prevent zlib bombs.
- **Read deadlines.** Every frame read MUST have an idle timeout; a partial
  header or partial body must not hold a worker slot indefinitely.
- **Authentication.** The `handshake` key is compared with
  `constant_time_str_eq`. Failed handshakes are rejected before dispatch.
- **No implicit trust.** `problems[]` is an eligibility hint only. The backend
  still owns submission state, verdict acceptance, and points accounting.
- **Resource isolation.** Judge execution remains inside the Podman sandbox
  (`--network=none`, `--read-only`, `--cap-drop=ALL`, `--pids-limit=32`); the
  bridge process itself must not run untrusted code.
- **Logging.** Never log the handshake `key`, source code, or full test data.
  Log submission IDs, worker names, verdict codes, and timings only.

---

## 4. Natural-Sort Security Note

`natural_cmp` is an ordering primitive, not an authorization or deduplication
primitive. It is case-insensitive for the main comparison and case-sensitive
only as a final tie-break. Do not use it to decide whether two filenames are the
same file; normalize and compare canonical paths for that decision. Its numeric
run handling avoids integer parsing and overflow, so labels such as
`TEST99999999999999999999` remain orderable without panic.

---

## 5. Integration Checklist

- [ ] All outbound user-controlled URLs call `validate_safe_http_url_syntax`.
- [ ] DNS results and redirect targets are re-checked with `is_forbidden_ip`.
- [ ] Media base URL configuration uses `validate_http_base_url`, never the
      user-facing validator.
- [ ] Every archive entry passes `sanitize_relative_path` before extraction.
- [ ] I/O filenames pass `sanitize_single_filename`; slugs pass
      `sanitize_identifier_slug`.
- [ ] Bridge handshakes use `constant_time_str_eq`; frame and decompression caps
      are enforced; reads have deadlines.
- [ ] Test-case filenames and archive listings are sorted with `natural_cmp`.
- [ ] Secrets and full source/test payloads are excluded from logs.

---

## Reporting a Vulnerability

The Toi Yêu Yuri Online Judge (`TYYOJ`) team takes the security of our platform
and sandbox execution engine seriously.

If you believe you have found a security vulnerability (such as a sandbox
escape, privilege escalation, SSRF, Zip-Slip, or unauthorized data access):

1. **Do NOT open a public GitHub issue.**
2. Email full vulnerability details, reproduction steps, and proof-of-concept
   steps to:
   - `toiyeuyuriiiii+onlinejudge@gmail.com`
   - `nguyenminhkhoi.nmk.dev@gmail.com`
3. We will acknowledge receipt within 24 hours and coordinate remediation per
   the Incident Response Runbook.

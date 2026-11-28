# `tyyoj-shared` Wire Protocol, Scoring & SSRF Validation

## 1. TCP Judge Bridge Framing (`src/bridge.rs`)

All messages exchanged between `tyyoj-backend` (`0.0.0.0:9999`) and remote `tyyoj-judge` daemons use length-prefixed zlib streams:

```text
+--------------------+---------------------------------------------+
| 4-byte Big-Endian  | zlib-compressed UTF-8 JSON packet           |
| unsigned int (!I)  | (handshake, judge_submission, testcase_ack) |
+--------------------+---------------------------------------------+
```

Handshake packets include `{ "type": "handshake", "name": "...", "key": "...", "problems": [...] }`, authenticated on the backend via constant-time comparison before dispatching jobs.

## 2. Contest Scoring Modes (`src/scoring.rs`)

- **ICPC**: Binary pass/fail with minute penalty + wrong-attempt penalty (`+20 min`).
- **IOI / Legacy IOI**: Best-subtask or sum-of-subtasks scoring with optional last/best tie-breaking.
- **AtCoder / ECOO / TYYOJ**: Best submission score or weighted batch grading.

## 3. Shared SSRF Defense (`src/safety.rs`)

Both `tyyoj-backend` URL validators and `media_base_url` validation invoke `tyyoj_shared::safety` to forbid:
- Non-`http`/`https` URL schemes (`javascript:`, `data:`, `file://`, `ftp://`)
- Embedded credentials (`user:pass@host`)
- Loopback, RFC 1918, link-local / cloud metadata (`169.254.169.254`, `metadata.google.internal`), CGNAT (`100.64.0.0/10`), ULA IPv6 (`fc00::/7`), and obfuscated integer/octal/hex hosts.

# Rust/CM Integration Protocol

**Status:** Experimental proposal  
**Initial format to evaluate:** JSON over stdin/stdout

This document describes a reference contract for the proof of concept. `experiments/cm-find` implements version 1 of it as
section 9 says. It is not a stable interface.

## 1. Rules

- stdout is reserved for protocol messages.
- Diagnostics and logs are sent to stderr.
- Each message is a complete JSON document terminated by a newline.
- Encoding is UTF-8.
- The consumer validates every field.
- Invalid messages produce a structured error.
- The protocol has an explicit version.

## 2. Conceptual request

```json
{
  "protocol_version": 1,
  "request_id": "1",
  "operation": "find_all",
  "payload": {
    "text": "alpha beta alpha",
    "query": "alpha",
    "match_case": true,
    "whole_word": true,
    "regex": false,
    "limit": 100
  }
}
```

## 3. Conceptual success response

```json
{
  "protocol_version": 1,
  "request_id": "1",
  "ok": true,
  "result": {
    "matches": [
      { "start": 0, "end": 5 },
      { "start": 11, "end": 16 }
    ]
  }
}
```

The current engine uses character offsets, not UTF-8 byte offsets. The contract must preserve this definition or explicitly document any conversion.

## 4. Conceptual error response

```json
{
  "protocol_version": 1,
  "request_id": "1",
  "ok": false,
  "error": {
    "code": "invalid_pattern",
    "message": "The regular expression is invalid"
  }
}
```

The codes shown are examples. The final list must be agreed upon before integration.

## 5. Candidate operations for cm-find

- `find_all`: returns match ranges.
- `replacements`: returns ranges and replacement text.
- `replace_in_text`: returns the final text and the number of replacements.

Behaviour must match the tests and the Rust reference implementation.

## 6. Limits and validation

The implementation must define:
- Maximum message size.
- Maximum number of results.
- Behaviour for an empty query.
- Handling of invalid patterns.
- Handling of empty matches.
- Time limits.
- Policy for unknown messages.
- Policy for incompatible versions.

Do not silently accept missing required fields or unexpected types.

## 7. Lifecycle

The proof of concept must define:
- How to start the process.
- How to confirm that it is ready.
- How to send requests.
- How to associate responses with requests.
- How to handle timeouts and unexpected exits.
- How to shut down the process.

## 8. Evolution

Incompatible changes require a new protocol version or a coordinated migration. Contract tests must run on both sides.

## 9. Version 1, as `experiments/cm-find` has it

| Question | Answer |
|---|---|
| Ready | The request `hello`, with an empty payload, is answered with `component` and `version` |
| Requests | One after the other. The answer has the `request_id` of the request, a text |
| Payload | `text`, `query`, `match_case`, `whole_word`, `regex`; also `limit` for `find_all`, and `with` for the others |
| Texts that are kept | `open` with `document` and `text`, and `close` with `document`. Then `document` can stand in place of `text` |
| Results | `matches`; `replacements`, each with `start`, `end` and `text`; `text` and `count` for `replace_in_text` |
| Empty query, empty matches | No match, as in `find.rs` |
| Largest request | 256 MB. Checked after the line was read, so the client has to keep to it |
| Largest answer | The client takes 1 GB |
| Most results | `limit`, a whole number from 0 up. `replacements` has no limit |
| Time | The client chooses. After that it stops the process, and a new one has to be started |
| Unknown fields | Ignored |
| Input that is not UTF-8 | The process writes to stderr and ends with 1 |
| End | The process ends with 0 when its input is closed |

Codes of errors: `invalid_message` (not JSON, or not an object), `invalid_request` (a field is missing or of another type),
`unsupported_version`, `unknown_operation`, `unknown_document`, `invalid_pattern`, `too_large`. After an error the process goes on. An
`invalid_message` has `null` as its `request_id`.

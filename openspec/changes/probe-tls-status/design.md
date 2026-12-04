# Design

Append `AM_PROBE_TLS = 6` after the six existing probe statuses. Keep `AM_PROBE_PENDING = 5` and all prior values unchanged. The status lives in the existing fixed-width `am_probe_candidate_t.status` field, so the structure layout and `amc_probe_streams` signature do not change.

Map `IoError::Tls(_)` to the new status in `Observation::io_failure`; leave `IoError::Network` mapped to `AM_PROBE_UNREACHABLE`. Other I/O errors keep their current mappings. TLS classification remains owned by the existing HTTPS/rustls and RTSPS/FFmpeg classifiers. A TLS status means the transport handshake or peer certificate was positively rejected; it does not expose certificate text, hostname, or credentials.

The public enum addition changes the frozen header fingerprint but is a compatible enum append. Retain C ABI 1.9 (`65545`) and rotate the freeze chain from r18 to r19, preserving the previous current freeze byte-for-byte in history.

C and Rust ABI headers/types and Python constants are generated from the ABI design documents. Extend the existing C# type generator to expose a generated `am_probe_status_e`; do not add a new C function wrapper. Probe result ownership, cache TTL, request budget, cancellation, and precedence for timeout/auth/resource/close are unchanged.

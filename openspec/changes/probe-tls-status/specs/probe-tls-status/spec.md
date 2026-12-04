## ADDED Requirements

### Requirement: Stream probes distinguish positively classified TLS failures

The camera SDK SHALL append `AM_PROBE_TLS = 6` to `am_probe_status_e` and return it for probe failures positively classified as certificate or TLS handshake rejection.

#### Scenario: HTTPS certificate rejected

- **WHEN** an HTTPS probe reaches a loopback peer and the TLS verifier rejects its certificate
- **THEN** the candidate status is `AM_PROBE_TLS`, no application request is sent, and the result remains releasable by the existing result-release function

#### Scenario: RTSPS TLS failure

- **WHEN** the FFmpeg TLS classifier positively identifies an RTSPS certificate or handshake rejection
- **THEN** the candidate status is `AM_PROBE_TLS`

#### Scenario: Other probe outcomes retain their status

- **WHEN** a probe times out, receives an authentication rejection, encounters an ordinary network failure, is unsupported, or is cancelled
- **THEN** it retains `AM_PROBE_TIMEOUT`, `AM_PROBE_AUTH_FAILED`, `AM_PROBE_UNREACHABLE`, `AM_PROBE_UNSUPPORTED`, or `AM_PROBE_PENDING` respectively

#### Scenario: Existing ABI consumers

- **WHEN** an existing consumer reads probe results
- **THEN** the six existing numeric values, candidate layout, result ownership, and C function signatures remain unchanged; the ABI remains 1.9

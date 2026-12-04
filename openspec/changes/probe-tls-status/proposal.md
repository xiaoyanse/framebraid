# Add a TLS result to stream probes

`amc_probe_streams` currently reports explicitly classified certificate and TLS handshake failures as unreachable. Add an append-only `AM_PROBE_TLS` status so callers can distinguish a transport-security rejection from an ordinary network failure.

The change preserves all existing status numbers, the candidate structure layout, function signatures, and ABI 1.9. It applies only when the shared I/O layer has positively classified an error as TLS; timeout, authentication, network, unsupported, resource, and close outcomes retain their existing mapping.

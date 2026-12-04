"""Unit checks for TLS acceptance option parsing and failure aggregation."""
import runpy
import unittest
from contextlib import redirect_stderr
from io import StringIO
from pathlib import Path

entry = runpy.run_path(str(Path(__file__).with_name("test-camera-tls-fault.py")))
a = entry["a"]


class CameraTlsFaultTests(unittest.TestCase):
    def setUp(self):
        self.cli = ["--sdk", "fixture.dll", "--runtime-dir", "runtime", "--expected-sdk-sha", "0" * 40]
        self.sdk = {"closeMs": 90, "frames": 0, "status": {"queryCode": 0, "fault": a.AM_FAULT_TLS,
                    "state": a.AM_SRC_RECONNECT_WAIT}, "error": {"queryCode": 0, "code": 506,
                    "fault": a.AM_FAULT_TLS, "message": entry["UNTRUSTED"]}}
        self.fixture = {"accepted": 1, "requests": 0, "plaintextOnTls": 0}

    def test_cli_accepts_json_and_requires_container_for_trusted(self):
        args = entry["arguments"](self.cli + ["--json", "--entry", "rtsp"])
        self.assertEqual((args.json, args.entry), (True, "rtsp"))
        with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
            entry["arguments"](self.cli + ["--case", "trusted"])

    def test_negative_controls_require_application_rejection_and_fault_class(self):
        verdict = entry["verdict"]
        self.assertEqual(verdict("rtsp", "untrusted", self.sdk, self.fixture, False), [])
        self.assertIn("negative fixture received application requests",
                      verdict("rtsp", "untrusted", self.sdk, dict(self.fixture, requests=1), False))
        self.assertIn("wrong source fault class",
                      verdict("rtsp", "untrusted", self.sdk, self.fixture, False, negative_control=True))

    def test_platform_specific_mismatch_diagnostic(self):
        verdict = entry["verdict"]
        self.assertEqual(verdict("rtsp", "mismatch", self.sdk, self.fixture, False), [])
        self.assertIn("wrong certificate diagnostic",
                      verdict("rtsp", "mismatch", self.sdk, self.fixture, True))
        self.sdk["error"]["message"] = entry["HOSTNAME"]
        self.assertEqual(verdict("rtsp", "mismatch", self.sdk, self.fixture, True), [])


if __name__ == "__main__":
    unittest.main()

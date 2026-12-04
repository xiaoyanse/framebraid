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

    def test_native_probe_requires_platform_evidence_and_fixture_contact(self):
        verdict = entry["native_verdict"]
        tls = dict(self.fixture, tlsAccepted=1, tlsRejected=0)
        for platform, (code, diagnostic) in entry["NATIVE_CERTIFICATE_REJECTION"].items():
            with self.subTest(platform=platform):
                raw = f"[tls @ <context>] {diagnostic}"
                self.assertEqual(verdict(platform, 0, code, raw, tls), [])
                self.assertEqual(len(verdict(platform, 0, -138, "TCP refused",
                                             dict(tls, accepted=0, tlsAccepted=0))), 3)
                self.assertIn("native probe sent an application request or plaintext to the expired fixture",
                              verdict(platform, 0, code, raw, dict(tls, plaintextOnTls=1)))
                self.assertIn("missing backend certificate rejection log",
                              verdict(platform, 0, code, "[tcp @ <context>] " + diagnostic, tls))

    def test_native_refused_control_requires_expired_rtsp(self):
        args = entry["arguments"](self.cli + ["--case", "expired", "--entry", "rtsp", "--native-refused-control"])
        self.assertTrue(args.native_refused_control)
        with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
            entry["arguments"](self.cli + ["--entry", "mjpeg", "--case", "expired", "--native-refused-control"])


if __name__ == "__main__":
    unittest.main()

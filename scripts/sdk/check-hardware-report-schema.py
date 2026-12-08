"""Hardware report JSON against the frozen schema (draft 2020-12 subset, stdlib only).

Covers the keywords this schema actually uses (type/const/enum/required/
properties/items/maxItems/minimum/maximum/oneOf) and pins the ABI 2.1 optional
device_probe.npu member to the serialized form of NpuDeviceReport.
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCHEMA_PATH = ROOT / "sdk/abi/inference-hardware-report-v1.schema.json"

TYPE_CHECKS = {
    "object": lambda v: isinstance(v, dict),
    "array": lambda v: isinstance(v, list),
    "string": lambda v: isinstance(v, str),
    "null": lambda v: v is None,
    "boolean": lambda v: isinstance(v, bool),
    "integer": lambda v: isinstance(v, int) and not isinstance(v, bool),
}


class Invalid(Exception):
    pass


def validate(value, schema, path="$"):
    if "const" in schema and value != schema["const"]:
        raise Invalid(f"{path}: const mismatch")
    if "enum" in schema and value not in schema["enum"]:
        raise Invalid(f"{path}: {value!r} not in enum")
    types = schema.get("type")
    if types:
        kinds = [types] if isinstance(types, str) else types
        if not any(TYPE_CHECKS[k](value) for k in kinds):
            raise Invalid(f"{path}: {type(value).__name__} not in {kinds}")
    if isinstance(value, dict):
        for key in schema.get("required", []):
            if key not in value:
                raise Invalid(f"{path}: missing required {key!r}")
        for key, sub in schema.get("properties", {}).items():
            if key in value:
                validate(value[key], sub, f"{path}.{key}")
    if isinstance(value, list):
        if "maxItems" in schema and len(value) > schema["maxItems"]:
            raise Invalid(f"{path}: exceeds maxItems {schema['maxItems']}")
        for index, item in enumerate(value or []):
            if "items" in schema:
                validate(item, schema["items"], f"{path}[{index}]")
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        for bound, ok in (("minimum", value >= schema.get("minimum", value)),
                          ("maximum", value <= schema.get("maximum", value))):
            if not ok:
                raise Invalid(f"{path}: violates {bound}")
    if "oneOf" in schema:
        matches = 0
        for sub in schema["oneOf"]:
            try:
                validate(value, sub, path)
                matches += 1
            except Invalid:
                pass
        if matches != 1:
            raise Invalid(f"{path}: matched {matches} oneOf branches, expected 1")


def probe_report(npu):
    probe = {
        "schema": "framebraid.inference-devices/1",
        "cpu_logical_parallelism": 8,
        "cuda_driver_present": False,
        "cuda_initialized": False,
        "cuda_driver_version": None,
        "cuda_visible_count": None,
        "cuda_devices": [{"ordinal": 0, "name": "dGPU", "uuid": None}],
        "limit_reached": False,
        "stopped": None,
        "elapsed_ms": 3,
        "soft_budget_exceeded": False,
    }
    if npu is not None:
        probe["npu"] = npu
    return {
        "schema": "framebraid.inference-hardware/1",
        "state": "probe_complete",
        "completed_at_ms": 42,
        "device_probe": probe,
        "observations": {"accelerator_domain": None, "loaded_mask": 1, "executed_mask": 0},
        "runtime_initialized": False,
    }


NPU_OK = {"vendor": "rockchip", "runtime_version": None,
          "driver_version": "0.9.8", "core_count": None}


def npu_declaration(schema):
    probe_schema = schema["properties"]["device_probe"]["oneOf"][1]
    return probe_schema["properties"].get("npu")


def main():
    schema = json.loads(SCHEMA_PATH.read_text(encoding="utf-8"))
    failures = []

    def expect_ok(name, value):
        try:
            validate(value, schema)
        except Invalid as error:
            failures.append(f"{name}: {error}")

    def expect_invalid(name, value):
        try:
            validate(value, schema)
        except Invalid:
            return
        failures.append(f"{name}: accepted a report the contract must reject")

    declared = npu_declaration(schema)
    if declared is None:
        failures.append("schema: device_probe does not declare the optional npu member")
    else:
        want = {"vendor": "string", "runtime_version": ["string", "null"],
                "driver_version": ["string", "null"], "core_count": ["integer", "null"]}
        if declared.get("type") != "object":
            failures.append("schema: npu must be typed object")
        if sorted(declared.get("required", [])) != sorted(want):
            failures.append(f"schema: npu required keys {declared.get('required')} != {sorted(want)}")
        for key, kinds in want.items():
            got = declared.get("properties", {}).get(key, {}).get("type")
            if got != kinds:
                failures.append(f"schema: npu.{key} type {got} != {kinds}")

    expect_ok("report-with-npu", probe_report(NPU_OK))
    expect_ok("report-without-npu", probe_report(None))
    expect_ok("not-probed", {
        "schema": "framebraid.inference-hardware/1", "state": "not_probed",
        "completed_at_ms": None, "device_probe": None,
        "observations": None, "runtime_initialized": None,
    })
    missing = dict(NPU_OK)
    del missing["driver_version"]
    expect_invalid("npu-missing-key", probe_report(missing))
    expect_invalid("npu-wrong-type", probe_report(dict(NPU_OK, core_count="4")))
    expect_invalid("npu-wrong-shape", probe_report("rockchip"))
    expect_invalid("bad-state", dict(probe_report(None), state="bogus"))
    zero = probe_report(None)
    zero["device_probe"]["cpu_logical_parallelism"] = 0
    expect_invalid("zero-parallelism", zero)

    if failures:
        for line in failures:
            print(f"FAIL {line}")
        print(f"hardware-report-schema: {len(failures)} failure(s)")
        return 1
    print('{"checked_cases":8,"schema":"sdk/abi/inference-hardware-report-v1.schema.json","result":"pass"}')
    return 0


if __name__ == "__main__":
    sys.exit(main())

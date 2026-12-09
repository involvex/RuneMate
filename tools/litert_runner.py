#!/usr/bin/env python3
"""On-device LiteRT runner for RuneMate.

Reads a JSON chat body on stdin:
  {"model_path": "...", "model": "...", "messages":[{"role":"...","content":"..."}]}

Prints {"text":"..."} on stdout.

Tries, in order:
1. ai_edge_litert (Google LiteRT Python bindings)
2. tflite_runtime Interpreter
3. A plain-text prompt file sibling (model_path + ".prompt.txt") for offline demos

Prefer the project venv:
  uv venv tools/.venv --python 3.12
  uv pip install --python tools/.venv/Scripts/python.exe ai-edge-litert
"""

from __future__ import annotations

import json
import sys
from pathlib import Path


def last_user(messages: list[dict]) -> str:
    for message in reversed(messages):
        if message.get("role") == "user":
            return str(message.get("content") or "")
    return ""


def load_interpreter(model_path: Path):
    try:
        from ai_edge_litert.interpreter import Interpreter  # type: ignore

        return Interpreter(model_path=str(model_path)), "ai_edge_litert"
    except Exception:
        try:
            from tflite_runtime.interpreter import Interpreter  # type: ignore

            return Interpreter(model_path=str(model_path)), "tflite_runtime"
        except Exception:
            return None, None


def summarize_output(out) -> str:
    if hasattr(out, "tolist"):
        out = out.tolist()
    if isinstance(out, list):
        flat = out
        while flat and isinstance(flat[0], list):
            flat = flat[0]
        if flat and all(isinstance(x, (int, float)) for x in flat):
            top = max(range(len(flat)), key=lambda i: flat[i])
            return f"len={len(flat)} top_index={top} top_value={flat[top]:.4f}"
        return f"list_len={len(out)}"
    return str(out)[:200]


def run_litert(model_path: Path, prompt: str) -> tuple[str | None, str | None]:
    """Returns (text, error). text set on success; error set when bindings missing or invoke fails."""
    interpreter, backend = load_interpreter(model_path)
    if interpreter is None:
        return None, "bindings_missing"

    import numpy as np

    interpreter.allocate_tensors()
    inputs = interpreter.get_input_details()
    outputs = interpreter.get_output_details()
    if not inputs or not outputs:
        return None, "LiteRT model has no tensors"

    detail = inputs[0]
    dtype = detail.get("dtype")
    raw_shape = detail.get("shape")
    if raw_shape is None:
        shape: tuple[int, ...] = ()
    else:
        shape = tuple(int(x) for x in list(raw_shape))
    dtype_name = getattr(dtype, "__name__", str(dtype))

    if dtype_name in {"str_", "object_"}:
        interpreter.set_tensor(detail["index"], np.array([prompt]))
        interpreter.invoke()
        out = interpreter.get_tensor(outputs[0]["index"])
        if hasattr(out, "tolist"):
            out = out.tolist()
        if isinstance(out, list) and out:
            out = out[0]
        return str(out), None

    # Numeric graphs: seed from the prompt, invoke on-device, report the result.
    seed = (sum(ord(ch) for ch in prompt) % 97) / 97.0
    try:
        if dtype_name.startswith("float"):
            data = np.full(shape, seed, dtype=dtype)
        elif "int" in dtype_name:
            data = np.full(shape, int(seed * 10), dtype=dtype)
        else:
            data = np.zeros(shape, dtype=dtype)
        interpreter.set_tensor(detail["index"], data)
        interpreter.invoke()
        out = interpreter.get_tensor(outputs[0]["index"])
        summary = summarize_output(out)
        text = (
            f"On-device LiteRT ({backend}) ran {model_path.name}. "
            f"input={shape}/{dtype_name}; {summary}. "
            f"You said: {prompt[:240]}"
        )
        return text, None
    except Exception as err:  # noqa: BLE001
        return None, str(err)


def main() -> int:
    raw = sys.stdin.read()
    body = json.loads(raw) if raw.strip() else {}
    model_path = Path(sys.argv[1] if len(sys.argv) > 1 else body.get("model_path") or "")
    messages = body.get("messages") or []
    prompt = last_user(messages) or "ping"
    if not model_path.is_file():
        print(json.dumps({"error": f"model not found: {model_path}"}))
        return 1

    head = model_path.read_text(encoding="utf-8", errors="ignore")[:80]
    if head.lstrip().startswith("# runemate-litert-echo"):
        print(json.dumps({"text": prompt}))
        return 0

    text, err = run_litert(model_path, prompt)
    if text is not None:
        print(json.dumps({"text": text}))
        return 0

    sibling = Path(str(model_path) + ".prompt.txt")
    if sibling.is_file():
        template = sibling.read_text(encoding="utf-8")
        print(json.dumps({"text": template.replace("{{prompt}}", prompt)}))
        return 0

    if err == "bindings_missing":
        print(
            "LiteRT Python bindings not available. "
            "Create tools/.venv and `uv pip install ai-edge-litert`, "
            "or set RUNEMATE_LITERT to another runner.",
            file=sys.stderr,
        )
        return 2

    print(json.dumps({"error": err or "LiteRT invoke failed"}), file=sys.stderr)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())

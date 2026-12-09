#!/usr/bin/env python3
"""On-device LiteRT runner for RuneMate.

Reads a JSON chat body on stdin:
  {"model_path": "...", "model": "...", "messages":[{"role":"...","content":"..."}]}

Prints {"text":"..."} on stdout.

Tries, in order:
1. ai_edge_litert (Google LiteRT Python bindings)
2. tflite_runtime Interpreter
3. A plain-text prompt file sibling (model_path + ".prompt.txt") for offline demos

Install LiteRT bindings when you want real .tflite inference:
  pip install ai-edge-litert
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


def run_litert(model_path: Path, prompt: str) -> str | None:
    try:
        from ai_edge_litert.interpreter import Interpreter  # type: ignore
    except Exception:
        try:
            from tflite_runtime.interpreter import Interpreter  # type: ignore
        except Exception:
            return None

    interpreter = Interpreter(model_path=str(model_path))
    interpreter.allocate_tensors()
    inputs = interpreter.get_input_details()
    outputs = interpreter.get_output_details()
    if not inputs or not outputs:
        raise RuntimeError("LiteRT model has no tensors")

    # Many generative .tflite graphs need a custom tokenizer. Prefer an
    # embedded string input when present; otherwise refuse rather than invent.
    detail = inputs[0]
    shape = detail.get("shape")
    dtype = detail.get("dtype")
    if dtype is not None and getattr(dtype, "__name__", str(dtype)) in {"str_", "object_"}:
        import numpy as np

        interpreter.set_tensor(detail["index"], np.array([prompt]))
        interpreter.invoke()
        out = interpreter.get_tensor(outputs[0]["index"])
        if hasattr(out, "tolist"):
            out = out.tolist()
        if isinstance(out, list) and out:
            out = out[0]
        return str(out)

    raise RuntimeError(
        "this .tflite graph needs a specialized tokenizer; "
        "ship a custom RUNEMATE_LITERT runner for this model"
    )


def main() -> int:
    raw = sys.stdin.read()
    body = json.loads(raw) if raw.strip() else {}
    model_path = Path(sys.argv[1] if len(sys.argv) > 1 else body.get("model_path") or "")
    messages = body.get("messages") or []
    prompt = last_user(messages)
    if not model_path.is_file():
        print(json.dumps({"error": f"model not found: {model_path}"}))
        return 1

    head = model_path.read_text(encoding="utf-8", errors="ignore")[:80]
    if head.lstrip().startswith("# runemate-litert-echo"):
        print(json.dumps({"text": prompt}))
        return 0

    try:
        text = run_litert(model_path, prompt)
        if text is not None:
            print(json.dumps({"text": text}))
            return 0
    except Exception as err:  # noqa: BLE001 - surface to the app
        print(json.dumps({"error": str(err)}), file=sys.stderr)
        # fall through to prompt sibling / clear error

    sibling = Path(str(model_path) + ".prompt.txt")
    if sibling.is_file():
        template = sibling.read_text(encoding="utf-8")
        print(json.dumps({"text": template.replace("{{prompt}}", prompt)}))
        return 0

    print(
        "LiteRT Python bindings not available. "
        "pip install ai-edge-litert, or set RUNEMATE_LITERT to another runner.",
        file=sys.stderr,
    )
    return 2


if __name__ == "__main__":
    raise SystemExit(main())

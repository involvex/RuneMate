#!/usr/bin/env python3
"""On-device LiteRT runner for RuneMate.

Reads a JSON chat body on stdin:
  {"model_path": "...", "model": "...", "messages":[{"role":"...","content":"..."}]}

Prints {"text":"..."} on stdout.

Tries, in order:
1. ai_edge_litert (Google LiteRT Python bindings)
2. tflite_runtime Interpreter
3. A plain-text prompt file sibling (model_path + ".prompt.txt") for offline demos

Graph modes once an interpreter loads:
- string / object inputs → pass the prompt as text
- sibling vocab / tokenizer.json + integer token inputs → generative encode/invoke/decode
- other numeric graphs → seed from the prompt and summarize the output

Prefer the project venv:
  uv venv tools/.venv --python 3.12
  uv pip install --python tools/.venv/Scripts/python.exe ai-edge-litert
"""

from __future__ import annotations

import json
import re
import sys
from dataclasses import dataclass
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


def dtype_name(dtype) -> str:
    return getattr(dtype, "__name__", str(dtype))


def tensor_shape(detail: dict) -> tuple[int, ...]:
    raw_shape = detail.get("shape")
    if raw_shape is None:
        return ()
    return tuple(int(x) for x in list(raw_shape))


def is_integer_dtype(name: str) -> bool:
    return "int" in name.lower()


def is_float_dtype(name: str) -> bool:
    return name.lower().startswith("float")


def is_string_dtype(name: str) -> bool:
    return name in {"str_", "object_", "string", "bytes_"}


@dataclass
class VocabTokenizer:
    """Whitespace / punctuation vocab for generative .tflite graphs."""

    id_to_token: list[str]
    token_to_id: dict[str, int]
    unk_id: int
    pad_id: int
    bos_id: int | None = None
    eos_id: int | None = None

    def encode(self, text: str) -> list[int]:
        pieces = [
            p for p in re.findall(r"\w+|[^\w\s]", text.lower(), flags=re.UNICODE) if p.strip()
        ]
        ids: list[int] = []
        if self.bos_id is not None:
            ids.append(self.bos_id)
        for piece in pieces:
            ids.append(self.token_to_id.get(piece, self.unk_id))
        if self.eos_id is not None:
            ids.append(self.eos_id)
        return ids

    def decode(self, ids: list[int]) -> str:
        parts: list[str] = []
        for token_id in ids:
            if token_id < 0 or token_id >= len(self.id_to_token):
                continue
            token = self.id_to_token[token_id]
            if token in {"<pad>", "<bos>", "<eos>", "<unk>", "[PAD]", "[CLS]", "[SEP]"}:
                continue
            if token.startswith("##") and parts:
                parts[-1] = parts[-1] + token[2:]
            elif re.fullmatch(r"[^\w\s]", token):
                parts.append(token)
            else:
                if parts and not re.fullmatch(r"[^\w\s]", parts[-1]):
                    parts.append(" ")
                parts.append(token)
        return "".join(parts).strip()


def _vocab_from_lines(lines: list[str]) -> VocabTokenizer:
    id_to_token: list[str] = []
    token_to_id: dict[str, int] = {}
    for line in lines:
        token = line.strip()
        if not token or token.startswith("#"):
            continue
        if token not in token_to_id:
            token_to_id[token] = len(id_to_token)
            id_to_token.append(token)
    if not id_to_token:
        raise ValueError("empty vocab")
    unk_id = token_to_id.get("<unk>", token_to_id.get("[UNK]", 0))
    pad_id = token_to_id.get("<pad>", token_to_id.get("[PAD]", 0))
    bos_id = token_to_id.get("<bos>", token_to_id.get("[CLS]"))
    eos_id = token_to_id.get("<eos>", token_to_id.get("[SEP]"))
    return VocabTokenizer(
        id_to_token=id_to_token,
        token_to_id=token_to_id,
        unk_id=unk_id,
        pad_id=pad_id,
        bos_id=bos_id,
        eos_id=eos_id,
    )


def _vocab_from_mapping(vocab: dict, unk: str | None = None, pad: str | None = None) -> VocabTokenizer:
    # Accept either {token: id} or {id: token}.
    items = list(vocab.items())
    if items and all(isinstance(v, int) for _, v in items):
        pairs = [(int(v), str(k)) for k, v in items]
    else:
        pairs = [(int(k), str(v)) for k, v in items]
    pairs.sort(key=lambda item: item[0])
    max_id = pairs[-1][0] if pairs else -1
    id_to_token = ["<unk>"] * (max_id + 1)
    token_to_id: dict[str, int] = {}
    for idx, token in pairs:
        if 0 <= idx <= max_id:
            id_to_token[idx] = token
            token_to_id[token] = idx
    if not token_to_id:
        raise ValueError("empty tokenizer vocab")
    unk_token = unk or "<unk>"
    pad_token = pad or "<pad>"
    unk_id = token_to_id.get(unk_token, 0)
    pad_id = token_to_id.get(pad_token, 0)
    return VocabTokenizer(
        id_to_token=id_to_token,
        token_to_id=token_to_id,
        unk_id=unk_id,
        pad_id=pad_id,
        bos_id=token_to_id.get("<bos>", token_to_id.get("[CLS]")),
        eos_id=token_to_id.get("<eos>", token_to_id.get("[SEP]")),
    )


def load_tokenizer(model_path: Path) -> VocabTokenizer | None:
    """Load a sibling vocab / tokenizer.json next to the .tflite model."""
    candidates = [
        Path(str(model_path) + ".vocab.txt"),
        Path(str(model_path) + ".tokenizer.json"),
        model_path.with_name("vocab.txt"),
        model_path.with_name("tokenizer.json"),
    ]
    for path in candidates:
        if not path.is_file():
            continue
        try:
            if path.suffix == ".txt" or path.name.endswith(".vocab.txt"):
                lines = path.read_text(encoding="utf-8").splitlines()
                return _vocab_from_lines(lines)
            data = json.loads(path.read_text(encoding="utf-8"))
            if isinstance(data, dict) and isinstance(data.get("vocab"), dict):
                return _vocab_from_mapping(
                    data["vocab"],
                    unk=data.get("unk"),
                    pad=data.get("pad"),
                )
            # Hugging Face tokenizer.json subset: model.vocab
            model = data.get("model") if isinstance(data, dict) else None
            if isinstance(model, dict) and isinstance(model.get("vocab"), dict):
                return _vocab_from_mapping(model["vocab"])
        except Exception:  # noqa: BLE001
            continue
    return None


def sequence_length(shape: tuple[int, ...]) -> int:
    if not shape:
        return 0
    # Prefer the last positive dim as seq length ([batch, seq] or [seq]).
    for dim in reversed(shape):
        if dim > 0:
            return dim
    return 0


def pad_token_ids(ids: list[int], length: int, pad_id: int) -> list[int]:
    if length <= 0:
        return list(ids)
    clipped = list(ids[:length])
    if len(clipped) < length:
        clipped.extend([pad_id] * (length - len(clipped)))
    return clipped


def looks_like_token_input(detail: dict) -> bool:
    name = dtype_name(detail.get("dtype"))
    if not is_integer_dtype(name):
        return False
    shape = tensor_shape(detail)
    return len(shape) in {1, 2} and sequence_length(shape) > 0


def flatten_ints(value) -> list[int]:
    if hasattr(value, "tolist"):
        value = value.tolist()
    if isinstance(value, (int, float)):
        return [int(value)]
    out: list[int] = []
    if isinstance(value, list):
        for item in value:
            out.extend(flatten_ints(item))
    return out


def argmax_token_ids(value, vocab_size: int) -> list[int]:
    """Turn logits `[..., vocab]` or flat scores into token ids."""
    if hasattr(value, "tolist"):
        value = value.tolist()

    def from_scores(scores: list) -> int | None:
        if scores and all(isinstance(x, (int, float)) for x in scores):
            if vocab_size > 0 and len(scores) == vocab_size:
                return max(range(len(scores)), key=lambda i: scores[i])
            if len(scores) > 1:
                return max(range(len(scores)), key=lambda i: scores[i])
        return None

    if isinstance(value, list) and value and isinstance(value[0], list):
        # Prefer last-axis argmax for [batch, seq, vocab] or [seq, vocab].
        ids: list[int] = []
        rows = value
        while rows and isinstance(rows[0], list) and rows and isinstance(rows[0][0], list):
            rows = rows[0]
        for row in rows:
            if isinstance(row, list) and row and isinstance(row[0], list):
                for inner in row:
                    picked = from_scores(inner)
                    if picked is not None:
                        ids.append(picked)
            else:
                picked = from_scores(row)
                if picked is not None:
                    ids.append(picked)
        return ids

    picked = from_scores(value if isinstance(value, list) else [])
    return [picked] if picked is not None else []


def decode_model_output(out, tokenizer: VocabTokenizer) -> str:
    name_hint = ""
    if hasattr(out, "dtype"):
        name_hint = dtype_name(out.dtype)
    ids = flatten_ints(out)
    treat_as_ids = is_integer_dtype(name_hint) or (
        ids
        and all(isinstance(x, int) for x in ids)
        and all(0 <= i < len(tokenizer.id_to_token) for i in ids)
        and not is_float_dtype(name_hint)
    )
    if treat_as_ids and ids:
        trimmed = list(ids)
        while trimmed and trimmed[0] == tokenizer.pad_id:
            trimmed = trimmed[1:]
        while trimmed and trimmed[-1] == tokenizer.pad_id:
            trimmed = trimmed[:-1]
        text = tokenizer.decode(trimmed)
        if text:
            return text
    sampled = argmax_token_ids(out, len(tokenizer.id_to_token))
    if sampled:
        text = tokenizer.decode(sampled)
        if text:
            return text
    return summarize_output(out)


def run_generative(
    interpreter,
    backend: str,
    model_path: Path,
    prompt: str,
    tokenizer: VocabTokenizer,
) -> tuple[str | None, str | None]:
    import numpy as np

    interpreter.allocate_tensors()
    inputs = interpreter.get_input_details()
    outputs = interpreter.get_output_details()
    if not inputs or not outputs:
        return None, "LiteRT model has no tensors"

    token_inputs = [detail for detail in inputs if looks_like_token_input(detail)]
    if not token_inputs:
        return None, "no_token_inputs"

    primary = token_inputs[0]
    seq_len = sequence_length(tensor_shape(primary))
    ids = pad_token_ids(tokenizer.encode(prompt), seq_len, tokenizer.pad_id)
    shape = tensor_shape(primary)
    dtype = primary.get("dtype")

    if len(shape) == 1:
        data = np.array(ids, dtype=dtype)
    else:
        data = np.array([ids], dtype=dtype)
        # Match declared rank/batch when shape is [batch, seq].
        if shape and shape[0] > 1:
            data = np.repeat(data, shape[0], axis=0)

    interpreter.set_tensor(primary["index"], data)

    # Optional attention / mask sibling with the same sequence axis.
    for detail in inputs:
        if detail["index"] == primary["index"]:
            continue
        mask_shape = tensor_shape(detail)
        if sequence_length(mask_shape) != seq_len:
            continue
        name = dtype_name(detail.get("dtype"))
        valid = [0 if token_id == tokenizer.pad_id else 1 for token_id in ids]
        if is_integer_dtype(name):
            mask = np.array(valid, dtype=detail.get("dtype"))
        elif is_float_dtype(name):
            mask = np.array(valid, dtype=detail.get("dtype"))
        else:
            continue
        if len(mask_shape) == 2:
            mask = mask.reshape(1, seq_len)
            if mask_shape[0] > 1:
                mask = np.repeat(mask, mask_shape[0], axis=0)
        interpreter.set_tensor(detail["index"], mask)

    interpreter.invoke()
    out = interpreter.get_tensor(outputs[0]["index"])
    decoded = decode_model_output(out, tokenizer)
    text = (
        f"On-device LiteRT ({backend}) generative tokens via {model_path.name}. "
        f"prompt_tokens={len(tokenizer.encode(prompt))}; {decoded}"
    )
    return text, None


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
    shape = tensor_shape(detail)
    name = dtype_name(dtype)

    if is_string_dtype(name):
        interpreter.set_tensor(detail["index"], np.array([prompt]))
        interpreter.invoke()
        out = interpreter.get_tensor(outputs[0]["index"])
        if hasattr(out, "tolist"):
            out = out.tolist()
        if isinstance(out, list) and out:
            out = out[0]
        return str(out), None

    tokenizer = load_tokenizer(model_path)
    if tokenizer is not None and any(looks_like_token_input(item) for item in inputs):
        text, err = run_generative(interpreter, backend or "litert", model_path, prompt, tokenizer)
        if text is not None:
            return text, None
        if err not in {None, "no_token_inputs"}:
            return None, err

    # Numeric graphs: seed from the prompt, invoke on-device, report the result.
    seed = (sum(ord(ch) for ch in prompt) % 97) / 97.0
    try:
        if is_float_dtype(name):
            data = np.full(shape, seed, dtype=dtype)
        elif is_integer_dtype(name):
            data = np.full(shape, int(seed * 10), dtype=dtype)
        else:
            data = np.zeros(shape, dtype=dtype)
        interpreter.set_tensor(detail["index"], data)
        interpreter.invoke()
        out = interpreter.get_tensor(outputs[0]["index"])
        summary = summarize_output(out)
        text = (
            f"On-device LiteRT ({backend}) ran {model_path.name}. "
            f"input={shape}/{name}; {summary}. "
            f"You said: {prompt[:240]}"
        )
        return text, None
    except Exception as err:  # noqa: BLE001
        return None, str(err)


def run_token_fixture(model_path: Path, prompt: str) -> tuple[str | None, str | None]:
    tokenizer = load_tokenizer(model_path)
    if tokenizer is None:
        return None, "token fixture missing vocab / tokenizer.json sibling"
    ids = tokenizer.encode(prompt)
    decoded = tokenizer.decode(ids)
    text = (
        f"On-device LiteRT tokens ({model_path.name}): "
        f"ids={ids}; decoded={decoded}"
    )
    return text, None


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
    if head.lstrip().startswith("# runemate-litert-tokens"):
        text, err = run_token_fixture(model_path, prompt)
        if text is not None:
            print(json.dumps({"text": text}))
            return 0
        print(json.dumps({"error": err or "token fixture failed"}), file=sys.stderr)
        return 1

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

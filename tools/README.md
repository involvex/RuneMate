# RuneMate desktop bridges

## LiteRT (`litert_runner.py`)

```sh
uv venv tools/.venv --python 3.12
uv pip install --python tools/.venv/Scripts/python.exe ai-edge-litert
```

The app prefers `tools/.venv` when calling the runner. Point Settings → LiteRT model path at a `.tflite` file.

Fixtures:

- `tools/fixtures/mnist.tflite` — numeric smoke model (classifier-style invoke)
- `tools/fixtures/tiny_gen.tflite` — generative tokenizer fixture (`# runemate-litert-tokens`) with sibling `tiny_gen.tflite.vocab.txt`

For real generative graphs, place a vocab next to the model:

- `{model}.vocab.txt` (one token per line), or
- `{model}.tokenizer.json` (`{"vocab": {"token": id, ...}}`, or a Hugging Face `model.vocab` subset)

When the `.tflite` exposes integer token inputs, the runner encodes the prompt, invokes on-device, and decodes token ids / argmax logits back to text.

## WhatsApp Web (`whatsapp_bridge.mjs`)

```sh
npm install --prefix tools
node tools/whatsapp_bridge.mjs doctor
node tools/whatsapp_bridge.mjs link   # scan QR in WhatsApp → Linked devices
```

Unofficial personal WhatsApp Web (own number, not Business). Can risk an account ban.

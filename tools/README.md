# RuneMate desktop bridges

## LiteRT (`litert_runner.py`)

```sh
uv venv tools/.venv --python 3.12
uv pip install --python tools/.venv/Scripts/python.exe ai-edge-litert
```

The app prefers `tools/.venv` when calling the runner. Point Settings → LiteRT model path at a `.tflite` file (see `tools/fixtures/mnist.tflite` for a smoke model).

## WhatsApp Web (`whatsapp_bridge.mjs`)

```sh
npm install --prefix tools
node tools/whatsapp_bridge.mjs doctor
node tools/whatsapp_bridge.mjs link   # scan QR in WhatsApp → Linked devices
```

Unofficial personal WhatsApp Web (own number, not Business). Can risk an account ban.

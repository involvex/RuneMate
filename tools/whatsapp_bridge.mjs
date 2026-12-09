#!/usr/bin/env node
/**
 * Personal WhatsApp Web bridge for RuneMate (own number, not Business).
 *
 * Usage:
 *   node tools/whatsapp_bridge.mjs link
 *   node tools/whatsapp_bridge.mjs flush
 *
 * Uses @whiskeysockets/baileys when installed:
 *   npm install @whiskeysockets/baileys
 *
 * Session: $RUNEMATE_HOME/whatsapp.session.json + auth dir
 * Inbox:   $RUNEMATE_HOME/whatsapp_inbox.jsonl
 * Outbox:  $RUNEMATE_HOME/whatsapp_outbox.jsonl
 *
 * Unofficial. Can violate WhatsApp terms and risk a ban.
 */

import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const home =
  process.env.RUNEMATE_HOME ||
  path.join(process.env.USERPROFILE || process.env.HOME || ".", ".runemate");
const sessionPath = path.join(home, "whatsapp.session.json");
const authDir = path.join(home, "whatsapp-auth");
const inboxPath = path.join(home, "whatsapp_inbox.jsonl");
const outboxPath = path.join(home, "whatsapp_outbox.jsonl");

function readSession() {
  try {
    return JSON.parse(fs.readFileSync(sessionPath, "utf8"));
  } catch {
    return {
      linked: false,
      qr: "",
      pairing_code: "",
      notice: "",
    };
  }
}

function writeSession(session) {
  fs.mkdirSync(home, { recursive: true });
  fs.writeFileSync(sessionPath, JSON.stringify(session, null, 2));
}

async function loadBaileys() {
  try {
    return await import("@whiskeysockets/baileys");
  } catch {
    console.error(
      "Install @whiskeysockets/baileys next to this script (npm install @whiskeysockets/baileys).",
    );
    process.exit(2);
  }
}

async function link() {
  const baileys = await loadBaileys();
  const {
    default: makeWASocket,
    useMultiFileAuthState,
    DisconnectReason,
    fetchLatestBaileysVersion,
  } = baileys;
  fs.mkdirSync(authDir, { recursive: true });
  const { state, saveCreds } = await useMultiFileAuthState(authDir);
  const { version } = await fetchLatestBaileysVersion();
  const sock = makeWASocket({
    auth: state,
    version,
    printQRInTerminal: false,
  });
  sock.ev.on("creds.update", saveCreds);
  sock.ev.on("connection.update", (update) => {
    const session = readSession();
    if (update.qr) {
      session.qr = update.qr;
      session.linked = false;
      session.notice =
        "Scan this QR in WhatsApp → Linked devices. Personal number only.";
      writeSession(session);
      console.log("QR updated in", sessionPath);
    }
    if (update.connection === "open") {
      session.linked = true;
      session.notice = "WhatsApp linked on this device. Text messages only.";
      writeSession(session);
      console.log("linked");
    }
    if (update.connection === "close") {
      const code = update.lastDisconnect?.error?.output?.statusCode;
      if (code !== DisconnectReason.loggedOut) {
        console.error("disconnected; rerun link");
      }
    }
  });
  sock.ev.on("messages.upsert", async ({ messages }) => {
    fs.mkdirSync(home, { recursive: true });
    for (const message of messages) {
      if (message.key.fromMe) continue;
      const text =
        message.message?.conversation ||
        message.message?.extendedTextMessage?.text ||
        "";
      if (!text) continue;
      const chatId = message.key.remoteJid || "unknown";
      fs.appendFileSync(
        inboxPath,
        JSON.stringify({ chat_id: chatId, text }) + "\n",
      );
    }
  });
}

async function flush() {
  if (!fs.existsSync(outboxPath)) return;
  const baileys = await loadBaileys();
  const {
    default: makeWASocket,
    useMultiFileAuthState,
    fetchLatestBaileysVersion,
  } = baileys;
  const { state, saveCreds } = await useMultiFileAuthState(authDir);
  const { version } = await fetchLatestBaileysVersion();
  const sock = makeWASocket({ auth: state, version, printQRInTerminal: false });
  sock.ev.on("creds.update", saveCreds);
  await new Promise((resolve) => {
    sock.ev.on("connection.update", (update) => {
      if (update.connection === "open") resolve();
    });
  });
  const lines = fs.readFileSync(outboxPath, "utf8").split(/\r?\n/).filter(Boolean);
  fs.writeFileSync(outboxPath, "");
  for (const line of lines) {
    const item = JSON.parse(line);
    await sock.sendMessage(item.chat_id, { text: item.text });
  }
  console.log(`flushed ${lines.length}`);
  process.exit(0);
}

const cmd = process.argv[2] || "link";
if (cmd === "link") {
  link().catch((err) => {
    console.error(err);
    process.exit(1);
  });
} else if (cmd === "flush") {
  flush().catch((err) => {
    console.error(err);
    process.exit(1);
  });
} else {
  console.error("usage: node tools/whatsapp_bridge.mjs [link|flush]");
  process.exit(2);
}

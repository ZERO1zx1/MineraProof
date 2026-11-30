"use client";

import { passportSigningMessage } from "@/lib/crypto-jcs";

const DB_NAME = "mineraproof-signing-v1";
const STORE = "keys";
const ACTIVE_KEY = "active";

type StoredKey = {
  id: string;
  privateKey: CryptoKey;
  publicKey: CryptoKey;
  createdAt: string;
};

export type BrowserSignerInfo = {
  publicKey: string;
  deviceId: string;
  createdAt: string;
};

export async function ensureBrowserSigner(): Promise<BrowserSignerInfo> {
  let record = await readKey();
  if (!record) {
    const pair = (await crypto.subtle.generateKey({ name: "Ed25519" }, false, [
      "sign",
      "verify",
    ])) as CryptoKeyPair;
    record = {
      id: ACTIVE_KEY,
      privateKey: pair.privateKey,
      publicKey: pair.publicKey,
      createdAt: new Date().toISOString(),
    };
    await writeKey(record);
  }
  return {
    publicKey: base64Url(
      new Uint8Array(await crypto.subtle.exportKey("raw", record.publicKey)),
    ),
    deviceId: deviceId(),
    createdAt: record.createdAt,
  };
}

export async function signPayload(payload: unknown): Promise<string> {
  const record = await readKey();
  if (!record) throw new Error("SIGNING_KEY_NOT_INITIALIZED");
  const message = await passportSigningMessage(payload);
  const owned = new Uint8Array(message.byteLength);
  owned.set(message);
  const signature = await crypto.subtle.sign(
    "Ed25519",
    record.privateKey,
    owned.buffer,
  );
  return base64Url(new Uint8Array(signature));
}

function deviceId() {
  const key = "mineraproof-device-id";
  let value = localStorage.getItem(key);
  if (!value) {
    value = crypto.randomUUID();
    localStorage.setItem(key, value);
  }
  return value;
}

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB_NAME, 1);
    request.onupgradeneeded = () =>
      request.result.createObjectStore(STORE, { keyPath: "id" });
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

async function readKey(): Promise<StoredKey | null> {
  const db = await openDb();
  return new Promise((resolve, reject) => {
    const request = db
      .transaction(STORE, "readonly")
      .objectStore(STORE)
      .get(ACTIVE_KEY);
    request.onsuccess = () => {
      db.close();
      resolve((request.result as StoredKey | undefined) || null);
    };
    request.onerror = () => {
      db.close();
      reject(request.error);
    };
  });
}

async function writeKey(record: StoredKey) {
  const db = await openDb();
  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction(STORE, "readwrite");
    tx.objectStore(STORE).put(record);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
  });
  db.close();
}

function base64Url(bytes: Uint8Array) {
  let binary = "";
  bytes.forEach((byte) => {
    binary += String.fromCharCode(byte);
  });
  return btoa(binary)
    .replace(/\+/g, "-")
    .replace(/\//g, "_")
    .replace(/=+$/, "");
}

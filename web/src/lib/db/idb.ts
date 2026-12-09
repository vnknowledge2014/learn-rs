const DB_NAME = 'learn-rs-lab-sqlite';
const DB_VERSION = 1;
const STORE_NAME = 'blobs';
const BLOB_KEY = 'main.sqlite';

function hasIndexedDb(): boolean {
  return typeof indexedDB !== 'undefined';
}

function openIdb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, DB_VERSION);
    req.onupgradeneeded = () => {
      const idb = req.result;
      if (!idb.objectStoreNames.contains(STORE_NAME)) {
        idb.createObjectStore(STORE_NAME);
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

export async function loadSqliteBlob(): Promise<Uint8Array | null> {
  if (!hasIndexedDb()) return null;
  try {
    const idb = await openIdb();
    return await new Promise<Uint8Array | null>((resolve, reject) => {
      const tx = idb.transaction(STORE_NAME, 'readonly');
      const store = tx.objectStore(STORE_NAME);
      const req = store.get(BLOB_KEY);
      req.onsuccess = () => {
        const res = req.result;
        if (res instanceof Uint8Array) resolve(res);
        else if (res instanceof ArrayBuffer) resolve(new Uint8Array(res));
        else resolve(null);
      };
      req.onerror = () => reject(req.error);
      tx.oncomplete = () => idb.close();
    });
  } catch {
    return null;
  }
}

export async function saveSqliteBlob(bytes: Uint8Array): Promise<void> {
  if (!hasIndexedDb()) return;
  const copy = new Uint8Array(bytes);
  const idb = await openIdb();
  await new Promise<void>((resolve, reject) => {
    const tx = idb.transaction(STORE_NAME, 'readwrite');
    const store = tx.objectStore(STORE_NAME);
    const req = store.put(copy, BLOB_KEY);
    req.onsuccess = () => resolve();
    req.onerror = () => reject(req.error);
    tx.oncomplete = () => idb.close();
  });
}

export async function clearSqliteBlob(): Promise<void> {
  if (!hasIndexedDb()) return;
  const idb = await openIdb();
  await new Promise<void>((resolve, reject) => {
    const tx = idb.transaction(STORE_NAME, 'readwrite');
    const store = tx.objectStore(STORE_NAME);
    const req = store.delete(BLOB_KEY);
    req.onsuccess = () => resolve();
    req.onerror = () => reject(req.error);
    tx.oncomplete = () => idb.close();
  });
}

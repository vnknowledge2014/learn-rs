import initSqlJs, { type Database, type SqlJsStatic } from 'sql.js';
import { clearSqliteBlob, loadSqliteBlob, saveSqliteBlob } from './idb';
import { SCHEMA_SQL, SCHEMA_VERSION } from './schema';

const SQLITE_MAGIC = 'SQLite format 3\0';

let sqlModulePromise: Promise<SqlJsStatic> | null = null;
let dbPromise: Promise<Database> | null = null;
let activeDb: Database | null = null;
let persistTimer: ReturnType<typeof setTimeout> | null = null;
let listenersAttached = false;

async function getSqlStatic(): Promise<SqlJsStatic> {
  if (!sqlModulePromise) {
    if (typeof window !== 'undefined' && typeof document !== 'undefined') {
      sqlModulePromise = import('sql.js/dist/sql-wasm-browser.wasm?url').then((wasm) =>
        initSqlJs({ locateFile: () => wasm.default }),
      );
    } else {
      sqlModulePromise = initSqlJs();
    }
  }
  return sqlModulePromise;
}

export function initSchema(db: Database) {
  db.run(SCHEMA_SQL);
  db.run(`INSERT OR REPLACE INTO meta (key, value) VALUES ('schema_version', ?)`, [SCHEMA_VERSION]);
}

function attachUnloadFlush() {
  if (listenersAttached || typeof window === 'undefined' || typeof document === 'undefined') return;
  listenersAttached = true;
  const flush = () => {
    if (persistTimer) {
      clearTimeout(persistTimer);
      persistTimer = null;
    }
    if (activeDb) {
      void saveSqliteBlob(activeDb.export());
    }
  };
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'hidden') flush();
  });
  window.addEventListener('pagehide', flush);
}

export function isSingletonDbReady(): boolean {
  return activeDb !== null;
}

export async function getDatabase(): Promise<Database> {
  if (activeDb) return activeDb;
  if (!dbPromise) {
    dbPromise = (async () => {
      const SQL = await getSqlStatic();
      const saved = await loadSqliteBlob();
      const db = saved && saved.byteLength > 16 ? new SQL.Database(saved) : new SQL.Database();
      initSchema(db);
      activeDb = db;
      attachUnloadFlush();
      if (!saved) {
        await saveSqliteBlob(db.export());
      }
      return db;
    })();
  }
  return dbPromise;
}

export async function createInMemoryTestDb(): Promise<Database> {
  const SQL = await getSqlStatic();
  const db = new SQL.Database();
  initSchema(db);
  return db;
}

export async function persistNow(): Promise<void> {
  if (persistTimer) {
    clearTimeout(persistTimer);
    persistTimer = null;
  }
  if (!activeDb) return;
  await saveSqliteBlob(activeDb.export());
}

export function schedulePersist(delayMs = 350): void {
  if (!activeDb || typeof window === 'undefined') return;
  if (persistTimer) clearTimeout(persistTimer);
  persistTimer = setTimeout(() => {
    persistTimer = null;
    if (activeDb) {
      void saveSqliteBlob(activeDb.export());
    }
  }, delayMs);
}

export async function exportSqliteBytes(): Promise<Uint8Array> {
  const db = await getDatabase();
  return db.export();
}

export async function importSqliteBytes(bytes: Uint8Array): Promise<void> {
  if (bytes.byteLength < 100) {
    throw new Error('Invalid SQLite file (too small).');
  }
  const header = new TextDecoder().decode(bytes.slice(0, 16));
  if (header !== SQLITE_MAGIC) {
    throw new Error('Invalid SQLite header signature.');
  }
  const SQL = await getSqlStatic();
  const candidate = new SQL.Database(bytes);
  try {
    initSchema(candidate);
    candidate.exec('SELECT key FROM meta LIMIT 1;');
  } catch (err) {
    candidate.close();
    throw err;
  }
  if (activeDb) {
    activeDb.close();
  }
  activeDb = candidate;
  dbPromise = Promise.resolve(candidate);
  await saveSqliteBlob(candidate.export());
}

export async function resetDatabase(): Promise<void> {
  if (persistTimer) {
    clearTimeout(persistTimer);
    persistTimer = null;
  }
  if (activeDb) {
    activeDb.close();
    activeDb = null;
  }
  dbPromise = null;
  await clearSqliteBlob();
  await getDatabase();
}

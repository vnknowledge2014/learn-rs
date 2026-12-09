export type RustTokenKind =
  | 'comment'
  | 'string'
  | 'lifetime'
  | 'macro'
  | 'keyword'
  | 'type'
  | 'number'
  | 'plain';

export interface RustToken {
  kind: RustTokenKind;
  text: string;
}

const KEYWORDS = new Set([
  'as', 'async', 'await', 'break', 'const', 'continue', 'crate', 'dyn',
  'else', 'enum', 'extern', 'false', 'fn', 'for', 'if', 'impl', 'in',
  'let', 'loop', 'match', 'mod', 'move', 'mut', 'pub', 'ref', 'return',
  'self', 'Self', 'static', 'struct', 'super', 'trait', 'true', 'type',
  'unsafe', 'use', 'where', 'while',
]);

const TYPES = new Set([
  'i8', 'i16', 'i32', 'i64', 'i128', 'isize',
  'u8', 'u16', 'u32', 'u64', 'u128', 'usize',
  'f32', 'f64', 'bool', 'char', 'str',
  'String', 'Vec', 'Option', 'Result', 'Box', 'Rc', 'Arc', 'Cell', 'RefCell',
  'Some', 'None', 'Ok', 'Err', 'BTreeMap', 'BTreeSet', 'HashMap', 'HashSet',
  'Send', 'Sync', 'Copy', 'Clone', 'Debug', 'Default', 'Drop', 'Iterator',
]);

export function tokenizeRustCode(code: string): RustToken[] {
  const tokens: RustToken[] = [];
  let i = 0;
  let plainBuf = '';

  const flushPlain = () => {
    if (plainBuf) {
      tokens.push({ kind: 'plain', text: plainBuf });
      plainBuf = '';
    }
  };

  while (i < code.length) {
    // Line comment //
    if (code[i] === '/' && code[i + 1] === '/') {
      flushPlain();
      const nl = code.indexOf('\n', i);
      const end = nl === -1 ? code.length : nl;
      tokens.push({ kind: 'comment', text: code.slice(i, end) });
      i = end;
      continue;
    }

    // Block comment /* ... */
    if (code[i] === '/' && code[i + 1] === '*') {
      flushPlain();
      const end = code.indexOf('*/', i + 2);
      const sliceEnd = end === -1 ? code.length : end + 2;
      tokens.push({ kind: 'comment', text: code.slice(i, sliceEnd) });
      i = sliceEnd;
      continue;
    }

    // String literal "..."
    if (code[i] === '"') {
      flushPlain();
      let j = i + 1;
      while (j < code.length) {
        if (code[j] === '\\') {
          j += 2;
          continue;
        }
        if (code[j] === '"') {
          j++;
          break;
        }
        j++;
      }
      tokens.push({ kind: 'string', text: code.slice(i, j) });
      i = j;
      continue;
    }

    // Lifetime `'a`, `'static` or char literal `'x'`
    if (code[i] === "'") {
      const charLit = code.slice(i).match(/^'(?:\\.|[^'\\])'/);
      if (charLit) {
        flushPlain();
        tokens.push({ kind: 'string', text: charLit[0] });
        i += charLit[0].length;
        continue;
      }
      const ltMatch = code.slice(i).match(/^'[a-zA-Z_][a-zA-Z0-9_]*/);
      if (ltMatch) {
        flushPlain();
        tokens.push({ kind: 'lifetime', text: ltMatch[0] });
        i += ltMatch[0].length;
        continue;
      }
    }

    // Attribute #[...] or #![...]
    if (code[i] === '#' && (code[i + 1] === '[' || (code[i + 1] === '!' && code[i + 2] === '['))) {
      flushPlain();
      const close = code.indexOf(']', i);
      const end = close === -1 ? code.length : close + 1;
      tokens.push({ kind: 'macro', text: code.slice(i, end) });
      i = end;
      continue;
    }

    // Number literal
    if (/[0-9]/.test(code[i]) && (i === 0 || !/[a-zA-Z0-9_]/.test(code[i - 1]))) {
      const numMatch = code.slice(i).match(/^(?:0x[0-9a-fA-F_]+|0b[01_]+|\d[\d_]*(?:\.\d[\d_]*)?(?:[iu](?:8|16|32|64|128|size)|f32|f64)?)/);
      if (numMatch) {
        flushPlain();
        tokens.push({ kind: 'number', text: numMatch[0] });
        i += numMatch[0].length;
        continue;
      }
    }

    // Identifier / keyword / type / macro!
    if (/[a-zA-Z_]/.test(code[i])) {
      const idMatch = code.slice(i).match(/^[a-zA-Z_][a-zA-Z0-9_]*/);
      if (idMatch) {
        const word = idMatch[0];
        const nextChar = code[i + word.length];
        if (nextChar === '!') {
          flushPlain();
          tokens.push({ kind: 'macro', text: `${word}!` });
          i += word.length + 1;
          continue;
        }
        if (KEYWORDS.has(word)) {
          flushPlain();
          tokens.push({ kind: 'keyword', text: word });
          i += word.length;
          continue;
        }
        if (TYPES.has(word) || /^[A-Z][a-zA-Z0-9]*$/.test(word)) {
          flushPlain();
          tokens.push({ kind: 'type', text: word });
          i += word.length;
          continue;
        }
        plainBuf += word;
        i += word.length;
        continue;
      }
    }

    plainBuf += code[i];
    i++;
  }

  flushPlain();
  return tokens;
}

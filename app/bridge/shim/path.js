const WIN_DRIVE = /^[a-zA-Z]:/;

export function createPath(platform = 'linux') {
  const win = platform === 'win32';
  const sep = win ? '\\' : '/';
  const splitRe = win ? /[\\/]+/ : /\/+/;

  function isAbsolute(input) {
    if (win) return (WIN_DRIVE.test(input) && /^[a-zA-Z]:[\\/]/.test(input)) || /^[\\/]{2}/.test(input);
    return input.startsWith('/');
  }

  function normalize(input) {
    if (!input) return '.';
    const text = String(input);
    const drive = win ? (text.match(WIN_DRIVE) || [''])[0] : '';
    const absolute = isAbsolute(text);
    const segments = [];
    const parts = text.slice(drive.length).split(splitRe);
    for (const part of parts) {
      if (!part || part === '.') continue;
      if (part === '..') {
        if (segments.length > 0 && segments[segments.length - 1] !== '..') segments.pop();
        else if (!absolute) segments.push('..');
        continue;
      }
      segments.push(part);
    }
    const body = segments.join(sep);
    if (drive) return drive + (absolute ? sep : '') + body;
    if (absolute) return sep + body;
    return body || '.';
  }

  function dirname(input) {
    const text = normalize(input);
    const absolute = isAbsolute(text);
    const drive = win ? (text.match(WIN_DRIVE) || [''])[0] : '';
    const body = text.slice(drive.length);
    const trimmed = body.replace(new RegExp('\\' + sep + '+$'), '');
    const index = trimmed.lastIndexOf(sep);
    if (index < 0) {
      if (drive) return drive + (absolute ? sep : '');
      return absolute ? sep : '.';
    }
    if (index === 0) return drive + sep;
    return drive + trimmed.slice(0, index);
  }

  function basename(input) {
    const text = String(input).replace(win ? /[\\/]+$/ : /\/+$/, '');
    if (win && /^[a-zA-Z]:$/.test(text)) return '';
    const index = win ? Math.max(text.lastIndexOf('/'), text.lastIndexOf('\\')) : text.lastIndexOf('/');
    return index >= 0 ? text.slice(index + 1) : text;
  }

  function join(...parts) {
    const valid = parts.filter((part) => part !== undefined && part !== null && String(part) !== '');
    if (valid.length === 0) return '.';
    return normalize(valid.map((part) => String(part)).join(sep));
  }

  function resolve(input) {
    const text = String(input === undefined ? '' : input);
    if (isAbsolute(text)) return normalize(text);
    const cwd = win ? 'C:\\' : '/';
    return normalize(cwd + sep + text);
  }

  function relative(from, to) {
    const fromText = resolve(from);
    const toText = resolve(to);
    if (fromText === toText) return '';
    const fromSegments = fromText.split(splitRe).filter(Boolean);
    const toSegments = toText.split(splitRe).filter(Boolean);
    let common = 0;
    while (common < fromSegments.length && common < toSegments.length && fromSegments[common] === toSegments[common]) {
      common += 1;
    }
    const up = new Array(fromSegments.length - common).fill('..');
    const down = toSegments.slice(common);
    const joined = up.concat(down).join(sep);
    return joined || '.';
  }

  return {
    platform: win ? 'win32' : 'posix',
    sep,
    normalize,
    pathDirname: dirname,
    pathJoin: join,
    pathBasename: basename,
    pathRelative: relative,
  };
}

export function platformPath(platform) {
  return createPath(platform);
}

let cached = null;
export function currentPath() {
  if (!cached) {
    const holder = globalThis;
    cached = createPath(holder && holder.__OSS_PLATFORM__ ? holder.__OSS_PLATFORM__ : 'linux');
  }
  return cached;
}
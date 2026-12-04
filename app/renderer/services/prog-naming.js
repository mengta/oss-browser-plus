// 进度文件命名：OSS 保持 sha256(ak) 旧命名；COS/S3 使用 sha256(provider + ':' + ak)，
// 避免同一 AK 在不同服务商之间串用断点。legacy 明文名仅用于 OSS 兼容迁移。
function sha256Hex(text) {
  const api =
    typeof window !== 'undefined' && window.ossBrowser
      ? window.ossBrowser.digest
      : null;
  if (!api || typeof api.sha256Hex !== 'function') {
    return '';
  }
  const res = api.sha256Hex(text);
  return res && res.ok ? res.data : '';
}

function progressKey(ak, provider) {
  const id = String(ak == null ? '' : ak);
  const pid = String(provider || 'aliyun_oss');
  return pid === 'aliyun_oss' ? id : pid + ':' + id;
}

export function newProgFileName(prefix, ak, provider) {
  const hash = sha256Hex(progressKey(ak, provider));
  return prefix + hash.slice(0, 16) + '.json';
}

export function legacyProgFileName(prefix, ak) {
  return prefix + String(ak == null ? '' : ak) + '.json';
}

export default { newProgFileName, legacyProgFileName };
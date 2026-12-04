// 传输进度持久化序列化：字段白名单（剔除 chunks，避免断点文件膨胀）。
// 上传/下载共用 checkPoints 处理，字段差异由调用方各自定义。

function checkPointsOf(task) {
  const checkPoints = task.checkPoints ? Object.assign({}, task.checkPoints) : undefined;
  if (checkPoints) delete checkPoints.chunks;
  return checkPoints;
}

export function serializeUploads(uploads) {
  return (uploads || [])
    .filter((task) => task.status !== 'finished')
    .map((task) => ({
      crc64Str: task.crc64Str,
      checkPoints: checkPointsOf(task),
      region: task.region,
      to: task.to,
      from: task.from,
      status: task.status,
      message: task.message,
      ecCode: task.ecCode,
      requestId: task.requestId,
      prog: task.prog,
    }));
}

export function serializeDownloads(downloads) {
  return (downloads || [])
    .filter((task) => task.status !== 'finished')
    .map((task) => ({
      crc64Str: task.crc64Str,
      hashCrc64ecma: task.hashCrc64ecma,
      checkPoints: checkPointsOf(task),
      region: task.region,
      to: task.to,
      from: task.from,
      status: task.status,
      message: task.message,
      ecCode: task.ecCode,
      requestId: task.requestId,
      prog: task.prog,
    }));
}
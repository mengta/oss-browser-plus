// 文件页上传入口：工具栏选择文件/目录、拖拽入队、mock 调试入口。
// 与 FilesPage 解耦，统一负责弹窗选择、入队 Toast 与目录刷新。
import { onBeforeUnmount } from 'vue';

export function useFilesUpload({ filesStore, transferStore, toastStore, bootstrapStore, bucketInfo, t }) {
  let mockUploadsTimer = null;

  function onMockUploads(event) {
    const value = String((event && event.target && event.target.value) || '');
    event.target.value = '';
    if (!value) return;
    if (mockUploadsTimer) clearTimeout(mockUploadsTimer);
    mockUploadsTimer = setTimeout(() => {
      const paths = value.split(',').map((p) => p.trim()).filter(Boolean);
      if (paths.length) uploadFromPaths(paths);
    }, 600);
  }

  // 等价 Dialog.showUploadDialog：isFolder → openDirectory+多选；Mac 覆盖三属性
  async function pickFiles(isFolder) {
    const system = typeof window !== 'undefined' && window.ossBrowser ? window.ossBrowser.system : null;
    if (!system || typeof system.showOpenDialog !== 'function') return;
    const isMac = (bootstrapStore.snapshot && bootstrapStore.snapshot.platform) === 'darwin';
    let properties = ['openFile', 'multiSelections'];
    if (isMac) {
      properties = ['openFile', 'openDirectory', 'multiSelections'];
    } else if (isFolder) {
      properties = ['openDirectory', 'multiSelections'];
    }
    try {
      const res = await system.showOpenDialog({ title: 'Upload', properties });
      const data = res && res.ok ? res.data : null;
      if (data && !data.canceled && data.filePaths && data.filePaths.length > 0) {
        await uploadFromPaths(data.filePaths);
      }
    } catch (err) {
      /* 取消/失败静默 */
    }
  }

  // 选择/拖拽共用：入队 → Toast（等价 upload.addtolist.on/success）→ 展示面板 → 刷新当前目录
  async function uploadFromPaths(paths) {
    if (!filesStore.bucket || !paths || paths.length === 0) return;
    toastStore.push(t('upload.addtolist.on'), 'info', 1000);
    await transferStore.createUploadJobs(paths, bucketInfo());
    toastStore.push(t('upload.addtolist.success'), 'success', 2000);
    transferStore.setVisible(true, 'upload');
    filesStore.loadObjects(true);
  }

  onBeforeUnmount(() => {
    if (mockUploadsTimer) clearTimeout(mockUploadsTimer);
  });

  return { onMockUploads, pickFiles, uploadFromPaths };
}
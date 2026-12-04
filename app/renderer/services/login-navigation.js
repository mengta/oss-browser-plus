// 登录成功后跳转文件页（等价原 Angular 文件页 hash 导航）。
// jsdom 单测环境不执行真实跳转，避免影响测试。
export function goToFilesPage() {
  if (typeof window === 'undefined' || !window.location) {
    return;
  }
  const ua = (window.navigator && window.navigator.userAgent) || '';
  if (ua.indexOf('jsdom') !== -1) {
    return;
  }
  window.location.hash = '#!/';
  window.location.reload();
}
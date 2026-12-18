const path = require("path");

module.exports = {
  //窗体title
  title: "OSS Browser Plus",

  //app id，打包名称前缀
  appId: "oss-browser-plus",

  //app名称，需要提供各个语言版本
  appName: {
    "zh-CN": "OSS Browser Plus",
    "en-US": "OSS Browser Plus",
  },

  //png 兜底图标源：gen-icons 的 png 第三候选（优先 custom/icon-256.png），
  //pack-tauri 注入为 dist/icons/logo.png
  logo_png: path.join(__dirname, "./icon.png"),

  //icns（mac）与 ico（windows）无需配置：gen-icons 按文件名约定直接读取
  //custom/icon.icns 与 custom/icon.ico

  //“关于”弹窗的主要内容
  //about_html: '<div>开源地址:</div>',
};

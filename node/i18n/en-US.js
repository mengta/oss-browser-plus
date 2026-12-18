module.exports = {
  "app.name": "OSS Browser Plus",
  language: "Language",
  name: "Name",
  type: "Type",
  customize: "Customize",
  "public.cloud": "Public Cloud",
  privateLink: "private link",

  "region.oss-cn-hangzhou": "East China 1(Hangzhou)",
  "region.oss-cn-shanghai": "East China 2(Shanghai)",
  "region.oss-cn-nanjing": "East China 5(Nanjing Local Region)",
  "region.oss-cn-fuzhou": "East China 6(Local area of Fuzhou)",
  "region.oss-cn-qingdao": "North China 1(Qingdao)",
  "region.oss-cn-beijing": "North China 2(Beijing)",
  "region.oss-cn-zhangjiakou": "North China 3(Zhangjiakou)",
  "region.oss-cn-huhehaote": "North China 5(Huhehaote)",
  "region.oss-cn-wulanchabu": "North China 6(Ulanchap)",
  "region.oss-cn-shenzhen": "South China 1(Shenzhen)",
  "region.oss-cn-heyuan": "South China 2(Heyuan)",
  "region.oss-cn-chengdu": "Southwest China 1(Chengdu)",
  "region.oss-cn-hongkong": "China (Hong Kong)",
  "region.oss-cn-guangzhou": "South China 3(Guangzhou)",

  "region.oss-ap-southeast-1": "Asia Pacific Southeast 1(Singapore)",
  "region.oss-ap-southeast-2": "Asia Pacific Southeast 2(Sydney)",
  "region.oss-ap-southeast-3": "Asia Pacific Southeast 3(Kuala Lumpur)",
  "region.oss-ap-southeast-5": "Asia Pacific Southeast 5(Jakarta)",
  "region.oss-ap-northeast-1": "Japan (Tokyo)",
  "region.oss-ap-northeast-2": "South Korea (Seoul)",
  "region.oss-ap-south-1": "Asia Pacific South 1(Mumbai)",
  "region.oss-ap-southeast-6": "Philippines (Manila)",
  "region.oss-ap-southeast-7": "Thailand (Bangkok)",

  "region.oss-us-west-1": "Western US 1(Silicon Valley)",
  "region.oss-us-east-1": "Eastern US 1(Virginia)",
  "region.oss-eu-central-1": "Germany (Frankfurt)",
  "region.oss-me-east-1": "United Arab Emirates (Dubai)",
  "region.oss-eu-west-1": "England (LonDon)",

  optional: "Optional",
  default: "Default",
  "auth.akLogin": "AK Login",
  "auth.tokenLogin": "Token Login",
  "auth.presetOssPath": "Preset OSS Path",
  "auth.presetOssPath.placeholder": "Optional, format: oss://bucket/key/",
  "auth.id.placeholder": "AccessKeyId",
  "auth.credential.id": "AccessKeyId",
  "auth.credential.secret": "AccessKeySecret",
  "auth.credential.stoken": "STS Token",
  "auth.secret.placeholder": "AccessKeySecret",
  "auth.stoken.placeholder": "STS Token",
  "auth.eptpl": "Endpoint Template",
  "auth.eptpl.placeholder": "Default: http://{region}.aliyuncs.com",

  "auth.eptpl.popup.msg1":
    "For Public Cloud, you can directly use the default settings",
  "auth.eptpl.popup.msg2":
    "For Private Cloud, Please enter a custom Endpoint, such as:",

  "auth.presetOssPath.popup.msg1":
    'The current AK that has all Bucket rights does not need to set the "Preset OSS Path"',
  "auth.presetOssPath.popup.msg2":
    'The current AK only has the permissions of a Bucket or a certain path under a Bucket, you need to set the "Preset OSS Path"',

  "auth.remember.popup.msg1":
    'Check "Remember" to save the AK. When you login again, click AK History to select the key to log in. You do not need to enter AK manually. Please do not check it on a temporary computer!',

  region: "Region",
  requestPay: "request payer",
  "requestpay.popup.msg":
    "If your authorized bucket opens the request payer mode and you are not the owner of the bucket, you should check the 'Request Payer Mode'. The amount of traffic, requests, etc. that you generate when you visit the bucket will be paid by you. For details, please refer to the help documentation.",
  "auth.region.placeholder": "Optional",
  "auth.description": "Description",
  "auth.description.placeholder": "Optional, Up to 30 words",
  "auth.secret": "AccessKey Secret",
  "auth.remember": "Remember",
  "auth.login": "Login",
  "auth.akHistories": "AK Histories",
  "auth.akHistories.emptyHint":
    "AKs are recorded here after a successful login with \"Remember\" checked",
  "auth.secure": "HTTPS encryption",
  "auth.keepLoggedIn": "Keep me logged in",
  "auth.tempCredential": "Temporary credentials",
  "auth.transferAccelerate": "Transfer acceleration",
  "auth.switchProvider": "Switch provider",
  "auth.switchProvider.message": "Switch provider? The file page state will be cleared; AK histories and preferences are kept.",

  "auth.importConfig": "Import Config",
  "auth.importConfig.hint":
    "Paste config content and it will be parsed automatically. Supports JSON (with nested data), XML, YAML and key:value formats. Clipboard content is loaded automatically",
  "auth.importConfig.import": "Parse & Import",
  "auth.importConfig.success": "Config imported successfully",
  "auth.importConfig.error.invalid":
    "No valid config found. The content must contain AccessKeyId, AccessKeySecret, etc",
  "auth.importConfig.error.missing": "Missing required fields: {fields}",
  "auth.importConfig.placeholder":
    'Supports JSON (with nested data), XML, YAML and key:value formats; parsed automatically after paste. Example:\naccessKeyId=STS.xxx\naccessKeySecret=xxx\nsecurityToken=xxx\nossPath=oss://bucket/path',

  "clearAll": "Clear all",
  "error.render": "Page render failed",
  "crc.title": "CRC code",
  "crc.desc": "You can download and verify it yourself, see:",
  "crc.link": "Verify data integrity during transmission with crc64",
  "settings.historiesLength": "Saved history length",

  "login.brand.subtitle": "Manage your cloud storage",
  "login.form.title": "Connect a storage account",
  "login.provider": "Provider",
  "login.provider.aliyun": "Alibaba Cloud",
  "login.provider.tencent": "Tencent Cloud",
  "login.provider.aws": "Amazon S3",
  "provider.cos.bucketHint": "COS bucket name must include the APPID, e.g. example-1250000000",
  "provider.s3.bucketHint": "S3 bucket names must be globally unique and lowercase",
  "provider.unsupported": "The current provider does not support this capability",

  "login.mode": "Sign-in method",
  "login.mode.akDesc": "Connect with AccessKey",
  "login.mode.tokenDesc": "Connect with authorization token",
  "login.feature.multiCloud": "Multi-cloud storage management",
  "login.feature.multiCloudDesc": "Browse and manage multiple buckets in one place",
  "login.feature.secureCredential": "Secure credential management",
  "login.feature.secureCredentialDesc": "Credentials are encrypted locally and reusable from AK history",
  "login.feature.batchOps": "Efficient batch operations",
  "login.feature.batchOpsDesc": "Batch upload/download, copy, move and delete",

  "auth.authToken": "Auth-Token",
  "auth.authToken.tooltip": "View document",
  "auth.authToken.placeholder": "Please enter the authorization token",
  "auth.authToken.error.invalid": "Please enter a valid authorization token",
  "auth.authToken.error.expired": "The authorization token has expired",
  "auth.authToken.info.validUntil": "Valid until {{expiration}}",
  "auth.authToken.info.leftTime": "Left Time",

  "auth.clearHistories": "Clear Histories",

  actions: "Actions",
  use: "Use",
  delete: "Remove",
  ok: "OK",
  cancel: "Cancel",
  close: "Close",

  "auth.removeAK.title": "Remove AK",
  "auth.removeAK.message": "Remove AK：<code>{{id}}</code>, Are you sure?",

  "auth.clearAKHistories.title": "Clear AK Histories",
  "auth.clearAKHistories.message": "Are you sure?",
  "auth.clearAKHistories.successMessage": "All AK Histories has been clear",

  "storageClassesType.standard": "Standard",
  "storageClassesType.ia": "IA",
  "storageClassesType.archive": "Archive",

  "aclType.default": "Inherit From Bucket",
  "aclType.public-read-write": "Public Read and Write",
  "aclType.public-read": "Public Read",
  "aclType.private": "Private",

  files: "Files",
  settings: "Settings",
  "window.minimize": "Minimize",
  "window.maximize": "Maximize",
  "window.restore": "Restore Down",
  "window.close": "Close",
  about: "About",
  bookmarks: "Bookmarks",
  logout: "Logout",
  "logout.message": "Are you sure you want to logout?",
  "main.upgration": "Release Notes",
  tempCert: "Temp Cert",
  "setup.success": "Set up successfully",
  forbidden:
    "You cannot move the selected objects to the current path or across region",
  "settings.log": "Log Settings",
  "settings.console": "Debug panel",
  "settings.console.msg": "Open debug",
  "settings.file": "Local log",
  "settings.file.msg": "Log in local storage",
  "settings.file.info": "local info file log ",
  "settings.file.info.msg": "put info log file in local ?",
  "settings.connectTimeout": "overtime(ms)",
  "settings.uploadPartSize": "uploadpart size(M)",
  "settings.downloadConcurrecyPartSize": "download concurrency part number",
  "settings.uploadAndDownloadRetryTimes": "retry times",
  "settings.other": "Other Settings",
  "settings.other.list.object.max.number": "Maximum number of objects listed in a single instance",

  // address bar
  backward: "Backward",
  forward: "Forward",
  goUp: "Go up",
  refresh: "Refresh",
  home: "Home",
  saveToFav: "Save To Bookmarks",

  "bookmark.remove.success": "Remove Bookmark success",
  "bookmark.add.error1": "Add Bookmark failed: Exceeds the maximum limit",
  "bookmark.add.success": "Add Bookmark success",

  // bucket
  "bucket.add": "Create Bucket",
  "bucket.multipart": "MultiPart",
  acl: "ACL",
  privilege: "Privilege",
  simplePolicy: "Simple Policy",
  more: "More",
  "bucket.name": "Bucket Name",
  creationTime: "Creation Time",
  "bucket.add.name.invalid": "The Bucket name is invalid!",
  "acl.warn-not-private.public-read":
    "If your bucket ACL is <code>public read</code> anyone can access your bucket without prior authentication. We recommend that you set the Bucket ACL to Private. Exercise caution when setting bucket ACLs.",
  "acl.warn-not-private.public-read-write":
    "If your bucket ACL is <code>public read/write</code> anyone can access your bucket without prior authentication. We recommend that you set the Bucket ACL to Private. Exercise caution when setting bucket ACLs.",

  "multipart.management": "Multipart",
  "multipart.description":
    "Manage events and fragments that are generated during the multipipart (upload) process.",
  "multipart.description.tooltip":
    "That is, the Multipart Upload that has been initialized but not the Complete or Abort's Multipart Upload event",

  "select.all": "Select All",
  "delete.selected": "Delete selected",
  "delete.all": "Delete All",

  initiatedTime: "Initiated Time",

  loading: "Loading...",
  nodata: "No data",
  "no.data": "No data",
  "common.back": "Back",
  "common.ahead": "Forward",
  "common.listView": "List view",
  "common.blockView": "Block view",
  storageClass: "Storage class",
  warn: "Warning",
  all: "All",
  search: "Search",
  loadMore: "Load more",
  accessKeyId: "AccessKey ID",
  "user.name.error": "Invalid user name",
  phone: "Phone",
  "user.email.error": "Invalid email",
  submit: "Submit",

  "delete.multiparts.title": "Delete multiparts",
  "delete.multiparts.message":
    "Are you sure you want to delete {{num}} multiparts？",
  "delete.multiparts.on": "Deleting...",
  "delete.multiparts.success": "Deleted multiparts successfully",

  "bucketACL.update": "Update Bucket ACL",
  "bucketACL.update.success": "Update successfully",

  "bucket.add.success": "Created successfully",

  "bucket.delete.title": "Delete Bucket",
  "bucket.delete.message":
    "Bucket Name:<code>{{name}}</code>, Region:<code>{{region}}</code>, Are you sure you want to delete this bucket?",
  "bucket.delete.success": "Deleted Bucket Successfully",

  "simplePolicy.title": "Simplify policy authorization",
  "simplePolicy.lb1.1": "Resources",
  "simplePolicy.lb1.2": "Privileges",
  "privilege.readonly": "ReadOnly",
  "privilege.readwrite": "ReadWrite",
  "privilege.all": "Master",
  "simplePolicy.lb3.1": "View Policy",
  "simplePolicy.lb3.2": "Collapse",
  "simplePolicy.lb4": "Create policy, named",

  readonly: "Read-Only",
  readwrite: "Read-Write",

  "simplePolicy.lb5": "And authorized to",
  subusers: "Sub User",
  usergroups: "User Group",
  roles: "Role",

  chooseone: "Choose one",

  "simplePolicy.ok": "OK",
  "simplePolicy.noauth.message1": "You are not authorized to get user list",
  "simplePolicy.noauth.message2":
    "You are not authorized to get use group list",
  "simplePolicy.noauth.message3": "You are not authorized to get role list",
  "simplePolicy.success": "Apply policy successfully",

  // settings
  "settings.maxUploadNum": "Upload tasks concurrent number",
  "settings.maxDownloadNum": "Download tasks concurrent number",
  "settings.WhetherShowThumbnail": "Whether to show the image thumbnail",
  "settings.WhetherShowThumbnail.msg":
    "Displaying thumbnails in the list of files will consume a certain amount of traffic",
  "settings.success": "Saved successfully",
  "settings.autoUpgrade": "Auto update",
  "settings.autoUpgrade.msg": "Download update package automatically",

  // bookmark
  "bookmarks.add": "Add bookmark",
  "bookmarks.remove": "Remove bookmark",
  "bookmarks.add.success": "Added bookmark successfully",
  "bookmarks.full": "Bookmarks are full",
  "bookmarks.title": "Bookmarks",
  time: "Time",
  "bookmarks.delete.success": "Deleted bookmark successfully",

  "opensource.address": "Open source",
  "about.releaseNotes": "Release notes",
  "about.releaseNotesFailed": "Failed to load release notes",
  "preview.serviceUnavailable": "Preview service unavailable (port in use)",
  foundNewVersion: "Found new version",
  clickToDownload: "Click to download",
  currentIsLastest: "This is the lastest version!",

  // files
  upload: "Upload",
  "folder.create": "Directory",
  "folder.create.success": "Directory created successfully",
  "folder.name": "Name",

  download: "Download",
  copy: "Copy",
  move: "Move",
  paste: "Paste",
  rename: "Rename",
  getAddress: "Address",
  genAuthToken: "Authorization Token",

  "rename.to": "Rename To",
  "whetherCover.title": "Whether cover",
  "whetherCover.message1": "Has the folder of the same name, is it covered?",
  "whetherCover.message2": "Has the file of the same name already covered?",
  "rename.success": "Rename successfully",
  "rename.on": "Renaming...",
  "folder.in": "Folder",
  file: "File",
  folder: "Folder",

  "copy.on": "Copying...",
  "move.on": "Moving...",

  "use.cancelled": "Cancelled by user",

  "copy.error1": "Some files can not be copied",
  "move.error1": "Some files can not be moved",
  "copy.success": "Copied successfully",
  "move.success": "Moved successfully",

  stop: "Stop",

  "paste.resources": "Paste to current directory",

  "copy.cancel": "Cancel Copy",
  "move.cancel": "Cancel Move",

  "search.files.placeholder": "Filter by name prefix",
  "search.files.num_msg":
    "The number of currently loaded directories and objects is {{num}}, not the total number of objects in the current bucket.",

  "genAuthToken.title": "Generate Authorization Token",
  "genAuthToken.message1.1": "Authorize to Bucket",
  "genAuthToken.message1.2": "Authorize to Folder",
  "genAuthToken.message2": "Privilege",

  "effective.duration": "Effective duration",
  "unit.second": "s",

  "genAuthToken.message3.1": "You also need to specify a role",
  "genAuthToken.message3.2":
    "This role requires at least {{privilege}} permission to access this {{type}}",

  "genAuthToken.message4": "Authorization Token",
  "genAuthToken.message5":
    "Log in to the OSS browser using the generated authorization code above, You can get {{privilege}} permission to access this {{type}} [{{object}}], Valid until {{expiration}}.",
  "genAuthToken.message6.1": "Generate",
  "genAuthToken.message6.2": "Re-Generate",

  "deleteModal.title": "Delete These Files",
  "deleteModal.message1": "The following directory or file will be deleted",
  "delete.on": "Deleting...",
  "delete.success": "Deleted successfully",
  "deleteModal.message2": "Has been cancelled",
  "deleteModal.message3": "Some directories or files can not be deleted",

  "paste.message1":
    '<span class="text-info">{{action}}</span> <span class="text-info">{{name}}...</span> to this directory (The same file or directory will be covered)？',

  "acl.update.title": "Update ACL",
  "acl.update.success": "ACL Updated successfully",
  "aclType.private.message":
    "Private: All access to object needs to be authenticated",
  "aclType.public-read.message":
    "Public read: need to write for the operation of the object authentication; object can be anonymous read",
  "aclType.public-read-write.message":
    "Public read and write: Everyone can read and write objects",

  "getAddress.title": "Get Address",
  address: "Address",
  "getAddress.message": "Please enter the validity period of the link",
  generate: "Generate",
  "qrcode.download": "Sweep code to download",
  not_use_own_domain: "Not use other domains",
  custom_domain: "Other Domains",

  "restore.checker.message1":
    "Archive need to be restored in order to preview or download.",
  "restore.immediately": "Restore immediately",
  "restore.checker.message2":
    "The archive has been restored, the expiration time",
  "restore.onprogress": "Archive file is recovering, please be patient ...",
  "restore.on": "Sending...",
  "restore.success": "Restore request has been send successfully",
  "restore.days": "Days",
  "restore.message2": "The expiration time",
  "restore.title": "Restore",
  "restore.msg": "Select the files that need to be restored",
  restore: "Restore",

  preview: "Preview",
  "cannot.preview": "Can not preview",
  "cannot.preview.this.file": "Can not preview this file.",
  "tryto.open.as.textfile": "Try to open as a text file",
  "preview.in.web.browser": "Preview in web browser",

  save: "Save",
  size: "Size",
  filesize: "File size",
  "codepreview.notsupport":
    "This file can not be opening directly, please download to the local and then open.",
  "download.file": "Download File",

  lastModifyTime: "Last Modified",
  "loading.more": "Loading more...",

  "download.addtolist.on": "Being added to the download queue",
  "download.addtolist.success": "All added",

  "upload.addtolist.on": "Being added to the upload queue",
  "upload.addtolist.success": "All added",

  "transframe.search.placeholder": "Filter by name or status",
  "ram.search.placeholder": "Search by name or modified time",

  "start.all": "Start All",
  "pause.all": "Stop All",
  "clear.finished": "Clear Finished",
  "clear.all": "Clear All",

  "clear.all.title": "Clear All",
  "clear.all.download.message":
    "Are you sure you want to clear all download tasks?",
  "clear.all.upload.message":
    "Are you sure you want to clear all upload tasks?",

  "pause.on": "Stopping...",
  "pause.success": "Stopped successfully",
  "remove.from.list.title": "Remove",
  "remove.from.list.message": "Are you sure you want to remove this task?",

  "status.running.uploading": "Uploading",
  "status.running.downloading": "Downloading",
  "status.running": "Running",
  "status.stopped": "Stopped",
  "status.paused": "Paused",
  "status.canceled": "Canceled",
  "status.started": "Transferring",
  "status.failed": "Failed",
  "status.finished": "Finished",
  "status.waiting": "Waiting",
  "status.retrying": "Retrying",
  "status.retrytimes": "Times",
  "status.verifying": "Verifying",

  users: "Sub Users",
  "users.title": "Sub Users",
  "user.id": "UserId",
  displayName: "Dislpay Name",
  comments: "Comments",
  update: "Update",
  username: "User Name",
  details: "Details",
  add: "Add",
  mobilePhone: "Mobile Phone",
  ak: "AccessKey",
  aks: "AccessKeys",
  email: "Email",

  "user.delete.title": "Delete User",
  "user.delete.message": "Are you sure you want to delete this user: {{name}}?",
  "user.delete.on": "Deleting...",
  "user.delete.success": "Delete user successfully",

  status: "Status",
  accessKeySecret: "AccessKeySecret",
  createTime: "Create Time",

  "ak.status.update.title.Active": "Disable AccessKey",
  "ak.status.update.title.Inactive": "Enable AccessKey",
  "ak.status.update.message.Active":
    "Are you sure you want to <code>Disable</code> this AccessKey？",
  "ak.status.update.message.Inactive":
    'Are you sure you want to <code class="text-success">Enable</code> this AccessKey？',
  "ak.delete.title": "Delete AccessKey",
  "ak.delete.message":
    "Are you sure you want to <code>Delete</code> this AccessKey",

  "user.update.message.tip":
    "Please make sure you have got AliyunRAMFullAccess permissions",
  "user.list.message.tip":
    "Here we only provide the necessary user management functions, for further enhancements, please go to the RAM Console to operate:",

  "status.Active": "Active",
  "status.Inactive": "Inactive",
  enable: "Enable",
  disable: "Disable",
  show: "Show",
  hide: "Hide",
  "can.not.get.accessKeySecret": "Can not get AccessKeySecret",

  "settings.subtitle.appearance": "Appearance",
  "settings.subtitle.updown": "Transfer Settings",
  "settings.subtitle.sys": "System Settings",
  "settings.theme": "Color Theme",
  "theme.dark": "Dark (Dark+)",
  "theme.light": "Light (Light+)",
  "theme.system": "Follow System",
  "theme.picker.title": "Preferences: Color Theme",
  "theme.picker.placeholder": "Select Color Theme",
  "theme.picker.systemDesc": "Follow the operating system appearance",
  "settings.subtitle.email": "Email Sending Settings",
  "settings.mailSmtp.addr": "SMTP Address",
  "settings.mailSmtp.ssl": "Use SSL",
  "settings.mailSmtp.from": "Email(From)",

  user: "UserName",
  pass: "Password",
  test: "Test",

  "mail.test.title": "Test mail",
  "mail.test.message":
    'It will send the test message to: <span class="text-primary">{{from}}</span>',
  "mail.test.success": "Sending successfully",
  "mail.send.on": "Sending...",

  "new.user": "[ Create One ]",
  "new.user.name": "New User Name",
  "new.user.random.gen": "Generate",
  "new.user.email.send": "Email (to)",
  "new.user.email.noset": "You need to set up mail sending configuration first",
  "new.user.email.noset.open": "Open Settings Dialog",

  "click.copy": "Copy",

  "http.headers": "Http Headers",
  key: "Key",
  value: "Value",
  userMetaData: "User-defined Metadata",

  "setting.on": "Setting..",
  "setting.success": "Setting successfully",

  "send.to": "Mail to",
  "send.email": "Mail it",
  "send.now": "Send",
  "file.download.address": "file download address",
  "file.download.warning":
    "If you have enabled the Referer whitelist for OSS Buckets and the Referer field cannot be left empty, you will not be able to access this URL directly through a browser.",

  "file.op.set_symlink": "Set Soft Link",
  "file.attr.symlink_src": "Source File (full path)",
  "file.attr.symlink_file": "Soft Link File or Folder",
  "file.message.symlink_help{target}!lines":
    "Soft Link File\nSource File Address: {{target}}\nYou can access the content of the source file through this file link.",
  "file.message.symlink_rule{min,max}!html!lines":
    "Soft link file or folder naming rules:\nIf the file is in the current folder, specify filename. To specify a file in a different folder, use the aaa/bbb/filename format.\n1. The name cannot contain emojis.\n2. The path is separated with forward slashes (/). The name cannot start or end with forward slashes (/). The name cannot contain consecutive forward slashes (/).\n3. The subfolder name cannot contain consecutive periods (.).\n4. The name must be {{min}} to {{max}} characters in length.",
  "file.md.name.error.emoji":
    "The folder name can contain only UTF-8 characters. The name cannot contain emojis.",
  "file.md.name.error.2dots":
    "The subfolder name cannot contain consecutive periods (.)",
  "file.md.name.error.continuous slash":
    "The name cannot contain consecutive forward slashes (/).",
  "file.message.validation_end_slash!html":
    "The name cannot start with a forward slash (/) or consecutive backslashes (\\).",

  "copy.successfully": "It has been copied to the clipboard",
  "click.download": "click to download",

  saving: "Saving",
  "save.successfully": "Saved",
  "content.isnot.modified": "The content is not modified",

  logining: "Logging in ...",
  "login.successfully": "Login successful, jumping ...",
  "login.endpoint.error": "Please make sure Endpoint is correct",
  "login.restricted.tip": "This account cannot list buckets; opened the preset OSS path instead",

  "upgrade.start": "Upgrade",
  "upgrade.downloading": "Start download...",
  "upgrade.download.field":
    "Automatic update failed, please manually download the installation package.",
  "upgrade.download.success": "Download successfully, install and restart",

  "Insufficient disk space": "Insufficient disk space",

  "grant.email.title": "OSS Browser Plus Authorization",
  "grant.email.body.title":
    "OSS Browser Plus currently supports 2 ways to login, you can choose any one:",

  "goto.create.role": "Go to create a role",
  "restore.days.tips.7": "Validity range 1-7 days",

  "security.storage.degraded": "System-level encryption is not available in this environment; credentials will be encrypted with a local random key",
  "security.storage.savefailed": "Failed to save credentials, please retry",
  "files.error.noPermission": "Permission denied: this account cannot access this folder or file. Please check the account permissions or switch to an authorized account.",
  "files.error.notFound": "The resource does not exist or has been deleted",
  "files.error.invalidArgument": "Invalid request parameters: check the provider, region, and endpoint configuration",
  "files.error.network": "Network or provider is temporarily unavailable: check your connection, region, and endpoint, then retry",

  "objectEditor.openWorkbench": "Developer Workbench",
  "objectEditor.header.type": "Type",
  "objectEditor.header.encoding": "Encoding",
  "objectEditor.header.notUtf8": "Not UTF-8",
  "objectEditor.header.notUtf8Hint": "This file is not valid UTF-8 text. Editing and saving are disabled to prevent corrupted content.",
  "objectEditor.header.largeFile": "Large file, editing may lag",
  "objectEditor.toolbar.format": "Format",
  "objectEditor.toolbar.minify": "Minify",
  "objectEditor.toolbar.escape": "Escape",
  "objectEditor.toolbar.undo": "Undo",
  "objectEditor.toolbar.redo": "Redo",
  "objectEditor.toolbar.search": "Search",
  "objectEditor.toolbar.wrap": "Wrap",
  "objectEditor.toolbar.save": "Save",
  "objectEditor.toolbar.saving": "Saving...",
  "objectEditor.toolbar.saveAs": "Save As",
  "objectEditor.tabs.edit": "Edit",
  "objectEditor.tabs.diff": "Diff",
  "objectEditor.tabs.metadata": "Metadata",
  "objectEditor.status.loading": "Loading",
  "objectEditor.status.ready": "Ready",
  "objectEditor.status.dirty": "Unsaved changes",
  "objectEditor.status.clean": "In sync with cloud",
  "objectEditor.status.saving": "Saving",
  "objectEditor.status.saved": "Saved",
  "objectEditor.status.saveFailed": "Save failed",
  "objectEditor.status.conflict": "Save conflict",
  "objectEditor.status.loadFailed": "Load failed",
  "objectEditor.status.lines": "lines",
  "objectEditor.status.chars": "chars",
  "objectEditor.status.syntax": "Syntax",
  "objectEditor.syntax.ok": "Valid",
  "objectEditor.syntax.error": "Invalid",
  "objectEditor.syntax.unknown": "N/A",
  "objectEditor.diff.clean": "No changes: in sync with cloud",
  "objectEditor.diff.dirty": "Unsaved changes",
  "objectEditor.diff.saved": "Content synced to cloud",
  "objectEditor.diff.conflict": "Object was modified by another operation",
  "objectEditor.validate.title": "Validation failed",
  "objectEditor.validate.invalid": "Content validation failed:",
  "objectEditor.validate.question": "Content is not valid. Save anyway?",
  "objectEditor.validate.back": "Back to editor",
  "objectEditor.validate.forceSave": "Save anyway",
  "objectEditor.saveConfirm.title": "Save cloud object",
  "objectEditor.saveConfirm.warning": "This will overwrite the following cloud object:",
  "objectEditor.saveConfirm.bucket": "Bucket",
  "objectEditor.saveConfirm.object": "Object",
  "objectEditor.saveConfirm.size": "Size",
  "objectEditor.saveConfirm.question": "Overwrite the current object?",
  "objectEditor.saveConfirm.ok": "Confirm save (overwrite)",
  "objectEditor.conflict.title": "Save conflict",
  "objectEditor.conflict.message": "The cloud object was modified by another operation and cannot be overwritten directly.",
  "objectEditor.conflict.cloudTime": "Cloud last modified:",
  "objectEditor.conflict.diff": "View cloud vs local diff",
  "objectEditor.conflict.keepLocalAndSaveAs": "Keep local content and save as a new object",
  "objectEditor.conflict.reload": "Reload cloud version (discard local changes)",
  "objectEditor.conflict.reloadConfirm": "Reloading the cloud version will discard all unsaved local changes. Continue?",
  "objectEditor.conflict.localKept": "Cancel or Save As will never lose your local edits.",
  "objectEditor.saveAs.title": "Save As",
  "objectEditor.saveAs.keyLabel": "Object key",
  "objectEditor.saveAs.keyPlaceholder": "e.g. config/app-copy.json",
  "objectEditor.saveAs.hint": "Saving a copy does not change the editing state of the current object.",
  "objectEditor.saveAs.confirm": "Save",
  "objectEditor.saveAs.overwriteQuestion": "Target object {key} already exists. Overwrite it?",
  "objectEditor.saveAs.switchQuestion": "Saved to {key}. Switch the working object to this copy?",
  "objectEditor.errorOverlay.title": "Save failed",
  "objectEditor.errorOverlay.retry": "Retry",
  "objectEditor.errorOverlay.copy": "Copy error details",
  "objectEditor.errorOverlay.back": "Back to editor",
  "objectEditor.errorOverlay.kept": "Editor content is preserved; modification state is unchanged.",
  "objectEditor.closeConfirm.title": "Close editor",
  "objectEditor.closeConfirm.message": "There are unsaved changes. They will be lost if you close now. Close anyway?",
  "objectEditor.closeConfirm.discard": "Discard and close",
  "objectEditor.closeConfirm.keepEditing": "Keep editing",
  "objectEditor.format.applied": "Operation applied",
  "objectEditor.format.failed": "Operation failed",
  "objectEditor.toast.noChanges": "No changes to save",
  "objectEditor.toast.saved": "Saved successfully",
  "objectEditor.toast.savedAs": "Copy saved to {key}",
  "objectEditor.toast.reloaded": "Cloud version reloaded",
  "objectEditor.meta.refresh": "Refresh",
  "objectEditor.meta.notSupported": "Not supported",
  "objectEditor.meta.copy": "Copy",
  "objectEditor.meta.copied": "Copied",
  "objectEditor.meta.loading": "Loading",
  "objectEditor.meta.noUserMeta": "No user metadata",
  "objectEditor.meta.noData": "No metadata yet",
  "objectEditor.meta.key": "Object Key",
  "objectEditor.meta.bucket": "Bucket",
  "objectEditor.meta.region": "Region",
  "objectEditor.meta.size": "Size",
  "objectEditor.meta.contentType": "Content-Type",
  "objectEditor.meta.etag": "ETag",
  "objectEditor.meta.lastModified": "Last-Modified",
  "objectEditor.meta.storageClass": "Storage Class",
  "objectEditor.meta.acl": "ACL",
  "objectEditor.meta.userMetadata": "User Metadata",
  "objectEditor.meta.cacheControl": "Cache-Control",
  "objectEditor.meta.contentDisposition": "Content-Disposition",
  "objectEditor.meta.contentEncoding": "Content-Encoding",
  "objectEditor.meta.expires": "Expires",
};

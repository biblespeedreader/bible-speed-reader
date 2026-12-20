# THIS FILE IS AUTO-GENERATED. DO NOT MODIFY!!

# Copyright 2020-2023 Tauri Programme within The Commons Conservancy
# SPDX-License-Identifier: Apache-2.0
# SPDX-License-Identifier: MIT

-keep class org.biblespeedreader.reader.* {
  native <methods>;
}

-keep class org.biblespeedreader.reader.WryActivity {
  public <init>(...);

  void setWebView(org.biblespeedreader.reader.RustWebView);
  java.lang.Class getAppClass(...);
  int getId();
  java.lang.String getVersion();
  int startActivity(...);
}

-keep class org.biblespeedreader.reader.Ipc {
  public <init>(...);

  @android.webkit.JavascriptInterface public <methods>;
}

-keep class org.biblespeedreader.reader.RustWebView {
  public <init>(...);

  void loadUrlMainThread(...);
  void loadHTMLMainThread(...);
  void evalScript(...);
  java.lang.String getCookies(java.lang.String);
  void clearAllBrowsingData();
}

-keep class org.biblespeedreader.reader.RustWebChromeClient,org.biblespeedreader.reader.RustWebViewClient {
  public <init>(...);
}

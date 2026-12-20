package org.biblespeedreader.reader

import android.app.Activity
import android.content.ClipData
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.view.WindowManager
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.content.FileProvider
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import java.security.MessageDigest

class MainActivity : TauriActivity() {
  companion object {
    /** Room the system bars (and the keyboard) take, in CSS px: top, right, bottom, left. */
    @Volatile var insets = floatArrayOf(0f, 0f, 0f, 0f)

    fun insetsJson() = JSObject().apply {
      put("top", insets[0].toDouble()); put("right", insets[1].toDouble())
      put("bottom", insets[2].toDouble()); put("left", insets[3].toDouble())
    }
  }

  private var web: WebView? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    // Back asks the page first (close what's open, return from a jump); it leaves the app only
    // when the page says there's nothing left (see goBack in app/js/main.js).
    onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
      override fun handleOnBackPressed() {
        val w = web ?: return leave()
        w.evaluateJavascript("(function(){try{return !!(window.__bsrBack&&window.__bsrBack())}catch(e){return false}})()") { r ->
          if (r != "true") leave()
        }
      }
    })
  }

  /** Like Android's own Back on a home screen app: to the background, ready to come back. */
  private fun leave() {
    moveTaskToBack(true)
  }

  override fun onWebViewCreate(webView: WebView) {
    web = webView
    // The app draws edge to edge: tell the page how much room the bars take, so nothing it
    // shows sits under the status bar or the gesture bar.
    ViewCompat.setOnApplyWindowInsetsListener(webView) { v, wi ->
      val bars = wi.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
      val ime = wi.getInsets(WindowInsetsCompat.Type.ime())
      val d = v.resources.displayMetrics.density
      insets = floatArrayOf(bars.top / d, bars.right / d, maxOf(bars.bottom, ime.bottom) / d, bars.left / d)
      val i = insets
      v.post { webView.evaluateJavascript("window.__bsrInsets&&window.__bsrInsets({top:${i[0]},right:${i[1]},bottom:${i[2]},left:${i[3]}})", null) }
      wi
    }
    webView.requestApplyInsets()
  }
}

@InvokeArg
class SecureArgs {
  var on: Boolean = false
}

@InvokeArg
class ShareArgs {
  var apk: Boolean = false
  var files: Array<String> = arrayOf()
}

/** System bar sizes, and the privacy screen (no screenshots, blank in the recent-apps view). */
@TauriPlugin
class SystemPlugin(private val activity: Activity) : Plugin(activity) {
  /** The system bar sizes for the page when it starts (later changes are pushed by MainActivity). */
  @Command
  fun insets(invoke: Invoke) {
    invoke.resolve(MainActivity.insetsJson())
  }

  /** Where the built-in voice files are: the APK, and each file's [offset, length] in it. They're
   *  stored uncompressed (build.gradle.kts), so Rust reads them in place, with no second copy. */
  @Command
  fun voiceAssets(invoke: Invoke) {
    val files = JSObject()
    val names = activity.assets.list("voices") ?: emptyArray()
    for (name in names) {
      activity.assets.openFd("voices/$name").use { fd ->
        files.put(name, JSArray().apply { put(fd.startOffset); put(fd.length) })
      }
    }
    invoke.resolve(JSObject().apply {
      put("apk", activity.applicationInfo.sourceDir)
      put("files", files)
    })
  }

  /** Share this app (a copy of its own APK) and/or added Bibles and voices through Android's share
   *  sheet: Quick Share, Bluetooth, or any file-sharing app on the phone. No permission needed. */
  @Command
  fun share(invoke: Invoke) {
    val args = invoke.parseArgs(ShareArgs::class.java)
    val auth = activity.packageName + ".fileprovider"
    val addons = File(activity.filesDir, "addons").canonicalFile
    // "Slim down" writes the chosen Bibles and voices here (export_for_lite in lib.rs).
    val export = File(activity.cacheDir, "export").canonicalFile
    Thread {
      try {
        val uris = ArrayList<Uri>()
        if (args.apk) {
          // The APK is copied into the cache (the only place the FileProvider can share from).
          val dir = File(activity.cacheDir, "share")
          dir.mkdirs()
          dir.listFiles()?.forEach { it.delete() }
          // Lite keeps its discreet name when shared, too.
          val out = File(dir, (if (BuildConfig.LITE) "speed-reader-lite-" + versionName() else "bible-speed-reader-" + versionName() + (if (BuildConfig.EDITION == "english") "" else "-" + BuildConfig.EDITION)) + ".apk")
          File(activity.applicationInfo.sourceDir).copyTo(out, overwrite = true)
          uris.add(FileProvider.getUriForFile(activity, auth, out))
        }
        for (p in args.files) {
          val f = File(p).canonicalFile
          val inside = { d: File -> f.path.startsWith(d.path + File.separator) }
          if (!(inside(addons) || inside(export)) || !f.isFile) {
            invoke.reject("Only added Bibles and voices can be shared.")
            return@Thread
          }
          uris.add(FileProvider.getUriForFile(activity, auth, f))
        }
        if (uris.isEmpty()) {
          invoke.reject("Choose something to share.")
          return@Thread
        }
        val intent = if (uris.size == 1) {
          Intent(Intent.ACTION_SEND).apply { putExtra(Intent.EXTRA_STREAM, uris[0]) }
        } else {
          Intent(Intent.ACTION_SEND_MULTIPLE).apply { putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris) }
        }
        intent.type = if (args.apk && uris.size == 1) "application/vnd.android.package-archive" else "application/octet-stream"
        // Every file must be in the clip for the receiving app to be allowed to read it.
        val clip = ClipData.newRawUri("", uris[0])
        for (u in uris.drop(1)) clip.addItem(ClipData.Item(u))
        intent.clipData = clip
        intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        activity.runOnUiThread {
          try {
            activity.startActivity(Intent.createChooser(intent, null).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
            invoke.resolve()
          } catch (e: Exception) {
            invoke.reject("Couldn't open sharing: " + e.message)
          }
        }
      } catch (e: Exception) {
        invoke.reject("Couldn't prepare the files: " + e.message)
      }
    }.start()
  }

  private fun versionName(): String =
    activity.packageManager.getPackageInfo(activity.packageName, 0).versionName ?: ""

  /** This copy's version, whether it's the Lite app, and the SHA-256 of its signing certificate
   *  (as "AB:CD:…"), so a received copy can be compared with the one on our website. */
  @Command
  fun appInfo(invoke: Invoke) {
    val pm = activity.packageManager
    val certs = if (Build.VERSION.SDK_INT >= 28) {
      pm.getPackageInfo(activity.packageName, PackageManager.GET_SIGNING_CERTIFICATES).signingInfo?.apkContentsSigners
    } else {
      @Suppress("DEPRECATION")
      pm.getPackageInfo(activity.packageName, PackageManager.GET_SIGNATURES).signatures
    }
    val cert = certs?.firstOrNull()?.let { sig ->
      MessageDigest.getInstance("SHA-256").digest(sig.toByteArray()).joinToString(":") { "%02X".format(it) }
    }
    invoke.resolve(JSObject().apply {
      put("version", versionName())
      put("lite", BuildConfig.LITE)
      put("edition", BuildConfig.EDITION)
      if (cert != null) put("certificate", cert)
    })
  }

  @Command
  fun setSecure(invoke: Invoke) {
    val on = invoke.parseArgs(SecureArgs::class.java).on
    activity.runOnUiThread {
      if (on) activity.window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
      else activity.window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
      invoke.resolve()
    }
  }
}

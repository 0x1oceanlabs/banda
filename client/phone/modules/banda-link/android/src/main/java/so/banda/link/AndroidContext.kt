package so.banda.link

import android.content.Context

/**
 * Hands the JavaVM and the application's Context to the link's library,
 * which iroh needs on Android for the system's DNS servers and interfaces.
 * It is plain JNI, where the rest goes through JNA:
 * `Java_so_banda_link_AndroidContext_install` in `platform/link/ffi`.
 */
object AndroidContext {
  init {
    System.loadLibrary("banda_link_ffi")
  }

  @JvmStatic
  external fun install(context: Context)
}

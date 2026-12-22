package so.banda.link

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import android.util.Log
import androidx.core.app.NotificationCompat
import com.google.firebase.FirebaseApp
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import java.io.File
import org.json.JSONObject
import so.banda.link.uniffi.linkPushOpened

/**
 * A push as it reaches the phone (#4462): one data message whose `push` is
 * what a machine sealed to this device, carried by Banda's gateway and the
 * system's push service, neither of which can open it. It is opened here,
 * by the link, with the app not running, and shown in the machine's own
 * words (`Pushed` of the network module). One that does not open still
 * shows, with no words of a Task: the Person is called either way.
 *
 * What it shows follows the page's worker in a browser
 * (`client/web/public/sw.js`): a later push of the same tag takes the
 * place of the one shown, and what is shown of the same Task that calls no
 * more, as the machine sent it, is taken back.
 */
class Pushes : FirebaseMessagingService() {
  override fun onCreate() {
    super.onCreate()
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      getSystemService(NotificationManager::class.java).createNotificationChannel(
        NotificationChannel(CHANNEL, "Tasks that need you", NotificationManager.IMPORTANCE_HIGH)
      )
    }
  }

  override fun onMessageReceived(message: RemoteMessage) {
    val sealed = message.data["push"] ?: return
    val scope = PushKeys.scope(filesDir) ?: return
    // A pairing is private to one Person. An old address might still
    // receive a push while its return is waiting for the gateway.
    val grant = runCatching { JSONObject(File(filesDir, "push.json").readText()) }.getOrNull()
    if (grant?.optString("scope") != scope || grant.optString("said") != "on") return
    val said = try {
      PushKeys.kept(filesDir, scope)?.let { JSONObject(linkPushOpened(it, sealed)) }
    } catch (error: Throwable) {
      // Sealed to keys this phone has no more, or cut on its way.
      Log.w(TAG, "a push did not open: ${error.javaClass.simpleName}")
      null
    }
    synchronized(PushKeys) {
      if (scope == PushKeys.scope(filesDir)) show(this, said ?: JSONObject(), scope)
    }
  }

  // The token itself stays here. A frame asleep checks on its next wake.
  override fun onNewToken(token: String) {
    runCatching { changed?.invoke() }
  }

  companion object {
    @Volatile var changed: (() -> Unit)? = null
    private const val TAG = "Banda"
    private const val CHANNEL = "calls"
    /** What a push with no tag is shown under. */
    private const val ANY = "banda"
    /** The intent's extra that says where a tap goes: a push's `to`. */
    private const val TO = "so.banda.push.to"
    private const val SCOPE = "so.banda.push.scope"
    private const val OPENS = "so.banda.push.OPENS"
    private const val BY = "so.banda.push.by"
    private const val AT = "so.banda.push.at"

    fun opens(intent: Intent) = intent.action == OPENS && intent.hasExtra(TO)

    /** Only the notice's action carries a destination, and only once. */
    fun tapped(intent: Intent, files: File): String? =
      if (!opens(intent) || intent.getStringExtra(SCOPE) != PushKeys.scope(files)) null
      else intent.getStringExtra(TO)?.also { intent.removeExtra(TO) }?.ifEmpty { null }

    /** Whether this build has a push service: its settings are in the
     * app's resources only where the build was given the project's file. */
    fun has(context: Context): Boolean = FirebaseApp.getApps(context).isNotEmpty()

    private fun texts(said: JSONObject, name: String): List<String>? =
      said.optJSONArray(name)?.let { all -> List(all.length()) { all.optString(it) } }

    fun show(context: Context, said: JSONObject, scope: String) {
      val shows = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
      val tag = said.optString("tag").ifEmpty { ANY }
      val calls = texts(said, "calls")
      val at = said.optLong("at")
      if (calls != null) {
        // What this phone shows of the push's Task, under `<Task>` or
        // `<Task>:<call>`, that calls no more and is not of a later moment.
        val task = tag.substringBefore(':')
        for (one in shows.activeNotifications) {
          val its = one.tag ?: continue
          if (its == tag || its.substringBefore(':') != task) continue
          val extras = one.notification.extras
          val by = extras.getString(BY) ?: its.substringAfter(':', "")
          if (by.isNotEmpty() && by !in calls && extras.getLong(AT) < at) shows.cancel(its, 0)
        }
      }
      // To the app's own screen by its name, under an action of the
      // push's: the launcher's own intent only brings a running app up,
      // and what it carries is dropped.
      val screen = context.packageManager.getLaunchIntentForPackage(context.packageName)?.component
      val opens = Intent(OPENS)
        .addCategory("so.banda.push.$tag")
        .setComponent(screen)
        .setPackage(context.packageName)
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
        .putExtra(TO, said.optString("to"))
        .putExtra(SCOPE, scope)
      val tap = PendingIntent.getActivity(
        context,
        0,
        opens,
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
      )
      val body = said.optString("body").ifEmpty { "A Task needs you" }
      val notice = NotificationCompat.Builder(context, CHANNEL)
        .setSmallIcon(R.drawable.banda_notification)
        .setContentTitle(said.optString("title").ifEmpty { "Banda" })
        .setContentText(body)
        .setStyle(NotificationCompat.BigTextStyle().bigText(body))
        .setPriority(NotificationCompat.PRIORITY_HIGH)
        .setCategory(NotificationCompat.CATEGORY_MESSAGE)
        .setAutoCancel(true)
        .setContentIntent(tap)
      notice.extras.putString(BY, calls?.firstOrNull())
      notice.extras.putLong(AT, at)
      try {
        shows.notify(tag, 0, notice.build())
      } catch (_: SecurityException) {
        // The Person took the leave back: nothing is shown.
      }
    }
  }
}

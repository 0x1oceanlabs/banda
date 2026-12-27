package so.banda.page

import kotlin.math.abs

/** Once a drag starts, later sideways motion cannot take it from the
 * reader. Only a clear swipe back to the list releases the pager. */
internal class PageDrag(
  private val slop: Int,
  private val hold: (Boolean) -> Unit
) {
  private var downX = 0f
  private var downY = 0f
  private var deciding = false

  fun start(x: Float, y: Float) {
    downX = x
    downY = y
    deciding = true
    hold(true)
  }

  fun keep() {
    deciding = false
    hold(true)
  }

  fun end() {
    deciding = false
    hold(false)
  }

  fun move(x: Float, y: Float) {
    if (!deciding) return
    val dx = x - downX
    val dy = abs(y - downY)
    if (abs(dx) <= slop && dy <= slop) return
    deciding = false
    if (dx > 2 * dy) hold(false)
  }
}
